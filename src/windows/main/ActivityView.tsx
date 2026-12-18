import { Clock, Flame } from "lucide-react";
import { FocusHeatmap } from "../../shared/components/FocusHeatmap";
import { PHASE_META } from "../../shared/motion";
import type { AppSnapshot } from "../../shared/types";

interface ActivityViewProps {
  snapshot: AppSnapshot;
}

export function ActivityView({ snapshot }: ActivityViewProps) {
  const { timer } = snapshot;

  return (
    <div className="flex h-full flex-col gap-3.5 overflow-y-auto px-6 pb-5 pt-1">
      {/* Stat Cards (Focus minutes & rounds only) */}
      <div className="grid grid-cols-2 gap-3">
        <div className="fb-card rounded-2xl p-3.5">
          <div
            className="flex items-center gap-1.5 text-[11.5px]"
            style={{ color: "var(--fb-text-secondary)" }}
          >
            <Clock size={13} className="text-[#007aff]" />
            <span>累计专注</span>
          </div>
          <div className="fb-tabular mt-1.5 text-[24px] font-semibold tracking-[-0.02em]">
            {timer.total_focus_minutes_today}
            <span
              className="ml-1 text-[12px] font-normal"
              style={{ color: "var(--fb-text-secondary)" }}
            >
              分钟
            </span>
          </div>
        </div>

        <div className="fb-card rounded-2xl p-3.5">
          <div
            className="flex items-center gap-1.5 text-[11.5px]"
            style={{ color: "var(--fb-text-secondary)" }}
          >
            <Flame size={13} className="text-[#ff9f0a]" />
            <span>完成轮次</span>
          </div>
          <div className="fb-tabular mt-1.5 text-[24px] font-semibold tracking-[-0.02em]">
            {timer.total_focus_sessions_today}
            <span
              className="ml-1 text-[12px] font-normal"
              style={{ color: "var(--fb-text-secondary)" }}
            >
              次
            </span>
          </div>
        </div>
      </div>

      {/* Completed Stages + GitHub-style Daily Focus Heatmap */}
      <div className="fb-card flex flex-1 flex-col gap-3.5 rounded-2xl p-4">
        <div>
          <h3 className="mb-2.5 text-[13.5px] font-semibold">已完成阶段</h3>
          <FocusHeatmap dailyStats={timer.daily_stats} />
        </div>

        <div
          className="flex flex-1 flex-col border-t pt-3"
          style={{ borderColor: "var(--fb-border)" }}
        >
          {timer.sessions.length === 0 ? (
            <div
              className="flex flex-1 items-center justify-center py-3 text-[12.5px]"
              style={{ color: "var(--fb-text-tertiary)" }}
            >
              暂无今日完成记录
            </div>
          ) : (
            <div className="flex flex-col gap-1.5">
              {timer.sessions.map((item) => {
                const meta = PHASE_META[item.phase];
                return (
                  <div
                    key={item.id}
                    className="fb-glass-pill flex items-center justify-between rounded-xl px-3 py-2 text-[12.5px]"
                  >
                    <div className="flex items-center gap-2.5">
                      <span
                        className="rounded-full px-2.5 py-0.5 text-[11px] font-medium"
                        style={{
                          backgroundColor: meta.badgeBg,
                          color: meta.badgeText,
                        }}
                      >
                        {meta.label}
                      </span>
                      <span className="fb-tabular font-medium">
                        {item.duration_minutes} 分钟
                      </span>
                    </div>
                    <span
                      className="fb-tabular text-[11.5px]"
                      style={{ color: "var(--fb-text-tertiary)" }}
                    >
                      {item.completed_at}
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
