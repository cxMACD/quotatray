---
version: "3.1"
name: "QuotaTray v0.3 · Glass, Antigravity & Claude Design System"
description: >
  Tactile, true-transparent frosted glass & Warm Minimal Windows desktop quota system.
  Combines per-pixel Alpha frosted glass skins, Antigravity Dark, and Claude Warm Parchment
  with full-color rounded brand icons, battery-style remaining-quota mode, and a collapsible
  Horizontal / Vertical Multi-Agent Dock Strip with mouse-hover ghost dodge.

themes:
  frost-glass:
    canvas: "rgba(246, 248, 252, 0.72)"
    card: "rgba(255, 255, 255, 0.56)"
    backdrop: "blur(24px) saturate(165%)"
    text-primary: "#14161A"
    text-secondary: "rgba(20, 22, 26, 0.74)"
    bar-primary: "#3B82F6"
  obsidian-glass:
    canvas: "rgba(18, 21, 27, 0.74)"
    card: "rgba(28, 32, 41, 0.58)"
    backdrop: "blur(24px) saturate(160%)"
    text-primary: "#F4F6FA"
    text-secondary: "rgba(244, 246, 250, 0.72)"
    bar-primary: "#4C8BF5"
  antigravity-dark:
    canvas: "#131519"
    card: "#191C22"
    text-primary: "#F3F4F6"
    bar-primary: "#4C8BF5"
  claude-light:
    canvas: "#FAF9F5"
    card: "#FFFFFF"
    text-primary: "#141413"
    bar-primary: "#D97757"
---

# QuotaTray v0.3 · 精品反超视觉与交互规范 (`DESIGN.md`)

## 1. 四套高级材质与单管线真透明（True Per-Pixel Alpha）
- 窗口创建期即声明 `transparent: true`（运行期绝不反复重置 DWM 合成后端，彻底杜绝 Windows WebView2 白板闪烁）。
- 内置 4 套材质皮肤一键瞬切：
  1. **清透白霜玻璃（`frost-glass`）**：高对比度深墨字 + 0.72 冷白霜磨砂 + 1px 指针跟随边缘微流光；
  2. **暗晶毛玻璃（`obsidian-glass`）**：0.74 深石板暗罩磨砂 + 柔白字，适配深色壁纸与夜间编码；
  3. **反重力深色（`antigravity-dark`）**：纯正实心静谧深灰；
  4. **Claude 暖白（`claude-light`）**：纯正温润羊皮纸与陶土橙。

## 2. 全彩高辨识度专属品牌圆角图标（16+ Vector Squircle Badges）
每个渠道配备专属圆角矩形（`24×24px` 卡片标 / `28×28px` 胶囊标）真彩矢量品牌徽标：
- **Antigravity**（双轨棱镜蓝紫）、**Claude**（陶土暖橙太阳星芒）、**Codex / ChatGPT**（墨绿六角旋结）、**Trae**（字节青蓝几何闪电）、**Qoder**（通义靛紫几何 Q）、**WorkBuddy / CodeBuddy**（腾讯青绿双翼码标）、**智谱 GLM / ZCode**（智谱宝蓝 Z 徽）、**Kimi**（曜石黑底天青 K）、**MiniMax**（珊瑚海浪 M）、**Cursor**（立体黑白晶块）、**GitHub Copilot**（深靛护目镜）、**Gemini**（四芒星彩）、**DeepSeek**（深海蓝鲸浪）、**硅基流动**（紫晶电路）、**OpenRouter**（路由分流标）、**cc-switch / 中转站**（琥珀聚能环）。

## 3. 电量式“剩余 %”与“已用 %”直觉切换
- 支持一键切换 **`剩余模式（如手机电量：剩余 72%，越低越红）`** 与 **`已用模式（已用 28%）`**，配时间基准刻度线（Pace Tick）。

## 4. 横/竖多图标桌面配额胶囊条（Multi-Agent Dock Strip）
- 不再只显示单家文字，而是将所有活跃渠道渲染为**一横排或一竖排精致品牌图标阵列**（每个槽位含：专属彩色品牌图标 + 电量百分比 + 3px 状态彩条）：
  - **一键横/竖切换（`↔ / ↕`）**：桌面顶部/底部适合横条，屏幕左右侧边适合竖条，窗口尺寸随槽位数自动精准贴合；
  - **鼠标移入幽灵避让（Ghost Dodge）**：开启“编码防挡避让”后，鼠标移入胶囊条自动淡化至 22% 半透明（按住 `Alt` 或点控制角标正常操作），写代码零遮挡！
