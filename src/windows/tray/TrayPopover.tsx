import { ExternalLink, Pause, Play, RotateCcw, Send, SkipForward } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../../shared/api";
import { AnimatedClock } from "../../shared/components/AnimatedClock";
import { ProgressRing } from "../../shared/components/ProgressRing";
import { SegmentedControl } from "../../shared/components/SegmentedControl";
import { WatchStatusPill } from "../../shared/components/WatchStatusPill";
import { useSmoothProgress } from "../../shared/hooks/useSmoothProgress";
import { PHASE_META } from "../../shared/motion";
import type { AppSnapshot, Phase } from "../../shared/types";

interface TrayPopoverProps {
  snapshot: AppSnapshot;
  onSnapshot: (snap: AppSnapshot) => void;
}

const PHASE_OPTIONS: { value: Phase; label: string }[] = [
  { value: "focus", label: "专注" },
  { value: "short_break", label: "短休" },
  { value: "long_break", label: "长休" },
];

export function TrayPopover({ snapshot, onSnapshot }: TrayPopoverProps) {
  const { timer, watch } = snapshot;
  const meta = PHASE_META[timer.phase];
  const isRunning = timer.status === "running";
  const progress = useSmoothProgress(
    timer.remaining_seconds,
    timer.total_seconds,
    isRunning,
  );
  const [testingWatch, setTestingWatch] = useState(false);

  useEffect(() => {
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") {
        void api.hideTrayWindow();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const toggleRun = async () => {
    const next =
      timer.status === "running"
        ? await api.timerPause()
        : await api.timerStart();
    onSnapshot(next);
  };

  const handleWatchQuickTest = async () => {
    setTestingWatch(true);
    try {
      if (watch.state !== "connected") {
        onSnapshot(await api.watchConnect());
      }
      onSnapshot(
        await api.watchSendTest("FocusBreak", "托盘快捷测试：休息提醒"),
      );
    } finally {
      setTestingWatch(false);
    }
  };

  return (
    <div className="h-full w-full bg-transparent p-2">
      <div className="fb-glass-shell flex h-full w-full flex-col justify-between rounded-[18px] p-3">
        {/* Top Header */}
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-1.5">
            <div
              className="flex h-5 w-5 items-center justify-center rounded-md text-[10px] font-bold text-white shadow-2xs"
              style={{
                background: "linear-gradient(155deg, #2b8eff 0%, #2450e6 100%)",
              }}
            >
              F
            </div>
            <span className="text-[12px] font-semibold">FocusBreak</span>
          </div>

          <div className="flex items-center gap-1">
            <WatchStatusPill
              watch={watch}
              compact
              onClick={() => void api.openMainWindow()}
            />
            <button
              type="button"
              onClick={() => void api.openMainWindow()}
              className="fb-pressable fb-glass-pill flex h-6 w-6 cursor-pointer items-center justify-center rounded-full"
              style={{ color: "var(--fb-text-secondary)" }}
              title="打开主窗口"
            >
              <ExternalLink size={12} />
            </button>
          </div>
        </div>

        {/* Phase Segmented Control */}
        <div className="flex justify-center">
          <SegmentedControl
            layoutId="tray-phase-seg"
            options={PHASE_OPTIONS}
            value={timer.phase}
            onChange={async (p) => onSnapshot(await api.timerSelectPhase(p))}
            compact
          />
        </div>

        {/* Compact Ring Clock */}
        <div className="flex flex-col items-center">
          <ProgressRing
            size={134}
            strokeWidth={6}
            progress={progress}
            accentColor={meta.accent}
            trackColor={meta.ringTrack}
            smoothContinuous={isRunning}
          >
            <span
              className="mb-0.5 text-[10px] font-medium"
              style={{ color: meta.badgeText }}
            >
              {meta.label}
              {isRunning
                ? "中"
                : timer.status === "paused"
                  ? " · 暂停"
                  : ""}
            </span>
            <AnimatedClock
              seconds={timer.remaining_seconds}
              className="text-[32px] font-semibold"
            />
          </ProgressRing>
        </div>

        {/* Transport Controls */}
        <div className="flex items-center justify-center gap-2">
          <button
            type="button"
            onClick={async () => onSnapshot(await api.timerReset())}
            className="fb-pressable fb-glass-pill flex h-8 w-8 cursor-pointer items-center justify-center rounded-full"
            title="重置"
          >
            <RotateCcw size={13} style={{ color: "var(--fb-text-secondary)" }} />
          </button>

          <button
            type="button"
            onClick={toggleRun}
            className="fb-pressable flex h-8 min-w-[98px] cursor-pointer items-center justify-center gap-1.5 rounded-full px-3.5 text-[12.5px] font-semibold text-white shadow-[0_6px_16px_-4px_rgba(0,122,255,0.48),inset_0_1px_0_rgba(255,255,255,0.35)]"
            style={{ backgroundColor: meta.accent }}
          >
            {timer.status === "running" ? (
              <>
                <Pause size={13} fill="currentColor" />
                <span>暂停</span>
              </>
            ) : (
              <>
                <Play size={13} fill="currentColor" />
                <span>{timer.status === "paused" ? "继续" : "开始"}</span>
              </>
            )}
          </button>

          <button
            type="button"
            onClick={async () => onSnapshot(await api.timerSkip())}
            className="fb-pressable fb-glass-pill flex h-8 w-8 cursor-pointer items-center justify-center rounded-full"
            title="下一阶段"
          >
            <SkipForward
              size={13}
              style={{ color: "var(--fb-text-secondary)" }}
            />
          </button>
        </div>

        {/* Footer Quick Action */}
        <div
          className="flex items-center justify-between border-t pt-2 text-[11px]"
          style={{ borderColor: "var(--fb-border)" }}
        >
          <span
            className="fb-tabular"
            style={{ color: "var(--fb-text-secondary)" }}
          >
            今日 {timer.total_focus_sessions_today} 轮 ·{" "}
            {timer.total_focus_minutes_today} 分
          </span>

          <button
            type="button"
            disabled={testingWatch}
            onClick={handleWatchQuickTest}
            className="fb-pressable fb-glass-pill inline-flex cursor-pointer items-center gap-1 rounded-full px-2.5 py-0.5 font-medium disabled:opacity-50"
            style={{ color: "var(--fb-accent-focus)" }}
          >
            <Send size={10} />
            <span>{testingWatch ? "发送中" : "测试提醒"}</span>
          </button>
        </div>
      </div>
    </div>
  );
}
