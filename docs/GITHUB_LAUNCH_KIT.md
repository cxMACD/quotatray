# QuotaTray GitHub 全套上架流程与首发推广指南

本文档为你整理好 **QuotaTray v0.3.0** 按照 GitHub 2k-Star 精品开源项目标准上架的全部配置元数据、一键自动发版指令、网页端配置项，以及国内外技术社区的首发上架文案。

---

## 一、 当前仓库上架就绪清单（Community Profile 100% 绿标）

仓库内已完成以下全套开源上架资产构建：

| 上架模块 | 状态 | 仓库内文件位置 |
|---|---|---|
| **开源许可证 (MIT)** | 已就绪 | `LICENSE` |
| **英文主 README（含徽章与下载表）** | 已就绪 | `README.md` |
| **简体中文 README（含徽章与下载表）** | 已就绪 | `README.zh-CN.md` |
| **2x Retina 实机毛玻璃展示主图** | 已就绪 | `docs/screenshot.png` (`2040 × 1432`) |
| **GitHub 1280×640 社交分享预览卡片** | 已就绪 | `docs/social-preview.png` (`1280 × 640`) |
| **版本更新日志 (Keep a Changelog)** | 已就绪 | `CHANGELOG.md` |
| **贡献者指南（含新增渠道开发规范）** | 已就绪 | `CONTRIBUTING.md` |
| **本地隐私与安全披露策略** | 已就绪 | `SECURITY.md` |
| **社区行为准则** | 已就绪 | `CODE_OF_CONDUCT.md` |
| **结构化 Issue / 新渠道申请 / PR 模板** | 已就绪 | `.github/ISSUE_TEMPLATE/*.yml` & `PULL_REQUEST_TEMPLATE.md` |
| **GitHub Actions 自动测试 + 标签自动发版** | 已就绪 | `.github/workflows/ci.yml` & `.github/workflows/release.yml` |
| **v0.3.0 双语 Release Notes 正文** | 已就绪 | `docs/RELEASE_NOTES_v0.3.0.md` |
| **三格式安装包 + SHA-256 哈希清单** | 已就绪 | `src-tauri/target/release/bundle/` + `SHA256SUMS.txt` |
| **一键自动建仓 + 设标签 + 发 Release 脚本** | 已就绪 | `scripts/publish_github.ps1` |

---

## 二、 两种上架执行方式（任选其一，30 秒完成上线）

> **说明**：检测到当前电脑的 `gh`（GitHub CLI v2.106.0）尚未登录你的 GitHub 账号，因此本地已完成全部打包、哈希签名、`v0.3.0` Git Tag 打标及自动化脚本封装，仅需你授权一次 GitHub 登录即可一键推上云端。

### 方式 A：运行一键全自动上架脚本（推荐）

在 PowerShell 中直接运行：

```powershell
powershell -ExecutionPolicy Bypass -File "C:\Users\Administrator\.gemini\antigravity\scratch\quotatray\scripts\publish_github.ps1"
```

该脚本会自动串联完成 **6 步标准上架动作**：
1. 若 `gh` 未登录，自动弹出浏览器 GitHub 设备授权页完成安全登录；
2. 在你账号下创建公开仓库 **`quotatray`** 并绑定 `origin` 远程地址；
3. 自动写入仓库 **About 简介** 与 **12 个高权重 SEO Topics 标签**；
4. 推送 `main` 主分支与 `v0.3.0` 版本标签；
5. 自动创建 **GitHub Release `v0.3.0`**，挂载 `docs/RELEASE_NOTES_v0.3.0.md` 双语说明；
6. 自动上传 `QuotaTray_0.3.0_x64-setup.exe`、`QuotaTray_0.3.0_x64_en-US.msi`、`QuotaTray_0.3.0_x64_portable.zip` 与 `SHA256SUMS.txt` 四个正式安装包附件。

### 方式 B：上架后 10 秒点睛配置（GitHub 网页端）

仓库创建完成后，在 GitHub 仓库网页做 **2 个视觉加分项**（API 无法上传社交图片，网页上传仅需 10 秒）：
1. **上传社交分享大图**：打开仓库 **`Settings` → `General` → `Social preview` → `Edit` → `Upload an image`**，选择：
   `C:\Users\Administrator\.gemini\antigravity\scratch\quotatray\docs\social-preview.png`
   *(之后无论把仓库链接发到微信群、公众号、Linux.do、V2EX、Twitter 还是 Reddit，都会自动展开高清毛玻璃海报表！)*
