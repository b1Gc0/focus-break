use tauri::{AppHandle, Manager, PhysicalPosition, Rect, WebviewWindow};

pub fn apply_window_effects(window: &WebviewWindow) {
    #[cfg(target_os = "windows")]
    {
        let _ = window;
    }
    #[cfg(target_os = "macos")]
    {
        use tauri::window::{Effect, EffectsBuilder};
        let effects = EffectsBuilder::new().effects([Effect::HudWindow]).build();
        let _ = window.set_effects(effects);
    }
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.unminimize();
        let _ = main_win.show();
        let _ = main_win.set_focus();
    }
}

pub fn hide_tray_popover(app: &AppHandle) {
    if let Some(tray_win) = app.get_webview_window("tray") {
        let _ = tray_win.hide();
    }
}

pub fn toggle_tray_popover(app: &AppHandle, icon_rect: Option<Rect>) {
    let Some(tray_win) = app.get_webview_window("tray") else {
        return;
    };

    if tray_win.is_visible().unwrap_or(false) {
        let _ = tray_win.hide();
        return;
    }

    position_tray_popover(&tray_win, icon_rect);
    let _ = tray_win.show();
    let _ = tray_win.set_focus();
}

fn position_tray_popover(tray_win: &WebviewWindow, icon_rect: Option<Rect>) {
    let win_size = match tray_win.outer_size() {
        Ok(size) => size,
        Err(_) => return,
    };

    let monitor = tray_win
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| tray_win.primary_monitor().ok().flatten());

    let Some(monitor) = monitor else {
        return;
    };

    let scale = monitor.scale_factor();
    let work_area = monitor.work_area();
    let wa_left = work_area.position.x;
    let wa_top = work_area.position.y;
    let wa_right = wa_left + work_area.size.width as i32;
    let wa_bottom = wa_top + work_area.size.height as i32;
    let margin = (10.0 * scale).round() as i32;

    let (target_x, target_y) = if let Some(rect) = icon_rect {
        let icon_pos = rect.position.to_physical::<i32>(scale);
        let icon_size = rect.size.to_physical::<i32>(scale);
        let center_x = icon_pos.x + icon_size.width / 2;
        let x = center_x - (win_size.width as i32) / 2;
        let y = if icon_pos.y > wa_top + (work_area.size.height as i32) / 2 {
            // Taskbar at bottom: float cleanly above taskbar
            wa_bottom - (win_size.height as i32) - margin
        } else {
            // Taskbar / menu bar at top
            wa_top + margin
        };
        (x, y)
    } else {
        (
            wa_right - (win_size.width as i32) - margin,
            wa_bottom - (win_size.height as i32) - margin,
        )
    };

    let clamped_x = target_x.clamp(wa_left + margin, (wa_right - win_size.width as i32 - margin).max(wa_left + margin));
    let clamped_y = target_y.clamp(wa_top + margin, (wa_bottom - win_size.height as i32 - margin).max(wa_top + margin));

    let _ = tray_win.set_position(PhysicalPosition::new(clamped_x, clamped_y));
}
