export type DayKind = "workday" | "weekend" | "holiday" | "makeup_workday";

// 2026 年中国法定节假日安排（国办发明电〔2025〕7号）
const STATUTORY_HOLIDAYS_2026: Record<string, string> = {
  // 元旦 1.1 - 1.3
  "2026-01-01": "元旦",
  "2026-01-02": "元旦",
  "2026-01-03": "元旦",
  // 春节 2.15 - 2.23
  "2026-02-15": "春节",
  "2026-02-16": "春节",
  "2026-02-17": "春节",
  "2026-02-18": "春节",
  "2026-02-19": "春节",
  "2026-02-20": "春节",
  "2026-02-21": "春节",
  "2026-02-22": "春节",
  "2026-02-23": "春节",
  // 清明节 4.4 - 4.6
  "2026-04-04": "清明节",
  "2026-04-05": "清明节",
  "2026-04-06": "清明节",
  // 劳动节 5.1 - 5.5
  "2026-05-01": "劳动节",
  "2026-05-02": "劳动节",
  "2026-05-03": "劳动节",
  "2026-05-04": "劳动节",
  "2026-05-05": "劳动节",
  // 端午节 6.19 - 6.21
  "2026-06-19": "端午节",
  "2026-06-20": "端午节",
  "2026-06-21": "端午节",
  // 中秋节 9.25 - 9.27
  "2026-09-25": "中秋节",
  "2026-09-26": "中秋节",
  "2026-09-27": "中秋节",
  // 国庆节 10.1 - 10.7
  "2026-10-01": "国庆节",
  "2026-10-02": "国庆节",
  "2026-10-03": "国庆节",
  "2026-10-04": "国庆节",
  "2026-10-05": "国庆节",
  "2026-10-06": "国庆节",
  "2026-10-07": "国庆节",
};

const MAKEUP_WORKDAYS_2026 = new Set<string>([
  "2026-01-04",
  "2026-02-14",
  "2026-02-28",
  "2026-05-09",
  "2026-09-20",
  "2026-10-10",
]);

export function classifyDay(
  isoDate: string,
  dayOfWeekMon0: number,
): { kind: DayKind; label: string | null } {
  const holidayName = STATUTORY_HOLIDAYS_2026[isoDate];
  if (holidayName) {
    return { kind: "holiday", label: holidayName };
  }
  if (MAKEUP_WORKDAYS_2026.has(isoDate)) {
    return { kind: "makeup_workday", label: "调休上班" };
  }
  if (dayOfWeekMon0 === 5) {
    return { kind: "weekend", label: "周六" };
  }
  if (dayOfWeekMon0 === 6) {
    return { kind: "weekend", label: "周日" };
  }
  return { kind: "workday", label: null };
}
