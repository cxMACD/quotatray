import type { LangId, ThemeId } from "./types";

export type ResolvedLang = "zh" | "en";

export function resolveLang(lang: LangId | undefined): ResolvedLang {
  if (lang === "en") return "en";
  if (lang === "zh" || !lang) return "zh";
  const nav = typeof navigator !== "undefined" ? (navigator.language || "").toLowerCase() : "zh";
  return nav.startsWith("zh") ? "zh" : "en";
}

const EXACT_LABELS_EN: Record<string, string> = {
  "智谱 GLM Coding": "Zhipu GLM Coding",
  "智谱 GLM": "Zhipu GLM",
  "硅基流动": "SiliconFlow",
  "配置文件": "Config File",
  "5 小时窗口": "5h Window",
  "每周总限额": "Weekly Limit",
  "5 小时 Token 限额": "5h Token Limit",
  "每周 Token 限额": "Weekly Token Limit",
  "MCP 月度工具额度": "Monthly MCP Quota",
  "5 小时 Prompt 限额": "5h Prompt Limit",
  "每周 Prompt 限额": "Weekly Prompt Limit",
  "Fast 请求": "Fast Requests",
  "月度 Credits": "Monthly Credits",
  "网关状态": "Gateway Status",
  "本地工作台": "Local Workspace",
  "客户端状态": "Client Status",
  "账号状态": "Account Status",
  "GLM Coding 套餐": "GLM Coding Plan",
  "无限令牌额度": "Unlimited Quota",
  "令牌额度": "Token Quota",
  "月度配额": "Monthly Quota",
  "每日配额": "Daily Quota",
  "Premium 请求": "Premium Requests",
  "每周（全部模型）": "Weekly (All Models)",
  "额外按量额度": "Extra Usage",
  "代码补全": "Completions",
  "每周额度": "Weekly Quota",
  "每周限额": "Weekly Limit",
  "周期限额": "Cycle Limit",
  "5 小时高频窗口": "5h Burst Window",
  "月度套餐额度": "Monthly Plan Quota",
  "本月套餐额度": "Monthly Plan Quota",
  "按需支出限额": "On-Demand Limit",
  "按需支出": "On-Demand Spend",
  "按需用量": "On-Demand Usage",
  "MCP 工具月度额度": "Monthly MCP Tools",
  "Token 周期限额": "Token Cycle Limit",
  "套餐限额": "Plan Limit",
  "加油包": "Extra Pack",
  "资源包": "Resource Pack",
  "无限": "Unlimited",
  "已重置": "Reset",
  "剩余积分": "Credits Left",
  "预付积分": "Prepaid Credits",
  "剩余积分包": "Bonus Credits",
  "剩余额度": "Balance Left",
  "每周额度 (ChatGPT & Dots)": "Weekly (ChatGPT & Dots)",
  "每周共享池 (Grok & Bot)": "Weekly Pool (Grok & Bot)",
  "每周 Token 额度": "Weekly Tokens",
  "深度推理 / Grok Bot": "Reasoning / Grok Bot",
  "Claude 网页版": "Claude Web",
  "5 小时限流窗口": "5h Rate-Limit Window",
  "5 小时对话窗口": "5h Chat Window",
  "5 小时会话窗口": "5h Session Window",
  "每周总额度": "Weekly Limit",
  "已触发限流": "Rate-Limited",
  "API 已触发限流 (HTTP 429)": "Rate-Limited (HTTP 429)",
  "5h 突发窗口已触发限流": "5h Burst Rate-Limited",
  "在线正常 · 未限流": "Online · Not Rate-Limited",
  "限流状态": "Throttle Status",
  "剩余 Prompt 积分": "Prompt Credits Left",
};

/**
 * Translates backend-emitted Chinese provider names, window labels, details, and hints into English on the fly
 * so toggling `中 / EN` works instantaneously in 0ms without re-fetching network APIs.
 */
