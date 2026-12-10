import { describe, expect, it } from "vitest";
import fc from "fast-check";
import { computeElapsedPercent, formatDuration, level, projectPace, representativeUsedPercent } from "./pace";
import { localizeBackendText } from "./i18n";

const H = 3600_000;

describe("computeElapsedPercent & projectPace", () => {
  it("computes exact time elapsed marker position", () => {
    expect(computeElapsedPercent(3 * H, 5 * 3600, 0)).toBeCloseTo(40);
    expect(computeElapsedPercent(-100, 3600, 0)).toBeNull();
    expect(computeElapsedPercent(10 * H, 5 * 3600, 0)).toBeNull();
  });

  it("predicts run-out before reset", () => {
    const p = projectPace(50, 4 * H, 18000, 0);
    expect(p).toEqual({ kind: "runsOut", inMs: H });
  });

  it("invariants: elapsed and pace are always bounded and finite", () => {
    fc.assert(
      fc.property(
        fc.double({ min: 0, max: 100, noNaN: true }),
        fc.integer({ min: 60, max: 30 * 86400 }),
        fc.double({ min: -0.2, max: 1.2, noNaN: true }),
        (used, windowSeconds, remainingFrac) => {
          const resetsAt = remainingFrac * windowSeconds * 1000;
          const elapsed = computeElapsedPercent(resetsAt, windowSeconds, 0);
          if (elapsed !== null) {
            expect(elapsed).toBeGreaterThanOrEqual(0);
            expect(elapsed).toBeLessThanOrEqual(100);
          }
          const p = projectPace(used, resetsAt, windowSeconds, 0);
          if (p.kind === "runsOut") {
            expect(Number.isFinite(p.inMs)).toBe(true);
            expect(p.inMs).toBeGreaterThanOrEqual(0);
          }
          if (p.kind === "onTrack") {
            expect(p.projectedPercent).toBeGreaterThanOrEqual(used - 1e-9);
            expect(p.projectedPercent).toBeLessThan(100);
          }
        },
      ),
    );
  });
});

describe("helpers", () => {
  it("formats durations cleanly", () => {
    expect(formatDuration(0)).toBe("即将");
    expect(formatDuration(45 * 60000)).toBe("45 分钟");
    expect(formatDuration(2 * H + 10 * 60000)).toBe("2小时 10分");
    expect(formatDuration(50 * H)).toBe("2天 2小时");
  });

  it("maps threshold levels", () => {
    expect(level(null)).toBe("none");
    expect(level(79.9)).toBe("ok");
    expect(level(80)).toBe("warn");
    expect(level(95)).toBe("critical");
  });

  it("yields from an exhausted Antigravity sub-pool to the remaining usable Gemini pool", () => {
    const rep = representativeUsedPercent([
      { id: "Gemini:5h", label: "5h (Gemini)", usedPercent: 34.7 },
      { id: "Gemini:weekly", label: "周限 (Gemini)", usedPercent: 69.4 },
      { id: "Claude & GPT:5h", label: "5h (Claude & GPT)", usedPercent: 100 },
      { id: "Claude & GPT:weekly", label: "周限 (Claude & GPT)", usedPercent: 100 },
    ]);
    expect(rep).toEqual({ usedPercent: 69.4, label: "周限 (Gemini)" });
  });

  it("property: bilingual formatDuration and localizeBackendText never emit NaN/undefined", () => {
    fc.assert(
      fc.property(
        fc.double({ min: -1e10, max: 1e11 }),
        fc.integer({ min: 0, max: 5000 }),
        fc.integer({ min: 1, max: 10000 }),
        (ms, used, total) => {
          const zhDur = formatDuration(ms, "zh");
          const enDur = formatDuration(ms, "en");
          expect(zhDur.includes("NaN")).toBe(false);
          expect(enDur.includes("NaN")).toBe(false);

          const raw = `剩余 ${used} / ${total}`;
          expect(localizeBackendText(raw, "zh")).toBe(raw);
          expect(localizeBackendText(raw, "en")).toBe(`${used} / ${total} left`);
        },
      ),
    );
  });
});
