import React, { useId, useState } from "react";

interface OsIcon3DProps {
  icon: string;
  osId?: string;
  size?: number;
  active?: boolean;
}

type IconTheme = {
  glow: string;
  bgFrom: string;
  bgTo: string;
  ring: string;
};

function resolveTheme(kind: string): IconTheme {
  switch (kind) {
    case "windows":
      return {
        glow: "rgba(56, 189, 248, 0.48)",
        bgFrom: "#0E2D4F",
        bgTo: "#061529",
        ring: "rgba(125, 211, 252, 0.42)",
      };
    case "ubuntu":
      return {
        glow: "rgba(249, 115, 22, 0.48)",
        bgFrom: "#4B1C08",
        bgTo: "#1E0B04",
        ring: "rgba(253, 186, 116, 0.45)",
      };
    case "arch":
    case "cachyos":
    case "endeavouros":
      return {
        glow: "rgba(34, 211, 238, 0.48)",
        bgFrom: "#0A3646",
        bgTo: "#051922",
        ring: "rgba(103, 232, 249, 0.45)",
      };
    case "manjaro":
      return {
        glow: "rgba(52, 211, 153, 0.48)",
        bgFrom: "#083A2C",
        bgTo: "#041A14",
        ring: "rgba(110, 231, 183, 0.45)",
      };
    case "fedora":
    case "nobara":
    case "bazzite":
      return {
        glow: "rgba(96, 165, 250, 0.48)",
        bgFrom: "#122B5C",
        bgTo: "#08142E",
        ring: "rgba(147, 197, 253, 0.45)",
      };
    case "debian":
      return {
        glow: "rgba(244, 63, 94, 0.48)",
        bgFrom: "#461022",
        bgTo: "#1D060E",
        ring: "rgba(253, 164, 175, 0.45)",
      };
    case "opensuse":
      return {
        glow: "rgba(74, 222, 128, 0.48)",
        bgFrom: "#0F3A22",
        bgTo: "#06190E",
        ring: "rgba(134, 239, 172, 0.45)",
      };
    case "nixos":
      return {
        glow: "rgba(129, 140, 248, 0.48)",
        bgFrom: "#1E2356",
        bgTo: "#0D0F29",
        ring: "rgba(165, 180, 252, 0.45)",
      };
    case "ryoku":
      return {
        glow: "rgba(20, 184, 166, 0.52)",
        bgFrom: "#0C3B3E",
        bgTo: "#05191C",
        ring: "rgba(94, 234, 212, 0.5)",
      };
    default:
      return {
        glow: "rgba(148, 163, 184, 0.38)",
        bgFrom: "#243044",
        bgTo: "#101726",
        ring: "rgba(203, 213, 225, 0.35)",
      };
  }
}

