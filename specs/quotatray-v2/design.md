# QuotaTray 技术架构、不变量与红队推演 (`design.md`)

## 1. 极简精悍架构（`delete half the codebase`）

删除一切会话历史与重型数据库负担后，整个项目保持纯粹的两层结构：

```text
quotatray/
├── DESIGN.md                         # Antigravity & Claude 三主题极简设计规范
├── specs/quotatray-v2/               # 规格与验收标准
├── src-tauri/
│   ├── .cargo/config.toml            # +crt-static 静态链接 VC 运行库
│   ├── src/
│   │   ├── main.rs                   # Win32 AttachConsole (CLI `status` / `statusline` vs GUI)
│   │   ├── lib.rs                    # 托盘 Popover 定位、Mini Capsule 切换、热键 Alt+Q、文件监听唤醒
│   │   ├── model.rs                  # QuotaWindow (含 pace_percent)、ProviderSnapshot (含 stale 缓存标记)
│   │   ├── config.rs                 # 配置读写、本机已有 CLI/代理配置自动嗅探发现
│   │   ├── cache.rs                  # 原子本地快照缓存 (断网/429 时秒开上次真实额度)
│   │   ├── alerts.rs                 # 80%/95% 阈值单向状态机
│   │   ├── tray.rs                   # 高清抗锯齿圆环托盘图标渲染
│   │   └── providers/
│   │       ├── mod.rs                # 并发调度、超时隔离、429 Retry-After 退避、自动上游路由
│   │       ├── antigravity.rs        # 反重力: 秒读本地 cli-status-snapshot.json 双池 5h/周限 + OAuth 兜底
│   │       ├── trae.rs               # Trae / Trae CN: 本地 storage.json 状态 + user_current_entitlement_list
│   │       ├── qoder.rs              # Qoder / Qoder CN: 本地登录态 + big_model_credits / resource-packages
│   │       ├── claude.rs             # statusLine 快照 + OAuth /api/oauth/usage + 上游代理穿透
│   │       ├── codex.rs              # OAuth (含 refresh) + 64KB 尾字节日志秒读 + 上游代理穿透
│   │       ├── glm.rs                # 智谱 bigmodel.cn / z.ai Coding Plan 5h & 周额度
│   │       ├── minimax.rs            # MiniMax Coding Plan remains 5h & 周额度
│   │       ├── kimi.rs               # Kimi Code usages 编程套餐 + Moonshot 余额
│   │       ├── freellmapi.rs         # 本机 FreeLLMAPI (/v1/usage) 配额提取
│   │       ├── cursor.rs             # state.vscdb / Session Token -> GetCurrentPeriodUsage & summary
│   │       ├── copilot.rs            # Copilot 插件 / gh token -> copilot_internal/user
│   │       ├── gemini.rs             # Gemini CLI Code Assist retrieveUserQuota
│   │       └── balances.rs           # New-API/One-API 中转站、DeepSeek、OpenRouter、SiliconFlow
└── src/                              # 极简丝滑前端 (零重型外部 UI 库)
    ├── styles/theme.css              # Antigravity Dark / Claude Light / Claude Dark 令牌与阻尼动效
    ├── App.tsx                       # Popover 主容器 + Mini Capsule 路由 (0ms 热状态渲染)
    ├── components/QuotaCard.tsx      # 带 Pace Tick 时间刻度线的精密额度卡
    ├── components/SettingsDrawer.tsx # 同窗丝滑抽屉设置 (含“一键扫描导入本机配置”)
    └── components/MiniCapsule.tsx    # 210x38 桌面置顶迷你悬浮胶囊
```

## 2. 核心工程机制

1. **自动上游穿透与 `cc-switch` 只读发现**：
   - 自动扫描 `~/.claude/settings.json`、`~/.codex/config.toml` 以及本机 **`~/.cc-switch/cc-switch.db`**（短连接只读打开即关，绝不锁库）：
     - 自动识别已保存的 **智谱 GLM (`bigmodel.cn`/`z.ai`)**、**MiniMax (`minimaxi.com`/`minimax.io`)**、**Kimi Code**、**DeepSeek / OpenRouter / SiliconFlow** 及 **New-API/One-API 中转站（如 `agnes` 等）** 并发起额度/余额查询；
     - 对本机纯转发代理（如 `127.0.0.1:31415` FreeLLMAPI、`127.0.0.1:3425` Magpie，其实测仅暴露 `/v1/models` 而无 `/v1/usage`），干净展示**网关在线状态 + 响应延迟（ms） + 当前挂载模型数**，不伪造虚假百分比、不报红字错误。
