import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AdvisorTip,
  CapsuleOrientation,
  Config,
  DisplayMode,
  LangId,
  ProviderSnapshot,
  ThemeId,
  UpdateInfo,
  UpstreamIncident,
} from "./types";
import { representativeUsedPercent } from "./pace";
import { ProviderCard } from "./ProviderCard";
import { DEFAULT_CONFIG, Settings } from "./Settings";
import { AppPicker } from "./AppPicker";
import { LedgerView } from "./LedgerView";
import { MiniCapsule } from "./MiniCapsule";
import { DEMO_ENABLED_APPS, demoSnapshots } from "./demo";
import { I18N, resolveLang } from "./i18n";
import "./App.css";

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const params = typeof window !== "undefined" ? new URLSearchParams(location.search) : new URLSearchParams();
const demo = !inTauri || params.has("demo");
const isCapsuleView = params.get("view") === "capsule";
const urlTheme = params.get("theme") as ThemeId | null;
const urlMode = params.get("mode") as DisplayMode | null;
const urlOrient = params.get("orient") as CapsuleOrientation | null;
const urlLang = params.get("lang") as LangId | null;
const urlHide = params.get("hide");
const urlApps = params.get("apps");

function applyTheme(theme: ThemeId) {
  let resolved: Exclude<ThemeId, "system"> = "obsidian-glass";
  if (theme === "system") {
    const prefersLight =
      typeof window !== "undefined" &&
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-color-scheme: light)").matches;
    resolved = prefersLight ? "frost-glass" : "obsidian-glass";
  } else {
    resolved = theme;
  }
  document.documentElement.dataset.theme = resolved;
}

if (typeof document !== "undefined") {
  applyTheme(urlTheme ?? DEFAULT_CONFIG.theme);
}

function sortSnapshots(list: ProviderSnapshot[]): ProviderSnapshot[] {
  const rank = (s: ProviderSnapshot) => {
    if (s.status.kind === "ok") {
      const hasPct = s.windows.some((w) => w.usedPercent != null);
      return hasPct ? 0 : 1;
    }
    return s.status.kind === "error" ? 2 : 3;
  };
  return [...list].sort((a, b) => rank(a) - rank(b));
}

