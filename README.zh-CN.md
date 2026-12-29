# QuotaTray

[![License: MIT](https://img.shields.io/badge/License-MIT-3b82f6.svg)](LICENSE)
[![Platform: Windows & macOS](https://img.shields.io/badge/Platform-Windows%2010%2F11%20%7C%20macOS-0078d4.svg)](#安装与下载)
[![Release: v1.5.0](https://img.shields.io/badge/Release-v1.5.0-10b981.svg)](CHANGELOG.md)
[![Built with Tauri 2 & Rust](https://img.shields.io/badge/Tauri%202-Rust%20%2B%20React%2019-f97316.svg)](src-tauri/Cargo.toml)
[![Bug 反馈邮箱](https://img.shields.io/badge/Bug%20%E5%8F%8D%E9%A6%88-342175320%40qq.com-ec4899.svg)](mailto:342175320@qq.com)

<p align="center">
  <a href="README.md"><strong>English</strong></a> · <strong>简体中文</strong> · <a href="README.ja.md"><strong>日本語</strong></a>
</p>

**及时 · 小巧 · 丝滑 · 久跑不死的 Windows & macOS 毛玻璃本地 AI 额度监控器（MIT 开源）。**
一个 `388 × 540` 真透明毛玻璃托盘悬浮窗 + **白名单自选横竖双形态桌面胶囊标签栏**（`Alt+Q`），一站式监控 **20+ 国内外 AI 编程工具、网页常驻智能体、Coding Plan 与 API 余额**：**Antigravity（反重力）**、**ChatGPT & OpenAI Dots**、**xAI Grok / Grok Bot**、**Meta Muse**、**火山方舟 Coding Plan**、**阿里云百炼 Token/Coding Plan**、**Trae / Trae CN**、**Qoder / Qoder CN**、**智谱 ZCode**、**腾讯 WorkBuddy / CodeBuddy**、**Claude Code**、**OpenAI Codex**、**Cursor**、**GitHub Copilot**、**Gemini CLI**、**智谱 GLM / MiniMax / Kimi 编程套餐** 及 **DeepSeek / 硅基流动 / OpenRouter / Moonshot**。

![QuotaTray v1.1 截图](docs/screenshot.png)

## v1.5 核心亮点

- **1. 新增 Vercel 综合用量 & AI 套餐监控 + 网页登录浏览器自选（ego 优先）**：支持静默同步 `vercel.com/~/usage`（套餐信用额、带宽流量、AI Gateway 与 v0 用量）及可选 DPAPI 加密 Token 直连；点击「打开网页 ↗」不再硬拉取固定浏览器，弹窗自选 **ego / Turbo / Chrome / Edge / 系统默认** 主窗口登录态。
- **2. 缩小胶囊自由钉选、双层零遮挡顶栏 & 一键恢复横条**：悬浮条控制栏、缩小胶囊右键菜单、卡片每行 `📌` 与设置页四处同步支持钉选指定套餐/子池（显示真实品牌图标）；拆分双层顶栏彻底消除 `复盘` 按钮遮挡，新增 `恢复横条 (N)` 一键恢复与设置页实时落盘，根治右侧边缘悬空折叠闪烁 Bug。
- **3. 五大智能增强（暴烧急刹车 / 清仓闹钟 / 总池汇总 / 专注预设 / 30天账单导出）**：新增 Agent 死循环暴烧斜率警报（联动项目分析器点名最耗额仓库）、可配置临期重置清仓闹钟、多账号总池均余与满血推荐条、`日常写码 / 深夜冲刺 / 极简摸鱼` 一键预设，以及 30 天趋势归档与 Excel 友好 UTF-8 BOM CSV / JSON 账单导出。
- **4. 全自动静默原地热更新（`SHA-256` 强制校验）**：启动 45 秒首检 + 每 6 小时后台巡检，智能识别绿色单文件版（原地原子替换 `.exe`，保持注册表开机自启与 MCP 路径不变）与安装版（`NSIS /S` 静默升级）。
- **2. 零误差官方回环直连 & 阿里云百炼三重限流真值引擎**：Antigravity 直连本机 `LanguageServer` 官方实时接口（`<15ms`）；打通 `Turbo` / `ego-browser` / `Chrome` / `Edge` 多配置目录同步，新增百炼 Coding Plan `HTTP 429` 实时限流探针与 2 小时过期缓存诚实熔断，绝不拿旧缓存冒充满额。
- **3. 7 天消耗复盘账本、订阅回本体检 & 脱敏装备分享卡**：内置 `24h / 7d` 消耗曲线、被限流次数统计、包月性价比体检评级（`高负载超值` / `利用率健康` / `轻度吃灰`）、同平台多账号并排监控、限流解封回血闹钟、远程飞书/钉钉/企微/Bark Webhook 挂机推送，以及一键生成高清脱敏 PNG 装备分享图。
- **4. Win11 原生零白边毛玻璃、贴边磁吸隐藏 & 鼠标穿透 HUD**：通过 Win32 `DwmSetWindowAttribute` 彻底消除透明圆角/圆球系统白框；支持拖至屏幕边缘自动缩为 `8px` 呼吸灯条、鼠标点击穿透锁定 HUD、全屏游戏/演示自动隐身免打扰。
- **5. 23+ 国内外主流 AI 渠道一等公民覆盖 + 内置本地 MCP Server**：全面覆盖 Antigravity、阿里云百炼、火山方舟、Claude Code / 网页版、Codex、ChatGPT & Dots、Grok、Meta Muse、智谱 GLM / ZCode、MiniMax、Kimi Code、Windsurf、Cursor、Qoder、Trae、WorkBuddy、DeepSeek、硅基流动、OpenRouter 等，并支持 `quotatray mcp` 一键接入 AI 编程工具。

## 支持的 20+ 类额度与余额渠道

1. **Antigravity（反重力 2.0 / IDE / CLI）**：`<1ms` 秒读本地 `Gemini` 与 `Claude & GPT` 双池 5h / 周限额度、Token 与美元明细，支持可用池智能优先展示。
2. **火山方舟 Coding Plan**：支持后台无窗口静默读取已登录浏览器订阅页（近 5h / 近一周 / 近一月百分比与重置倒计时），也支持填入只读 `AK:SK` 通过纯 Rust `HMAC-SHA256` 签名直连火山官方 `ListSeatInfos` / `ListSeatInfoUsages` OpenAPI。
3. **阿里云百炼 Token / Coding Plan**：支持订阅页同步及官方 `bl usage coding-plan --output json` CLI 自动调用。
4. **ChatGPT & OpenAI Dots**：后台静默调取 `chatgpt.com` 现有会话同步 5h 窗口与每周共享池（与 `dots` 后台常驻任务共用周池）。
5. **xAI Grok / Grok Bot**：后台静默调取 `grok.com` 现有会话同步每周共享池、对话与推理滚动窗口及预付积分。
6. **Meta Muse (`muse.ai`)**：同步每周自动刷新的 Token 配额（`100M` / `500M` / `3B`）与额外积分包。
7. **Trae / Trae CN**、**Qoder / Qoder CN**、**腾讯 WorkBuddy / CodeBuddy**：纯积分余量展示（无冗余百分比条），并自动提取本机已安装高清原生应用图标。
8. **智谱 ZCode**、**Claude Code**、**OpenAI Codex**、**Cursor**、**GitHub Copilot**、**Gemini CLI**。
9. **智谱 GLM Coding Plan**、**MiniMax Coding Plan**、**Kimi Code 编程套餐**。
10. **New-API / One-API 中转站**、**`cc-switch` 同地址/同 Key/同名三重去重发现** 及 **DeepSeek / 硅基流动 / OpenRouter / Moonshot** 实时余额。

## 安装与下载

前往 [**GitHub Releases**](../../releases/latest) 下载最新版本：

| 安装包格式 | 平台架构 | 适用场景 |
|---|---|---|
| `QuotaTray_1.5.0_x64-setup.exe` | Windows 10/11 x64 (~5.2 MB) | 标准向导安装版（推荐 Windows 日常使用） |
| `QuotaTray_1.5.0_x64_portable.zip` | Windows 10/11 x64 (~4.3 MB) | 免安装绿色单文件便携版（解压即用） |
| `QuotaTray_1.5.0_x64_en-US.msi` | Windows 10/11 x64 (~6.6 MB) | 企业级 MSI 部署安装包 |
| `QuotaTray_1.5.0_aarch64.dmg` | macOS Apple Silicon (M1~M4) | macOS 顶部菜单栏毛玻璃版（Apple 芯片） |
| `QuotaTray_1.5.0_x64.dmg` | macOS Intel (`x86_64`) | macOS 顶部菜单栏毛玻璃版（Intel 芯片） |

## 桌面 + 命令行双模

```powershell
quotatray                 # 启动毛玻璃托盘监控与多图标桌面胶囊条
quotatray status          # 在终端打印当前已选渠道实时额度表（含浏览器后台静默同步）
quotatray status --fast   # 零网络毫秒级 (<15ms, 提速 100x+) 直出本地快照与热缓存
quotatray status --json   # 输出 JSON 供脚本或状态栏调用
```

## 隐私与 MIT 纯净架构

- **100% 本地直连**：无任何第三方中转服务器、无遥测上报、不扫描任何聊天对话正文。
- **严格只读零侵入**：外部数据库与浏览器快照均以只读方式读取，绝不篡改用户原配置。
- **Windows DPAPI 系统级凭据加密落盘**：API Key 与 Token 自动通过 **Windows 原生 DPAPI (`CryptProtectData`)** 绑定当前系统账户加密落盘（macOS/Unix 强制 `0600` 权限）。
- **GitHub Releases 一键校验在线更新**：自动下载并校验 `SHA256SUMS.txt` 哈希后拉起升级。

## 问题与 Bug 反馈联系

使用中遇到任何 Bug、额度解析偏差或希望适配新平台，欢迎直接反馈：
- **反馈邮箱**：[**342175320@qq.com**](mailto:342175320@qq.com)
- **GitHub Issues**：[提交 Issue](../../issues/new/choose)

## 许可证

MIT
