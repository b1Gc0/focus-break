import { Pause, Play, RotateCcw, SkipForward, SlidersHorizontal, X } from "lucide-react";
import { AnimatePresence, motion } from "framer-motion";
import { useEffect, useState } from "react";
import { api } from "../../shared/api";
import { AnimatedClock } from "../../shared/components/AnimatedClock";
import { ProgressRing } from "../../shared/components/ProgressRing";
import { SegmentedControl } from "../../shared/components/SegmentedControl";
import { useSmoothProgress } from "../../shared/hooks/useSmoothProgress";
import { PHASE_META, SPRING_SETTLE } from "../../shared/motion";
import type { AppSnapshot, Phase } from "../../shared/types";

interface FocusViewProps {
  snapshot: AppSnapshot;
  onSnapshot: (snap: AppSnapshot) => void;
}

const PHASE_OPTIONS: { value: Phase; label: string }[] = [
  { value: "focus", label: "专注" },
  { value: "short_break", label: "短休" },
  { value: "long_break", label: "长休" },
];

export function FocusView({ snapshot, onSnapshot }: FocusViewProps) {
  const { timer } = snapshot;
  const meta = PHASE_META[timer.phase];
  const isRunning = timer.status === "running";
  const progress = useSmoothProgress(
    timer.remaining_seconds,
    timer.total_seconds,
    isRunning,
  );
  const activePreset =
    timer.presets.find((p) => p.id === timer.active_preset_id) ??
    timer.presets[0];

  const [pickerOpen, setPickerOpen] = useState(false);

  useEffect(() => {
    if (!pickerOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setPickerOpen(false);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [pickerOpen]);

  const toggleRun = async () => {
    const next =
      timer.status === "running"
        ? await api.timerPause()
        : await api.timerStart();
    onSnapshot(next);
  };

  const setDuration = async (
    field: "focus_minutes" | "short_break_minutes" | "long_break_minutes",
    nextVal: number,
  ) => {
    const nextFocus =
      field === "focus_minutes"
        ? Math.max(1, Math.min(180, Math.round(nextVal) || 1))
        : activePreset.focus_minutes;
    const nextShort =
      field === "short_break_minutes"
        ? Math.max(1, Math.min(60, Math.round(nextVal) || 1))
        : activePreset.short_break_minutes;
    const nextLong =
      field === "long_break_minutes"
        ? Math.max(1, Math.min(90, Math.round(nextVal) || 1))
        : activePreset.long_break_minutes;
    onSnapshot(
      await api.timerSetCustomDurations(nextFocus, nextShort, nextLong),
    );
  };

  return (
    <div className="relative flex h-full flex-col items-center justify-between px-6 pb-8 pt-1">
      {/* Compact Phase Bar */}
      <div className="flex w-full items-center justify-center">
        <SegmentedControl
          layoutId="main-phase-seg"
          options={PHASE_OPTIONS}
          value={timer.phase}
          onChange={async (p) => onSnapshot(await api.timerSelectPhase(p))}
          compact
        />
      </div>

      {/* Central Tactile Liquid Glass Dial Button + Transport */}
      <div className="my-auto flex flex-col items-center gap-6">
        <button
          type="button"
          onClick={() => setPickerOpen(true)}
          className="fb-dial-button group relative cursor-pointer rounded-full p-2"
          title="点击调整专注节律与时长"
          aria-label="点击调整专注节律与时长"
        >
          <ProgressRing
            size={224}
            strokeWidth={9}
            progress={progress}
            accentColor={meta.accent}
            trackColor={meta.ringTrack}
            smoothContinuous={isRunning}
          >
            <span
              className="mb-1.5 rounded-full px-2.5 py-0.5 text-[10.5px] font-medium"
              style={{
                backgroundColor: meta.badgeBg,
                color: meta.badgeText,
              }}
            >
              {isRunning
                ? "进行中"
                : timer.status === "paused"
                  ? "已暂停"
                  : "准备就绪"}
            </span>

            <AnimatedClock
              seconds={timer.remaining_seconds}
              className="text-[48px] font-semibold"
            />

            <div className="mt-2 flex items-center gap-1.5">
              {Array.from({ length: activePreset.cycles_before_long_break }).map(
                (_, i) => {
                  const filled = i < timer.completed_focus_in_cycle;
                  return (
                    <span
                      key={i}
                      className="h-1.5 w-1.5 rounded-full transition-all duration-300"
                      style={{
                        backgroundColor: filled
                          ? meta.accent
                          : "rgba(15, 23, 42, 0.16)",
                        transform: filled ? "scale(1.15)" : "scale(1)",
                      }}
                    />
                  );
                },
              )}
              <span
                className="fb-tabular ml-1 text-[10.5px]"
                style={{ color: "var(--fb-text-tertiary)" }}
              >
                {timer.completed_focus_in_cycle + 1}/
                {activePreset.cycles_before_long_break}
              </span>
            </div>

            <span
              className="mt-2 inline-flex items-center gap-1 rounded-full bg-slate-900/[0.045] px-2.5 py-0.5 text-[10.5px] font-medium transition-colors group-hover:bg-slate-900/[0.08]"
              style={{ color: "var(--fb-text-secondary)" }}
            >
              <SlidersHorizontal size={10} />
              <span>
                {activePreset.name} {activePreset.focus_minutes}/
                {activePreset.short_break_minutes}
              </span>
            </span>
          </ProgressRing>
        </button>

        {/* Primary Transport Controls */}
        <div className="flex items-center gap-3.5">
          <button
            type="button"
            onClick={async () => onSnapshot(await api.timerReset())}
            className="fb-pressable fb-glass-pill flex h-10 w-10 cursor-pointer items-center justify-center rounded-full"
            title="重置"
          >
            <RotateCcw
              size={15}
              style={{ color: "var(--fb-text-secondary)" }}
            />
          </button>

          <button
            type="button"
            onClick={toggleRun}
            className="fb-pressable flex h-11 min-w-[136px] cursor-pointer items-center justify-center gap-2 rounded-full px-5 text-[13.5px] font-semibold text-white shadow-[0_8px_22px_-6px_rgba(0,122,255,0.52),inset_0_1px_0_rgba(255,255,255,0.35)]"
            style={{ backgroundColor: meta.accent }}
          >
            {timer.status === "running" ? (
              <>
                <Pause size={15} fill="currentColor" />
                <span>暂停</span>
              </>
            ) : (
              <>
                <Play size={15} fill="currentColor" />
                <span>{timer.status === "paused" ? "继续" : "开始"}</span>
              </>
            )}
          </button>

          <button
            type="button"
            onClick={async () => onSnapshot(await api.timerSkip())}
            className="fb-pressable fb-glass-pill flex h-10 w-10 cursor-pointer items-center justify-center rounded-full"
            title="下一阶段"
          >
            <SkipForward
              size={15}
              style={{ color: "var(--fb-text-secondary)" }}
            />
          </button>
        </div>
      </div>

      {/* Center-Anchored Liquid Glass Preset & Duration Popover */}
      <AnimatePresence>
        {pickerOpen && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.16 }}
            onClick={() => setPickerOpen(false)}
            className="absolute inset-0 z-30 flex items-center justify-center bg-slate-900/10 px-6 backdrop-blur-[3px]"
          >
            <motion.div
              initial={{ opacity: 0, scale: 0.94, y: 8 }}
              animate={{ opacity: 1, scale: 1, y: 0 }}
              exit={{ opacity: 0, scale: 0.95, y: 6 }}
              transition={SPRING_SETTLE}
              onClick={(e) => e.stopPropagation()}
              className="fb-card w-full max-w-[380px] rounded-[22px] p-4 shadow-[0_24px_48px_-14px_rgba(15,23,42,0.22)]"
            >
              <div className="mb-3 flex items-center justify-between">
                <h2 className="text-[14px] font-semibold">节律与时长</h2>
                <button
                  type="button"
                  onClick={() => setPickerOpen(false)}
                  className="fb-pressable fb-glass-pill flex h-6 w-6 cursor-pointer items-center justify-center rounded-full"
                >
                  <X size={12} style={{ color: "var(--fb-text-secondary)" }} />
                </button>
              </div>

              {/* Preset Options */}
              <div className="grid grid-cols-3 gap-2">
                {timer.presets.map((preset) => {
                  const selected = preset.id === timer.active_preset_id;
                  return (
                    <button
                      key={preset.id}
                      type="button"
                      onClick={async () =>
                        onSnapshot(await api.timerSelectPreset(preset.id))
                      }
                      className="fb-pressable cursor-pointer rounded-xl px-2.5 py-2 text-center transition-all"
                      style={{
                        background: selected
                          ? "rgba(255, 255, 255, 0.95)"
                          : "rgba(255, 255, 255, 0.45)",
                        border: selected
                          ? `1px solid ${meta.accent}`
                          : "1px solid rgba(15, 23, 42, 0.06)",
                        boxShadow: selected
                          ? "0 4px 12px -4px rgba(0, 122, 255, 0.25)"
                          : "none",
                      }}
                    >
                      <div className="text-[12px] font-semibold">
                        {preset.name}
                      </div>
                      <div
                        className="fb-tabular mt-0.5 text-[11px]"
                        style={{ color: "var(--fb-text-secondary)" }}
                      >
                        {preset.focus_minutes} / {preset.short_break_minutes} 分
                      </div>
                    </button>
                  );
                })}
              </div>

              {/* Custom Duration Steppers */}
              <div className="mt-3 flex flex-col gap-2">
                {(
                  [
                    ["focus_minutes", "专注时长", activePreset.focus_minutes, 180],
                    [
                      "short_break_minutes",
                      "短休时长",
                      activePreset.short_break_minutes,
                      60,
                    ],
                    [
                      "long_break_minutes",
                      "长休时长",
                      activePreset.long_break_minutes,
                      90,
                    ],
                  ] as const
                ).map(([key, label, val, maxVal]) => (
                  <div
                    key={key}
                    className="fb-glass-pill flex items-center justify-between rounded-xl px-3 py-2"
                  >
                    <span
                      className="text-[12.5px] font-medium"
                      style={{ color: "var(--fb-text-secondary)" }}
                    >
                      {label}
                    </span>
                    <div className="flex items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => void setDuration(key, val - 1)}
                        className="fb-pressable h-6 w-6 cursor-pointer rounded-lg bg-white/90 text-[13px] font-semibold shadow-2xs"
                      >
                        −
                      </button>
                      <div className="flex items-center gap-0.5">
                        <input
                          type="number"
                          min={1}
                          max={maxVal}
                          value={val}
                          onChange={(e) => {
                            const parsed = Number.parseInt(e.target.value, 10);
                            if (!Number.isNaN(parsed)) {
                              void setDuration(key, parsed);
                            }
                          }}
                          className="fb-tabular w-9 bg-transparent text-center text-[12.5px] font-semibold outline-none [appearance:textfield] [&::-webkit-inner-spin-button]:appearance-none [&::-webkit-outer-spin-button]:appearance-none"
                        />
                        <span
                          className="text-[11.5px]"
                          style={{ color: "var(--fb-text-secondary)" }}
                        >
                          分
                        </span>
                      </div>
                      <button
                        type="button"
                        onClick={() => void setDuration(key, val + 1)}
                        className="fb-pressable h-6 w-6 cursor-pointer rounded-lg bg-white/90 text-[13px] font-semibold shadow-2xs"
                      >
                        +
                      </button>
                    </div>
                  </div>
                ))}
              </div>

              <button
                type="button"
                onClick={() => setPickerOpen(false)}
                className="fb-pressable mt-3.5 w-full cursor-pointer rounded-full py-2 text-[13px] font-semibold text-white shadow-sm"
                style={{ backgroundColor: meta.accent }}
              >
                完成
              </button>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
