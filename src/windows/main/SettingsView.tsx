import { api } from "../../shared/api";
import { AppleSwitch } from "../../shared/components/AppleSwitch";
import type { AppSettings, AppSnapshot } from "../../shared/types";

interface SettingsViewProps {
  snapshot: AppSnapshot;
  onSnapshot: (snap: AppSnapshot) => void;
}

export function SettingsView({ snapshot, onSnapshot }: SettingsViewProps) {
  const { settings, timer } = snapshot;
  const activePreset =
    timer.presets.find((p) => p.id === timer.active_preset_id) ??
    timer.presets[0];

  const patch = async (partial: Partial<AppSettings>) => {
    onSnapshot(await api.updateSettings({ ...settings, ...partial }));
  };

  const setDuration = async (
    field: "focus_minutes" | "short_break_minutes" | "long_break_minutes",
    nextVal: number,
  ) => {
    const clampedFocus =
      field === "focus_minutes"
        ? Math.max(1, Math.min(180, Math.round(nextVal) || 1))
        : activePreset.focus_minutes;
    const clampedShort =
      field === "short_break_minutes"
        ? Math.max(1, Math.min(60, Math.round(nextVal) || 1))
        : activePreset.short_break_minutes;
    const clampedLong =
      field === "long_break_minutes"
        ? Math.max(1, Math.min(90, Math.round(nextVal) || 1))
        : activePreset.long_break_minutes;
    onSnapshot(
      await api.timerSetCustomDurations(clampedFocus, clampedShort, clampedLong),
    );
  };

  return (
    <div className="flex h-full flex-col gap-3.5 overflow-y-auto px-6 pb-5 pt-1">
      {/* Default Durations */}
      <div className="fb-card rounded-2xl p-4">
        <div className="mb-2.5 flex items-center justify-between">
          <span className="text-[13.5px] font-semibold">默认时长（分钟）</span>
          <span
            className="text-[11.5px]"
            style={{ color: "var(--fb-text-tertiary)" }}
          >
            当前预设：{activePreset.name}
          </span>
        </div>

        <div className="grid grid-cols-3 gap-2.5">
          {(
            [
              ["focus_minutes", "专注", activePreset.focus_minutes, 180],
              [
                "short_break_minutes",
                "短休",
                activePreset.short_break_minutes,
                60,
              ],
              [
                "long_break_minutes",
                "长休",
                activePreset.long_break_minutes,
                90,
              ],
            ] as const
          ).map(([key, label, val, maxVal]) => (
            <div
              key={key}
              className="fb-glass-pill flex items-center justify-between rounded-xl px-2.5 py-2"
            >
              <span
                className="text-[12px] font-medium"
                style={{ color: "var(--fb-text-secondary)" }}
              >
                {label}
              </span>
              <div className="flex items-center gap-1">
                <button
                  type="button"
                  onClick={() => void setDuration(key, val - 1)}
                  className="fb-pressable h-5 w-5 cursor-pointer rounded-md bg-white/90 text-[12px] font-semibold shadow-2xs"
                >
                  −
                </button>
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
                <button
                  type="button"
                  onClick={() => void setDuration(key, val + 1)}
                  className="fb-pressable h-5 w-5 cursor-pointer rounded-md bg-white/90 text-[12px] font-semibold shadow-2xs"
                >
                  +
                </button>
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* Timer & Alerts */}
      <div
        className="fb-card divide-y rounded-2xl"
        style={{ borderColor: "var(--fb-border)" }}
      >
        {(
          [
            ["auto_start_breaks", "专注结束后自动开始休息"],
            ["auto_start_focus", "休息结束后自动开始专注"],
            ["desktop_notifications", "Windows 系统通知"],
            ["watch_notifications", "联动手表提醒"],
            ["sound_enabled", "阶段完成提示音"],
          ] as const
        ).map(([key, title]) => (
          <div
            key={key}
            className="flex items-center justify-between px-4 py-3"
            style={{ borderColor: "var(--fb-border)" }}
          >
            <span className="text-[13.5px] font-medium">{title}</span>
            <AppleSwitch
              checked={settings[key]}
              onChange={(val) => patch({ [key]: val })}
              ariaLabel={title}
            />
          </div>
        ))}
      </div>

      {/* Mock Simulation */}
      <div
        className="fb-card divide-y rounded-2xl"
        style={{ borderColor: "var(--fb-border)" }}
      >
        <div
          className="flex items-center justify-between px-4 py-3"
          style={{ borderColor: "var(--fb-border)" }}
        >
          <span className="text-[13.5px] font-medium">模拟 BLE 传输延迟</span>
          <div className="flex items-center gap-2.5">
            <input
              type="range"
              min={80}
              max={1200}
              step={40}
              value={settings.mock_latency_ms}
              onChange={(e) =>
                patch({ mock_latency_ms: Number(e.target.value) })
              }
              className="w-24 accent-[#007aff]"
            />
            <span className="fb-tabular w-12 text-right text-[12px] font-medium">
              {settings.mock_latency_ms} ms
            </span>
          </div>
        </div>

        <div
          className="flex items-center justify-between px-4 py-3"
          style={{ borderColor: "var(--fb-border)" }}
        >
          <span className="text-[13.5px] font-medium">
            模拟手表连接 / 发送失败
          </span>
          <AppleSwitch
            checked={settings.mock_simulate_failure}
            onChange={(val) => patch({ mock_simulate_failure: val })}
            ariaLabel="模拟手表连接或发送失败"
          />
        </div>
      </div>
    </div>
  );
}
