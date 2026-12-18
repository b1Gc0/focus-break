import { Activity, Clock, Minus, Settings, Watch, X } from "lucide-react";
import { motion } from "framer-motion";
import { useState } from "react";
import { api } from "../../shared/api";
import { WatchStatusPill } from "../../shared/components/WatchStatusPill";
import { useSmoothProgress } from "../../shared/hooks/useSmoothProgress";
import { formatClock, PHASE_META, SPRING_SNAPPY } from "../../shared/motion";
import type { AppSnapshot } from "../../shared/types";
import { ActivityView } from "./ActivityView";
import { FocusView } from "./FocusView";
import { SettingsView } from "./SettingsView";
import { WatchView } from "./WatchView";

type TabId = "focus" | "watch" | "activity" | "settings";

interface MainWindowProps {
  snapshot: AppSnapshot;
  onSnapshot: (snap: AppSnapshot) => void;
}

const NAV_ITEMS: { id: TabId; label: string; icon: typeof Clock }[] = [
  { id: "focus", label: "专注", icon: Clock },
  { id: "watch", label: "手表设备", icon: Watch },
  { id: "activity", label: "今日记录", icon: Activity },
  { id: "settings", label: "偏好设置", icon: Settings },
];

export function MainWindow({ snapshot, onSnapshot }: MainWindowProps) {
  const [activeTab, setActiveTab] = useState<TabId>("focus");
  const phaseMeta = PHASE_META[snapshot.timer.phase];
  const isRunning = snapshot.timer.status === "running";
  const smoothProgress = useSmoothProgress(
    snapshot.timer.remaining_seconds,
    snapshot.timer.total_seconds,
    isRunning,
  );

  return (
    <div className="h-full w-full bg-transparent p-2">
      <div className="fb-glass-shell flex h-full w-full overflow-hidden rounded-[18px]">
        {/* Left Translucent Glass Sidebar */}
        <aside className="fb-sidebar-material flex w-[184px] shrink-0 flex-col justify-between p-3">
          <div>
            {/* Draggable Brand Header */}
            <div
              data-tauri-drag-region
              className="mb-4 flex items-center gap-2 px-1.5 pt-1"
            >
              <div
                className="pointer-events-none flex h-6 w-6 items-center justify-center rounded-lg text-[11px] font-bold text-white shadow-[0_3px_10px_rgba(0,122,255,0.32)]"
                style={{
                  background:
                    "linear-gradient(155deg, #2b8eff 0%, #2450e6 100%)",
                }}
              >
                F
              </div>
              <span className="pointer-events-none text-[13px] font-semibold tracking-[-0.01em]">
                FocusBreak
              </span>
            </div>

            {/* Nav Items */}
            <nav className="flex flex-col gap-1">
              {NAV_ITEMS.map((item) => {
                const Icon = item.icon;
                const active = activeTab === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => setActiveTab(item.id)}
                    className="fb-pressable relative flex cursor-pointer items-center gap-2.5 rounded-xl px-3 py-2 text-[13px] font-medium"
                    style={{
                      color: active
                        ? "var(--fb-text-primary)"
                        : "var(--fb-text-secondary)",
                    }}
                  >
                    {active && (
                      <motion.span
                        layoutId="sidebar-active-pill"
                        transition={SPRING_SNAPPY}
                        className="absolute inset-0 rounded-xl"
                        style={{
                          background: "var(--fb-pill-active)",
                          boxShadow:
                            "0 2px 10px rgba(15, 23, 42, 0.08), inset 0 1px 0 rgba(255, 255, 255, 1)",
                          border: "1px solid rgba(255, 255, 255, 0.9)",
                        }}
                      />
                    )}
                    <Icon
                      size={15}
                      className="relative z-10"
                      style={{
                        color: active ? phaseMeta.accent : "currentColor",
                      }}
                    />
                    <span className="relative z-10">{item.label}</span>
                  </button>
                );
              })}
            </nav>
          </div>

          {/* Bottom Live Summary */}
          <div className="flex flex-col gap-2">
            <div className="fb-card rounded-xl p-2.5">
              <div className="flex items-center justify-between text-[11px]">
                <span style={{ color: "var(--fb-text-secondary)" }}>
                  {phaseMeta.label}
                </span>
                <span className="fb-tabular font-semibold">
                  {formatClock(snapshot.timer.remaining_seconds)}
                </span>
              </div>
              <div className="mt-1.5 h-1 w-full overflow-hidden rounded-full bg-slate-900/10">
                <div
                  className="h-full rounded-full"
                  style={{
                    width: `${smoothProgress * 100}%`,
                    backgroundColor: phaseMeta.accent,
                    transition: isRunning ? "none" : "width 0.3s ease",
                  }}
                />
              </div>
            </div>

            <div className="flex items-center justify-between px-0.5">
              <WatchStatusPill
                watch={snapshot.watch}
                onClick={() => setActiveTab("watch")}
                compact
              />
              <span
                className="fb-tabular text-[11px]"
                style={{ color: "var(--fb-text-tertiary)" }}
              >
                {snapshot.timer.total_focus_sessions_today} 轮
              </span>
            </div>
          </div>
        </aside>

        {/* Right Content Area */}
        <main className="relative flex flex-1 flex-col overflow-hidden">
          {/* Top Drag Strip with Top-Right Window Controls */}
          <div
            data-tauri-drag-region
            className="flex h-10 w-full shrink-0 items-center justify-end px-3"
          >
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => void api.minimizeMainWindow()}
                className="fb-pressable fb-glass-pill flex h-6 w-6 cursor-pointer items-center justify-center rounded-full hover:bg-white/90"
                title="最小化"
              >
                <Minus
                  size={12}
                  style={{ color: "var(--fb-text-secondary)" }}
                />
              </button>
              <button
                type="button"
                onClick={() => void api.hideMainWindow()}
                className="fb-pressable fb-glass-pill flex h-6 w-6 cursor-pointer items-center justify-center rounded-full text-slate-500 transition-colors hover:bg-red-500/15 hover:text-red-500"
                title="关闭到系统托盘"
              >
                <X size={12} />
              </button>
            </div>
          </div>

          <div className="flex-1 overflow-hidden">
            {activeTab === "focus" && (
              <FocusView snapshot={snapshot} onSnapshot={onSnapshot} />
            )}
            {activeTab === "watch" && (
              <WatchView snapshot={snapshot} onSnapshot={onSnapshot} />
            )}
            {activeTab === "activity" && <ActivityView snapshot={snapshot} />}
            {activeTab === "settings" && (
              <SettingsView snapshot={snapshot} onSnapshot={onSnapshot} />
            )}
          </div>
        </main>
      </div>
    </div>
  );
}
