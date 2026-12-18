use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::{
    image::Image,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle,
};

use crate::state::{AppSnapshot, TimerStatus};
use crate::windows::{show_main_window, toggle_tray_menu, toggle_tray_popover};

pub const TRAY_ID: &str = "main-tray";

static LEFT_CLICK_GEN: AtomicU64 = AtomicU64::new(0);
static LAST_DBL_CLICK_MS: AtomicU64 = AtomicU64::new(0);

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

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
            snapshot.timer.phase.label_zh(),
            format_mm_ss(snapshot.timer.remaining_seconds),
            status_text
        );
        let _ = tray.set_tooltip(Some(tip));
    }
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let icon = Image::from_bytes(include_bytes!("../icons/tray.png"))?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("FocusBreak · 专注与休息提醒")
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            let app = tray.app_handle().clone();
            match event {
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => {
                    LEFT_CLICK_GEN.fetch_add(1, Ordering::SeqCst);
                    LAST_DBL_CLICK_MS.store(now_millis(), Ordering::SeqCst);
                    show_main_window(&app);
                }
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    rect,
                    ..
                } => {
                    let now = now_millis();
                    let last_dbl = LAST_DBL_CLICK_MS.load(Ordering::SeqCst);
                    if now.saturating_sub(last_dbl) < 350 {
                        return;
                    }
                    let gen = LEFT_CLICK_GEN.fetch_add(1, Ordering::SeqCst) + 1;
                    tauri::async_runtime::spawn(async move {
                        tokio::time::sleep(Duration::from_millis(185)).await;
                        if LEFT_CLICK_GEN.load(Ordering::SeqCst) == gen {
                            toggle_tray_popover(&app, Some(rect));
                        }
                    });
                }
                TrayIconEvent::Click {
                    button: MouseButton::Right,
                    button_state: MouseButtonState::Up,
                    rect,
                    ..
                } => {
                    LEFT_CLICK_GEN.fetch_add(1, Ordering::SeqCst);
                    toggle_tray_menu(&app, Some(rect));
                }
                _ => {}
            }
        })
        .build(app)?;

    Ok(())
}