2. **7×24 小时长期运行稳定性架构（防卡死 / 防假断线 / 防内存膨胀）**：
   - **双重硬超时与睡眠唤醒自愈**：HTTP 客户端配置 `connect_timeout(5s)`、`timeout(12s)`、`pool_idle_timeout(25s)`（及时淘汰睡眠/切网/切 VPN 产生的半开死连接）；每个渠道外层再套 `tokio::time::timeout(15s)` 硬看门狗——任何单渠道卡死 15 秒必强制熔断释放，绝不阻塞调度循环。
   - **舱壁隔离与指数退避（Bulkhead & Backoff）**：各渠道独立并发、独立 `next_allowed_at` 冷却；遇到 `429` 遵守 `Retry-After`，遇到断网自动指数退避（`30s -> 2m -> 5m`），网络恢复后下一次轮询或面板唤起即自动恢复在线，期间展示 `Stale Cache` 上次有效额度。
   - **隐藏态零渲染与有界内存**：面板收起至托盘时前端暂停所有定时器（0% CPU/GPU）；后端仅维护最新快照（零无限增长队列），所有外部 SQLite 只读查询在 10ms 内读完立即 `close` 释放文件句柄；若 WebView2 渲染进程在运行多日后被系统回收，点击托盘自动重建窗口自愈。
3. **时间基准刻度（Pace Tick）数学模型**：
   - 给定窗口总长 $W$ 秒、重置时间戳 $T_{\text{reset}}$、当前时间 $T_{\text{now}}$：
     $$\text{time\_elapsed\_pct} = \text{clamp}\left(\frac{W - (T_{\text{reset}} - T_{\text{now}})}{W} \times 100,\ 0,\ 100\right)$$
   - 前端直接在进度条 `left: ${timeElapsedPct}%` 绘制刻度竖线，当 `usedPercent > timeElapsedPct + 10` 时微标预警提示预计提前耗尽时间。
3. **托盘悬浮定位算法（Windows Native Tray Positioning）**：
   - 点击托盘图标时，根据 `TrayIconEvent` 返回的光标/图标物理坐标与当前显示器工作区（`work_area` 扣除任务栏高度）以及 DPI 缩放比，精确将 `380 × 520` 无边框窗口定位在托盘图标正上方 `8px` 处，不越出屏幕边缘。

## 3. 形式化不变量（Formal Invariants · 属性测试覆盖）
- **I1（有界性）**：所有 `used_percent` 与 `time_elapsed_pct` 恒属于 $[0.0, 100.0]$ 且非 `NaN`。
- **I2（告警无骚扰）**：同一额度窗口跨过 80% / 95% 仅各提醒一次；仅在重置回落后才重新武装。
- **I3（缓存韧性 Stale-While-Revalidate）**：当上游返回 `429` 或瞬时断网且存在上次成功快照时，保留上次额度数值并标记 `stale: true` 与冷却时间，绝不把正常卡片刷成空白或 `0%`。
- **I4（尾字节逆向读取等价性）**：Codex 会话日志无论增长到多少 MB，尾部 `64KB` 块逆向扫描取到的最后一条完整 `rate_limits` 记录与全文件扫描结果一致，耗时恒为 $O(1)$。
- **I5（零敏感泄露）**：任何错误信息、CLI 输出、本地缓存快照绝不包含任何 `Bearer` / `sk-` / `Cookie` 凭据原文。

## 4. Red-Team Critique（反方推演）
1. **失焦收起误触问题**：如果用户想一边写代码一边盯着面板，失焦自动隐藏会烦人 → 顶栏右上角提供 **`📌 固定（Pin）`** 按钮（或一键切为 `210×38` 迷你置顶胶囊），固定状态下失焦不收起。
2. **429 封禁风险**：部分非公开额度接口（如 Claude OAuth）高频轮询会报 429 → 每个 Provider 独立维护 `next_allowed_fetch_at` 退避计时器，手动狂点刷新在 15 秒最小冷却期内直接复用热缓存，收到 `Retry-After` 严格休眠对应秒数。
3. **本机 `FreeLLMAPI` / `magpie` 接口差异**：本地网关可能是不同版本或自定义分支 → 先带 `ANTHROPIC_AUTH_TOKEN` 请求 `/v1/usage`，若返回 404 则回退尝试 `/v1/dashboard/billing/subscription`（New-API 协议），若该网关本身不暴露配额接口则干净展示网关在线状态与接入模型（如 `FreeLLMAPI 在线 · glm-5.3-flash / qwen-3.8-27b`），绝不报刺眼的红字崩溃。
