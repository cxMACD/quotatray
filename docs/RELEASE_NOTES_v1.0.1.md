## QuotaTray v1.0.1 — Custom App Picker, Zero-Gap Dock Bar & Official App Icons

### ✨ Highlights / 本次升级亮点

1. **自由选取显示的应用 + 标签栏零留空紧缩 (Visual App Picker & Zero-Gap Intrinsic Dock Bar)**
   - 设置面板新增可视化**带图标应用选择器**：支持分别勾选「**桌面标签栏显示的应用**」（含一键 `全选` / `仅百分比` 快捷筛选，亦可直接在桌面标签栏**右键点击任意图标**一键移除）与「**主面板监控与显示的应用**」（自动涵盖全部内置应用与 `cc-switch` 发现渠道）。
   - 未勾选的应用从标签栏彻底移除，胶囊窗口基于 `ResizeObserver` 像素级紧贴剩余图标收缩，并修复了深色皮肤下 `:root { color-scheme: dark }` 引发的透明画布黑底留空问题，实现真正的 **0 像素留空**。
2. **本机真实应用图标自动提取 + 17 款官方视觉矢量徽章重绘 (Native App Icons + Authentic Brand Marks)**
   - Windows 端运行时通过系统 `SHGetFileInfoW` + 32 位 ARGB 渲染自动提取本机已安装应用（`Antigravity`、`Claude`、`Trae / Trae CN`、`Qoder / Qoder CN`、`WorkBuddy`、`ZCode`、`Cursor`）的**原生真实桌面图标**。
   - 同步 1:1 重绘全套 17 款内置矢量品牌图标（反重力四色彩虹拱形 `A`、Trae 像素面罩、Qoder 双环莫比乌斯 `Q`、WorkBuddy 猫耳机器人、ZCode 立体折带 `Z`、Cursor 3D 立方体、OpenAI 六瓣结、DeepSeek 蓝鲸等）。
