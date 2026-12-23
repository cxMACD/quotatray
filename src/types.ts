export interface QuotaWindow {
  id: string;
  label: string;
  usedPercent: number | null;
  resetsAt: number | null;
  windowSeconds: number | null;
  detail: string | null;
  burnRatePerHour?: number | null;
  etaExhaustMs?: number | null;
  sparkline?: number[];
}

export type ProviderStatus =
  | { kind: "ok" }
  | { kind: "notConfigured"; hint: string }
  | { kind: "error"; message: string };

export interface ProviderSnapshot {
  id: string;
  name: string;
  category: "ide" | "cli" | "codingPlan" | "balance" | "gateway" | string;
  plan: string | null;
  source: string;
  status: ProviderStatus;
  windows: QuotaWindow[];
  fetchedAt: number;
  stale?: boolean;
  staleReason?: string | null;
}

export type AccountType =
  | "glm"
  | "minimax"
  | "kimi-code"
  | "aliyun"
  | "volcengine"
  | "newapi"
  | "deepseek"
  | "siliconflow"
  | "openrouter"
  | "moonshot";

export interface CustomAccount {
  type: AccountType;
  name?: string | null;
  baseUrl?: string | null;
  apiKey?: string | null;
  apiKeyEnv?: string | null;
}

export type ThemeId =
  | "obsidian-glass"
  | "frost-glass"
  | "antigravity-dark"
  | "claude-light"
  | "claude-dark"
  | "system";

export type DisplayMode = "remaining" | "used";
export type CapsuleOrientation = "horizontal" | "vertical";
export type LangId = "zh" | "en" | "system";

export interface Config {
  theme: ThemeId;
  lang: LangId;
  displayMode: DisplayMode;
  pollMinutes: number;
  adaptivePoll?: boolean;
  warnPercent: number;
  criticalPercent: number;
  pinned: boolean;
  launchAtLogin?: boolean;
  showCapsule: boolean;
  capsuleMinimized?: boolean;
  capsuleSmartFocus?: boolean;
  capsuleOrientation: CapsuleOrientation;
  capsuleGhost: boolean;
  capsuleX?: number | null;
  capsuleY?: number | null;
  hotkey: string;
  enabledApps: string[];
  autoDiscover: boolean;
  disabled: string[];
  capsuleHidden: string[];
  cursorToken?: string | null;
  traeToken?: string | null;
  traeRegion: string;
  qoderToken?: string | null;
  qoderRegion: string;
  codebuddyToken?: string | null;
  accounts: CustomAccount[];
}

export interface UpdateInfo {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  releaseUrl: string;
  notes: string;
  assetName: string | null;
  assetUrl: string | null;
  sha256Url: string | null;
  securityVault: string;
}

export interface AdvisorTip {
  kind: "switch" | "harvest" | "stale" | string;
  severity: "critical" | "warn" | "info" | string;
  signature: string;
  messageZh: string;
  messageEn: string;
  targetProviderId?: string | null;
}

export interface McpHostStatus {
  id: string;
  name: string;
  configPath: string;
  detected: boolean;
  registered: boolean;
}
