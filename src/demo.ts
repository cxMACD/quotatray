import type { ProviderSnapshot } from "./types";

const H = 3600_000;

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
        { id: "Claude:5h", label: "5h (Claude & GPT)", usedPercent: 84, resetsAt: now + 1.8 * H, windowSeconds: 18000, detail: "18.4M ($11.90)" },
        { id: "Claude:weekly", label: "周限 (Claude & GPT)", usedPercent: 61, resetsAt: now + 5.1 * 24 * H, windowSeconds: 604800, detail: null },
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
      id: "account:0",
      name: "智谱 GLM Coding",
      category: "codingPlan",
      plan: "GLM Pro",
      source: "open.bigmodel.cn quota/limit",
      status: ok,
      fetchedAt: now,
      windows: [
        { id: "glm_5h", label: "5 小时 Token 限额", usedPercent: 41, resetsAt: now + 2.4 * H, windowSeconds: 18000, detail: null },
      ],
    },
    {
      id: "trae",
      name: "Trae",
      category: "ide",
      plan: "Trae Pro",
      source: "api.trae.com.cn entitlement",
      status: ok,
      fetchedAt: now,
      windows: [
        { id: "pack_0", label: "Fast 请求", usedPercent: 25, resetsAt: now + 18 * 24 * H, windowSeconds: 2592000, detail: "已用 150 / 600" },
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
        { id: "credits", label: "Big Model Credits", usedPercent: 19.5, resetsAt: now + 20 * 24 * H, windowSeconds: 2592000, detail: "剩余 1610 / 2000" },
      ],
    },
    {
      id: "codebuddy",
      name: "WorkBuddy",
      category: "ide",
      plan: "Pro",
      source: "workbuddy-ai/workbuddy.db",
      status: ok,
      fetchedAt: now,
      windows: [
        { id: "cb_credits", label: "月度 Credits", usedPercent: 32, resetsAt: now + 16 * 24 * H, windowSeconds: 2592000, detail: "剩余 680 / 1000" },
      ],
    },
    {
      id: "account:1",
      name: "DeepSeek",
      category: "balance",
      plan: null,
      source: "api.deepseek.com/user/balance",
      status: ok,
      fetchedAt: now,
      windows: [
        { id: "balance_CNY", label: "可用余额 CNY", usedPercent: null, resetsAt: null, windowSeconds: null, detail: "¥86.40" },
      ],
    },
  ];
}
