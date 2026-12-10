## QuotaTray v0.3.1 — >100x Fast-Tier Engine, Security Hardening & UX Polish

### ⚡ >100x Performance Upgrade / 百倍提速双层刷新引擎
- **Two-Tier Local Fast Refresh (`< 2 ms` in-daemon / `quotatray status --fast`)**: Local file changes (`Antigravity`, `Claude statusLine`, `Codex` JSONL, `Trae`, `Qoder`, `ZCode`, `WorkBuddy`) now refresh on a dedicated zero-network fast path instead of blocking behind remote WAN relays (`~1,380 ms` → `< 15 ms` CLI / `< 2 ms` in-daemon, zero subprocess spawns).
- **1-RTT Concurrent Relays & Capability Memoization**: Parallelized New-API `/subscription` + `/usage` calls (`tokio::join!`), memoized local gateway endpoint capabilities & `cc-switch.db` `(mtime, size)` metadata, and cached `gh auth token` in memory (15m TTL).

### 🛡️ Bug Fixes & Property-Tested Invariants / 核心修复与属性测试加固
- **Substring & JSON/URL Secret Scrubber**: `redact_secrets()` now scrubs tokens inside JSON bodies, URL query strings, `Bearer` / `Cloud-IDE-JWT` headers, and GitHub PATs (`proptest`-verified).
- **Expired Rolling Window Decay**: Local rolling pools (`5h` / `weekly`) automatically reset to `100% remaining (0% used)` once `resets_at <= now`, eliminating ghost post-idle warnings.
- **HTTP-200 Envelope Error Detection**: Catches MiniMax (`base_resp.status_code != 0`), Zhipu GLM, Trae, and Qoder business error codes so transient auth errors engage Stale-While-Revalidate cache fallback cleanly.
- **Order-Invariant `cc-switch` IDs & 429 Cooldown**: Deterministic FNV-1a endpoint hashes (`ccswitch:{hash8}`) + full `StabilityCache` backoff integration.
- **Dock Strip Drag Persistence & Reliable Icon Clicks**: Dedicated 6-dot drag grip handle (`.dock-grip`), persisted `capsuleX`/`capsuleY` coordinates with multi-monitor off-screen clamping, and non-swallowed `.dock-slot` button clicks on Windows WebView2.

### 📦 Downloads / 安装包选择
- `QuotaTray_0.3.1_x64-setup.exe` — Standard Windows 10/11 NSIS Installer (~5.1 MB)
- `QuotaTray_0.3.1_x64_portable.zip` — Zero-install Portable Single `.exe` (~4.2 MB)
- `QuotaTray_0.3.1_x64_en-US.msi` — Enterprise MSI Package (~6.4 MB)
- `SHA256SUMS.txt` — SHA-256 Checksums
