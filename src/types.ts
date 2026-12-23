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
  category: "ide" | "cli" | "codingPlan" | "balance" | "gateway" | "web" | string;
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

export interface SubscriptionMeta {
  providerId: string;
  monthlyPrice?: number | null;
  currency: "CNY" | "USD" | string;
  renewalDay?: number | null;
}

export type AutoUpdateMode = "silent" | "download" | "notify" | "off";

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
  capsuleEdgeSnap?: boolean;
  capsuleClickThrough?: boolean;
  capsuleAutoHideFullscreen?: boolean;
  capsuleOrientation: CapsuleOrientation;
  capsuleGhost: boolean;
  capsuleX?: number | null;
  capsuleY?: number | null;
  hotkey: string;
  autoUpdateMode?: AutoUpdateMode;
  notifyOnRecovery?: boolean;
  webhookUrl?: string | null;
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
  aliyunApiKey?: string | null;
  subscriptions?: SubscriptionMeta[];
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
  portableAssetName?: string | null;
  portableAssetUrl?: string | null;
  sha256Url: string | null;
  isPortable?: boolean;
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

export interface ProviderLedgerEntry {
  id: string;
  name: string;
  plan: string | null;
  burn24hPct: number;
  burn7dPct: number;
  peakUsed7dPct: number;
  throttleCount7d: number;
  trackedHours: number;
  curve24h: number[];
  curve7d: number[];
  roiGrade: "high_value" | "healthy" | "underused" | string;
  monthlyPrice: number | null;
  currency: string;
  renewalInDays: number | null;
}

export interface LedgerReport {
  generatedAtMs: number;
  totalThrottles7d: number;
  totalMonthlyCnyEquiv: number;
  entries: ProviderLedgerEntry[];
}