function deriveLocalAdvisorTips(
  snaps: ProviderSnapshot[],
  warnPercent: number,
  now: number,
): AdvisorTip[] {
  const tips: AdvisorTip[] = [];
  let bestAlt: { snap: ProviderSnapshot; used: number } | null = null;
  for (const s of snaps) {
    if (s.status.kind !== "ok" || s.stale || s.source.includes("缓存于")) continue;
    const rep = representativeUsedPercent(s.windows);
    if (rep && rep.usedPercent <= 50) {
      if (!bestAlt || rep.usedPercent < bestAlt.used) {
        bestAlt = { snap: s, used: rep.usedPercent };
      }
    }
  }

  let hottest: { snap: ProviderSnapshot; label: string; used: number; etaMs: number | null } | null = null;
  for (const s of snaps) {
    if (s.status.kind !== "ok") continue;
    for (const w of s.windows) {
      if (w.usedPercent == null) continue;
      const fastEta = w.etaExhaustMs != null && w.etaExhaustMs > 0 && w.etaExhaustMs <= 3600_000 ? w.etaExhaustMs : null;
      if (fastEta != null || w.usedPercent >= warnPercent) {
        const score = w.usedPercent + (fastEta != null ? 25 : 0);
        const prevScore = hottest ? hottest.used + (hottest.etaMs != null ? 25 : 0) : -1;
        if (score > prevScore) {
          hottest = { snap: s, label: w.label, used: w.usedPercent, etaMs: fastEta };
        }
      }
    }
  }

  if (hottest) {
    const hotRem = Math.max(0, Math.round(100 - hottest.used));
    const hotShort = hottest.snap.name.split(" (")[0];
    const mins = hottest.etaMs != null ? Math.max(1, Math.round(hottest.etaMs / 60_000)) : null;
    const etaZh = mins != null ? `（按当前速率约 ${mins} 分钟耗尽）` : "";
    const etaEn = mins != null ? ` (~${mins}m left at current burn)` : "";
    const severity = hottest.used >= 95 || (mins != null && mins <= 25) ? "critical" : "warn";

    if (bestAlt && bestAlt.snap.id !== hottest.snap.id) {
      const altRem = Math.max(0, Math.round(100 - bestAlt.used));
      const altShort = bestAlt.snap.name.split(" (")[0];
      tips.push({
        kind: "switch",
        severity,
        signature: `switch:${hottest.snap.id}:${hottest.label}->${bestAlt.snap.id}`,
        messageZh: `${hotShort} · ${hottest.label} 仅余 ${hotRem}%${etaZh}，建议重任务切换至 ${altShort}（余 ${altRem}%）`,
        messageEn: `${hotShort} (${hottest.label}) at ${hotRem}% left${etaEn} — switch heavy tasks to ${altShort} (${altRem}% left)`,
        targetProviderId: bestAlt.snap.id,
      });
    }
  }

  if (tips.length === 0) {
    for (const s of snaps) {
      if (s.status.kind !== "ok" || s.stale) continue;
      for (const w of s.windows) {
        if (w.usedPercent == null || w.resetsAt == null || (w.windowSeconds ?? 0) < 86_400) continue;
        const remMs = w.resetsAt - now;
        if (remMs > 0 && remMs <= 6 * 3600_000 && w.usedPercent <= 60) {
          const remPct = Math.max(0, Math.round(100 - w.usedPercent));
          const hrs = Math.max(1, Math.round(remMs / 3600_000));
          tips.push({
            kind: "harvest",
            severity: "info",
            signature: `harvest:${s.id}:${w.id}`,
            messageZh: `${s.name.split(" (")[0]}（${w.label}）将在约 ${hrs} 小时后重置，仍余 ${remPct}% 额度可用`,
            messageEn: `${s.name.split(" (")[0]} (${w.label}) resets in ~${hrs}h with ${remPct}% unused`,
            targetProviderId: s.id,
          });
          break;
        }
      }
      if (tips.length > 0) break;
    }
  }

  return tips;
}

