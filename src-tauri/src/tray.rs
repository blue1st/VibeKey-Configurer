use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::driver::{DeviceDriver, DeviceSnapshot, DriverCommand};
use crate::engine::{ActiveContext, GestureEngine};

pub const TRAY_ID: &str = "main-tray";

pub fn build_tray(
    app: &AppHandle,
    driver: DeviceDriver,
    engine: GestureEngine,
) -> tauri::Result<TrayIcon> {
    let icon = Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    let snap = driver.snapshot();
    let (ctx, layers) = engine.get_context_and_layers();
    let menu = build_tray_menu(app, &snap, &ctx, &layers)?;
    let title = format_tray_title(&snap);

    let driver_for_menu = driver.clone();
    let engine_for_menu = engine.clone();

    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(icon)
        .title(&title)
        .tooltip("VibeKey Configurer — Ulanzi AU05")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .on_menu_event(move |app, event| {
            let id = event.id().as_ref().to_string();
            match id.as_str() {
                "show" => show_main_window(app),
                "toggle_host" => {
                    let drv = driver_for_menu.clone();
                    let eng = engine_for_menu.clone();
                    std::thread::spawn(move || {
                        let next = !drv.snapshot().host_control_enabled;
                        let mut cfg = eng.get_config();
                        cfg.settings.host_control_enabled = next;
                        let _ = crate::config::save_config(&cfg);
                        eng.update_config(cfg);
                        let _ = drv.send_sync(|tx| DriverCommand::SetHostControl(next, tx));
                    });
                }
                "resume_keepalive" => {
                    let drv = driver_for_menu.clone();
                    std::thread::spawn(move || {
                        let _ = drv.send_sync(|tx| DriverCommand::ResumeKeepalive(tx));
                    });
                }
                "quit" => {
                    driver_for_menu.shutdown();
                    app.exit(0);
                }
                other if other.starts_with("layer:") => {
                    let layer_id = other["layer:".len()..].to_string();
                    let eng = engine_for_menu.clone();
                    std::thread::spawn(move || {
                        eng.set_manual_layer(&layer_id);
                    });
                }
                _ => {}
            }
        })
        .build(app)?;

    Ok(tray)
}

/// Safely schedule tray title & menu update on the macOS main thread without blocking the caller.
pub fn update_tray(
    app: &AppHandle,
    snap: DeviceSnapshot,
    ctx: ActiveContext,
    layers: Vec<(String, String)>,
) {
    let app_handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(tray) = app_handle.tray_by_id(TRAY_ID) {
            let title = format_tray_title(&snap);
            let _ = tray.set_title(Some(title));
            if let Ok(menu) = build_tray_menu(&app_handle, &snap, &ctx, &layers) {
                let _ = tray.set_menu(Some(menu));
            }
        }
    });
}

fn format_tray_title(snap: &DeviceSnapshot) -> String {
    if !snap.dongle_connected {
        return " --".into();
    }
    if !snap.device_online {
        return " zzz".into();
    }
    match &snap.battery {
        Some(bat) => {
            if bat.charging {
                format!(" ⚡{}%", bat.percent)
            } else {
                format!(" {}%", bat.percent)
            }
        }
        None => " ON".into(),
    }
}

fn build_tray_menu(
    app: &AppHandle,
    snap: &DeviceSnapshot,
    ctx: &ActiveContext,
    layers: &[(String, String)],
) -> tauri::Result<Menu<tauri::Wry>> {
    let status_text = if !snap.dongle_connected {
        "AU05: Dongle Disconnected".to_string()
    } else if !snap.device_online {
        "AU05: Sleeping / Offline".to_string()
    } else if let Some(b) = &snap.battery {
        let chg = if b.charging { " (Charging)" } else { "" };
        format!("AU05: Online • {}%{} ({}mV)", b.percent, chg, b.voltage_mv)
    } else {
        "AU05: Online".to_string()
    };

    let status_item = MenuItem::with_id(app, "status", status_text, false, None::<&str>)?;
    let layer_info = MenuItem::with_id(
        app,
        "layer_info",
        format!("Active Layer: {}", ctx.effective_layer_name),
        false,
        None::<&str>,
    )?;

    let layer_sub = Submenu::with_id(app, "layers_sub", "Switch Layer", true)?;
    for (id, name) in layers {
        let prefix = if id == &ctx.effective_layer_id {
            "✓ "
        } else {
            "   "
        };
        let item = MenuItem::with_id(
            app,
            format!("layer:{id}"),
            format!("{prefix}{name}"),
            true,
            None::<&str>,
        )?;
        layer_sub.append(&item)?;
    }

    let host_label = if snap.host_control_enabled {
        if snap.idle_paused {
            "Host Control: Paused (Idle)"
        } else {
            "Host Control: ON (Disable)"
        }
    } else {
        "Host Control: OFF (Enable)"
    };
    let toggle_host = MenuItem::with_id(app, "toggle_host", host_label, true, None::<&str>)?;
    let resume_item = MenuItem::with_id(
        app,
        "resume_keepalive",
        "Resume Host Control Now",
        snap.idle_paused,
        None::<&str>,
    )?;

    let show_item = MenuItem::with_id(app, "show", "Open Configurer…", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit VibeKey Configurer", true, None::<&str>)?;

    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let sep3 = PredefinedMenuItem::separator(app)?;

    Menu::with_items(
        app,
        &[
            &status_item,
            &layer_info,
            &sep1,
            &layer_sub,
            &toggle_host,
            &resume_item,
            &sep2,
            &show_item,
            &sep3,
            &quit_item,
        ],
    )
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}
