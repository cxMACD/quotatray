## QuotaTray v0.3.0 — Frosted Glass & Multi-Agent Desktop Dock Strip

**QuotaTray** is a fast, compact, 7×24h rock-solid **MIT-licensed** local AI quota monitor for Windows 10/11 (`Tauri 2 + Rust + React 19`).
**QuotaTray** 是一款及时、小巧、丝滑且久跑不死的 **MIT 纯净开源** Windows 本地 AI 额度监控器。

---

### ✨ Highlights / 核心亮点

- **真透明毛玻璃与五套大师级质感皮肤 (5 Instant Skins)**
  内置 **暗晶毛玻璃 (`Obsidian Glass`)**、**白霜毛玻璃 (`Frost Glass`)**、**反重力深色 (`Antigravity Dark`)**、**Claude 暖白 (`Claude Light`)**、**Claude 暖黑 (`Claude Dark`)** 及跟随系统模式，搭配 **16+ 全彩圆角矢量品牌徽章**与鼠标跟随 1px 玻璃高光边缘。
- **横竖双形态多图标桌面胶囊条 + 编码幽灵避让 (Horizontal / Vertical Ghost-Dodge Dock)**
  桌面常驻胶囊条同屏展示最多 **6 个活跃 AI 渠道剩余电量与状态色条**，支持一键 **横向胶囊条 ↔ 纵向侧边条** 翻转；开启**编码防挡幽灵避让**后，鼠标移入自动降至 `24%` 半透明，绝不遮挡编辑器代码。
- **中/英双语 0ms 瞬切 + 电量剩余 % / 累计已用 % 一键切换 (Instant `中 / EN` + Remaining % vs Used %)**
  标题栏一键切换 **`简体中文` ↔ `English`**（设置支持 `跟随系统 / Auto`），主面板、桌面多图标胶囊条与 Windows 系统托盘右键菜单实时联动切换；同时支持「剩余 % / 已用 %」切换与 **Pace Tick 时间基准线**耗尽预测。
- **16+ 国内外 AI 编程工具与套餐一站式监控 (16+ Providers)**
  - **AI IDEs**: **Antigravity (反重力 2.0/IDE/CLI 双池 `<1ms` 秒读 + Token/美元明细)**、**Trae / Trae CN**、**Qoder / Qoder CN**、**智谱 ZCode**、**腾讯 WorkBuddy / CodeBuddy**、**Cursor**、**GitHub Copilot**
  - **Coding CLIs**: **Claude Code**（`statusLine` + OAuth + `ANTHROPIC_BASE_URL` 自动上游穿透）、**OpenAI Codex**（OAuth 自动续期 + 64KB 会话尾字节秒读 + 网关探测）、**Gemini CLI**
  - **Coding Plans & Relays**: **智谱 GLM Coding Plan**、**MiniMax Coding Plan**、**Kimi Code**、**`cc-switch.db` 自动只读发现**、**New-API / One-API 中转站**、**DeepSeek / 硅基流动 / OpenRouter / Moonshot 余额**
- **7×24h 久跑不死 + 100% 本地只读安全**
  单渠道 15s 硬看门狗熔断、25s 空闲连接淘汰（睡眠唤醒/切网不假死）、HTTP `429 Retry-After` 退避、断网 `Stale Cache` 托底、隐藏至托盘 **0% CPU**；所有外部数据库严格只读打开并在 150ms 内释放句柄。

---

### 📦 Downloads / 安装包选择

| File / 文件名 | Type / 类型 | Description / 说明 |
|---|---|---|
| `QuotaTray_0.3.0_x64-setup.exe` | NSIS Installer (~5.1 MB) | **推荐**：标准 Windows 10/11 桌面安装向导 |
| `QuotaTray_0.3.0_x64_portable.zip` | Portable ZIP (~4.2 MB) | **免安装绿色版**：解压即用单文件 `quotatray.exe` |
| `QuotaTray_0.3.0_x64_en-US.msi` | MSI Package (~6.4 MB) | 企业域控 / MSI 标准部署包 |
| `SHA256SUMS.txt` | Checksums | 安装包 SHA-256 完整性校验值 |

### ⌨️ Shortcuts & CLI / 快捷键与命令行

- 全局呼出/收起热键：**`Alt + Q`**（可在设置抽屉自定义）
- 终端命令行双模：
  ```powershell
  quotatray status          # 在终端打印当前所有渠道额度表
  quotatray status --json   # 输出结构化 JSON 供脚本或状态栏调用
  ```

### 🔒 Verify Checksum / 校验安装包哈希

```powershell
Get-FileHash .\QuotaTray_0.3.0_x64-setup.exe -Algorithm SHA256
```
Compare the hash against `SHA256SUMS.txt` attached to this release.
