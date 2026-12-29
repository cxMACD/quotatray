import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { CapsuleOrientation, CapsuleStyle, Config, DisplayMode, ProviderSnapshot } from "./types";
import { level, representativeUsedPercent } from "./pace";
import { BrandIcon } from "./BrandIcon";
import { APP_CATALOG } from "./AppPicker";
import { I18N, localizeBackendText, resolveLang, type ResolvedLang } from "./i18n";

interface DockSlot {
  id: string;
  rawName: string;
  name: string;
  badgeText: string;
  showBar: boolean;
  barPct: number;
  lv: "ok" | "warn" | "critical" | "none" | "muted";
  isBurning: boolean;
  isAttention: boolean;
}

function compactCreditsBadge(detail: string, fallback: string): string {
  // e.g. "1610 积分" -> "1610", "1.00B 积分" -> "1.0B", "¥86.40" -> "¥86.4"
  const mPts = detail.match(/(\d+(?:\.\d+)?[MBK]?)\s*(?:积分|pts|Credits)/i);
  if (mPts) return mPts[1].replace(/\.00([MBK])/, "$1");
  const mMoney = detail.match(/[¥$]\d+(?:\.\d+)?/);
  if (mMoney) return mMoney[0];
  const mNum = detail.match(/\d+(?:\.\d+)?[MBK]?/);
  return mNum?.[0] ?? fallback;
}

function buildSlots(
  snaps: ProviderSnapshot[],
  enabledApps: string[] | undefined,
  autoDiscover: boolean | undefined,
  disabled: string[],
  capsuleHidden: string[],
  displayMode: DisplayMode,
  warn: number,
  critical: number,
  lang: ResolvedLang,
): DockSlot[] {
  const hasExplicitWhitelist = enabledApps != null && enabledApps.length > 0;
  const hiddenSet = new Set([...(disabled ?? []), ...(capsuleHidden ?? [])]);
  const snapMap = new Map<string, ProviderSnapshot>();
  for (const s of snaps) {
    snapMap.set(s.id, s);
  }

  // Build ordered target IDs: every app explicitly checked in `enabledApps` MUST appear on the dock/tab bar
  // (plus any active user-added `account:*` or deduplicated `ccswitch:*`), in exact selection order!
  const orderedIds: string[] = [];
  if (hasExplicitWhitelist) {
    for (const id of enabledApps!) {
      if (!hiddenSet.has(id) && !orderedIds.includes(id)) {
        orderedIds.push(id);
      }
    }
    for (const s of snaps) {
      if (
        !hiddenSet.has(s.id) &&
        !orderedIds.includes(s.id) &&
        (s.id.startsWith("account:") || (autoDiscover && s.id.startsWith("ccswitch:")))
      ) {
        orderedIds.push(s.id);
      }
    }
  } else {
    for (const s of snaps) {
      if (!hiddenSet.has(s.id)) {
        orderedIds.push(s.id);
      }
    }
  }

  const slots: DockSlot[] = [];
  for (const id of orderedIds) {
    const s = snapMap.get(id);
    if (!s) {
      const cat = APP_CATALOG.find((a) => a.id === id);
      if (!cat) continue;
      slots.push({
        id,
        rawName: cat.zh,
        name: lang === "en" ? cat.en : cat.zh,
        badgeText: lang === "en" ? "Sync" : "待同步",
        showBar: false,
        barPct: 0,
        lv: "muted",
        isBurning: false,
        isAttention: false,
      });
      if (slots.length >= 12) break;
      continue;
    }

    const localizedName = localizeBackendText(s.name, lang);
    if (s.status.kind === "notConfigured") {
      slots.push({
        id: s.id,
        rawName: s.name,
        name: `${localizedName} · ${localizeBackendText(s.status.hint, lang)}`,
        badgeText: lang === "en" ? "Sync" : "待同步",
        showBar: false,
        barPct: 0,
        lv: "muted",
        isBurning: false,
        isAttention: false,
      });
    } else if (s.status.kind === "error") {
      const msg = s.status.message;
      const isExpired = msg.includes("过期") || msg.toLowerCase().includes("expired");
      slots.push({
        id: s.id,
        rawName: s.name,
        name: `${localizedName} · ${localizeBackendText(msg, lang)}`,
        badgeText: isExpired ? (lang === "en" ? "Exp" : "过期") : "!",
        showBar: false,
        barPct: 0,
        lv: isExpired ? "warn" : "critical",
        isBurning: false,
        isAttention: true,
      });
    } else if (s.windows.length === 0) {
      slots.push({
        id: s.id,
        rawName: s.name,
        name: localizedName,
        badgeText: I18N[lang].dockOnlineShort,
        showBar: false,
        barPct: 0,
        lv: "muted",
        isBurning: false,
        isAttention: false,
      });
    } else {
      const isBurning = s.windows.some((w) => (w.burnRatePerHour ?? 0) >= 0.4);
      const rep = representativeUsedPercent(s.windows);
      if (rep != null) {
        const tightestUsed = rep.usedPercent;
        const lv = level(tightestUsed, warn, critical);
        const shown =
          displayMode === "remaining"
            ? Math.max(0, Math.round(100 - tightestUsed))
            : Math.min(100, Math.round(tightestUsed));
        const poolSub = localizeBackendText(rep.label, lang);
        const isAttention = isBurning || tightestUsed >= 70 || lv === "warn" || lv === "critical";
        const isThrottled =
          tightestUsed >= 99.5 ||
          s.windows.some((w) => (w.detail ?? "").includes("限流"));
        const badgeText =
          isThrottled && displayMode === "remaining"
            ? (lang === "en" ? "0%!" : "限流")
            : `${shown}%`;
        slots.push({
          id: s.id,
          rawName: s.name,
          name: s.windows.length > 2 ? `${localizedName} · ${poolSub}` : localizedName,
          badgeText,
          showBar: true,
          barPct: shown,
          lv,
          isBurning,
          isAttention,
        });
      } else {
        const firstDetail = s.windows[0]?.detail ?? "";
        const short = compactCreditsBadge(firstDetail, I18N[lang].dockOnlineShort);
        slots.push({
          id: s.id,
          rawName: s.name,
          name: localizedName,
          badgeText: short,
          showBar: false,
          barPct: 0,
          lv: "none",
          isBurning: false,
          isAttention: false,
        });
      }
    }
    if (slots.length >= 12) break;
  }
  return slots;
}

