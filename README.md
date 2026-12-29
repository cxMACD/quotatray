# QuotaTray

[![License: MIT](https://img.shields.io/badge/License-MIT-3b82f6.svg)](LICENSE)
[![Platform: Windows & macOS](https://img.shields.io/badge/Platform-Windows%2010%2F11%20%7C%20macOS-0078d4.svg)](#installation)
[![Release: v1.5.0](https://img.shields.io/badge/Release-v1.5.0-10b981.svg)](CHANGELOG.md)
[![Built with Tauri 2 & Rust](https://img.shields.io/badge/Tauri%202-Rust%20%2B%20React%2019-f97316.svg)](src-tauri/Cargo.toml)
[![Bug Feedback](https://img.shields.io/badge/Bug%20Feedback-342175320%40qq.com-ec4899.svg)](mailto:342175320@qq.com)

<p align="center">
  <strong>English</strong> · <a href="README.zh-CN.md"><strong>简体中文</strong></a> · <a href="README.ja.md"><strong>日本語</strong></a>
</p>

![QuotaTray v1.1 Showcase](docs/screenshot.png)

---

## 🌍 Overview · 项目简介 · プロジェクト概要

### 🇺🇸 English
**QuotaTray** is a fast, compact (`~5 MB`), frosted-glass local AI quota & Coding Plan monitor for **Windows & macOS** (MIT licensed, Tauri 2 + Rust). It tracks **20+ AI coding assistants, web agents, Coding Plans, and API balances** — including **Antigravity**, **ChatGPT & OpenAI Dots**, **xAI Grok / Grok Bot**, **Meta Muse**, **Claude Code**, **OpenAI Codex**, **Cursor**, **GitHub Copilot**, **Gemini CLI**, **Trae**, **Qoder**, **WorkBuddy**, **ZCode**, **Volcengine Ark**, **Alibaba Bailian**, **Zhipu GLM**, **MiniMax**, and **Kimi Code** — from a `388 × 540` frosted-glass tray popover (`Alt+Q`) and a zero-gap **Whitelist Horizontal / Vertical Desktop Dock Strip**.
- **100% Local & Read-Only**: Zero cloud servers, zero telemetry, Windows DPAPI hardware/OS-bound credential encryption, and zero-window silent browser session syncing.

### 🇨🇳 简体中文 ([阅读完整中文文档 →](README.zh-CN.md))
**QuotaTray** 是一款**及时 · 小巧（`~5 MB`）· 丝滑 · 久跑不死**的 Windows & macOS 真透明毛玻璃本地 AI 额度监控器（MIT 开源，Tauri 2 + Rust 构建）。通过 `388 × 540` 毛玻璃托盘悬浮面板（`Alt+Q`）与**白名单自选横竖双形态桌面胶囊标签栏**，一站式实时监控 **20+ 国内外 AI 编程工具、常驻智能体、Coding Plan 与 API 余额**（**Antigravity 反重力**、**ChatGPT & Dots**、**Grok / Grok Bot**、**Meta Muse**、**火山方舟 Coding Plan**、**阿里云百炼**、**Claude Code**、**Codex**、**Trae**、**Qoder**、**WorkBuddy**、**智谱 ZCode / GLM**、**MiniMax**、**Kimi Code**、**Cursor**、**Copilot** 等）。
- **白名单纯净自选 & 零弹窗静默同步**：勾选谁才显示谁，取消勾选即 0 像素彻底移除；周期重置类显示进度条与时间刻度，积分类仅纯净显示剩余积分；支持后台无窗口直接调取现有浏览器登录凭证、Windows DPAPI 系统级加密落盘与 SHA-256 校验一键在线升级。

### 🇯🇵 日本語 ([日本語の完全版ドキュメントを読む →](README.ja.md))
**QuotaTray** は、**Windows & macOS** 向けに設計された軽量（約 `5 MB`）・高速・すりガラス調（Frosted Glass）のローカル AI クォータ＆Coding Plan モニターです（MIT ライセンス、Tauri 2 + Rust 製）。`388 × 540` のすりガラス調トレイポップオーバー（`Alt+Q`）と、余白ゼロの**ホワイトリスト式 縦横切り替えデスクトップ・ドックバー**から、**20 種類以上の AI コーディング支援ツール・常駐 Web エージェント・Coding Plan・API 残高**（**Antigravity**、**ChatGPT & OpenAI Dots**、**xAI Grok / Grok Bot**、**Meta Muse**、**Claude Code**、**OpenAI Codex**、**Cursor**、**GitHub Copilot**、**Gemini CLI**、**Trae**、**Qoder**、**WorkBuddy**、**ZCode**、**Volcengine Ark**、**Alibaba Bailian**、**GLM / MiniMax / Kimi** など）を一元監視できます。
- **100% ローカル直結＆プライバシー重視**：外部中継サーバーなし・テレメトリゼロ。選択したアプリのみを表示するホワイトリスト方式、周期リセット型（進捗バー）とクレジット型（残ポイント数値のみ）の明確な分離、既存ブラウザのログインセッションからのバックグラウンド無窓同期、Windows DPAPI 暗号化保管に対応しています。

---

## ✨ Key Highlights (v1.5.0)

- **Vercel Usage & AI Plan + User-Selectable Login Browser (`ego` / `Chrome` / `Edge` / `Turbo`)**: Tracks `vercel.com/~/usage` included credits, bandwidth, AI Gateway & v0 usage (plus optional DPAPI-sealed Vercel Access Token); clicking `Open Web ↗` now asks which installed browser to launch in its default profile instead of forcing a single browser.
- **Pinned Minimized Capsule, Focus Profiles & Smart Alerts**: Pin any exact provider/sub-pool to the shrunk capsule directly from the dock bar's pin button, right-click menu, card `📌`, or Settings; switch between `Coding / Sprint / Minimal` focus profiles; protect quotas with Burn-Spike Guard (naming the top burning repo) and configurable Reset Harvest Alarms.
- **Multi-Account Pool Rollup & 30-Day CSV/JSON Export**: Combined pool average & healthiest account banner above cards, plus 30-day trend retention with 1-click Excel-compatible UTF-8 BOM CSV & JSON ledger export.
- **Silent SHA-256 Hot-Update (`1A + 2A + 3A`)**: Built-in background auto-updater (45s after launch + every 6 hours) with mandatory pure-Rust FIPS 180-4 `SHA256SUMS.txt` verification, dual-mode in-place `.exe` hot-swap for portable users (preserving Windows Run & MCP paths) and `/S` silent upgrade for NSIS users.
- **Direct Official Real-Time Loopback RPC & Rate-Limit Truth (`4A`)**: Connects directly to Antigravity's local `LanguageServer` (`RetrieveUserQuotaSummary`) for `<15ms` zero-drift official quotas, pairs multi-browser (`Turbo`, `ego-browser`, `Chrome`, `Edge`) multi-profile console syncing with a live Alibaba Bailian `HTTP 429` rate-limit probe, and enforces a 2-hour TTL staleness circuit breaker so expired caches never fake full quota.
- **7-Day Usage Ledger, Subscription ROI Audit & Desensitized Share Card (`6A + 10A + 11A`)**: Local 24h / 7d burn trend curves, 7-day rate-limit counter, automatic subscription value grading (`High ROI` / `Healthy` / `Underused`), multi-account side-by-side monitoring, remote Webhook alerts (Feishu / DingTalk / WeCom / Bark / Discord / Slack), and 1-click Retina desensitized PNG equipment share card.
- **Zero-White-Border Win11 Glass, Magnetic Edge Auto-Hide & Click-Through HUD (`9A` + `8A`)**: Native Win32 `DwmSetWindowAttribute` frameless glass with zero DWM white halo, magnetic `8px` screen-edge auto-hide sliver, OS-level click-through transparent HUD lock, fullscreen game/presentation auto-hide, and instant rate-limit unblock recovery alarms.
- **23+ Built-In AI Channels (`7A`)**: Expanded first-class support for **Claude Web (`claude.ai`)**, **Windsurf**, **Zhipu GLM Coding Plan**, **MiniMax Coding Plan**, **DeepSeek**, **SiliconFlow**, **OpenRouter**, **Antigravity**, **ChatGPT & Dots**, **Grok**, **Meta Muse**, **Alibaba Bailian**, **Volcengine Ark**, **Claude Code**, **Codex**, **Cursor**, **Copilot**, **Gemini CLI**, **Trae**, **Qoder**, **WorkBuddy**, **ZCode**, and **Kimi Code** — plus built-in local `quotatray mcp` stdio server.

## Supported Providers (20+ Channels)

| Category | Provider | Extraction Mechanism |
|---|---|---|
| **AI IDEs** | **Antigravity (2.0 / IDE / CLI)** | `<1ms` local dual-pool (`Gemini` & `Claude & GPT`) 5h/weekly reader + smart usable-pool dock priority |
| | **Trae / Trae CN / SOLO** | Local entitlement detection + `Cloud-IDE-JWT` for remaining Fast Requests / Credits |
| | **Qoder / Qoder CN** | Local status reader + PAT / Session Token for remaining `Big Model Credits` |
| | **Zhipu ZCode** | Reads `~/.zcode/v2` Coding Plan cache & credentials (`bigmodel.cn` / `z.ai`) |
| | **WorkBuddy / CodeBuddy** | Reads `~/.workbuddy-ai` & `~/.codebuddy` state + Bearer Token remaining Credits |
| | **Cursor** | Local session / token → `GetCurrentPeriodUsage` & `usage-summary` |
| | **GitHub Copilot** | Local Copilot token or `gh auth token` → monthly Premium Interactions |
| **Web & Always-On Agents** | **ChatGPT & OpenAI Dots** | Zero-window silent browser session sync (`/backend-api/wham/usage`) + local Codex shared pool |
| | **xAI Grok / Grok Bot** | Zero-window silent browser session sync (`/rest/rate-limits` & weekly shared pool) |
| | **Meta Muse (`muse.ai`)** | Silent browser session sync for weekly refreshing token pool (`100M` / `500M` / `3B`) & bonus credits |
| **Coding CLIs** | **Claude Code** | Zero-API `statusLine` pipe, OAuth `/api/oauth/usage`, plus automatic `ANTHROPIC_BASE_URL` upstream routing |
| | **OpenAI Codex** | ChatGPT OAuth (`refresh_token` renewal), $O(1)$ 64 KB session tail reader & `config.toml` routing |
| | **Gemini CLI** | `~/.gemini/oauth_creds.json` → Code Assist `retrieveUserQuota` |
| **Coding Plans** | **Volcengine Ark (火山方舟 Coding Plan)** | Zero-window silent console sync (5h / weekly / monthly) **or** pure-Rust `HMAC-SHA256` signed `ListSeatInfoUsages` OpenAPI (`AK:SK`) |
| | **Alibaba Bailian (阿里云百炼 Token/Coding Plan)** | Console subscription sync **or** official `bl usage coding-plan --output json` CLI |
| | **Zhipu GLM (`bigmodel.cn` / `z.ai`)** | `/api/monitor/usage/quota/limit` → 5h & weekly token windows + MCP monthly quota |
| | **MiniMax (`minimaxi.com` / `minimax.io`)** | `/v1/api/openplatform/coding_plan/remains` → 5h & weekly windows |
| | **Kimi Code** | `~/.kimi/credentials/kimi-code.json` or token → `api.kimi.com/coding/v1/usages` |
| **API Balances** | **New-API / DeepSeek / SiliconFlow / OpenRouter / Moonshot** | Official real-time remaining balance endpoints + triple-deduplicated `cc-switch` discovery |

## Installation

Download the latest release from [**GitHub Releases**](../../releases/latest):

| Package | Platform | Recommended For |
|---|---|---|
| `QuotaTray_1.5.0_x64-setup.exe` | Windows 10/11 x64 (~5.2 MB) | Standard Windows desktop installation (NSIS) |
| `QuotaTray_1.5.0_x64_portable.zip` | Windows 10/11 x64 (~4.3 MB) | Zero-install portable single `.exe` |
| `QuotaTray_1.5.0_x64_en-US.msi` | Windows 10/11 x64 (~6.6 MB) | Enterprise / GPO MSI deployment |
| `QuotaTray_1.5.0_aarch64.dmg` | macOS Apple Silicon (M1–M4) | macOS Menu Bar & Dock Strip installer |
| `QuotaTray_1.5.0_x64.dmg` | macOS Intel (`x86_64`) | macOS Intel Menu Bar installer |

> Press **`Alt+Q`** anytime to summon or hide the frosted-glass quota popover.

## Dual-Mode CLI & Desktop

```powershell
quotatray                 # Launch frosted-glass tray monitor & desktop dock strip
quotatray status          # Full live quota table in terminal (with silent browser sync)
quotatray status --fast   # Instant (<15ms, >100x faster) zero-network local + hot-cache readout
quotatray status --json   # Emit structured JSON for scripts / status bars
```

## Privacy & Clean-Room MIT Architecture

- **100% Local**: No QuotaTray cloud server, zero telemetry, zero chat-history indexing.
- **Strictly Read-Only**: External IDE/CLI databases and browser sessions are read without mutating or locking user files.
- **OS-Bound Credential Encryption**: User-entered API keys and tokens are encrypted on disk via **Windows DPAPI (`CryptProtectData`)** (`0600` on macOS/Unix).
- **SHA-256 Verified In-App Updates**: 1-click GitHub Releases updater verifies installers against `SHA256SUMS.txt` (FIPS 180-4 SHA-256) prior to execution.
- **Automatic Secret Redaction**: All error strings and CLI outputs scrub `sk-*`, JWTs, `Bearer` headers, and URL/JSON secrets.

## Bug Reports & Contact · 问题反馈 · バグ報告・お問い合わせ

Found a bug, quota parsing discrepancy, or want a new AI platform supported? / 遇到任何 Bug 或适配建议？ / バグ報告や新プラットフォーム対応のご要望はこちら：
- **Email**: [**342175320@qq.com**](mailto:342175320@qq.com)
- **GitHub Issues**: [Open an Issue](../../issues/new/choose)

## License

MIT