export const OsIcon3D: React.FC<OsIcon3DProps> = ({
  icon,
  osId = "",
  size = 84,
  active = false,
}) => {
  const uid = useId().replace(/:/g, "");
  const [tilt, setTilt] = useState<{ rx: number; ry: number } | null>(null);

  const normalized = (osId || icon || "linux").toLowerCase();
  const kind = normalized.includes("win")
    ? "windows"
    : normalized.includes("ubuntu") || normalized.includes("pop") || normalized.includes("mint")
    ? "ubuntu"
    : normalized.includes("ryoku")
    ? "ryoku"
    : normalized.includes("cachy")
    ? "cachyos"
    : normalized.includes("manjaro")
    ? "manjaro"
    : normalized.includes("arch") || normalized.includes("endeavour")
    ? "arch"
    : normalized.includes("fedora") || normalized.includes("nobara") || normalized.includes("bazzite")
    ? "fedora"
    : normalized.includes("debian") || normalized.includes("kali")
    ? "debian"
    : normalized.includes("suse")
    ? "opensuse"
    : normalized.includes("nix")
    ? "nixos"
    : icon.toLowerCase();

  const theme = resolveTheme(kind);
  const cornerRadius = Math.max(8, Math.round(size * 0.24));

  const handleMouseMove = (e: React.MouseEvent<HTMLDivElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const x = (e.clientX - rect.left) / rect.width - 0.5;
    const y = (e.clientY - rect.top) / rect.height - 0.5;
    setTilt({ rx: -y * 24, ry: x * 24 });
  };

  return (
    <div
      className="icon-3d-stage relative inline-flex shrink-0 items-center justify-center select-none"
      style={{ width: size, height: size }}
      onMouseMove={handleMouseMove}
      onMouseLeave={() => setTilt(null)}
    >
      {/* Ambient Apple-style Squircle Back-Glow */}
      <div
        className="icon-3d-glow pointer-events-none absolute inset-1 blur-xl"
        style={{
          borderRadius: cornerRadius,
          background: theme.glow,
          opacity: active ? 0.85 : 0.42,
        }}
      />

      {/* Big macOS Continuous Squircle Square Icon */}
      <div
        className="icon-3d-object relative flex h-full w-full items-center justify-center shadow-2xl"
        style={{
          borderRadius: cornerRadius,
          background: `linear-gradient(155deg, ${theme.bgFrom} 0%, ${theme.bgTo} 100%)`,
          border: `1px solid ${theme.ring}`,
          boxShadow: `0 16px 32px -10px rgba(0,0,0,0.8), inset 0 1.5px 0 rgba(255,255,255,0.28), inset 0 -6px 14px rgba(0,0,0,0.45)`,
          transform: tilt
            ? `rotateX(${tilt.rx}deg) rotateY(${tilt.ry}deg) scale(1.07)`
            : undefined,
        }}
      >
        <svg
          viewBox="0 0 64 64"
          className="h-[68%] w-[68%] drop-shadow-[0_6px_8px_rgba(0,0,0,0.6)]"
          aria-hidden="true"
        >
          <defs>
            <linearGradient id={`win-${uid}`} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="#BAE6FD" />
              <stop offset="50%" stopColor="#38BDF8" />
              <stop offset="100%" stopColor="#0284C7" />
            </linearGradient>
            <linearGradient id={`ubu-${uid}`} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="#FED7AA" />
              <stop offset="50%" stopColor="#F97316" />
              <stop offset="100%" stopColor="#C2410C" />
            </linearGradient>
            <linearGradient id={`arch-${uid}`} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="#A5F3FC" />
              <stop offset="55%" stopColor="#06B6D4" />
              <stop offset="100%" stopColor="#0E7490" />
            </linearGradient>
            <linearGradient id={`fed-${uid}`} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="#BFDBFE" />
              <stop offset="55%" stopColor="#3B82F6" />
              <stop offset="100%" stopColor="#1D4ED8" />
            </linearGradient>
            <linearGradient id={`deb-${uid}`} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="#FECDD3" />
              <stop offset="55%" stopColor="#F43F5E" />
              <stop offset="100%" stopColor="#9F1239" />
            </linearGradient>
            <linearGradient id={`suse-${uid}`} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="#BBF7D0" />
              <stop offset="55%" stopColor="#22C55E" />
              <stop offset="100%" stopColor="#15803D" />
            </linearGradient>
            <linearGradient id={`nix-${uid}`} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="#C7D2FE" />
              <stop offset="55%" stopColor="#6366F1" />
              <stop offset="100%" stopColor="#4338CA" />
            </linearGradient>
            <linearGradient id={`ryo-${uid}`} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="#99F6E4" />
              <stop offset="55%" stopColor="#14B8A6" />
              <stop offset="100%" stopColor="#0F766E" />
            </linearGradient>
            <linearGradient id={`lin-${uid}`} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="#FFFFFF" />
              <stop offset="60%" stopColor="#94A3B8" />
              <stop offset="100%" stopColor="#475569" />
            </linearGradient>
          </defs>

          {kind === "windows" && (
            <g transform="skewY(-4) translate(0, 2)">
              <g transform="translate(2, 3)" opacity="0.35">
                <rect x="10" y="10" width="20" height="20" rx="3" fill="#000" />
                <rect x="34" y="10" width="20" height="20" rx="3" fill="#000" />
                <rect x="10" y="34" width="20" height="20" rx="3" fill="#000" />
                <rect x="34" y="34" width="20" height="20" rx="3" fill="#000" />
              </g>
              <rect x="10" y="10" width="20" height="20" rx="3" fill={`url(#win-${uid})`} />
              <rect x="34" y="10" width="20" height="20" rx="3" fill={`url(#win-${uid})`} opacity="0.93" />
              <rect x="10" y="34" width="20" height="20" rx="3" fill={`url(#win-${uid})`} opacity="0.88" />
              <rect x="34" y="34" width="20" height="20" rx="3" fill={`url(#win-${uid})`} opacity="0.82" />
              <path d="M12 12 h16 M36 12 h16" stroke="rgba(255,255,255,0.6)" strokeWidth="1.3" strokeLinecap="round" />
            </g>
          )}

          {kind === "ubuntu" && (
            <g>
              <circle cx="32" cy="32" r="21" fill="none" stroke={`url(#ubu-${uid})`} strokeWidth="6.5" strokeDasharray="34 10" strokeLinecap="round" />
              <circle cx="32" cy="11" r="5" fill="#FFEDD5" stroke="#EA580C" strokeWidth="2" />
              <circle cx="14" cy="43" r="5" fill="#FFEDD5" stroke="#EA580C" strokeWidth="2" />
              <circle cx="50" cy="43" r="5" fill="#FFEDD5" stroke="#EA580C" strokeWidth="2" />
            </g>
          )}

          {(kind === "arch" || kind === "cachyos" || kind === "manjaro") && (
            <g>
              <polygon points="32,7 9,55 32,42" fill={`url(#arch-${uid})`} />
              <polygon points="32,7 55,55 32,42" fill="#0891B2" opacity="0.85" />
              <polygon points="32,26 24,45 32,41 40,45" fill="#04161E" />
              <path d="M32 7 L9 55 M32 7 L55 55" stroke="rgba(255,255,255,0.55)" strokeWidth="1.2" fill="none" />
            </g>
          )}

          {kind === "fedora" && (
            <g>
              <rect x="10" y="10" width="44" height="44" rx="15" fill={`url(#fed-${uid})`} />
              <path
                d="M38 22 c-4 0-6 3-6 7 v13 c0 4-3 6-6 6 c-3 0-5-2-5-5 c0-3 2-5 5-5 h12"
                fill="none"
                stroke="#EFF6FF"
                strokeWidth="4.5"
                strokeLinecap="round"
              />
            </g>
          )}

          {kind === "debian" && (
            <g>
              <path
                d="M36 52 c-13 0-22-9-22-21 c0-11 9-19 20-19 c9 0 16 6 16 14 c0 7-5 12-12 12 c-5 0-9-4-9-8 c0-4 3-6 6-6 c2 0 4 1 4 3"
                fill="none"
                stroke={`url(#deb-${uid})`}
                strokeWidth="5"
                strokeLinecap="round"
              />
              <circle cx="35" cy="27" r="2.5" fill="#FFE4E6" />
            </g>
          )}

          {kind === "opensuse" && (
            <g>
              <circle cx="32" cy="32" r="20" fill="none" stroke={`url(#suse-${uid})`} strokeWidth="5" />
              <path d="M22 36 c4-10 17-12 22-4 c-4 6-11 8-17 4" fill={`url(#suse-${uid})`} />
              <circle cx="40" cy="28" r="2.5" fill="#DCFCE7" />
            </g>
          )}

          {kind === "nixos" && (
            <g>
              <polygon
                points="32,8 52,20 52,44 32,56 12,44 12,20"
                fill="none"
                stroke={`url(#nix-${uid})`}
                strokeWidth="4"
              />
              <path d="M23 22 L37 44 M32 33 L21 44 M41 22 L32 33" stroke="#C7D2FE" strokeWidth="3.5" strokeLinecap="round" />
            </g>
          )}

          {kind === "ryoku" && (
            <g>
              <polygon
                points="32,7 54,19 54,45 32,57 10,45 10,19"
                fill={`url(#ryo-${uid})`}
                opacity="0.22"
                stroke={`url(#ryo-${uid})`}
                strokeWidth="3.5"
              />
              <path
                d="M23 43 V21 h12 c5 0 8 3 8 7 c0 4-3 7-8 7 h-12 M34 35 l9 8"
                fill="none"
                stroke="#CCFBF1"
                strokeWidth="4.2"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </g>
          )}

          {![
            "windows",
            "ubuntu",
            "arch",
            "cachyos",
            "manjaro",
            "fedora",
            "debian",
            "opensuse",
            "nixos",
            "ryoku",
          ].includes(kind) && (
            <g>
              <polygon points="32,8 53,20 32,32 11,20" fill={`url(#lin-${uid})`} />
              <polygon points="11,20 32,32 32,54 11,42" fill="#475569" />
              <polygon points="53,20 32,32 32,54 53,42" fill="#1E293B" />
              <circle cx="32" cy="20" r="5" fill="#38BDF8" />
            </g>
          )}
        </svg>
      </div>
    </div>
  );
};
