# QuotaTray

[![License: MIT](https://img.shields.io/badge/License-MIT-3b82f6.svg)](LICENSE)
[![Platform: Windows & macOS](https://img.shields.io/badge/Platform-Windows%2010%2F11%20%7C%20macOS-0078d4.svg)](#安装与下载)
[![Release: v1.1.0](https://img.shields.io/badge/Release-v1.1.0-10b981.svg)](CHANGELOG.md)
[![Built with Tauri 2 & Rust](https://img.shields.io/badge/Tauri%202-Rust%20%2B%20React%2019-f97316.svg)](src-tauri/Cargo.toml)
[![Bug 反馈邮箱](https://img.shields.io/badge/Bug%20%E5%8F%8D%E9%A6%88-342175320%40qq.com-ec4899.svg)](mailto:342175320@qq.com)

<p align="center">
  <a href="README.md"><strong>English</strong></a> · <strong>简体中文</strong> · <a href="README.ja.md"><strong>日本語</strong></a>
</p>

**及时 · 小巧 · 丝滑 · 久跑不死的 Windows & macOS 毛玻璃本地 AI 额度监控器（MIT 开源）。**
一个 `388 × 540` 真透明毛玻璃托盘悬浮窗 + **白名单自选横竖双形态桌面胶囊标签栏**（`Alt+Q`），一站式监控 **20+ 国内外 AI 编程工具、网页常驻智能体、Coding Plan 与 API 余额**：**Antigravity（反重力）**、**ChatGPT & OpenAI Dots**、**xAI Grok / Grok Bot**、**Meta Muse**、**火山方舟 Coding Plan**、**阿里云百炼 Token/Coding Plan**、**Trae / Trae CN**、**Qoder / Qoder CN**、**智谱 ZCode**、**腾讯 WorkBuddy / CodeBuddy**、**Claude Code**、**OpenAI Codex**、**Cursor**、**GitHub Copilot**、**Gemini CLI**、**智谱 GLM / MiniMax / Kimi 编程套餐** 及 **DeepSeek / 硅基流动 / OpenRouter / Moonshot**。

![QuotaTray v1.1 截图](docs/screenshot.png)

## v1.1 核心亮点

- **1. 纯净白名单自选模式（`+ 应用`）与零留空标签栏**：默认仅显示 **Antigravity**，告别未配置的本地端口与无效卡片刷屏；在 **`+ 应用`** 中勾选哪几个平台，主面板与桌面标签栏就 1:1 显示哪几个，取消勾选即彻底移除、**0 像素留空**。
- **2. 后台无窗口静默调取浏览器现有登录态**：无需重复打开空白新网页重登，自动在后台只读调取本机浏览器（如 Turbo 浏览器）已登录的 **火山方舟 Coding Plan**、**ChatGPT & Dots**、**Grok / Grok Bot**、**Meta Muse** 现有凭证完成无感同步。
- **3. 周期重置进度条 vs 积分类纯余量严格分离**：仅对 `5h` / `周` / `月` 等时间重置型额度绘制百分比进度条与 Pace Tick 时间刻度；**积分类与余额类平台**（Qoder、Trae、WorkBuddy、积分包、API 余额）**不显示百分比条，仅清晰显示剩余多少积分或余额**（如 `1610 积分`）。
- **4. 多池智能切换 & 持久化单次提醒**：当 Antigravity 中某一独立子池（如 `Claude & GPT`）耗尽而另一池（如 `Gemini`）仍有余量时，桌面标签栏自动切换展示可用池剩余额度；告警状态落盘持久化（`alerts-state.json`），同一重置周期最多提醒 1 次，绝不每 5 分钟重复弹窗。
- **5. 真透明毛玻璃五套皮肤 + 横竖双形态编码幽灵避让**：内置暗晶毛玻璃、白霜毛玻璃、反重力深色、Claude 暖白、Claude 暖黑五套皮肤，支持中英界面 0ms 瞬切、横竖一键翻转及鼠标移入 `24%` 半透明避让代码。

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
| `QuotaTray_1.1.0_x64-setup.exe` | Windows 10/11 x64 (~5.2 MB) | 标准向导安装版（推荐 Windows 日常使用） |
| `QuotaTray_1.1.0_x64_portable.zip` | Windows 10/11 x64 (~4.3 MB) | 免安装绿色单文件便携版（解压即用） |
| `QuotaTray_1.1.0_x64_en-US.msi` | Windows 10/11 x64 (~6.6 MB) | 企业级 MSI 部署安装包 |
| `QuotaTray_1.1.0_aarch64.dmg` | macOS Apple Silicon (M1~M4) | macOS 顶部菜单栏毛玻璃版（Apple 芯片） |
| `QuotaTray_1.1.0_x64.dmg` | macOS Intel (`x86_64`) | macOS 顶部菜单栏毛玻璃版（Intel 芯片） |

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
