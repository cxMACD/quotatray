# QuotaTray 实施任务清单 (`tasks.md`)

- [x] **T1 · 砍掉冗余代码与底座加固**：
  - 彻底删除 `sessions.rs`、`Sessions.tsx`、`HooksPanel.tsx` 与入侵式聊天 hooks 改写逻辑。
  - 补齐 `main.rs` Win32 `AttachConsole`（修复 Release 下 `quotatray status` 终端输出）、`+crt-static` 静态运行库编译、本地 `cache.rs` 热快照缓存与 429 退避保护。
- [x] **T2 · 14 渠道额度提取器（含反重力 + Trae + Qoder）与自动上游穿透**：
  - 新增 **Antigravity 反重力 (`antigravity.rs`)**、**Trae / Trae CN (`trae.rs`)**、**Qoder / Qoder CN (`qoder.rs`)**、**智谱 GLM Coding Plan (`glm.rs`)**、**MiniMax Coding Plan (`minimax.rs`)**、**Kimi Code (`kimi.rs`)**、**本地网关与 `cc-switch.db` 扫描**、**SiliconFlow** 提取器；
  - 升级 **Claude Code**（支持 `statusLine` 零网络实时管道 + `ANTHROPIC_BASE_URL` 自动上游穿透）、**Codex**（`refresh_token` 续期 + 64KB 尾字节 $O(1)$ 秒读 + 上游穿透）、**Cursor**（支持 Session/Bearer Token 调用 `GetCurrentPeriodUsage`）；
  - 为全部 11 个解析器与 5 条不变量补齐单元测试与 `proptest` 属性测试。
- [x] **T3 · Antigravity & Claude 风格丝滑双形态 UI**：
  - 实现 `theme.css` 三套高级主题（`Antigravity Dark` / `Claude Light` / `Claude Dark`）。
  - 实现 `380×520` 无边框托盘悬浮面板（紧贴托盘弹出、失焦收起/图钉固定、带 **Pace Tick 时间刻度线** 的进度卡、同窗丝滑右滑设置抽屉、一键扫描本机配置）与 `210×38` 桌面置顶迷你胶囊 + `Alt+Q` 全局快捷键。
  - 补齐前端组件与属性测试（`Vitest` + `@testing-library/react` + `fast-check`）。
- [x] **T4 · 真实本机实测与多形态打包交付**：
  - 跑通全部前后端测试与 `clippy -D warnings`；
  - 实测你本机 `127.0.0.1:31415`（FreeLLMAPI）与各渠道提取耗时、面板唤起帧率与内存占用；
  - 产出单文件免安装便携包（Portable `.exe`）与 NSIS 安装包，输出全部成品完整本地绝对路径。
