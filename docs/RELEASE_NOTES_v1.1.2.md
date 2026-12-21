## QuotaTray v1.1.2 — Proxy-Proof Loopback CDP Sync, Piped Windows CLI Output & Cache Age Transparency

---

### 🇬🇧 English Highlights

1. **Proxy-Proof Loopback CDP Browser Sync (`127.0.0.1` Direct)**
   - Background zero-window browser credential sync now uses an explicit `.no_proxy()` loopback HTTP client for `127.0.0.1` CDP control requests, ensuring global system proxies (e.g. Clash / Surge / V2Ray) never intercept or block silent refreshes for **Volcengine Ark**, **Alibaba Bailian**, **ChatGPT**, **Grok**, and **Muse**.
   - Added a zero-elevation Win32 shared-read (`FILE_SHARE_READ | WRITE | DELETE`) Cookie snapshot fast-path before falling back to `Win32_ShadowCopy`.
   - Displays an explicit cache-age note (`· Cached Xd ago`) whenever a stored web session snapshot is older than 24 hours.
2. **Piped & Redirected Windows CLI Output (`quotatray status`)**
   - Preserves inherited stdout pipe handles under `#![windows_subsystem = "windows"]` so `quotatray status [--fast] [--json]` outputs cleanly in PowerShell pipelines, scripts, and redirected files as well as interactive terminals.

---

### 🇨🇳 简体中文核心维护更新

1. **全局代理环境下的后台静默同步直连修复（`127.0.0.1` 免代理直连）**
   - 为后台无窗口浏览器凭证同步（火山方舟、阿里云百炼、ChatGPT、Grok、Meta Muse）的本地 `127.0.0.1` CDP 回环控制请求强制启用 `.no_proxy()` 直连，彻底解决开启系统全局代理时回环请求被代理接管导致后台静默刷新失效的问题。
   - 新增免提权 Win32 共享读句柄（`FILE_SHARE_READ | WRITE | DELETE`）Cookie 快照快速通道，并在网页快照超过 24 小时未刷新时诚实标注 `· 缓存于 X天前`。
2. **修复 Windows 终端管道与重定向下的 `quotatray.exe status` 标准输出**
   - 仅在标准输出未被父进程重定向时才调用 `AttachConsole`，确保在 PowerShell 管道、自动化脚本及交互式终端中执行 `quotatray.exe status [--fast] [--json]` 均可正常输出。

---

### 🇯🇵 日本語ハイライト

1. **システムプロキシ環境下でのバックグラウンド同期（`127.0.0.1` 直接接続）を修正**
   - ローカル `127.0.0.1` CDP 通信に `.no_proxy()` を適用し、システム全体のプロキシが有効な環境でも Volcengine / Alibaba Bailian / ChatGPT / Grok / Muse のサイレント更新がブロックされないよう改善しました。また、24時間以上経過したWebキャッシュには経過日数を明示します。
2. **Windows CLI (`quotatray.exe status`) のパイプ・リダイレクト出力に対応**

---

### 📬 Bug Feedback / 问题反馈 / バグ報告
- **GitHub Issues**: https://github.com/cxMACD/quotatray/issues
- **Email / 反馈邮箱 / メール**: **[342175320@qq.com](mailto:342175320@qq.com)**
