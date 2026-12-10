# QuotaTray

[![License: MIT](https://img.shields.io/badge/License-MIT-3b82f6.svg)](LICENSE)
[![Platform: Windows & macOS](https://img.shields.io/badge/Platform-Windows%2010%2F11%20%7C%20macOS-0078d4.svg)](#安装与下载)
[![Release: v1.1.0](https://img.shields.io/badge/Release-v1.1.0-10b981.svg)](CHANGELOG.md)
[![Built with Tauri 2 & Rust](https://img.shields.io/badge/Tauri%202-Rust%20%2B%20React%2019-f97316.svg)](src-tauri/Cargo.toml)
[![Bug 反馈邮箱](https://img.shields.io/badge/Bug%20%E5%8F%8D%E9%A6%88-342175320%40qq.com-ec4899.svg)](mailto:342175320@qq.com)

**及时 · 小巧 · 丝滑 · 久跑不死的 Windows & macOS 毛玻璃本地 AI 额度监控器（MIT 开源）。**
一个 `388 × 540` 真透明毛玻璃托盘悬浮窗 + **白名单自选横竖双形态桌面胶囊标签栏**（`Alt+Q`），一站式监控 **20+ 国内外 AI 编程工具、网页常驻智能体、Coding Plan 与 API 余额**：**Antigravity（反重力）**、**ChatGPT & OpenAI Dots**、**xAI Grok / Grok Bot**、**Meta Muse**、**火山方舟 Coding Plan**、**阿里云百炼 Token/Coding Plan**、**Trae / Trae CN**、**Qoder / Qoder CN**、**智谱 ZCode**、**腾讯 WorkBuddy / CodeBuddy**、**Claude Code**、**OpenAI Codex**、**Cursor**、**GitHub Copilot**、**Gemini CLI**、**智谱 GLM / MiniMax / Kimi 编程套餐** 及 **DeepSeek / 硅基流动 / OpenRouter / Moonshot**。

[English](README.md)

![QuotaTray v0.3 截图](docs/screenshot.png)

## v0.3 核心亮点

- **1. 真透明毛玻璃与大师级质感皮肤**：内置 **暗晶毛玻璃（Obsidian Glass）**、**白霜毛玻璃（Frost Glass）**、**反重力深色（Antigravity Dark）**、**Claude 暖白（Claude Light）**、**Claude 暖黑（Claude Dark）** 五套皮肤及跟随系统模式；全套 16+ 专属圆角全彩品牌矢量徽章 + 鼠标跟随 1px 玻璃边缘微光。
- **2. 横竖双形态多图标胶囊条 + 编码幽灵避让**：桌面常驻胶囊条最多同屏并排展示 **6 个活跃 AI 剩余电量图标**，支持一键 **横向胶囊条 ↔ 纵向侧边条** 翻转；开启**编码防挡幽灵避让**后，鼠标移入自动降至 `24%` 半透明，看清每一行底层代码。
- **3. 中/英双语一键瞬切 + 电量剩余 % / 累计已用 % 切换 + Pace Tick 时间刻度**：标题栏自带 **`EN / 中`** 与 **`剩余 % / 已用 %`** 快捷胶囊按钮，0ms 同步切换主面板、桌面胶囊条与系统托盘右键菜单语言（同时支持设置内选择`跟随系统`）；每条进度槽自带 **Pace Tick 时间基准竖线**。
- **4. 毫秒级及时响应**：零句柄 `mtime` 监听本地快照（反重力双池快照、Claude `statusLine`、Codex 64KB 会话尾字节），每轮对话结束 **1 秒内**托盘圆环、桌面胶囊条与面板同步跳动。
- **5. 7×24h 久跑不死**：单渠道 15 秒硬看门狗熔断、25 秒空闲连接淘汰（睡眠唤醒/切网不假死）、HTTP `429 Retry-After` 指数退避、断网 `Stale Cache` 缓存托底、WebView 崩溃自愈重建、隐藏至托盘 **0% CPU**。

## 支持的 16+ 类额度与余额渠道

1. **Antigravity（反重力 2.0 / IDE / CLI）**：零配置 `<1ms` 秒读本地 `Gemini` 与 `Claude & GPT` 双池 5h / 周限额度、Token 消耗量与折算美元明细。
2. **Trae / Trae CN / TRAE SOLO**：零配置识别本地套餐状态；支持填入 `Cloud-IDE-JWT` 实时监控 Pro 月度 Fast 请求与加油包余量。
3. **Qoder / Qoder CN**：自动感知本地登录态；支持填入 Qoder PAT 实时监控 `Big Model Credits` 余量。
4. **智谱 ZCode**：自动读取 `~/.zcode/v2` 套餐缓存与本地登录凭据，实时同步智谱 Coding Plan 周期余量。
5. **腾讯 WorkBuddy / CodeBuddy**：自动感知 `~/.workbuddy-ai/workbuddy.db` 与 `~/.codebuddy` 本地状态；支持填入 Bearer Token 监控月度 Credits。
6. **Claude Code**：支持官方 `statusLine` 零网络实时推送、OAuth 订阅接口，以及 **`ANTHROPIC_BASE_URL` 自动上游穿透**（自动查背后接入的 GLM / MiniMax / Kimi / 中转站或本地网关）。
7. **OpenAI Codex**：支持官方 OAuth（含 `refresh_token` 自动续期）、$O(1)$ 64KB 会话日志尾字节秒读及 `config.toml` 网关探测。
8. **Cursor**：自动读明文会话，或粘贴一次浏览器 Session Token 直调 `GetCurrentPeriodUsage` 月度额度。
9. **GitHub Copilot**：复用本地插件凭据或 `gh auth token` 查询月度 Premium 请求配额。
10. **Gemini CLI**：复用 `~/.gemini/oauth_creds.json` 查询各模型每日配额。
11. **智谱 GLM Coding Plan**（`bigmodel.cn` / `z.ai`）：5 小时与周 Token 限额 + MCP 月度工具额度。
12. **MiniMax Coding Plan**（`minimaxi.com` / `minimax.io`）：5 小时与周窗口剩余次数及重置倒计时。
13. **Kimi Code 编程套餐**：自动读取 `~/.kimi/credentials/kimi-code.json` 或配置 Key 查询周期限额。
14. **`cc-switch` 自动只读发现 & 本地网关监控**：只读识别 `~/.cc-switch/cc-switch.db` 中开放了额度接口的上游渠道，并实时检测本地 `FreeLLMAPI` / `magpie` 响应延迟与挂载模型数。
15. **New-API / One-API 中转站**：自动查询令牌总额度、已用与剩余美元额度。
16. **DeepSeek / 硅基流动 / OpenRouter / Moonshot**：官方实时可用余额。

## 安装与下载

前往 [**GitHub Releases**](../../releases/latest) 下载最新版本：

| 安装包格式 | 平台架构 | 适用场景 |
|---|---|---|
| `QuotaTray_1.1.0_x64-setup.exe` | Windows 10/11 x64 (~5.2 MB) | 标准向导安装版（推荐 Windows 日常使用） |
| `QuotaTray_1.1.0_x64_portable.zip` | Windows 10/11 x64 (~4.3 MB) | 免安装绿色单文件便携版（解压即用） |
| `QuotaTray_1.1.0_x64_en-US.msi` | Windows 10/11 x64 (~6.6 MB) | 企业级 MSI 部署安装包 |
| `QuotaTray_1.1.0_aarch64.dmg` | macOS Apple Silicon (M1~M4) | macOS 顶部菜单栏毛玻璃版（Apple 芯片） |
| `QuotaTray_1.1.0_x64.dmg` | macOS Intel (`x86_64`) | macOS 顶部菜单栏毛玻璃版（Intel 芯片） |

> 启动后自动常驻系统托盘与桌面多图标防挡胶囊条，随时按 **`Alt+Q`** 一键呼出/收起额度面板。

## 桌面 + 命令行双模

```powershell
quotatray                 # 启动毛玻璃托盘监控与多图标桌面胶囊条
quotatray status          # 在终端打印当前所有渠道实时额度表
quotatray status --fast   # 零网络毫秒级 (<15ms, 提速 100x+) 直出本地快照与热缓存
quotatray status --json   # 输出 JSON 供脚本或状态栏调用
```

## 隐私与 MIT 纯净架构

- **100% 本地直连**：无任何第三方中转服务器、无遥测上报、不扫描任何聊天对话正文。
- **严格只读零侵入**：外部数据库（`cc-switch.db`、`workbuddy.db`、`state.vscdb`）全部以只读模式打开并在 150ms 内立即释放句柄，绝不锁库或篡改用户配置。
- **Windows DPAPI 系统级凭据加密落盘**：用户在设置中填入的 API Key 与 IDE Session Token 自动通过 **Windows 原生 DPAPI (`CryptProtectData`)** 绑定当前登录账户加密存储（磁盘零明文，旧版明文配置首次启动自动升级加密；macOS/Unix 强制 `0600` 权限隔离）。
- **GitHub Releases 一键校验在线更新**：内置在线更新器支持在设置面板一键检查新版本，自动下载并校验 `SHA256SUMS.txt` 完整性哈希后拉起升级。
- **敏感凭据全场景脱敏**：所有报错提示与终端输出自动擦除 JSON、URL 参数与请求头中的 `sk-*`、JWT、PAT 与 Cookie。

## 问题与 Bug 反馈联系

使用中遇到任何 Bug、额度解析偏差或希望适配新平台，欢迎直接反馈：
- **反馈邮箱**：[**342175320@qq.com**](mailto:342175320@qq.com)
- **GitHub Issues**：[提交 Issue](../../issues/new/choose)

## 许可证

MIT
