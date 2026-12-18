import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type {
  AppSettings,
  AppSnapshot,
  Phase,
  PhaseCompleteEvent,
  WatchDriverKind,
} from "./types";

export const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const browserListeners = new Set<(snap: AppSnapshot) => void>();

let browserState: AppSnapshot = {
  timer: {
    phase: "focus",
    status: "idle",
    remaining_seconds: 45 * 60,
    total_seconds: 45 * 60,
    active_preset_id: "deep",
    presets: [
      {
        id: "deep",
        name: "深度专注",
        focus_minutes: 45,
        short_break_minutes: 10,
        long_break_minutes: 20,
        cycles_before_long_break: 3,
      },
      {
        id: "classic",
        name: "经典节律",
        focus_minutes: 25,
        short_break_minutes: 5,
        long_break_minutes: 15,
        cycles_before_long_break: 4,
      },
      {
        id: "sprint",
        name: "短程冲刺",
        focus_minutes: 15,
        short_break_minutes: 3,
        long_break_minutes: 10,
        cycles_before_long_break: 4,
      },
    ],
    completed_focus_in_cycle: 0,
    total_focus_sessions_today: 0,
    total_focus_minutes_today: 0,
    daily_stats: [],
    sessions: [],
    next_session_id: 1,
  },
  watch: {
    name: "Amazfit T-Rex 2 (Mock)",
    model: "A2169 · Zepp OS",
    address: "MOCK:T-REX-2",
    firmware: "Zepp OS 1.0 (Simulated)",
    battery_percent: 86,
    driver: "mock",
    state: "disconnected",
    last_error: null,
  },
  watch_logs: [],
  settings: {
    auto_start_breaks: false,
    auto_start_focus: false,
    desktop_notifications: true,
    watch_notifications: true,
    sound_enabled: true,
    mock_latency_ms: 260,
    mock_simulate_failure: false,
  },
};

function notifyBrowser(): AppSnapshot {
  const clone = structuredClone(browserState);
  browserListeners.forEach((fn) => fn(clone));
  return clone;
}

function phaseMinutes(phase: Phase): number {
  const preset =
    browserState.timer.presets.find(
      (p) => p.id === browserState.timer.active_preset_id,
    ) ?? browserState.timer.presets[0];
  if (phase === "focus") return preset.focus_minutes;
  if (phase === "short_break") return preset.short_break_minutes;
  return preset.long_break_minutes;
}

