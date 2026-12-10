import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { CapsuleOrientation, Config, DisplayMode, ProviderSnapshot } from "./types";
import { level } from "./pace";
import { BrandIcon } from "./BrandIcon";
import { I18N, localizeBackendText, resolveLang, type ResolvedLang } from "./i18n";

interface DockSlot {
  id: string;
  rawName: string;
  name: string;
  badgeText: string;
  barPct: number;
  lv: "ok" | "warn" | "critical" | "none";
}

function buildSlots(
  snaps: ProviderSnapshot[],
  disabled: string[],
  capsuleHidden: string[],
  displayMode: DisplayMode,
  warn: number,
  critical: number,
  lang: ResolvedLang,
): DockSlot[] {
  const hiddenSet = new Set([...(disabled ?? []), ...(capsuleHidden ?? [])]);
  const slots: DockSlot[] = [];
  for (const s of snaps) {
    if (hiddenSet.has(s.id)) continue;
    if (s.status.kind !== "ok" || s.windows.length === 0) continue;

    let tightestUsed: number | null = null;
    for (const w of s.windows) {
      if (w.usedPercent != null && (tightestUsed == null || w.usedPercent > tightestUsed)) {
        tightestUsed = w.usedPercent;
      }
    }

    const localizedName = localizeBackendText(s.name, lang);
    if (tightestUsed != null) {
      const lv = level(tightestUsed, warn, critical);
      const shown =
        displayMode === "remaining"
          ? Math.max(0, Math.round(100 - tightestUsed))
          : Math.min(100, Math.round(tightestUsed));
      slots.push({
        id: s.id,
        rawName: s.name,
        name: localizedName,
        badgeText: `${shown}%`,
        barPct: shown,
        lv,
      });
    } else {
      const firstDetail = s.windows[0]?.detail ?? "";
      const mMoney = firstDetail.match(/[¥$]\d+(\.\d+)?/);
      const mMs = firstDetail.match(/\d+ms/);
      const short = mMoney?.[0] ?? mMs?.[0] ?? I18N[lang].dockOnlineShort;
      slots.push({
        id: s.id,
        rawName: s.name,
        name: localizedName,
        badgeText: short,
        barPct: 100,
        lv: "ok",
      });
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
  const stripRef = useRef<HTMLDivElement | null>(null);
  const lang = resolveLang(config.lang);
  const t = I18N[lang];

  const slots = useMemo(
    () =>
      buildSlots(
        snaps,
        config.disabled ?? [],
        config.capsuleHidden ?? [],
        config.displayMode,
        config.warnPercent,
        config.criticalPercent,
        lang,
      ),
    [
      snaps,
      config.disabled,
      config.capsuleHidden,
      config.displayMode,
      config.warnPercent,
      config.criticalPercent,
      lang,
    ],
  );

  const isVertical = config.capsuleOrientation === "vertical";

  // Measure the exact intrinsic bounding box of `.dock-strip` so unchecked apps leave 0px of empty space!
  const syncWindowToIntrinsicBounds = () => {
    if (!inTauri || !stripRef.current) return;
    const rect = stripRef.current.getBoundingClientRect();
    const width = Math.max(40, Math.ceil(rect.width));
    const height = Math.max(40, Math.ceil(rect.height));
    invoke("resize_capsule", { width, height }).catch(() => {});
  };

  useLayoutEffect(() => {
    syncWindowToIntrinsicBounds();
  }, [inTauri, isVertical, slots.length, lang, config.displayMode]);

  useEffect(() => {
    if (!inTauri || !stripRef.current || typeof ResizeObserver === "undefined") return;
    const obs = new ResizeObserver(() => {
      syncWindowToIntrinsicBounds();
    });
    obs.observe(stripRef.current);
    return () => obs.disconnect();
  }, [inTauri]);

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

  const ghostDimmed = config.capsuleGhost && hovered && !controlsHovered;

  return (
    <div
      ref={stripRef}
      className={`dock-strip ${isVertical ? "vertical" : "horizontal"} ${ghostDimmed ? "ghosted" : ""}`}
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => {
        setHovered(false);
        setControlsHovered(false);
      }}
      data-tauri-drag-region
    >
      <div className="dock-grip" title={t.dockDragTip} data-tauri-drag-region>
        <svg width="10" height="10" viewBox="0 0 10 10" fill="currentColor" aria-hidden="true">
          <circle cx="3" cy="2" r="1" />
          <circle cx="7" cy="2" r="1" />
          <circle cx="3" cy="5" r="1" />
          <circle cx="7" cy="5" r="1" />
          <circle cx="3" cy="8" r="1" />
          <circle cx="7" cy="8" r="1" />
        </svg>
      </div>

      {slots.length > 0 && (
        <div className="dock-slots">
          {slots.map((slot) => (
            <button
              type="button"
              key={slot.id}
              className="dock-slot"
              onClick={openPopover}
              onContextMenu={(e) => hideSlotFromBar(e, slot.id)}
              title={t.dockSlotTip(slot.name, config.displayMode === "remaining", slot.badgeText)}
            >
              <BrandIcon id={slot.id} name={slot.rawName} size={26} />
              <span className={`dock-pct ${slot.lv}`}>{slot.badgeText}</span>
              <div className="dock-bar">
                <div
                  className={`dock-bar-fill ${slot.lv}`}
                  style={{ width: `${Math.max(8, Math.min(100, slot.barPct))}%` }}
                />
              </div>
            </button>
          ))}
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
  );
}
