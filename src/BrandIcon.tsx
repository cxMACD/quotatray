import { useEffect, useId, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export type BrandKey =
  | "antigravity"
  | "chatgpt"
  | "grok"
  | "muse"
  | "claude"
  | "codex"
  | "trae"
  | "qoder"
  | "zcode"
  | "glm"
  | "kimi"
  | "minimax"
  | "aliyun"
  | "volcengine"
  | "vercel"
  | "codebuddy"
  | "cursor"
  | "windsurf"
  | "copilot"
  | "gemini"
  | "deepseek"
  | "siliconflow"
  | "openrouter"
  | "relay";

export function resolveBrandKey(id: string, name: string): BrandKey {
  const s = `${id} ${name}`.toLowerCase();
  if (s.includes("antigravity") || s.includes("反重力")) return "antigravity";
  if (s.includes("chatgpt") || s.includes("dots")) return "chatgpt";
  if (s.includes("grok") || s.includes("xai")) return "grok";
  if (s.includes("muse")) return "muse";
  if (s.includes("claude")) return "claude";
  if (s.includes("codex") || s.includes("openai") || s.includes("chatgpt")) return "codex";
  if (s.includes("trae")) return "trae";
  if (s.includes("qoder")) return "qoder";
  if (s.includes("zcode")) return "zcode";
  if (s.includes("aliyun") || s.includes("阿里云") || s.includes("百炼") || s.includes("bailian")) return "aliyun";
  if (s.includes("volc") || s.includes("火山") || s.includes("方舟") || s.includes("ark")) return "volcengine";
  if (s.includes("vercel") || s.includes("v0")) return "vercel";
  if (s.includes("glm") || s.includes("智谱") || s.includes("bigmodel")) return "glm";
  if (s.includes("kimi") || s.includes("moonshot")) return "kimi";
  if (s.includes("minimax")) return "minimax";
  if (s.includes("codebuddy") || s.includes("workbuddy")) return "codebuddy";
  if (s.includes("windsurf") || s.includes("codeium")) return "windsurf";
  if (s.includes("cursor")) return "cursor";
  if (s.includes("copilot") || s.includes("github")) return "copilot";
  if (s.includes("gemini")) return "gemini";
  if (s.includes("deepseek")) return "deepseek";
  if (s.includes("silicon") || s.includes("硅基")) return "siliconflow";
  if (s.includes("openrouter")) return "openrouter";
  return "relay";
}

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
let cachedNativeIcons: Record<string, string> | null = null;
let fetchPromise: Promise<Record<string, string>> | null = null;
const subscribers = new Set<(icons: Record<string, string>) => void>();

function ensureNativeIcons() {
  if (!inTauri || cachedNativeIcons || fetchPromise) return;
  fetchPromise = invoke<Record<string, string>>("get_local_app_icons")
    .then((map) => {
      cachedNativeIcons = map ?? {};
      for (const fn of subscribers) fn(cachedNativeIcons);
      return cachedNativeIcons;
    })
    .catch(() => {
      cachedNativeIcons = {};
      return {};
    });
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
  const uid = useId().replace(/:/g, "");
  const [nativeMap, setNativeMap] = useState<Record<string, string> | null>(cachedNativeIcons);
  const [imgFailed, setImgFailed] = useState(false);

  useEffect(() => {
    if (!inTauri) return;
    if (cachedNativeIcons) {
      setNativeMap(cachedNativeIcons);
      return;
    }
    const listener = (m: Record<string, string>) => setNativeMap(m);
    subscribers.add(listener);
    ensureNativeIcons();
    return () => {
      subscribers.delete(listener);
    };
  }, []);

  const nativeSrc = !imgFailed ? nativeMap?.[brand] : undefined;
  if (nativeSrc) {
    return (
      <img
        src={nativeSrc}
        alt=""
        width={size}
        height={size}
        aria-hidden="true"
        className={`brand-badge brand-native brand-${brand}`}
        style={{
          width: size,
          height: size,
          borderRadius: Math.round(size * 0.24),
          objectFit: "contain",
          flexShrink: 0,
          display: "block",
        }}
        onError={() => setImgFailed(true)}
      />
    );
  }

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 28 28"
      fill="none"
      aria-hidden="true"
      className={`brand-badge brand-${brand}`}
      style={{ flexShrink: 0 }}
    >
      {/* 1. Google Antigravity — Iconic 4-color rainbow curved boomerang arch on dark obsidian */}
      {brand === "antigravity" && (
        <>
          <defs>
            <linearGradient id={`ag-${uid}`} x1="14" y1="5.5" x2="14" y2="22.5" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#EA4335" />
              <stop offset="24%" stopColor="#FBBC04" />
              <stop offset="50%" stopColor="#34A853" />
              <stop offset="82%" stopColor="#4285F4" />
              <stop offset="100%" stopColor="#2563EB" />
            </linearGradient>
          </defs>
          <rect width="28" height="28" rx="7" fill="#151821" />
          <rect x="0.5" y="0.5" width="27" height="27" rx="6.5" stroke="rgba(255,255,255,0.12)" />
          <path
            d="M14 5.6C11.4 5.6 9.3 11.2 6.6 19.6C6.2 20.8 7.4 21.8 8.5 21.1C10.5 19.8 11.9 16.5 14 16.5C16.1 16.5 17.5 19.8 19.5 21.1C20.6 21.8 21.8 20.8 21.4 19.6C18.7 11.2 16.6 5.6 14 5.6Z"
            fill={`url(#ag-${uid})`}
          />
        </>
      )}

      {/* 2. ChatGPT Web & OpenAI Dots — Obsidian squircle with OpenAI blossom + glowing emerald Dots agent beacon */}
      {brand === "chatgpt" && (
        <>
          <rect width="28" height="28" rx="7" fill="#12141A" />
          <rect x="0.5" y="0.5" width="27" height="27" rx="6.5" stroke="rgba(255,255,255,0.16)" />
          <g stroke="#FFFFFF" strokeWidth="1.55" strokeLinecap="round" strokeLinejoin="round" fill="none">
            <rect x="11" y="6.2" width="6" height="9.6" rx="3" />
            <rect x="11" y="6.2" width="6" height="9.6" rx="3" transform="rotate(60 14 14)" />
            <rect x="11" y="6.2" width="6" height="9.6" rx="3" transform="rotate(120 14 14)" />
            <rect x="11" y="6.2" width="6" height="9.6" rx="3" transform="rotate(180 14 14)" />
            <rect x="11" y="6.2" width="6" height="9.6" rx="3" transform="rotate(240 14 14)" />
            <rect x="11" y="6.2" width="6" height="9.6" rx="3" transform="rotate(300 14 14)" />
          </g>
          <circle cx="21.5" cy="6.8" r="2.6" fill="#10B981" stroke="#12141A" strokeWidth="1.1" />
        </>
      )}

      {/* 3. xAI Grok / Grok Bot — Pitch-black squircle with Grok eclipse ring & sharp diagonal slash */}
      {brand === "grok" && (
        <>
          <rect width="28" height="28" rx="7" fill="#0A0B0E" />
          <rect x="0.5" y="0.5" width="27" height="27" rx="6.5" stroke="rgba(255,255,255,0.18)" />
          <circle cx="13.8" cy="14.2" r="6.1" stroke="#FFFFFF" strokeWidth="2.15" />
          <path d="M7.2 21.2L21.2 6.8" stroke="#FFFFFF" strokeWidth="2.35" strokeLinecap="round" />
        </>
      )}

      {/* 4. Meta Muse — Electric Meta-blue to violet gradient squircle with continuous Muse infinity ribbon & spark */}
      {brand === "muse" && (
        <>
          <defs>
            <linearGradient id={`muse-${uid}`} x1="0" y1="0" x2="28" y2="28" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#0064E0" />
              <stop offset="55%" stopColor="#4F46E5" />
              <stop offset="100%" stopColor="#9333EA" />
            </linearGradient>
          </defs>
          <rect width="28" height="28" rx="7" fill={`url(#muse-${uid})`} />
          <path
            d="M9.4 17.6C7.1 17.6 5.6 16 5.6 14C5.6 11.9 7.2 10.4 9.3 10.4C11.5 10.4 12.8 12.2 14 14C15.2 15.8 16.5 17.6 18.7 17.6C20.8 17.6 22.4 16.1 22.4 14C22.4 12 20.9 10.4 18.6 10.4C16.5 10.4 15.2 12.2 14 14C12.8 15.8 11.5 17.6 9.4 17.6Z"
            stroke="#FFFFFF"
            strokeWidth="2.25"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          <circle cx="21.2" cy="7.2" r="1.6" fill="#E9D5FF" />
        </>
      )}

      {/* 5. Anthropic Claude — Terracotta squircle with 12-ray organic starburst */}
      {brand === "claude" && (
        <>
          <rect width="28" height="28" rx="7" fill="#D97757" />
          <g stroke="#FFF7F2" strokeWidth="2.05" strokeLinecap="round">
            <line x1="14" y1="5.5" x2="14" y2="22.5" />
            <line x1="5.5" y1="14" x2="22.5" y2="14" />
            <line x1="7.8" y1="7.8" x2="20.2" y2="20.2" />
            <line x1="20.2" y1="7.8" x2="7.8" y2="20.2" />
            <line x1="10.6" y1="6.1" x2="17.4" y2="21.9" />
            <line x1="6.1" y1="10.6" x2="21.9" y2="17.4" />
          </g>
          <circle cx="14" cy="14" r="2.2" fill="#FFF7F2" />
        </>
      )}

      {/* 3. OpenAI Codex — Emerald squircle with 6-loop interlocking hexagonal knot */}
      {brand === "codex" && (
        <>
          <rect width="28" height="28" rx="7" fill="#10A37F" />
          <g stroke="#FFFFFF" strokeWidth="1.65" strokeLinecap="round" strokeLinejoin="round" fill="none">
            <rect x="10.8" y="5.8" width="6.4" height="10.2" rx="3.2" />
            <rect x="10.8" y="5.8" width="6.4" height="10.2" rx="3.2" transform="rotate(60 14 14)" />
            <rect x="10.8" y="5.8" width="6.4" height="10.2" rx="3.2" transform="rotate(120 14 14)" />
            <rect x="10.8" y="5.8" width="6.4" height="10.2" rx="3.2" transform="rotate(180 14 14)" />
            <rect x="10.8" y="5.8" width="6.4" height="10.2" rx="3.2" transform="rotate(240 14 14)" />
            <rect x="10.8" y="5.8" width="6.4" height="10.2" rx="3.2" transform="rotate(300 14 14)" />
          </g>
        </>
      )}

      {/* 4. ByteDance Trae / Trae CN — Crisp white squircle with black stepped pixel-visor & diamond eyes */}
      {brand === "trae" && (
        <>
          <rect width="28" height="28" rx="7" fill="#FFFFFF" />
          <rect x="0.5" y="0.5" width="27" height="27" rx="6.5" stroke="rgba(15,23,42,0.16)" />
          <path
            fillRule="evenodd"
            clipRule="evenodd"
            d="M5.5 8.2H22.5V19.8H8.4V17.4H5.5V8.2ZM8.3 10.9V17.1H19.7V10.9H8.3Z"
            fill="#111318"
          />
          <polygon points="11.6,12.2 13.3,13.9 11.6,15.6 9.9,13.9" fill="#111318" />
          <polygon points="16.5,12.2 18.2,13.9 16.5,15.6 14.8,13.9" fill="#111318" />
        </>
      )}

      {/* 5. Alibaba Qoder — Crisp white squircle with interlocking double Mobius Q-loop & corner notch */}
      {brand === "qoder" && (
        <>
          <rect width="28" height="28" rx="7" fill="#FFFFFF" />
          <rect x="0.5" y="0.5" width="27" height="27" rx="6.5" stroke="rgba(15,23,42,0.16)" />
          <path
            d="M11.6 6.4C7.7 6.4 5.2 9.4 5.2 13.4C5.2 16.6 7.1 19 10.4 20.5L13.8 21.8C16.6 22.8 18.8 22 20.1 20.8L22.2 21.6V14.2C22.2 9.7 18.8 6.4 14.2 6.4H11.6Z"
            stroke="#121316"
            strokeWidth="2.35"
            strokeLinejoin="round"
            fill="none"
          />
          <ellipse
            cx="14.3"
            cy="14.4"
            rx="3.4"
            ry="6.1"
            transform="rotate(24 14.3 14.4)"
            stroke="#121316"
            strokeWidth="2.25"
            fill="none"
          />
        </>
      )}

      {/* 6. Zhipu ZCode — Pitch-black squircle with bold white geometric parallelogram ribbon Z */}
      {brand === "zcode" && (
        <>
          <rect width="28" height="28" rx="7" fill="#0B0C10" />
          <rect x="0.5" y="0.5" width="27" height="27" rx="6.5" stroke="rgba(255,255,255,0.16)" />
          <polygon points="7.5,7.8 18.2,7.8 16.4,10.8 7.5,10.8" fill="#FFFFFF" />
          <polygon points="16.8,7.8 21.2,7.8 11.4,20.2 7.0,20.2" fill="#FFFFFF" />
          <polygon points="11.6,17.2 20.8,17.2 20.8,20.2 9.8,20.2" fill="#FFFFFF" />
        </>
      )}

      {/* 7. Zhipu GLM (BigModel / Z.ai) — Royal-blue gradient squircle with Z.ai geometric ribbon & spark */}
      {brand === "glm" && (
        <>
          <defs>
            <linearGradient id={`glm-${uid}`} x1="0" y1="0" x2="28" y2="28" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#3B82F6" />
              <stop offset="100%" stopColor="#1D4ED8" />
            </linearGradient>
          </defs>
          <rect width="28" height="28" rx="7" fill={`url(#glm-${uid})`} />
          <path
            d="M8.2 8.8H19.4L8.6 19.2H19.8"
            stroke="#FFFFFF"
            strokeWidth="2.65"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          <circle cx="20.6" cy="8.4" r="1.7" fill="#93C5FD" />
        </>
      )}

      {/* 8. Tencent WorkBuddy / CodeBuddy — Mint-emerald gradient squircle with tilted white cat-ear robot */}
      {brand === "codebuddy" && (
        <>
          <defs>
            <linearGradient id={`wb-${uid}`} x1="4" y1="3" x2="24" y2="25" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#1CE6B0" />
              <stop offset="100%" stopColor="#059669" />
            </linearGradient>
          </defs>
          <rect width="28" height="28" rx="7" fill={`url(#wb-${uid})`} />
          <g transform="rotate(-16 14.5 15)">
            <path
              d="M7.2 12.2L8.4 6.6L12.2 9.4H16.8L20.6 6.6L21.8 12.2C22.6 13.4 23 15 23 16.8C23 20.4 19.5 22.8 14.5 22.8C9.5 22.8 6 20.4 6 16.8C6 15 6.4 13.4 7.2 12.2Z"
              fill="#FFFFFF"
            />
            <rect x="8.8" y="12.2" width="11.4" height="7.4" rx="3.4" fill="#10B981" />
            <rect x="11.5" y="14.2" width="1.8" height="3.4" rx="0.9" fill="#FFFFFF" />
            <rect x="15.7" y="14.2" width="1.8" height="3.4" rx="0.9" fill="#FFFFFF" />
          </g>
        </>
      )}

      {/* 9. Kimi / Moonshot — Jet-black squircle with crisp white K & signature sky-blue dot */}
      {brand === "kimi" && (
        <>
          <rect width="28" height="28" rx="7" fill="#111216" />
          <rect x="0.5" y="0.5" width="27" height="27" rx="6.5" stroke="rgba(255,255,255,0.14)" />
          <path
            d="M9.2 7.8V20.2M9.2 14.4L17.2 8.2M12.5 12.2L18.2 20.2"
            stroke="#FFFFFF"
            strokeWidth="2.4"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          <circle cx="20.4" cy="8.2" r="2.1" fill="#38BDF8" />
        </>
      )}

      {/* 10. MiniMax — Coral-red gradient squircle with rounded multi-peak audio-wave M */}
      {brand === "minimax" && (
        <>
          <defs>
            <linearGradient id={`mm-${uid}`} x1="0" y1="0" x2="28" y2="28" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#FF4D6D" />
              <stop offset="100%" stopColor="#E11D48" />
            </linearGradient>
          </defs>
          <rect width="28" height="28" rx="7" fill={`url(#mm-${uid})`} />
          <path
            d="M6.4 16.5V12.2C6.4 10.5 8.8 10.5 8.8 12.2V17.6C8.8 19.2 11.4 19.2 11.4 17.6V10.2C11.4 8.5 14 8.5 14 10.2V18.2C14 19.8 16.6 19.8 16.6 18.2V10.2C16.6 8.5 19.2 8.5 19.2 10.2V16.8C19.2 18.4 21.6 18.4 21.6 16.8V13.2"
            stroke="#FFFFFF"
            strokeWidth="2.05"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </>
      )}

      {/* 11. Cursor — Obsidian squircle with 3D isometric shaded cube */}
      {brand === "cursor" && (
        <>
          <rect width="28" height="28" rx="7" fill="#121215" />
          <rect x="0.5" y="0.5" width="27" height="27" rx="6.5" stroke="rgba(255,255,255,0.15)" />
          <polygon points="14,5.6 21.4,9.8 14,14 6.6,9.8" fill="#FFFFFF" />
          <polygon points="6.6,9.8 14,14 14,22.4 6.6,18.2" fill="#A1A1AA" />
          <polygon points="14,14 21.4,9.8 21.4,18.2 14,22.4" fill="#52525B" />
          <polygon points="14,5.6 21.4,9.8 14,22.4" fill="#FFFFFF" fillOpacity="0.18" />
        </>
      )}

      {/* 12. GitHub Copilot — Dark slate squircle with pilot helmet dome & glowing goggles */}
      {brand === "copilot" && (
        <>
          <rect width="28" height="28" rx="7" fill="#1F2328" />
          <rect x="0.5" y="0.5" width="27" height="27" rx="6.5" stroke="rgba(255,255,255,0.14)" />
          <path
            d="M8.2 12.2C8.2 8.6 10.6 6.6 14 6.6C17.4 6.6 19.8 8.6 19.8 12.2"
            stroke="#E6EDF3"
            strokeWidth="1.9"
            strokeLinecap="round"
          />
          <rect x="6.2" y="11.6" width="15.6" height="8.2" rx="4.1" fill="#2D333B" stroke="#E6EDF3" strokeWidth="1.8" />
          <rect x="10.2" y="14.1" width="2.3" height="3.3" rx="1.15" fill="#58A6FF" />
          <rect x="15.5" y="14.1" width="2.3" height="3.3" rx="1.15" fill="#58A6FF" />
        </>
      )}

      {/* 13. Google Gemini — Deep navy squircle with blue-violet gradient 4-point concave sparkle */}
      {brand === "gemini" && (
        <>
          <defs>
            <linearGradient id={`gem-${uid}`} x1="5" y1="5" x2="23" y2="23" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#4E89FF" />
              <stop offset="55%" stopColor="#7C66FF" />
              <stop offset="100%" stopColor="#D96570" />
            </linearGradient>
          </defs>
          <rect width="28" height="28" rx="7" fill="#121726" />
          <rect x="0.5" y="0.5" width="27" height="27" rx="6.5" stroke="rgba(255,255,255,0.12)" />
          <path
            d="M14 5.2C14.6 10.4 17.6 13.4 22.8 14C17.6 14.6 14.6 17.6 14 22.8C13.4 17.6 10.4 14.6 5.2 14C10.4 13.4 13.4 10.4 14 5.2Z"
            fill={`url(#gem-${uid})`}
          />
        </>
      )}

      {/* 14. DeepSeek — Ocean-blue squircle with leaping whale silhouette */}
      {brand === "deepseek" && (
        <>
          <rect width="28" height="28" rx="7" fill="#2563EB" />
          <path
            d="M6.4 15.8C6.8 11.2 10.6 8.4 15.2 9.2C17.8 9.6 19.5 11.3 20.5 13.2L23.2 10.6C23.1 13.3 21.8 15.1 20.2 15.9C18.9 18.8 15.6 20.4 11.8 19.8C8.8 19.3 6.6 17.8 6.4 15.8Z"
            fill="#FFFFFF"
          />
          <circle cx="15.8" cy="12.6" r="1.15" fill="#2563EB" />
        </>
      )}

      {/* 15. SiliconFlow — Violet gradient squircle with dual Mobius S wave */}
      {brand === "siliconflow" && (
        <>
          <defs>
            <linearGradient id={`sf-${uid}`} x1="0" y1="0" x2="28" y2="28" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#8B5CF6" />
              <stop offset="100%" stopColor="#5B21B6" />
            </linearGradient>
          </defs>
          <rect width="28" height="28" rx="7" fill={`url(#sf-${uid})`} />
          <path
            d="M18.8 9.2H11.6C9.4 9.2 9.4 13.8 14 14C18.6 14.2 18.6 18.8 16.4 18.8H9.2"
            stroke="#FFFFFF"
            strokeWidth="2.4"
            strokeLinecap="round"
          />
        </>
      )}

      {/* 16. OpenRouter — Slate squircle with dual branching route arrows */}
      {brand === "openrouter" && (
        <>
          <rect width="28" height="28" rx="7" fill="#1E293B" />
          <path
            d="M6.5 14H12.4L16.8 9.4H21.2M18.8 7.2L21.2 9.4L18.8 11.6M12.4 14L16.8 18.6H21.2M18.8 16.4L21.2 18.6L18.8 20.8"
            stroke="#FFFFFF"
            strokeWidth="1.95"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </>
      )}

      {/* 17. Alibaba Cloud Bailian (阿里云百炼) — Official Alibaba orange squircle with interlocking cloud bracket loop */}
      {brand === "aliyun" && (
        <>
          <defs>
            <linearGradient id={`ali-${uid}`} x1="0" y1="0" x2="28" y2="28" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#FF7A18" />
              <stop offset="100%" stopColor="#FF5500" />
            </linearGradient>
          </defs>
          <rect width="28" height="28" rx="7" fill={`url(#ali-${uid})`} />
          <path
            d="M9.6 9.5H6.8C5.8 9.5 5.2 10.2 5.2 11.2V16.8C5.2 17.8 5.8 18.5 6.8 18.5H9.6M18.4 9.5H21.2C22.2 9.5 22.8 10.2 22.8 11.2V16.8C22.8 17.8 22.2 18.5 21.2 18.5H18.4M10.6 14H17.4"
            stroke="#FFFFFF"
            strokeWidth="2.15"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </>
      )}

      {/* 18. Volcengine Ark (火山方舟) — Deep tech-blue squircle with sharp geometric twin-peak volcano prism */}
      {brand === "volcengine" && (
        <>
          <defs>
            <linearGradient id={`vc-${uid}`} x1="2" y1="2" x2="26" y2="26" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#1664FF" />
              <stop offset="100%" stopColor="#0EA5E9" />
            </linearGradient>
          </defs>
          <rect width="28" height="28" rx="7" fill={`url(#vc-${uid})`} />
          <path d="M5.6 20.4L11.8 7.4L16.2 16.4L13.6 20.4H5.6Z" fill="#FFFFFF" />
          <path d="M14.8 20.4L18.4 12.2L22.6 20.4H14.8Z" fill="rgba(255,255,255,0.78)" />
        </>
      )}

      {/* 18b. Windsurf (Codeium) — Ocean teal-cyan squircle with flowing double wind-sail wave */}
      {brand === "windsurf" && (
        <>
          <defs>
            <linearGradient id={`ws-${uid}`} x1="0" y1="0" x2="28" y2="28" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#09B6A2" />
              <stop offset="100%" stopColor="#0284C7" />
            </linearGradient>
          </defs>
          <rect width="28" height="28" rx="7" fill={`url(#ws-${uid})`} />
          <path
            d="M6.2 17.8C9.2 17.8 10.6 10.2 14.4 10.2C17.2 10.2 18.0 15.2 21.8 15.2"
            stroke="#FFFFFF"
            strokeWidth="2.4"
            strokeLinecap="round"
          />
          <path
            d="M7.4 21.0C10.4 21.0 12.2 15.6 15.6 15.6C17.8 15.6 19.0 18.8 21.6 18.8"
            stroke="rgba(255,255,255,0.72)"
            strokeWidth="1.9"
            strokeLinecap="round"
          />
        </>
      )}

      {/* 19. Vercel — Pure obsidian squircle with crisp white Vercel triangle */}
      {brand === "vercel" && (
        <>
          <rect width="28" height="28" rx="7" fill="#0B0D12" />
          <path d="M14 7.2L21.8 20.4H6.2L14 7.2Z" fill="#FFFFFF" />
        </>
      )}

      {/* 20. API Relay / cc-switch — Amber gradient squircle with crisp gateway lightning bolt */}
      {brand === "relay" && (
        <>
          <defs>
            <linearGradient id={`rl-${uid}`} x1="0" y1="0" x2="28" y2="28" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#F59E0B" />
              <stop offset="100%" stopColor="#D97706" />
            </linearGradient>
          </defs>
          <rect width="28" height="28" rx="7" fill={`url(#rl-${uid})`} />
          <path
            d="M15.4 6.2L9.0 14.8H13.9L12.6 21.8L19.0 13.2H14.1L15.4 6.2Z"
            fill="#FFFFFF"
          />
        </>
      )}
    </svg>
  );
}
