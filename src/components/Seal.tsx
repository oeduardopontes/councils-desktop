import type { Accent } from "../lib/types";

const ACCENT_HEX: Record<Accent, string> = {
  cobalt: "#1f36d6",
  moss: "#47663f",
  clay: "#a24c2e",
  brass: "#7d5a1c",
  plum: "#6c3f6f",
  slate: "#4b5563",
};

function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return "?";
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return (parts[0][0] + parts[parts.length - 1][0]).toUpperCase();
}

export function Seal({
  name,
  accent,
  size = 48,
  className = "",
}: {
  name: string;
  accent: Accent;
  size?: number;
  className?: string;
}) {
  return (
    <span
      className={`seal ${className}`}
      style={{
        ["--seal" as string]: ACCENT_HEX[accent] ?? ACCENT_HEX.cobalt,
        width: size,
        height: size,
        fontSize: Math.max(12, Math.round(size * 0.36)),
      }}
      aria-hidden="true"
    >
      {initials(name)}
    </span>
  );
}

export function CouncilMark({ size = 22, className = "" }: { size?: number; className?: string }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true" className={className}>
      <circle cx="12" cy="12" r="9" stroke="currentColor" strokeWidth="1.3" />
      <circle cx="12" cy="3.4" r="1.7" fill="var(--color-cobalt)" />
      <circle cx="19.4" cy="16.2" r="1.7" fill="currentColor" />
      <circle cx="4.6" cy="16.2" r="1.7" fill="currentColor" />
      <circle cx="12" cy="12" r="0.9" fill="currentColor" />
    </svg>
  );
}
