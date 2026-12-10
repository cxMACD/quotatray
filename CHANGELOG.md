# Changelog

All notable changes to **QuotaTray** are documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/).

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
