import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Config, ProviderSnapshot } from "./types";
import { BrandIcon } from "./BrandIcon";
import { localizeBackendText, resolveLang } from "./i18n";

export interface CatalogItem {
  id: string;
  zh: string;
  en: string;
  group: "cycle" | "credits";
  isWebLogin?: boolean;
}

export const APP_CATALOG: CatalogItem[] = [
  // Group 1: Time-Window Resetting Quotas (5h / 2h / Weekly / Monthly reset %)
  { id: "antigravity", zh: "Antigravity (反重力)", en: "Antigravity", group: "cycle" },
  { id: "chatgpt-web", zh: "ChatGPT & Dots (网页)", en: "ChatGPT & Dots (Web)", group: "cycle", isWebLogin: true },
  { id: "claude-web", zh: "Claude 网页版 (claude.ai)", en: "Claude Web (claude.ai)", group: "cycle", isWebLogin: true },
  { id: "grok-web", zh: "Grok / Grok Bot (网页)", en: "Grok / Grok Bot (Web)", group: "cycle", isWebLogin: true },
  { id: "muse-web", zh: "Meta Muse (muse.ai)", en: "Meta Muse (muse.ai)", group: "cycle", isWebLogin: true },
  { id: "aliyun-coding", zh: "阿里云百炼 Coding Plan", en: "Alibaba Bailian Coding Plan", group: "cycle", isWebLogin: true },
  { id: "volcengine-coding", zh: "火山方舟 Coding Plan", en: "Volcengine Ark Coding Plan", group: "cycle", isWebLogin: true },
  { id: "vercel-web", zh: "Vercel (用量 & AI 套餐)", en: "Vercel (Usage & AI)", group: "cycle", isWebLogin: true },
  { id: "glm-coding", zh: "智谱 GLM Coding Plan", en: "Zhipu GLM Coding Plan", group: "cycle" },
  { id: "minimax-coding", zh: "MiniMax Coding Plan", en: "MiniMax Coding Plan", group: "cycle" },
  { id: "claude", zh: "Claude Code", en: "Claude Code", group: "cycle" },
  { id: "codex", zh: "OpenAI Codex", en: "OpenAI Codex", group: "cycle" },
  { id: "kimi-code", zh: "Kimi Code", en: "Kimi Code", group: "cycle" },
  { id: "copilot", zh: "GitHub Copilot", en: "GitHub Copilot", group: "cycle" },
  { id: "gemini", zh: "Gemini CLI", en: "Gemini CLI", group: "cycle" },

  // Group 2: Credits / Points / On-Demand Balances (Remaining credits only, NO % bar)
  { id: "qoder", zh: "Qoder / Qoder CN", en: "Qoder / Qoder CN", group: "credits" },
  { id: "trae", zh: "Trae / Trae CN", en: "Trae / Trae CN", group: "credits" },
  { id: "codebuddy", zh: "WorkBuddy / CodeBuddy", en: "WorkBuddy / CodeBuddy", group: "credits" },
  { id: "zcode", zh: "智谱 ZCode", en: "Zhipu ZCode", group: "credits" },
  { id: "cursor", zh: "Cursor", en: "Cursor", group: "credits" },
  { id: "windsurf", zh: "Windsurf (Codeium)", en: "Windsurf (Codeium)", group: "credits" },
  { id: "deepseek", zh: "DeepSeek 开放平台", en: "DeepSeek Platform", group: "credits" },
  { id: "siliconflow", zh: "硅基流动 SiliconFlow", en: "SiliconFlow", group: "credits" },
  { id: "openrouter", zh: "OpenRouter", en: "OpenRouter", group: "credits" },
];