2. **开启 Discussions 讨论区**：在 **`Settings` → `General` → `Features`** 勾选 **`Discussions`**，方便用户投票提名希望新增的中转站或国产 IDE 渠道。

---

## 三、 GitHub 仓库标准 About 元数据（若手动配置可直接复制）

- **Repository Name**: `quotatray`
- **Description (一句话简介，中英兼顾 SEO)**:
  `Frosted-glass local AI quota & Coding Plan monitor for Windows (MIT) — Antigravity, Claude Code, Codex, Trae, Qoder, ZCode, WorkBuddy, Cursor, Copilot, GLM, MiniMax, Kimi & API relays.`
- **Topics (12 个黄金搜索标签)**:
  `ai` `quota-monitor` `windows` `tauri` `rust` `claude-code` `codex` `cursor` `trae` `antigravity` `coding-plan` `system-tray`

---

## 四、 全套首发上架说明文案（可直接复制发布）

### 1. 国内技术社区首发帖（适用：Linux.do / V2EX `分享创造` / 掘金 / 知乎 / 公众号）

**标题备选：**
- **备选 1（直击痛点）**：开源了一个 MIT 协议的 Windows 毛玻璃 AI 额度监控器 QuotaTray：一次看全反重力 / Claude Code / Codex / Trae / Qoder / ZCode / GLM / MiniMax / Kimi 剩余额度
- **备选 2（轻量极客风）**：手搓了一个 5MB、0% 后台 CPU 的 Windows 桌面 AI 电量条 QuotaTray（真毛玻璃 + 横竖防挡幽灵胶囊 + 16 渠道全本地直连）

**正文文案：**

> 现在同时开着好几个 AI 编程工具和 Coding Plan 已经是常态：主力写代码用 **Antigravity（反重力）** 或 **Claude Code / Codex**，国内套餐订着 **智谱 GLM / MiniMax / Kimi Code**，平时还顺手切 **Trae、Qoder、ZCode、WorkBuddy、Cursor** 和 `cc-switch` 里的几家中转站。
>
> 最烦人的瞬间永远是：**重构到一半突然弹 Rate Limit，或者月底才发现某个包月套餐还有 70% 额度白白过期。**
>
> 为此我用 **Tauri 2 + Rust + React 19** 纯净自研并开源了 **QuotaTray（MIT 协议）** —— 一个专门为重度 AI 编程用户打磨的 Windows 本地额度监控器：
>
> **1. 真透明毛玻璃 + 横竖双形态「幽灵防挡」桌面胶囊条**
> - 内置 **暗晶毛玻璃、白霜毛玻璃、反重力深色、Claude 暖白、Claude 暖黑** 5 套皮肤与 16+ 专属全彩圆角品牌图标。
> - 桌面常驻多图标胶囊条同屏展示最多 6 个主力 AI 的剩余电量百分比，支持一键**横条 / 竖条翻转**；开启**编码防挡幽灵避让**后，鼠标移过去自动变为 `24%` 半透明，完全不挡底层代码！
>
> **2. 「剩余电量 % / 累计已用 %」一键切换 + Pace Tick 时间刻度线**
> - 顶部一键切换符合手机电量直觉的「剩余 %」或「已用 %」。
> - 每条进度槽上都有一根细竖线（**Pace Tick 时间基准线**）：一眼看出你的消耗速度是比时间跑得更快还是更稳，超速时自动预测「按当前速率预计 X 小时后提前耗尽」。
>
> **3. 16+ 国内外渠道全覆盖（零配置自动发现本地状态）**
> - **AI IDE**：Antigravity（`<1ms` 秒读本地双池 5h/周限 + Token 与美金明细）、Trae / Trae CN、Qoder / Qoder CN、智谱 ZCode、腾讯 WorkBuddy / CodeBuddy、Cursor、GitHub Copilot
> - **CLI 与套餐**：Claude Code（支持官方 `statusLine` 零 API 实时推送 + `ANTHROPIC_BASE_URL` 自动穿透识别背后的国产套餐/网关）、OpenAI Codex（OAuth 自动续期 + 64KB 会话尾字节秒读）、Gemini CLI、智谱 GLM Coding Plan、MiniMax Coding Plan、Kimi Code
> - **中转与余额**：自动只读发现 `cc-switch.db` 里的中转站额度，支持 New-API / One-API 以及 DeepSeek / 硅基流动 / OpenRouter / Moonshot 实时余额。
> - 同时支持命令行：`quotatray status` 直接在终端打印所有额度表，`quotatray status --json` 可接自己的状态栏脚本。
>
> **4. 7×24h 久跑不死 + 100% 本地只读隐私保护（纯 MIT 协议）**
> - 无任何后端服务器、零遥测、不扫任何聊天对话正文；外部 SQLite 库全部以只读模式打开并在 150ms 内释放句柄，绝不锁库、绝不篡改你的 CLI 配置。
> - 单渠道 15 秒硬看门狗、25 秒空闲连接淘汰（电脑睡眠唤醒不假死）、HTTP 429 指数退避、断网缓存托底、收起至托盘后 **0% CPU**。
>
> - **GitHub 开源仓库 & 安装包下载（5MB 安装版 / 4MB 免安装单文件便携版）**：https://github.com/cxMACD/quotatray
> - **直接下载最新版 Release**：https://github.com/cxMACD/quotatray/releases/tag/v0.3.0
> - 欢迎提 Issue 提名你正在用的其他 Coding Plan 或中转站接口，也欢迎点个 Star 支持 MIT 纯净开源工具！

