import { useMemo, useState } from "react";
import { classifyDay, type DayKind } from "../holidays";
import type { DailyFocusStat } from "../types";

interface FocusHeatmapProps {
  dailyStats: DailyFocusStat[];
}

interface DayCell {
  date: string;
  sessions: number;
  minutes: number;
  inFuture: boolean;
  dayKind: DayKind;
  dayLabel: string | null;
}

const WEEKS_COUNT = 26;
const WEEKDAY_LABELS = ["一", "二", "三", "四", "五", "六", "日"];

function toLocalIsoDate(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

function intensityLevel(minutes: number): 0 | 1 | 2 | 3 | 4 {
  if (minutes <= 0) return 0;
  if (minutes < 45) return 1;
  if (minutes < 90) return 2;
  if (minutes < 180) return 3;
  return 4;
}

const COLOR_RAMPS: Record<DayKind, Record<0 | 1 | 2 | 3 | 4, string>> = {
  workday: {
    0: "rgba(15, 23, 42, 0.06)",
    1: "rgba(0, 122, 255, 0.24)",
    2: "rgba(0, 122, 255, 0.46)",
    3: "rgba(0, 122, 255, 0.72)",
    4: "#007aff",
  },
  makeup_workday: {
    0: "rgba(15, 23, 42, 0.08)",
    1: "rgba(0, 122, 255, 0.24)",
    2: "rgba(0, 122, 255, 0.46)",
    3: "rgba(0, 122, 255, 0.72)",
    4: "#007aff",
  },
  weekend: {
    0: "rgba(255, 149, 0, 0.14)",
    1: "rgba(255, 149, 0, 0.34)",
    2: "rgba(255, 149, 0, 0.56)",
    3: "rgba(255, 149, 0, 0.78)",
    4: "#ff9500",
  },
  holiday: {
    0: "rgba(255, 59, 48, 0.17)",
    1: "rgba(255, 59, 48, 0.36)",
    2: "rgba(255, 59, 48, 0.58)",
    3: "rgba(255, 59, 48, 0.80)",
    4: "#ff3b30",
  },
};

function formatDayTags(cell: DayCell, isToday: boolean): string {
  const tags: string[] = [];
  if (isToday) tags.push("今天");
  if (cell.dayLabel) tags.push(cell.dayLabel);
  return tags.length > 0 ? `（${tags.join(" · ")}）` : "";
}

export function FocusHeatmap({ dailyStats }: FocusHeatmapProps) {
  const today = useMemo(() => {
    const now = new Date();
    return new Date(now.getFullYear(), now.getMonth(), now.getDate());
  }, []);
  const todayKey = useMemo(() => toLocalIsoDate(today), [today]);

  const statMap = useMemo(() => {
    const map = new Map<string, DailyFocusStat>();
    for (const s of dailyStats) {
      map.set(s.date, s);
    }
    return map;
  }, [dailyStats]);

  const { columns, monthHeaders, todayCell } = useMemo(() => {
    const todayDow = (today.getDay() + 6) % 7;
    const currentWeekMonday = new Date(today);
    currentWeekMonday.setDate(today.getDate() - todayDow);

    const gridStart = new Date(currentWeekMonday);
    gridStart.setDate(currentWeekMonday.getDate() - (WEEKS_COUNT - 1) * 7);

    const cols: DayCell[][] = [];
    const headers: { colIndex: number; label: string }[] = [];
    let lastMonth = -1;
    let lastHeaderCol = -99;
    let foundToday: DayCell | null = null;

    for (let w = 0; w < WEEKS_COUNT; w++) {
      const col: DayCell[] = [];
      for (let d = 0; d < 7; d++) {
        const cellDate = new Date(gridStart);
        cellDate.setDate(gridStart.getDate() + w * 7 + d);
        const key = toLocalIsoDate(cellDate);
        const inFuture = cellDate.getTime() > today.getTime();
        const found = statMap.get(key);
        const { kind, label } = classifyDay(key, d);

        if (d === 0 && !inFuture) {
          const month = cellDate.getMonth();
          if (month !== lastMonth) {
            if (w - lastHeaderCol >= 2) {
              headers.push({ colIndex: w, label: `${month + 1}月` });
              lastHeaderCol = w;
            }
            lastMonth = month;
          }
        }

        const cell: DayCell = {
          date: key,
          sessions: found?.sessions ?? 0,
          minutes: found?.minutes ?? 0,
          inFuture,
          dayKind: kind,
          dayLabel: label,
        };
        if (key === todayKey) {
          foundToday = cell;
        }
        col.push(cell);
      }
      cols.push(col);
    }

    const fallbackToday: DayCell = foundToday ?? {
      date: todayKey,
      sessions: statMap.get(todayKey)?.sessions ?? 0,
      minutes: statMap.get(todayKey)?.minutes ?? 0,
      inFuture: false,
      dayKind: classifyDay(todayKey, todayDow).kind,
      dayLabel: classifyDay(todayKey, todayDow).label,
    };

    return { columns: cols, monthHeaders: headers, todayCell: fallbackToday };
  }, [today, todayKey, statMap]);

  const [selectedDay, setSelectedDay] = useState<DayCell | null>(null);
  const activeInfo = selectedDay ?? todayCell;

  const monthByCol = useMemo(() => {
    const map = new Map<number, string>();
    for (const h of monthHeaders) {
      map.set(h.colIndex, h.label);
    }
    return map;
  }, [monthHeaders]);

  return (
    <div className="flex w-full flex-col gap-2">
      {/* Top Info + Legend */}
      <div className="flex items-center justify-between gap-2 text-[11.5px]">
        <div className="fb-tabular min-w-0 truncate" style={{ color: "var(--fb-text-secondary)" }}>
          <span className="font-medium" style={{ color: "var(--fb-text-primary)" }}>
            {activeInfo.date}
            {formatDayTags(activeInfo, activeInfo.date === todayKey)}
          </span>
          <span className="mx-1.5">·</span>
          {activeInfo.sessions > 0 ? (
            <span>
              专注 <strong className="font-semibold">{activeInfo.sessions}</strong> 次 · 共{" "}
              <strong className="font-semibold">{activeInfo.minutes}</strong> 分钟
            </span>
          ) : (
            <span style={{ color: "var(--fb-text-tertiary)" }}>暂无专注记录</span>
          )}
        </div>

        <div
          className="flex shrink-0 items-center gap-2 text-[10.5px]"
          style={{ color: "var(--fb-text-tertiary)" }}
        >
          <span className="inline-flex items-center gap-1">
            <span
              className="h-[10px] w-[10px] rounded-[2.5px]"
              style={{ backgroundColor: COLOR_RAMPS.weekend[0] }}
            />
            <span>周末</span>
          </span>
          <span className="inline-flex items-center gap-1">
            <span
              className="h-[10px] w-[10px] rounded-[2.5px]"
              style={{ backgroundColor: COLOR_RAMPS.holiday[0] }}
            />
            <span>放假</span>
          </span>
          <span className="inline-flex items-center gap-1">
            <span>少</span>
            {([0, 1, 2, 3, 4] as const).map((lvl) => (
              <span
                key={lvl}
                className="h-[10px] w-[10px] rounded-[2.5px]"
                style={{ backgroundColor: COLOR_RAMPS.workday[lvl] }}
              />
            ))}
            <span>多</span>
          </span>
        </div>
      </div>

      {/* Full-Width 26-Week Responsive Matrix */}
      <div className="flex w-full flex-col gap-1">
        {/* Month Header Row */}
        <div className="flex items-center gap-1.5">
          <span className="w-3.5 shrink-0" />
          <div
            className="grid flex-1 gap-[3px] overflow-visible text-[10px]"
            style={{
              gridTemplateColumns: `repeat(${WEEKS_COUNT}, minmax(0, 1fr))`,
              color: "var(--fb-text-tertiary)",
            }}
          >
            {columns.map((_, wIdx) => {
              const label = monthByCol.get(wIdx);
              const alignRight = wIdx >= WEEKS_COUNT - 2;
              return (
                <div key={wIdx} className="relative h-3.5 overflow-visible">
                  {label && (
                    <span
                      className={`absolute top-0 whitespace-nowrap leading-none ${
                        alignRight ? "right-0" : "left-0"
                      }`}
                    >
                      {label}
                    </span>
                  )}
                </div>
              );
            })}
          </div>
        </div>

        {/* Weekday Labels + 26 Week Columns */}
        <div className="flex items-stretch gap-1.5">
          <div
            className="grid w-3.5 shrink-0 grid-rows-7 gap-[3px] text-[10px]"
            style={{ color: "var(--fb-text-tertiary)" }}
          >
            {WEEKDAY_LABELS.map((lbl, idx) => (
              <span
                key={idx}
                className="flex items-center justify-end leading-none"
                style={{
                  color: idx >= 5 ? "#d97706" : "var(--fb-text-tertiary)",
                }}
              >
                {lbl}
              </span>
            ))}
          </div>

          <div
            className="grid flex-1 gap-[3px]"
            style={{
              gridTemplateColumns: `repeat(${WEEKS_COUNT}, minmax(0, 1fr))`,
            }}
          >
            {columns.map((col, wIdx) => (
              <div key={wIdx} className="grid grid-rows-7 gap-[3px]">
                {col.map((cell) => {
                  if (cell.inFuture) {
                    return <span key={cell.date} className="aspect-square w-full" />;
                  }
                  const lvl = intensityLevel(cell.minutes);
                  const isSelected = activeInfo.date === cell.date;
                  const fill = COLOR_RAMPS[cell.dayKind][lvl];
                  const outlineColor =
                    cell.dayKind === "holiday"
                      ? "rgba(255, 59, 48, 0.85)"
                      : cell.dayKind === "weekend"
                        ? "rgba(255, 149, 0, 0.85)"
                        : "rgba(0, 122, 255, 0.8)";

                  return (
                    <button
                      key={cell.date}
                      type="button"
                      onMouseEnter={() => setSelectedDay(cell)}
                      onMouseLeave={() => setSelectedDay(null)}
                      onClick={() => setSelectedDay(cell)}
                      className="aspect-square w-full cursor-pointer rounded-[3px] transition-transform duration-100 hover:scale-115"
                      style={{
                        backgroundColor: fill,
                        outline: isSelected
                          ? `1.5px solid ${outlineColor}`
                          : "1px solid rgba(255, 255, 255, 0.6)",
                        outlineOffset: isSelected ? "1px" : "0px",
                      }}
                      title={`${cell.date}${formatDayTags(cell, cell.date === todayKey)} · ${cell.sessions} 次 · ${cell.minutes} 分钟`}
                      aria-label={`${cell.date} 专注 ${cell.sessions} 次 共 ${cell.minutes} 分钟`}
                    />
                  );
                })}
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
