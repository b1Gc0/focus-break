import { Check, Eye, ImagePlus, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { api } from "../../shared/api";
import { AppleSwitch } from "../../shared/components/AppleSwitch";
import type { AppSettings, AppSnapshot } from "../../shared/types";

interface SettingsViewProps {
  snapshot: AppSnapshot;
  onSnapshot: (snap: AppSnapshot) => void;
}

const MAX_FILE_BYTES = 15 * 1024 * 1024;
const ALLOWED_MIME = new Set(["image/png", "image/jpeg", "image/jpg", "image/webp"]);

function fileToBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("读取图片文件失败"));
    reader.onload = () => {
      const res = typeof reader.result === "string" ? reader.result : "";
      const comma = res.indexOf(",");
      resolve(comma >= 0 ? res.slice(comma + 1) : res);
    };
    reader.readAsDataURL(file);
  });
}

export function SettingsView({ snapshot, onSnapshot }: SettingsViewProps) {
  const { settings, timer, break_backgrounds } = snapshot;
  const activePreset =
    timer.presets.find((p) => p.id === timer.active_preset_id) ??
    timer.presets[0];

  const fileInputRef = useRef<HTMLInputElement>(null);
  const [thumbCache, setThumbCache] = useState<Record<string, string>>({});
  const [uploading, setUploading] = useState(false);
  const [uploadError, setUploadError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    for (const bg of break_backgrounds) {
      if (thumbCache[bg.id]) continue;
      void api
        .breakBgReadDataUrl(bg.id)
        .then((url) => {
          if (!cancelled && url) {
            setThumbCache((prev) => ({ ...prev, [bg.id]: url }));
          }
        })
        .catch(() => {});
    }
    return () => {
      cancelled = true;
    };
  }, [break_backgrounds, thumbCache]);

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

  const handleUploadFiles = async (files: FileList | null) => {
    if (!files || files.length === 0) return;
    setUploadError(null);
    setUploading(true);
    try {
      for (const file of Array.from(files)) {
        const mime = file.type.toLowerCase();
        if (!ALLOWED_MIME.has(mime)) {
          setUploadError(`${file.name}: 仅支持 PNG / JPG / WebP`);
          continue;
        }
        if (file.size > MAX_FILE_BYTES) {
          setUploadError(`${file.name}: 超过 15 MB 限制`);
          continue;
        }
        const b64 = await fileToBase64(file);
        const nextSnap = await api.breakBgUpload(file.name, mime, b64);
        onSnapshot(nextSnap);
      }
    } catch (err) {
      setUploadError(err instanceof Error ? err.message : String(err));
    } finally {
      setUploading(false);
      if (fileInputRef.current) {
        fileInputRef.current.value = "";
      }
    }
  };

  const selectedCount = break_backgrounds.filter((b) => b.selected).length;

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

      {/* Fullscreen Break Reminder & Background Gallery */}
      <div className="fb-card rounded-2xl p-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <span className="text-[13.5px] font-semibold">全屏休息提醒</span>
            <button
              type="button"
              onClick={() => void api.breakOverlayPreview()}
              className="fb-pressable fb-glass-pill inline-flex cursor-pointer items-center gap-1 rounded-full px-2.5 py-0.5 text-[11.5px] font-medium"
              style={{ color: "var(--fb-accent-focus)" }}
            >
              <Eye size={11} />
              <span>预览全屏</span>
            </button>
          </div>
          <AppleSwitch
            checked={settings.fullscreen_break_reminder}
            onChange={(val) => patch({ fullscreen_break_reminder: val })}
            ariaLabel="全屏休息提醒"
          />
        </div>

        <div
          className="mt-3 flex items-center justify-between border-t pt-3"
          style={{ borderColor: "var(--fb-border)" }}
        >
          <div className="flex items-center gap-2">
            <input
              ref={fileInputRef}
              type="file"
              accept="image/png,image/jpeg,image/webp"
              multiple
              className="hidden"
              onChange={(e) => void handleUploadFiles(e.target.files)}
            />
            <button
              type="button"
              disabled={uploading}
              onClick={() => fileInputRef.current?.click()}
              className="fb-pressable inline-flex cursor-pointer items-center gap-1.5 rounded-full px-3 py-1 text-[12px] font-medium text-white shadow-2xs disabled:opacity-60"
              style={{ backgroundColor: "var(--fb-accent-focus)" }}
            >
              <ImagePlus size={12} />
              <span>{uploading ? "上传中..." : "上传图片"}</span>
            </button>
            <span
              className="fb-tabular text-[11.5px]"
              style={{ color: "var(--fb-text-secondary)" }}
            >
              已选 {selectedCount} / {break_backgrounds.length} 张（顺序轮播）
            </span>
          </div>
        </div>

        {uploadError && (
          <p className="mt-2 text-[11.5px] text-[#ff3b30]">{uploadError}</p>
        )}

        {break_backgrounds.length === 0 ? (
          <div
            className="mt-3 rounded-xl px-3 py-2.5 text-center text-[11.5px]"
            style={{
              background: "rgba(15, 23, 42, 0.035)",
              color: "var(--fb-text-tertiary)",
            }}
          >
            未选定图片时将使用浅色液态玻璃渐变背景
          </div>
        ) : (
          <div className="mt-3 grid grid-cols-3 gap-2">
            {break_backgrounds.map((bg) => {
              const src = thumbCache[bg.id];
              return (
                <div
                  key={bg.id}
                  onClick={async () =>
                    onSnapshot(await api.breakBgToggle(bg.id, !bg.selected))
                  }
                  className="group relative aspect-[16/10] cursor-pointer overflow-hidden rounded-xl transition-transform duration-150 active:scale-[0.98]"
                  style={{
                    background: "rgba(15, 23, 42, 0.06)",
                    border: bg.selected
                      ? "2px solid #007aff"
                      : "1px solid rgba(15, 23, 42, 0.1)",
                  }}
                  title={bg.name}
                >
                  {src && (
                    <img
                      src={src}
                      alt={bg.name}
                      className={`h-full w-full object-cover transition-opacity ${
                        bg.selected ? "opacity-100" : "opacity-60"
                      }`}
                    />
                  )}

                  {/* Selected Indicator */}
                  <span
                    className="absolute left-1.5 top-1.5 flex h-5 w-5 items-center justify-center rounded-full shadow-xs transition-colors"
                    style={{
                      backgroundColor: bg.selected
                        ? "#007aff"
                        : "rgba(255, 255, 255, 0.85)",
                      color: bg.selected ? "#ffffff" : "transparent",
                      border: bg.selected
                        ? "1px solid rgba(255,255,255,0.6)"
                        : "1px solid rgba(15,23,42,0.2)",
                    }}
                  >
                    <Check size={11} strokeWidth={3} />
                  </span>

                  {/* Delete Button */}
                  <button
                    type="button"
                    onClick={async (e) => {
                      e.stopPropagation();
                      onSnapshot(await api.breakBgDelete(bg.id));
                    }}
                    className="fb-pressable absolute right-1.5 top-1.5 flex h-5 w-5 cursor-pointer items-center justify-center rounded-full bg-black/55 text-white opacity-0 transition-opacity group-hover:opacity-100"
                    title="删除图片"
                  >
                    <Trash2 size={10} />
                  </button>

                  <div className="pointer-events-none absolute inset-x-0 bottom-0 truncate bg-gradient-to-t from-black/55 to-transparent px-2 py-1 text-[10px] text-white">
                    {bg.name}
                  </div>
                </div>
              );
            })}
          </div>
        )}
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
