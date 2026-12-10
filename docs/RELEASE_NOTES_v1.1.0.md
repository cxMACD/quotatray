## QuotaTray v1.1.0 — Whitelist Mode, Silent Browser Sync, Volcengine & Aliyun Coding Plans & Pure Credits Mode

### ✨ Highlights / 核心升级

1. **纯净白名单自选模式 (`+ 应用 / + Apps`) & 零留空标签栏**
   - 首次打开默认仅显示 **Antigravity**，点击标题栏 **`+ 应用`** 勾选哪几个平台，主面板与桌面标签栏就 1:1 只显示哪几个；取消勾选即彻底移除、**0 像素留空**。
   - **Antigravity 多模型池智能展示 & 持久化防打扰**：当某一子池（如 `Claude & GPT`）用完而另一独立池（如 `Gemini`）仍有余量时，桌面标签栏自动展示可用池剩余额度；告警状态落盘持久化（`alerts-state.json`），同一重置周期最多提醒 1 次。
2. **新增五大网页与国产云 Coding Plan 静默同步（零新开网页直读现有浏览器登录态）**
   - **火山方舟 Coding Plan (`volcengine-coding`)**：支持后台无窗口直接读取已登录浏览器凭证（5h / 周 / 月三层额度与重置倒计时），也支持填入只读 `AK:SK` 通过纯 Rust `HMAC-SHA256` 签名直连官方管控 OpenAPI。
   - **阿里云百炼 Token / Coding Plan (`aliyun-coding`)**：支持控制台订阅页同步与官方 `bl usage coding-plan` CLI。
   - **ChatGPT & OpenAI Dots (`chatgpt.com`)** · **xAI Grok / Grok Bot (`grok.com`)** · **Meta Muse (`muse.ai`)**：后台无窗口复用现有浏览器凭证静默拉取周期额度。
3. **周期重置进度条 vs 积分类纯数值严格分离**
   - 仅对时间周期重置额度绘制百分比进度条与 Pace Tick；
   - **积分类与余额类平台**（Qoder、Trae、WorkBuddy、积分包、API 余额）**取消百分比进度条，仅纯净展示剩余积分/余额数值**（如 `1610 积分`）。
4. **原生高清应用图标提取 + 22 款官方品牌矢量徽章**

### 📬 Bug 反馈与联系 / Bug Feedback
遇到任何 Bug 或适配需求，欢迎提交 GitHub Issue 或直接发送邮件至：**[342175320@qq.com](mailto:342175320@qq.com)**
