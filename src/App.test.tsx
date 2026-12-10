import { describe, expect, it } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import App from "./App";
import { ProviderCard } from "./ProviderCard";
import { MiniCapsule } from "./MiniCapsule";
import { DEFAULT_CONFIG } from "./Settings";
import type { Config, ProviderSnapshot } from "./types";

describe("QuotaTray v0.3 Frosted Glass & Multi-Agent Dock System", () => {
  it("renders demo quota cards with BrandIcon badges, Pace Tick markers, and 1-click remaining/used toggle", () => {
    const { container } = render(<App />);
    expect(screen.getByText("QuotaTray")).toBeTruthy();
    expect(screen.getByText("Antigravity")).toBeTruthy();
    expect(screen.getByText("5h (Gemini)")).toBeTruthy();
    expect(screen.getByText("智谱 GLM Coding")).toBeTruthy();
    expect(screen.getByText("Trae")).toBeTruthy();
    expect(screen.getByText("Qoder")).toBeTruthy();
    expect(screen.getByText("WorkBuddy")).toBeTruthy();

    // Full-color squircle vector brand badges must render on every card
    const badges = container.querySelectorAll(".brand-badge");
    expect(badges.length).toBeGreaterThanOrEqual(7);

    // Pace Tick markers must render on timed windows
    const ticks = container.querySelectorAll(".q-pace-tick");
    expect(ticks.length).toBeGreaterThan(0);

    // Default v0.3 battery mode shows Remaining % (28% used -> 剩余 72%)
    expect(screen.getByText("剩余 %")).toBeTruthy();
    expect(screen.getByText("剩余 72%")).toBeTruthy();

    // 1-click header mode pill switches to Used %
    fireEvent.click(screen.getByText("剩余 %"));
    expect(screen.getByText("已用 %")).toBeTruthy();
    expect(screen.getByText("已用 28%")).toBeTruthy();

    // 1-click header language pill switches instantaneously between Chinese and English
    fireEvent.click(screen.getByText("EN"));
    expect(screen.getByText("中")).toBeTruthy();
    expect(screen.getByText("Used %")).toBeTruthy();
    expect(screen.getByText("28% used")).toBeTruthy();
    expect(screen.getByText("Zhipu GLM Coding")).toBeTruthy();
    expect(screen.getByText("Weekly (Gemini)")).toBeTruthy();

    // Click 中 to return to Simplified Chinese instantaneously
    fireEvent.click(screen.getByText("中"));
    expect(screen.getByText("EN")).toBeTruthy();
    expect(screen.getByText("智谱 GLM Coding")).toBeTruthy();
  });

  it("switches frosted glass and warm minimal themes instantaneously and validates relay Base URL", () => {
    render(<App />);
    const settingsBtn = screen.getByLabelText("设置");
    fireEvent.click(settingsBtn);

    fireEvent.click(screen.getByText("白霜毛玻璃"));
    expect(document.documentElement.dataset.theme).toBe("frost-glass");

    fireEvent.click(screen.getByText("暗晶毛玻璃"));
    expect(document.documentElement.dataset.theme).toBe("obsidian-glass");

    fireEvent.click(screen.getByText("Claude 暖白"));
    expect(document.documentElement.dataset.theme).toBe("claude-light");

    fireEvent.click(screen.getByText("Claude 暖黑"));
    expect(document.documentElement.dataset.theme).toBe("claude-dark");

    // Threshold numeric input can be cleared with Backspace without snapping back to 80 mid-edit
    const warnInput = screen.getByDisplayValue("80") as HTMLInputElement;
    fireEvent.change(warnInput, { target: { value: "" } });
    expect(warnInput.value).toBe("");
    fireEvent.change(warnInput, { target: { value: "75" } });
    expect(warnInput.value).toBe("75");

    // Verify DPAPI vault badge & 1-click update check button in Settings
    expect(screen.getByText(/Windows DPAPI/)).toBeTruthy();
    fireEvent.click(screen.getByText("检查更新"));
    expect(screen.getByText(/当前已是最新版本/)).toBeTruthy();

    // Add a relay without Base URL -> validation blocks save
    fireEvent.click(screen.getByText("+ 中转站"));
    fireEvent.click(screen.getByText("保存并生效"));
    expect(screen.getByText(/中转站账户需填写 Base URL/)).toBeTruthy();
  });

  it("displays stale cache badge during transient network fallback in both remaining and used modes", () => {
    const staleSnap: ProviderSnapshot = {
      id: "claude",
      name: "Claude Code",
      category: "cli",
      plan: "Max",
      source: "test",
      status: { kind: "ok" },
      fetchedAt: Date.now() - 60_000,
      stale: true,
      staleReason: "HTTP 429 cooldown",
      windows: [
        {
          id: "5h",
          label: "5 小时窗口",
          usedPercent: 72.5,
          resetsAt: Date.now() + 3600_000,
          windowSeconds: 18000,
          detail: null,
        },
      ],
    };
    const { rerender } = render(
      <ProviderCard snap={staleSnap} now={Date.now()} warn={80} critical={95} displayMode="remaining" />,
    );
    expect(screen.getByText("缓存")).toBeTruthy();
    expect(screen.getByText("剩余 27.5%")).toBeTruthy();

    rerender(
      <ProviderCard snap={staleSnap} now={Date.now()} warn={80} critical={95} displayMode="used" />,
    );
    expect(screen.getByText("已用 72.5%")).toBeTruthy();
  });

  it("renders Multi-Agent MiniCapsule Dock Strip with horizontal/vertical flip and coding ghost dodge", () => {
    const snaps: ProviderSnapshot[] = [
      {
        id: "antigravity",
        name: "Antigravity",
        category: "ide",
        plan: null,
        source: "",
        status: { kind: "ok" },
        fetchedAt: Date.now(),
        windows: [
          { id: "a", label: "5h", usedPercent: 31, resetsAt: null, windowSeconds: null, detail: null },
          { id: "b", label: "wk", usedPercent: 89, resetsAt: null, windowSeconds: null, detail: null },
        ],
      },
      {
        id: "trae",
        name: "Trae",
        category: "ide",
        plan: null,
        source: "",
        status: { kind: "ok" },
        fetchedAt: Date.now(),
        windows: [
          { id: "t", label: "Fast", usedPercent: 25, resetsAt: null, windowSeconds: null, detail: null },
        ],
      },
    ];
    let latestCfg: Config = { ...DEFAULT_CONFIG };
    const { container, rerender } = render(
      <MiniCapsule
        snaps={snaps}
        config={latestCfg}
        inTauri={false}
        onUpdateConfig={(next) => {
          latestCfg = next;
        }}
      />,
    );

    // Remaining mode: 89% used -> 11%, 25% used -> 75%
    expect(screen.getByText("11%")).toBeTruthy();
    expect(screen.getByText("75%")).toBeTruthy();

    const strip = container.querySelector(".dock-strip") as HTMLElement;
    expect(strip.classList.contains("horizontal")).toBe(true);

    // Dedicated drag grip carries data-tauri-drag-region while clickable slot buttons do NOT swallow click events
    const grip = container.querySelector(".dock-grip") as HTMLElement;
    expect(grip.hasAttribute("data-tauri-drag-region")).toBe(true);
    const firstSlot = container.querySelector("button.dock-slot") as HTMLButtonElement;
    expect(firstSlot).toBeTruthy();
    expect(firstSlot.hasAttribute("data-tauri-drag-region")).toBe(false);

    // Hover over slot triggers ghost dodge opacity class when capsuleGhost is enabled
    fireEvent.mouseEnter(strip);
    expect(strip.classList.contains("ghosted")).toBe(true);
    fireEvent.mouseLeave(strip);
    expect(strip.classList.contains("ghosted")).toBe(false);

    // Flip orientation to vertical
    const handleUpdate = (next: Config) => {
      latestCfg = next;
    };
    fireEvent.click(screen.getByLabelText("切换横竖方向"));
    expect(latestCfg.capsuleOrientation).toBe("vertical");
    rerender(<MiniCapsule snaps={snaps} config={latestCfg} inTauri={false} onUpdateConfig={handleUpdate} />);
    expect((container.querySelector(".dock-strip") as HTMLElement).classList.contains("vertical")).toBe(true);

    // Unchecking / right-clicking an app removes its slot DOM node completely (zero placeholder gap)
    expect(container.querySelectorAll("button.dock-slot").length).toBe(2);
    fireEvent.contextMenu(container.querySelectorAll("button.dock-slot")[0]);
    expect(latestCfg.capsuleHidden).toContain("antigravity");
    rerender(<MiniCapsule snaps={snaps} config={latestCfg} inTauri={false} onUpdateConfig={handleUpdate} />);
    expect(container.querySelectorAll("button.dock-slot").length).toBe(1);
    expect(screen.queryByText("11%")).toBeNull();
    expect(screen.getByText("75%")).toBeTruthy();
  });

  it("allows picking which apps display in Settings and removes unchecked apps immediately", () => {
    const { container } = render(<App />);
    expect(screen.getByText("WorkBuddy")).toBeTruthy();

    fireEvent.click(screen.getByLabelText("设置"));
    // Find WorkBuddy chip in Displayed Apps and toggle it off
    const wbChips = screen.getAllByText("WorkBuddy");
    fireEvent.click(wbChips[wbChips.length - 1]);
    fireEvent.click(screen.getByText("保存并生效"));

    // WorkBuddy card is completely removed from the main list
    expect(screen.queryByText("WorkBuddy")).toBeNull();
    expect(container.querySelectorAll(".q-card").length).toBe(6);
  });
});
