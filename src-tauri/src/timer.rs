use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chrono::Local;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::Mutex;

use crate::notifier::{create_notifier, WatchNotificationPayload, WatchNotifier};
use crate::state::{
    AppSettings, AppSnapshot, DailyFocusStat, PersistedConfig, Phase, PhaseCompleteEvent,
    TickOutcome, TimerEngine, TimerStatus, WatchConnectionState, WatchDeviceInfo,
    WatchDriverKind, WatchNotificationLog,
};
use crate::tray::update_tray_tooltip;

pub struct CoreState {
    pub timer: TimerEngine,
    pub watch: WatchDeviceInfo,
    pub watch_logs: Vec<WatchNotificationLog>,
    pub settings: AppSettings,
    pub notifier: Box<dyn WatchNotifier>,
    pub next_log_id: u64,
}

impl Default for CoreState {
    fn default() -> Self {
        let notifier = create_notifier(WatchDriverKind::Mock);
        let watch = notifier.device_info();
        Self {
            timer: TimerEngine::default(),
            watch,
            watch_logs: Vec::new(),
            settings: AppSettings::default(),
            notifier,
            next_log_id: 1,
        }
    }
}

impl CoreState {
    pub fn snapshot(&self) -> AppSnapshot {
        AppSnapshot {
            timer: self.timer.clone(),
            watch: self.watch.clone(),
            watch_logs: self.watch_logs.clone(),
            settings: self.settings.clone(),
        }
    }

    pub fn push_watch_log(
        &mut self,
        title: String,
        body: String,
        success: bool,
        latency_ms: u64,
        detail: String,
    ) {
        let id = self.next_log_id;
        self.next_log_id += 1;
        self.watch_logs.insert(
            0,
            WatchNotificationLog {
                id,
                timestamp: Local::now().format("%H:%M:%S").to_string(),
                title,
                body,
                driver: self.watch.driver,
                success,
                latency_ms,
                detail,
            },
        );
        if self.watch_logs.len() > 30 {
            self.watch_logs.truncate(30);
        }
    }
}

#[derive(Clone, Default)]
pub struct AppState {
    pub inner: Arc<Mutex<CoreState>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(CoreState::default())),
        }
    }

    pub async fn snapshot(&self) -> AppSnapshot {
        self.inner.lock().await.snapshot()
    }
}

pub fn resolve_portable_dir_from_exe_dir(exe_dir: &std::path::Path) -> Option<PathBuf> {
    if exe_dir.join("portable.flag").is_file() {
        Some(exe_dir.join("data"))
    } else {
        None
    }
}

pub fn resolve_data_dir(app: &AppHandle) -> Option<PathBuf> {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            if let Some(portable_dir) = resolve_portable_dir_from_exe_dir(exe_dir) {
                return Some(portable_dir);
            }
        }
    }
    app.path().app_data_dir().ok()
}

pub fn history_file_path(app: &AppHandle) -> Option<PathBuf> {
    resolve_data_dir(app).map(|dir| dir.join("focus_history.json"))
}

pub fn load_history_from_disk(app: &AppHandle) -> Vec<DailyFocusStat> {
    let Some(path) = history_file_path(app) else {
        return Vec::new();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<DailyFocusStat>>(&raw).unwrap_or_default()
}

pub fn save_history_to_disk(app: &AppHandle, stats: &[DailyFocusStat]) {
    let Some(path) = history_file_path(app) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(stats) {
        let _ = std::fs::write(path, json);
    }
}

pub fn config_file_path(app: &AppHandle) -> Option<PathBuf> {
    resolve_data_dir(app).map(|dir| dir.join("focus_config.json"))
}

pub fn load_config_from_disk(app: &AppHandle) -> Option<PersistedConfig> {
    let path = config_file_path(app)?;
    let raw = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<PersistedConfig>(&raw).ok()
}

pub fn save_config_to_disk(app: &AppHandle, core: &CoreState) {
    let Some(path) = config_file_path(app) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let cfg = PersistedConfig {
        active_preset_id: core.timer.active_preset_id.clone(),
        presets: core.timer.presets.clone(),
        settings: core.settings.clone(),
    };
    if let Ok(json) = serde_json::to_string_pretty(&cfg) {
        let _ = std::fs::write(path, json);
    }
}

pub fn emit_state(app: &AppHandle, snapshot: &AppSnapshot) {
    let _ = app.emit("app:state", snapshot);
    update_tray_tooltip(app, snapshot);
}

pub fn spawn_timer_loop(app: AppHandle, state: AppState) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        loop {
            interval.tick().await;

            let (outcome, should_emit, snapshot) = {
                let mut guard = state.inner.lock().await;
                let was_running = guard.timer.status == TimerStatus::Running;
                let settings = guard.settings.clone();
                let outcome = guard.timer.tick(&settings);
                let snap = guard.snapshot();
                (outcome, was_running, snap)
            };

            if should_emit {
                emit_state(&app, &snapshot);
            }

            if let Some(done) = outcome {
                handle_phase_completed(&app, &state, done).await;
            }
        }
    });
}

