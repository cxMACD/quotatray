## QuotaTray v1.0.0 — Windows & macOS Production Release

**QuotaTray v1.0.0** brings OS-bound **Windows DPAPI credential encryption**, **SHA-256 verified 1-click in-app updates**, and official **Windows (`x64`) + macOS (`Apple Silicon aarch64` & `Intel x64`)** dual-platform releases!

---

### 🚀 What's New in v1.0.0 / 正式版三大升级

1. **Windows DPAPI 系统级凭据加密保险箱 (OS-Bound DPAPI Credential Encryption)**
   - 所有在设置中填入的 Coding Plan API Key 与 IDE Session Token 自动通过 Windows 原生 `CryptProtectData` 绑定当前登录账户 SID 加密落盘（`dpapi:<ciphertext>`），磁盘 `config.json` **零明文密钥**；旧版 `v0.3.x` 明文配置在首次启动时自动无感升级为 DPAPI 密文（macOS / Unix 同步强制 `0600` 权限隔离）。
2. **GitHub Releases 一键在线检查更新与 SHA-256 完整性校验 (1-Click Verified In-App Updater)**
   - 设置面板新增「安全加密与在线更新」卡片（同时支持后台静默检测并在标题栏点亮绿色 `↑` 更新提示），一键下载最新安装包并自动校验 `SHA256SUMS.txt` 哈希通过后拉起升级。
3. **Windows + macOS 双平台三架构云端自动构建矩阵 (Cross-Platform Windows & macOS Matrix)**
   - 原生适配 macOS 顶部菜单栏 `Accessory` 无 Dock 图标常驻模式、顶部菜单栏下拉/底部任务栏上弹自适应定位与毛玻璃透明渲染。
   - GitHub Actions 全自动并行编译并签发 **Windows x64**（NSIS `.exe` / `.msi` / `portable.zip`）、**macOS Apple Silicon (`aarch64.dmg`)** 与 **macOS Intel (`x64.dmg`)** 全套安装包及统一 `SHA256SUMS.txt`。

---

### 📦 Downloads / 全平台安装包下载

| Platform / 平台 | File / 文件名 | Description / 说明 |
|---|---|---|
| **Windows 10/11 (x64)** | `QuotaTray_1.0.0_x64-setup.exe` | **推荐**：标准 Windows 桌面安装向导 (~5.1 MB) |
| **Windows 10/11 (x64)** | `QuotaTray_1.0.0_x64_portable.zip` | 免安装单文件绿色便携版 (~4.2 MB) |
| **Windows 10/11 (x64)** | `QuotaTray_1.0.0_x64_en-US.msi` | 企业级 MSI 部署包 (~6.4 MB) |
| **macOS (Apple Silicon M1–M4)** | `QuotaTray_1.0.0_aarch64.dmg` | macOS Apple 芯片菜单栏安装包 |
| **macOS (Intel x86_64)** | `QuotaTray_1.0.0_x64.dmg` | macOS Intel 芯片菜单栏安装包 |
| **All Platforms** | `SHA256SUMS.txt` | 全平台安装包 SHA-256 校验清单 |