export const api = {
  async getAppState(): Promise<AppSnapshot> {
    if (isTauriRuntime()) return invoke<AppSnapshot>("get_app_state");
    return structuredClone(browserState);
  },

  async timerStart(): Promise<AppSnapshot> {
    if (isTauriRuntime()) return invoke<AppSnapshot>("timer_start");
    browserState.timer.status = "running";
    return notifyBrowser();
  },

  async timerPause(): Promise<AppSnapshot> {
    if (isTauriRuntime()) return invoke<AppSnapshot>("timer_pause");
    browserState.timer.status = "paused";
    return notifyBrowser();
  },

  async timerReset(): Promise<AppSnapshot> {
    if (isTauriRuntime()) return invoke<AppSnapshot>("timer_reset");
    const secs = phaseMinutes(browserState.timer.phase) * 60;
    browserState.timer.status = "idle";
    browserState.timer.total_seconds = secs;
    browserState.timer.remaining_seconds = secs;
    return notifyBrowser();
  },

  async timerSkip(): Promise<AppSnapshot> {
    if (isTauriRuntime()) return invoke<AppSnapshot>("timer_skip");
    const next: Phase =
      browserState.timer.phase === "focus" ? "short_break" : "focus";
    const secs = phaseMinutes(next) * 60;
    browserState.timer.phase = next;
    browserState.timer.status = "idle";
    browserState.timer.total_seconds = secs;
    browserState.timer.remaining_seconds = secs;
    return notifyBrowser();
  },

  async timerSelectPhase(phase: Phase): Promise<AppSnapshot> {
    if (isTauriRuntime())
      return invoke<AppSnapshot>("timer_select_phase", { phase });
    const secs = phaseMinutes(phase) * 60;
    browserState.timer.phase = phase;
    browserState.timer.status = "idle";
    browserState.timer.total_seconds = secs;
    browserState.timer.remaining_seconds = secs;
    return notifyBrowser();
  },

  async timerSelectPreset(presetId: string): Promise<AppSnapshot> {
    if (isTauriRuntime())
      return invoke<AppSnapshot>("timer_select_preset", { presetId });
    browserState.timer.active_preset_id = presetId;
    const secs = phaseMinutes(browserState.timer.phase) * 60;
    browserState.timer.status = "idle";
    browserState.timer.total_seconds = secs;
    browserState.timer.remaining_seconds = secs;
    return notifyBrowser();
  },

  async timerSetCustomDurations(
    focusMinutes: number,
    shortBreakMinutes: number,
    longBreakMinutes: number,
  ): Promise<AppSnapshot> {
    if (isTauriRuntime()) {
      return invoke<AppSnapshot>("timer_set_custom_durations", {
        focusMinutes,
        shortBreakMinutes,
        longBreakMinutes,
      });
    }
    const preset = browserState.timer.presets.find(
      (p) => p.id === browserState.timer.active_preset_id,
    );
    if (preset) {
      preset.focus_minutes = focusMinutes;
      preset.short_break_minutes = shortBreakMinutes;
      preset.long_break_minutes = longBreakMinutes;
    }
    if (browserState.timer.status === "idle") {
      const secs = phaseMinutes(browserState.timer.phase) * 60;
      browserState.timer.total_seconds = secs;
      browserState.timer.remaining_seconds = secs;
    }
    return notifyBrowser();
  },

  async watchSetDriver(driver: WatchDriverKind): Promise<AppSnapshot> {
    if (isTauriRuntime())
      return invoke<AppSnapshot>("watch_set_driver", { driver });
    browserState.watch.driver = driver;
    browserState.watch.state = "disconnected";
    return notifyBrowser();
  },

  async watchConnect(): Promise<AppSnapshot> {
    if (isTauriRuntime()) return invoke<AppSnapshot>("watch_connect");
    browserState.watch.state =
      browserState.watch.driver === "mock" ? "connected" : "error";
    return notifyBrowser();
  },

  async watchDisconnect(): Promise<AppSnapshot> {
    if (isTauriRuntime()) return invoke<AppSnapshot>("watch_disconnect");
    browserState.watch.state = "disconnected";
    return notifyBrowser();
  },

  async watchSendTest(title?: string, body?: string): Promise<AppSnapshot> {
    if (isTauriRuntime())
      return invoke<AppSnapshot>("watch_send_test", { title, body });
    browserState.watch_logs.unshift({
      id: Date.now(),
      timestamp: new Date().toTimeString().slice(0, 8),
      title: title || "FocusBreak",
      body: body || "测试提醒",
      driver: browserState.watch.driver,
      success: browserState.watch.state === "connected",
      latency_ms: 220,
      detail: "浏览器预览模式模拟记录",
    });
    return notifyBrowser();
  },

  async updateSettings(settings: AppSettings): Promise<AppSnapshot> {
    if (isTauriRuntime())
      return invoke<AppSnapshot>("update_settings", { settings });
    browserState.settings = settings;
    return notifyBrowser();
  },

  async openMainWindow(): Promise<void> {
    if (isTauriRuntime()) return invoke("open_main_window");
  },

  async hideTrayWindow(): Promise<void> {
    if (isTauriRuntime()) return invoke("hide_tray_window");
  },

  async minimizeMainWindow(): Promise<void> {
    if (isTauriRuntime()) await getCurrentWindow().minimize();
  },

  async hideMainWindow(): Promise<void> {
    if (isTauriRuntime()) await getCurrentWindow().hide();
  },

  async quitApp(): Promise<void> {
    if (isTauriRuntime()) return invoke("quit_app");
  },

  async listenState(cb: (snap: AppSnapshot) => void): Promise<UnlistenFn> {
    if (isTauriRuntime()) {
      return listen<AppSnapshot>("app:state", (ev) => cb(ev.payload));
    }
    browserListeners.add(cb);
    return () => {
      browserListeners.delete(cb);
    };
  },

  async listenPhaseComplete(
    cb: (ev: PhaseCompleteEvent) => void,
  ): Promise<UnlistenFn> {
    if (isTauriRuntime()) {
      return listen<PhaseCompleteEvent>("app:phase-complete", (ev) =>
        cb(ev.payload),
      );
    }
    return () => {};
  },
};
