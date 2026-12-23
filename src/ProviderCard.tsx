import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { DisplayMode, ProviderSnapshot, QuotaWindow, UpstreamIncident } from "./types";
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
}: {
  w: QuotaWindow;
  now: number;
  warn: number;
  critical: number;
  displayMode: DisplayMode;
  lang: ResolvedLang;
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
  onRemove?: (id: string) => void;
}) {
  const t = I18N[lang];
  const isEn = lang === "en";
  const [syncingSilent, setSyncingSilent] = useState(false);
  const [syncNotice, setSyncNotice] = useState<string | null>(null);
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

  const openWebLogin = () => {
    if (!demo) {
      invoke("open_web_login", { providerId: snap.id }).catch(() => {});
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
        {snap.windows.map((w) => (
          <WindowRow
            key={w.id}
            w={w}
            now={now}
            warn={warn}
            critical={critical}
            displayMode={displayMode}
            lang={lang}
          />
        ))}
      </div>
    </article>
  );
}
