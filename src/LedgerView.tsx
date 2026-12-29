import { useEffect, useId, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type {
  Config,
  DisplayMode,
  LedgerReport,
  ProjectAnalyticsReport,
  ProviderLedgerEntry,
  ProviderSnapshot,
  SubscriptionMeta,
} from "./types";
import { representativeUsedPercent } from "./pace";
import { BrandIcon } from "./BrandIcon";
import { localizeBackendText, resolveLang } from "./i18n";

function buildDemoLedger(snaps: ProviderSnapshot[], subs: SubscriptionMeta[]): LedgerReport {
  const entries: ProviderLedgerEntry[] = snaps
    .filter((s) => s.status.kind === "ok" && s.windows.some((w) => w.usedPercent != null))
    .map((s, idx) => {
      const rep = representativeUsedPercent(s.windows)?.usedPercent ?? 25;
      const throttles = rep >= 95 ? 2 : idx === 0 ? 1 : 0;
      const burn7d = Math.round((rep * 1.8 + idx * 14) * 10) / 10;
      const burn24h = Math.round(Math.min(burn7d, rep * 0.7 + 8) * 10) / 10;
      const roiGrade =
        throttles >= 1 || burn7d >= 80
          ? "high_value"
          : burn7d < 15
            ? "underused"
            : "healthy";
      const sub = subs.find((m) => m.providerId === s.id);
      return {
        id: s.id,
        name: s.name,
        plan: s.plan,
        burn24hPct: burn24h,
        burn7dPct: burn7d,
        peakUsed7dPct: Math.max(rep, Math.min(100, burn24h + 12)),
        throttleCount7d: throttles,
        trackedHours: 72,
        curve24h: [12, 18, 26, 35, 42, Math.round(rep)],
        curve7d: [15, 48, 82, 22, 64, 91, Math.round(rep)],
        roiGrade,
        monthlyPrice: sub?.monthlyPrice ?? null,
        currency: sub?.currency ?? "CNY",
        renewalInDays: sub?.renewalDay ? 9 : null,
      };
    });

  const totalMonthlyCnyEquiv = entries.reduce((acc, e) => {
    if (!e.monthlyPrice) return acc;
    return acc + (e.currency === "USD" ? e.monthlyPrice * 7.25 : e.monthlyPrice);
  }, 0);

  return {
    generatedAtMs: Date.now(),
    totalThrottles7d: entries.reduce((a, e) => a + e.throttleCount7d, 0),
    totalMonthlyCnyEquiv: Math.round(totalMonthlyCnyEquiv * 10) / 10,
    entries,
  };
}

function buildDemoProjects(): ProjectAnalyticsReport {
  return {
    totalTokens7d: 18_420_000,
    totalCachedTokens7d: 16_950_000,
    overallCacheHitPct: 92.6,
    totalSavedUsd7d: 41.85,
    topProjects: [
      {
        projectName: "quotatray",
        tool: "Codex + Claude Code",
        totalTokens: 11_240_000,
        cachedTokens: 10_580_000,
        outputTokens: 142_000,
        cacheHitPct: 95.3,
        savedUsd: 26.12,
        sharePct: 61.0,
        sessionsCount: 14,
      },
      {
        projectName: "starrift-lone",
        tool: "Claude Code",
        totalTokens: 7_180_000,
        cachedTokens: 6_370_000,
        outputTokens: 96_000,
        cacheHitPct: 89.9,
        savedUsd: 15.73,
        sharePct: 39.0,
        sessionsCount: 8,
      },
    ],
  };
}

function fmtCompactTokens(n: number): string {
  if (n >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(2)}B`;
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return String(n);
}

function AreaTrendChart({
  points,
  isRemaining,
  grade,
}: {
  points: number[];
  isRemaining: boolean;
  grade: string;
}) {
  const uid = useId().replace(/:/g, "");
  const vals = (points.length >= 2 ? points : [points[0] ?? 0, points[0] ?? 0]).map((p) =>
    isRemaining ? Math.max(0, 100 - p) : Math.min(100, p),
  );
  const w = 132;
  const h = 30;
  const minV = Math.min(...vals, 0);
  const maxV = Math.max(...vals, 100);
  const span = Math.max(10, maxV - minV);

  const xy = vals.map((v, idx) => {
    const x = (idx / Math.max(1, vals.length - 1)) * (w - 4) + 2;
    const y = h - 3 - ((v - minV) / span) * (h - 6);
    return [x, y] as const;
  });

  const linePts = xy.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
  const areaPts = `2,${h - 2} ${linePts} ${(w - 2).toFixed(1)},${h - 2}`;
  const stroke =
    grade === "high_value" ? "#10b981" : grade === "underused" ? "#f59e0b" : "#4c8bf5";

  return (
    <svg width={w} height={h} viewBox={`0 0 ${w} ${h}`} className="ledger-chart" aria-hidden="true">
      <defs>
        <linearGradient id={`lg-${uid}`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={stroke} stopOpacity="0.34" />
          <stop offset="100%" stopColor={stroke} stopOpacity="0.0" />
        </linearGradient>
      </defs>
      <polygon points={areaPts} fill={`url(#lg-${uid})`} />
      <polyline
        fill="none"
        stroke={stroke}
        strokeWidth="1.6"
        strokeLinecap="round"
        strokeLinejoin="round"
        points={linePts}
      />
    </svg>
  );
}

/**
 * Renders a 2x Retina Desensitized Obsidian-Glass Equipment & Quota Card PNG (`11A`)
 * using pure HTML5 Canvas — zero external libraries, zero account emails/keys leaked.
 */
async function renderShareCardBlob(
  snaps: ProviderSnapshot[],
  report: LedgerReport | null,
  displayMode: DisplayMode,
  isEn: boolean,
): Promise<Blob | null> {
  const active = snaps
    .filter((s) => s.status.kind === "ok" && s.windows.length > 0)
    .slice(0, 8);
  const rows = Math.max(1, Math.ceil(active.length / 2));
  const width = 720;
  const height = 168 + rows * 78 + 52;
  const dpr = 2;

  const canvas = document.createElement("canvas");
  canvas.width = width * dpr;
  canvas.height = height * dpr;
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;
  ctx.scale(dpr, dpr);

  const roundRect = (x: number, y: number, w: number, h: number, r: number) => {
    ctx.beginPath();
    ctx.moveTo(x + r, y);
    ctx.arcTo(x + w, y, x + w, y + h, r);
    ctx.arcTo(x + w, y + h, x, y + h, r);
    ctx.arcTo(x, y + h, x, y, r);
    ctx.arcTo(x, y, x + w, y, r);
    ctx.closePath();
  };

  // Obsidian background with restrained deep blue-slate ambient highlight (no neon purple)
  const bg = ctx.createLinearGradient(0, 0, width, height);
  bg.addColorStop(0, "#11141B");
  bg.addColorStop(1, "#171B24");
  roundRect(0, 0, width, height, 22);
  ctx.fillStyle = bg;
  ctx.fill();

  const glow = ctx.createRadialGradient(120, 30, 10, 120, 30, 320);
  glow.addColorStop(0, "rgba(76, 139, 245, 0.16)");
  glow.addColorStop(1, "rgba(76, 139, 245, 0)");
  ctx.fillStyle = glow;
  roundRect(0, 0, width, height, 22);
  ctx.fill();

  ctx.strokeStyle = "rgba(255, 255, 255, 0.10)";
  ctx.lineWidth = 1.2;
  roundRect(0.6, 0.6, width - 1.2, height - 1.2, 22);
  ctx.stroke();

  // Header
  ctx.fillStyle = "#F4F6FA";
  ctx.font = "700 21px 'Segoe UI', 'Microsoft YaHei UI', system-ui, sans-serif";
  ctx.fillText(isEn ? "My AI Quota Stack · QuotaTray" : "我的 AI 额度控制塔 · QuotaTray", 28, 44);

  ctx.fillStyle = "rgba(244, 246, 250, 0.56)";
  ctx.font = "500 12.5px 'Segoe UI', 'Microsoft YaHei UI', system-ui, sans-serif";
  const dateStr = new Date().toLocaleString(isEn ? "en-US" : "zh-CN", {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
  const throttles = report?.totalThrottles7d ?? 0;
  const subLine = isEn
    ? `${active.length} Active Channels · 7d Rate-Limits: ${throttles} · Desensitized Snapshot (${dateStr})`
    : `${active.length} 路 AI 渠道实时在线 · 近 7 日触发限流 ${throttles} 次 · 已自动脱敏 (${dateStr})`;
  ctx.fillText(subLine, 28, 68);

  // KPI Pills
  const kpiY = 86;
  const kpis = isEn
    ? [
        `Active Stack: ${active.length}`,
        `7d Throttles: ${throttles}`,
        report && report.totalMonthlyCnyEquiv > 0
          ? `Est. Monthly: ¥${report.totalMonthlyCnyEquiv}`
          : "100% Local · Zero Cloud Leak",
      ]
    : [
        `在线装备 ${active.length} 款`,
        `7日限流 ${throttles} 次`,
        report && report.totalMonthlyCnyEquiv > 0
          ? `月订阅折合 ¥${report.totalMonthlyCnyEquiv}`
          : "100% 本地直连 · 零隐私外传",
      ];
  let kx = 28;
  ctx.font = "600 11.5px 'Segoe UI', 'Microsoft YaHei UI', system-ui, sans-serif";
  for (const pill of kpis) {
    const pw = ctx.measureText(pill).width + 22;
    roundRect(kx, kpiY, pw, 26, 13);
    ctx.fillStyle = "rgba(255, 255, 255, 0.06)";
    ctx.fill();
    ctx.strokeStyle = "rgba(255, 255, 255, 0.09)";
    ctx.stroke();
    ctx.fillStyle = "rgba(244, 246, 250, 0.85)";
    ctx.fillText(pill, kx + 11, kpiY + 17);
    kx += pw + 10;
  }

  // Provider 2-column grid
  const startY = 130;
  const cardW = (width - 56 - 14) / 2;
  const cardH = 66;
  const isRem = displayMode === "remaining";

  active.forEach((s, idx) => {
    const col = idx % 2;
    const row = Math.floor(idx / 2);
    const cx = 28 + col * (cardW + 14);
    const cy = startY + row * (cardH + 12);

    roundRect(cx, cy, cardW, cardH, 12);
    ctx.fillStyle = "rgba(30, 35, 46, 0.86)";
    ctx.fill();
    ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
    ctx.stroke();

    const cleanName = localizeBackendText(s.name, isEn ? "en" : "zh").slice(0, 20);
    ctx.fillStyle = "#F4F6FA";
    ctx.font = "600 13.5px 'Segoe UI', 'Microsoft YaHei UI', system-ui, sans-serif";
    ctx.fillText(cleanName, cx + 14, cy + 25);

    const rep = representativeUsedPercent(s.windows);
    if (rep) {
      const used = rep.usedPercent;
      const shown = isRem ? Math.max(0, Math.round(100 - used)) : Math.min(100, Math.round(used));
      const color = used >= 95 ? "#EF4444" : used >= 80 ? "#F59E0B" : "#4C8BF5";
      const badge = isRem
        ? (isEn ? `${shown}% left` : `余 ${shown}%`)
        : (isEn ? `${shown}% used` : `已用 ${shown}%`);

      ctx.fillStyle = color;
      ctx.font = "700 13px 'Segoe UI', 'Microsoft YaHei UI', system-ui, sans-serif";
      const bw = ctx.measureText(badge).width;
      ctx.fillText(badge, cx + cardW - 14 - bw, cy + 25);

      // Progress track
      roundRect(cx + 14, cy + 41, cardW - 28, 7, 3.5);
      ctx.fillStyle = "rgba(255, 255, 255, 0.10)";
      ctx.fill();

      const fillW = Math.max(6, ((cardW - 28) * shown) / 100);
      roundRect(cx + 14, cy + 41, fillW, 7, 3.5);
      ctx.fillStyle = color;
      ctx.fill();
    } else {
      const det = localizeBackendText(s.windows[0]?.detail ?? "", isEn ? "en" : "zh").slice(0, 18);
      ctx.fillStyle = "#10B981";
      ctx.font = "700 12.5px 'Segoe UI', 'Microsoft YaHei UI', system-ui, sans-serif";
      const dw = ctx.measureText(det).width;
      ctx.fillText(det, cx + cardW - 14 - dw, cy + 25);

      ctx.fillStyle = "rgba(244, 246, 250, 0.48)";
      ctx.font = "500 11.5px 'Segoe UI', 'Microsoft YaHei UI', system-ui, sans-serif";
      ctx.fillText(s.plan ?? (isEn ? "Credits / Balance" : "积分 / 按量余额"), cx + 14, cy + 48);
    }
  });

  // Footer watermark
  ctx.fillStyle = "rgba(244, 246, 250, 0.42)";
  ctx.font = "500 11.5px 'Segoe UI', system-ui, sans-serif";
  ctx.fillText("github.com/cxMACD/quotatray · Open-Source Desktop AI Quota Control Tower (MIT)", 28, height - 18);

  return new Promise((resolve) => canvas.toBlob((b) => resolve(b), "image/png"));
}

export function LedgerView({
  snaps,
  config,
  demo,
  onSaveConfig,
  onBack,
}: {
  snaps: ProviderSnapshot[];
  config: Config;
  demo: boolean;
  onSaveConfig: (next: Config) => void;
  onBack: () => void;
}) {
  const lang = resolveLang(config.lang);
  const isEn = lang === "en";
  const isRemaining = config.displayMode === "remaining";
  const [horizon, setHorizon] = useState<"24h" | "7d">("7d");
  const [report, setReport] = useState<LedgerReport | null>(null);
  const [projReport, setProjReport] = useState<ProjectAnalyticsReport | null>(null);
  const [editingSubId, setEditingSubId] = useState<string | null>(null);
  const [priceInput, setPriceInput] = useState<string>("");
  const [currencyInput, setCurrencyInput] = useState<string>("CNY");
  const [dayInput, setDayInput] = useState<string>("");
  const [shareMsg, setShareMsg] = useState<string | null>(null);
  const [sharing, setSharing] = useState(false);

  const handleExport = async (format: "csv" | "json") => {
    if (demo) {
      setShareMsg(isEn ? `✓ Demo export (${format.toUpperCase()}) ready` : `✓ 演示模式导出 (${format.toUpperCase()}) 就绪`);
      return;
    }
    try {
      const savedPath = await invoke<string>("export_ledger_report", { format });
      setShareMsg(
        isEn ? `✓ Exported ${format.toUpperCase()}: ${savedPath}` : `✓ 已导出 ${format.toUpperCase()} 至：${savedPath}`,
      );
    } catch (e) {
      setShareMsg(String(e));
    }
  };

  const subs = useMemo(() => config.subscriptions ?? [], [config.subscriptions]);

  useEffect(() => {
    if (demo) {
      setReport(buildDemoLedger(snaps, subs));
      setProjReport(buildDemoProjects());
      return;
    }
    invoke<LedgerReport>("get_ledger_report")
      .then(setReport)
      .catch(() => setReport(buildDemoLedger(snaps, subs)));
    invoke<ProjectAnalyticsReport>("get_project_analytics")
      .then(setProjReport)
      .catch(() => {});
  }, [demo, snaps, subs]);

  const openSubEditor = (entry: ProviderLedgerEntry) => {
    setEditingSubId(entry.id);
    setPriceInput(entry.monthlyPrice != null ? String(entry.monthlyPrice) : "");
    setCurrencyInput(entry.currency || "CNY");
    const existing = subs.find((s) => s.providerId === entry.id);
    setDayInput(existing?.renewalDay != null ? String(existing.renewalDay) : "");
  };

  const saveSubMeta = (providerId: string) => {
    const p = priceInput.trim() ? Number(priceInput.trim()) : null;
    const d = dayInput.trim() ? Number(dayInput.trim()) : null;
    const filtered = subs.filter((s) => s.providerId !== providerId);
    if ((p != null && Number.isFinite(p) && p > 0) || (d != null && d >= 1 && d <= 31)) {
      filtered.push({
        providerId,
        monthlyPrice: p != null && Number.isFinite(p) && p > 0 ? p : null,
        currency: currencyInput,
        renewalDay: d != null && d >= 1 && d <= 31 ? Math.round(d) : null,
      });
    }
    onSaveConfig({ ...config, subscriptions: filtered });
    setEditingSubId(null);
  };

  const handleExportSharePng = async () => {
    setSharing(true);
    setShareMsg(null);
    try {
      const blob = await renderShareCardBlob(snaps, report, config.displayMode, isEn);
      if (!blob) {
        setShareMsg(isEn ? "Failed to render card" : "生成分享图失败");
        return;
      }
      let copied = false;
      if (typeof navigator !== "undefined" && navigator.clipboard && "ClipboardItem" in window) {
        try {
          await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
          copied = true;
        } catch {
          copied = false;
        }
      }
      if (copied) {
        setShareMsg(
          isEn
            ? "✓ Copied Retina desensitized PNG card to clipboard!"
            : "✓ 已复制高清脱敏「AI 额度装备卡」至剪贴板，可直接粘贴发群/社区！",
        );
      } else {
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = `QuotaTray-Stack-${new Date().toISOString().slice(0, 10)}.png`;
        a.click();
        URL.revokeObjectURL(url);
        setShareMsg(isEn ? "✓ Saved PNG share card" : "✓ 已导出高清脱敏 PNG 分享图");
      }
    } finally {
      setSharing(false);
    }
  };

  const roiLabel = (grade: string) => {
    if (grade === "high_value") {
      return isEn ? "🔥 High ROI · Heavy Use" : "🔥 高负载超值回本";
    }
    if (grade === "underused") {
      return isEn ? "💤 Underused · Consider Downgrade" : "💤 轻度吃灰 · 建议评估降档";
    }
    return isEn ? "✓ Healthy Balance" : "✓ 利用率健康";
  };

  return (
    <div className="drawer">
      <div className="drawer-scroll">
        <section className="s-group">
          <div className="ledger-top-head">
            <div>
              <div className="s-title">
                {isEn ? "Usage Ledger & Subscription ROI Audit" : "额度消耗复盘账本 & 订阅回本体检"}
              </div>
              <div className="mcp-desc">
                {isEn
                  ? "100% local 7-day burn curves, rate-limit counter & subscription value grading."
                  : "纯本地 7 天消耗曲线、被限流频次统计与包月性价比体检（零数据上传）。"}
              </div>
            </div>
            <div className="seg-pair">
              <button
                type="button"
                className={`seg-btn ${horizon === "24h" ? "active" : ""}`}
                onClick={() => setHorizon("24h")}
              >
                24h
              </button>
              <button
                type="button"
                className={`seg-btn ${horizon === "7d" ? "active" : ""}`}
                onClick={() => setHorizon("7d")}
              >
                7d
              </button>
            </div>
          </div>

          <div className="ledger-kpi-row">
            <div className="ledger-kpi">
              <span className="ledger-kpi-val">{report?.entries.length ?? 0}</span>
              <span className="ledger-kpi-lbl">{isEn ? "Tracked Plans" : "周期套餐数"}</span>
            </div>
            <div className="ledger-kpi">
              <span className={`ledger-kpi-val ${(report?.totalThrottles7d ?? 0) > 0 ? "critical" : ""}`}>
                {report?.totalThrottles7d ?? 0}
              </span>
              <span className="ledger-kpi-lbl">{isEn ? "7d Rate-Limits" : "近7日限流次数"}</span>
            </div>
            <div className="ledger-kpi">
              <span className="ledger-kpi-val">
                {report && report.totalMonthlyCnyEquiv > 0 ? `¥${report.totalMonthlyCnyEquiv}` : "—"}
              </span>
              <span className="ledger-kpi-lbl">{isEn ? "Monthly Spend" : "月度订阅折合"}</span>
            </div>
          </div>

          <button
            type="button"
            className="btn-primary compact-btn full-width"
            onClick={handleExportSharePng}
            disabled={sharing}
          >
            {sharing
              ? (isEn ? "Rendering Retina Card…" : "正在渲染高清毛玻璃装备卡…")
              : (isEn ? "📸 Copy Desensitized AI Quota Share Card (PNG)" : "📸 一键复制脱敏「我的 AI 额度装备卡」PNG 分享图")}
          </button>
          {shareMsg && <div className="scan-result-note">{shareMsg}</div>}
        </section>

        {projReport && projReport.topProjects.length > 0 && (
          <section className="s-group">
            <div className="ledger-top-head">
              <div>
                <div className="s-title">
                  {isEn
                    ? "Project Burn Leaderboard & Prompt Cache Savings"
                    : "项目级烧额度排行榜 & Prompt 缓存省钱透视"}
                </div>
                <div className="mcp-desc">
                  {isEn
                    ? `7d Total: ${fmtCompactTokens(projReport.totalTokens7d)} tokens · Cache Hit ${projReport.overallCacheHitPct}% · Saved ~$${projReport.totalSavedUsd7d}`
                    : `近 7 日共处理 ${fmtCompactTokens(projReport.totalTokens7d)} Token · 缓存命中率 ${projReport.overallCacheHitPct}% · 已为你省下约 $${projReport.totalSavedUsd7d}`}
                </div>
              </div>
            </div>
            <div className="proj-burn-list">
              {projReport.topProjects.map((p, idx) => (
                <div key={p.projectName} className="proj-burn-item">
                  <div className="proj-burn-top">
                    <div className="proj-burn-title">
                      <span className="proj-rank">#{idx + 1}</span>
                      <strong>{p.projectName}</strong>
                      <span className="proj-tool-tag">{p.tool}</span>
                    </div>
                    <div className="proj-burn-stats">
                      <span className="proj-cache-badge">
                        {isEn ? `Cache ${p.cacheHitPct}%` : `缓存 ${p.cacheHitPct}%`}
                      </span>
                      {p.savedUsd >= 0.05 && (
                        <span className="proj-saved-tag">
                          {isEn ? `-$${p.savedUsd}` : `省 $${p.savedUsd}`}
                        </span>
                      )}
                      <strong>{fmtCompactTokens(p.totalTokens)}</strong>
                    </div>
                  </div>
                  <div className="q-track" style={{ height: 4 }}>
                    <div
                      className="q-fill ok"
                      style={{ width: `${Math.max(5, Math.min(100, p.sharePct))}%` }}
                    />
                  </div>
                </div>
              ))}
            </div>
          </section>
        )}

        {report && report.entries.length === 0 && (
          <div className="picker-banner">
            {isEn
              ? "No percentage-cycle subscriptions active yet. Enable providers to build your 7-day ledger."
              : "当前暂无活跃的周期百分比套餐数据，开启监控后将自动沉淀 24h / 7d 消耗曲线与回本体检。"}
          </div>
        )}

        {report?.entries.map((entry) => {
          const curve = horizon === "24h" ? entry.curve24h : entry.curve7d;
          const burnVal = horizon === "24h" ? entry.burn24hPct : entry.burn7dPct;
          const isEditing = editingSubId === entry.id;

          return (
            <section key={entry.id} className="s-group ledger-card">
              <div className="ledger-card-head">
                <div className="q-card-title">
                  <BrandIcon id={entry.id} name={entry.name} size={21} />
                  <div>
                    <div className="q-name">{localizeBackendText(entry.name, lang)}</div>
                    <div className="ledger-subline">
                      <span className={`roi-pill ${entry.roiGrade}`}>{roiLabel(entry.roiGrade)}</span>
                      {entry.renewalInDays != null && (
                        <span className="renewal-tag">
                          {isEn ? `Renews in ${entry.renewalInDays}d` : `${entry.renewalInDays} 天后续费`}
                        </span>
                      )}
                    </div>
                  </div>
                </div>
                <AreaTrendChart points={curve} isRemaining={isRemaining} grade={entry.roiGrade} />
              </div>

              <div className="ledger-metrics-strip">
                <span>
                  {isEn ? `${horizon} Burn:` : `${horizon} 累计消耗:`}{" "}
                  <strong>{burnVal.toFixed(1)}%</strong>
                </span>
                <span>
                  {isEn ? "7d Peak:" : "7日峰值已用:"}{" "}
                  <strong>{entry.peakUsed7dPct.toFixed(0)}%</strong>
                </span>
                <span>
                  {isEn ? "Throttled:" : "7日被限流:"}{" "}
                  <strong className={entry.throttleCount7d > 0 ? "text-crit" : ""}>
                    {entry.throttleCount7d} {isEn ? "x" : "次"}
                  </strong>
                </span>
                <button
                  type="button"
                  className="btn-mini"
                  onClick={() => (isEditing ? setEditingSubId(null) : openSubEditor(entry))}
                >
                  {entry.monthlyPrice != null
                    ? `${entry.currency === "USD" ? "$" : "¥"}${entry.monthlyPrice}/${isEn ? "mo" : "月"}`
                    : (isEn ? "+ Cost / Renewal" : "+ 标月费/续费日")}
                </button>
              </div>

              {isEditing && (
                <div className="sub-edit-row">
                  <select
                    value={currencyInput}
                    onChange={(e) => setCurrencyInput(e.target.value)}
                  >
                    <option value="CNY">¥ CNY</option>
                    <option value="USD">$ USD</option>
                  </select>
                  <input
                    type="number"
                    min={0}
                    placeholder={isEn ? "Monthly price" : "月费金额"}
                    value={priceInput}
                    onChange={(e) => setPriceInput(e.target.value)}
                  />
                  <input
                    type="number"
                    min={1}
                    max={31}
                    placeholder={isEn ? "Bill day (1-31)" : "每月扣款日(1-31)"}
                    value={dayInput}
                    onChange={(e) => setDayInput(e.target.value)}
                  />
                  <button
                    type="button"
                    className="btn-primary compact-btn"
                    onClick={() => saveSubMeta(entry.id)}
                  >
                    {isEn ? "OK" : "确定"}
                  </button>
                </div>
              )}
            </section>
          );
        })}
      </div>

      <footer className="drawer-foot">
        <button type="button" className="btn-secondary compact-btn" onClick={() => handleExport("csv")}>
          {isEn ? "Export CSV" : "导出 CSV"}
        </button>
        <button type="button" className="btn-secondary compact-btn" onClick={() => handleExport("json")}>
          {isEn ? "Export JSON" : "导出 JSON"}
        </button>
        <button type="button" className="btn-primary" onClick={onBack}>
          {isEn ? "Back to Quotas" : "返回额度列表"}
        </button>
      </footer>
    </div>
  );
}
