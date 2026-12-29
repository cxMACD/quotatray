# Changelog

All notable changes to **QuotaTray** are documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/).

## [1.5.0] - 2026-12-29

### Added
- **Vercel Usage & AI Plan Integration (`vercel-web` in `web_agents.rs`)**: Monitors `https://vercel.com/~/usage` (Pro/Hobby included credits `$used / $limit`, Fast Data Transfer, Edge Requests, Function Invocations, AI Gateway, and v0 usage) via zero-window browser session sync (with 2-hour TTL staleness protection & SSO redirect rejection) plus optional DPAPI-sealed Vercel Access Token REST API verification, complete with official black-and-white triangle brand icon.
- **User-Selectable Web Login Browser Picker (`ego` / `Turbo` / `Chrome` / `Edge` / System Default)**: Replaced forced Turbo launching with a frosted-glass browser chooser modal opening directly in the user's main default profile (zero isolated directories or forced extensions), plus a "Remember my choice" checkbox and Settings dropdown.
- **Minimized Capsule Plan & Sub-Window Pinning**: Pin any specific provider and sub-pool (e.g. `Antigravity · 周限 (Gemini)`) directly from the expanded floating capsule's new pin button, right-click menu on the minimized pill, per-window `📌` button on cards, or Settings dropdown — rendering the authentic `BrandIcon` when shrunk.
- **Burn-Spike Guard & Agent Loop Alert (`alerts.rs`)**: Detects abnormal burn velocity surges (`>= 18%/h` on 5h windows or `>= 6%/h` on weekly windows, 30-min cooldown) and names the top burning local repository from `project_analytics`.
- **Configurable Reset Harvest Alarm (`alerts.rs`)**: Customizable lead hours (`harvestAlarmHours`, default `4h`) and minimum unused threshold (`harvestAlarmMinRemaining`, default `40%`), with optional remote Webhook push.
- **Multi-Account Pool Rollup Strip (`App.tsx`)**: Automatically displays combined average remaining % and the healthiest ready-to-switch account when 2+ percentage-tracked providers are online.
- **Focus Profiles 1-Click Switcher (`Settings.tsx`)**: Switch between `日常写码 / Coding`, `深夜冲刺 / Sprint`, and `极简摸鱼 / Minimal` presets in one click (updating capsule style, smart focus, minimized mode, and warning threshold atomically).
- **30-Day Local Trend Archive & UTF-8 BOM CSV / JSON Export (`telemetry.rs` & `LedgerView.tsx`)**: Extended retention to 30 days (`360` points/window) with 1-click Excel-friendly CSV and JSON ledger export to `Downloads`.

### Fixed
- **Floating Capsule Right-Edge Sliver & Menu Click Hijack**: Disabled right-edge auto-collapse that caused infinite expand/collapse blank-sliver loops on right-anchored capsules, defaulted `capsuleEdgeSnap` to `false`, raised horizontal width ceiling to `1400px` for 12+ apps, and exempted `.mini-pin-menu` from `handleStripPointerDown` drag capture.
- **Two-Row Main Popover Header & Instant Restore Dock Button**: Split `.titlebar` and `.sub-toolbar` in the `412px` popover so the `复盘 / ROI` button is never occluded by right-side action icons; added an automatic `恢复横条 (N)` pill when apps are hidden from the dock bar, and persisted Settings dock app toggles immediately on click.
- **Settings Layout Overlaps & Minimized Pill Visibility**: Refactored long Settings rows into vertical `.setting-stack` layouts, fixed `.q-metric` baseline alignment, removed `24%` ghost fadeout on minimized capsules/open pin menus, and themed `.mini-pin-menu` with CSS variables for light & dark themes.
- **Resilient CI / Release Pipeline**: Decoupled `build-windows` and `build-macos` so GitHub macOS runner queue timeouts never block Windows + `SHA256SUMS.txt` releases from publishing.

## [1.4.0] - 2026-12-23