export function MiniCapsule({
  snaps,
  config,
  inTauri,
  onUpdateConfig,
}: {
  snaps: ProviderSnapshot[];
  config: Config;
  inTauri: boolean;
  onUpdateConfig?: (next: Config) => void;
}) {
  const [hovered, setHovered] = useState(false);
  const [controlsHovered, setControlsHovered] = useState(false);
  const [miniPickerOpen, setMiniPickerOpen] = useState(false);
  const [edgeZone, setEdgeZone] = useState<"left" | "right" | "top" | "none">("none");
  const stripRef = useRef<HTMLDivElement | null>(null);
  const lastSizeRef = useRef<{ w: number; h: number }>({ w: 0, h: 0 });
  const dragOriginRef = useRef<{
    x: number;
    y: number;
    pointerId: number;
    el: HTMLButtonElement;
    started: boolean;
  } | null>(null);
  const suppressClickUntilRef = useRef<number>(0);
  const lang = resolveLang(config.lang);
  const t = I18N[lang];

  const slots = useMemo(
    () =>
      buildSlots(
        snaps,
        config.enabledApps,
        config.autoDiscover,
        config.disabled ?? [],
        config.capsuleHidden ?? [],
        config.displayMode,
        config.warnPercent,
        config.criticalPercent,
        lang,
      ),
    [
      snaps,
      config.enabledApps,
      config.autoDiscover,
      config.disabled,
      config.capsuleHidden,
      config.displayMode,
      config.warnPercent,
      config.criticalPercent,
      lang,
    ],
  );

  const isVertical = config.capsuleOrientation === "vertical";
  const isRingMode = config.capsuleStyle === "rings";
  const isMinimized = Boolean(config.capsuleMinimized);
  const isSmartFocus = Boolean(config.capsuleSmartFocus);
  const isEdgeSnap = Boolean(config.capsuleEdgeSnap);
  const isEdgeCollapsed = isEdgeSnap && (edgeZone === "left" || edgeZone === "top") && !hovered && !miniPickerOpen;

  useEffect(() => {
    const tauriGlobal = (window as unknown as { __TAURI_INTERNALS__?: { transformCallback?: unknown } }).__TAURI_INTERNALS__;
    if (!inTauri || typeof tauriGlobal?.transformCallback !== "function") return;
    const un = listen<string>("capsule-edge-changed", (ev) => {
      const z = ev.payload;
      if (z === "left" || z === "right" || z === "top" || z === "none") {
        setEdgeZone(z);
      }
    });
    return () => {
      un.then((f) => f()).catch(() => {});
    };
  }, [inTauri]);

  const { visibleSlots, foldedCount } = useMemo(() => {
    if (!isSmartFocus || slots.length <= 1) {
      return { visibleSlots: slots, foldedCount: 0 };
    }
    const ordered = [...slots].sort((a, b) => Number(b.isBurning) - Number(a.isBurning));
    if (hovered) {
      return { visibleSlots: ordered, foldedCount: 0 };
    }
    const attention = ordered.filter((s) => s.isAttention);
    if (attention.length === 0) {
      return { visibleSlots: [ordered[0]], foldedCount: ordered.length - 1 };
    }
    return {
      visibleSlots: attention,
      foldedCount: Math.max(0, ordered.length - attention.length),
    };
  }, [slots, isSmartFocus, hovered]);

  const miniChoices = useMemo(() => {
    const out: Array<{ providerId: string; windowId: string | null; label: string; rawName: string }> = [];
    for (const s of snaps) {
      if (s.status.kind !== "ok") continue;
      const pname = localizeBackendText(s.name, lang);
      if (s.windows.length === 0) continue;
      for (const w of s.windows) {
        if (w.usedPercent == null && !w.detail) continue;
        out.push({
          providerId: s.id,
          windowId: w.id,
          label: `${pname} · ${localizeBackendText(w.label, lang)}`,
          rawName: s.name,
        });
      }
    }
    return out;
  }, [snaps, lang]);

  const miniSummary = useMemo(() => {
    const pinnedPid = config.capsuleMiniProvider ?? null;
    const pinnedWid = config.capsuleMiniWindow ?? null;
    if (pinnedPid) {
      const targetSnap = snaps.find((s) => s.id === pinnedPid);
      if (targetSnap && targetSnap.status.kind === "ok") {
        const win =
          (pinnedWid ? targetSnap.windows.find((w) => w.id === pinnedWid) : null) ??
          null;
        const pname = localizeBackendText(targetSnap.name, lang);
        if (win && win.usedPercent != null) {
          const lv = level(win.usedPercent, config.warnPercent, config.criticalPercent);
          const shown =
            config.displayMode === "remaining"
              ? Math.max(0, Math.round(100 - win.usedPercent))
              : Math.min(100, Math.round(win.usedPercent));
          const isThrottled = win.usedPercent >= 99.5 || (win.detail ?? "").includes("限流");
          const badgeText =
            isThrottled && config.displayMode === "remaining"
              ? (lang === "en" ? "0%!" : "限流")
              : `${shown}%`;
          return {
            providerId: targetSnap.id,
            rawName: targetSnap.name,
            title: `${pname} · ${localizeBackendText(win.label, lang)}`,
            badgeText,
            lv,
          };
        }
        if (win?.detail) {
          return {
            providerId: targetSnap.id,
            rawName: targetSnap.name,
            title: `${pname} · ${localizeBackendText(win.label, lang)}`,
            badgeText: compactCreditsBadge(win.detail, I18N[lang].dockOnlineShort),
            lv: "none" as const,
          };
        }
        const slotMatch = slots.find((s) => s.id === pinnedPid);
        if (slotMatch) {
          return {
            providerId: slotMatch.id,
            rawName: slotMatch.rawName,
            title: slotMatch.name,
            badgeText: slotMatch.badgeText,
            lv: slotMatch.lv,
          };
        }
      }
    }

    if (slots.length === 0) {
      return {
        providerId: null as string | null,
        rawName: "QT",
        title: t.dockRestoreTip,
        badgeText: "QT",
        lv: "muted" as const,
      };
    }
    const rank: Record<DockSlot["lv"], number> = {
      critical: 4,
      warn: 3,
      ok: 2,
      none: 1,
      muted: 0,
    };
    let best = slots[0];
    for (const s of slots) {
      if (rank[s.lv] > rank[best.lv]) {
        best = s;
      }
    }
    return {
      providerId: best.id,
      rawName: best.rawName,
      title: best.name,
      badgeText: best.badgeText,
      lv: best.lv,
    };
  }, [slots, snaps, config.capsuleMiniProvider, config.capsuleMiniWindow, config.displayMode, config.warnPercent, config.criticalPercent, lang, t.dockRestoreTip]);

  const setMiniPinned = (providerId: string | null, windowId: string | null) => {
    const next: Config = {
      ...config,
      capsuleMiniProvider: providerId,
      capsuleMiniWindow: windowId,
    };
    setMiniPickerOpen(false);
    onUpdateConfig?.(next);
    if (inTauri) {
      invoke("save_config", { cfg: next }).catch(() => {});
    }
  };

  const syncWindowToIntrinsicBounds = (force = false) => {
    if (!inTauri || !stripRef.current) return;
    const el = stripRef.current;
    const rect = el.getBoundingClientRect();
    const width = Math.max(10, el.offsetWidth, Math.ceil(rect.width));
    const height = Math.max(10, el.offsetHeight, Math.ceil(rect.height));
    const prev = lastSizeRef.current;
    if (!force && Math.abs(width - prev.w) < 1 && Math.abs(height - prev.h) < 1) {
      return;
    }
    lastSizeRef.current = { w: width, h: height };
    invoke<string>("resize_capsule", { width, height })
      .then((z) => {
        if (z === "left" || z === "right" || z === "top" || z === "none") {
          setEdgeZone(z);
        }
      })
      .catch(() => {});
  };

  useLayoutEffect(() => {
    syncWindowToIntrinsicBounds(true);
    const raf = requestAnimationFrame(() => syncWindowToIntrinsicBounds(false));
    return () => cancelAnimationFrame(raf);
  }, [inTauri, isVertical, isRingMode, isMinimized, miniPickerOpen, isSmartFocus, isEdgeCollapsed, visibleSlots.length, foldedCount, lang, config.displayMode, config.capsuleMiniProvider, config.capsuleMiniWindow]);

  useEffect(() => {
    if (!inTauri || !stripRef.current || typeof ResizeObserver === "undefined") return;
    const obs = new ResizeObserver(() => {
      syncWindowToIntrinsicBounds(false);
    });
    obs.observe(stripRef.current);
    return () => obs.disconnect();
  }, [inTauri]);

  useEffect(() => {
    if (typeof window === "undefined") return;
    const clearHover = () => {
      setHovered(false);
      setControlsHovered(false);
      dragOriginRef.current = null;
    };
    window.addEventListener("blur", clearHover);
    return () => window.removeEventListener("blur", clearHover);
  }, []);

  const startNativeDrag = () => {
    if (!inTauri) return;
    setHovered(false);
    setControlsHovered(false);
    getCurrentWindow()
      .startDragging()
      .catch(() => {
        invoke("start_capsule_drag").catch(() => {});
      });
  };

  const handleStripPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!inTauri || e.button !== 0) return;
    const target = e.target as HTMLElement | null;
    // Never capture pointers over `.dock-controls` or `.mini-pin-menu` so native button `onClick` ALWAYS fires!
    if (target?.closest(".dock-controls, .mini-pin-menu")) {
      return;
    }
    const slotBtn = target?.closest("button.dock-slot, button.dock-mini-pill") as HTMLButtonElement | null;
    if (!slotBtn) {
      e.preventDefault();
      startNativeDrag();
      return;
    }
    // Capture pointer on the `.dock-slot` button itself (not parent `div`), preserving W3C `click` target on release!
    try {
      slotBtn.setPointerCapture(e.pointerId);
    } catch {}
    dragOriginRef.current = {
      x: e.screenX,
      y: e.screenY,
      pointerId: e.pointerId,
      el: slotBtn,
      started: false,
    };
  };

  const handleStripPointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const orig = dragOriginRef.current;
    if (!orig || orig.started) return;
    if ((e.buttons & 1) === 0) {
      try {
        orig.el.releasePointerCapture(orig.pointerId);
      } catch {}
      dragOriginRef.current = null;
      return;
    }
    const dx = e.screenX - orig.x;
    const dy = e.screenY - orig.y;
    if (dx * dx + dy * dy >= 16) {
      orig.started = true;
      suppressClickUntilRef.current = Date.now() + 450;
      try {
        orig.el.releasePointerCapture(orig.pointerId);
      } catch {}
      dragOriginRef.current = null;
      startNativeDrag();
    }
  };

  const handleStripPointerUp = () => {
    const orig = dragOriginRef.current;
    if (orig) {
      try {
        orig.el.releasePointerCapture(orig.pointerId);
      } catch {}
    }
    dragOriginRef.current = null;
  };

  const handleClickCapture = (e: React.MouseEvent<HTMLDivElement>) => {
    if (Date.now() < suppressClickUntilRef.current) {
      e.preventDefault();
      e.stopPropagation();
    }
  };

  const openPopover = () => {
    if (inTauri) {
      invoke("toggle_popover_cmd").catch(() => {});
    }
  };

  const hideSlotFromBar = (e: React.MouseEvent, id: string) => {
    e.preventDefault();
    e.stopPropagation();
    const curHidden = config.capsuleHidden ?? [];
    if (curHidden.includes(id)) return;
    const next: Config = {
      ...config,
      capsuleHidden: [...curHidden, id],
    };
    onUpdateConfig?.(next);
    if (inTauri) {
      invoke("save_config", { cfg: next }).catch(() => {});
    }
  };

  const flipOrientation = () => {
    const nextOrientation: CapsuleOrientation = isVertical ? "horizontal" : "vertical";
    const next = { ...config, capsuleOrientation: nextOrientation };
    setMiniPickerOpen(false);
    setHovered(false);
    setControlsHovered(false);
    onUpdateConfig?.(next);
    if (inTauri) {
      invoke("save_config", { cfg: next }).catch(() => {});
    }
  };

  const toggleGhost = () => {
    const next = { ...config, capsuleGhost: !config.capsuleGhost };
    onUpdateConfig?.(next);
    if (inTauri) {
      invoke("save_config", { cfg: next }).catch(() => {});
    }
  };

  const toggleSmartFocus = () => {
    const next: Config = { ...config, capsuleSmartFocus: !isSmartFocus };
    onUpdateConfig?.(next);
    if (inTauri) {
      invoke("save_config", { cfg: next }).catch(() => {});
    }
  };

  const toggleCapsuleStyle = () => {
    const nextStyle: CapsuleStyle = isRingMode ? "bars" : "rings";
    const next: Config = { ...config, capsuleStyle: nextStyle };
    onUpdateConfig?.(next);
    if (inTauri) {
      invoke("save_config", { cfg: next }).catch(() => {});
    }
  };

  const toggleCapsuleMinimize = () => {
    const next: Config = { ...config, capsuleMinimized: !isMinimized };
    setMiniPickerOpen(false);
    setHovered(false);
    setControlsHovered(false);
    onUpdateConfig?.(next);
    if (inTauri) {
      invoke("save_config", { cfg: next }).catch(() => {});
    }
  };

  const toggleClickThrough = () => {
    const nextVal = !config.capsuleClickThrough;
    const next = { ...config, capsuleClickThrough: nextVal };
    onUpdateConfig?.(next);
    if (inTauri) {
      invoke("set_capsule_click_through", { enabled: nextVal }).catch(() => {});
    }
  };

  const ghostDimmed =
    config.capsuleGhost &&
    hovered &&
    !controlsHovered &&
    !isMinimized &&
    !miniPickerOpen &&
    edgeZone === "none";

  if (isEdgeCollapsed) {
    return (
      <div
        ref={stripRef}
        className={`dock-edge-sliver edge-${edgeZone} lv-${miniSummary.lv}`}
        onMouseEnter={() => setHovered(true)}
        title={lang === "en" ? "Hover to slide out QuotaTray Dock" : "鼠标移入滑出配额胶囊条"}
      >
        <span className="dock-edge-glow" />
      </div>
    );
  }

  if (isMinimized) {
    return (
      <div
        ref={stripRef}
        className={`dock-strip minimized ${miniPickerOpen ? "picker-open" : ""} ${ghostDimmed ? "ghosted" : ""}`}
        onPointerDown={handleStripPointerDown}
        onPointerMove={handleStripPointerMove}
        onPointerUp={handleStripPointerUp}
        onPointerCancel={handleStripPointerUp}
        onClickCapture={handleClickCapture}
        onMouseEnter={() => setHovered(true)}
        onMouseLeave={() => {
          setHovered(false);
          setControlsHovered(false);
          dragOriginRef.current = null;
        }}
      >
        <button
          type="button"
          className="dock-mini-pill"
          onClick={() => {
            if (miniPickerOpen) {
              setMiniPickerOpen(false);
              return;
            }
            toggleCapsuleMinimize();
          }}
          onContextMenu={(e) => {
            e.preventDefault();
            e.stopPropagation();
            setMiniPickerOpen((v) => !v);
          }}
          title={`${miniSummary.title}\n${lang === "en" ? "Click to expand · Right-click to pick plan" : "左键展开 · 右键选择缩小后显示的套餐/窗口"}`}
          aria-label={t.dockRestoreAria}
        >
          {miniSummary.providerId ? (
            <BrandIcon id={miniSummary.providerId} name={miniSummary.rawName} size={15} />
          ) : (
            <svg width="15" height="15" viewBox="0 0 20 20" className="brand-ring" aria-hidden="true">
              <circle cx="10" cy="10" r="7.2" stroke="currentColor" strokeOpacity="0.26" strokeWidth="2.4" fill="none" />
              <path
                d="M10 2.8 A7.2 7.2 0 1 1 3.7 13.5"
                stroke="currentColor"
                strokeWidth="2.4"
                strokeLinecap="round"
                fill="none"
              />
            </svg>
          )}
          <span className={`dock-pct ${miniSummary.lv}`}>{miniSummary.badgeText}</span>
        </button>

        {miniPickerOpen && (
          <div className="mini-pin-menu" role="menu" aria-label={lang === "en" ? "Select minimized plan" : "选择缩小后显示的套餐"}>
            <button
              type="button"
              className={`mini-pin-opt ${!config.capsuleMiniProvider ? "active" : ""}`}
              onClick={() => setMiniPinned(null, null)}
            >
              <span>{lang === "en" ? "Auto (Most Urgent)" : "自动最紧急"}</span>
              {!config.capsuleMiniProvider && <span>✓</span>}
            </button>
            {miniChoices.map((c) => {
              const active =
                config.capsuleMiniProvider === c.providerId &&
                config.capsuleMiniWindow === c.windowId;
              return (
                <button
                  key={`${c.providerId}:${c.windowId ?? ""}`}
                  type="button"
                  className={`mini-pin-opt ${active ? "active" : ""}`}
                  onClick={() => setMiniPinned(c.providerId, c.windowId)}
                >
                  <BrandIcon id={c.providerId} name={c.rawName} size={13} />
                  <span className="mini-pin-lbl">{c.label}</span>
                  {active && <span>✓</span>}
                </button>
              );
            })}
            <button
              type="button"
              className="mini-pin-opt"
              onClick={() => {
                setMiniPickerOpen(false);
                openPopover();
              }}
            >
              <span>{lang === "en" ? "Open Full Panel ↗" : "打开完整面板 ↗"}</span>
            </button>
          </div>
        )}
      </div>
    );
  }

  return (
    <div
      ref={stripRef}
      className={`dock-strip ${isVertical ? "vertical" : "horizontal"} ${miniPickerOpen ? "picker-open" : ""} ${ghostDimmed ? "ghosted" : ""}`}
      onPointerDown={handleStripPointerDown}
      onPointerMove={handleStripPointerMove}
      onPointerUp={handleStripPointerUp}
      onPointerCancel={handleStripPointerUp}
      onClickCapture={handleClickCapture}
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => {
        setHovered(false);
        setControlsHovered(false);
        dragOriginRef.current = null;
      }}
    >
      <div className="dock-main-row">
      <div className="dock-grip" title={t.dockDragTip}>
        <svg
          width="10"
          height="10"
          viewBox="0 0 10 10"
          fill="currentColor"
          aria-hidden="true"
          style={isVertical ? { transform: "rotate(90deg)" } : undefined}
        >
          <circle cx="3" cy="2" r="1" />
          <circle cx="7" cy="2" r="1" />
          <circle cx="3" cy="5" r="1" />
          <circle cx="7" cy="5" r="1" />
          <circle cx="3" cy="8" r="1" />
          <circle cx="7" cy="8" r="1" />
        </svg>
      </div>

      {visibleSlots.length > 0 && (
        <div className={`dock-slots ${isRingMode ? "rings-mode" : ""}`}>
          {visibleSlots.map((slot) => {
            const r = 13.5;
            const circ = 2 * Math.PI * r;
            const pctClamped = slot.showBar ? Math.max(6, Math.min(100, slot.barPct)) : 100;
            const dashOffset = circ * (1 - pctClamped / 100);
            return (
              <button
                type="button"
                key={slot.id}
                className={`dock-slot ${isRingMode ? "ring-slot" : ""} ${slot.isBurning ? "burning" : ""}`}
                onClick={openPopover}
                onContextMenu={(e) => hideSlotFromBar(e, slot.id)}
                title={
                  slot.showBar
                    ? t.dockSlotTip(slot.name, config.displayMode === "remaining", slot.badgeText)
                    : `${slot.name} (${slot.badgeText})`
                }
              >
                {isRingMode ? (
                  <div className="dock-ring-gauge">
                    <svg width="32" height="32" viewBox="0 0 32 32" className="dock-ring-svg" aria-hidden="true">
                      <circle cx="16" cy="16" r={r} className="dock-ring-track" strokeWidth="2.5" fill="none" />
                      <circle
                        cx="16"
                        cy="16"
                        r={r}
                        className={`dock-ring-arc ${slot.lv}`}
                        strokeWidth="2.5"
                        fill="none"
                        strokeLinecap="round"
                        strokeDasharray={circ.toFixed(2)}
                        strokeDashoffset={dashOffset.toFixed(2)}
                        transform="rotate(-90 16 16)"
                      />
                    </svg>
                    <div className="dock-ring-center">
                      <BrandIcon id={slot.id} name={slot.rawName} size={18} />
                    </div>
                    {slot.isBurning && <span className="dock-burn-dot" aria-hidden="true" />}
                  </div>
                ) : (
                  <>
                    <div className="dock-icon-wrap">
                      <BrandIcon id={slot.id} name={slot.rawName} size={26} />
                      {slot.isBurning && <span className="dock-burn-dot" aria-hidden="true" />}
                    </div>
                    <span className={`dock-pct ${slot.lv}`}>{slot.badgeText}</span>
                    {slot.showBar && (
                      <div className="dock-bar">
                        <div
                          className={`dock-bar-fill ${slot.lv}`}
                          style={{ width: `${Math.max(8, Math.min(100, slot.barPct))}%` }}
                        />
                      </div>
                    )}
                  </>
                )}
              </button>
            );
          })}
          {foldedCount > 0 && (
            <span
              className="dock-folded-badge"
              title={
                lang === "en"
                  ? `${foldedCount} idle full apps auto-folded (hover to expand)`
                  : `已智能折叠 ${foldedCount} 个满额闲置应用（鼠标移入自动展开）`
              }
            >
              +{foldedCount}
            </span>
          )}
        </div>
      )}

      <div
        className="dock-controls"
        onMouseEnter={() => setControlsHovered(true)}
        onMouseLeave={() => setControlsHovered(false)}
      >
        <button
          type="button"
          className={`dock-btn ${config.capsuleGhost ? "active" : ""}`}
          onClick={toggleGhost}
          title={config.capsuleGhost ? t.dockGhostOnTip : t.dockGhostOffTip}
          aria-label={t.dockGhostAria}
        >
          <svg width="12" height="12" viewBox="0 0 16 16" fill="none">
            <path d="M2 8C3.8 4.6 12.2 4.6 14 8C12.2 11.4 3.8 11.4 2 8Z" stroke="currentColor" strokeWidth="1.4" />
            <circle cx="8" cy="8" r="2" fill="currentColor" />
          </svg>
        </button>

        <button
          type="button"
          className="dock-btn"
          onClick={flipOrientation}
          title={isVertical ? t.dockFlipToH : t.dockFlipToV}
          aria-label={t.dockFlipAria}
        >
          <svg width="12" height="12" viewBox="0 0 16 16" fill="none">
            <path
              d="M3 5H13M10.5 2.5L13 5L10.5 7.5M13 11H3M5.5 8.5L3 11L5.5 13.5"
              stroke="currentColor"
              strokeWidth="1.4"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
        </button>

        <button
          type="button"
          className={`dock-btn ${isRingMode ? "active" : ""}`}
          onClick={toggleCapsuleStyle}
          title={
            lang === "en"
              ? (isRingMode ? "Switch to Numeric Progress Bars" : "Switch to Minimalist 360° Arc Ring Gauges")
              : (isRingMode ? "切换为数字进度条胶囊模式" : "切换为极简圆环电量表盘模式 (Arc Ring)")
          }
          aria-label="切换极简圆环表盘"
        >
          <svg width="12" height="12" viewBox="0 0 16 16" fill="none">
            <circle cx="8" cy="8" r="5.5" stroke="currentColor" strokeOpacity="0.3" strokeWidth="1.6" />
            <path d="M8 2.5A5.5 5.5 0 1 1 3.1 10.6" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
          </svg>
        </button>

        <button
          type="button"
          className={`dock-btn ${isSmartFocus ? "active" : ""}`}
          onClick={toggleSmartFocus}
          title={isSmartFocus ? t.dockSmartFocusOnTip : t.dockSmartFocusOffTip}
          aria-label={t.dockSmartFocusAria}
        >
          <svg width="11" height="11" viewBox="0 0 16 16" fill="none">
            <path
              d="M8 2L9.4 6.6L14 8L9.4 9.4L8 14L6.6 9.4L2 8L6.6 6.6L8 2Z"
              stroke="currentColor"
              strokeWidth="1.35"
              strokeLinejoin="round"
            />
          </svg>
        </button>

        <button
          type="button"
          className={`dock-btn ${config.capsuleClickThrough ? "active" : ""}`}
          onClick={toggleClickThrough}
          title={
            lang === "en"
              ? "Lock Click-Through HUD (unlock via Tray right-click menu)"
              : "开启鼠标穿透锁定 HUD（可在系统托盘右键菜单随时解锁）"
          }
          aria-label="鼠标穿透锁定"
        >
          <svg width="11" height="11" viewBox="0 0 16 16" fill="none">
            <rect x="3.2" y="7.2" width="9.6" height="6.4" rx="1.6" stroke="currentColor" strokeWidth="1.35" />
            <path d="M5.4 7.2V5.1C5.4 3.66 6.56 2.5 8 2.5C9.44 2.5 10.6 3.66 10.6 5.1V7.2" stroke="currentColor" strokeWidth="1.35" strokeLinecap="round" />
          </svg>
        </button>

        <button
          type="button"
          className={`dock-btn ${config.capsuleMiniProvider || miniPickerOpen ? "active" : ""}`}
          onClick={() => setMiniPickerOpen((v) => !v)}
          title={
            lang === "en"
              ? "Pin which plan/window shows when minimized"
              : "钉选缩小后固定显示的套餐/窗口"
          }
          aria-label="选择缩小后显示的套餐"
        >
          <svg width="11" height="11" viewBox="0 0 16 16" fill="none">
            <path
              d="M9.8 2.5L13.5 6.2L11.2 8.5L11.7 11.3L10.3 12.7L7.5 9.9L3.5 13.9M6.1 8.5L3.3 5.7L4.7 4.3L7.5 4.8L9.8 2.5Z"
              stroke="currentColor"
              strokeWidth="1.35"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
        </button>

        <button
          type="button"
          className="dock-btn"
          onClick={toggleCapsuleMinimize}
          title={t.dockMinimizeTip}
          aria-label={t.dockMinimizeAria}
        >
          <svg width="11" height="11" viewBox="0 0 16 16" fill="none">
            <path d="M3.5 8H12.5" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
          </svg>
        </button>

        <button
          type="button"
          className="dock-btn"
          onClick={openPopover}
          title={t.dockExpandTip}
          aria-label={t.dockExpandAria}
        >
          <svg width="11" height="11" viewBox="0 0 16 16" fill="none">
            <path d="M5 11L11 5M11 5H6.2M11 5V9.8" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </button>
      </div>
      </div>

      {miniPickerOpen && (
        <div
          className="mini-pin-menu"
          role="menu"
          aria-label={lang === "en" ? "Select minimized plan" : "选择缩小后显示的套餐"}
          onMouseEnter={() => setControlsHovered(true)}
          onMouseLeave={() => setControlsHovered(false)}
        >
          <button
            type="button"
            className={`mini-pin-opt ${!config.capsuleMiniProvider ? "active" : ""}`}
            onClick={() => setMiniPinned(null, null)}
          >
            <span>{lang === "en" ? "Auto (Most Urgent)" : "自动最紧急"}</span>
            {!config.capsuleMiniProvider && <span>✓</span>}
          </button>
          {miniChoices.map((c) => {
            const active =
              config.capsuleMiniProvider === c.providerId &&
              config.capsuleMiniWindow === c.windowId;
            return (
              <button
                key={`${c.providerId}:${c.windowId ?? ""}`}
                type="button"
                className={`mini-pin-opt ${active ? "active" : ""}`}
                onClick={() => setMiniPinned(c.providerId, c.windowId)}
              >
                <BrandIcon id={c.providerId} name={c.rawName} size={13} />
                <span className="mini-pin-lbl">{c.label}</span>
                {active && <span>✓</span>}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