export function localizeBackendText(text: string | null | undefined, lang: ResolvedLang): string {
  if (!text) return "";
  if (lang === "zh") return text;
  if (EXACT_LABELS_EN[text]) return EXACT_LABELS_EN[text];

  let out = text;
  out = out.replace(/^周限\s*\((.+)\)$/, "Weekly ($1)");
  out = out.replace(/^可用余额\s*(.+)$/, "Balance $1");
  out = out.replace(/·\s*在线网关/g, "· Local Gateway");
  out = out.replace(/·\s*缓存于\s*(\d+)天前/g, "· Cached $1d ago");
  out = out.replace(/·\s*缓存于\s*(\d+)分钟前/g, "· Cached $1m ago");
  out = out.replace(/Free 账号/g, "Free Account");
  out = out.replace(/^剩余\s*([\d.,]+)\s*\/\s*([\d.,]+)$/, "$1 / $2 left");
  out = out.replace(/^已用\s*([\d.,]+)\s*\/\s*([\d.,]+)$/, "$1 / $2 used");
  out = out.replace(/^已用\s*(\$[\d.,]+)$/, "$1 used");
  out = out.replace(
    /^在线\s*(\d+ms)\s*·\s*(\d+)\s*模型\s*·\s*当前\s*(.+)$/,
    "Online $1 · $2 models · $3",
  );
  out = out.replace(/^在线\s*(\d+ms)\s*·\s*(\d+)\s*模型$/, "Online $1 · $2 models");
  out = out.replace(/Credits 模式 · 设置填 Token 可查细项余量/g, "Credits mode · Add token in Settings for details");
  out = out.replace(/已登录 · 设置填 PAT 可查 Credits/g, "Signed in · Add PAT in Settings for Credits");
  out = out.replace(/已登录 · 当前账号未开通 Coding Plan/g, "Signed in · No active Coding Plan");
  out = out.replace(/已就绪 · 累计 (\d+) 个会话/g, "Ready · $1 local sessions");
  out = out.replace(/^([\d.,]+[MBK]?)\s*积分$/, "$1 pts");
  out = out.replace(/^余\s*(.+)$/, "$1 left");
  out = out.replace(/^对话窗口\s*\(Grok\)\s*\((.+)\)$/, "Grok Chat ($1)");
  out = out.replace(/^深度推理 \/ Grok Bot\s*\((.+)\)$/, "Grok Bot / Reasoning ($1)");
  out = out.replace(/已安装并就绪/g, "Installed & ready");
  out = out.replace(/已登录 ZCode/g, "Signed into ZCode");
  out = out.replace(/冷却保护中（(\d+)s 后重试）/g, "Cooldown ($1s until retry)");
  out = out.replace(/请求超时（网络波动或上游响应过慢）/g, "Request timed out (slow network or upstream)");
  out = out.replace(/无法连接上游服务（请检查网络或本地网关是否在线）/g, "Cannot reach upstream (check network or local gateway)");
  out = out.replace(/当前 GitHub 账号未开通 GitHub Copilot 订阅/g, "No active GitHub Copilot subscription on this account");
  out = out.replace(/未找到 (.+)/g, "Not found: $1");
  out = out.replace(/未检测到 (.+)/g, "Not detected: $1");
  return out;
}

export function themeLabel(id: ThemeId, lang: ResolvedLang): string {
  const map: Record<ThemeId, [string, string]> = {
    "obsidian-glass": ["暗晶毛玻璃", "Obsidian Glass"],
    "frost-glass": ["白霜毛玻璃", "Frost Glass"],
    "antigravity-dark": ["反重力深色", "Antigravity Dark"],
    "claude-light": ["Claude 暖白", "Claude Light"],
    "claude-dark": ["Claude 暖黑", "Claude Dark"],
    system: ["跟随系统", "System"],
  };
  return lang === "en" ? map[id][1] : map[id][0];
}

