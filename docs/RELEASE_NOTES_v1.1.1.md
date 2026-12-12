## QuotaTray v1.1.1 — Default Launch at Login (Silent Tray Start) & Dual-Window Minimize Controls

---

### 🇬🇧 English Highlights

1. **Default Launch at Login (`--minimized`) & Auto-Synced OS Startup Entry**
   - Enabled **Launch at Login (`launchAtLogin: true`)** out of the box and automatically syncs the OS startup entry (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` / macOS `LaunchAgent`) on startup so QuotaTray stays active across reboots without manual registry setup.
   - Passes `--minimized` on OS login so QuotaTray starts quietly in the system tray and desktop dock strip without popping open the full 388×540 panel on boot; can be toggled anytime in Settings or the right-click tray menu.
2. **Minimize (`—`) Controls on Both Main Panel & Desktop Floating Dock Strip**
   - Added an explicit **`—` (Minimize to Tray)** button in the main frosted-glass titlebar (plus `Esc` shortcut support).
   - Added a **`—` (Minimize Dock Bar)** button on the floating desktop dock strip that folds the multi-app bar into an ultra-compact frosted-glass mini-pill (`◎ %`) — click once to unfold, drag anywhere, or right-click to open the full panel.

---

### 🇨🇳 简体中文核心更新

1. **默认开启开机自启动（静默后台驻留）并自动同步系统启动项**
   - 默认开启开机自启动（`launchAtLogin: true`），程序启动时自动校准写入系统开机启动项（Windows `CurrentVersion\Run` / macOS `LaunchAgent`），重启电脑后自动恢复监控（也可随时在设置或托盘右键菜单关闭）。
   - 开机自启默认附带 `--minimized` 参数，开机后静默常驻系统托盘与桌面悬浮条，不再在开机瞬间弹出大面板打断工作。
2. **主面板与桌面悬浮胶囊条双窗口补齐「最小化 (`—`)」能力**
   - **主面板标题栏**：新增独立的 **`—`（最小化至托盘）** 按钮，并支持按 `Esc` 键快速收起。
   - **桌面悬浮胶囊条**：右侧控制栏新增 **`—`（最小化胶囊条）** 按钮，一键将多应用宽条折叠为不占空间的迷你毛玻璃浮标（`◎ %`）；左键单击浮标即刻还原展开、按住可任意拖拽、右键直接唤出完整主面板。

---

### 🇯🇵 日本語ハイライト

1. **ログイン時の自動起動（サイレント常駐）をデフォルトで有効化**
   - 初回起動時から OS のスタートアップ登録（`--minimized`）を自動同期し、PC 再起動後もメイン画面をポップアップさせずシステムトレイとデスクトップバーで静かに監視を継続します（設定画面およびトレイ右クリックメニューからいつでも切り替え可能）。
2. **メインパネルとデスクトップバーの両方に最小化（`—`）ボタンを追加**
   - メインパネルのタイトルバーに **`—`（トレイに最小化）** ボタン（`Esc` キー対応）を追加。
   - デスクトップバーにも **`—`（最小化）** ボタンを追加し、ワンクリックで超小型のミニピルバッジ（`◎ %`）へ折りたたみ・再展開できるようになりました。

---

### 📬 Bug Feedback / 问题反馈 / バグ報告
- **GitHub Issues**: https://github.com/cxMACD/quotatray/issues
- **Email / 反馈邮箱 / メール**: **[342175320@qq.com](mailto:342175320@qq.com)**
