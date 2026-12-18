import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type {
  AppSettings,
  AppSnapshot,
  Phase,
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
    fullscreen_break_reminder: true,
    mock_latency_ms: 260,
    mock_simulate_failure: false,
    watch_auth_key: "",
    watch_call_duration_secs: 4,
  },
  break_backgrounds: [],
  active_break_bg_id: null,
};

const browserBgDataUrls = new Map<string, string>();
let browserBgCursor = 0;

function applyBrowserDemoPreset(): void {
  if (isTauriRuntime() || typeof window === "undefined") return;
  const params = new URLSearchParams(window.location.search);
  if (params.get("demo") !== "1") return;

  const isBreakView = params.get("window") === "break";
  browserState.timer.phase = isBreakView ? "short_break" : "focus";
  browserState.timer.status = "paused";
  browserState.timer.total_seconds = isBreakView ? 10 * 60 : 45 * 60;
  browserState.timer.remaining_seconds = isBreakView ? 9 * 60 + 48 : 32 * 60 + 18;
  browserState.timer.completed_focus_in_cycle = 1;
  browserState.timer.total_focus_sessions_today = 3;
  browserState.timer.total_focus_minutes_today = 135;
  browserState.timer.sessions = [
    { id: 1, phase: "focus", duration_minutes: 45, completed_at: "09:45", watch_notified: true },
    { id: 2, phase: "short_break", duration_minutes: 10, completed_at: "09:55", watch_notified: false },
    { id: 3, phase: "focus", duration_minutes: 45, completed_at: "14:20", watch_notified: true },
    { id: 4, phase: "focus", duration_minutes: 45, completed_at: "16:35", watch_notified: true },
  ];
  browserState.timer.daily_stats = [
    { date: "2026-09-25", sessions: 2, minutes: 90 },
    { date: "2026-09-26", sessions: 1, minutes: 45 },
    { date: "2026-10-01", sessions: 2, minutes: 90 },
    { date: "2026-10-05", sessions: 1, minutes: 45 },
    { date: "2026-10-12", sessions: 3, minutes: 135 },
    { date: "2026-10-19", sessions: 2, minutes: 90 },
    { date: "2026-10-24", sessions: 2, minutes: 90 },
    { date: "2026-11-03", sessions: 4, minutes: 180 },
    { date: "2026-11-08", sessions: 1, minutes: 45 },
    { date: "2026-11-16", sessions: 3, minutes: 135 },
    { date: "2026-11-21", sessions: 2, minutes: 90 },
    { date: "2026-11-28", sessions: 2, minutes: 90 },
    { date: "2026-12-04", sessions: 3, minutes: 135 },
    { date: "2026-12-09", sessions: 4, minutes: 180 },
    { date: "2026-12-12", sessions: 1, minutes: 45 },
    { date: "2026-12-15", sessions: 2, minutes: 90 },
    { date: "2026-12-17", sessions: 3, minutes: 135 },
    { date: "2026-12-18", sessions: 3, minutes: 135 },
  ];
  browserState.watch = {
    name: "Amazfit T-Rex 2",
    model: "A2169 · Zepp OS 2021",
    address: "XX:XX:XX:XX:XX:XX",
    firmware: "Zepp OS (9.47.5.1)",
    battery_percent: 70,
    driver: "trex2_ble",
    state: "connected",
    last_error: null,
  };
  browserState.watch_logs = [
    {
      id: 1,
      timestamp: "16:35:02",
      title: "FocusBreak",
      body: "休息一下",
      driver: "trex2_ble",
      success: true,
      latency_ms: 3,
      detail: "已推送至 Amazfit T-Rex 2 · 电量 70%",
    },
    {
      id: 2,
      timestamp: "14:20:00",
      title: "连接状态",
      body: "已建立手表提醒通道",
      driver: "trex2_ble",
      success: true,
      latency_ms: 14820,
      detail: "设备已认证并就绪",
    },
  ];
}

applyBrowserDemoPreset();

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

  async hideTrayMenuWindow(): Promise<void> {
    if (isTauriRuntime()) return invoke("hide_tray_menu_window");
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

  async breakBgUpload(
    name: string,
    mimeType: string,
    dataBase64: string,
  ): Promise<AppSnapshot> {
    if (isTauriRuntime()) {
      return invoke<AppSnapshot>("break_bg_upload", {
        name,
        mimeType,
        dataBase64,
      });
    }
    const id = `bg_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`;
    browserState.break_backgrounds.push({
      id,
      name,
      filename: `${id}.png`,
      mime_type: mimeType,
      selected: true,
    });
    browserBgDataUrls.set(id, `data:${mimeType};base64,${dataBase64}`);
    browserState.active_break_bg_id ??= id;
    return notifyBrowser();
  },

  async breakBgToggle(id: string, selected: boolean): Promise<AppSnapshot> {
    if (isTauriRuntime()) {
      return invoke<AppSnapshot>("break_bg_toggle", { id, selected });
    }
    const item = browserState.break_backgrounds.find((b) => b.id === id);
    if (item) item.selected = selected;
    const valid = browserState.break_backgrounds.some(
      (b) => b.selected && b.id === browserState.active_break_bg_id,
    );
    if (!valid) {
      browserState.active_break_bg_id =
        browserState.break_backgrounds.find((b) => b.selected)?.id ?? null;
    }
    return notifyBrowser();
  },

  async breakBgDelete(id: string): Promise<AppSnapshot> {
    if (isTauriRuntime()) {
      return invoke<AppSnapshot>("break_bg_delete", { id });
    }
    browserState.break_backgrounds = browserState.break_backgrounds.filter(
      (b) => b.id !== id,
    );
    browserBgDataUrls.delete(id);
    if (browserState.active_break_bg_id === id) {
      browserState.active_break_bg_id =
        browserState.break_backgrounds.find((b) => b.selected)?.id ?? null;
    }
    return notifyBrowser();
  },

  async breakBgReadDataUrl(id: string): Promise<string> {
    if (isTauriRuntime()) {
      return invoke<string>("break_bg_read_data_url", { id });
    }
    return browserBgDataUrls.get(id) ?? "";
  },

  async breakBgNext(): Promise<AppSnapshot> {
    if (isTauriRuntime()) return invoke<AppSnapshot>("break_bg_next");
    const selected = browserState.break_backgrounds.filter((b) => b.selected);
    if (selected.length === 0) {
      browserState.active_break_bg_id = null;
      browserBgCursor = 0;
    } else {
      const idx = browserBgCursor % selected.length;
      browserState.active_break_bg_id = selected[idx].id;
      browserBgCursor = (idx + 1) % selected.length;
    }
    return notifyBrowser();
  },

  async breakOverlayPreview(): Promise<void> {
    if (isTauriRuntime()) return invoke("break_overlay_preview");
  },

  async breakOverlayHide(): Promise<void> {
    if (isTauriRuntime()) return invoke("break_overlay_hide");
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

  async listenBreakOverlayOpened(cb: () => void): Promise<UnlistenFn> {
    if (isTauriRuntime()) {
      return listen<void>("app:break-overlay-opened", () => cb());
    }
    return () => {};
  },
};
