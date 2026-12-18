import type { Phase } from "./types";

/** Critically damped Apple-style spring (no overshoot) for general UI transitions. */
export const SPRING_SETTLE = {
  type: "spring" as const,
  bounce: 0,
  duration: 0.36,
};

/** Snappy critically damped spring for segmented controls and toggles. */
export const SPRING_SNAPPY = {
  type: "spring" as const,
  bounce: 0,
  duration: 0.28,
};

export function formatClock(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds));
  const mins = Math.floor(safe / 60);
  const secs = safe % 60;
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}

export const PHASE_META: Record<
  Phase,
  {
    label: string;
    accent: string;
    ringTrack: string;
    badgeBg: string;
    badgeText: string;
  }
> = {
  focus: {
    label: "专注",
    accent: "var(--fb-accent-focus)",
    ringTrack: "var(--fb-track-focus)",
    badgeBg: "rgba(0, 122, 255, 0.12)",
    badgeText: "var(--fb-accent-focus)",
  },
  short_break: {
    label: "短休",
    accent: "var(--fb-accent-break)",
    ringTrack: "var(--fb-track-break)",
    badgeBg: "rgba(48, 209, 88, 0.14)",
    badgeText: "var(--fb-accent-break)",
  },
  long_break: {
    label: "长休",
    accent: "var(--fb-accent-long)",
    ringTrack: "var(--fb-track-long)",
    badgeBg: "rgba(191, 90, 242, 0.13)",
    badgeText: "var(--fb-accent-long)",
  },
};
