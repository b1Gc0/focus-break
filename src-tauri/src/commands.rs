use tauri::{AppHandle, State};

use crate::notifier::create_notifier;
use crate::state::{
    AppSettings, AppSnapshot, Phase, WatchConnectionState, WatchDriverKind,
};
use crate::timer::{
    dispatch_watch_notification, emit_state, handle_phase_completed, save_config_to_disk, AppState,
};
use crate::windows::{hide_tray_popover, show_main_window};

#[tauri::command]
pub async fn get_app_state(state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    Ok(state.snapshot().await)
}

#[tauri::command]
pub async fn timer_start(app: AppHandle, state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    let snap = {
        let mut guard = state.inner.lock().await;
        guard.timer.start();
        guard.snapshot()
    };
    emit_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn timer_pause(app: AppHandle, state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    let snap = {
        let mut guard = state.inner.lock().await;
        guard.timer.pause();
        guard.snapshot()
    };
    emit_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn timer_reset(app: AppHandle, state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    let snap = {
        let mut guard = state.inner.lock().await;
        guard.timer.reset();
        guard.snapshot()
    };
    emit_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn timer_skip(app: AppHandle, state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    let (outcome, snap) = {
        let mut guard = state.inner.lock().await;
        let settings = guard.settings.clone();
        let outcome = guard.timer.skip(&settings);
        (outcome, guard.snapshot())
    };
    emit_state(&app, &snap);
    handle_phase_completed(&app, &state, outcome).await;
    Ok(state.snapshot().await)
}

#[tauri::command]
pub async fn timer_select_phase(
    app: AppHandle,
    state: State<'_, AppState>,
    phase: Phase,
) -> Result<AppSnapshot, String> {
    let snap = {
        let mut guard = state.inner.lock().await;
        guard.timer.select_phase(phase);
        guard.snapshot()
    };
    emit_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn timer_select_preset(
    app: AppHandle,
    state: State<'_, AppState>,
    preset_id: String,
) -> Result<AppSnapshot, String> {
    let snap = {
        let mut guard = state.inner.lock().await;
        if !guard.timer.select_preset(&preset_id) {
            return Err(format!("未知预设: {preset_id}"));
        }
        save_config_to_disk(&app, &guard);
        guard.snapshot()
    };
    emit_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn timer_set_custom_durations(
    app: AppHandle,
    state: State<'_, AppState>,
    focus_minutes: u32,
    short_break_minutes: u32,
    long_break_minutes: u32,
) -> Result<AppSnapshot, String> {
    let snap = {
        let mut guard = state.inner.lock().await;
        guard
            .timer
            .set_custom_durations(focus_minutes, short_break_minutes, long_break_minutes);
        save_config_to_disk(&app, &guard);
        guard.snapshot()
    };
    emit_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn watch_set_driver(
    app: AppHandle,
    state: State<'_, AppState>,
    driver: WatchDriverKind,
) -> Result<AppSnapshot, String> {
    let snap = {
        let mut guard = state.inner.lock().await;
        let notifier = create_notifier(driver);
        guard.watch = notifier.device_info();
        guard.notifier = notifier;
        guard.snapshot()
    };
    emit_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn watch_connect(app: AppHandle, state: State<'_, AppState>) -> Result<AppSnapshot, String> {
    let (driver_kind, latency_ms, simulate_failure, connecting_snap) = {
        let mut guard = state.inner.lock().await;
        guard.watch.state = WatchConnectionState::Connecting;
        guard.watch.last_error = None;
        (
            guard.watch.driver,
            guard.settings.mock_latency_ms,
            guard.settings.mock_simulate_failure,
            guard.snapshot(),
        )
    };
    emit_state(&app, &connecting_snap);

    let driver = create_notifier(driver_kind);
    let result = driver.connect(latency_ms, simulate_failure).await;

    let snap = {
        let mut guard = state.inner.lock().await;
        match result {
            Ok(info) => {
                guard.watch = info;
                guard.push_watch_log(
                    "连接状态".into(),
                    "已建立手表提醒通道".into(),
                    true,
                    latency_ms,
                    "设备已连接并就绪".into(),
                );
            }
            Err(err) => {
                guard.watch.state = WatchConnectionState::Error;
                guard.watch.last_error = Some(err.clone());
                guard.push_watch_log(
                    "连接失败".into(),
                    "未能连接手表".into(),
                    false,
                    latency_ms,
                    err,
                );
            }
        }
        guard.snapshot()
    };
    emit_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn watch_disconnect(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSnapshot, String> {
    let driver_kind = {
        let guard = state.inner.lock().await;
        guard.watch.driver
    };
    let driver = create_notifier(driver_kind);
    let info = driver.disconnect().await;

    let snap = {
        let mut guard = state.inner.lock().await;
        guard.watch = info;
        guard.push_watch_log(
            "连接状态".into(),
            "已断开手表连接".into(),
            true,
            0,
            "手动断开连接".into(),
        );
        guard.snapshot()
    };
    emit_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn watch_send_test(
    app: AppHandle,
    state: State<'_, AppState>,
    title: Option<String>,
    body: Option<String>,
) -> Result<AppSnapshot, String> {
    let phase = {
        let guard = state.inner.lock().await;
        guard.timer.phase
    };
    let title = title
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "FocusBreak".to_string());
    let body = body
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "站起来喝口水，让眼睛放松 20 秒".to_string());

    let _ = dispatch_watch_notification(&app, &state, title, body, phase).await;
    Ok(state.snapshot().await)
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSnapshot, String> {
    let snap = {
        let mut guard = state.inner.lock().await;
        guard.settings = settings;
        save_config_to_disk(&app, &guard);
        guard.snapshot()
    };
    emit_state(&app, &snap);
    Ok(snap)
}

#[tauri::command]
pub async fn open_main_window(app: AppHandle) -> Result<(), String> {
    hide_tray_popover(&app);
    show_main_window(&app);
    Ok(())
}

#[tauri::command]
pub async fn hide_tray_window(app: AppHandle) -> Result<(), String> {
    hide_tray_popover(&app);
    Ok(())
}

#[tauri::command]
pub async fn quit_app(app: AppHandle) -> Result<(), String> {
    app.exit(0);
    Ok(())
}
