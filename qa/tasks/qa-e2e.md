QuotaTray 端到端 CLI、会话扫描与发布前验收

## 背景
QuotaTray 是 Windows 托盘应用（Tauri 2 + Rust + React）。可无界面测试的入口：`quotatray status [--json]`（打印各家额度快照）、`quotatray hook <claude|codex> [payload]`（读 stdin 或参数，把事件转发到运行中的应用）。会话扫描在 `src-tauri/src/sessions.rs`（读 ~/.claude/projects/**.jsonl 与 ~/.codex/sessions/**.jsonl，只读）。你在独立 git worktree 中工作。cargo 在 `%USERPROFILE%\.cargo\bin`。

## 任务
1. 构建：`cd src-tauri; cargo build --release`（不要跑 `npm run tauri build`，不要运行安装包）。
2. `status` 验收：运行 `target\release\quotatray.exe status` 与 `status --json`。验证：JSON 可被解析且字段与 `src/types.ts` 一致；每个 provider 都给出 ok/notConfigured/error 之一且错误文案可读；统计总耗时（应在 20s 超时内），没有网络时（可用 `HTTPS_PROXY=http://127.0.0.1:9` 模拟不可达）是否每个 provider 都能给出错误而非挂起。注意：release 版是 windows 子系统程序，stdout 可能不显示——这本身就是要报告的问题；如遇到，请提出并实现修复方案（例如在 CLI 模式下 AttachConsole，或用 debug 构建对照验证），先在报告中写明结论。
3. `hook` CLI 健壮性：在没有运行应用的情况下、hook.json 缺失/损坏/指向死端口时、stdin 为空/超大/非 UTF-8/非 JSON 时，都应快速（<500ms）以退出码 0 结束、不弹窗、不阻塞调用方。逐项计时并记录。**为避免干扰用户正在运行的 QuotaTray：不要修改真实的 ~/.quotatray/hook.json**；如需测试端点文件逻辑，请通过修改代码让端点路径可由环境变量 `QUOTATRAY_HOME` 覆盖（同时让 config 也遵循它），并为此写测试。
4. 会话扫描性能与正确性：对本机真实会话目录调用 `sessions::list` / `sessions::search`（可写一个 `#[ignore]` 的基准测试或临时 example），记录文件数量、耗时；构造合成数据（数千个文件、几十 MB 的单个 jsonl、损坏行、BOM、CRLF）验证不崩溃、内存与耗时可接受。报告中只写统计数字与问题，**不要把任何真实会话内容写入报告或提交**。
5. 发现的缺陷：先写失败测试，再最小修复，每个缺陷一个 commit。

## 约束
- 只改 `src-tauri/`；不要改 CI 和依赖版本（确需新增依赖先在报告说明）。
- 不要启动 GUI；不要读取或输出真实凭据文件的值；不要触碰真实 ~/.claude、~/.codex 的配置文件（只读会话 jsonl 可以）。
- 禁止吞错、`#[allow]`、跳过检查。

## 交付
- `qa/e2e-report.md`：每项检查的命令、计时、结果（通过/失败），发现的缺陷与修复 commit，发布前阻塞项清单。
- 分支上的修复与测试 commit；最终 `cargo test`、`cargo clippy --all-targets -- -D warnings` 摘要。
Placement: this machine (local), set up on this machine.
