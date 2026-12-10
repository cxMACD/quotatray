export type Pace =
  | { kind: "unknown" }
  | { kind: "runsOut"; inMs: number }
  | { kind: "onTrack"; projectedPercent: number };

/**
 * Computes the percentage (0..100) of time already elapsed in the current quota window,
 * used to draw the vertical Pace Tick marker on the progress track.
 */
export function computeElapsedPercent(
  resetsAt: number | null,
  windowSeconds: number | null,
  now: number,
): number | null {
  if (resetsAt == null || !windowSeconds || windowSeconds <= 0) return null;
  const windowMs = windowSeconds * 1000;
  const remainingMs = resetsAt - now;
  if (remainingMs <= 0 || remainingMs > windowMs) return null;
  const pct = ((windowMs - remainingMs) / windowMs) * 100;
  if (!Number.isFinite(pct)) return null;
  return Math.max(0, Math.min(100, pct));
}

export function projectPace(
  usedPercent: number | null,
  resetsAt: number | null,
  windowSeconds: number | null,
  now: number,
): Pace {
  if (usedPercent == null || resetsAt == null || !windowSeconds || windowSeconds <= 0) {
    return { kind: "unknown" };
  }
  const windowMs = windowSeconds * 1000;
  const remainingMs = resetsAt - now;
  if (remainingMs <= 0 || remainingMs > windowMs) return { kind: "unknown" };
  const elapsedMs = windowMs - remainingMs;
  if (elapsedMs < windowMs * 0.05) return { kind: "unknown" };
  if (usedPercent <= 0) return { kind: "onTrack", projectedPercent: 0 };
  if (usedPercent >= 100) return { kind: "runsOut", inMs: 0 };

  const ratePerMs = usedPercent / elapsedMs;
  const projected = usedPercent + ratePerMs * remainingMs;
  if (projected >= 100) {
    return { kind: "runsOut", inMs: Math.max(0, (100 - usedPercent) / ratePerMs) };
  }
  return { kind: "onTrack", projectedPercent: projected };
}

export function formatDuration(ms: number, lang: "zh" | "en" = "zh"): string {
  if (!Number.isFinite(ms) || ms <= 0) return lang === "en" ? "soon" : "即将";
  const min = Math.round(ms / 60000);
  if (min < 1) return lang === "en" ? "<1m" : "<1 分钟";
  if (min < 60) return lang === "en" ? `${min}m` : `${min} 分钟`;
  const h = Math.floor(min / 60);
  const m = min % 60;
  if (h < 24) {
    if (lang === "en") return m ? `${h}h ${m}m` : `${h}h`;
    return m ? `${h}小时 ${m}分` : `${h}小时`;
  }
  const d = Math.floor(h / 24);
  const rh = h % 24;
  if (lang === "en") return rh ? `${d}d ${rh}h` : `${d}d`;
  return rh ? `${d}天 ${rh}小时` : `${d}天`;
}

export function level(
  pct: number | null,
  warn = 80,
  critical = 95,
): "ok" | "warn" | "critical" | "none" {
  if (pct == null || !Number.isFinite(pct)) return "none";
  if (pct >= critical) return "critical";
  if (pct >= warn) return "warn";
  return "ok";
}

/**
 * Picks the representative `{ usedPercent, label }` across a provider's quota windows.
 * For multi-pool providers (`<Pool>:<window>`, e.g. Antigravity's independent `Gemini` vs `Claude & GPT`
 * pools), an already-depleted sub-pool (`>= 99.5%`) yields to any remaining usable pool (`< 99.5%`)
 * so the desktop bar reflects your real remaining usable quota instead of sticking at `0%`.
 */
export function representativeUsedPercent(
  windows: readonly { id: string; label: string; usedPercent: number | null }[],
): { usedPercent: number; label: string } | null {
  const pools: { key: string; used: number; label: string }[] = [];
  for (const w of windows) {
    if (w.usedPercent == null || !Number.isFinite(w.usedPercent)) continue;
    const colon = w.id.indexOf(":");
    const key = colon > 0 ? w.id.slice(0, colon) : "_single";
    const found = pools.find((p) => p.key === key);
    if (found) {
      if (w.usedPercent > found.used) {
        found.used = w.usedPercent;
        found.label = w.label;
      }
    } else {
      pools.push({ key, used: w.usedPercent, label: w.label });
    }
  }
  if (pools.length === 0) return null;
  const usable = pools.filter((p) => p.used < 99.5);
  const candidates = usable.length > 0 ? usable : pools;
  let best = candidates[0];
  for (const c of candidates) {
    if (c.used > best.used) best = c;
  }
  return { usedPercent: best.used, label: best.label };
}
