import type { WatchDeviceInfo } from "../types";

interface WatchStatusPillProps {
  watch: WatchDeviceInfo;
  onClick?: () => void;
  compact?: boolean;
}

export function WatchStatusPill({
  watch,
  onClick,
  compact = false,
}: WatchStatusPillProps) {
  const dotColor =
    watch.state === "connected"
      ? "#30d158"
      : watch.state === "connecting"
        ? "#ff9f0a"
        : watch.state === "error"
          ? "#ff453a"
          : "#8e8e93";

  const label =
    watch.state === "connected"
      ? watch.driver === "mock"
        ? "T-Rex 2 · Mock"
        : watch.battery_percent !== null
          ? `T-Rex 2 · ${watch.battery_percent}%`
          : "T-Rex 2"
      : watch.state === "connecting"
        ? "连接中..."
        : watch.state === "error"
          ? "连接异常"
          : "手表未连";

  return (
    <button
      type="button"
      onClick={onClick}
      className={`fb-pressable fb-glass-pill inline-flex cursor-pointer items-center gap-1.5 rounded-full transition-colors ${
        compact ? "px-2.5 py-0.5 text-[11px]" : "px-3 py-1 text-[12px]"
      }`}
      style={{ color: "var(--fb-text-secondary)" }}
      title={watch.name}
    >
      <span
        className="h-2 w-2 rounded-full"
        style={{
          backgroundColor: dotColor,
          boxShadow:
            watch.state === "connected" ? `0 0 8px ${dotColor}` : "none",
        }}
      />
      <span className="font-medium">{label}</span>
    </button>
  );
}
