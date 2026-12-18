pub mod commands;
pub mod notifier;
pub mod state;
pub mod timer;
pub mod tray;
pub mod windows;

use tauri::{Manager, WindowEvent};

use crate::timer::{
    load_config_from_disk, load_history_from_disk, spawn_timer_loop, AppState,
};
use crate::tray::setup_tray;
use crate::windows::apply_window_effects;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_state = AppState::new();

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .manage(app_state.clone())
        .setup(move |app| {
            let handle = app.handle().clone();
            let loaded_stats = load_history_from_disk(&handle);
            let loaded_config = load_config_from_disk(&handle);
            if !loaded_stats.is_empty() || loaded_config.is_some() {
                if let Ok(mut guard) = app_state.inner.try_lock() {
                    if let Some(cfg) = loaded_config {
                        guard.settings = cfg.settings;
                        guard
                            .timer
                            .apply_persisted_presets(cfg.active_preset_id, cfg.presets);
                    }
                    if !loaded_stats.is_empty() {
                        guard.timer.load_daily_stats(loaded_stats);
                    }
                }
            }
            if let Some(main_win) = app.get_webview_window("main") {
                apply_window_effects(&main_win);
            }
            if let Some(tray_win) = app.get_webview_window("tray") {
                apply_window_effects(&tray_win);
            }
            setup_tray(&handle)?;
            spawn_timer_loop(handle, app_state.clone());
            Ok(())
        })
        .on_window_event(|window, event| match (window.label(), event) {
            ("tray", WindowEvent::Focused(false)) => {
                let _ = window.hide();
            }
            ("main", WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                let _ = window.hide();
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_state,
            commands::timer_start,
            commands::timer_pause,
            commands::timer_reset,
            commands::timer_skip,
            commands::timer_select_phase,
            commands::timer_select_preset,
            commands::timer_set_custom_durations,
            commands::watch_set_driver,
            commands::watch_connect,
            commands::watch_disconnect,
            commands::watch_send_test,
            commands::update_settings,
            commands::open_main_window,
            commands::hide_tray_window,
            commands::quit_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FocusBreak application");
}

#[cfg(test)]
mod tests {
    use crate::notifier::{create_notifier, WatchNotificationPayload};
    use crate::state::{
        AppSettings, Phase, TimerEngine, TimerStatus, WatchConnectionState, WatchDriverKind,
    };

    #[test]
    fn timer_transitions_cycle_correctly() {
        let mut engine = TimerEngine::default();
        let settings = AppSettings::default();
        engine.set_custom_durations(1, 1, 2);
        let cycles = engine.active_preset().cycles_before_long_break;

        // Default deep preset uses 3 focus sessions: 2 short breaks, then 1 long break
        for round in 1..=cycles {
            assert_eq!(engine.phase, Phase::Focus);
            engine.start();
            // 1 minute = 60s -> 59 ticks stay in Focus, 60th finishes
            for _ in 0..59 {
                assert!(engine.tick(&settings).is_none());
            }
            let done = engine.tick(&settings).expect("focus should finish on 60th tick");
            assert_eq!(done.completed_phase, Phase::Focus);
            let expected_break = if round < cycles {
                Phase::ShortBreak
            } else {
                Phase::LongBreak
            };
            assert_eq!(done.next_phase, expected_break);
            assert_eq!(engine.phase, expected_break);
            assert_eq!(engine.status, TimerStatus::Idle);

            // Skip break back to Focus
            let skipped = engine.skip(&settings);
            assert_eq!(skipped.next_phase, Phase::Focus);
        }

        assert_eq!(engine.total_focus_sessions_today, cycles);
        assert_eq!(engine.total_focus_minutes_today, cycles);
        assert_eq!(engine.daily_stats.len(), 1);
        assert_eq!(engine.daily_stats[0].sessions, cycles);
        assert_eq!(engine.daily_stats[0].minutes, cycles);
    }

    #[test]
    fn pause_and_reset_preserve_invariants() {
        let mut engine = TimerEngine::default();
        let settings = AppSettings::default();
        engine.start();
        assert!(engine.tick(&settings).is_none());
        assert_eq!(engine.remaining_seconds, 45 * 60 - 1);

        engine.pause();
        assert_eq!(engine.status, TimerStatus::Paused);
        assert!(engine.tick(&settings).is_none());
        assert_eq!(engine.remaining_seconds, 45 * 60 - 1);

        engine.reset();
        assert_eq!(engine.status, TimerStatus::Idle);
        assert_eq!(engine.remaining_seconds, 45 * 60);
    }

    #[tokio::test]
    async fn mock_notifier_connect_send_and_failure_simulation() {
        let mock = create_notifier(WatchDriverKind::Mock);
        let connected = mock.connect(50, false).await.expect("mock connect should succeed");
        assert_eq!(connected.state, WatchConnectionState::Connected);

        let receipt = mock
            .send_notification(
                WatchNotificationPayload {
                    title: "FocusBreak".into(),
                    body: "Take a break".into(),
                    phase: Phase::Focus,
                },
                50,
                false,
            )
            .await
            .expect("mock send should succeed");
        assert!(receipt.detail.contains("T-Rex 2"));

        let err = mock.connect(50, true).await.expect_err("simulated failure should error");
        assert!(!err.is_empty());
    }

    #[test]
    fn persisted_presets_restore_custom_durations() {
        let mut engine = TimerEngine::default();
        let mut presets = crate::state::TimerPreset::defaults();
        presets[0].focus_minutes = 50;
        presets[0].short_break_minutes = 12;
        presets[0].long_break_minutes = 25;

        engine.apply_persisted_presets("deep".into(), presets);
        assert_eq!(engine.active_preset_id, "deep");
        assert_eq!(engine.remaining_seconds, 50 * 60);
        assert_eq!(engine.total_seconds, 50 * 60);
    }

    #[test]
    fn portable_mode_detects_flag_next_to_exe() {
        use crate::timer::resolve_portable_dir_from_exe_dir;

        let dir = std::env::temp_dir().join(format!(
            "focus_break_portable_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");

        assert!(resolve_portable_dir_from_exe_dir(&dir).is_none());

        std::fs::write(dir.join("portable.flag"), b"portable").expect("write portable.flag");
        let detected = resolve_portable_dir_from_exe_dir(&dir);
        assert_eq!(detected, Some(dir.join("data")));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