export default function App() {
  const [snaps, setSnaps] = useState<ProviderSnapshot[]>(demo ? demoSnapshots() : []);
  const [loading, setLoading] = useState(!demo);
  const [viewMode, setViewMode] = useState<"list" | "picker" | "ledger" | "settings">("list");
  const [config, setConfig] = useState<Config>({
    ...DEFAULT_CONFIG,
    enabledApps: urlApps
      ? urlApps.split(",").filter(Boolean)
      : demo
        ? DEMO_ENABLED_APPS
        : DEFAULT_CONFIG.enabledApps,
    ...(urlTheme ? { theme: urlTheme } : {}),
    ...(urlMode ? { displayMode: urlMode } : {}),
    ...(urlOrient ? { capsuleOrientation: urlOrient } : {}),
    ...(urlLang ? { lang: urlLang } : {}),
    ...(urlHide ? { capsuleHidden: urlHide.split(",").filter(Boolean) } : {}),
  });
  const [now, setNow] = useState(Date.now());
  const [availableUpdate, setAvailableUpdate] = useState<string | null>(null);
  const [backendTips, setBackendTips] = useState<AdvisorTip[]>([]);
  const [dismissedTipSig, setDismissedTipSig] = useState<string | null>(null);
  const [incidents, setIncidents] = useState<Record<string, UpstreamIncident>>({});

  const lang = resolveLang(config.lang);
  const isEn = lang === "en";
  const t = I18N[lang];

  useEffect(() => {
    applyTheme(urlTheme ?? config.theme);
  }, [config.theme]);

  useEffect(() => {
    if (typeof document !== "undefined") {
      document.documentElement.lang = isEn ? "en" : "zh-CN";
    }
  }, [isEn]);

  useEffect(() => {
    let timer: ReturnType<typeof setInterval> | null = null;
    const start = () => {
      setNow(Date.now());
      if (!timer) {
        timer = setInterval(() => {
          if (document.visibilityState === "visible") {
            setNow(Date.now());
          }
        }, 30_000);
      }
    };
    const stop = () => {
      if (timer) {
        clearInterval(timer);
        timer = null;
      }
    };
    const onVis = () => {
      if (document.visibilityState === "visible") start();
      else stop();
    };
    start();
    document.addEventListener("visibilitychange", onVis);
    window.addEventListener("focus", start);
    return () => {
      stop();
      document.removeEventListener("visibilitychange", onVis);
      window.removeEventListener("focus", start);
    };
  }, []);

  useEffect(() => {
    if (demo) return;
    invoke<ProviderSnapshot[]>("get_snapshots")
      .then((s) => {
        if (s.length > 0) {
          setSnaps(s);
          setLoading(false);
        }
      })
      .catch(() => {});

    invoke<Config>("get_config")
      .then((c) => {
        setConfig({
          ...DEFAULT_CONFIG,
          ...c,
          enabledApps: c.enabledApps ?? DEFAULT_CONFIG.enabledApps,
          disabled: c.disabled ?? [],
          capsuleHidden: c.capsuleHidden ?? [],
        });
        applyTheme(c.theme);
      })
      .catch(() => {});

    invoke<AdvisorTip[]>("get_advisor_tips")
      .then(setBackendTips)
      .catch(() => {});

    invoke<Record<string, UpstreamIncident>>("get_upstream_incidents")
      .then(setIncidents)
      .catch(() => {});

    const unQuota = listen<ProviderSnapshot[]>("quota-updated", (e) => {
      setSnaps(e.payload);
      setLoading(false);
      setNow(Date.now());
    });
    const unAdv = listen<AdvisorTip[]>("advisor-updated", (e) => {
      setBackendTips(e.payload);
    });
    const unCfg = listen<Config>("config-updated", (e) => {
      setConfig({
        ...DEFAULT_CONFIG,
        ...e.payload,
        enabledApps: e.payload.enabledApps ?? DEFAULT_CONFIG.enabledApps,
        disabled: e.payload.disabled ?? [],
        capsuleHidden: e.payload.capsuleHidden ?? [],
      });
      applyTheme(e.payload.theme);
    });

    const unUpd = listen<string>("update-available", (e) => {
      setAvailableUpdate(e.payload);
    });
    const unInc = listen<Record<string, UpstreamIncident>>("incidents-updated", (e) => {
      setIncidents(e.payload ?? {});
    });

    const updTimer = setTimeout(() => {
      invoke<UpdateInfo>("check_update")
        .then((info) => {
          if (info.hasUpdate) setAvailableUpdate(info.latestVersion);
        })
        .catch(() => {});
    }, 15_000);

    return () => {
      clearTimeout(updTimer);
      unQuota.then((f) => f());
      unAdv.then((f) => f());
      unCfg.then((f) => f());
      unUpd.then((f) => f());
      unInc.then((f) => f());
    };
  }, []);

  const refresh = useCallback(async () => {
    if (demo) {
      setSnaps(demoSnapshots());
      setNow(Date.now());
      return;
    }
    setLoading(true);
    try {
      setSnaps(await invoke<ProviderSnapshot[]>("refresh_now"));
    } finally {
      setLoading(false);
      setNow(Date.now());
    }
  }, []);

  const persistConfig = async (next: Config) => {
    setConfig(next);
    if (!demo) {
      await invoke("save_config", { cfg: next }).catch(() => {});
    }
  };

  const toggleWhitelistApp = async (id: string) => {
    if (id.startsWith("account:") || id.startsWith("ccswitch:")) {
      const nextDisabled = config.disabled.includes(id)
        ? config.disabled.filter((d) => d !== id)
        : [...config.disabled, id];
      await persistConfig({ ...config, disabled: nextDisabled });
      return;
    }
    const cur = config.enabledApps ?? [];
    const isRemoving = cur.includes(id);
    const nextEnabled = isRemoving ? cur.filter((x) => x !== id) : [...cur, id];
    const next: Config = {
      ...config,
      enabledApps: nextEnabled,
      disabled: config.disabled.filter((d) => d !== id),
      capsuleHidden: isRemoving ? config.capsuleHidden : (config.capsuleHidden ?? []).filter((h) => h !== id),
    };
    await persistConfig(next);
  };

  const toggleDisplayMode = async () => {
    const nextMode: DisplayMode = config.displayMode === "remaining" ? "used" : "remaining";
    await persistConfig({ ...config, displayMode: nextMode });
  };

  const toggleLanguage = async () => {
    const nextLang: LangId = lang === "zh" ? "en" : "zh";
    await persistConfig({ ...config, lang: nextLang });
  };

  const togglePin = async () => {
    const next = !config.pinned;
    setConfig({ ...config, pinned: next });
    if (!demo) {
      await invoke("set_pinned", { pinned: next }).catch(() => {});
    }
  };

  const toggleCapsule = async () => {
    await persistConfig({ ...config, showCapsule: !config.showCapsule });
  };

  const closeToTray = useCallback(() => {
    if (!demo) {
      invoke("hide_popover").catch(() => {});
    }
  }, [demo]);

  useEffect(() => {
    if (isCapsuleView || typeof window === "undefined") return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (viewMode !== "list") {
          setViewMode("list");
        } else {
          closeToTray();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [viewMode, closeToTray]);

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    el.style.setProperty("--mx", `${e.clientX}px`);
    el.style.setProperty("--my", `${e.clientY}px`);
  };

  const enabledSet = useMemo(() => new Set(config.enabledApps ?? []), [config.enabledApps]);
  const disabledSet = useMemo(() => new Set(config.disabled ?? []), [config.disabled]);
  const sorted = useMemo(() => sortSnapshots(snaps), [snaps]);

  // Whitelist rule: ONLY display apps explicitly checked in `enabledApps` (or active user-added `account:*`)!
  const visibleCards = useMemo(
    () =>
      sorted.filter((s) => {
        if (s.id === "config") return true;
        if (disabledSet.has(s.id)) return false;
        if (s.id.startsWith("account:")) return true;
        if (config.autoDiscover && s.id.startsWith("ccswitch:")) return true;
        return enabledSet.has(s.id);
      }),
    [sorted, enabledSet, disabledSet, config.autoDiscover],
  );

  const inactive = useMemo(
    () => sorted.filter((s) => s.status.kind === "notConfigured"),
    [sorted],
  );
  const lastFetched = snaps.reduce((m, s) => Math.max(m, s.fetchedAt), 0);

  const activeTip = useMemo(() => {
    const candidates =
      !demo && backendTips.length > 0
        ? backendTips
        : deriveLocalAdvisorTips(visibleCards, config.warnPercent, now);
    return candidates.find((tip) => tip.signature !== dismissedTipSig) ?? null;
  }, [demo, backendTips, visibleCards, config.warnPercent, now, dismissedTipSig]);

  if (isCapsuleView) {
    return (
      <MiniCapsule
        snaps={visibleCards}
        config={config}
        inTauri={inTauri}
        onUpdateConfig={setConfig}
      />
    );
  }

  return (
    <div className="popover-shell" onPointerMove={handlePointerMove}>
      <header className="titlebar" data-tauri-drag-region>
        <div className="title-left" data-tauri-drag-region>
          <svg width="17" height="17" viewBox="0 0 20 20" className="brand-ring" aria-hidden="true">
            <circle cx="10" cy="10" r="7.2" stroke="currentColor" strokeOpacity="0.24" strokeWidth="2.4" fill="none" />
            <path d="M10 2.8 A7.2 7.2 0 1 1 3.7 13.5" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" fill="none" />
          </svg>
          <span className="brand-title" data-tauri-drag-region>QuotaTray</span>
          {availableUpdate && (
            <button
              type="button"
              className="mode-pill update-pill"
              onClick={() => setViewMode("settings")}
              title={isEn ? `Update v${availableUpdate} ready` : `发现新版本 v${availableUpdate}，点击升级`}
            >
              ↑ v{availableUpdate}
            </button>
          )}
        </div>

        <div className="title-actions">
          <button
            type="button"
            className={`icon-btn ${loading ? "spinning" : ""}`}
            onClick={refresh}
            disabled={loading}
            title={t.syncNow}
            aria-label={t.syncNow}
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
              <path
                d="M13.5 8A5.5 5.5 0 1 1 11.9 4.1M13.5 2.5V5.5H10.5"
                stroke="currentColor"
                strokeWidth="1.5"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </svg>
          </button>

          <button
            type="button"
            className={`icon-btn ${config.showCapsule ? "active" : ""}`}
            onClick={toggleCapsule}
            title={t.toggleDock}
            aria-label={t.toggleDock}
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
              <rect x="1.8" y="4.8" width="12.4" height="6.4" rx="3.2" stroke="currentColor" strokeWidth="1.4" />
              <circle cx="5.2" cy="8" r="1.2" fill="currentColor" />
              <circle cx="8" cy="8" r="1.2" fill="currentColor" />
              <circle cx="10.8" cy="8" r="1.2" fill="currentColor" />
            </svg>
          </button>

          <button
            type="button"
            className={`icon-btn ${config.pinned ? "active" : ""}`}
            onClick={togglePin}
            title={config.pinned ? t.pinnedTip : t.unpinnedTip}
            aria-label={t.pinAria}
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
              <path
                d="M9.8 2.5L13.5 6.2L11.2 8.5L11.7 11.3L10.3 12.7L7.5 9.9L3.5 13.9M6.1 8.5L3.3 5.7L4.7 4.3L7.5 4.8L9.8 2.5Z"
                stroke="currentColor"
                strokeWidth="1.4"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </svg>
          </button>

          <button
            type="button"
            className={`icon-btn ${viewMode === "settings" ? "active" : ""}`}
            onClick={() => setViewMode(viewMode === "settings" ? "list" : "settings")}
            title={viewMode === "settings" ? t.backToList : t.openSettings}
            aria-label={t.settingsAria}
          >
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
              <circle cx="8" cy="8" r="2.2" stroke="currentColor" strokeWidth="1.5" />
              <path
                d="M8 1.8V3.2M8 12.8V14.2M1.8 8H3.2M12.8 8H14.2M3.6 3.6L4.6 4.6M11.4 11.4L12.4 12.4M12.4 3.6L11.4 4.6M4.6 11.4L3.6 12.4"
                stroke="currentColor"
                strokeWidth="1.5"
                strokeLinecap="round"
              />
            </svg>
          </button>

          <button
            type="button"
            className="icon-btn"
            onClick={closeToTray}
            title={t.minimizeToTray}
            aria-label={t.minimizeToTray}
          >
            <svg width="13" height="13" viewBox="0 0 16 16" fill="none">
              <path d="M3.5 8.5H12.5" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
            </svg>
          </button>

          {inTauri && (
            <button
              type="button"
              className="icon-btn"
              onClick={closeToTray}
              title={t.hideToTray}
              aria-label={t.hideToTray}
            >
              <svg width="13" height="13" viewBox="0 0 16 16" fill="none">
                <path d="M4 4L12 12M12 4L4 12" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
              </svg>
            </button>
          )}
        </div>
      </header>

      <nav className="sub-toolbar" aria-label={isEn ? "Quick actions" : "快捷功能栏"}>
        <button
          type="button"
          className="mode-pill"
          onClick={toggleDisplayMode}
          title={t.modeToggleTip}
        >
          {config.displayMode === "remaining" ? t.modeRemaining : t.modeUsed}
        </button>
        <button
          type="button"
          className="mode-pill"
          onClick={toggleLanguage}
          title={t.langToggleTip}
          aria-label="切换语言 / Switch Language"
        >
          {t.langPill}
        </button>
        <button
          type="button"
          className={`mode-pill apps-pill ${viewMode === "picker" ? "active" : ""}`}
          onClick={() => setViewMode(viewMode === "picker" ? "list" : "picker")}
          title={isEn ? "Select which apps to display" : "勾选要在主面板和标签栏显示的应用"}
          aria-label="选择应用"
        >
          {isEn ? "+ Apps" : "+ 应用"}
        </button>
        <button
          type="button"
          className={`mode-pill apps-pill ${viewMode === "ledger" ? "active" : ""}`}
          onClick={() => setViewMode(viewMode === "ledger" ? "list" : "ledger")}
          title={
            isEn
              ? "7-day burn ledger, subscription ROI audit & PNG share card"
              : "查看 24h/7d 消耗复盘曲线、订阅回本体检与一键导出脱敏装备卡"
          }
          aria-label="额度复盘与体检"
        >
          {isEn ? "ROI" : "复盘"}
        </button>
        {(config.capsuleHidden ?? []).length > 0 && (
          <button
            type="button"
            className="mode-pill restore-dock-pill"
            onClick={() => persistConfig({ ...config, capsuleHidden: [] })}
            title={
              isEn
                ? "Restore all hidden apps back to the floating dock bar"
                : "把被隐藏的应用全部恢复显示到桌面横条上"
            }
          >
            {isEn
              ? `Show Dock (${config.capsuleHidden.length})`
              : `恢复横条 (${config.capsuleHidden.length})`}
          </button>
        )}
      </nav>

      {viewMode === "picker" ? (
        <AppPicker
          config={config}
          snaps={sorted}
          demo={demo}
          onToggleApp={toggleWhitelistApp}
          onApplyScannedApps={(ids) => {
            persistConfig({
              ...config,
              enabledApps: ids,
              disabled: config.disabled.filter((d) => !ids.includes(d)),
              capsuleHidden: (config.capsuleHidden ?? []).filter((h) => !ids.includes(h)),
            });
          }}
          onOpenSettings={() => setViewMode("settings")}
          onDone={() => setViewMode("list")}
        />
      ) : viewMode === "ledger" ? (
        <LedgerView
          snaps={visibleCards}
          config={config}
          demo={demo}
          onSaveConfig={persistConfig}
          onBack={() => setViewMode("list")}
        />
      ) : viewMode === "settings" ? (
        <Settings
          initial={config}
          allSnaps={sorted}
          inactive={inactive}
          demo={demo}
          onThemePreview={applyTheme}
          onLangPreview={(nextLang) => setConfig((prev) => ({ ...prev, lang: nextLang }))}
          onConfigPreview={(previewCfg) => setConfig(previewCfg)}
          onCancel={() => {
            applyTheme(config.theme);
            setViewMode("list");
          }}
          onSaved={(next) => {
            setConfig(next);
            applyTheme(next.theme);
            setViewMode("list");
            refresh();
          }}
        />
      ) : (
        <>
          {activeTip && (
            <div className={`advisor-banner ${activeTip.severity}`} role="status">
              <span className="advisor-dot" aria-hidden="true" />
              <span className="advisor-text">
                {isEn ? activeTip.messageEn : activeTip.messageZh}
              </span>
              <button
                type="button"
                className="advisor-dismiss"
                onClick={() => setDismissedTipSig(activeTip.signature)}
                title={isEn ? "Dismiss tip" : "忽略此条建议"}
                aria-label={isEn ? "Dismiss tip" : "忽略此条建议"}
              >
                ×
              </button>
            </div>
          )}

          <main className="cards-scroll">
            {(() => {
              const poolStats = visibleCards
                .filter((s) => s.status.kind === "ok")
                .map((s) => {
                  const pctWins = s.windows.filter((w) => w.usedPercent != null);
                  if (pctWins.length === 0) return null;
                  const bestRem = Math.max(...pctWins.map((w) => Math.max(0, 100 - (w.usedPercent ?? 100))));
                  return { id: s.id, name: s.name, rem: bestRem };
                })
                .filter((x): x is { id: string; name: string; rem: number } => x != null);
              if (poolStats.length < 2) return null;
              const avgRem = Math.round(poolStats.reduce((a, b) => a + b.rem, 0) / poolStats.length);
              const healthiest = [...poolStats].sort((a, b) => b.rem - a.rem)[0];
              return (
                <div className="pool-rollup-strip" aria-label={isEn ? "Multi-account pool summary" : "可用总池汇总"}>
                  <span className="pool-rollup-label">
                    {isEn ? `Pool Avg (${poolStats.length})` : `总池均余 (${poolStats.length}家)`}: <strong>{avgRem}%</strong>
                  </span>
                  <span className="pool-rollup-best" title={healthiest.name}>
                    {isEn ? "Best ready:" : "满血推荐:"} <strong>{healthiest.name.split(" ")[0]}</strong> ({Math.round(healthiest.rem)}%)
                  </span>
                </div>
              );
            })()}

            {loading && visibleCards.length === 0 && (
              <div className="empty-state">{t.syncingEmpty}</div>
            )}

            {visibleCards.map((s) => (
              <ProviderCard
                key={s.id}
                snap={s}
                now={now}
                warn={config.warnPercent}
                critical={config.criticalPercent}
                displayMode={config.displayMode}
                lang={lang}
                demo={demo}
                incident={incidents[s.id] ?? null}
                preferredLoginBrowser={config.preferredLoginBrowser ?? null}
                onSavePreferredBrowser={(browserId) => {
                  const next = { ...config, preferredLoginBrowser: browserId };
                  setConfig(next);
                  if (!demo) {
                    invoke("save_config", { cfg: next }).catch(() => {});
                  }
                }}
                pinnedMiniProvider={config.capsuleMiniProvider ?? null}
                pinnedMiniWindow={config.capsuleMiniWindow ?? null}
                onPinMiniTarget={(providerId, windowId) => {
                  const next = {
                    ...config,
                    capsuleMiniProvider: providerId,
                    capsuleMiniWindow: windowId,
                  };
                  setConfig(next);
                  if (!demo) {
                    invoke("save_config", { cfg: next }).catch(() => {});
                  }
                }}
                onRemove={toggleWhitelistApp}
              />
            ))}

            {!loading && visibleCards.length === 0 && (
              <div className="empty-state">
                <p>{isEn ? "No apps selected yet" : "当前尚未勾选显示的应用"}</p>
                <button
                  type="button"
                  className="btn-primary"
                  onClick={() => setViewMode("picker")}
                >
                  {isEn ? "Select Apps to Monitor" : "点击勾选要显示的应用"}
                </button>
              </div>
            )}
          </main>

          <footer className="statusbar">
            <span>
              {lastFetched > 0
                ? t.syncedAt(
                    new Date(lastFetched).toLocaleTimeString([], {
                      hour: "2-digit",
                      minute: "2-digit",
                      second: "2-digit",
                    }),
                  )
                : t.readyStatus}
            </span>
            <span>{t.onlineLocalCount(visibleCards.filter((s) => s.status.kind === "ok").length)}</span>
          </footer>
        </>
      )}
    </div>
  );
}