### Added
- **WSL2 Cross-Subsystem Quota Penetration (`12A` in `wsl.rs`)**: Zero-freeze Win32 Registry (`Lxss`) + bounded `\\wsl.localhost\<Distro>\home\<user>` discovery (zero `wsl.exe` cold-boot spawns) automatically bridges Claude Code, OpenAI Codex, Gemini CLI, and Kimi Code running inside Ubuntu/WSL2 onto the Windows desktop.
- **Project-Level Burn Leaderboard & Prompt Cache Cost-Savings X-Ray (`13A` in `project_analytics.rs`)**: Pure-local, zero-prompt-content numeric counter analysis across recent Claude Code & Codex sessions, ranking Top 6 token-consuming repositories and computing 7-day Prompt Cache hit rates & USD saved.
- **Official Upstream Service Incident Radar (`14A` in `incidents.rs`)**: 5-minute cached polling of official Anthropic, OpenAI, Cursor, GitHub Copilot, and DeepSeek Statuspage feeds, illuminating an instant `⚠ 官方异常 / Outage` badge during upstream incidents so developers distinguish platform outages from personal rate-limits.
- **1-Click IDE Bottom Status Bar Companion & Terminal Prompt Bridge (`15A` in `ide_bridge.rs`)**: Installs a zero-dependency status bar companion extension directly into VS Code, Cursor, Windsurf, Trae/Trae CN, Qoder/Qoder CN, and Antigravity (powered by `<0.1ms` in-memory `GET http://127.0.0.1:19321/api/statusbar`), plus `quotatray status --prompt` and a 1-click PowerShell `$PROFILE` prompt snippet.
- **Minimalist 360° Arc Ring Gauge Capsule (`16A` in `MiniCapsule.tsx`)**: CodexBar-inspired concentric SVG circular progress rings (`capsuleStyle: "rings"`) toggleable in 1 click directly on the desktop dock strip, shrinking capsule footprint by ~40%.

## [1.3.0] - 2026-12-23

### Added
- **Full-Auto Silent Hot-Updater (`1A + 2A + 3A` in `updater.rs`)**:
  - Background update check 45 seconds after launch and every 6 hours, enforcing mandatory pure-Rust FIPS 180-4 `SHA256SUMS.txt` verification.
  - Smart dual-mode upgrade: portable single-file `.exe` builds hot-swap in place from `_x64_portable.zip` (atomic `.exe.old` rename + automatic boot cleanup, preserving Windows Run & MCP host paths), while NSIS installed builds run `/S` silently.
- **Direct Antigravity Official Loopback RPC & Alibaba Bailian Triple-Layer Rate-Limit Truth (`4A`)**:
  - `antigravity.rs` now connects directly to the active local `LanguageServer` (`~/.gemini/antigravity/daemon/hub_*.json` -> `RetrieveUserQuotaSummary` & `GetUserStatus`) in `<15ms` for zero-drift real-time quotas, including Proto3 omitted-zero (`remainingFraction == 0`) detection and offline snapshot freshness protection.
  - Multi-browser (`Turbo`, `ego-browser`, `Chrome`, `Edge`) + multi-profile (`Default`, `Profile 1..6`) silent syncing across full DOM + iframes, semantic `"剩余 %"` vs `"已用 %"` disambiguation, explicit `"已限流"` banner detection, live Alibaba Bailian Coding Plan `HTTP 429` API probe, and a 2-hour TTL staleness circuit breaker so expired caches never fake full quota.
- **7-Day Persistent Usage Ledger, Subscription ROI Audit & Desensitized PNG Share Card (`6A + 10A + 11A`)**:
  - New `复盘 / ROI` drawer (`LedgerView.tsx` + `telemetry.rs`) with 24h / 7d burn trend curves, 7-day rate-limit counter, automatic subscription ROI grading (`High ROI` / `Healthy` / `Underused`), optional monthly cost & billing day reminders, multi-account side-by-side monitoring, remote Webhook push (`webhook.rs` for Feishu / DingTalk / WeCom / Bark / Slack / Discord), and 1-click Retina desensitized PNG equipment card export.
