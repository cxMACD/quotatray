QuotaTray 前端代码与交互逻辑测试

## 背景
QuotaTray 是 Windows 托盘应用（Tauri 2 + React 19 + TypeScript + Vite）。前端在 `src/`：`App.tsx`（三个标签页：额度/会话/设置）、`ProviderCard.tsx`、`Sessions.tsx`、`Settings.tsx`、`HooksPanel.tsx`、`pace.ts`（消耗速度预测）、`demo.ts`（浏览器预览用演示数据，非 Tauri 环境或 URL 带 `?demo` 时启用）、`types.ts`（需与 Rust 的 serde camelCase 输出一致）。测试框架 vitest + fast-check。你在独立 git worktree 中工作。

## 任务
1. `npm ci`（或 `npm install`），运行 `npm test`、`npm run build` 确认基线。
2. 契约检查：逐字段核对 `src/types.ts` 与 Rust 结构体（`src-tauri/src/model.rs`、`config.rs`、`sessions.rs`、`hooks.rs`、`lib.rs` 中 HooksStatus）序列化后的字段名/可空性是否一致；`invoke` 调用的命令名与参数名（Tauri 会把 Rust snake_case 参数转 camelCase）是否与 `lib.rs` 的 `#[tauri::command]` 匹配。不一致就是缺陷。
3. 逻辑测试：为 `pace.ts`、排序/过滤逻辑、Settings 表单校验（阈值、newapi 必填 baseUrl、数字输入为空或 NaN）补测试；引入 @testing-library/react + jsdom 做组件测试前先在报告中说明（允许作为 devDependency 加入）。重点场景：空快照、全部 notConfigured、错误卡片、超长错误文本、balance 型窗口（usedPercent 为 null）、resetsAt 已过去、会话搜索无结果、hook 事件列表 30 分钟过期逻辑。
4. 可访问性与 UX 审查（代码层面）：键盘可达性、aria、按钮禁用状态、加载与错误态是否都有反馈、React StrictMode 下事件监听是否重复注册/泄漏。
5. 每个真实缺陷：先写失败测试，再最小修复，一个缺陷一个 commit。

## 约束
- 只改 `src/`、`package.json`/`package-lock.json`（仅限测试相关 devDependencies）、vitest 配置。不要改 Rust 代码（发现后端契约问题写进报告）。
- 不要启动 Tauri GUI（`npm run tauri dev`），用户正在使用桌面。可以用 `npx vite build` 和 vitest；不要打开浏览器窗口。
- 禁止 `any`、`@ts-ignore`、吞错。

## 交付
- `qa/frontend-report.md`：契约核对表、发现的缺陷（严重度、复现、修复 commit）、UX 改进建议（按优先级）。
- 分支上的测试与修复 commit；最终 `npm test` 与 `npm run build` 结果摘要。
Placement: this machine (local), set up on this machine.
