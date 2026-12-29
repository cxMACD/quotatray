import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type {
  DisplayMode,
  LoginBrowserOption,
  ProviderSnapshot,
  QuotaWindow,
  UpstreamIncident,
} from "./types";
import { computeElapsedPercent, formatDuration, level, projectPace } from "./pace";
import { BrandIcon } from "./BrandIcon";
import { I18N, localizeBackendText, type ResolvedLang } from "./i18n";

const WEB_LOGIN_IDS = new Set([
  "chatgpt-web",
  "claude-web",
  "grok-web",
  "muse-web",
  "aliyun-coding",
  "volcengine-coding",
  "vercel-web",
]);

function formatPct(val: number): string {
  const clamped = Math.max(0, Math.min(100, val));
  const rounded = Math.round(clamped * 10) / 10;
  return Number.isInteger(rounded) ? `${rounded}%` : `${rounded.toFixed(1)}%`;
}

function MiniSparkline({
  points,
  isRemaining,
  lv,
}: {
  points: number[];
  isRemaining: boolean;
  lv: "ok" | "warn" | "critical" | "none";
}) {
  if (points.length < 3) return null;
  const w = 38;
  const h = 11;
  const vals = points.map((p) => (isRemaining ? Math.max(0, 100 - p) : Math.min(100, p)));
  const minV = Math.min(...vals);
  const maxV = Math.max(...vals);
  const span = Math.max(4, maxV - minV);
  const coords = vals
    .map((v, idx) => {
      const x = (idx / (vals.length - 1)) * (w - 2) + 1;
      const y = h - 1.5 - ((v - minV) / span) * (h - 3);
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");

  return (
    <svg
      width={w}
      height={h}
      viewBox={`0 0 ${w} ${h}`}
      className={`q-sparkline ${lv}`}
      aria-hidden="true"
    >
      <polyline
        fill="none"
        stroke="currentColor"
        strokeWidth="1.35"
        strokeLinecap="round"
        strokeLinejoin="round"
        points={coords}
      />
    </svg>
  );
}

function WindowRow({
  w,
  now,
  warn,
  critical,
  displayMode,
  lang,
  isPinnedToMini = false,
  onPinToMini,
}: {
  w: QuotaWindow;
  now: number;
  warn: number;
  critical: number;
  displayMode: DisplayMode;
  lang: ResolvedLang;
  isPinnedToMini?: boolean;
  onPinToMini?: () => void;
}) {
  const t = I18N[lang];
  const lv = level(w.usedPercent, warn, critical);
  const elapsed = computeElapsedPercent(w.resetsAt, w.windowSeconds, now);
  const pace = projectPace(w.usedPercent, w.resetsAt, w.windowSeconds, now);
  const liveBurnEtaMs =
    w.etaExhaustMs != null && w.etaExhaustMs > 0 && w.etaExhaustMs <= 6 * 3600_000
      ? w.etaExhaustMs
      : null;
  const forecastMs =
    liveBurnEtaMs ??
    (pace.kind === "runsOut" &&
    w.usedPercent != null &&
    w.usedPercent < 100 &&
    (elapsed == null || w.usedPercent > elapsed + 10)
      ? pace.inMs
      : null);

  const isRemaining = displayMode === "remaining";
  const shownPct =
    w.usedPercent == null
      ? null
      : isRemaining
        ? Math.max(0, 100 - w.usedPercent)
        : Math.min(100, w.usedPercent);

  const tickPos =
    elapsed == null
      ? null
      : isRemaining
        ? 100 - elapsed
        : elapsed;

  const localizedLabel = localizeBackendText(w.label, lang);
  const localizedDetail = w.detail ? localizeBackendText(w.detail, lang) : null;

  return (
    <div className="q-row">
      <div className="q-row-top">
        <div className="q-label-group">
          <span className="q-label">{localizedLabel}</span>
          {w.burnRatePerHour != null && w.burnRatePerHour >= 0.4 && (
            <span
              className={`q-burn-pill ${lv}`}
              title={
                lang === "en"
                  ? `Real-time burn velocity: ${w.burnRatePerHour.toFixed(1)}%/hour`
                  : `实时消耗速率：每小时消耗 ${w.burnRatePerHour.toFixed(1)}%`
              }
            >
              -{w.burnRatePerHour >= 10 ? Math.round(w.burnRatePerHour) : w.burnRatePerHour.toFixed(1)}%/h
            </span>
          )}
          {w.sparkline && w.sparkline.length >= 3 && (
            <MiniSparkline points={w.sparkline} isRemaining={isRemaining} lv={lv} />
          )}
          {w.usedPercent != null && localizedDetail && (
            <span className="q-subdetail">· {localizedDetail}</span>
          )}
        </div>
        <div className="q-metric">
          {w.resetsAt != null && w.resetsAt > now && (
            <span className="q-reset">
              {t.resetsInPrefix(formatDuration(w.resetsAt - now, lang))}
            </span>
          )}
          {shownPct != null ? (
            <span className={`q-pct ${lv}`}>
              {isRemaining ? t.pctRemaining(formatPct(shownPct)) : t.pctUsed(formatPct(shownPct))}
            </span>
          ) : (
            <span className="q-credits-pill">{localizedDetail ?? "—"}</span>
          )}
          {onPinToMini && (
            <button
              type="button"
              className={`q-pin-mini-btn ${isPinnedToMini ? "pinned" : ""}`}
              onClick={onPinToMini}
              title={
                isPinnedToMini
                  ? (lang === "en" ? "Pinned to minimized pill (click to reset to auto)" : "已钉选至缩小后胶囊（再次点击恢复自动）")
                  : (lang === "en" ? "Show this plan/window when capsule is shrunk" : "缩小胶囊后固定显示此套餐/窗口")
              }
              aria-label={lang === "en" ? `Pin ${localizedLabel} to minimized capsule` : `钉选 ${localizedLabel} 到缩小后胶囊`}
            >
              📌
            </button>
          )}
        </div>
      </div>

      {shownPct != null && (
        <div
          className="q-track"
          role="progressbar"
          aria-label={localizedLabel}
          aria-valuenow={Math.round(shownPct)}
          aria-valuemin={0}
          aria-valuemax={100}
        >
          <div
            className={`q-fill ${lv}`}
            style={{ width: `${Math.max(0, Math.min(100, shownPct))}%` }}
          />
          {tickPos != null && tickPos > 2 && tickPos < 98 && (
            <div
              className="q-pace-tick"
              style={{ left: `${tickPos}%` }}
              title={t.paceTickTip(isRemaining, Math.round(tickPos))}
            />
          )}
        </div>
      )}

      {forecastMs != null && (
        <div className="q-forecast">
          {t.depletionForecast(formatDuration(forecastMs, lang))}
        </div>
      )}
    </div>
  );
}

export function ProviderCard({
  snap,
  now,
  warn,
  critical,
  displayMode,
  lang = "zh",
  demo = false,
  incident,
  preferredLoginBrowser = null,
  onSavePreferredBrowser,
  pinnedMiniProvider = null,
  pinnedMiniWindow = null,
  onPinMiniTarget,
  onRemove,
}: {
  snap: ProviderSnapshot;
  now: number;
  warn: number;
  critical: number;
  displayMode: DisplayMode;
  lang?: ResolvedLang;
  demo?: boolean;
  incident?: UpstreamIncident | null;
  preferredLoginBrowser?: string | null;
  onSavePreferredBrowser?: (browserId: string | null) => void;
  pinnedMiniProvider?: string | null;
  pinnedMiniWindow?: string | null;
  onPinMiniTarget?: (providerId: string | null, windowId: string | null) => void;
  onRemove?: (id: string) => void;
}) {
  const t = I18N[lang];
  const isEn = lang === "en";
  const [syncingSilent, setSyncingSilent] = useState(false);
  const [syncNotice, setSyncNotice] = useState<string | null>(null);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [browserOptions, setBrowserOptions] = useState<LoginBrowserOption[]>([]);
  const [rememberChoice, setRememberChoice] = useState(false);
  const [loadingBrowsers, setLoadingBrowsers] = useState(false);
  const displayName = localizeBackendText(snap.name, lang);
  const displayPlan = snap.plan ? localizeBackendText(snap.plan, lang) : null;
  const isWebProvider = WEB_LOGIN_IDS.has(snap.id);

  const runSilentTurboSync = async () => {
    if (demo || syncingSilent) return;
    setSyncingSilent(true);
    setSyncNotice(null);
    try {
      const count = await invoke<number>("sync_turbo_silent", { providerId: snap.id });
      if (count === 0) {
        setSyncNotice(
          isEn
            ? "No active subscription/session found on disk yet — click 'Open Web ↗' if you need to sign in."
            : "暂未在磁盘凭证检出有效套餐（若该站使用内存临时登录或尚未开通套餐，可点右侧「打开网页 ↗」登录一次）",
        );
      }
    } catch (e) {
      setSyncNotice(String(e));
    } finally {
      setSyncingSilent(false);
    }
  };

  const launchInBrowser = async (browserId: string, saveAsDefault: boolean) => {
    setPickerOpen(false);
    setSyncNotice(null);
    if (saveAsDefault) {
      onSavePreferredBrowser?.(browserId);
    }
    if (demo) return;
    try {
      await invoke("open_web_login", { providerId: snap.id, browserId });
    } catch (e) {
      setSyncNotice(String(e));
    }
  };

  const openWebLogin = async () => {
    if (demo) return;
    setSyncNotice(null);
    if (preferredLoginBrowser) {
      await launchInBrowser(preferredLoginBrowser, false);
      return;
    }
    setRememberChoice(false);
    setPickerOpen(true);
    setLoadingBrowsers(true);
    try {
      const list = await invoke<LoginBrowserOption[]>("list_login_browsers");
      setBrowserOptions(
        list.length > 0
          ? list
          : [{ id: "system", label: isEn ? "System Default Browser" : "系统默认浏览器", exePath: null }],
      );
    } catch {
      setBrowserOptions([
        { id: "system", label: isEn ? "System Default Browser" : "系统默认浏览器", exePath: null },
      ]);
    } finally {
      setLoadingBrowsers(false);
    }
  };

  const formatBrowserLabel = (opt: LoginBrowserOption) => {
    if (!isEn) return opt.label;
    switch (opt.id) {
      case "ego":
        return "ego Browser";
      case "turbo":
        return "Turbo Browser";
      case "chrome":
        return "Google Chrome";
      case "edge":
        return "Microsoft Edge";
      case "system":
        return "System Default Browser";
      default:
        return opt.label;
    }
  };

  return (
    <article className={`q-card ${snap.status.kind === "error" ? "is-error" : ""}`}>
      <header className="q-card-head">
        <div className="q-card-title">
          <BrandIcon id={snap.id} name={snap.name} size={22} />
          <span className="q-name">{displayName}</span>
          {incident && (
            <span
              className={`q-incident-pill ${incident.indicator === "critical" || incident.indicator === "major" ? "critical" : "warn"}`}
              title={
                isEn
                  ? `Official Upstream Incident: ${incident.description}`
                  : `官方服务异常通报：${incident.description}`
              }
            >
              {isEn ? "⚠ Outage" : "⚠ 官方异常"}
            </span>
          )}
          {snap.stale && (
            <span className="q-pill-stale" title={snap.staleReason ?? t.cachedTip}>
              {t.cachedBadge}
            </span>
          )}
        </div>
        <div className="q-head-right">
          {displayPlan && <span className="q-plan">{displayPlan}</span>}
          {isWebProvider && snap.status.kind === "ok" && !demo && (
            <button
              type="button"
              className="card-mini-act"
              onClick={runSilentTurboSync}
              disabled={syncingSilent}
              title={
                isEn
                  ? "Silently refresh from your freshest logged-in browser (Turbo / ego / Edge / Chrome)"
                  : "后台静默从最新登录的浏览器（Turbo / ego / Edge / Chrome）刷新，不开新网页"
              }
            >
              {syncingSilent ? "…" : "↻"}
            </button>
          )}
          {onRemove && (
            <button
              type="button"
              className="card-mini-act remove"
              onClick={() => onRemove(snap.id)}
              title={isEn ? "Hide this app" : "取消显示此应用"}
              aria-label={isEn ? `Hide ${displayName}` : `隐藏 ${displayName}`}
            >
              ×
            </button>
          )}
        </div>
      </header>

      {snap.status.kind === "error" && (
        <div className="q-error-box">
          <div>{localizeBackendText(snap.status.message, lang)}</div>
          {isWebProvider && !demo && (
            <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginTop: 7 }}>
              <button
                type="button"
                className="btn-primary compact-btn"
                onClick={runSilentTurboSync}
                disabled={syncingSilent}
              >
                {syncingSilent
                  ? (isEn ? "Syncing Browser…" : "正在读取浏览器…")
                  : (isEn ? "Pull Sync" : "静默读取现有登录")}
              </button>
              <button
                type="button"
                className="btn-secondary compact-btn"
                onClick={openWebLogin}
              >
                {isEn ? "Open Web ↗" : "打开网页重登 ↗"}
              </button>
            </div>
          )}
          {syncNotice && <div className="q-muted-line" style={{ marginTop: 5 }}>{syncNotice}</div>}
        </div>
      )}

      {snap.status.kind === "notConfigured" && (
        <div className="q-web-connect">
          <span>{localizeBackendText(snap.status.hint, lang)}</span>
          {isWebProvider && (
            <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
              <button
                type="button"
                className="btn-primary compact-btn"
                onClick={runSilentTurboSync}
                disabled={syncingSilent}
              >
                {syncingSilent
                  ? (isEn ? "Reading Turbo Credentials…" : "正在后台读取现有凭证…")
                  : (isEn ? "Sync Existing Turbo Session" : "静默读取现有登录")}
              </button>
              <button
                type="button"
                className="btn-secondary compact-btn"
                onClick={openWebLogin}
              >
                {isEn ? "Open Web ↗" : "打开网页 ↗"}
              </button>
            </div>
          )}
          {syncNotice && <div className="q-muted-line">{syncNotice}</div>}
        </div>
      )}

      {snap.status.kind === "ok" && snap.windows.length === 0 && (
        <div className="q-muted-line">{t.connectedNoDetail}</div>
      )}

      <div className="q-windows">
        {snap.windows.map((w) => {
          const isPinned =
            pinnedMiniProvider === snap.id && pinnedMiniWindow === w.id;
          return (
            <WindowRow
              key={w.id}
              w={w}
              now={now}
              warn={warn}
              critical={critical}
              displayMode={displayMode}
              lang={lang}
              isPinnedToMini={isPinned}
              onPinToMini={
                onPinMiniTarget
                  ? () =>
                      isPinned
                        ? onPinMiniTarget(null, null)
                        : onPinMiniTarget(snap.id, w.id)
                  : undefined
              }
            />
          );
        })}
      </div>

      {pickerOpen && (
        <div
          className="browser-picker-backdrop"
          role="dialog"
          aria-modal="true"
          aria-label={isEn ? "Choose browser to sign in" : "选择用于登录的浏览器"}
          onClick={() => setPickerOpen(false)}
        >
          <div className="browser-picker-modal" onClick={(e) => e.stopPropagation()}>
            <div className="browser-picker-head">
              <strong>{isEn ? "Open with which browser?" : "选择打开登录页的浏览器"}</strong>
              <button
                type="button"
                className="browser-picker-close"
                onClick={() => setPickerOpen(false)}
                aria-label={isEn ? "Close" : "关闭"}
              >
                ×
              </button>
            </div>
            <div className="browser-picker-sub">
              {isEn
                ? "Opens directly in your browser's default profile so existing logins are preserved."
                : "直接使用所选浏览器主窗口与默认登录态打开，不会新建隔离窗口或注入扩展。"}
            </div>
            <div className="browser-picker-list">
              {loadingBrowsers ? (
                <div className="browser-picker-loading">
                  {isEn ? "Detecting installed browsers…" : "正在检测本机已安装浏览器…"}
                </div>
              ) : (
                browserOptions.map((opt) => (
                  <button
                    key={opt.id}
                    type="button"
                    className={`browser-picker-item ${opt.id === "ego" ? "is-ego" : ""}`}
                    onClick={() => launchInBrowser(opt.id, rememberChoice)}
                  >
                    <span className="browser-picker-name">{formatBrowserLabel(opt)}</span>
                    <span className="browser-picker-arrow">↗</span>
                  </button>
                ))
              )}
            </div>
            <label className="browser-picker-remember">
              <input
                type="checkbox"
                checked={rememberChoice}
                onChange={(e) => setRememberChoice(e.target.checked)}
              />
              <span>
                {isEn
                  ? "Remember my choice (changeable in Settings)"
                  : "记住我的选择（可在「设置」里随时改回每次询问）"}
              </span>
            </label>
          </div>
        </div>
      )}
    </article>
  );
}
