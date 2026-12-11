## QuotaTray v1.1.0 — Whitelist Mode, Zero-Window Browser Sync, Volcengine & Aliyun Coding Plans

---

### 🇬🇧 English Highlights

1. **Clean Whitelist Mode (`+ Apps`) & Zero-Gap Dock Bar**
   - Starts cleanly with **Antigravity** enabled by default; check any of the 22 supported AI IDEs, Web Agents, or Cloud Coding Plans in **`+ Apps`** to display them 1:1 on both the dashboard and desktop dock bar, with **0px blank slots** when unchecked.
   - **Smart Multi-Pool Representative & Persistent Cooldown Alerts**: When one Antigravity sub-pool (e.g., `Claude & GPT`) is exhausted while another independent pool (e.g., `Gemini`) still has remaining quota, the dock bar surfaces the active usable pool; alert states persist across restarts (`alerts-state.json`) so exhausted weekly pools notify at most once per reset cycle.
2. **Zero-Window Silent Browser Credential Sync & Cloud Coding Plans**
   - **Volcengine Ark Coding Plan (`volcengine-coding`)**: Pulls 5h / Weekly / Monthly quota windows & reset timers silently from your existing browser login session (`0` popup windows) or via read-only `AK:SK` pure-Rust `HMAC-SHA256` OpenAPI signing.
   - **Alibaba Cloud Bailian Coding Plan (`aliyun-coding`)**, **ChatGPT & OpenAI Dots (`chatgpt.com`)**, **xAI Grok / Grok Bot (`grok.com`)**, and **Meta Muse (`muse.ai`)**: Silent background credential sync + live MV3 companion bridge.
3. **Strict Separation of Time-Reset Bars vs. Pure Credit Counters**
   - Percentage progress bars and pace ticks render strictly for time-resetting cycles; credit/balance platforms (**Qoder**, **Trae**, **WorkBuddy**, credit packs, API balances) display clean remaining numbers only.

---

### 🇨🇳 简体中文核心升级

1. **纯净白名单自选模式（`+ 应用`）与零留空桌面标签栏**
   - 首次打开默认仅展示 **Antigravity**，点击标题栏 **`+ 应用`** 勾选任意平台，主面板与桌面悬浮标签栏即 1:1 同步显示；取消勾选立刻彻底移除、**0 像素留空**，横竖自由切换丝滑不卡顿。
   - **Antigravity 多模型池智能展示与持久化防打扰**：当某一子池（如 `Claude & GPT`）耗尽而另一独立池（如 `Gemini`）仍有余量时，桌面条自动展示可用池剩余额度；告警状态落盘持久化（`alerts-state.json`），同一重置周期最多提醒 1 次。
2. **五大网页与国产云 Coding Plan 后台零弹窗静默同步**
   - **火山方舟 Coding Plan (`volcengine-coding`)**：后台无窗口直接复用本地浏览器已登录凭证（精准提取 5h / 周 / 月三层额度与重置时间），亦支持只读 `AK:SK` 纯 Rust `HMAC-SHA256` 官方管控 API 直连。
   - **阿里云百炼 Coding Plan (`aliyun-coding`)**、**ChatGPT & OpenAI Dots**、**xAI Grok / Grok Bot**、**Meta Muse**：后台无窗口静默拉取周期额度，无需重复打开新网页登录。
3. **周期重置进度条 vs 积分类纯数值严格分离 + 22 款高清原生品牌图标**

---

### 🇯🇵 日本語ハイライト

1. **ホワイトリスト表示モード（`+ アプリ`）＆空白ゼロのデスクトップバー**
   - 初回起動時は **Antigravity** のみをシンプルに表示。ヘッダーの **`+ アプリ`** から必要な AI ツールを選択すると、メイン画面とデスクトップバーに 1:1 で即座に反映され、非表示スロットの空白は一切残りません（横・縦の切り替えにも対応）。
   - **Antigravity マルチプール表示＆通知クールダウン永続化**：特定のサブプールが上限に達しても利用可能な別プールの残量を優先表示し、アラート状態をローカルに永続化して同一リセット周期内の重複通知を防止します。
2. **新規ウィンドウ不要のサイレントブラウザ同期＆クラウド Coding Plan 対応**
   - **Volcengine Ark Coding Plan**、**Alibaba Cloud Bailian Coding Plan**、**ChatGPT & OpenAI Dots**、**xAI Grok / Grok Bot**、**Meta Muse** の既存ブラウザセッションからバックグラウンドでクォータ（5時間 / 週間 / 月間）を自動同期します。
3. **時間リセット型プログレスバーとクレジット残高数値の厳密な分離**

---

### 📬 Bug Feedback / 问题反馈 / バグ報告
- **GitHub Issues**: https://github.com/cxMACD/quotatray/issues
- **Email / 反馈邮箱 / メール**: **[342175320@qq.com](mailto:342175320@qq.com)**