pub async fn handle_phase_completed(app: &AppHandle, state: &AppState, outcome: TickOutcome) {
    let (title, body) = outcome.completed_phase.completion_message(outcome.next_phase);
    let event = PhaseCompleteEvent {
        completed_phase: outcome.completed_phase,
        next_phase: outcome.next_phase,
        title: title.to_string(),
        body: body.to_string(),
        auto_started: outcome.auto_started,
    };
    let _ = app.emit("app:phase-complete", &event);

    let (desktop_enabled, watch_enabled, watch_connected, stats_to_save) = {
        let guard = state.inner.lock().await;
        let save = if outcome.record_history && outcome.completed_phase == Phase::Focus {
            Some(guard.timer.daily_stats.clone())
        } else {
            None
        };
        (
            guard.settings.desktop_notifications,
            guard.settings.watch_notifications,
            guard.watch.state == WatchConnectionState::Connected,
            save,
        )
    };

    if let Some(stats) = stats_to_save {
        save_history_to_disk(app, &stats);
    }

    if desktop_enabled {
        let _ = app.notification().builder().title(title).body(body).show();
    }

    if watch_enabled && watch_connected {
        let ok = dispatch_watch_notification(
            app,
            state,
            title.to_string(),
            body.to_string(),
            outcome.completed_phase,
        )
        .await;
        if ok {
            let mut guard = state.inner.lock().await;
            guard.timer.mark_session_watch_notified(outcome.session_id);
            let snap = guard.snapshot();
            drop(guard);
            emit_state(app, &snap);
        }
    }
}

pub async fn dispatch_watch_notification(
    app: &AppHandle,
    state: &AppState,
    title: String,
    body: String,
    phase: Phase,
) -> bool {
    let (driver_kind, latency_ms, simulate_failure, is_connected) = {
        let guard = state.inner.lock().await;
        (
            guard.watch.driver,
            guard.settings.mock_latency_ms,
            guard.settings.mock_simulate_failure,
            guard.watch.state == WatchConnectionState::Connected,
        )
    };

    if !is_connected {
        let mut guard = state.inner.lock().await;
        guard.push_watch_log(
            title,
            body,
            false,
            0,
            "手表未连接，已跳过发送".to_string(),
        );
        let snap = guard.snapshot();
        drop(guard);
        emit_state(app, &snap);
        return false;
    }

    let temp_driver = create_notifier(driver_kind);
    let payload = WatchNotificationPayload {
        title: title.clone(),
        body: body.clone(),
        phase,
    };

    let result = temp_driver
        .send_notification(payload, latency_ms, simulate_failure)
        .await;

    let mut guard = state.inner.lock().await;
    let success = match result {
        Ok(receipt) => {
            guard.watch.last_error = None;
            guard.push_watch_log(title, body, true, receipt.latency_ms, receipt.detail);
            true
        }
        Err(err) => {
            guard.watch.last_error = Some(err.clone());
            guard.push_watch_log(title, body, false, latency_ms, err);
            false
        }
    };
    let snap = guard.snapshot();
    drop(guard);
    emit_state(app, &snap);
    success
}
