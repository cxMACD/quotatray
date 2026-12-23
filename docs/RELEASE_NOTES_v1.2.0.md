## QuotaTray v1.2.0 — Smart Quota Brain: Real-Time Burn Velocity, Smart Dispatch Advisor, Multi-Browser Roaming, Smart Focus Dock & Built-in MCP Server

---

### 🇬🇧 English Highlights

1. **Real-Time Burn Velocity (`-%/h`), Trend Sparklines & Adaptive Polling**
   - Local ring-buffer time-series telemetry (`telemetry.json`) measures actual 15–60m quota consumption slope (`-%/h`), accurate short-term depletion ETAs, and inline SVG sparklines, while automatically accelerating polling to `60s` during active coding bursts and backing off when idle.
2. **Event-Driven Smart Dispatch Advisor & Use-It-Or-Lose-It Harvest Alerts**
   - Surfaces a zero-clutter single-line frosted-glass recommendation only when actionable: recommends switching heavy workloads to your healthiest abundant pool when an active pool runs low, and notifies once per cycle when a plan resets within `< 6h` with `>= 40%` unused quota.
3. **Multi-Browser Freshness Roaming, 1-Click Environment Scan & Smart Focus Dock (`✦`)**
   - Background zero-window sync automatically picks the freshest active login session across **Turbo**, **ego-browser**, **Google Chrome**, and **Microsoft Edge** (with `<2ms` cookie domain pre-filtering).
   - Added **`✨ Smart Auto-Detect Local AI Apps`** in `+ Apps` and **`✦ Smart Focus`** on the desktop dock strip (highlights active burn & `<30%` warning apps, auto-folding idle full apps into `+N` and expanding on hover).
4. **Built-in Local MCP Server (`quotatray mcp`) & 1-Click Host Connect**
   - Exposes `quotatray_get_quotas`, `quotatray_recommend_budget`, and `quotatray_refresh_quotas` over standard `stdio` JSON-RPC 2.0 with 1-click registration for **Antigravity**, **Claude Code**, and **Cursor** so AI agents can self-regulate token spend before hitting quota walls.

---

### 🇨🇳 简体中文核心升级

1. **实时燃烧速率（`-%/h`）、微型趋势火花线与自适应变频轮询**
   - 基于本地定长环形时序账本（`telemetry.json`）实时计算近 15~60 分钟真实消耗斜率（`-%/h`）与短期精准耗尽倒计时，绘制极简 SVG 消耗火花线；并在检测到活跃掉血时自动加密至 `60s` 追踪，长期闲置时自动降频省资源。
2. **「有事才说话」智能切号顾问与临期余量收割提醒**
   - 平时零占位；当主力模型池余量吃紧或高燃即将见底时，自动推荐切换至当前余量最充裕的平替套餐；当周/月套餐距重置不足 `6 小时` 且仍余 `>= 40%` 额度时提醒抓紧跑批量任务，避免白白清零。
3. **多浏览器最新凭证自动漫游、本机一键自检与胶囊条「智能聚焦 (`✦`)」**
   - 后台无窗口同步自动在 **`Turbo / ego-browser / Chrome / Edge`** 中择优选取最新鲜的登录凭证（预筛目标域名，零无效拉起）。
   - `+ 应用` 新增 **`✨ 一键智能扫描本机已装 / 已登录应用`**；桌面胶囊条新增 **`✦ 智能聚焦`** 开关（仅展开正在消耗或余量 `<30%` 的应用，其余满额闲置项折叠为 `+N`，鼠标移入丝滑展开）。
4. **内置本地只读 MCP Server（`quotatray.exe mcp`）与宿主一键接入**
   - 单二进制原生提供 `quotatray_get_quotas` / `quotatray_recommend_budget` / `quotatray_refresh_quotas` 三大只读工具，设置页支持一键写入本机 **Antigravity**、**Claude Code** 与 **Cursor**，让 AI 智能体自己看余量、自动省流防断流。

---

### 🇯🇵 日本語ハイライト

1. **リアルタイム消費速度（`-%/h`）・スパークライン・適応型ポーリング**
   - 直近 15〜60 分の実消費レートから正確な枯渇予測時間とトレンド線を表示し、コーディング中は `60秒` 間隔へ自動加速、アイドル時は省電力モードへ自動移行します。
2. **スマート切り替えアドバイザー＆リセット直前の余剰クォータ活用通知**
3. **マルチブラウザ認証ローミング（Turbo / ego / Chrome / Edge）・環境自動スキャン・スマートフォーカス（`✦`）**
4. **内蔵ローカル MCP サーバー（`quotatray mcp`）＆ Antigravity / Claude Code / Cursor ワンクリック連携**

---

### 📬 Bug Feedback / 问题反馈 / バグ報告
- **GitHub Issues**: https://github.com/cxMACD/quotatray/issues
- **Email / 反馈邮箱 / メール**: **[342175320@qq.com](mailto:342175320@qq.com)**