- **Zero-White-Border Win11 Frameless Glass, Magnetic Edge Auto-Hide & Click-Through HUD (`9A` + `8A`)**:
  - Eliminated Windows 11 DWM 1px white border and corner halo on transparent rounded/circular windows via `DwmSetWindowAttribute` (`DWMWA_BORDER_COLOR = DWMWA_COLOR_NONE`, `DWMWCP_DONOTROUND`), `.shadow(false)`, transparent WebView2 background, and `background-clip: padding-box`.
  - Added `8px` magnetic screen-edge auto-hide sliver, OS-level click-through transparent HUD lock (`WS_EX_TRANSPARENT`), fullscreen game/presentation smart auto-hide (`SHQueryUserNotificationState`), and instant rate-limit unblock recovery notifications (`8A`).
- **23+ First-Class AI Channels (`7A`)**: Added built-in support and vector brand marks for **Claude Web (`claude.ai`)**, **Windsurf**, **Zhipu GLM Coding Plan**, **MiniMax Coding Plan**, **DeepSeek**, **SiliconFlow**, and **OpenRouter**.

## [1.1.0] - 2026-12-10

### Added & Changed
- **Explicit Whitelist App Picker (`+ 应用 / + Apps`)**:
  - Replaced blacklist auto-discovery clutter with clean **Whitelist Mode** (`enabledApps` defaults to `["antigravity"]`), eliminating unchosen `127.0.0.1` local gateway ports and empty placeholder cards.
  - Added 1-click `+ 应用` header button opening the visual App Picker, plus per-card `×` quick-hide button and zero-gap intrinsic dock shrinking.
- **Web & Always-On Agent Quotas (`ChatGPT & Dots`, `Grok / Grok Bot`, `Meta Muse`)**:
  - Added built-in authenticated WebView login & silent background session sync for **`chatgpt.com` (ChatGPT Web & OpenAI `dots` shared 5h/weekly pools)**, **`grok.com` (SuperGrok / Grok Bot weekly usage pool & rolling rate-limits)**, and **`muse.ai` (Meta Muse weekly token pool & bonus credits)** without exposing Tauri IPC to external pages.
- **Strict Cycle-Reset Bar vs Credits-Only Display Law**:
  - Time-window resetting pools (`5h` / `2h` / `weekly`) display percentage progress bars + Pace Tick + reset countdowns.
  - Credits / Points / Balance platforms (`Qoder`, `Trae`, `WorkBuddy`, `OpenRouter`, `New-API`, prepaid/bonus credits) display **ONLY remaining points/credits (`1610 积分`)** with zero percentage bar on both cards and the desktop dock strip.

## [1.0.1] - 2026-12-10

### Added & Improved
- **Visual App Selector & Zero-Gap Intrinsic Dock Bar**:
  - Choose exactly which apps appear on the desktop Dock/Tab Bar (`标签栏显示的应用`, with 1-click `全选 / All` & `仅百分比 / Quota %` quick filters, plus right-click any icon on the bar to hide it instantly) and in the main panel (`主面板监控与显示的应用`).
  - Unchecked apps are completely omitted from the DOM and `.dock-strip` shrinks intrinsically (`width: max-content` + `ResizeObserver` window hug) with **0px of empty placeholder space**.
  - Eliminated Blink `:root { color-scheme: dark }` opaque `#121212` canvas backdrop on Windows WebView2 transparent dark-glass windows.
- **Authentic Official App Icons + Windows Native Installed Icon Extractor (`app_icons.rs` & `BrandIcon.tsx`)**:
  - Automatically extracts pixel-authentic native desktop icons from locally installed Windows shortcuts/apps (`Antigravity`, `Claude`, `Trae`, `Qoder`, `WorkBuddy`, `ZCode`, `Cursor`) at runtime via Win32 `SHGetFileInfoW` + 32-bit ARGB DIB rendering (zero copyrighted bitmaps stored in repo).
  - Completely redesigned all 17 built-in vector brand marks to match official silhouettes (`Antigravity` rainbow arch, `Trae` pixel-visor, `Qoder` interlocking Q-loop, `WorkBuddy` cat-ear robot, `ZCode` 3D ribbon `Z`, `Cursor` 3D cube, `OpenAI/Codex` 6-loop knot, `DeepSeek` whale, etc.).

