# Contributing to QuotaTray / 参与贡献

Thanks for helping make **QuotaTray** the cleanest, fastest MIT-licensed AI quota monitor on Windows!
欢迎参与 **QuotaTray** 开源共建！

## Clean-Room MIT & Engineering Principles / 核心工程原则

1. **Pure MIT Clean-Room**: Only reference official vendor documentation, your own local HTTP traffic/files, or MIT/Apache-2.0/BSD specifications. Never copy code from AGPL/GPL repositories.
2. **Read-Only & Zero-Invasion**: External IDE/CLI files (`cc-switch.db`, `workbuddy.db`, `state.vscdb`, `storage.json`, `~/.claude`, `~/.codex`) must **only** be opened in read-only mode (`SQLITE_OPEN_READ_ONLY`) with short timeouts (`<= 150ms`) and closed immediately. Never mutate third-party configs.
3. **Secret Redaction First**: Never log raw API keys, Bearer tokens, cookies, or JWTs. Pass all upstream errors through `redact_secrets()` in `src-tauri/src/model.rs`.
4. **Zero Lint Bypass**: All PRs must pass `cargo clippy --all-targets -- -D warnings`, `cargo test`, `npm test`, and `npm run build` with zero warnings and zero `@ts-ignore` / `any`.

## Adding a New Quota Provider / 新增一个额度渠道

1. Add or extend a module under `src-tauri/src/providers/` returning `Result<Fetched, FetchError>`.
2. Register the provider ID, display name, and category in `src-tauri/src/providers/mod.rs` (`collect_all`).
3. Add a full-color vector squircle badge in `src/BrandIcon.tsx`.
4. Write unit tests with representative JSON fixtures (covering normal quota, empty state, and malformed/error responses).

## Local Development / 本地开发验证

```powershell
# Install frontend dependencies
npm install

# Run frontend unit & property tests
npm test

# Run Rust backend unit tests & strict Clippy lints
cd src-tauri
cargo test
cargo clippy --all-targets -- -D warnings

# Start Tauri desktop dev mode
cd ..
npm run tauri dev
```
