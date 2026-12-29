use crate::dpapi;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// User configuration stored at `~/.quotatray/config.json` (overridable via `QUOTATRAY_HOME`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    /// "obsidian-glass" | "frost-glass" | "antigravity-dark" | "claude-light" | "claude-dark" | "system"
    pub theme: String,
    /// "zh" | "en" | "system"
    pub lang: String,
    /// "remaining" (battery-style remaining %) or "used"
    pub display_mode: String,
    pub poll_minutes: u64,
    /// Dynamically accelerate polling during active quota burn (60s) and back off when idle.
    pub adaptive_poll: bool,
    pub warn_percent: f64,
    pub critical_percent: f64,
    /// Keep popover open when focus leaves the window.
    pub pinned: bool,
    /// Automatically launch QuotaTray in the system tray when logging into the OS (enabled by default).
    pub launch_at_login: bool,
    /// Show the always-on-top multi-agent desktop dock strip capsule.
    pub show_capsule: bool,
    /// Collapse the desktop dock strip into a compact mini-pill badge without hiding it completely.
    pub capsule_minimized: bool,
    /// Smart Focus mode on the dock strip: expand only actively burning or <30% remaining apps, collapsing idle full apps into `+N` (expands on hover).
    pub capsule_smart_focus: bool,
    /// "horizontal" | "vertical"
    pub capsule_orientation: String,
    /// "bars" (numeric % + progress bar) | "rings" (CodexBar-style minimalist 360° circular arc gauge `16A`)
    pub capsule_style: String,
    /// Fade dock capsule to ghost opacity on mouse hover so it never blocks coding.
    pub capsule_ghost: bool,
    /// Magnetic edge auto-hide (`9A`): collapse dock capsule into a thin breathing bar when dragged near screen edges.
    pub capsule_edge_snap: bool,
    /// Click-through HUD mode (`9A`): pass all mouse clicks through the floating capsule to windows underneath.
    pub capsule_click_through: bool,
    /// Automatically hide the floating capsule during fullscreen games, videos, or presentations (`9A`).
    pub capsule_auto_hide_fullscreen: bool,
    /// Optional remembered physical screen coordinates of the dragged desktop dock strip.
    pub capsule_x: Option<i32>,
    pub capsule_y: Option<i32>,
    /// Optional pinned provider ID displayed when the desktop capsule is shrunk/minimized (`None` = auto most urgent).
    pub capsule_mini_provider: Option<String>,
    /// Optional pinned sub-window ID within `capsule_mini_provider` (e.g. `"Gemini:weekly"`).
    pub capsule_mini_window: Option<String>,
    /// Global shortcut to toggle the tray popover.
    pub hotkey: String,
    /// Automatic update mode (`1A`): "silent" (default) | "download" | "notify" | "off"
    pub auto_update_mode: String,
    /// Fire an immediate recovery notification as soon as a rate-limited/exhausted pool unlocks (`8A`).
    pub notify_on_recovery: bool,
    /// Detect runaway burn spikes (e.g. agent infinite loop burning >18%/h on 5h or >6%/h on weekly windows).
    pub burn_spike_alert: bool,
    /// Hours before reset to trigger the unused-quota harvest alarm (`0` = disabled, default `4`).
    pub harvest_alarm_hours: u64,
    /// Minimum unused % required to trigger the harvest alarm (default `40.0`).
    pub harvest_alarm_min_remaining: f64,
    /// Active focus profile ID (`"coding" | "sprint" | "minimal"` or custom ID).
    pub active_profile: Option<String>,
    /// Optional user-customized focus profiles (empty falls back to built-in presets in UI).
    #[serde(default)]
    pub focus_profiles: Vec<FocusProfile>,
    /// Optional remote webhook URL (Feishu / DingTalk / WeCom / Bark / Telegram / generic JSON) for rate-limit alerts (`11A`).
    pub webhook_url: Option<String>,
    /// Whitelist of provider IDs explicitly chosen by the user to display in the panel & dock bar.
    /// Defaults to `["antigravity"]` so zero unconfigured ports or empty cards clutter the UI.
    pub enabled_apps: Vec<String>,
    /// Automatically read-only scan `~/.cc-switch/cc-switch.db` (off by default in whitelist mode).
    pub auto_discover: bool,
    /// Provider IDs explicitly switched off globally by the user.
    pub disabled: Vec<String>,
    /// Provider IDs hidden specifically from the desktop dock/tab bar (capsule) while still monitored in the main panel.
    pub capsule_hidden: Vec<String>,
    /// Optional remembered browser ID for interactive web login ("ego" | "turbo" | "chrome" | "edge" | "system").
    /// `None` means always ask the user which browser to open.
    pub preferred_login_browser: Option<String>,
    /// Optional pasted tokens for IDEs & Coding Plans (all sealed on disk with OS DPAPI).
    pub cursor_token: Option<String>,
    pub trae_token: Option<String>,
    /// "cn" (api.trae.com.cn) or "global" (api.trae.ai)
    pub trae_region: String,
    pub qoder_token: Option<String>,
    /// "cn" (qoder.com.cn) or "global" (qoder.com)
    pub qoder_region: String,
    pub codebuddy_token: Option<String>,
    /// Optional Alibaba Cloud Bailian Coding Plan API Key for `4A` live `429` rate-limit probe.
    pub aliyun_api_key: Option<String>,
    /// Optional Vercel Access Token for official REST API plan & usage verification (DPAPI-sealed).
    pub vercel_token: Option<String>,
    /// Optional per-provider subscription cost & renewal metadata (`10A`).
    #[serde(default)]
    pub subscriptions: Vec<SubscriptionMeta>,
    /// Coding Plan & API Balance accounts (backwards-compatible with v0.1 `balances`).
    #[serde(alias = "balances")]
    pub accounts: Vec<CustomAccount>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "obsidian-glass".into(),
            lang: "zh".into(),
            display_mode: "remaining".into(),
            poll_minutes: 3,
            adaptive_poll: true,
            warn_percent: 80.0,
            critical_percent: 95.0,
            pinned: false,
            launch_at_login: true,
            show_capsule: true,
            capsule_minimized: false,
            capsule_smart_focus: false,
            capsule_orientation: "horizontal".into(),
            capsule_style: "bars".into(),
            capsule_ghost: true,
            capsule_edge_snap: false,
            capsule_click_through: false,
            capsule_auto_hide_fullscreen: true,
            capsule_x: None,
            capsule_y: None,
            capsule_mini_provider: None,
            capsule_mini_window: None,
            hotkey: "Alt+Q".into(),
            auto_update_mode: "silent".into(),
            notify_on_recovery: true,
            burn_spike_alert: true,
            harvest_alarm_hours: 4,
            harvest_alarm_min_remaining: 40.0,
            active_profile: None,
            focus_profiles: vec![],
            webhook_url: None,
            enabled_apps: vec!["antigravity".into()],
            auto_discover: false,
            disabled: vec![],
            capsule_hidden: vec![],
            preferred_login_browser: None,
            cursor_token: None,
            trae_token: None,
            trae_region: "cn".into(),
            qoder_token: None,
            qoder_region: "cn".into(),
            codebuddy_token: None,
            aliyun_api_key: None,
            vercel_token: None,
            subscriptions: vec![],
            accounts: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FocusProfile {
    pub id: String,
    pub label: String,
    #[serde(default = "default_capsule_style")]
    pub capsule_style: String,
    #[serde(default)]
    pub capsule_minimized: bool,
    #[serde(default)]
    pub capsule_smart_focus: bool,
    #[serde(default)]
    pub capsule_mini_provider: Option<String>,
    #[serde(default)]
    pub capsule_mini_window: Option<String>,
    #[serde(default = "default_warn_pct")]
    pub warn_percent: f64,
}

