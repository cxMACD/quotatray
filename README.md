# QuotaTray

[![License: MIT](https://img.shields.io/badge/License-MIT-3b82f6.svg)](LICENSE)
[![Platform: Windows & macOS](https://img.shields.io/badge/Platform-Windows%2010%2F11%20%7C%20macOS-0078d4.svg)](#installation)
[![Release: v1.1.0](https://img.shields.io/badge/Release-v1.1.0-10b981.svg)](CHANGELOG.md)
[![Built with Tauri 2 & Rust](https://img.shields.io/badge/Tauri%202-Rust%20%2B%20React%2019-f97316.svg)](src-tauri/Cargo.toml)
[![Bug Feedback](https://img.shields.io/badge/Bug%20Feedback-342175320%40qq.com-ec4899.svg)](mailto:342175320@qq.com)

**Fast, compact, frosted-glass local AI quota monitor for Windows & macOS (MIT).**
Track **20+ AI coding plans, web agents, IDEs, CLIs, and API balances** — **Antigravity**, **ChatGPT & OpenAI Dots**, **xAI Grok / Grok Bot**, **Meta Muse**, **Volcengine Ark Coding Plan (火山方舟)**, **Alibaba Bailian Token/Coding Plan (阿里云百炼)**, **Trae / Trae CN**, **Qoder / Qoder CN**, **Zhipu ZCode**, **Tencent WorkBuddy / CodeBuddy**, **Claude Code**, **OpenAI Codex**, **Cursor**, **GitHub Copilot**, **Gemini CLI**, **Zhipu GLM / MiniMax / Kimi Coding Plans**, and **DeepSeek / SiliconFlow / OpenRouter / Moonshot** — from a `388 × 540` frosted-glass tray popover and a zero-gap **Whitelist Horizontal / Vertical Desktop Dock Strip**.

[简体中文](README.zh-CN.md)

![QuotaTray v0.3 Showcase](docs/screenshot.png)

## Why QuotaTray v0.3

- **True Frosted Glass & Warm Minimal Skins**: 5 instant-switch skins (`Obsidian Glass`, `Frost Glass`, `Antigravity Dark`, `Claude Light`, `Claude Dark`) + `System` auto-follow, crafted with bespoke full-color squircle brand badges and pointer-tracking 1px specular glass rims.
- **Multi-Agent Horizontal / Vertical Dock Strip + Coding Ghost Dodge**: View up to 6 active AI quotas side-by-side (`Horizontal`) or docked along your monitor edge (`Vertical`). Hovering over the strip automatically fades it to **24% ghost opacity** so it never blocks code in your editor.
- **1-Click `Remaining %` vs `Used %` + `中 / EN` Instant Language Switch**: Switch effortlessly between battery-style **Remaining %** and cumulative **Used %**, and toggle **`简体中文` ↔ `English`** (`Auto` system-follow supported) in 0ms across the popover, dock strip, and system tray menu.
- **Timely (`<1s` Local Sync)**: Watches local quota files (`Antigravity` dual-pool snapshot, Claude `statusLine`, Codex 64 KB log tail) via zero-handle `mtime` checks so bars update within 1 second of every turn.
- **7×24h Rock-Solid Stability**: Per-provider 15s hard watchdogs, 25s idle socket eviction across Windows sleep/wake, HTTP `429 Retry-After` exponential backoff, Stale-While-Revalidate local cache, self-healing WebView windows, and **0% CPU** when hidden to tray.

## Supported Providers (16+ Channels)

| Category | Provider | Extraction Mechanism |
|---|---|---|
| **AI IDEs** | **Antigravity (2.0 / IDE / CLI)** | Zero-latency (`<1ms`) local snapshot reader for `Gemini` & `Claude & GPT` 5h/weekly pools + token/USD cycle breakdown |
| | **Trae / Trae CN / SOLO** | Auto-reads local entitlement state; supports `Cloud-IDE-JWT` for live Pro Fast Requests & Extra Packs |
| | **Qoder / Qoder CN** | Auto-detects login state; supports PAT / Session Token for live `Big Model Credits` |
| | **Zhipu ZCode** | Auto-reads `~/.zcode/v2` Coding Plan cache & credentials (`bigmodel.cn` / `z.ai`) |
| | **WorkBuddy / CodeBuddy** | Auto-detects `~/.workbuddy-ai/workbuddy.db` & `~/.codebuddy`; supports Bearer Token for monthly Credits |
| | **Cursor** | Auto-reads local plaintext JWT or pasted Session Token → `GetCurrentPeriodUsage` & `usage-summary` |
| | **GitHub Copilot** | Local Copilot plugin login or `gh auth token` → monthly Premium Interactions / Chat / Completions |
| **Coding CLIs** | **Claude Code** | Zero-API `statusLine` telemetry pipe, OAuth `/api/oauth/usage`, plus **automatic upstream routing** via `ANTHROPIC_BASE_URL` |
| | **OpenAI Codex** | ChatGPT OAuth (with `refresh_token` renewal), $O(1)$ 64 KB log tail scan, plus `config.toml` gateway routing |
| | **Gemini CLI** | `~/.gemini/oauth_creds.json` → Code Assist `retrieveUserQuota` |
| **Coding Plans** | **Zhipu GLM (`bigmodel.cn` / `z.ai`)** | `/api/monitor/usage/quota/limit` → 5h & weekly token windows + MCP tool quota |
| | **MiniMax (`minimaxi.com` / `minimax.io`)** | `/v1/api/openplatform/coding_plan/remains` → 5h & weekly prompt windows |
| | **Kimi Code** | `~/.kimi/credentials/kimi-code.json` or token → `api.kimi.com/coding/v1/usages` |
| **Gateways & Balances** | **cc-switch & Local Gateways** | Read-only discovery of `~/.cc-switch/cc-switch.db` upstreams + live latency/model health for `FreeLLMAPI` / `magpie` |
| | **New-API / One-API Relays** | `/v1/dashboard/billing/subscription` & `/usage` |
| | **DeepSeek / SiliconFlow / OpenRouter / Moonshot** | Official real-time balance APIs |

## Installation

Download the latest release from [**GitHub Releases**](../../releases/latest):

| Package | Platform | Recommended For |
|---|---|---|
| `QuotaTray_1.1.0_x64-setup.exe` | Windows 10/11 x64 (~5.2 MB) | Standard Windows desktop installation (NSIS) |
| `QuotaTray_1.1.0_x64_portable.zip` | Windows 10/11 x64 (~4.3 MB) | Zero-install portable single `.exe` |
| `QuotaTray_1.1.0_x64_en-US.msi` | Windows 10/11 x64 (~6.6 MB) | Enterprise / GPO MSI deployment |
| `QuotaTray_1.1.0_aarch64.dmg` | macOS Apple Silicon (M1–M4) | macOS Menu Bar & Dock Strip installer |
| `QuotaTray_1.1.0_x64.dmg` | macOS Intel (`x86_64`) | macOS Intel Menu Bar installer |

> Windows 10/11 includes the WebView2 runtime out of the box. Press **`Alt+Q`** anytime to summon or hide the frosted-glass quota popover.

## Dual-Mode CLI & Desktop

```powershell
quotatray                 # Launch frosted-glass tray monitor & desktop dock strip
quotatray status          # Full live quota table in terminal
quotatray status --fast   # Instant (<15ms, >100x faster) zero-network local + hot-cache readout
quotatray status --json   # Emit structured JSON for scripts / status bars
```

## Privacy & Clean-Room MIT Architecture

- **100% Local**: No QuotaTray cloud server, zero telemetry, zero chat-history indexing.
- **Strictly Read-Only**: External IDE/CLI databases (`cc-switch.db`, `workbuddy.db`, `state.vscdb`, `storage.json`) are opened read-only with a 150ms busy timeout and closed immediately.
- **OS-Bound Credential Encryption**: User-entered API keys and IDE tokens are automatically encrypted on disk via **Windows DPAPI (`CryptProtectData`)** (and `0600` owner-only permissions on macOS/Unix).
- **Verified In-App Updates**: 1-click GitHub Releases updater verifies downloaded installers against `SHA256SUMS.txt` (FIPS 180-4 SHA-256) before launching.
- **Automatic Secret Redaction**: Any error message or log output automatically scrubs tokens (`sk-*`, JWTs, `Bearer` headers, URL/JSON secrets).

## Bug Reports & Contact

Found a bug, quota parsing discrepancy, or want a new AI platform supported?
- **Email Feedback**: [**342175320@qq.com**](mailto:342175320@qq.com)
- **GitHub Issues**: [Open an Issue](../../issues/new/choose)

## License

MIT
