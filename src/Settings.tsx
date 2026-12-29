import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  AccountType,
  AutoUpdateMode,
  Config,
  CustomAccount,
  IdeStatusbarTarget,
  LangId,
  McpHostStatus,
  ProviderSnapshot,
  ThemeId,
  UpdateInfo,
  WslHome,
} from "./types";
import { localizeBackendText, resolveLang, themeLabel } from "./i18n";
import { BrandIcon } from "./BrandIcon";

export const DEFAULT_CONFIG: Config = {
  theme: "obsidian-glass",
  lang: "zh",
  displayMode: "remaining",
  pollMinutes: 3,
  adaptivePoll: true,
  warnPercent: 80,
  criticalPercent: 95,
  pinned: false,
  launchAtLogin: true,
  showCapsule: true,
  capsuleMinimized: false,
  capsuleSmartFocus: false,
  capsuleEdgeSnap: true,
  capsuleClickThrough: false,
  capsuleAutoHideFullscreen: true,
  capsuleOrientation: "horizontal",
  capsuleStyle: "bars",
  capsuleGhost: true,
  hotkey: "Alt+Q",
  autoUpdateMode: "silent",
  notifyOnRecovery: true,
  webhookUrl: null,
  enabledApps: ["antigravity"],
  autoDiscover: false,
  disabled: [],
  capsuleHidden: [],
  cursorToken: null,
  traeToken: null,
  traeRegion: "cn",
  qoderToken: null,
  qoderRegion: "cn",
  codebuddyToken: null,
  aliyunApiKey: null,
  subscriptions: [],
  accounts: [],
};

const BUILTIN_CHANNELS: readonly [string, string, string][] = [
  ["antigravity", "Antigravity (反重力)", "Antigravity"],
  ["chatgpt-web", "ChatGPT & Dots (网页)", "ChatGPT & Dots (Web)"],
  ["claude-web", "Claude 网页版 (claude.ai)", "Claude Web (claude.ai)"],
  ["grok-web", "Grok / Grok Bot (网页)", "Grok / Grok Bot (Web)"],
  ["muse-web", "Meta Muse (muse.ai)", "Meta Muse (muse.ai)"],
  ["aliyun-coding", "阿里云百炼 Coding Plan", "Alibaba Bailian Coding Plan"],
  ["volcengine-coding", "火山方舟 Coding Plan", "Volcengine Ark Coding Plan"],
  ["vercel-web", "Vercel (用量 & AI 套餐)", "Vercel (Usage & AI)"],
  ["glm-coding", "智谱 GLM Coding Plan", "Zhipu GLM Coding Plan"],
  ["minimax-coding", "MiniMax Coding Plan", "MiniMax Coding Plan"],
  ["claude", "Claude Code", "Claude Code"],
  ["codex", "OpenAI Codex", "OpenAI Codex"],
  ["trae", "Trae / Trae CN", "Trae / Trae CN"],
  ["qoder", "Qoder / Qoder CN", "Qoder / Qoder CN"],
  ["zcode", "智谱 ZCode", "Zhipu ZCode"],
  ["codebuddy", "WorkBuddy / CodeBuddy", "WorkBuddy / CodeBuddy"],
  ["cursor", "Cursor", "Cursor"],
  ["windsurf", "Windsurf (Codeium)", "Windsurf (Codeium)"],
  ["copilot", "GitHub Copilot", "GitHub Copilot"],
  ["gemini", "Gemini CLI", "Gemini CLI"],
  ["kimi-code", "Kimi Code", "Kimi Code"],
  ["deepseek", "DeepSeek 开放平台", "DeepSeek Platform"],
  ["siliconflow", "硅基流动 SiliconFlow", "SiliconFlow"],
  ["openrouter", "OpenRouter", "OpenRouter"],
];

const ACCOUNT_TYPES: { value: AccountType; zh: string; en: string; needsBase: boolean; placeholder?: string }[] = [
  { value: "aliyun", zh: "阿里云百炼 Coding Plan", en: "Alibaba Bailian Coding Plan", needsBase: false },
  { value: "volcengine", zh: "火山方舟 Coding Plan (填 AK:SK)", en: "Volcengine Ark Coding Plan (AK:SK)", needsBase: false },
  { value: "glm", zh: "智谱 GLM Coding Plan", en: "Zhipu GLM Coding Plan", needsBase: false },
  { value: "minimax", zh: "MiniMax Coding Plan", en: "MiniMax Coding Plan", needsBase: false },
  { value: "kimi-code", zh: "Kimi Code 编程套餐", en: "Kimi Code Plan", needsBase: false },
  { value: "newapi", zh: "New-API / One-API 中转站", en: "New-API / One-API Relay", needsBase: true, placeholder: "https://relay.example.com" },
  { value: "deepseek", zh: "DeepSeek 余额", en: "DeepSeek Balance", needsBase: false },
  { value: "siliconflow", zh: "硅基流动余额", en: "SiliconFlow Balance", needsBase: false },
  { value: "openrouter", zh: "OpenRouter Credits", en: "OpenRouter Credits", needsBase: false },
  { value: "moonshot", zh: "Moonshot 按量余额", en: "Moonshot Balance", needsBase: false },
];

const THEME_IDS: ThemeId[] = [
  "obsidian-glass",
  "frost-glass",
  "antigravity-dark",
  "claude-light",
  "claude-dark",
  "system",
];

