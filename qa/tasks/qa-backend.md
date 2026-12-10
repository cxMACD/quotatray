QuotaTray 后端额度 Provider 对抗测试与修复

## 背景
QuotaTray 是 Windows 托盘应用（Tauri 2 + Rust + React），读取本机 AI 编程工具的登录状态展示各家套餐额度。后端代码在 `src-tauri/src/`：`providers/`（claude、codex、gemini、cursor、copilot、balances）、`model.rs`、`config.rs`、`alerts.rs`、`tray.rs`。你在独立 git worktree 中工作。Rust 工具链在 `%USERPROFILE%\.cargo\bin`（如 PATH 中没有 cargo，请先 `$env:Path="$env:USERPROFILE\.cargo\bin;$env:Path"`）。

## 任务
对所有 `parse_*` 函数和 provider 逻辑做对抗性测试，找出真实缺陷并修复：
1. 先运行 `cd src-tauri; cargo test` 确认基线全绿。
2. 针对每个 parser 构造边界与恶意输入：字段缺失/为 null/类型错误（字符串数字、负数、NaN、极大值）、空数组、时间戳秒与毫秒混用、过去的重置时间、utilization > 100 或 < 0、未知新字段（例如 Claude 新增 `seven_day_xxx` 模型池）、Unicode 等。用 proptest 写属性测试：任意 JSON 输入下 parser 不 panic，输出的 `used_percent` 永远在 0..=100，`resets_at` 不为负。
3. 审查 codex 日志回退逻辑（`collect_newest_jsonl` 排序假设、超大文件、损坏行）、cursor 用户 ID 解析、balances 的 `normalise_v1`、new-api 无限额度判断。
4. 每发现一个真实缺陷：先写失败测试（Red），再最小修复（Green），在你的分支提交（每个缺陷一个 commit，message 说明缺陷）。

## 约束
- 只改 `src-tauri/src/` 下的文件；不要改前端、CI、依赖版本（如必须新增 dev-dependency 先在报告中说明理由）。
- 禁止空 catch / 吞错 / `#[allow]` 绕过 clippy。
- 不要读取或打印本机任何真实凭据文件（~/.claude/.credentials.json、~/.codex/auth.json、~/.gemini/oauth_creds.json、Cursor state.vscdb）的值；测试只用构造数据。
- 不要启动 GUI（`npm run tauri dev` / quotatray.exe 无参数），用户正在使用桌面。
- 不要访问真实网络 API。

## 交付
- 分支上的修复 commit（如无缺陷则无需提交代码，但属性测试仍需提交）。
- `qa/backend-providers-report.md`：测试了什么、发现的缺陷列表（严重度、复现输入、修复 commit）、未修复的风险。
- 证据：最终 `cargo test` 与 `cargo clippy --all-targets -- -D warnings` 的结果摘要。
Placement: this machine (local), set up on this machine.
