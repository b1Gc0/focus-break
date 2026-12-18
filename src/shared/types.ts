export type Phase = "focus" | "short_break" | "long_break";

export type TimerStatus = "idle" | "running" | "paused";

export interface TimerPreset {
  id: string;
  name: string;
  focus_minutes: number;
  short_break_minutes: number;
  long_break_minutes: number;
  cycles_before_long_break: number;
}

export type WatchDriverKind = "mock" | "trex2_ble";

export type WatchConnectionState =
  | "disconnected"
  | "connecting"
  | "connected"
  | "error";

export interface WatchDeviceInfo {
  name: string;
  model: string;
  address: string;
  firmware: string;
  battery_percent: number | null;
  driver: WatchDriverKind;
  state: WatchConnectionState;
  last_error: string | null;
}

export interface WatchNotificationLog {
  id: number;
  timestamp: string;
  title: string;
  body: string;
  driver: WatchDriverKind;
  success: boolean;
  latency_ms: number;
  detail: string;
}

export interface DailyFocusStat {
  date: string;
  sessions: number;
  minutes: number;
}

export interface CompletedSession {
  id: number;
  phase: Phase;
  duration_minutes: number;
  completed_at: string;
  watch_notified: boolean;
}

export interface BreakBackground {
  id: string;
  name: string;
  filename: string;
  mime_type: string;
  selected: boolean;
}

export interface AppSettings {
  auto_start_breaks: boolean;
  auto_start_focus: boolean;
  desktop_notifications: boolean;
  watch_notifications: boolean;
  fullscreen_break_reminder: boolean;
  mock_latency_ms: number;
  mock_simulate_failure: boolean;
  watch_auth_key: string;
  watch_call_duration_secs: number;
}

export interface TimerEngine {
  phase: Phase;
  status: TimerStatus;
  remaining_seconds: number;
  total_seconds: number;
  active_preset_id: string;
  presets: TimerPreset[];
  completed_focus_in_cycle: number;
  total_focus_sessions_today: number;
  total_focus_minutes_today: number;
  daily_stats: DailyFocusStat[];
  sessions: CompletedSession[];
  next_session_id: number;
}

export interface AppSnapshot {
  timer: TimerEngine;
  watch: WatchDeviceInfo;
  watch_logs: WatchNotificationLog[];
  settings: AppSettings;
  break_backgrounds: BreakBackground[];
  active_break_bg_id: string | null;
}
