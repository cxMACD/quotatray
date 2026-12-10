QuotaTray 安全与配置写入审计（hooks / 配置 / 本地监听）

## 背景
QuotaTray 是 Windows 托盘应用（Tauri 2 + Rust + React）。高风险代码：`src-tauri/src/hooks.rs`（修改用户的 ~/.claude/settings.json 与 ~/.codex/config.toml、hook CLI、端点文件 ~/.quotatray/hook.json、随机令牌）、`src-tauri/src/lib.rs` 中 `listen_hooks`（127.0.0.1 动态端口 TCP 监听，令牌校验）、`config.rs`（保存含 API Key 的配置）、`providers/gemini.rs`（OAuth 刷新）。你在独立 git worktree 中工作。cargo 在 `%USERPROFILE%\.cargo\bin`。

## 任务
1. 威胁建模并逐条验证：本机其他进程伪造 hook 事件、令牌可预测性（`random_token` 的实现是否足够）、监听端口 DoS（慢连接、超大行、并发大量连接是否会耗尽资源或阻塞）、hook.json 竞争/残留（应用退出后旧端口被其他进程占用时 hook CLI 的行为）、日志或错误信息中是否可能泄露令牌/API Key（检查所有 `format!`/`eprintln!` 与 `check_status` 返回的响应体截断）。
2. 配置改写的数据安全：`patch_claude` / `patch_codex` 在各种真实格式下是否会丢失用户内容——带注释或 BOM 的 JSON、hooks 字段为非对象、已有其他工具 hooks、TOML 含注释/多表/内联表/notify 为字符串而非数组、文件不存在、只读文件。验证备份文件确实生成且内容一致。必须把测试固定在临时目录：设置 `CLAUDE_CONFIG_DIR` / `CODEX_HOME` 指向 `%TEMP%` 下的新目录，**绝不触碰真实的 ~/.claude、~/.codex、~/.quotatray**。
3. 对发现的问题：先写失败测试，再最小修复，每个问题一个 commit。

## 约束
- 只改 `src-tauri/src/`；不要改依赖版本（确需新增依赖请在报告里说明，不要擅自加）。
- 不要读取或输出任何真实凭据文件的值。
- 不要启动 GUI 或安装包；不要运行会写 ~/.quotatray/hook.json 的程序实例（用户正在运行 QuotaTray）。
- 禁止吞错、`#[allow]`、跳过检查。

## 交付
- `qa/security-report.md`：威胁列表（风险等级、是否可利用、复现步骤、修复 commit 或建议）。
- 分支上的修复与测试 commit。
- 证据：`cargo test`、`cargo clippy --all-targets -- -D warnings` 结果摘要。
Placement: this machine (local), set up on this machine.