## [1.0.0] - 2026-12-10

### Added
- **Windows DPAPI Credential Vault (`dpapi.rs`)**: Transparent OS-bound encryption (`CryptProtectData` / `CryptUnprotectData` in `crypt32.dll`) for all user-configured API keys and IDE session tokens in `~/.quotatray/config.json` (zero plaintext secrets on disk; automatic seamless migration from v0.3 plaintext configs; `0600` owner-only permissions on macOS/Unix).
- **GitHub Releases 1-Click Online Updater with SHA-256 Verification (`updater.rs`)**: In-app update checker & 1-click installer in Settings + background titlebar update pill (`↑ vX.Y.Z`), verifying downloaded installers against `SHA256SUMS.txt` via built-in FIPS 180-4 SHA-256 before execution.
- **macOS (`aarch64` Apple Silicon + `x86_64` Intel) & Windows (`x64`) Cloud Build Matrix**:
  - Added macOS Menu Bar `ActivationPolicy::Accessory` mode, top-menubar vs bottom-taskbar smart popover anchoring, and `macOSPrivateApi` transparent frosted-glass support.
  - Upgraded `.github/workflows/ci.yml` and `.github/workflows/release.yml` to build, test, checksum, and publish Windows (`.exe`, `.msi`, `portable.zip`) and macOS (`aarch64.dmg`, `x64.dmg`, `.app.zip`) bundles automatically.

## [0.3.1] - 2026-12-10

### Performance (100x+ Local Refresh & Concurrent Network Engine)
- **Two-Tier Fast Local Refresh (`fetch_local_fast` & `quotatray status --fast`)**: Decoupled local `mtime` file watcher updates (`Antigravity`, `Claude statusLine`, `Codex` JSONL, `Trae`, `Qoder`, `ZCode`, `WorkBuddy`) from remote WAN polling, cutting local quota refresh latency from `~1,380 ms` to `< 2 ms` in-daemon (`~12 ms` CLI process total — **>100x faster**) with zero network sockets and zero child-process spawns.
- **Concurrent New-API & Memoized Local Gateways**: Parallelized `/dashboard/billing/subscription` + `/usage` via `tokio::join!` (1 RTT instead of 2), memoized local gateway endpoint capabilities (`30m` TTL + concurrent first probe), memoized `cc-switch.db` SQLite scans by `(mtime, size)`, and added a 15-minute TTL cache for `gh auth token`.

### Fixed & Hardened
- **Context-Aware Secret Scrubber (`redact_secrets`)**: Upgraded from whitespace-only token splitting to a full $O(N)$ context- & substring-aware scanner that scrubs secrets inside JSON payloads, URL query parameters, `Bearer` / `Cloud-IDE-JWT` headers, and GitHub PATs (`proptest`-verified).
- **Expired Rolling Window Decay Invariant**: Local rolling windows (`5h` / `weekly`) whose `resets_at <= now` now deterministically decay to `0% used` (`100% remaining`) instead of showing stale pre-reset warnings.
- **HTTP-200 Business Envelope Error Interception**: Catches MiniMax (`base_resp.status_code != 0`), Zhipu GLM, Trae, and Qoder HTTP-200 auth/quota errors instead of silently rendering empty connected cards.
- **Order-Invariant `cc-switch` IDs & Cooldown Protection**: Replaced index-dependent `ccswitch:{idx}` IDs with deterministic FNV-1a URL hashes (`ccswitch:{hash8}`) and wired `cc-switch` relays into `StabilityCache` 429 cooldowns.
- **Desktop Dock Strip Drag Persistence & Click Reliability**: Added a dedicated 6-dot drag grip (`.dock-grip`), separated `data-tauri-drag-region` from clickable `.dock-slot` buttons on Windows WebView2, persisted `capsuleX`/`capsuleY` coordinates across restarts, and clamped off-screen positions across multi-monitor unplug events.
- **Smooth Threshold Editing**: Fixed Settings numeric inputs snapping back mid-Backspace when clearing digits.

