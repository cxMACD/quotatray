import type { DisplayMode, ProviderSnapshot, QuotaWindow } from "./types";
import { computeElapsedPercent, formatDuration, level, projectPace } from "./pace";
import { BrandIcon } from "./BrandIcon";
import { I18N, localizeBackendText, type ResolvedLang } from "./i18n";

function formatPct(val: number): string {
  const clamped = Math.max(0, Math.min(100, val));
  const rounded = Math.round(clamped * 10) / 10;
  return Number.isInteger(rounded) ? `${rounded}%` : `${rounded.toFixed(1)}%`;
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
  const showDepletionWarn =
    pace.kind === "runsOut" &&
    w.usedPercent != null &&
    w.usedPercent < 100 &&
    (elapsed == null || w.usedPercent > elapsed + 10);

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
            <span className="q-balance">{localizedDetail ?? "—"}</span>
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

      {showDepletionWarn && pace.kind === "runsOut" && (
        <div className="q-forecast">
          {t.depletionForecast(formatDuration(pace.inMs, lang))}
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
}: {
  snap: ProviderSnapshot;
  now: number;
  warn: number;
  critical: number;
  displayMode: DisplayMode;
  lang?: ResolvedLang;
}) {
  const t = I18N[lang];
  const displayName = localizeBackendText(snap.name, lang);
  const displayPlan = snap.plan ? localizeBackendText(snap.plan, lang) : null;

  return (
    <article className={`q-card ${snap.status.kind === "error" ? "is-error" : ""}`}>
      <header className="q-card-head">
        <div className="q-card-title">
          <BrandIcon id={snap.id} name={snap.name} size={22} />
          <span className="q-name">{displayName}</span>
          {snap.stale && (
            <span className="q-pill-stale" title={snap.staleReason ?? t.cachedTip}>
              {t.cachedBadge}
            </span>
          )}
        </div>
        {displayPlan && <span className="q-plan">{displayPlan}</span>}
      </header>

      {snap.status.kind === "error" && (
        <div className="q-error-box">{localizeBackendText(snap.status.message, lang)}</div>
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
