export type BrandKey =
  | "antigravity"
  | "claude"
  | "codex"
  | "trae"
  | "qoder"
  | "zcode"
  | "glm"
  | "kimi"
  | "minimax"
  | "codebuddy"
  | "cursor"
  | "copilot"
  | "gemini"
  | "deepseek"
  | "siliconflow"
  | "openrouter"
  | "relay";

export function resolveBrandKey(id: string, name: string): BrandKey {
  const s = `${id} ${name}`.toLowerCase();
  if (s.includes("antigravity") || s.includes("反重力")) return "antigravity";
  if (s.includes("claude")) return "claude";
  if (s.includes("codex") || s.includes("openai") || s.includes("chatgpt")) return "codex";
  if (s.includes("trae")) return "trae";
  if (s.includes("qoder")) return "qoder";
  if (s.includes("zcode")) return "zcode";
  if (s.includes("glm") || s.includes("智谱") || s.includes("bigmodel")) return "glm";
  if (s.includes("kimi") || s.includes("moonshot")) return "kimi";
  if (s.includes("minimax")) return "minimax";
  if (s.includes("codebuddy") || s.includes("workbuddy")) return "codebuddy";
  if (s.includes("cursor")) return "cursor";
  if (s.includes("copilot") || s.includes("github")) return "copilot";
  if (s.includes("gemini")) return "gemini";
  if (s.includes("deepseek")) return "deepseek";
  if (s.includes("silicon") || s.includes("硅基")) return "siliconflow";
  if (s.includes("openrouter")) return "openrouter";
  return "relay";
}