export function AppPicker({
  config,
  snaps,
  demo,
  onToggleApp,
  onApplyScannedApps,
  onOpenSettings,
  onDone,
}: {
  config: Config;
  snaps: ProviderSnapshot[];
  demo: boolean;
  onToggleApp: (id: string) => void;
  onApplyScannedApps?: (ids: string[]) => void;
  onOpenSettings: () => void;
  onDone: () => void;
}) {
  const lang = resolveLang(config.lang);
  const isEn = lang === "en";
  const enabledSet = new Set(config.enabledApps ?? ["antigravity"]);
  const [scanning, setScanning] = useState(false);
  const [scanMsg, setScanMsg] = useState<string | null>(null);

  const runSmartScan = async () => {
    setScanning(true);
    setScanMsg(null);
    try {
      const detected = demo
        ? ["antigravity", "chatgpt-web", "grok-web", "claude", "qoder"]
        : await invoke<string[]>("scan_local_ai_environment");
      const merged = Array.from(new Set([...(config.enabledApps ?? []), ...detected]));
      onApplyScannedApps?.(merged);
      if (!demo) {
        invoke("sync_turbo_silent", { providerId: null }).catch(() => {});
      }
      setScanMsg(
        isEn
          ? `✓ Auto-detected & enabled ${detected.length} active local AI tools`
          : `✓ 已智能识别并勾选本机 ${detected.length} 款已安装 / 已登录的 AI 工具`,
      );
    } catch (e) {
      setScanMsg(String(e));
    } finally {
      setScanning(false);
    }
  };

  const cycleApps = APP_CATALOG.filter((a) => a.group === "cycle");
  const creditApps = APP_CATALOG.filter((a) => a.group === "credits");

  // Also include any custom Coding Plan / API Balance accounts or deduplicated cc-switch items
  const customApps = snaps.filter(
    (s) => s.id.startsWith("account:") || (config.autoDiscover && s.id.startsWith("ccswitch:")),
  );

  const openWebAuth = (e: React.MouseEvent, providerId: string) => {
    e.stopPropagation();
    if (!enabledSet.has(providerId)) {
      onToggleApp(providerId);
    }
    if (!demo) {
      // Silently read from existing Turbo Browser credentials first — ZERO new browser windows opened!
      invoke("sync_turbo_silent", { providerId }).catch(() => {});
    }
  };

  return (
    <div className="drawer">
      <div className="drawer-scroll">
        <div className="picker-banner">
          <div>
            {isEn
              ? "Whitelist Mode: Check the apps you want to monitor. Only checked apps appear in the panel & dock bar (unchecked apps leave 0 empty space)."
              : "白名单自选模式：点选你要监控的应用，主面板与顶部标签栏就只显示哪几个（取消勾选即彻底移除，绝不留空）。"}
          </div>
          <div className="picker-smart-row">
            <button
              type="button"
              className="btn-primary compact-btn"
              onClick={runSmartScan}
              disabled={scanning}
            >
              {scanning
                ? (isEn ? "Scanning Local Environment…" : "正在扫描本机环境…")
                : (isEn ? "✨ Smart Auto-Detect Local AI Apps" : "✨ 一键智能扫描本机已装 / 已登录应用")}
            </button>
            {scanMsg && <span className="scan-result-note">{scanMsg}</span>}
          </div>
        </div>

        <section className="s-group">
          <div className="s-title">
            {isEn
              ? "Time-Reset Quotas (5h / Weekly Reset %)"
              : "周期重置额度（周 / 5h 重置进度条）"}
          </div>
          <div className="app-chip-grid">
            {cycleApps.map((app) => {
              const checked = enabledSet.has(app.id);
              return (
                <div key={app.id} className={`app-pick-wrap ${checked ? "selected" : "unselected"}`}>
                  <button
                    type="button"
                    className={`app-pick-chip ${checked ? "selected" : "unselected"}`}
                    onClick={() => onToggleApp(app.id)}
                    aria-pressed={checked}
                  >
                    <BrandIcon id={app.id} name={app.zh} size={19} />
                    <span className="app-pick-name">{isEn ? app.en : app.zh}</span>
                    <span className="app-pick-mark">{checked ? "✓" : ""}</span>
                  </button>
                  {app.isWebLogin && checked && (
                    <button
                      type="button"
                      className="web-auth-mini"
                      onClick={(e) => openWebAuth(e, app.id)}
                      title={isEn ? "Silently pull quota from existing Turbo Browser login" : "直接从 Turbo 现有登录态后台静默拉取额度（不开新网页）"}
                    >
                      {isEn ? "Pull Sync" : "静默拉取"}
                    </button>
                  )}
                </div>
              );
            })}
          </div>
        </section>

        <section className="s-group">
          <div className="s-title">
            {isEn
              ? "Credits & Balances (Shows Remaining Points Only)"
              : "积分类与余额（仅显示剩余多少积分，不显示百分比条）"}
          </div>
          <div className="app-chip-grid">
            {creditApps.map((app) => {
              const checked = enabledSet.has(app.id);
              return (
                <button
                  key={app.id}
                  type="button"
                  className={`app-pick-chip ${checked ? "selected" : "unselected"}`}
                  onClick={() => onToggleApp(app.id)}
                  aria-pressed={checked}
                >
                  <BrandIcon id={app.id} name={app.zh} size={19} />
                  <span className="app-pick-name">{isEn ? app.en : app.zh}</span>
                  <span className="app-pick-mark">{checked ? "✓" : ""}</span>
                </button>
              );
            })}

            {customApps.map((s) => {
              const checked = !config.disabled.includes(s.id);
              return (
                <button
                  key={s.id}
                  type="button"
                  className={`app-pick-chip ${checked ? "selected" : "unselected"}`}
                  onClick={() => onToggleApp(s.id)}
                  aria-pressed={checked}
                >
                  <BrandIcon id={s.id} name={s.name} size={19} />
                  <span className="app-pick-name">{localizeBackendText(s.name, lang)}</span>
                  <span className="app-pick-mark">{checked ? "✓" : ""}</span>
                </button>
              );
            })}
          </div>
        </section>
      </div>

      <footer className="drawer-foot between">
        <div style={{ display: "flex", gap: 6 }}>
          <button type="button" className="btn-secondary" onClick={onOpenSettings}>
            {isEn ? "+ API Key / AK:SK" : "+ 密钥直连 (GLM/火山/API)"}
          </button>
          {!demo && (
            <button
              type="button"
              className="btn-secondary"
              onClick={() => invoke("open_turbo_extension_dir").catch(() => {})}
              title={
                isEn
                  ? "Open Turbo Browser extensions & unpacked sync plugin folder"
                  : "打开 Turbo 浏览器扩展页与本地同步插件目录（拖入一次即可全自动后台同步）"
              }
            >
              {isEn ? "Turbo Plugin" : "Turbo 同步插件"}
            </button>
          )}
        </div>
        <button type="button" className="btn-primary" onClick={onDone}>
          {isEn ? "Done" : "完成"}
        </button>
      </footer>
    </div>
  );
}