fn default_capsule_style() -> String {
    "bars".into()
}

fn default_warn_pct() -> f64 {
    80.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionMeta {
    pub provider_id: String,
    #[serde(default)]
    pub monthly_price: Option<f64>,
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default)]
    pub renewal_day: Option<u8>,
}

fn default_currency() -> String {
    "CNY".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CustomAccount {
    /// glm | minimax | kimi-code | newapi | deepseek | moonshot | openrouter | siliconflow
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub api_key_env: Option<String>,
}

impl CustomAccount {
    pub fn resolve_key(&self) -> Option<String> {
        if let Some(env) = &self.api_key_env
            && !env.trim().is_empty()
            && let Ok(v) = std::env::var(env.trim())
            && !v.trim().is_empty()
        {
            return Some(v.trim().to_string());
        }
        self.api_key
            .as_ref()
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())
    }
}

pub fn app_home_dir() -> PathBuf {
    if let Some(override_dir) = std::env::var_os("QUOTATRAY_HOME") {
        let p = PathBuf::from(override_dir);
        if !p.as_os_str().is_empty() {
            return p;
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".quotatray")
}

pub fn config_path() -> PathBuf {
    app_home_dir().join("config.json")
}

pub fn claude_statusline_cache_path() -> PathBuf {
    app_home_dir().join("claude-statusline.json")
}

pub fn load() -> Result<Config, String> {
    load_from(&config_path())
}

pub fn load_from(path: &Path) -> Result<Config, String> {
    if !path.exists() {
        return Ok(Config::default());
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("读取配置 {} 失败: {e}", path.display()))?;
    let mut cfg = parse(&text).map_err(|e| format!("配置 {} 格式错误: {e}", path.display()))?;

    // Transparently unseal DPAPI-encrypted tokens into memory; if any plaintext legacy token was
    // found on Windows, auto-upgrade the on-disk file to DPAPI ciphertext immediately.
    let mut had_plaintext_secret = false;
    let mut unseal_slot = |slot: &mut Option<String>| -> Result<(), String> {
        if let Some(raw) = slot.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
            if dpapi::needs_migration(raw) {
                had_plaintext_secret = true;
            }
            *slot = Some(dpapi::unseal(raw)?);
        }
        Ok(())
    };

    unseal_slot(&mut cfg.cursor_token)?;
    unseal_slot(&mut cfg.trae_token)?;
    unseal_slot(&mut cfg.qoder_token)?;
    unseal_slot(&mut cfg.codebuddy_token)?;
    unseal_slot(&mut cfg.aliyun_api_key)?;
    unseal_slot(&mut cfg.vercel_token)?;
    unseal_slot(&mut cfg.webhook_url)?;
    for acc in &mut cfg.accounts {
        unseal_slot(&mut acc.api_key)?;
    }

    if had_plaintext_secret {
        let _ = save_to(path, &cfg);
    }
    Ok(cfg)
}

