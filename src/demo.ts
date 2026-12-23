import type { ProviderSnapshot } from "./types";

const H = 3600_000;

export const DEMO_ENABLED_APPS = [
  "antigravity",
  "chatgpt-web",
  "grok-web",
  "muse-web",
  "claude",
  "qoder",
];

export function demoSnapshots(): ProviderSnapshot[] {
  const now = Date.now();
  const ok = { kind: "ok" as const };
  return [
    {
      id: "antigravity",
      name: "Antigravity",
      category: "ide",
      plan: "Google AI Ultra · 5x",
      source: "Antigravity 本地实时快照",
      status: ok,
      fetchedAt: now,
      windows: [
        { id: "Gemini:5h", label: "5h (Gemini)", usedPercent: 28, resetsAt: now + 3.6 * H, windowSeconds: 18000, detail: "42.8M ($14.12)" },
        { id: "Gemini:weekly", label: "周限 (Gemini)", usedPercent: 46, resetsAt: now + 3.2 * 24 * H, windowSeconds: 604800, detail: null },
        {
          id: "Claude:5h",
          label: "5h (Claude & GPT)",
          usedPercent: 84,
          resetsAt: now + 1.8 * H,
          windowSeconds: 18000,
          detail: "18.4M ($11.90)",
          burnRatePerHour: 24.5,
          etaExhaustMs: 39 * 60_000,
          sparkline: [52, 60, 68, 76, 84],
        },
        { id: "Claude:weekly", label: "周限 (Claude & GPT)", usedPercent: 61, resetsAt: now + 5.1 * 24 * H, windowSeconds: 604800, detail: null },
      ],
    },
    {
      id: "chatgpt-web",
      name: "ChatGPT & Dots",
      category: "web",
      plan: "Pro",
      source: "chatgpt.com 网页实时会话",
      status: ok,
      fetchedAt: now,
      windows: [
        { id: "primary", label: "5 小时窗口", usedPercent: 22, resetsAt: now + 3.8 * H, windowSeconds: 18000, detail: null },
        { id: "secondary", label: "每周额度 (ChatGPT & Dots)", usedPercent: 35, resetsAt: now + 4.6 * 24 * H, windowSeconds: 604800, detail: null },
      ],
    },
    {
      id: "grok-web",
      name: "Grok / Grok Bot",
      category: "web",
      plan: "SuperGrok",
      source: "grok.com 网页实时会话",
      status: ok,
      fetchedAt: now,
      windows: [
        { id: "weekly", label: "每周共享池 (Grok & Bot)", usedPercent: 31, resetsAt: now + 5.2 * 24 * H, windowSeconds: 604800, detail: null },
        { id: "default_win", label: "对话窗口 (Grok) (2h)", usedPercent: 18, resetsAt: now + 1.4 * H, windowSeconds: 7200, detail: "余 82/100" },
      ],
    },
    {
      id: "muse-web",
      name: "Meta Muse",
      category: "web",
      plan: "Power",
      source: "muse.ai 网页实时会话",
      status: ok,
      fetchedAt: now,
      windows: [
        { id: "weekly_tokens", label: "每周 Token 额度", usedPercent: 26, resetsAt: now + 4.8 * 24 * H, windowSeconds: 604800, detail: "余 370M / 500M" },
        { id: "extra_credits", label: "剩余积分包", usedPercent: null, resetsAt: null, windowSeconds: null, detail: "1.00B 积分" },
      ],
    },
    {
      id: "claude",
      name: "Claude Code",
      category: "cli",
      plan: "Max",
      source: "Claude statusLine 实时推送",
      status: ok,
      fetchedAt: now,
      windows: [
        { id: "five_hour", label: "5 小时窗口", usedPercent: 34.5, resetsAt: now + 3.1 * H, windowSeconds: 18000, detail: null },
        { id: "seven_day", label: "每周总限额", usedPercent: 22, resetsAt: now + 4.5 * 24 * H, windowSeconds: 604800, detail: null },
      ],
    },
    {
      id: "qoder",
      name: "Qoder",
      category: "ide",
      plan: "Pro",
      source: "qoder.com.cn big_model_credits",
      status: ok,
      fetchedAt: now,
      windows: [
        { id: "credits", label: "剩余积分", usedPercent: null, resetsAt: null, windowSeconds: null, detail: "1610 积分" },
      ],
    },
  ];
}
