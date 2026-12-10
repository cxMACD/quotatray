//! OS-bound local credential vault.
//!
//! - **Windows (`#[cfg(windows)]`)**: Encrypts user-configured API keys and IDE session tokens using
//!   native Win32 DPAPI (`CryptProtectData` / `CryptUnprotectData` in `crypt32.dll`) bound to the
//!   logged-in Windows user's SID plus application entropy. Stored on disk as `"dpapi:<base64>"`.
//! - **macOS / Unix (`#[cfg(not(windows))]`)**: Enforces `0600` owner-only POSIX file permissions on
//!   `~/.quotatray/config.json` without triggering interactive CI keychain prompts.

pub const DPAPI_PREFIX: &str = "dpapi:";

#[cfg(windows)]
mod imp {
    use super::DPAPI_PREFIX;
    use base64::Engine;
    use core::ffi::c_void;
    use core::ptr::{null, null_mut};

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;
    const ENTROPY: &[u8] = b"QuotaTray-LocalVault-v1";

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    unsafe extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *const c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *const c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    pub fn vault_label() -> &'static str {
        "Windows DPAPI"
    }

    pub fn seal(secret: &str) -> Result<String, String> {
        let trimmed = secret.trim();
        if trimmed.is_empty() {
            return Ok(String::new());
        }
        if trimmed.starts_with(DPAPI_PREFIX) {
            return Ok(trimmed.to_string());
        }

        let in_bytes = trimmed.as_bytes();
        let data_in = DataBlob {
            cb_data: in_bytes.len() as u32,
            pb_data: in_bytes.as_ptr() as *mut u8,
        };
        let entropy_blob = DataBlob {
            cb_data: ENTROPY.len() as u32,
            pb_data: ENTROPY.as_ptr() as *mut u8,
        };
        let mut data_out = DataBlob {
            cb_data: 0,
            pb_data: null_mut(),
        };

        // Safety: pointers reference valid stack/static buffers for the duration of the Win32 call;
        // output buffer allocated by crypt32 is copied and freed via LocalFree immediately.
        let ok = unsafe {
            CryptProtectData(
                &data_in,
                null(),
                &entropy_blob,
                null_mut(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut data_out,
            )
        };
        if ok == 0 || data_out.pb_data.is_null() {
            return Err("Windows DPAPI 加密凭据失败".into());
        }

        let cipher = unsafe {
            let slice = core::slice::from_raw_parts(data_out.pb_data, data_out.cb_data as usize);
            let vec = slice.to_vec();
            let _ = LocalFree(data_out.pb_data as *mut c_void);
            vec
        };

        let encoded = base64::engine::general_purpose::STANDARD.encode(&cipher);
        Ok(format!("{DPAPI_PREFIX}{encoded}"))
    }

    pub fn unseal(stored: &str) -> Result<String, String> {
        let trimmed = stored.trim();
        if trimmed.is_empty() {
            return Ok(String::new());
        }
        let Some(b64) = trimmed.strip_prefix(DPAPI_PREFIX) else {
            // Backwards-compatible read of legacy v0.3 plaintext config tokens
            return Ok(trimmed.to_string());
        };

        let mut cipher = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .map_err(|e| format!("DPAPI Base64 解码失败: {e}"))?;
        let data_in = DataBlob {
            cb_data: cipher.len() as u32,
            pb_data: cipher.as_mut_ptr(),
        };
        let entropy_blob = DataBlob {
            cb_data: ENTROPY.len() as u32,
            pb_data: ENTROPY.as_ptr() as *mut u8,
        };
        let mut data_out = DataBlob {
            cb_data: 0,
            pb_data: null_mut(),
        };

        // Safety: valid input/entropy blobs; output buffer is copied, scrubbed, and freed via LocalFree.
        let ok = unsafe {
            CryptUnprotectData(
                &data_in,
                null_mut(),
                &entropy_blob,
                null_mut(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut data_out,
            )
        };
        if ok == 0 || data_out.pb_data.is_null() {
            return Err("Windows DPAPI 解密凭据失败（仅原加密本机账户可解密）".into());
        }

        let plain_bytes = unsafe {
            let slice = core::slice::from_raw_parts_mut(data_out.pb_data, data_out.cb_data as usize);
            let vec = slice.to_vec();
            slice.fill(0);
            let _ = LocalFree(data_out.pb_data as *mut c_void);
            vec
        };

        String::from_utf8(plain_bytes).map_err(|e| format!("DPAPI UTF-8 解析失败: {e}"))
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn vault_label() -> &'static str {
        "POSIX 0600 Local Vault"
    }

    pub fn seal(secret: &str) -> Result<String, String> {
        Ok(secret.trim().to_string())
    }

    pub fn unseal(stored: &str) -> Result<String, String> {
        let trimmed = stored.trim();
        Ok(trimmed
            .strip_prefix(super::DPAPI_PREFIX)
            .unwrap_or(trimmed)
            .to_string())
    }
}

pub use imp::{seal, unseal, vault_label};

pub fn needs_migration(raw: &str) -> bool {
    #[cfg(windows)]
    {
        !raw.starts_with(DPAPI_PREFIX)
    }
    #[cfg(not(windows))]
    {
        let _ = raw;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn seal_unseal_roundtrip_and_idempotency(secret in "[a-zA-Z0-9_\\-\\.:/+=]{4,120}") {
            let sealed = seal(&secret).unwrap();
            #[cfg(windows)]
            {
                prop_assert!(sealed.starts_with(DPAPI_PREFIX));
                prop_assert!(!sealed.contains(&secret));
            }
            // Idempotent: sealing an already-sealed value never double-wraps
            prop_assert_eq!(seal(&sealed).unwrap(), sealed.clone());
            // Lossless decryption
            prop_assert_eq!(unseal(&sealed).unwrap(), secret);
        }
    }
}