export const I18N = {
  zh: {
    modeRemaining: "剩余 %",
    modeUsed: "已用 %",
    modeToggleTip: "点击切换「剩余电量 %」与「累计已用 %」",
    langPill: "EN",
    langToggleTip: "Switch language to English",
    syncNow: "立即同步额度",
    toggleDock: "切换桌面多图标胶囊条",
    pinnedTip: "已固定（失焦不自动收起）",
    unpinnedTip: "固定在桌面",
    pinAria: "固定面板",
    backToList: "返回额度列表",
    openSettings: "偏好设置与渠道配置",
    settingsAria: "设置",
    minimizeToTray: "最小化至托盘",
    hideToTray: "收起至托盘",
    syncingEmpty: "正在同步本机 AI 额度…",
    noActiveChannels: "尚未检测到已激活的额度渠道",
    addPlanBtn: "添加套餐或 API Key",
    syncedAt: (time: string) => `同步于 ${time}`,
    readyStatus: "准备就绪",
    onlineLocalCount: (n: number) => `${n} 渠道在线 · 仅本地直连`,
    cachedBadge: "缓存",
    cachedTip: "当前显示上次有效缓存",
    connectedNoDetail: "已连接，暂无配额明细",
    resetsInPrefix: (dur: string) => `${dur}后重置 · `,
    pctRemaining: (pct: string) => `剩余 ${pct}`,
    pctUsed: (pct: string) => `已用 ${pct}`,
    paceTickTip: (isRem: boolean, pct: number) =>
      `时间基准线 (${isRem ? `理想余量 ${pct}%` : `时间已过 ${pct}%`})`,
    depletionForecast: (dur: string) => `按当前速率预计 ${dur}后提前耗尽`,
    dockOnlineShort: "在线",
    dockOpenQuotaTray: "打开 QuotaTray",
    dockSlotTip: (name: string, isRem: boolean, badge: string) =>
      `${name} (${isRem ? "剩余" : "已用"} ${badge}) · 左键展开 / 右键从标签栏移除`,
    dockGhostOnTip: "编码防挡避让已开启（鼠标移入变半透明）",
    dockGhostOffTip: "开启编码防挡半透明避让",
    dockGhostAria: "切换防挡避让",
    dockSmartFocusOnTip: "智能聚焦已开启（闲置满额应用自动折叠为 +N，鼠标移入展开）",
    dockSmartFocusOffTip: "开启智能聚焦（仅展开活跃消耗与低余量应用，其余折叠为 +N）",
    dockSmartFocusAria: "切换胶囊条智能聚焦",
    dockFlipToH: "切换为横向胶囊条",
    dockFlipToV: "切换为纵向侧边条",
    dockFlipAria: "切换横竖方向",
    dockMinimizeTip: "最小化折叠为迷你浮标",
    dockMinimizeAria: "最小化胶囊条",
    dockRestoreTip: "点击展开配额胶囊条（右键打开主面板，按住可拖动）",
    dockRestoreAria: "展开配额胶囊条",
    dockExpandTip: "展开完整额度面板",
    dockExpandAria: "展开额度面板",
    dockDragTip: "按住拖动胶囊条位置",
  },
  en: {
    modeRemaining: "Left %",
    modeUsed: "Used %",
    modeToggleTip: "Click to toggle Remaining % vs Used %",
    langPill: "中",
    langToggleTip: "切换界面语言为简体中文",
    syncNow: "Refresh Quotas",
    toggleDock: "Toggle Desktop Dock Strip",
    pinnedTip: "Pinned (stays open on blur)",
    unpinnedTip: "Pin to Desktop",
    pinAria: "Pin Panel",
    backToList: "Back to Quotas",
    openSettings: "Preferences & Providers",
    settingsAria: "Settings",
    minimizeToTray: "Minimize to Tray",
    hideToTray: "Hide to Tray",
    syncingEmpty: "Syncing local AI quotas…",
    noActiveChannels: "No active quota channels detected yet",
    addPlanBtn: "Add Plan or API Key",
    syncedAt: (time: string) => `Synced ${time}`,
    readyStatus: "Ready",
    onlineLocalCount: (n: number) => `${n} active · 100% local`,
    cachedBadge: "Cached",
    cachedTip: "Showing last valid cached snapshot",
    connectedNoDetail: "Connected · No quota breakdown",
    resetsInPrefix: (dur: string) => `Resets in ${dur} · `,
    pctRemaining: (pct: string) => `${pct} left`,
    pctUsed: (pct: string) => `${pct} used`,
    paceTickTip: (isRem: boolean, pct: number) =>
      `Pace marker (${isRem ? `ideal left ${pct}%` : `time elapsed ${pct}%`})`,
    depletionForecast: (dur: string) => `At current pace, depletes ~${dur} early`,
    dockOnlineShort: "ON",
    dockOpenQuotaTray: "Open QuotaTray",
    dockSlotTip: (name: string, isRem: boolean, badge: string) =>
      `${name} (${badge} ${isRem ? "left" : "used"}) · Left-click expand / Right-click hide`,
    dockGhostOnTip: "Ghost dodge ON (fades on hover so code stays visible)",
    dockGhostOffTip: "Enable coding ghost dodge on hover",
    dockGhostAria: "Toggle ghost dodge",
    dockSmartFocusOnTip: "Smart Focus ON (idle full apps collapse to +N, hover to expand)",
    dockSmartFocusOffTip: "Enable Smart Focus (highlight active burn & <30% apps, collapse idle to +N)",
    dockSmartFocusAria: "Toggle dock Smart Focus",
    dockFlipToH: "Switch to Horizontal Dock",
    dockFlipToV: "Switch to Vertical Side Strip",
    dockFlipAria: "Flip dock orientation",
    dockMinimizeTip: "Minimize dock bar to compact pill",
    dockMinimizeAria: "Minimize dock bar",
    dockRestoreTip: "Click to restore dock bar (Right-click for full panel, drag to move)",
    dockRestoreAria: "Restore dock bar",
    dockExpandTip: "Expand full quota panel",
    dockExpandAria: "Expand quota panel",
    dockDragTip: "Drag to move dock strip",
  },
} as const;
