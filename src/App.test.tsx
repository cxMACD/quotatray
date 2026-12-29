import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import App from "./App";
import { ProviderCard } from "./ProviderCard";
import { MiniCapsule } from "./MiniCapsule";
import { DEFAULT_CONFIG } from "./Settings";
import type { Config, ProviderSnapshot } from "./types";

describe("QuotaTray Whitelist App Picker, Web Agents & Credits-Only Rules", () => {
  it("renders ChatGPT & Dots, Grok Bot, Meta Muse cycle bars and Qoder pure credits without percentage bar", () => {
    const { container } = render(<App />);
    expect(screen.getByText("QuotaTray")).toBeTruthy();
    expect(screen.getByText("Antigravity")).toBeTruthy();
    expect(screen.getByText("ChatGPT & Dots")).toBeTruthy();
    expect(screen.getByText("Grok / Grok Bot")).toBeTruthy();
    expect(screen.getByText("Meta Muse")).toBeTruthy();
    expect(screen.getByText("Qoder")).toBeTruthy();

    // Credits-only platform (Qoder) displays remaining points ("1610 积分") WITHOUT a progressbar track!
    expect(screen.getByText("1610 积分")).toBeTruthy();
    expect(container.querySelector('[aria-label="剩余积分"]')).toBeNull();

    // 1-click header mode pill switches to Used %
    fireEvent.click(screen.getByText("剩余 %"));
    expect(screen.getByText("已用 %")).toBeTruthy();
    expect(screen.getByText("已用 28%")).toBeTruthy();

    // 1-click header language pill switches instantaneously between Chinese and English
    fireEvent.click(screen.getByText("EN"));
    expect(screen.getByText("中")).toBeTruthy();
    expect(screen.getByText("1610 pts")).toBeTruthy();
    expect(screen.getByText("Weekly (ChatGPT & Dots)")).toBeTruthy();

    fireEvent.click(screen.getByText("中"));
    expect(screen.getByText("1610 积分")).toBeTruthy();
  });

  it("defaults production whitelist to ['antigravity'], enables launchAtLogin by default, and renders minimize button", () => {
    expect(DEFAULT_CONFIG.enabledApps).toEqual(["antigravity"]);
    expect(DEFAULT_CONFIG.autoDiscover).toBe(false);
    expect(DEFAULT_CONFIG.launchAtLogin).toBe(true);
    expect(DEFAULT_CONFIG.capsuleMinimized).toBe(false);

    const { container } = render(<App />);
    expect(screen.getByLabelText("最小化至托盘")).toBeTruthy();
    expect(screen.getByText("Meta Muse")).toBeTruthy();

    // Open "+ 应用" whitelist picker from header bar
    fireEvent.click(screen.getByText("+ 应用"));
    expect(screen.getByText(/白名单自选模式/)).toBeTruthy();

    // Uncheck Meta Muse -> immediately removed from panel when returning
    fireEvent.click(screen.getByText("Meta Muse (muse.ai)"));
    fireEvent.click(screen.getByText("完成"));

    expect(screen.queryByText("Meta Muse")).toBeNull();
    expect(container.querySelectorAll(".q-card").length).toBe(5);
  });

  it("switches frosted glass themes, checks DPAPI vault, and allows clearing numeric inputs", () => {
    render(<App />);
    fireEvent.click(screen.getByLabelText("设置"));

    fireEvent.click(screen.getByText("白霜毛玻璃"));
    expect(document.documentElement.dataset.theme).toBe("frost-glass");

    const warnInput = screen.getByDisplayValue("80") as HTMLInputElement;
    fireEvent.change(warnInput, { target: { value: "" } });
    expect(warnInput.value).toBe("");
    fireEvent.change(warnInput, { target: { value: "75" } });
    expect(warnInput.value).toBe("75");

    expect(screen.getByText(/Windows DPAPI/)).toBeTruthy();
    fireEvent.click(screen.getByText("检查更新"));
    expect(screen.getByText(/当前已是最新版本/)).toBeTruthy();

    fireEvent.click(screen.getByText("+ 中转站"));
    fireEvent.click(screen.getByText("保存并生效"));
    expect(screen.getByText(/中转站账户需填写 Base URL/)).toBeTruthy();
  });

  it("renders MiniCapsule strictly from whitelist and omits progress bar on Credits-only apps", () => {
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
          { id: "b", label: "wk", usedPercent: 89, resetsAt: null, windowSeconds: null, detail: null },
        ],
      },
      {
        id: "qoder",
        name: "Qoder",
        category: "ide",
        plan: null,
        source: "",
        status: { kind: "ok" },
        fetchedAt: Date.now(),
        windows: [
          { id: "c", label: "剩余积分", usedPercent: null, resetsAt: null, windowSeconds: null, detail: "1610 积分" },
        ],
      },
      {
        id: "unchosen-port",
        name: "Local Port 31415",
        category: "gateway",
        plan: null,
        source: "",
        status: { kind: "ok" },
        fetchedAt: Date.now(),
        windows: [
          { id: "h", label: "网关状态", usedPercent: null, resetsAt: null, windowSeconds: null, detail: "在线 3ms" },
        ],
      },
    ];

    let latestCfg: Config = { ...DEFAULT_CONFIG, enabledApps: ["antigravity", "qoder"] };
    const handleUpdate = (next: Config) => {
      latestCfg = next;
    };
    const { container, rerender } = render(
      <MiniCapsule snaps={snaps} config={latestCfg} inTauri={false} onUpdateConfig={handleUpdate} />,
    );

    // Unchosen port ("unchosen-port") is NOT in enabledApps -> completely excluded!
    expect(container.querySelectorAll("button.dock-slot").length).toBe(2);
    // Antigravity (cycle quota) has 11% + progress bar; Qoder (credits) shows "1610" WITHOUT a progress bar!
    expect(screen.getByText("11%")).toBeTruthy();
    expect(screen.getByText("1610")).toBeTruthy();
    expect(container.querySelectorAll(".dock-bar").length).toBe(1);

    // Right-clicking Antigravity hides it completely with 0 placeholder gap
    fireEvent.contextMenu(container.querySelectorAll("button.dock-slot")[0]);
    rerender(<MiniCapsule snaps={snaps} config={latestCfg} inTauri={false} onUpdateConfig={handleUpdate} />);
    expect(container.querySelectorAll("button.dock-slot").length).toBe(1);
  });

  it("always shows explicitly checked apps like Volcengine on the desktop tab bar even before first sync", () => {
    const snaps: ProviderSnapshot[] = [
      {
        id: "volcengine-coding",
        name: "火山方舟 Coding Plan",
        category: "codingPlan",
        plan: null,
        source: "",
        status: { kind: "notConfigured", hint: "点击用 Turbo 浏览器同步" },
        fetchedAt: Date.now(),
        windows: [],
      },
    ];
    const cfg: Config = {
      ...DEFAULT_CONFIG,
      enabledApps: ["volcengine-coding", "aliyun-coding"],
    };
    const { container } = render(<MiniCapsule snaps={snaps} config={cfg} inTauri={false} />);
    // Both checked apps (one notConfigured in snaps, one newly checked before snaps loaded) appear on the tab bar!
    expect(container.querySelectorAll("button.dock-slot").length).toBe(2);
    expect(screen.getAllByText("待同步").length).toBe(2);

    // Clicking the horizontal/vertical flip button in `.dock-controls` MUST fire `onClick` cleanly (even with `inTauri={true}`)!
    let currentCfg: Config = { ...cfg, capsuleOrientation: "vertical" };
    const { container: c2, rerender } = render(
      <MiniCapsule
        snaps={snaps}
        config={currentCfg}
        inTauri={true}
        onUpdateConfig={(next) => {
          currentCfg = next;
        }}
      />,
    );
    expect(c2.querySelector(".dock-strip")?.classList.contains("vertical")).toBe(true);
    const flipBtn = c2.querySelectorAll(".dock-controls .dock-btn")[1] as HTMLButtonElement;
    fireEvent.pointerDown(flipBtn, { button: 0, pointerId: 1 });
    fireEvent.pointerUp(flipBtn, { button: 0, pointerId: 1 });
    fireEvent.click(flipBtn);
    expect(currentCfg.capsuleOrientation).toBe("horizontal");
    rerender(
      <MiniCapsule
        snaps={snaps}
        config={currentCfg}
        inTauri={true}
        onUpdateConfig={(next) => {
          currentCfg = next;
        }}
      />,
    );
    expect(c2.querySelector(".dock-strip")?.classList.contains("horizontal")).toBe(true);

    // Clicking the minimize (`—`) button folds the dock strip into a compact mini-pill, and clicking the pill restores it!
    const minBtn = c2.querySelector('[aria-label="最小化胶囊条"]') as HTMLButtonElement;
    expect(minBtn).toBeTruthy();
    fireEvent.click(minBtn);
    expect(currentCfg.capsuleMinimized).toBe(true);

    rerender(
      <MiniCapsule
        snaps={snaps}
        config={currentCfg}
        inTauri={true}
        onUpdateConfig={(next) => {
          currentCfg = next;
        }}
      />,
    );
    expect(c2.querySelector(".dock-strip.minimized")).toBeTruthy();
    const restorePill = c2.querySelector("button.dock-mini-pill") as HTMLButtonElement;
    expect(restorePill).toBeTruthy();
    fireEvent.click(restorePill);
    expect(currentCfg.capsuleMinimized).toBe(false);
  });

  it("displays stale cache badge during transient network fallback", () => {
    const staleSnap: ProviderSnapshot = {
      id: "grok-web",
      name: "Grok / Grok Bot",
      category: "web",
      plan: "SuperGrok",
      source: "test",
      status: { kind: "ok" },
      fetchedAt: Date.now() - 60_000,
      stale: true,
      staleReason: "HTTP 429 cooldown",
      windows: [
        {
          id: "wk",
          label: "每周共享池 (Grok & Bot)",
          usedPercent: 30,
          resetsAt: Date.now() + 3600_000,
          windowSeconds: 604800,
          detail: null,
        },
      ],
    };
    render(<ProviderCard snap={staleSnap} now={Date.now()} warn={80} critical={95} displayMode="remaining" />);
    expect(screen.getByText("缓存")).toBeTruthy();
    expect(screen.getByText("剩余 70%")).toBeTruthy();
  });

  it("renders Smart Advisor switch recommendation, real-time burn velocity, sparkline, Smart Focus +N fold, and 1-click MCP host connect", () => {
    const { container } = render(<App />);
    // 2A Smart Advisor banner surfaces switching recommendation when Claude 5h pool is burning hot at 84%
    expect(screen.getByRole("status").textContent).toMatch(/建议重任务切换至/);
    // Real-time burn velocity badge (-25%/h) and inline SVG sparkline render on the active pool
    expect(screen.getByText("-25%/h")).toBeTruthy();
    expect(container.querySelector("svg.q-sparkline polyline")).toBeTruthy();

    // Dismissing the tip hides the 2A banner cleanly (0 clutter)
    fireEvent.click(screen.getByLabelText("忽略此条建议"));
    expect(screen.queryByRole("status")).toBeNull();

    // 4A 1-Click MCP Host Registration inside Settings
    fireEvent.click(screen.getByLabelText("设置"));
    expect(screen.getByText(/AI 智能体额度自感知/)).toBeTruthy();
    const connectBtns = screen.getAllByText("一键接入");
    expect(connectBtns.length).toBe(3);
    fireEvent.click(connectBtns[0]);
    expect(screen.getByText("已接入 ✓")).toBeTruthy();

    // 3A Smart Focus mode on MiniCapsule folds healthy idle apps into +N and expands on mouse hover
    const now = Date.now();
    const focusSnaps: ProviderSnapshot[] = [
      {
        id: "antigravity",
        name: "Antigravity",
        category: "ide",
        plan: null,
        source: "",
        status: { kind: "ok" },
        fetchedAt: now,
        windows: [{ id: "5h", label: "5h", usedPercent: 85, resetsAt: null, windowSeconds: 18000, detail: null, burnRatePerHour: 18 }],
      },
      {
        id: "chatgpt-web",
        name: "ChatGPT",
        category: "web",
        plan: null,
        source: "",
        status: { kind: "ok" },
        fetchedAt: now,
        windows: [{ id: "wk", label: "wk", usedPercent: 5, resetsAt: null, windowSeconds: 604800, detail: null }],
      },
      {
        id: "grok-web",
        name: "Grok",
        category: "web",
        plan: null,
        source: "",
        status: { kind: "ok" },
        fetchedAt: now,
        windows: [{ id: "wk", label: "wk", usedPercent: 0, resetsAt: null, windowSeconds: 604800, detail: null }],
      },
    ];
    const focusCfg: Config = {
      ...DEFAULT_CONFIG,
      capsuleSmartFocus: true,
      enabledApps: ["antigravity", "chatgpt-web", "grok-web"],
    };
    const { container: dockC } = render(<MiniCapsule snaps={focusSnaps} config={focusCfg} inTauri={false} />);
    expect(dockC.querySelectorAll("button.dock-slot").length).toBe(1);
    expect(dockC.querySelector(".dock-folded-badge")?.textContent).toBe("+2");
    expect(dockC.querySelector(".dock-burn-dot")).toBeTruthy();

    // Hovering over the dock strip smoothly expands all 3 apps!
    fireEvent.mouseEnter(dockC.querySelector(".dock-strip")!);
    expect(dockC.querySelectorAll("button.dock-slot").length).toBe(3);
    expect(dockC.querySelector(".dock-folded-badge")).toBeNull();
  });

  it("renders v1.3 Ledger & ROI Audit view, 23-app ecosystem catalog, and honest rate-limit / expired dock badges", () => {
    const { container } = render(<App />);

    // Open v1.3 Ledger & Subscription ROI Audit from header "复盘" pill
    fireEvent.click(screen.getByText("复盘"));
    expect(screen.getByText(/额度消耗复盘账本 & 订阅回本体检/)).toBeTruthy();
    expect(screen.getByText(/我的 AI 额度装备卡/)).toBeTruthy();
    expect(container.querySelectorAll("svg.ledger-chart").length).toBeGreaterThan(0);

    // Switch 7d <-> 24h curve horizon
    fireEvent.click(screen.getByText("24h"));
    expect(screen.getAllByText(/24h 累计消耗:/).length).toBeGreaterThan(0);
    fireEvent.click(screen.getByText("返回额度列表"));

    // Verify 7A expanded 23-app ecosystem in AppPicker
    fireEvent.click(screen.getByText("+ 应用"));
    expect(screen.getByText("Claude 网页版 (claude.ai)")).toBeTruthy();
    expect(screen.getByText("智谱 GLM Coding Plan")).toBeTruthy();
    expect(screen.getByText("MiniMax Coding Plan")).toBeTruthy();
    expect(screen.getByText("Windsurf (Codeium)")).toBeTruthy();
    expect(screen.getByText("DeepSeek 开放平台")).toBeTruthy();
    expect(screen.getByText("硅基流动 SiliconFlow")).toBeTruthy();
    expect(screen.getByText("OpenRouter")).toBeTruthy();

    // Verify 4A honest rate-limit ("限流") and expired ("过期") badges on MiniCapsule
    const now = Date.now();
    const truthSnaps: ProviderSnapshot[] = [
      {
        id: "aliyun-coding",
        name: "阿里云 Coding Plan",
        category: "codingPlan",
        plan: "百炼 Coding Plan · 限流中",
        source: "API",
        status: { kind: "ok" },
        fetchedAt: now,
        windows: [
          { id: "5h", label: "5 小时限流窗口", usedPercent: 100, resetsAt: now + 1800_000, windowSeconds: 18000, detail: "已触发限流" },
          { id: "monthly", label: "每月限额", usedPercent: 7.29, resetsAt: null, windowSeconds: 2592000, detail: null },
        ],
      },
      {
        id: "volcengine-coding",
        name: "火山方舟 Coding Plan",
        category: "codingPlan",
        plan: null,
        source: "",
        status: { kind: "error", message: "火山方舟网页缓存已过期（12 天前）" },
        fetchedAt: now,
        windows: [],
      },
    ];
    const truthCfg: Config = {
      ...DEFAULT_CONFIG,
      enabledApps: ["aliyun-coding", "volcengine-coding"],
    };
    render(<MiniCapsule snaps={truthSnaps} config={truthCfg} inTauri={false} />);
    expect(screen.getByText("限流")).toBeTruthy();
    expect(screen.getByText("过期")).toBeTruthy();
  });

  it("renders v1.4 Project Burn Leaderboard, Upstream Incident Pill, IDE Statusbar Installer & 360° Arc Ring Capsule", () => {
    const { container } = render(<App />);

    // 13A Project Burn Leaderboard & Prompt Cache savings inside LedgerView
    fireEvent.click(screen.getByText("复盘"));
    expect(screen.getByText(/项目级烧额度排行榜 & Prompt 缓存省钱透视/)).toBeTruthy();
    expect(screen.getByText("quotatray")).toBeTruthy();
    expect(screen.getByText("starrift-lone")).toBeTruthy();
    expect(screen.getByText(/缓存命中率 92.6%/)).toBeTruthy();
    fireEvent.click(screen.getByText("返回额度列表"));

    // 15A 1-Click IDE Bottom Status Bar Companion inside Settings
    fireEvent.click(screen.getByLabelText("设置"));
    expect(screen.getByText(/编辑器底部状态栏直投/)).toBeTruthy();
    const installBtns = screen.getAllByText("一键装入状态栏");
    expect(installBtns.length).toBeGreaterThan(0);
    fireEvent.click(installBtns[0]);
    expect(screen.getByText("状态栏伴侣已装入 ✓")).toBeTruthy();

    // 14A Official Upstream Incident pill on ProviderCard
    const snap: ProviderSnapshot = {
      id: "claude",
      name: "Claude Code",
      category: "cli",
      plan: "Max",
      source: "oauth",
      status: { kind: "ok" },
      fetchedAt: Date.now(),
      windows: [{ id: "5h", label: "5h", usedPercent: 45, resetsAt: null, windowSeconds: 18000, detail: null }],
    };
    render(
      <ProviderCard
        snap={snap}
        now={Date.now()}
        warn={80}
        critical={95}
        displayMode="remaining"
        incident={{ indicator: "major", description: "Elevated API errors", statusUrl: "https://status.anthropic.com" }}
      />,
    );
    expect(screen.getByText("⚠ 官方异常")).toBeTruthy();

    // 16A Minimalist 360° Arc Ring Gauge Mode on MiniCapsule
    let ringCfg: Config = { ...DEFAULT_CONFIG, capsuleStyle: "rings", enabledApps: ["claude"] };
    const { container: ringC, rerender } = render(
      <MiniCapsule
        snaps={[snap]}
        config={ringCfg}
        inTauri={false}
        onUpdateConfig={(next) => {
          ringCfg = next;
        }}
      />,
    );
    expect(ringC.querySelectorAll(".dock-ring-gauge").length).toBe(1);
    expect(ringC.querySelectorAll("circle.dock-ring-arc").length).toBe(1);

    // Clicking the Arc Ring toggle button switches back to Numeric Bars cleanly
    fireEvent.click(ringC.querySelector('[aria-label="切换极简圆环表盘"]')!);
    expect(ringCfg.capsuleStyle).toBe("bars");
    rerender(<MiniCapsule snaps={[snap]} config={ringCfg} inTauri={false} />);
    expect(ringC.querySelectorAll(".dock-ring-gauge").length).toBe(0);
    expect(container).toBeTruthy();
  });

  it("prompts user to choose browser (including ego) instead of auto-launching Turbo on web login", async () => {
    const calls: Array<{ cmd: string; args?: Record<string, unknown> }> = [];
    vi.stubGlobal("__TAURI_INTERNALS__", {
      invoke: async (cmd: string, args?: Record<string, unknown>) => {
        calls.push({ cmd, args });
        if (cmd === "list_login_browsers") {
          return [
            { id: "ego", label: "ego 浏览器", exePath: "C:\\ego.exe" },
            { id: "edge", label: "Microsoft Edge", exePath: "C:\\msedge.exe" },
            { id: "system", label: "系统默认浏览器", exePath: null },
          ];
        }
        return "ok";
      },
    });

    let remembered: string | null = null;
    const aliyunErr: ProviderSnapshot = {
      id: "aliyun-coding",
      name: "阿里云 Coding Plan",
      category: "codingPlan",
      plan: null,
      source: "web",
      status: { kind: "error", message: "登录已过期" },
      fetchedAt: Date.now(),
      windows: [],
    };
    render(
      <ProviderCard
        snap={aliyunErr}
        now={Date.now()}
        warn={80}
        critical={95}
        displayMode="remaining"
        preferredLoginBrowser={null}
        onSavePreferredBrowser={(id) => {
          remembered = id;
        }}
      />,
    );

    fireEvent.click(screen.getByText("打开网页重登 ↗"));
    const egoBtn = await screen.findByText("ego 浏览器");
    fireEvent.click(screen.getByText(/记住我的选择/));
    fireEvent.click(egoBtn);

    expect(remembered).toBe("ego");
    expect(
      calls.some(
        (c) =>
          c.cmd === "open_web_login" &&
          c.args?.providerId === "aliyun-coding" &&
          c.args?.browserId === "ego",
      ),
    ).toBe(true);
    vi.unstubAllGlobals();
  });

  it("displays pinned plan/sub-window on minimized capsule and allows right-click switching", () => {
    const snaps: ProviderSnapshot[] = [
      {
        id: "claude",
        name: "Claude Code",
        category: "cli",
        plan: "Max",
        source: "oauth",
        status: { kind: "ok" },
        fetchedAt: Date.now(),
        windows: [{ id: "5h", label: "5 小时窗口", usedPercent: 98, resetsAt: null, windowSeconds: 18000, detail: null }],
      },
      {
        id: "antigravity",
        name: "Antigravity",
        category: "ide",
        plan: "Google AI Ultra",
        source: "rpc",
        status: { kind: "ok" },
        fetchedAt: Date.now(),
        windows: [
          { id: "Gemini:5h", label: "5h (Gemini)", usedPercent: 20, resetsAt: null, windowSeconds: 18000, detail: null },
          { id: "Gemini:weekly", label: "周限 (Gemini)", usedPercent: 72, resetsAt: null, windowSeconds: 604800, detail: null },
        ],
      },
    ];
    let currentCfg: Config = {
      ...DEFAULT_CONFIG,
      capsuleMinimized: true,
      capsuleMiniProvider: "antigravity",
      capsuleMiniWindow: "Gemini:weekly",
      enabledApps: ["claude", "antigravity"],
    };
    const { rerender } = render(
      <MiniCapsule
        snaps={snaps}
        config={currentCfg}
        inTauri={false}
        onUpdateConfig={(next) => {
          currentCfg = next;
        }}
      />,
    );

    // Must show Antigravity Gemini:weekly remaining (28%), NOT Claude's urgent 2%!
    expect(screen.getByText("28%")).toBeTruthy();

    // Right-click opens quick switcher menu -> pick Claude Code 5h
    fireEvent.contextMenu(screen.getByLabelText(/展开/));
    fireEvent.click(screen.getByText(/Claude Code · 5 小时窗口/));
    expect(currentCfg.capsuleMiniProvider).toBe("claude");
    expect(currentCfg.capsuleMiniWindow).toBe("5h");

    rerender(<MiniCapsule snaps={snaps} config={currentCfg} inTauri={false} />);
    expect(screen.getByText("2%")).toBeTruthy();

    // Expanded capsule also exposes a dedicated Pin button in dock-controls
    const expandedCfg: Config = { ...currentCfg, capsuleMinimized: false };
    rerender(
      <MiniCapsule
        snaps={snaps}
        config={expandedCfg}
        inTauri={false}
        onUpdateConfig={(next) => {
          currentCfg = next;
        }}
      />,
    );
    fireEvent.click(screen.getByLabelText("选择缩小后显示的套餐"));
    fireEvent.click(screen.getByText(/Antigravity · 周限 \(Gemini\)/));
    expect(currentCfg.capsuleMiniProvider).toBe("antigravity");
    expect(currentCfg.capsuleMiniWindow).toBe("Gemini:weekly");
  });
});