## [0.3.0] - 2026-12-10

### Added
- **True-Transparent Frosted Glass Skins**: Added `Obsidian Glass` (`暗晶毛玻璃`) and `Frost Glass` (`白霜毛玻璃`) alongside `Antigravity Dark`, `Claude Light`, `Claude Dark`, and `System` auto-follow, with pointer-tracking 1px specular glass rims.
- **16+ Full-Color Vector Squircle Brand Badges (`BrandIcon.tsx`)**: Bespoke SVG brand badges for Antigravity, Claude, Codex/OpenAI, Trae, Qoder, Zhipu GLM/ZCode, Kimi, MiniMax, WorkBuddy/CodeBuddy, Cursor, GitHub Copilot, Gemini, DeepSeek, SiliconFlow, OpenRouter, and New-API/cc-switch relays.
- **Multi-Agent Horizontal / Vertical Desktop Dock Strip (`MiniCapsule.tsx`)**:
  - Displays up to 6 active AI quota badges simultaneously with adaptive window sizing (`resize_capsule` IPC).
  - Supports 1-click **Horizontal ↔ Vertical** orientation flip.
  - Added **Coding Anti-Block Ghost Dodge** (`capsuleGhost`): automatically fades to `24%` opacity when hovered so it never blocks editor code.
- **1-Click `Remaining %` vs `Used %` & `中 / EN` Bilingual Switch**: Instant header pills and settings toggles for battery-style **Remaining %** vs **Used %** and **Simplified Chinese (`简体中文`) ↔ `English` (`Auto` system-follow)**, hot-swapping the tray context menu, dock strip, and popover labels in 0ms.
- **New Domestic AI IDE Channels**:
  - **Zhipu ZCode** (`~/.zcode/v2` Coding Plan cache & local credential discovery).
  - **Tencent WorkBuddy / CodeBuddy** (`~/.workbuddy-ai/workbuddy.db` & `~/.codebuddy` read-only detection + Bearer Token monthly Credits API).

## [0.2.0] - 2026-12-10

### Added
- **Antigravity & Claude Minimalist Design System**: 380×520 frameless tray popover, **Pace Tick** elapsed-time reference markers on every timed quota bar, and slide-over settings drawer.
- **14 Local & Cloud Quota Channels**: Antigravity dual-pool (`<1ms` local snapshot), Trae / Trae CN, Qoder / Qoder CN, Claude Code (`statusLine` + OAuth + `ANTHROPIC_BASE_URL` upstream penetration), OpenAI Codex (OAuth `refresh_token` + 64 KB tail scan + gateway detection), Cursor, GitHub Copilot, Gemini CLI, Zhipu GLM Coding Plan, MiniMax Coding Plan, Kimi Code, `cc-switch.db` read-only auto-discovery, New-API/One-API relays, and DeepSeek/SiliconFlow/OpenRouter/Moonshot balances.
- **7×24h Stability Engine**: Bounded 48-entry `StabilityCache` with Stale-While-Revalidate fallback, HTTP `429 Retry-After` exponential backoff, 15s per-provider hard timeout watchdog, 25s idle socket eviction across sleep/wake, zero-handle 1.5s `mtime` watcher, self-healing WebView window recreation, and 0% CPU when hidden.
- **Dual-Mode Single Binary**: Win32 `AttachConsole` support so `quotatray status` and `quotatray status --json` work directly from PowerShell / Windows Terminal in Release builds.

### Removed
- Removed all non-essential chat transcript browsing and invasive hook-rewriting modules to keep QuotaTray 100% focused on fast, compact, read-only quota monitoring.

## [0.1.0] - 2026-12-09

### Added
- Initial Tauri 2 + Rust + React 19 Windows system tray prototype.
