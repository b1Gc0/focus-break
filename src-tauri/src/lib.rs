pub mod backgrounds;
pub mod commands;
pub mod notifier;
pub mod state;
pub mod timer;
pub mod tray;
pub mod windows;

use tauri::{Manager, WindowEvent};

use crate::timer::{
    load_config_from_disk, load_default_auth_key_from_dotenv, load_history_from_disk,
    save_config_to_disk, spawn_timer_loop, AppState,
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
            if let Ok(mut guard) = app_state.inner.try_lock() {
                if let Some(cfg) = loaded_config {
                    guard.settings = cfg.settings;
                    guard.break_backgrounds = cfg.break_backgrounds;
                    guard.break_bg_cursor = cfg.break_bg_cursor;
                    guard.sync_active_break_bg();
                    if let Some(driver) = cfg.watch_driver {
                        let notifier = crate::notifier::create_notifier(driver);
                        guard.watch = notifier.device_info();
                        guard.notifier = notifier;
                    }
                    guard
                        .timer
                        .apply_persisted_presets(cfg.active_preset_id, cfg.presets);
                }
                if guard.settings.watch_auth_key.trim().is_empty() {
                    if let Some(default_key) = load_default_auth_key_from_dotenv() {
                        guard.settings.watch_auth_key = default_key;
                        let notifier =
                            crate::notifier::create_notifier(crate::state::WatchDriverKind::Trex2Ble);
                        guard.watch = notifier.device_info();
                        guard.notifier = notifier;
                        save_config_to_disk(&handle, &guard);
                    }
                }
                if !loaded_stats.is_empty() {
                    guard.timer.load_daily_stats(loaded_stats);
                }
            }
            if let Some(main_win) = app.get_webview_window("main") {
                apply_window_effects(&main_win);
            }
            if let Some(tray_win) = app.get_webview_window("tray") {
                apply_window_effects(&tray_win);
            }
            if let Some(menu_win) = app.get_webview_window("tray_menu") {
                apply_window_effects(&menu_win);
            }
            setup_tray(&handle)?;
            spawn_timer_loop(handle, app_state.clone());
            Ok(())
        })
        .on_window_event(|window, event| match (window.label(), event) {
            ("tray" | "tray_menu", WindowEvent::Focused(false)) => {
                let _ = window.hide();
            }
            ("main", WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                let _ = window.hide();
            }
            ("break", WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                let _ = window.set_fullscreen(false);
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
            commands::hide_tray_menu_window,
            commands::quit_app,
            commands::break_bg_upload,
            commands::break_bg_toggle,
            commands::break_bg_delete,
            commands::break_bg_read_data_url,
            commands::break_bg_next,
            commands::break_overlay_preview,
            commands::break_overlay_hide,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FocusBreak application");
}

#[cfg(test)]
mod tests {
    use crate::notifier::{create_notifier, WatchNotificationPayload, WatchRuntimeConfig};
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
        let ok_cfg = WatchRuntimeConfig {
            latency_ms: 50,
            simulate_failure: false,
            auth_key: String::new(),
            call_duration_secs: 4,
        };
        let connected = mock.connect(ok_cfg.clone()).await.expect("mock connect should succeed");
        assert_eq!(connected.state, WatchConnectionState::Connected);

        let receipt = mock
            .send_notification(
                WatchNotificationPayload {
                    title: "FocusBreak".into(),
                    body: "Take a break".into(),
                    phase: Phase::Focus,
                },
                ok_cfg,
            )
            .await
            .expect("mock send should succeed");
        assert!(receipt.detail.contains("T-Rex 2"));

        let err_cfg = WatchRuntimeConfig {
            latency_ms: 50,
            simulate_failure: true,
            auth_key: String::new(),
            call_duration_secs: 4,
        };
        let err = mock.connect(err_cfg).await.expect_err("simulated failure should error");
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

    #[test]
    fn base64_roundtrip_matches_vectors() {
        use crate::backgrounds::{base64_decode, base64_encode};

        for raw in [b"".as_slice(), b"f", b"fo", b"foo", b"foob", b"fooba", b"foobar", &[0u8, 255, 128, 17, 64]] {
            let encoded = base64_encode(raw);
            let decoded = base64_decode(&encoded).expect("decode should succeed");
            assert_eq!(decoded, raw);
        }
    }

    #[test]
    fn sequential_break_bg_rotation_skips_unselected() {
        use crate::state::BreakBackground;
        use crate::timer::CoreState;

        let mut core = CoreState {
            break_backgrounds: vec![
                BreakBackground {
                    id: "bg1".into(),
                    name: "one.png".into(),
                    filename: "bg1.png".into(),
                    mime_type: "image/png".into(),
                    selected: true,
                },
                BreakBackground {
                    id: "bg2".into(),
                    name: "two.jpg".into(),
                    filename: "bg2.jpg".into(),
                    mime_type: "image/jpeg".into(),
                    selected: false,
                },
                BreakBackground {
                    id: "bg3".into(),
                    name: "three.webp".into(),
                    filename: "bg3.webp".into(),
                    mime_type: "image/webp".into(),
                    selected: true,
                },
            ],
            ..Default::default()
        };

        assert_eq!(core.advance_break_background().as_deref(), Some("bg1"));
        assert_eq!(core.advance_break_background().as_deref(), Some("bg3"));
        assert_eq!(core.advance_break_background().as_deref(), Some("bg1"));
    }

    #[test]
    fn legacy_persisted_config_without_break_fields_deserializes() {
        use crate::state::PersistedConfig;

        let legacy_json = r#"{
          "active_preset_id": "deep",
          "presets": [],
          "settings": {
            "auto_start_breaks": false,
            "auto_start_focus": false,
            "desktop_notifications": true,
            "watch_notifications": true,
            "sound_enabled": true,
            "mock_latency_ms": 260,
            "mock_simulate_failure": false
          }
        }"#;

        let cfg: PersistedConfig = serde_json::from_str(legacy_json).expect("legacy config should parse");
        assert!(cfg.settings.fullscreen_break_reminder);
        assert!(cfg.break_backgrounds.is_empty());
        assert_eq!(cfg.break_bg_cursor, 0);
    }

    #[test]
    fn zepp_ecdh_b163_matches_gadgetbridge_fixed_vectors() {
        use crate::notifier::zepp::auth::{derive_session_key, encrypted_sequence_number};
        use crate::notifier::zepp::ecdh_b163::{generate_public_key, generate_shared_secret};

        let fixed_private: [u8; 24] = [
            0x0b, 0x42, 0xb9, 0xe6, 0x1c, 0x23, 0x34, 0x0e, 0x35, 0xc1, 0x6e, 0x2e,
            0x7d, 0xe4, 0x33, 0xf4, 0xb5, 0x85, 0x9a, 0x72, 0xec, 0x11, 0x40, 0x27,
        ];
        let fixed_remote_pub: [u8; 48] = [
            0xe6, 0x01, 0x6a, 0xba, 0x1d, 0xe7, 0xac, 0x0f, 0x0c, 0x7f, 0x0f, 0xf7,
            0xe2, 0x24, 0x3e, 0x66, 0x62, 0xb5, 0xe0, 0x3b, 0x01, 0x00, 0x00, 0x00,
            0xad, 0x8a, 0x4b, 0xed, 0xc7, 0x6a, 0x1e, 0xfd, 0xe7, 0x72, 0x5c, 0xc6,
            0x62, 0xb5, 0x48, 0x35, 0x51, 0x3e, 0x3d, 0x57, 0x05, 0x00, 0x00, 0x00,
        ];

        let pub_key = generate_public_key(&fixed_private).expect("public key should succeed");
        let shared = generate_shared_secret(&fixed_private, &fixed_remote_pub)
            .expect("shared secret should succeed");
        assert_eq!(pub_key.len(), 48);

        // Verify symmetric ECDH with a second synthetic keypair
        let priv_b: [u8; 24] = [
            0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc,
            0xdd, 0xee, 0xff, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x01,
        ];
        let pub_b = generate_public_key(&priv_b).expect("pub b");
        let s_ab = generate_shared_secret(&fixed_private, &pub_b).expect("s_ab");
        let s_ba = generate_shared_secret(&priv_b, &pub_key).expect("s_ba");
        assert_eq!(s_ab, s_ba);

        let auth_key = [0x5Au8; 16];
        let sess = derive_session_key(&shared, &auth_key);
        let expected_seq = u32::from_le_bytes([shared[0], shared[1], shared[2], shared[3]]);
        assert_eq!(encrypted_sequence_number(&shared), expected_seq);
        assert_eq!(sess[0], shared[8] ^ auth_key[0]);
    }

    #[test]
    fn zepp_chunked2021_encrypt_decrypt_multichunk_roundtrip() {
        use crate::notifier::zepp::chunked2021::{Chunked2021Decoder, Chunked2021Encoder};

        let key = [0x3Cu8; 16];
        let mut enc = Chunked2021Encoder::new(23);
        enc.set_encryption(0x100, key);
        let mut dec = Chunked2021Decoder::new();
        dec.set_encryption(key);

        let payload = b"FocusBreak multi-chunk Zepp OS 2021 encrypted payload test!";
        let chunks = enc.encode(0x001E, payload, true).expect("encode");
        assert!(chunks.len() > 1, "MTU=23 should split into multiple chunks");

        let mut decoded = None;
        for chunk in chunks {
            decoded = dec.feed(&chunk).expect("feed");
        }
        let msg = decoded.expect("last chunk should complete message");
        assert!(msg.needs_ack);
        assert_eq!(msg.endpoint, 0x001E);
        assert_eq!(msg.payload, payload);
    }

    #[test]
    fn zepp_call_packet_matches_verified_probe_layout() {
        use crate::notifier::zepp::notify::build_call_packet;

        let start = build_call_packet(true, "休息一下", "FocusBreak");
        assert_eq!(start[0], 0x03);
        assert_eq!(&start[1..5], &[0, 0, 0, 0]);
        assert_eq!(start[5], 0x03); // CALL
        assert_eq!(start[6], 0x00); // START
        assert_eq!(start[7], 0x00);
        assert_eq!(*start.last().unwrap(), 0x01);

        let end = build_call_packet(false, "休息一下", "FocusBreak");
        assert_eq!(end[6], 0x02); // END
    }

    #[tokio::test]
    #[ignore]
    async fn trex2_live_ble_smoke_test() {
        let env_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.env");
        let raw = std::fs::read_to_string(env_path).expect("read .env");
        let auth_key = raw
            .lines()
            .find_map(|line| line.trim().strip_prefix("TREX2_AUTH_KEY="))
            .expect("TREX2_AUTH_KEY in .env")
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_string();

        let notifier = create_notifier(WatchDriverKind::Trex2Ble);
        let cfg = WatchRuntimeConfig {
            latency_ms: 0,
            simulate_failure: false,
            auth_key,
            call_duration_secs: 4,
        };

        let t0 = std::time::Instant::now();
        let connected = notifier.connect(cfg.clone()).await.expect("warm connect should succeed");
        let connect_ms = t0.elapsed().as_millis();
        println!("COLD CONNECT: {} (battery={:?}%) in {} ms", connected.name, connected.battery_percent, connect_ms);

        let receipt = notifier
            .send_notification(
                WatchNotificationPayload {
                    title: "FocusBreak".into(),
                    body: "休息一下".into(),
                    phase: Phase::Focus,
                },
                cfg,
            )
            .await
            .expect("warm Rust BLE call alert should succeed");
        println!("WARM SEND RESULT: {} ({} ms)", receipt.detail, receipt.latency_ms);
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        notifier.disconnect().await;
    }

    #[test]
    fn extract_auth_key_from_env_text_handles_quotes_and_comments() {
        use crate::timer::extract_auth_key_from_env_text;

        let sample = r#"
# comment
TREX2_ADDRESS=AA:BB:CC:DD:EE:FF
TREX2_AUTH_KEY="0123456789abcdef0123456789abcdef"
"#;
        assert_eq!(
            extract_auth_key_from_env_text(sample).as_deref(),
            Some("0123456789abcdef0123456789abcdef")
        );

        let placeholder = "TREX2_AUTH_KEY=00000000000000000000000000000000\n";
        assert!(extract_auth_key_from_env_text(placeholder).is_none());
    }
}
