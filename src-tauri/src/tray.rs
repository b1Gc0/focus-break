use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

use crate::state::{AppSnapshot, TimerStatus};
use crate::timer::{dispatch_watch_notification, emit_state, handle_phase_completed, AppState};
use crate::windows::{show_main_window, toggle_tray_popover};

pub const TRAY_ID: &str = "main-tray";

fn format_mm_ss(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

pub fn update_tray_tooltip(app: &AppHandle, snapshot: &AppSnapshot) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let status_text = match snapshot.timer.status {
            TimerStatus::Running => "进行中",
            TimerStatus::Paused => "已暂停",
            TimerStatus::Idle => "就绪",
        };
        let tip = format!(
            "FocusBreak · {} {} ({})",
            snapshot.timer.timer_phase_label(),
            format_mm_ss(snapshot.timer.remaining_seconds),
            status_text
        );
        let _ = tray.set_tooltip(Some(tip));
    }
}

trait TimerLabelExt {
    fn timer_phase_label(&self) -> &'static str;
}

impl TimerLabelExt for crate::state::TimerEngine {
    fn timer_phase_label(&self) -> &'static str {
        self.phase.label_zh()
    }
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "tray_show_main", "打开主窗口", true, None::<&str>)?;
    let toggle_item = MenuItem::with_id(app, "tray_toggle_timer", "开始 / 暂停", true, None::<&str>)?;
    let skip_item = MenuItem::with_id(app, "tray_skip_phase", "跳过当前阶段", true, None::<&str>)?;
    let test_watch_item =
        MenuItem::with_id(app, "tray_test_watch", "发送测试手表提醒", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "tray_quit", "退出 FocusBreak", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &show_item,
            &toggle_item,
            &skip_item,
            &test_watch_item,
            &sep,
            &quit_item,
        ],
    )?;

    let icon = Image::from_bytes(include_bytes!("../icons/tray.png"))?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("FocusBreak · 专注与休息提醒")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            match id {
                "tray_show_main" => show_main_window(app),
                "tray_toggle_timer" => {
                    let app_handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let state = app_handle.state::<AppState>().inner().clone();
                        let snap = {
                            let mut guard = state.inner.lock().await;
                            match guard.timer.status {
                                TimerStatus::Running => guard.timer.pause(),
                                TimerStatus::Idle | TimerStatus::Paused => guard.timer.start(),
                            }
                            guard.snapshot()
                        };
                        emit_state(&app_handle, &snap);
                    });
                }
                "tray_skip_phase" => {
                    let app_handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let state = app_handle.state::<AppState>().inner().clone();
                        let (outcome, snap) = {
                            let mut guard = state.inner.lock().await;
                            let settings = guard.settings.clone();
                            let outcome = guard.timer.skip(&settings);
                            (outcome, guard.snapshot())
                        };
                        emit_state(&app_handle, &snap);
                        handle_phase_completed(&app_handle, &state, outcome).await;
                    });
                }
                "tray_test_watch" => {
                    let app_handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let state = app_handle.state::<AppState>().inner().clone();
                        let phase = {
                            let guard = state.inner.lock().await;
                            guard.timer.phase
                        };
                        let _ = dispatch_watch_notification(
                            &app_handle,
                            &state,
                            "FocusBreak".into(),
                            "来自系统托盘的测试提醒".into(),
                            phase,
                        )
                        .await;
                    });
                }
                "tray_quit" => {
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                toggle_tray_popover(tray.app_handle(), Some(rect));
            }
        })
        .build(app)?;

    Ok(())
}
