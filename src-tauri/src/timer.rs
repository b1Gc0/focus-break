use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chrono::Local;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::Mutex;

use crate::notifier::{
    create_notifier, WatchNotificationPayload, WatchNotifier, WatchRuntimeConfig,
};
use crate::state::{
    AppSettings, AppSnapshot, BreakBackground, DailyFocusStat, PersistedConfig, Phase,
    TickOutcome, TimerEngine, TimerStatus, WatchConnectionState, WatchDeviceInfo,
    WatchDriverKind, WatchNotificationLog,
};
use crate::tray::update_tray_tooltip;
use crate::windows::{hide_break_overlay, show_break_overlay};

pub struct CoreState {
    pub timer: TimerEngine,
    pub watch: WatchDeviceInfo,
    pub watch_logs: Vec<WatchNotificationLog>,
    pub settings: AppSettings,
    pub break_backgrounds: Vec<BreakBackground>,
    pub active_break_bg_id: Option<String>,
    pub break_bg_cursor: usize,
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
            break_backgrounds: Vec::new(),
            active_break_bg_id: None,
            break_bg_cursor: 0,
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
            break_backgrounds: self.break_backgrounds.clone(),
            active_break_bg_id: self.active_break_bg_id.clone(),
        }
    }

    pub fn advance_break_background(&mut self) -> Option<String> {
        let selected_ids: Vec<String> = self
            .break_backgrounds
            .iter()
            .filter(|b| b.selected)
            .map(|b| b.id.clone())
            .collect();
        if selected_ids.is_empty() {
            self.active_break_bg_id = None;
            self.break_bg_cursor = 0;
            return None;
        }
        let idx = self.break_bg_cursor % selected_ids.len();
        let chosen = selected_ids[idx].clone();
        self.active_break_bg_id = Some(chosen.clone());
        self.break_bg_cursor = (idx + 1) % selected_ids.len();
        Some(chosen)
    }

    pub fn sync_active_break_bg(&mut self) {
        let is_valid = self.active_break_bg_id.as_ref().is_some_and(|id| {
            self.break_backgrounds
                .iter()
                .any(|b| b.selected && &b.id == id)
        });
        if !is_valid {
            self.active_break_bg_id = self
                .break_backgrounds
                .iter()
                .find(|b| b.selected)
                .map(|b| b.id.clone());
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

pub fn extract_auth_key_from_env_text(raw: &str) -> Option<String> {
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((key, val)) = trimmed.split_once('=') {
            if key.trim() == "TREX2_AUTH_KEY" {
                let candidate = val.trim().trim_matches('"').trim_matches('\'').trim();
                if let Ok(parsed) = crate::notifier::zepp::auth::parse_auth_key(candidate) {
                    if parsed.iter().any(|&b| b != 0) {
                        return Some(candidate.to_string());
                    }
                }
            }
        }
    }
    None
}

pub fn load_default_auth_key_from_dotenv() -> Option<String> {
    let mut candidates = vec![PathBuf::from(".env"), PathBuf::from("../.env")];
    if let Ok(exe) = std::env::current_exe() {
        let mut dir = exe.parent();
        for _ in 0..4 {
            if let Some(d) = dir {
                candidates.push(d.join(".env"));
                dir = d.parent();
            } else {
                break;
            }
        }
    }
    for path in candidates {
        if let Ok(raw) = std::fs::read_to_string(path) {
            if let Some(key) = extract_auth_key_from_env_text(&raw) {
                return Some(key);
            }
        }
    }
    None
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
        break_backgrounds: core.break_backgrounds.clone(),
        break_bg_cursor: core.break_bg_cursor,
        watch_driver: Some(core.watch.driver),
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

    let (desktop_enabled, watch_enabled, watch_connected, fullscreen_break, stats_to_save) = {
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
            guard.settings.fullscreen_break_reminder,
            save,
        )
    };

    if let Some(stats) = stats_to_save {
        save_history_to_disk(app, &stats);
    }

    if outcome.record_history && outcome.completed_phase == Phase::Focus && fullscreen_break {
        let snap = {
            let mut guard = state.inner.lock().await;
            guard.advance_break_background();
            save_config_to_disk(app, &guard);
            guard.snapshot()
        };
        emit_state(app, &snap);
        show_break_overlay(app);
    } else if matches!(
        outcome.completed_phase,
        Phase::ShortBreak | Phase::LongBreak
    ) {
        hide_break_overlay(app);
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

impl CoreState {
    pub fn watch_runtime_config(&self) -> WatchRuntimeConfig {
        WatchRuntimeConfig {
            latency_ms: self.settings.mock_latency_ms,
            simulate_failure: self.settings.mock_simulate_failure,
            auth_key: self.settings.watch_auth_key.clone(),
            call_duration_secs: self.settings.watch_call_duration_secs,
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
    let (driver_kind, runtime_cfg, is_connected) = {
        let guard = state.inner.lock().await;
        (
            guard.watch.driver,
            guard.watch_runtime_config(),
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

    let result = temp_driver.send_notification(payload, runtime_cfg.clone()).await;

    let mut guard = state.inner.lock().await;
    let success = match result {
        Ok(receipt) => {
            if let Some(updated) = receipt.updated_device {
                guard.watch = updated;
            }
            guard.watch.last_error = None;
            guard.push_watch_log(title, body, true, receipt.latency_ms, receipt.detail);
            true
        }
        Err(err) => {
            guard.watch.last_error = Some(err.clone());
            guard.push_watch_log(title, body, false, runtime_cfg.latency_ms, err);
            false
        }
    };
    let snap = guard.snapshot();
    drop(guard);
    emit_state(app, &snap);
    success
}