pub fn parse(text: &str) -> Result<Config, serde_json::Error> {
    let text = text.trim_start_matches('\u{feff}');
    let mut cfg: Config = serde_json::from_str(text)?;
    cfg.poll_minutes = cfg.poll_minutes.clamp(1, 60);
    cfg.warn_percent = cfg.warn_percent.clamp(5.0, 99.0);
    cfg.critical_percent = cfg.critical_percent.clamp(cfg.warn_percent + 1.0, 100.0);
    cfg.harvest_alarm_hours = cfg.harvest_alarm_hours.min(48);
    cfg.harvest_alarm_min_remaining = cfg.harvest_alarm_min_remaining.clamp(5.0, 95.0);
    if cfg.capsule_mini_provider.as_deref().is_some_and(|s| s.trim().is_empty()) {
        cfg.capsule_mini_provider = None;
        cfg.capsule_mini_window = None;
    }
    if cfg.capsule_mini_window.as_deref().is_some_and(|s| s.trim().is_empty()) {
        cfg.capsule_mini_window = None;
    }
    if !matches!(
        cfg.theme.as_str(),
        "obsidian-glass" | "frost-glass" | "antigravity-dark" | "claude-light" | "claude-dark" | "system"
    ) {
        cfg.theme = "obsidian-glass".into();
    }
    if !matches!(cfg.display_mode.as_str(), "remaining" | "used") {
        cfg.display_mode = "remaining".into();
    }
    if !matches!(cfg.capsule_orientation.as_str(), "horizontal" | "vertical") {
        cfg.capsule_orientation = "horizontal".into();
    }
    if !matches!(cfg.capsule_style.as_str(), "bars" | "rings") {
        cfg.capsule_style = "bars".into();
    }
    if !matches!(cfg.lang.as_str(), "zh" | "en" | "system") {
        cfg.lang = "zh".into();
    }
    if let Some(ref b) = cfg.preferred_login_browser {
        let norm = b.trim().to_ascii_lowercase();
        cfg.preferred_login_browser = match norm.as_str() {
            "ego" | "turbo" | "chrome" | "edge" | "system" => Some(norm),
            _ => None,
        };
    }
    if !matches!(
        cfg.auto_update_mode.as_str(),
        "silent" | "download" | "notify" | "off"
    ) {
        cfg.auto_update_mode = "silent".into();
    }
    Ok(cfg)
}