export function BrandIcon({
  id,
  name,
  size = 24,
}: {
  id: string;
  name: string;
  size?: number;
}) {
  const brand = resolveBrandKey(id, name);
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 28 28"
      fill="none"
      aria-hidden="true"
      className={`brand-badge brand-${brand}`}
    >
      {brand === "antigravity" && (
        <>
          <rect width="28" height="28" rx="7" fill="#1D2335" />
          <circle cx="14" cy="14" r="7.5" stroke="#5CA0FF" strokeWidth="2" strokeDasharray="32 14" />
          <path d="M14 6.5L19.5 19.5H16.6L14 13.2L11.4 19.5H8.5L14 6.5Z" fill="#EDF4FF" />
        </>
      )}

      {brand === "claude" && (
        <>
          <rect width="28" height="28" rx="7" fill="#D97757" />
          <g stroke="#FFF8F3" strokeWidth="1.9" strokeLinecap="round">
            <line x1="14" y1="5.8" x2="14" y2="22.2" />
            <line x1="5.8" y1="14" x2="22.2" y2="14" />
            <line x1="8.2" y1="8.2" x2="19.8" y2="19.8" />
            <line x1="19.8" y1="8.2" x2="8.2" y2="19.8" />
            <line x1="10.8" y1="6.4" x2="17.2" y2="21.6" />
            <line x1="6.4" y1="10.8" x2="21.6" y2="17.2" />
          </g>
        </>
      )}

      {brand === "codex" && (
        <>
          <rect width="28" height="28" rx="7" fill="#10A37F" />
          <circle cx="14" cy="14" r="6.8" stroke="#FFFFFF" strokeWidth="1.9" />
          <polygon
            points="14,7.5 19.6,10.8 19.6,17.2 14,20.5 8.4,17.2 8.4,10.8"
            stroke="#FFFFFF"
            strokeWidth="1.5"
            fill="none"
          />
          <circle cx="14" cy="14" r="2.1" fill="#FFFFFF" />
        </>
      )}

      {brand === "trae" && (
        <>
          <rect width="28" height="28" rx="7" fill="#0EA5E9" />
          <path
            d="M7.5 9.2H20.5M14 9.2V20.5M17.8 13.5L20.5 16.2L17.8 18.8"
            stroke="#FFFFFF"
            strokeWidth="2.2"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </>
      )}

      {brand === "qoder" && (
        <>
          <rect width="28" height="28" rx="7" fill="#4F46E5" />
          <circle cx="13.5" cy="13.5" r="6.2" stroke="#FFFFFF" strokeWidth="2.3" />
          <path d="M16.8 16.8L21 21" stroke="#A5B4FC" strokeWidth="2.5" strokeLinecap="round" />
        </>
      )}

      {(brand === "glm" || brand === "zcode") && (
        <>
          <rect width="28" height="28" rx="7" fill="#2563EB" />
          <path
            d="M8.5 9H19.5L8.5 19H19.5"
            stroke="#FFFFFF"
            strokeWidth="2.5"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </>
      )}

      {brand === "kimi" && (
        <>
          <rect width="28" height="28" rx="7" fill="#141518" />
          <path
            d="M9.5 7.8V20.2M9.5 14.3L17.6 8.2M12.6 12.1L18.2 20.2"
            stroke="#FFFFFF"
            strokeWidth="2.3"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          <circle cx="20.4" cy="8.2" r="2" fill="#38BDF8" />
        </>
      )}

      {brand === "minimax" && (
        <>
          <rect width="28" height="28" rx="7" fill="#F43F5E" />
          <path
            d="M6.8 18.8V9.5L11.6 15.6L14 11.2L16.4 15.6L21.2 9.5V18.8"
            stroke="#FFFFFF"
            strokeWidth="2.1"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </>
      )}

      {brand === "codebuddy" && (
        <>
          <rect width="28" height="28" rx="7" fill="#0D9488" />
          <path
            d="M11 9.5L6.8 14L11 18.5M17 9.5L21.2 14L17 18.5"
            stroke="#FFFFFF"
            strokeWidth="2.1"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          <circle cx="14" cy="14" r="1.9" fill="#99F6E4" />
        </>
      )}

      {brand === "cursor" && (
        <>
          <rect width="28" height="28" rx="7" fill="#18181B" />
          <path
            d="M8.2 7.5L20.8 13.4L14.8 15.3L12.7 21.1L8.2 7.5Z"
            fill="#FFFFFF"
          />
        </>
      )}

      {brand === "copilot" && (
        <>
          <rect width="28" height="28" rx="7" fill="#3730A3" />
          <rect x="6.5" y="10.5" width="15" height="7.5" rx="3.7" stroke="#FFFFFF" strokeWidth="2" />
          <circle cx="11.2" cy="14.2" r="1.5" fill="#A5B4FC" />
          <circle cx="16.8" cy="14.2" r="1.5" fill="#A5B4FC" />
        </>
      )}

      {brand === "gemini" && (
        <>
          <rect width="28" height="28" rx="7" fill="#1E293B" />
          <path
            d="M14 5.8C14.7 10.6 17.4 13.3 22.2 14C17.4 14.7 14.7 17.4 14 22.2C13.3 17.4 10.6 14.7 5.8 14C10.6 13.3 13.3 10.6 14 5.8Z"
            fill="#60A5FA"
          />
        </>
      )}

      {brand === "deepseek" && (
        <>
          <rect width="28" height="28" rx="7" fill="#1D4ED8" />
          <path
            d="M7 15.8C9.2 11 14.5 9.2 19.5 11.8C17.8 16.8 13.2 19.5 8.5 18.2M19.5 11.8L22 9.5"
            stroke="#FFFFFF"
            strokeWidth="2.1"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </>
      )}

      {brand === "siliconflow" && (
        <>
          <rect width="28" height="28" rx="7" fill="#7C3AED" />
          <path
            d="M18.5 9.5H11.5C9.8 9.5 9.8 13.8 14 14C18.2 14.2 18.2 18.5 16.5 18.5H9.5"
            stroke="#FFFFFF"
            strokeWidth="2.2"
            strokeLinecap="round"
          />
        </>
      )}

      {brand === "openrouter" && (
        <>
          <rect width="28" height="28" rx="7" fill="#334155" />
          <path
            d="M7 14H13L17.5 9.5H21M13 14L17.5 18.5H21"
            stroke="#FFFFFF"
            strokeWidth="2.1"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </>
      )}

      {brand === "relay" && (
        <>
          <rect width="28" height="28" rx="7" fill="#D97706" />
          <path
            d="M15.2 6.5L9.2 14.8H14L12.8 21.5L18.8 13.2H14L15.2 6.5Z"
            fill="#FFFFFF"
          />
        </>
      )}
    </svg>
  );
}