---

### 2. 海外社区冲星首发文案（适用：Hacker News `Show HN` / Reddit / X）

**Show HN / Reddit Title:**
`Show HN: QuotaTray – A 5MB frosted-glass Windows tray & dock monitor for 16+ AI coding plans (Claude Code, Codex, Antigravity, Cursor, Copilot, GLM, etc.) [Rust/Tauri, MIT]`

**Post Body:**

> If you juggle multiple AI coding tools—Claude Code, OpenAI Codex, Google Antigravity, Cursor, GitHub Copilot, Trae, Qoder, plus API balances like OpenRouter or DeepSeek—hitting an unexpected 5-hour window wall mid-refactor is painful.
>
> I built **QuotaTray** (MIT license, Tauri 2 + Rust + React 19) to solve four specific problems on Windows:
>
> 1. **Multi-Agent Ghost-Dodge Dock Strip + Frosted Glass Popover (`Alt+Q`)**: A compact `388×540` frosted-glass tray popover paired with an optional horizontal/vertical desktop dock strip showing up to 6 active AI battery percentages at once. Hovering over the dock fades it to 24% opacity so it never blocks code in your IDE.
> 2. **Pace Tick & 1-Click `Remaining %` / `Used %`**: Every timed quota bar plots a vertical **Pace Tick** showing where elapsed time sits in the current reset cycle, forecasting early depletion before you hit 0%.
> 3. **Sub-second Local Sync, Strictly Read-Only**: Reads local quota snapshots (`Antigravity`, Claude `statusLine`, Codex 64KB session tail, read-only SQLite discovery) without rewriting your shell hooks or locking databases. Also works in the terminal via `quotatray status [--json]`.
> 4. **7×24h Stability**: Per-provider 15s watchdogs, 25s idle socket eviction across Windows sleep/wake, `429 Retry-After` backoff, Stale-While-Revalidate cache, and 0% CPU when hidden.
>
> Repo & portable single-exe download: https://github.com/cxMACD/quotatray (Releases: https://github.com/cxMACD/quotatray/releases/tag/v0.3.0 )

---

## 五、 后续冲 2k Star 进阶分发路线（上架首周建议）

1. **提交至 Windows 官方 `winget-pkgs`**：Release 上线拿到固定下载 URL 后，运行 `wingetcreate new <Release中setup.exe的URL>` 即可一键生成并提交 PR 到 `microsoft/winget-pkgs`，用户就能直接 `winget install QuotaTray`。
2. **提交至 Awesome 榜单 PR**：
   - `tauri-apps/awesome-tauri`（Applications 分类）
   - `hesreallyhim/awesome-claude-code`（Tooling / Monitoring 分类）
   - `ruanyf/weekly`（阮一峰《科技爱好者周刊》Issue 自荐，附 `docs/screenshot.png` 高清图，转化率极高）