impl Config {
    pub fn is_en(&self) -> bool {
        match self.lang.as_str() {
            "en" => true,
            "system" => std::env::var("LANG")
                .ok()
                .is_some_and(|l| !l.to_lowercase().starts_with("zh")),
            _ => false,
        }
    }
}

pub fn save(cfg: &Config) -> Result<(), String> {
    save_to(&config_path(), cfg)
}

/// Atomic write via sibling temporary file + replace, sealing all credentials via OS DPAPI before touching disk.
pub fn save_to(path: &Path, cfg: &Config) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("创建目录 {} 失败: {e}", dir.display()))?;
    }
    let mut disk_cfg = cfg.clone();
    let seal_slot = |slot: &mut Option<String>| -> Result<(), String> {
        if let Some(raw) = slot.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
            *slot = Some(dpapi::seal(raw)?);
        }
        Ok(())
    };
    seal_slot(&mut disk_cfg.cursor_token)?;
    seal_slot(&mut disk_cfg.trae_token)?;
    seal_slot(&mut disk_cfg.qoder_token)?;
    seal_slot(&mut disk_cfg.codebuddy_token)?;
    seal_slot(&mut disk_cfg.aliyun_api_key)?;
    seal_slot(&mut disk_cfg.vercel_token)?;
    seal_slot(&mut disk_cfg.webhook_url)?;
    for acc in &mut disk_cfg.accounts {
        seal_slot(&mut acc.api_key)?;
    }

    let text = serde_json::to_string_pretty(&disk_cfg).map_err(|e| e.to_string())?;
    atomic_write(path, &(text + "\n"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

pub fn atomic_write(path: &Path, content: &str) -> Result<(), String> {
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    std::fs::write(&tmp, content.as_bytes())
        .map_err(|e| format!("写入临时文件 {} 失败: {e}", tmp.display()))?;
    if let Err(_rename_err) = std::fs::rename(&tmp, path) {
        // On Windows, std::fs::rename can fail if destination is momentarily locked by AV; fallback copy+remove.
        std::fs::copy(&tmp, path)
            .map_err(|e| format!("更新文件 {} 失败: {e}", path.display()))?;
        let _ = std::fs::remove_file(&tmp);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_and_legacy_balances_config_parses() {
        let c = parse(
            r#"{"pollMinutes": 0, "theme": "unknown", "balances":[{"type":"newapi","name":"relay","baseUrl":"https://x","apiKey":" sk-1 "}]}"#,
        )
        .unwrap();
        assert_eq!(c.poll_minutes, 1);
        assert_eq!(c.theme, "obsidian-glass");
        assert!(c.launch_at_login);
        assert!(!c.capsule_minimized);
        assert_eq!(c.accounts.len(), 1);
        assert_eq!(c.accounts[0].resolve_key().as_deref(), Some("sk-1"));

        let c_off = parse(r#"{"launchAtLogin": false, "capsuleMinimized": true, "preferredLoginBrowser": "EGO"}"#).unwrap();
        assert!(!c_off.launch_at_login);
        assert!(c_off.capsule_minimized);
        assert_eq!(c_off.preferred_login_browser.as_deref(), Some("ego"));
        let c_bad = parse(r#"{"preferredLoginBrowser": "unknown-browser"}"#).unwrap();
        assert!(c_bad.preferred_login_browser.is_none());
    }

    #[test]
    fn atomic_save_encrypts_secrets_on_disk_and_reloads_roundtrip() {
        let dir = std::env::temp_dir().join(format!("qt-cfg-test-{}", std::process::id()));
        let path = dir.join("config.json");
        let cfg = Config {
            theme: "claude-light".into(),
            pinned: true,
            cursor_token: Some("eyJ_cursor_secret_token_7788".into()),
            accounts: vec![CustomAccount {
                kind: "glm".into(),
                name: Some("GLM".into()),
                base_url: None,
                api_key: Some("sk-glm-secret-99887766".into()),
                api_key_env: None,
            }],
            ..Default::default()
        };
        save_to(&path, &cfg).unwrap();

        #[cfg(windows)]
        {
            let raw_disk = std::fs::read_to_string(&path).unwrap();
            assert!(!raw_disk.contains("eyJ_cursor_secret_token_7788"));
            assert!(!raw_disk.contains("sk-glm-secret-99887766"));
            assert!(raw_disk.contains("dpapi:"));
        }

        let loaded = load_from(&path).unwrap();
        assert_eq!(loaded, cfg);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
