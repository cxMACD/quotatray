import { useEffect, useMemo, useState } from "react";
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
  displayMode: DisplayMode,
  warn: number,
  critical: number,
  lang: ResolvedLang,
): DockSlot[] {
  const slots: DockSlot[] = [];
  for (const s of snaps) {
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
    if (slots.length >= 6) break;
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
  const lang = resolveLang(config.lang);
  const t = I18N[lang];

  const slots = useMemo(
    () => buildSlots(snaps, config.displayMode, config.warnPercent, config.criticalPercent, lang),
    [snaps, config.displayMode, config.warnPercent, config.criticalPercent, lang],
  );

  const isVertical = config.capsuleOrientation === "vertical";
  const count = Math.max(1, slots.length);

  useEffect(() => {
    if (!inTauri) return;
    const width = isVertical ? 68 : count * 56 + 94;
    const height = isVertical ? count * 62 + 96 : 62;
    invoke("resize_capsule", { width, height }).catch(() => {});
  }, [inTauri, isVertical, count]);

  const openPopover = () => {
    if (inTauri) {
      invoke("toggle_popover_cmd").catch(() => {});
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

      <div className="dock-slots">
        {slots.length === 0 ? (
          <button type="button" className="dock-slot" onClick={openPopover} title={t.dockOpenQuotaTray}>
            <BrandIcon id="antigravity" name="Antigravity" size={26} />
            <span className="dock-pct">--</span>
            <div className="dock-bar"><div className="dock-bar-fill ok" style={{ width: "100%" }} /></div>
          </button>
        ) : (
          slots.map((slot) => (
            <button
              type="button"
              key={slot.id}
              className="dock-slot"
              onClick={openPopover}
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
          ))
        )}
      </div>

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