export function Settings({
  initial,
  allSnaps = [],
  inactive,
  demo,
  onThemePreview,
  onLangPreview,
  onConfigPreview,
  onSaved,
  onCancel,
}: {
  initial: Config | null;
  allSnaps?: ProviderSnapshot[];
  inactive: ProviderSnapshot[];
  demo: boolean;
  onThemePreview: (theme: ThemeId) => void;
  onLangPreview?: (lang: LangId) => void;
  onConfigPreview?: (next: Config) => void;
  onSaved: (c: Config) => void;
  onCancel: () => void;
}) {
  const [cfg, setCfg] = useState<Config>({
    ...DEFAULT_CONFIG,
    ...(initial ?? {}),
    enabledApps: initial?.enabledApps ?? DEFAULT_CONFIG.enabledApps,
    disabled: initial?.disabled ?? [],
    capsuleHidden: initial?.capsuleHidden ?? [],
  });
  const [pollInput, setPollInput] = useState<string>(String((initial ?? DEFAULT_CONFIG).pollMinutes));
  const [warnInput, setWarnInput] = useState<string>(String((initial ?? DEFAULT_CONFIG).warnPercent));
  const [critInput, setCritInput] = useState<string>(String((initial ?? DEFAULT_CONFIG).criticalPercent));
  const [autostart, setAutostart] = useState<boolean>(initial?.launchAtLogin ?? true);
  const [showIdeTokens, setShowIdeTokens] = useState(false);
  const [showInactive, setShowInactive] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [updateMsg, setUpdateMsg] = useState<string | null>(null);
  const [mcpHosts, setMcpHosts] = useState<McpHostStatus[]>(
    demo
      ? [
          { id: "antigravity", name: "Antigravity", configPath: "~/.gemini/config/mcp_config.json", detected: true, registered: false },
          { id: "claude", name: "Claude Code", configPath: "~/.claude.json", detected: true, registered: false },
          { id: "cursor", name: "Cursor", configPath: "~/.cursor/mcp.json", detected: true, registered: false },
        ]
      : [],
  );
  const [mcpBusy, setMcpBusy] = useState<string | null>(null);
  const [mcpMsg, setMcpMsg] = useState<string | null>(null);
  const [testingWebhook, setTestingWebhook] = useState(false);
  const [webhookMsg, setWebhookMsg] = useState<string | null>(null);
  const [wslHomes, setWslHomes] = useState<WslHome[]>([]);
  const [ideTargets, setIdeTargets] = useState<IdeStatusbarTarget[]>(
    demo
      ? [
          { id: "vscode", name: "VS Code", extDir: "~/.vscode/extensions", detected: true, installed: false },
          { id: "cursor", name: "Cursor", extDir: "~/.cursor/extensions", detected: true, installed: false },
        ]
      : [],
  );
  const [ideBusy, setIdeBusy] = useState<string | null>(null);
  const [ideMsg, setIdeMsg] = useState<string | null>(null);

  const lang = resolveLang(cfg.lang);
  const isEn = lang === "en";

  useEffect(() => {
    if (demo) return;
    invoke<boolean>("get_autostart").then(setAutostart).catch(() => {});
    invoke<McpHostStatus[]>("get_mcp_hosts_status").then(setMcpHosts).catch(() => {});
    invoke<WslHome[]>("get_wsl_environments").then(setWslHomes).catch(() => {});
    invoke<IdeStatusbarTarget[]>("get_ide_statusbar_targets").then(setIdeTargets).catch(() => {});
  }, [demo]);

  const handleInstallIdeStatusbar = async (targetId: string) => {
    setIdeBusy(targetId);
    setIdeMsg(null);
    setError(null);
    if (demo) {
      setIdeTargets((prev) =>
        prev.map((t) => (targetId === "all" || t.id === targetId ? { ...t, installed: true } : t)),
      );
      setIdeMsg(isEn ? "✓ Installed Status Bar Companion" : "✓ 已装入编辑器底部状态栏伴侣插件");
      setIdeBusy(null);
      return;
    }
    try {
      const next = await invoke<IdeStatusbarTarget[]>("install_ide_statusbar", { targetId });
      setIdeTargets(next);
      setIdeMsg(
        isEn
          ? "✓ Installed Status Bar Companion (Reload editor window once to activate)"
          : "✓ 已一键装入编辑器底部状态栏伴侣插件（在编辑器按 Ctrl+Shift+P 执行 Reload Window 即刻生效）",
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setIdeBusy(null);
    }
  };

  const handleCopyPsPrompt = async () => {
    try {
      const snippet = demo
        ? 'function prompt { "[$((quotatray status --prompt))] PS > " }'
        : await invoke<string>("get_powershell_prompt_snippet");
      if (typeof navigator !== "undefined" && navigator.clipboard) {
        await navigator.clipboard.writeText(snippet);
      }
      setIdeMsg(
        isEn
          ? "✓ Copied PowerShell $PROFILE prompt snippet to clipboard!"
          : "✓ 已复制 PowerShell 终端实时额度提示符代码到剪贴板（粘贴至 $PROFILE 即可）",
      );
    } catch (e) {
      setError(String(e));
    }
  };

  const handleRegisterMcp = async (hostId: string) => {
    setMcpBusy(hostId);
    setMcpMsg(null);
    setError(null);
    if (demo) {
      setMcpHosts((prev) =>
        prev.map((h) => (hostId === "all" || h.id === hostId ? { ...h, registered: true } : h)),
      );
      setMcpMsg(isEn ? "✓ Connected QuotaTray MCP Server" : "✓ 已一键写入 QuotaTray MCP 配置");
      setMcpBusy(null);
      return;
    }
    try {
      const updated = await invoke<McpHostStatus[]>("register_mcp_host", { hostId });
      setMcpHosts(updated);
      setMcpMsg(
        isEn
          ? "✓ Registered QuotaTray MCP Server (restart host IDE/CLI to take effect)"
          : "✓ 已写入 QuotaTray 本地 MCP 服务（重启对应 AI 工具即可生效）",
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setMcpBusy(null);
    }
  };

  const updateAccount = (idx: number, patch: Partial<CustomAccount>) => {
    setCfg({
      ...cfg,
      accounts: cfg.accounts.map((a, i) => (i === idx ? { ...a, ...patch } : a)),
    });
  };

  const addPreset = (type: AccountType) => {
    const sameCount = cfg.accounts.filter((a) => a.type === type).length + 1;
    const defaultAlias = sameCount >= 2 ? `#${sameCount}` : null;
    setCfg({
      ...cfg,
      accounts: [...cfg.accounts, { type, name: defaultAlias }],
    });
  };

  const handleTestWebhook = async () => {
    const u = (cfg.webhookUrl ?? "").trim();
    if (!u) {
      setError(isEn ? "Enter a Webhook URL first" : "请先输入 Webhook 推送地址");
      return;
    }
    setTestingWebhook(true);
    setWebhookMsg(null);
    setError(null);
    if (demo) {
      setWebhookMsg(isEn ? "✓ Test push sent" : "✓ 测试推送已成功发出");
      setTestingWebhook(false);
      return;
    }
    try {
      await invoke("test_webhook", { url: u });
      setWebhookMsg(
        isEn ? "✓ Test push delivered!" : "✓ 远程告警测试消息已送达（请在手机/群聊查收）",
      );
    } catch (e) {
      setError(String(e));
    } finally {
      setTestingWebhook(false);
    }
  };

  const toggleChannel = (id: string) => {
    if (id.startsWith("account:")) {
      const nextDisabled = cfg.disabled.includes(id)
        ? cfg.disabled.filter((d) => d !== id)
        : [...cfg.disabled, id];
      const next = { ...cfg, disabled: nextDisabled };
      setCfg(next);
      onConfigPreview?.(next);
      return;
    }
    const cur = cfg.enabledApps ?? [];
    const nextEnabled = cur.includes(id)
      ? cur.filter((x) => x !== id)
      : [...cur, id];
    const next = {
      ...cfg,
      enabledApps: nextEnabled,
      disabled: cfg.disabled.filter((d) => d !== id),
    };
    setCfg(next);
    onConfigPreview?.(next);
  };

  const persistDockConfig = (next: Config) => {
    setCfg(next);
    onConfigPreview?.(next);
    if (!demo) {
      invoke("save_config", { cfg: next }).catch(() => {});
    }
  };

  const toggleDockApp = (id: string) => {
    const cur = cfg.capsuleHidden ?? [];
    const nextHidden = cur.includes(id)
      ? cur.filter((h) => h !== id)
      : [...cur, id];
    persistDockConfig({ ...cfg, capsuleHidden: nextHidden });
  };

  // Build unified list of ALL selectable apps (built-in + discovered cc-switch + custom accounts)
  const allSelectableApps = useMemo(() => {
    const seen = new Set<string>();
    const list: { id: string; rawName: string; label: string; isOk: boolean; hasPct: boolean }[] = [];

    for (const s of allSnaps) {
      if (s.id === "config" || seen.has(s.id)) continue;
      seen.add(s.id);
      list.push({
        id: s.id,
        rawName: s.name,
        label: localizeBackendText(s.name, lang),
        isOk: s.status.kind === "ok" && s.windows.length > 0,
        hasPct: s.windows.some((w) => w.usedPercent != null),
      });
    }

    for (const [id, zhLabel, enLabel] of BUILTIN_CHANNELS) {
      if (seen.has(id)) continue;
      seen.add(id);
      list.push({
        id,
        rawName: zhLabel,
        label: isEn ? enLabel : zhLabel,
        isOk: false,
        hasPct: false,
      });
    }
    return list;
  }, [allSnaps, lang, isEn]);

  const dockCandidateApps = useMemo(
    () =>
      allSelectableApps.filter(
        (a) =>
          a.isOk &&
          !cfg.disabled.includes(a.id) &&
          (a.id.startsWith("account:") || (cfg.enabledApps ?? []).includes(a.id)),
      ),
    [allSelectableApps, cfg.disabled, cfg.enabledApps],
  );

  const selectAllDockApps = () => {
    persistDockConfig({ ...cfg, capsuleHidden: [] });
  };

  const selectPctOnlyDockApps = () => {
    const nonPctIds = dockCandidateApps.filter((a) => !a.hasPct).map((a) => a.id);
    persistDockConfig({ ...cfg, capsuleHidden: nonPctIds });
  };

  const handleTheme = (theme: ThemeId) => {
    setCfg({ ...cfg, theme });
    onThemePreview(theme);
  };

  const handleLang = (nextLang: LangId) => {
    setCfg({ ...cfg, lang: nextLang });
    onLangPreview?.(nextLang);
  };

  const handleCheckUpdate = async () => {
    setCheckingUpdate(true);
    setUpdateMsg(null);
    setError(null);
    if (demo) {
      const mock: UpdateInfo = {
        currentVersion: "1.0.0",
        latestVersion: "1.0.0",
        hasUpdate: false,
        releaseUrl: "https://github.com/cxMACD/quotatray/releases/latest",
        notes: "",
        assetName: null,
        assetUrl: null,
        sha256Url: null,
        securityVault: "Windows DPAPI",
      };
      setUpdateInfo(mock);
      setUpdateMsg(isEn ? "You're on the latest version (v1.0.0)" : "当前已是最新版本 (v1.0.0)");
      setCheckingUpdate(false);
      return;
    }
    try {
      const info = await invoke<UpdateInfo>("check_update");
      setUpdateInfo(info);
      if (!info.hasUpdate) {
        setUpdateMsg(
          isEn
            ? `You're on the latest version (v${info.currentVersion})`
            : `当前已是最新版本 (v${info.currentVersion})`,
        );
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleInstallUpdate = async () => {
    if (demo) return;
    setInstallingUpdate(true);
    setError(null);
    try {
      await invoke<string>("install_update");
      setUpdateMsg(
        isEn
          ? "Verified SHA-256 & launched installer…"
          : "SHA-256 校验通过，正在拉起安装向导…",
      );
    } catch (e) {
      setError(String(e));
      setInstallingUpdate(false);
    }
  };

  const toggleAutostart = async (next: boolean) => {
    setAutostart(next);
    setCfg((prev) => ({ ...prev, launchAtLogin: next }));
    if (!demo) {
      try {
        const actual = await invoke<boolean>("set_autostart", { enabled: next });
        setAutostart(actual);
        setCfg((prev) => ({ ...prev, launchAtLogin: actual }));
      } catch (e) {
        setError(String(e));
      }
    }
  };

  const save = async () => {
    setError(null);
    const parsedPoll = Number(pollInput.trim());
    const parsedWarn = Number(warnInput.trim());
    const parsedCrit = Number(critInput.trim());
    if (
      pollInput.trim() === "" ||
      warnInput.trim() === "" ||
      critInput.trim() === "" ||
      !Number.isFinite(parsedPoll) ||
      !Number.isFinite(parsedWarn) ||
      !Number.isFinite(parsedCrit)
    ) {
      setError(isEn ? "Thresholds and interval must be valid numbers" : "刷新间隔与阈值请输入有效数字");
      return;
    }
    const clampedPoll = Math.max(1, Math.min(60, Math.round(parsedPoll)));
    if (parsedWarn < 5 || parsedWarn >= 100 || parsedCrit <= 5 || parsedCrit > 100) {
      setError(isEn ? "Thresholds must be between 5% and 100%" : "阈值范围需在 5% ~ 100% 之间");
      return;
    }
    if (parsedWarn >= parsedCrit) {
      setError(isEn ? "Warning threshold must be lower than Critical threshold" : "预警阈值需小于临界阈值");
      return;
    }
    const missingBase = cfg.accounts.findIndex(
      (a) => a.type === "newapi" && !a.baseUrl?.trim(),
    );
    if (missingBase >= 0) {
      setError(
        isEn
          ? `Relay account #${missingBase + 1} requires a Base URL`
          : `第 ${missingBase + 1} 个中转站账户需填写 Base URL`,
      );
      return;
    }
    const nextCfg: Config = {
      ...cfg,
      pollMinutes: clampedPoll,
      warnPercent: parsedWarn,
      criticalPercent: parsedCrit,
    };
    if (demo) {
      onSaved(nextCfg);
      return;
    }
    setSaving(true);
    try {
      await invoke("save_config", { cfg: nextCfg });
      onSaved(nextCfg);
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="drawer">
      <div className="drawer-scroll">
        <section className="s-group">
          <div className="s-title">{isEn ? "Appearance & Language" : "材质、外观与语言"}</div>
          <div className="theme-grid three-col">
            {THEME_IDS.map((id) => (
              <button
                key={id}
                type="button"
                className={`theme-pill ${cfg.theme === id ? "active" : ""}`}
                onClick={() => handleTheme(id)}
              >
                {themeLabel(id, lang)}
              </button>
            ))}
          </div>

          <div className="mode-row">
            <span>{isEn ? "Language" : "界面语言"}</span>
            <div className="seg-pair">
              <button
                type="button"
                className={`seg-btn ${cfg.lang === "zh" ? "active" : ""}`}
                onClick={() => handleLang("zh")}
              >
                简体中文
              </button>
              <button
                type="button"
                className={`seg-btn ${cfg.lang === "en" ? "active" : ""}`}
                onClick={() => handleLang("en")}
              >
                English
              </button>
              <button
                type="button"
                className={`seg-btn ${cfg.lang === "system" ? "active" : ""}`}
                onClick={() => handleLang("system")}
              >
                {isEn ? "Auto" : "跟随系统"}
              </button>
            </div>
          </div>

          <div className="mode-row">
            <span>{isEn ? "Metric Mode" : "数值展示习惯"}</span>
            <div className="seg-pair">
              <button
                type="button"
                className={`seg-btn ${cfg.displayMode === "remaining" ? "active" : ""}`}
                onClick={() => setCfg({ ...cfg, displayMode: "remaining" })}
              >
                {isEn ? "Remaining %" : "电量剩余 %"}
              </button>
              <button
                type="button"
                className={`seg-btn ${cfg.displayMode === "used" ? "active" : ""}`}
                onClick={() => setCfg({ ...cfg, displayMode: "used" })}
              >
                {isEn ? "Used %" : "累计已用 %"}
              </button>
            </div>
          </div>
        </section>

        <section className="s-group">
          <div className="s-title">{isEn ? "Desktop Dock Strip" : "桌面配额胶囊条 (Dock Strip)"}</div>
          <label className="check-row">
            <input
              type="checkbox"
              checked={cfg.showCapsule}
              onChange={(e) => setCfg({ ...cfg, showCapsule: e.target.checked })}
            />
            <span>{isEn ? "Show always-on-top multi-agent dock strip" : "在桌面常驻多图标配额胶囊条"}</span>
          </label>
          <label className="check-row">
            <input
              type="checkbox"
              checked={cfg.capsuleGhost}
              onChange={(e) => setCfg({ ...cfg, capsuleGhost: e.target.checked })}
            />
            <span>{isEn ? "Coding ghost dodge (auto-fade on hover)" : "编码防挡幽灵避让（鼠标移入自动半透明）"}</span>
          </label>
          <label className="check-row">
            <input
              type="checkbox"
              checked={Boolean(cfg.capsuleSmartFocus)}
              onChange={(e) => setCfg({ ...cfg, capsuleSmartFocus: e.target.checked })}
            />
            <span>
              {isEn
                ? "Smart Focus (show active burn & <30% apps; fold idle full apps into +N)"
                : "智能聚焦模式（仅展开正在消耗或余量 <30% 应用，满额闲置折叠为 +N，移入展开）"}
            </span>
          </label>
          <label className="check-row">
            <input
              type="checkbox"
              checked={cfg.capsuleEdgeSnap ?? true}
              onChange={(e) => setCfg({ ...cfg, capsuleEdgeSnap: e.target.checked })}
            />
            <span>
              {isEn
                ? "Magnetic Edge Auto-Hide (collapse to 8px glow bar at screen edges, hover to slide out)"
                : "贴边磁吸自动隐藏（拖至屏幕左/右/上边缘自动缩为 8px 呼吸灯条，鼠标移入丝滑滑出）"}
            </span>
          </label>
          <label className="check-row">
            <input
              type="checkbox"
              checked={Boolean(cfg.capsuleClickThrough)}
              onChange={(e) => {
                const val = e.target.checked;
                setCfg({ ...cfg, capsuleClickThrough: val });
                if (!demo) invoke("set_capsule_click_through", { enabled: val }).catch(() => {});
              }}
            />
            <span>
              {isEn
                ? "Click-Through HUD Lock (mouse clicks pass through; unlock anytime in Tray menu)"
                : "鼠标穿透锁定 HUD（鼠标点击直接穿透到底层代码/网页，托盘右键可随时解锁）"}
            </span>
          </label>
          <label className="check-row">
            <input
              type="checkbox"
              checked={cfg.capsuleAutoHideFullscreen ?? true}
              onChange={(e) => setCfg({ ...cfg, capsuleAutoHideFullscreen: e.target.checked })}
            />
            <span>
              {isEn
                ? "Fullscreen Do-Not-Disturb (auto-hide during fullscreen games, videos & slides)"
                : "全屏游戏 / 会议演示 / 视频时自动隐身免打扰"}
            </span>
          </label>
          <div className="mode-row">
            <span>{isEn ? "Orientation" : "排列方向"}</span>
            <div className="seg-pair">
              <button
                type="button"
                className={`seg-btn ${cfg.capsuleOrientation === "horizontal" ? "active" : ""}`}
                onClick={() => setCfg({ ...cfg, capsuleOrientation: "horizontal" })}
              >
                {isEn ? "Horizontal" : "横向胶囊条"}
              </button>
              <button
                type="button"
                className={`seg-btn ${cfg.capsuleOrientation === "vertical" ? "active" : ""}`}
                onClick={() => setCfg({ ...cfg, capsuleOrientation: "vertical" })}
              >
                {isEn ? "Vertical" : "纵向侧边条"}
              </button>
            </div>
          </div>
          <div className="mode-row">
            <span>{isEn ? "Gauge Style" : "表盘视觉形态"}</span>
            <div className="seg-pair">
              <button
                type="button"
                className={`seg-btn ${(cfg.capsuleStyle ?? "bars") === "bars" ? "active" : ""}`}
                onClick={() => setCfg({ ...cfg, capsuleStyle: "bars" })}
              >
                {isEn ? "Numeric Bars" : "数字进度条"}
              </button>
              <button
                type="button"
                className={`seg-btn ${cfg.capsuleStyle === "rings" ? "active" : ""}`}
                onClick={() => setCfg({ ...cfg, capsuleStyle: "rings" })}
              >
                {isEn ? "360° Arc Rings" : "极简圆环表盘"}
              </button>
            </div>
          </div>

          <div className="setting-stack">
            <span>{isEn ? "Focus Profile" : "专注场景预设"}</span>
            <div className="seg-pair full-width">
              {[
                { id: "coding", zh: "日常写码", en: "Coding", style: "bars" as const, mini: false, smart: false, warn: 80 },
                { id: "sprint", zh: "深夜冲刺", en: "Sprint", style: "rings" as const, mini: false, smart: true, warn: 70 },
                { id: "minimal", zh: "极简摸鱼", en: "Minimal", style: "rings" as const, mini: true, smart: true, warn: 85 },
              ].map((p) => (
                <button
                  key={p.id}
                  type="button"
                  className={`seg-btn ${cfg.activeProfile === p.id ? "active" : ""}`}
                  onClick={() =>
                    setCfg({
                      ...cfg,
                      activeProfile: p.id,
                      capsuleStyle: p.style,
                      capsuleMinimized: p.mini,
                      capsuleSmartFocus: p.smart,
                      warnPercent: p.warn,
                    })
                  }
                >
                  {isEn ? p.en : p.zh}
                </button>
              ))}
            </div>
          </div>

          <div className="setting-stack">
            <span>{isEn ? "Minimized Pill Plan" : "缩小后固定显示的套餐"}</span>
            <select
              className="full-select"
              value={
                cfg.capsuleMiniProvider
                  ? `${cfg.capsuleMiniProvider}::${cfg.capsuleMiniWindow ?? ""}`
                  : ""
              }
              onChange={(e) => {
                const raw = e.target.value;
                if (!raw) {
                  setCfg({ ...cfg, capsuleMiniProvider: null, capsuleMiniWindow: null });
                  return;
                }
                const [pid, wid] = raw.split("::");
                setCfg({
                  ...cfg,
                  capsuleMiniProvider: pid,
                  capsuleMiniWindow: wid || null,
                });
              }}
            >
              <option value="">{isEn ? "Auto (Most Urgent)" : "自动最紧急"}</option>
              {allSnaps
                .filter((s) => s.status.kind === "ok")
                .flatMap((s) =>
                  s.windows
                    .filter((w) => w.usedPercent != null || w.detail)
                    .map((w) => (
                      <option key={`${s.id}::${w.id}`} value={`${s.id}::${w.id}`}>
                        {`${localizeBackendText(s.name, lang)} · ${localizeBackendText(w.label, lang)}`}
                      </option>
                    )),
                )}
            </select>
          </div>

          <label className="check-row compact align-top">
            <input
              type="checkbox"
              checked={cfg.burnSpikeAlert ?? true}
              onChange={(e) => setCfg({ ...cfg, burnSpikeAlert: e.target.checked })}
            />
            <span>
              {isEn
                ? "Burn-Spike Guard (alert if >18%/h on 5h or >6%/h on weekly)"
                : "异常暴烧急刹车（5h>18%/h 或周限>6%/h 时弹窗并点名耗额项目）"}
            </span>
          </label>

          <div className="setting-stack">
            <span>{isEn ? "Harvest Alarm (hrs before reset / min %)" : "临期重置清仓闹钟（提前小时 / 最低剩余%）"}</span>
            <div className="inline-num-pair">
              <input
                type="number"
                min={0}
                max={48}
                value={cfg.harvestAlarmHours ?? 4}
                onChange={(e) => setCfg({ ...cfg, harvestAlarmHours: Math.max(0, Number(e.target.value) || 0) })}
              />
              <span className="inline-unit">h</span>
              <input
                type="number"
                min={5}
                max={95}
                value={cfg.harvestAlarmMinRemaining ?? 40}
                onChange={(e) => setCfg({ ...cfg, harvestAlarmMinRemaining: Math.max(5, Math.min(95, Number(e.target.value) || 40)) })}
              />
              <span className="inline-unit">%</span>
            </div>
          </div>

          <div className="hotkey-row">
            <span>{isEn ? "Web Login Browser" : "网页登录默认浏览器"}</span>
            <select
              value={cfg.preferredLoginBrowser ?? ""}
              onChange={(e) =>
                setCfg({
                  ...cfg,
                  preferredLoginBrowser: e.target.value ? e.target.value : null,
                })
              }
            >
              <option value="">{isEn ? "Ask every time" : "每次询问"}</option>
              <option value="ego">{isEn ? "ego Browser" : "ego 浏览器"}</option>
              <option value="turbo">{isEn ? "Turbo Browser" : "Turbo 浏览器"}</option>
              <option value="chrome">Google Chrome</option>
              <option value="edge">Microsoft Edge</option>
              <option value="system">{isEn ? "System Default" : "系统默认浏览器"}</option>
            </select>
          </div>

          {dockCandidateApps.length > 0 && (
            <div className="app-picker-block">
              <div className="app-picker-head">
                <span>
                  {isEn
                    ? "Apps on Dock Bar (unchecked removed, 0 gap)"
                    : "标签栏显示的应用（取消勾选即彻底移除不留空）"}
                </span>
                <div className="quick-filter-btns">
                  <button type="button" className="btn-mini" onClick={selectAllDockApps}>
                    {isEn ? "All" : "全选"}
                  </button>
                  <button type="button" className="btn-mini" onClick={selectPctOnlyDockApps}>
                    {isEn ? "Quota %" : "仅百分比"}
                  </button>
                </div>
              </div>
              <div className="app-chip-grid">
                {dockCandidateApps.map((app) => {
                  const shown = !(cfg.capsuleHidden ?? []).includes(app.id);
                  return (
                    <button
                      key={app.id}
                      type="button"
                      className={`app-pick-chip ${shown ? "selected" : "unselected"}`}
                      onClick={() => toggleDockApp(app.id)}
                      aria-pressed={shown}
                    >
                      <BrandIcon id={app.id} name={app.rawName} size={17} />
                      <span className="app-pick-name">{app.label}</span>
                      <span className="app-pick-mark">{shown ? "✓" : ""}</span>
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </section>

        <section className="s-group">
          <div className="s-title">
            {isEn
              ? "Coding Plans, Multi-Account & Rate-Limit Probe"
              : "Coding Plan、同平台多账号并排与 API 限流直测"}
          </div>
          <div className="token-item">
            <span>
              {isEn
                ? "Vercel Access Token (Optional REST API verification · DPAPI sealed)"
                : "Vercel Access Token（可选直连校验，也可直接网页登录同步 · DPAPI 加密）"}
            </span>
            <input
              type="password"
              placeholder={isEn ? "Paste Vercel Personal Access Token" : "可选填入 Vercel Token（在 vercel.com/account/tokens 生成）"}
              value={cfg.vercelToken ?? ""}
              onChange={(e) => setCfg({ ...cfg, vercelToken: e.target.value || null })}
            />
          </div>

          <div className="token-item">
            <span>
              {isEn
                ? "Alibaba Bailian Coding Plan API Key (Live HTTP 429 Rate-Limit Probe)"
                : "阿里云百炼 Coding Plan API Key（实时 HTTP 429 限流探针 · DPAPI 加密）"}
            </span>
            <input
              type="password"
              placeholder={
                isEn
                  ? "Paste sk-sp-... or DashScope API Key to detect rate-limiting instantly"
                  : "填入百炼 Coding Plan Key (sk-sp-...)，一旦被限流立即秒变红色 0% 告警"
              }
              value={cfg.aliyunApiKey ?? ""}
              onChange={(e) => setCfg({ ...cfg, aliyunApiKey: e.target.value || null })}
            />
          </div>
          <div className="mcp-desc">
            {isEn
              ? "Click any + button multiple times to monitor multiple accounts of the same platform side-by-side:"
              : "支持同平台多账号并排监控（多次点击下方 + 即可添加第 2、第 3 个同平台账号并独立挂在胶囊条）："}
          </div>
          <div className="preset-chips">
            <button type="button" className="chip-add" onClick={() => addPreset("aliyun")}>
              {isEn ? "+ Bailian" : "+ 阿里云百炼"}
            </button>
            <button type="button" className="chip-add" onClick={() => addPreset("volcengine")}>
              {isEn ? "+ Volcengine" : "+ 火山方舟"}
            </button>
            <button type="button" className="chip-add" onClick={() => addPreset("glm")}>
              {isEn ? "+ Zhipu GLM" : "+ 智谱 GLM"}
            </button>
            <button type="button" className="chip-add" onClick={() => addPreset("minimax")}>+ MiniMax</button>
            <button type="button" className="chip-add" onClick={() => addPreset("kimi-code")}>+ Kimi Code</button>
            <button type="button" className="chip-add" onClick={() => addPreset("deepseek")}>+ DeepSeek</button>
            <button type="button" className="chip-add" onClick={() => addPreset("siliconflow")}>
              {isEn ? "+ SiliconFlow" : "+ 硅基流动"}
            </button>
            <button type="button" className="chip-add" onClick={() => addPreset("openrouter")}>+ OpenRouter</button>
            <button type="button" className="chip-add" onClick={() => addPreset("newapi")}>
              {isEn ? "+ Relay" : "+ 中转站"}
            </button>
          </div>

          {cfg.accounts.map((acc, i) => {
            const meta = ACCOUNT_TYPES.find((x) => x.value === acc.type);
            return (
              <div className="acc-box" key={i}>
                <div className="acc-head">
                  <select
                    value={acc.type}
                    onChange={(e) => updateAccount(i, { type: e.target.value as AccountType })}
                  >
                    {ACCOUNT_TYPES.map((t) => (
                      <option key={t.value} value={t.value}>{isEn ? t.en : t.zh}</option>
                    ))}
                  </select>
                  <button
                    type="button"
                    className="btn-text danger"
                    onClick={() => setCfg({ ...cfg, accounts: cfg.accounts.filter((_, j) => j !== i) })}
                  >
                    {isEn ? "Remove" : "移除"}
                  </button>
                </div>
                <input
                  placeholder={isEn ? "Custom display name (optional)" : "自定义名称（可选）"}
                  value={acc.name ?? ""}
                  onChange={(e) => updateAccount(i, { name: e.target.value || null })}
                />
                {(meta?.needsBase || acc.type === "glm" || acc.type === "minimax") && (
                  <input
                    placeholder={
                      meta?.placeholder ??
                      (isEn ? "Optional custom endpoint URL" : "可选自定义域名（默认国内官方端点）")
                    }
                    value={acc.baseUrl ?? ""}
                    onChange={(e) => updateAccount(i, { baseUrl: e.target.value || null })}
                  />
                )}
                <input
                  type="password"
                  placeholder={isEn ? "API Key (stored locally only)" : "API Key（仅保存在本机）"}
                  value={acc.apiKey ?? ""}
                  onChange={(e) => updateAccount(i, { apiKey: e.target.value || null })}
                />
              </div>
            );
          })}
        </section>

        <section className="s-group">
          <button
            type="button"
            className="collapse-btn"
            onClick={() => setShowIdeTokens(!showIdeTokens)}
          >
            <span>
              {isEn
                ? "IDE Quota Tokens (Trae / Qoder / WorkBuddy / Cursor)"
                : "IDE 细项额度令牌（Trae / Qoder / WorkBuddy / Cursor）"}
            </span>
            <span>{showIdeTokens ? "▾" : "▸"}</span>
          </button>
          {showIdeTokens && (
            <div className="ide-tokens">
              <div className="token-item">
                <div className="token-row">
                  <span>Trae Token</span>
                  <select
                    value={cfg.traeRegion}
                    onChange={(e) => setCfg({ ...cfg, traeRegion: e.target.value })}
                  >
                    <option value="cn">{isEn ? "CN (trae.com.cn)" : "国内版 (trae.com.cn)"}</option>
                    <option value="global">{isEn ? "Global (trae.ai)" : "国际版 (trae.ai)"}</option>
                  </select>
                </div>
                <input
                  type="password"
                  placeholder={
                    isEn
                      ? "Paste Cloud-IDE-JWT for Pro / Extra Pack breakdown"
                      : "粘贴 Cloud-IDE-JWT 可查 Pro / 加油包精确余量"
                  }
                  value={cfg.traeToken ?? ""}
                  onChange={(e) => setCfg({ ...cfg, traeToken: e.target.value || null })}
                />
              </div>

              <div className="token-item">
                <div className="token-row">
                  <span>Qoder PAT</span>
                  <select
                    value={cfg.qoderRegion}
                    onChange={(e) => setCfg({ ...cfg, qoderRegion: e.target.value })}
                  >
                    <option value="cn">{isEn ? "CN (qoder.com.cn)" : "国内版 (qoder.com.cn)"}</option>
                    <option value="global">{isEn ? "Global (qoder.com)" : "国际版 (qoder.com)"}</option>
                  </select>
                </div>
                <input
                  type="password"
                  placeholder={
                    isEn ? "Paste Qoder PAT / Session Token for Credits" : "粘贴 Qoder PAT / Session Token 查 Credits"
                  }
                  value={cfg.qoderToken ?? ""}
                  onChange={(e) => setCfg({ ...cfg, qoderToken: e.target.value || null })}
                />
              </div>

              <div className="token-item">
                <span>WorkBuddy / CodeBuddy Token</span>
                <input
                  type="password"
                  placeholder={isEn ? "Paste Bearer Token for monthly Credits" : "粘贴 Bearer Token 查询月度 Credits"}
                  value={cfg.codebuddyToken ?? ""}
                  onChange={(e) => setCfg({ ...cfg, codebuddyToken: e.target.value || null })}
                />
              </div>

              <div className="token-item">
                <span>Cursor Session Token</span>
                <input
                  type="password"
                  placeholder={isEn ? "Paste WorkosCursorSessionToken or JWT" : "粘贴 WorkosCursorSessionToken 或 JWT"}
                  value={cfg.cursorToken ?? ""}
                  onChange={(e) => setCfg({ ...cfg, cursorToken: e.target.value || null })}
                />
              </div>
            </div>
          )}
        </section>

        <section className="s-group">
          <div className="s-title">{isEn ? "Channels & Automation" : "监控渠道与自动化"}</div>
          <label className="check-row">
            <input
              type="checkbox"
              checked={cfg.autoDiscover}
              onChange={(e) => setCfg({ ...cfg, autoDiscover: e.target.checked })}
            />
            <span>
              {isEn
                ? "Auto-discover cc-switch & CLI upstream gateway quotas (read-only)"
                : "自动只读识别 cc-switch 与 CLI 上游网关额度"}
            </span>
          </label>
          <label className="check-row">
            <input
              type="checkbox"
              checked={autostart}
              onChange={(e) => toggleAutostart(e.target.checked)}
            />
            <span>{isEn ? "Launch at Windows login in system tray" : "开机自动启动并常驻托盘"}</span>
          </label>

          <div className="app-picker-block">
            <div className="app-picker-head">
              <span>
                {isEn
                  ? "Displayed Apps in Main Panel & Monitoring"
                  : "主面板监控与显示的应用（点击图标启用/隐藏）"}
              </span>
            </div>
            <div className="app-chip-grid">
              {allSelectableApps.map((app) => {
                const enabled = app.id.startsWith("account:")
                  ? !cfg.disabled.includes(app.id)
                  : (cfg.enabledApps ?? []).includes(app.id) && !cfg.disabled.includes(app.id);
                return (
                  <button
                    key={app.id}
                    type="button"
                    className={`app-pick-chip ${enabled ? "selected" : "unselected"}`}
                    onClick={() => toggleChannel(app.id)}
                    aria-pressed={enabled}
                  >
                    <BrandIcon id={app.id} name={app.rawName} size={17} />
                    <span className="app-pick-name">{app.label}</span>
                    <span className="app-pick-mark">{enabled ? "✓" : ""}</span>
                  </button>
                );
              })}
            </div>
          </div>
        </section>

        <section className="s-group">
          <div className="s-title">{isEn ? "Polling & Alert Thresholds" : "轮询与阈值提醒"}</div>
          <div className="num-grid">
            <label>
              <span>{isEn ? "Poll (min)" : "刷新 (分)"}</span>
              <input
                type="number"
                min={1}
                max={60}
                value={pollInput}
                onChange={(e) => setPollInput(e.target.value)}
              />
            </label>
            <label>
              <span>{isEn ? "Warn Used %" : "预警已用 %"}</span>
              <input
                type="number"
                min={5}
                max={99}
                value={warnInput}
                onChange={(e) => setWarnInput(e.target.value)}
              />
            </label>
            <label>
              <span>{isEn ? "Crit Used %" : "临界已用 %"}</span>
              <input
                type="number"
                min={10}
                max={100}
                value={critInput}
                onChange={(e) => setCritInput(e.target.value)}
              />
            </label>
          </div>
          <label className="check-row">
            <input
              type="checkbox"
              checked={cfg.adaptivePoll ?? true}
              onChange={(e) => setCfg({ ...cfg, adaptivePoll: e.target.checked })}
            />
            <span>
              {isEn
                ? "Adaptive frequency governor (60s fast tracking during active burn, idle backoff)"
                : "智能自适应变频轮询（活跃掉血时 60s 加密追踪，长期闲置自动降频省电）"}
            </span>
          </label>
          <label className="check-row">
            <input
              type="checkbox"
              checked={cfg.notifyOnRecovery ?? true}
              onChange={(e) => setCfg({ ...cfg, notifyOnRecovery: e.target.checked })}
            />
            <span>
              {isEn
                ? "Rate-Limit Unblock Alarm (instant notification the moment an exhausted pool recovers)"
                : "限流解封回血闹钟（被限流/耗尽的额度窗口恢复可用时第一时间弹出回血提醒）"}
            </span>
          </label>
          <label className="hotkey-row">
            <span>{isEn ? "Global Hotkey" : "呼出热键"}</span>
            <input
              value={cfg.hotkey}
              placeholder="Alt+Q"
              onChange={(e) => setCfg({ ...cfg, hotkey: e.target.value })}
            />
          </label>
          <div className="token-item">
            <span>
              {isEn
                ? "Remote Rate-Limit Webhook (Feishu / DingTalk / WeCom / Bark / Discord / Slack)"
                : "远程挂机限流告警 Webhook（支持飞书 / 钉钉 / 企微 / Bark / Slack / Discord）"}
            </span>
            <div className="webhook-row">
              <input
                type="url"
                placeholder="https://open.feishu.cn/open-apis/bot/v2/hook/..."
                value={cfg.webhookUrl ?? ""}
                onChange={(e) => setCfg({ ...cfg, webhookUrl: e.target.value || null })}
              />
              <button
                type="button"
                className="btn-secondary compact-btn"
                onClick={handleTestWebhook}
                disabled={testingWebhook}
              >
                {testingWebhook ? "…" : (isEn ? "Test" : "测试推送")}
              </button>
            </div>
            {webhookMsg && <div className="update-ok">{webhookMsg}</div>}
          </div>
        </section>

        <section className="s-group">
          <div className="s-title">
            {isEn
              ? "IDE Bottom Status Bar, Terminal Prompt & WSL2 Bridge"
              : "编辑器底部状态栏直投、终端提示符 & WSL2 跨子系统穿透"}
          </div>
          <div className="vault-badge">
            <span className="vault-dot" />
            <span>
              {wslHomes.length > 0
                ? (isEn
                    ? `WSL2 Auto-Bridge Active: ${wslHomes.map((w) => `${w.distro} (${w.detectedTools.join(", ")})`).join(" · ")}`
                    : `WSL2 跨子系统已穿透：${wslHomes.map((w) => `${w.distro} (${w.detectedTools.join(" / ")})`).join(" · ")}`)
                : (isEn
                    ? "WSL2 Auto-Bridge Ready (penetrates \\\\wsl.localhost automatically when WSL2 is active)"
                    : "WSL2 跨子系统自动穿透已就绪（启动 Ubuntu/WSL2 时自动只读聚合子系统内 Claude / Codex / Gemini 额度）")}
            </span>
          </div>
          <div className="mcp-host-list">
            {ideTargets.map((ide) => (
              <div key={ide.id} className="mcp-host-row">
                <div className="mcp-host-meta">
                  <strong>{ide.name}</strong>
                  <span title={ide.extDir}>
                    {ide.installed
                      ? (isEn ? "Status Bar Installed ✓" : "状态栏伴侣已装入 ✓")
                      : ide.detected
                        ? (isEn ? "Detected on PC" : "已检出编辑器扩展目录")
                        : (isEn ? "Optional" : "可安装")}
                  </span>
                </div>
                <button
                  type="button"
                  className={ide.installed ? "btn-secondary compact-btn" : "btn-primary compact-btn"}
                  disabled={ideBusy !== null}
                  onClick={() => handleInstallIdeStatusbar(ide.id)}
                >
                  {ideBusy === ide.id
                    ? "…"
                    : ide.installed
                      ? (isEn ? "Reinstall" : "更新插件")
                      : (isEn ? "Install to Status Bar" : "一键装入状态栏")}
                </button>
              </div>
            ))}
          </div>
          <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
            {ideTargets.some((t) => t.detected && !t.installed) && (
              <button
                type="button"
                className="btn-primary compact-btn"
                disabled={ideBusy !== null}
                onClick={() => handleInstallIdeStatusbar("all")}
              >
                {isEn ? "Install to All Detected IDEs" : "一键装入全部编辑器状态栏"}
              </button>
            )}
            <button
              type="button"
              className="btn-secondary compact-btn"
              onClick={handleCopyPsPrompt}
            >
              {isEn ? "Copy PowerShell Prompt Snippet" : "复制 PowerShell 终端实时额度提示符"}
            </button>
          </div>
          {ideMsg && <div className="update-ok">{ideMsg}</div>}
        </section>

        <section className="s-group">
          <div className="s-title">
            {isEn ? "Agent Quota Self-Awareness (Local MCP Server)" : "AI 智能体额度自感知 (内置 MCP Server)"}
          </div>
          <div className="mcp-desc">
            {isEn
              ? "Exposes read-only local quota & burn-rate tools (quotatray mcp) so Antigravity, Claude Code, and Cursor can check remaining budgets before running heavy tasks."
              : "开启后向本地 AI 编程工具提供只读额度与燃烧速率查询（quotatray.exe mcp），让智能体在快耗尽前自动收敛开销、避免跑到一半断流。"}
          </div>
          <div className="mcp-host-list">
            {mcpHosts.map((h) => (
              <div key={h.id} className="mcp-host-row">
                <div className="mcp-host-meta">
                  <strong>{h.name}</strong>
                  <span title={h.configPath}>
                    {h.registered
                      ? (isEn ? "Connected" : "已接入 ✓")
                      : h.detected
                        ? (isEn ? "Detected on PC" : "已检测到本机环境")
                        : (isEn ? "Not installed" : "未检出目录")}
                  </span>
                </div>
                <button
                  type="button"
                  className={h.registered ? "btn-secondary compact-btn" : "btn-primary compact-btn"}
                  disabled={mcpBusy !== null}
                  onClick={() => handleRegisterMcp(h.id)}
                >
                  {mcpBusy === h.id
                    ? "…"
                    : h.registered
                      ? (isEn ? "Update Path" : "刷新路径")
                      : (isEn ? "1-Click Connect" : "一键接入")}
                </button>
              </div>
            ))}
          </div>
          {mcpHosts.some((h) => h.detected && !h.registered) && (
            <button
              type="button"
              className="btn-secondary compact-btn full-width"
              disabled={mcpBusy !== null}
              onClick={() => handleRegisterMcp("all")}
            >
              {isEn ? "Connect All Detected AI Tools" : "一键接入全部已检测到的 AI 工具"}
            </button>
          )}
          {mcpMsg && <div className="update-ok">{mcpMsg}</div>}
        </section>

        <section className="s-group">
          <div className="s-title">{isEn ? "Security & Online Update" : "安全加密与在线更新"}</div>
          <div className="vault-badge">
            <span className="vault-dot" />
            <span>
              {isEn
                ? `Credential Vault: ${updateInfo?.securityVault ?? "Windows DPAPI"} Hardware/OS-Bound Encryption`
                : `本地凭据保险箱：${updateInfo?.securityVault ?? "Windows DPAPI"} 系统级加密落盘已启用`}
            </span>
          </div>
          <div className="mode-row">
            <span>{isEn ? "Auto-Update Policy" : "自动更新策略（每 6 小时巡检）"}</span>
            <select
              value={cfg.autoUpdateMode ?? "silent"}
              onChange={(e) =>
                setCfg({ ...cfg, autoUpdateMode: e.target.value as AutoUpdateMode })
              }
            >
              <option value="silent">
                {isEn ? "Silent Hot-Update (SHA-256 Verified)" : "全自动静默热更新（强制 SHA-256）"}
              </option>
              <option value="notify">
                {isEn ? "Notify Only" : "仅通知新版本（手动确认）"}
              </option>
              <option value="off">
                {isEn ? "Off (Manual Only)" : "关闭后台自动检查"}
              </option>
            </select>
          </div>
          <div className="update-row">
            <span className="ver-label">QuotaTray v{updateInfo?.currentVersion ?? "1.3.0"} · MIT</span>
            <button
              type="button"
              className="btn-secondary compact-btn"
              onClick={handleCheckUpdate}
              disabled={checkingUpdate || installingUpdate}
            >
              {checkingUpdate
                ? (isEn ? "Checking…" : "检查中…")
                : (isEn ? "Check for Updates" : "检查更新")}
            </button>
          </div>
          {updateMsg && <div className="update-ok">{updateMsg}</div>}
          {updateInfo?.hasUpdate && (
            <div className="update-box">
              <div className="update-box-head">
                <strong>
                  {isEn
                    ? `New Release v${updateInfo.latestVersion} Available`
                    : `发现新版本 v${updateInfo.latestVersion}`}
                </strong>
                <button
                  type="button"
                  className="btn-text"
                  onClick={() => {
                    if (!demo) openUrl(updateInfo.releaseUrl).catch(() => {});
                  }}
                >
                  {isEn ? "Notes ↗" : "更新说明 ↗"}
                </button>
              </div>
              <button
                type="button"
                className="btn-primary full-width"
                onClick={handleInstallUpdate}
                disabled={installingUpdate}
              >
                {installingUpdate
                  ? (isEn ? "Downloading & Verifying SHA-256…" : "正在下载并校验 SHA-256…")
                  : (isEn ? "Verify SHA-256 & Install Update" : "一键校验 SHA-256 并升级")}
              </button>
            </div>
          )}
        </section>

        {inactive.length > 0 && (
          <section className="s-group">
            <button
              type="button"
              className="collapse-btn"
              onClick={() => setShowInactive(!showInactive)}
            >
              <span>
                {isEn
                  ? `Unconfigured Channels (${inactive.length})`
                  : `当前未检出登录的渠道 (${inactive.length})`}
              </span>
              <span>{showInactive ? "▾" : "▸"}</span>
            </button>
            {showInactive && (
              <div className="inactive-list">
                {inactive.map((s) => (
                  <div key={s.id} className="inactive-item">
                    <strong>{localizeBackendText(s.name, lang)}</strong>
                    <span>
                      {s.status.kind === "notConfigured"
                        ? localizeBackendText(s.status.hint, lang)
                        : ""}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </section>
        )}

        {error && <div className="q-error-box">{error}</div>}
      </div>

      <footer className="drawer-foot">
        <button type="button" className="btn-secondary" onClick={onCancel}>
          {isEn ? "Back" : "返回"}
        </button>
        <button type="button" className="btn-primary" onClick={save} disabled={saving}>
          {saving ? (isEn ? "Saving…" : "保存中…") : (isEn ? "Save & Apply" : "保存并生效")}
        </button>
      </footer>
    </div>
  );
}
