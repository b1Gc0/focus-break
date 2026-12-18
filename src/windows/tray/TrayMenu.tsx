import {
  AppWindow,
  Bell,
  Maximize2,
  Pause,
  Play,
  Power,
  SkipForward,
} from "lucide-react";
import { useEffect } from "react";
import { api } from "../../shared/api";
import { formatClock, PHASE_META } from "../../shared/motion";
import type { AppSnapshot } from "../../shared/types";

interface TrayMenuProps {
  snapshot: AppSnapshot;
  onSnapshot: (snap: AppSnapshot) => void;
}

export function TrayMenu({ snapshot, onSnapshot }: TrayMenuProps) {
  const { timer } = snapshot;
  const meta = PHASE_META[timer.phase];
  const isRunning = timer.status === "running";

  useEffect(() => {
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") {
        void api.hideTrayMenuWindow();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const runAction = async (fn: () => Promise<AppSnapshot | void>) => {
    const res = await fn();
    if (res) onSnapshot(res);
    await api.hideTrayMenuWindow();
  };

  return (
    <div className="h-full w-full bg-transparent p-2">
      <div className="fb-glass-shell flex h-full w-full flex-col justify-between rounded-[16px] p-1.5">
        {/* Compact Status Header */}
        <div
          className="flex items-center justify-between border-b px-2.5 py-1.5"
          style={{ borderColor: "var(--fb-border)" }}
        >
          <div className="flex items-center gap-1.5">
            <span
              className="h-2 w-2 rounded-full"
              style={{ backgroundColor: meta.accent }}
            />
            <span className="text-[11.5px] font-semibold">
              {meta.label}
              {isRunning ? "中" : timer.status === "paused" ? " · 暂停" : ""}
            </span>
          </div>
          <span
            className="fb-tabular text-[11.5px] font-semibold"
            style={{ color: "var(--fb-text-secondary)" }}
          >
            {formatClock(timer.remaining_seconds)}
          </span>
        </div>

        {/* Unified Liquid Glass Menu Items */}
        <div className="flex flex-col gap-0.5 py-1">
          <button
            type="button"
            onClick={() => void runAction(() => api.openMainWindow())}
            className="fb-pressable flex w-full cursor-pointer items-center gap-2.5 rounded-[10px] px-2.5 py-1.5 text-left text-[12.5px] font-medium transition-colors hover:bg-white/75"
          >
            <AppWindow size={14} style={{ color: "var(--fb-accent-focus)" }} />
            <span>打开主窗口</span>
          </button>

          <button
            type="button"
            onClick={() =>
              void runAction(() =>
                isRunning ? api.timerPause() : api.timerStart(),
              )
            }
            className="fb-pressable flex w-full cursor-pointer items-center gap-2.5 rounded-[10px] px-2.5 py-1.5 text-left text-[12.5px] font-medium transition-colors hover:bg-white/75"
          >
            {isRunning ? (
              <Pause size={14} style={{ color: meta.accent }} />
            ) : (
              <Play size={14} style={{ color: meta.accent }} />
            )}
            <span>
              {isRunning ? "暂停计时" : timer.status === "paused" ? "继续计时" : "开始专注"}
            </span>
          </button>

          <button
            type="button"
            onClick={() => void runAction(() => api.timerSkip())}
            className="fb-pressable flex w-full cursor-pointer items-center gap-2.5 rounded-[10px] px-2.5 py-1.5 text-left text-[12.5px] font-medium transition-colors hover:bg-white/75"
          >
            <SkipForward size={14} style={{ color: "var(--fb-text-secondary)" }} />
            <span>跳过当前阶段</span>
          </button>

          <button
            type="button"
            onClick={() => void runAction(() => api.breakOverlayPreview())}
            className="fb-pressable flex w-full cursor-pointer items-center gap-2.5 rounded-[10px] px-2.5 py-1.5 text-left text-[12.5px] font-medium transition-colors hover:bg-white/75"
          >
            <Maximize2 size={14} style={{ color: "var(--fb-text-secondary)" }} />
            <span>预览全屏休息</span>
          </button>

          <button
            type="button"
            onClick={() =>
              void runAction(() =>
                api.watchSendTest("FocusBreak", "来自系统托盘的测试提醒"),
              )
            }
            className="fb-pressable flex w-full cursor-pointer items-center gap-2.5 rounded-[10px] px-2.5 py-1.5 text-left text-[12.5px] font-medium transition-colors hover:bg-white/75"
          >
            <Bell size={14} style={{ color: "var(--fb-text-secondary)" }} />
            <span>发送测试手表提醒</span>
          </button>
        </div>

        {/* Exit Action */}
        <div
          className="border-t pt-1"
          style={{ borderColor: "var(--fb-border)" }}
        >
          <button
            type="button"
            onClick={() => void api.quitApp()}
            className="fb-pressable flex w-full cursor-pointer items-center gap-2.5 rounded-[10px] px-2.5 py-1.5 text-left text-[12.5px] font-medium text-[#ff3b30] transition-colors hover:bg-red-500/10"
          >
            <Power size={14} />
            <span>退出 FocusBreak</span>
          </button>
        </div>
      </div>
    </div>
  );
}
