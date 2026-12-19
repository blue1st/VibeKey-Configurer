pub mod config;
pub mod driver;
pub mod engine;
pub mod hooks;
pub mod macos;
pub mod protocol;
pub mod tray;
pub mod updater;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};

use crate::config::AppConfig;
use crate::driver::{DeviceDriver, DeviceSnapshot, DriverCommand, MicNrSettings, PacketLogEntry};
use crate::engine::{ActionFiredEvent, ActiveContext, GestureEngine};
use crate::hooks::{AntigravityHooksStatus, ClaudeHooksStatus, HookManager, HookStatus};
use crate::macos::{PermissionStatus, RunningAppInfo};
use crate::protocol::frames::{OnboardKeyEntry, RawKeyNotice};
use crate::protocol::hid_codes;
use crate::updater::{UpdateManager, UpdateStatus};

pub struct AppState {
    pub driver: DeviceDriver,
    pub engine: GestureEngine,
    pub hooks: HookManager,
    pub updater: UpdateManager,
    pub packet_logs: Arc<Mutex<Vec<PacketLogEntry>>>,
    pub action_logs: Arc<Mutex<Vec<ActionFiredEvent>>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct KeyCatalogItem {
    pub name: &'static str,
    pub label: &'static str,
    pub hid_usage: u8,
    pub is_modifier: bool,
}

async fn run_driver_cmd<T, F>(driver: DeviceDriver, build: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(std::sync::mpsc::Sender<Result<T, String>>) -> DriverCommand + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || driver.send_sync(build))
        .await
        .map_err(|e| format!("Task join error: {e}"))?
}

#[tauri::command]
fn get_device_snapshot(state: State<'_, AppState>) -> DeviceSnapshot {
    state.driver.snapshot()
}

#[tauri::command]
async fn refresh_device(state: State<'_, AppState>) -> Result<DeviceSnapshot, String> {
    run_driver_cmd(state.driver.clone(), |tx| DriverCommand::RefreshAll(tx)).await
}

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.engine.get_config()
}

#[tauri::command]
async fn save_app_config(
    state: State<'_, AppState>,
    new_config: AppConfig,
) -> Result<ActiveContext, String> {
    let prev_host = state.engine.get_config().settings.host_control_enabled;
    let next_host = new_config.settings.host_control_enabled;
    let next_idle = new_config.settings.idle_pause_seconds;
    let next_hooks = new_config.hooks.clone();
    let next_auto_update = new_config.settings.auto_check_updates;

    config::save_config(&new_config)?;
    state.engine.update_config(new_config);
    state.driver.set_idle_pause_seconds(next_idle);
    state.hooks.update_config(next_hooks);
    state.updater.set_auto_check_enabled(next_auto_update);

    if prev_host != next_host {
        let _ = run_driver_cmd(state.driver.clone(), move |tx| {
            DriverCommand::SetHostControl(next_host, tx)
        })
        .await;
    }

    Ok(state.engine.get_context())
}

#[tauri::command]
fn get_active_context(state: State<'_, AppState>) -> ActiveContext {
    state.engine.get_context()
}

#[tauri::command]
fn set_active_layer(state: State<'_, AppState>, layer_id: String) -> ActiveContext {
    state.engine.set_manual_layer(&layer_id);
    state.engine.get_context()
}

#[tauri::command]
async fn set_host_control(state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    let mut cfg = state.engine.get_config();
    cfg.settings.host_control_enabled = enabled;
    config::save_config(&cfg)?;
    state.engine.update_config(cfg);
    run_driver_cmd(state.driver.clone(), move |tx| {
        DriverCommand::SetHostControl(enabled, tx)
    })
    .await
}

#[tauri::command]
async fn resume_keepalive(state: State<'_, AppState>) -> Result<(), String> {
    run_driver_cmd(state.driver.clone(), |tx| {
        DriverCommand::ResumeKeepalive(tx)
    })
    .await
}

#[tauri::command]
async fn set_standby_time(state: State<'_, AppState>, seconds: u32) -> Result<(), String> {
    run_driver_cmd(state.driver.clone(), move |tx| {
        DriverCommand::SetStandbyTime(seconds, tx)
    })
    .await
}

#[tauri::command]
async fn set_sleep_time(state: State<'_, AppState>, seconds: u32) -> Result<(), String> {
    run_driver_cmd(state.driver.clone(), move |tx| {
        DriverCommand::SetSleepTime(seconds, tx)
    })
    .await
}

#[tauri::command]
async fn set_led_mode(state: State<'_, AppState>, mode: u8) -> Result<(), String> {
    run_driver_cmd(state.driver.clone(), move |tx| {
        DriverCommand::SetLedMode(mode, tx)
    })
    .await
}

#[tauri::command]
async fn set_led_brightness(state: State<'_, AppState>, level: u8) -> Result<(), String> {
    run_driver_cmd(state.driver.clone(), move |tx| {
        DriverCommand::SetLedBrightness(level, tx)
    })
    .await
}

#[tauri::command]
async fn set_led_types(
    state: State<'_, AppState>,
    types: [u8; 4],
    focus_index: u8,
) -> Result<(), String> {
    run_driver_cmd(state.driver.clone(), move |tx| {
        DriverCommand::SetLedTypes(types, focus_index, tx)
    })
    .await
}

#[tauri::command]
async fn set_indicator_breathe(state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    run_driver_cmd(state.driver.clone(), move |tx| {
        DriverCommand::SetIndicatorBreathe(enabled, tx)
    })
    .await
}

#[tauri::command]
async fn set_mic_enable(state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    run_driver_cmd(state.driver.clone(), move |tx| {
        DriverCommand::SetMicEnable(enabled, tx)
    })
    .await
}

#[tauri::command]
async fn set_mic_nr(state: State<'_, AppState>, settings: MicNrSettings) -> Result<(), String> {
    run_driver_cmd(state.driver.clone(), move |tx| {
        DriverCommand::SetMicNr(settings, tx)
    })
    .await
}

#[tauri::command]
async fn set_mic_ui_flick(state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    run_driver_cmd(state.driver.clone(), move |tx| {
        DriverCommand::SetMicUiFlick(enabled, tx)
    })
    .await
}

#[tauri::command]
async fn set_onboard_shortcut(
    state: State<'_, AppState>,
    index: u8,
    entries: Vec<OnboardKeyEntry>,
) -> Result<(), String> {
    run_driver_cmd(state.driver.clone(), move |tx| {
        DriverCommand::SetOnboardShortcut(index, entries, tx)
    })
    .await
}

#[tauri::command]
fn get_permissions() -> PermissionStatus {
    PermissionStatus {
        accessibility_trusted: macos::is_accessibility_trusted(),
    }
}

#[tauri::command]
fn request_accessibility_permission() -> PermissionStatus {
    PermissionStatus {
        accessibility_trusted: macos::prompt_accessibility_trust(),
    }
}

#[tauri::command]
fn open_privacy_settings(pane: String) -> Result<(), String> {
    macos::open_privacy_pane(&pane)
}

#[tauri::command]
fn list_running_apps() -> Vec<RunningAppInfo> {
    macos::running_apps()
}

#[tauri::command]
fn get_key_catalog() -> Vec<KeyCatalogItem> {
    hid_codes::KEY_DEFS
        .iter()
        .map(|k| KeyCatalogItem {
            name: k.name,
            label: k.label,
            hid_usage: k.hid_usage,
            is_modifier: k.is_modifier,
        })
        .collect()
}

#[tauri::command]
fn get_logs(state: State<'_, AppState>) -> (Vec<ActionFiredEvent>, Vec<PacketLogEntry>) {
    let actions = state.action_logs.lock().unwrap().clone();
    let packets = state.packet_logs.lock().unwrap().clone();
    (actions, packets)
}

#[tauri::command]
fn clear_logs(state: State<'_, AppState>) {
    state.action_logs.lock().unwrap().clear();
    state.packet_logs.lock().unwrap().clear();
}

#[tauri::command]
fn export_config_json(state: State<'_, AppState>) -> Result<String, String> {
    serde_json::to_string_pretty(&state.engine.get_config())
        .map_err(|e| format!("Failed to export JSON: {e}"))
}

#[tauri::command]
fn import_config_json(state: State<'_, AppState>, json: String) -> Result<AppConfig, String> {
    let cfg: AppConfig =
        serde_json::from_str(&json).map_err(|e| format!("Invalid config JSON: {e}"))?;
    if cfg.layers.is_empty() {
        return Err("Config must contain at least one layer".into());
    }
    config::save_config(&cfg)?;
    state.hooks.update_config(cfg.hooks.clone());
    state.engine.update_config(cfg.clone());
    Ok(cfg)
}

#[tauri::command]
fn get_hook_status(state: State<'_, AppState>) -> HookStatus {
    state.hooks.status()
}

#[tauri::command]
async fn trigger_hook_state(
    state: State<'_, AppState>,
    state_name: String,
    leds: Option<[u8; 4]>,
    message: Option<String>,
    ttl_sec: Option<u32>,
) -> Result<HookStatus, String> {
    let hooks = state.hooks.clone();
    tauri::async_runtime::spawn_blocking(move || {
        hooks.apply_state(
            &state_name,
            leds,
            "ui-test".into(),
            message.unwrap_or_else(|| format!("UI テスト ({state_name})")),
            ttl_sec,
        )
    })
    .await
    .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
async fn clear_hook_state(state: State<'_, AppState>) -> Result<HookStatus, String> {
    let hooks = state.hooks.clone();
    tauri::async_runtime::spawn_blocking(move || hooks.clear_state("ui"))
        .await
        .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
fn get_claude_hooks_status() -> Result<ClaudeHooksStatus, String> {
    hooks::get_claude_hooks_status()
}

#[tauri::command]
fn install_claude_hooks(state: State<'_, AppState>) -> Result<ClaudeHooksStatus, String> {
    let port = state.engine.get_config().hooks.port;
    hooks::install_claude_hooks(port)
}

#[tauri::command]
fn uninstall_claude_hooks() -> Result<ClaudeHooksStatus, String> {
    hooks::uninstall_claude_hooks()
}

#[tauri::command]
fn get_antigravity_hooks_status() -> Result<AntigravityHooksStatus, String> {
    hooks::get_antigravity_hooks_status()
}

#[tauri::command]
fn install_antigravity_hooks(state: State<'_, AppState>) -> Result<AntigravityHooksStatus, String> {
    let port = state.engine.get_config().hooks.port;
    hooks::install_antigravity_hooks(port)
}

#[tauri::command]
fn uninstall_antigravity_hooks() -> Result<AntigravityHooksStatus, String> {
    hooks::uninstall_antigravity_hooks()
}

#[tauri::command]
fn get_update_status(state: State<'_, AppState>) -> UpdateStatus {
    state.updater.status()
}

#[tauri::command]
async fn check_for_updates(state: State<'_, AppState>) -> Result<UpdateStatus, String> {
    let updater = state.updater.clone();
    tauri::async_runtime::spawn_blocking(move || updater.check_now_blocking())
        .await
        .map_err(|e| format!("Task join error: {e}"))
}

#[tauri::command]
fn open_release_page(state: State<'_, AppState>, url: Option<String>) -> Result<(), String> {
    let target = url.unwrap_or_else(|| state.updater.status().release_url);
    macos::open_github_url(&target)
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter("info")
        .try_init()
        .ok();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            let app_handle: AppHandle = app.handle().clone();
            let initial_config = config::load_config();
            let initial_host_control = initial_config.settings.host_control_enabled;
            let initial_idle_pause = initial_config.settings.idle_pause_seconds;
            let initial_hooks_config = initial_config.hooks.clone();
            let start_minimized = initial_config.settings.start_minimized;
            let auto_check_updates = initial_config.settings.auto_check_updates;

            let rt_handle = tauri::async_runtime::handle().inner().clone();
            let engine = GestureEngine::new(initial_config, rt_handle.clone());

            let packet_logs: Arc<Mutex<Vec<PacketLogEntry>>> = Arc::new(Mutex::new(Vec::new()));
            let action_logs: Arc<Mutex<Vec<ActionFiredEvent>>> = Arc::new(Mutex::new(Vec::new()));
            let latest_snap = Arc::new(Mutex::new(DeviceSnapshot::default()));

            let app_for_snap = app_handle.clone();
            let engine_for_snap = engine.clone();
            let latest_snap_cb = latest_snap.clone();
            let on_snapshot = Arc::new(move |snap: DeviceSnapshot| {
                *latest_snap_cb.lock().unwrap() = snap.clone();
                let (ctx, layers) = engine_for_snap.get_context_and_layers();
                tray::update_tray(&app_for_snap, snap.clone(), ctx, layers);
                let _ = app_for_snap.emit("au05://status", &snap);
            });

            let hooks_slot: Arc<Mutex<Option<HookManager>>> = Arc::new(Mutex::new(None));
            let hooks_for_key = hooks_slot.clone();
            let app_for_key = app_handle.clone();
            let on_key = Arc::new(move |notice: RawKeyNotice| {
                if notice.pressed && !notice.control.is_rotation() {
                    if let Some(hm) = hooks_for_key.lock().unwrap().as_ref() {
                        hm.on_device_key_pressed();
                    }
                }
                let _ = app_for_key.emit("au05://key-event", &notice);
            });

            let app_for_pkt = app_handle.clone();
            let pkt_logs_cb = packet_logs.clone();
            let on_packet = Arc::new(move |entry: PacketLogEntry| {
                {
                    let mut logs = pkt_logs_cb.lock().unwrap();
                    logs.push(entry.clone());
                    if logs.len() > 200 {
                        let drain = logs.len() - 200;
                        logs.drain(0..drain);
                    }
                }
                let _ = app_for_pkt.emit("au05://packet-log", &entry);
            });

            let app_for_ctx = app_handle.clone();
            let latest_snap_ctx = latest_snap.clone();
            let on_context = Arc::new(move |ctx: ActiveContext, layers: Vec<(String, String)>| {
                let snap = latest_snap_ctx.lock().unwrap().clone();
                tray::update_tray(&app_for_ctx, snap, ctx.clone(), layers);
                let _ = app_for_ctx.emit("au05://context", &ctx);
            });

            let app_for_act = app_handle.clone();
            let act_logs_cb = action_logs.clone();
            let on_action = Arc::new(move |ev: ActionFiredEvent| {
                {
                    let mut logs = act_logs_cb.lock().unwrap();
                    logs.push(ev.clone());
                    if logs.len() > 120 {
                        let drain = logs.len() - 120;
                        logs.drain(0..drain);
                    }
                }
                let _ = app_for_act.emit("au05://action-fired", &ev);
            });

            engine.set_callbacks(on_context, on_action);

            let driver = DeviceDriver::start(
                engine.clone(),
                initial_host_control,
                initial_idle_pause,
                on_snapshot,
                on_key,
                on_packet,
            );

            let hooks = HookManager::new(initial_hooks_config, driver.clone(), rt_handle.clone());
            let app_for_hooks = app_handle.clone();
            hooks.set_callback(Arc::new(move |st: HookStatus| {
                let _ = app_for_hooks.emit("au05://hook-status", &st);
            }));
            *hooks_slot.lock().unwrap() = Some(hooks.clone());
            hooks.start();

            let updater = UpdateManager::new(auto_check_updates, rt_handle);
            let app_for_update = app_handle.clone();
            updater.set_callback(Arc::new(move |st: UpdateStatus| {
                let _ = app_for_update.emit("au05://update-status", &st);
                tray::refresh_tray_from_state(&app_for_update);
            }));

            // Register state before building tray so tray menu can read update status
            app.manage(AppState {
                driver: driver.clone(),
                engine: engine.clone(),
                hooks,
                updater: updater.clone(),
                packet_logs,
                action_logs,
            });

            // Build macOS menu bar tray icon
            tray::build_tray(&app_handle, driver, engine.clone())?;

            // Start daily GitHub release update check loop
            updater.start_background_loop();

            // Frontmost app watcher for automatic per-app profile switching
            let engine_watcher = engine.clone();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_millis(450));
                loop {
                    interval.tick().await;
                    let front = macos::frontmost_app();
                    engine_watcher.update_frontmost_app(front);
                }
            });

            if start_minimized {
                #[cfg(target_os = "macos")]
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            } else {
                tray::show_main_window(&app_handle);
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing window hides to menu bar instead of quitting the resident driver
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                tray::hide_main_window(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_device_snapshot,
            refresh_device,
            get_config,
            save_app_config,
            get_active_context,
            set_active_layer,
            set_host_control,
            resume_keepalive,
            set_standby_time,
            set_sleep_time,
            set_led_mode,
            set_led_brightness,
            set_led_types,
            set_indicator_breathe,
            set_mic_enable,
            set_mic_nr,
            set_mic_ui_flick,
            set_onboard_shortcut,
            get_permissions,
            request_accessibility_permission,
            open_privacy_settings,
            list_running_apps,
            get_key_catalog,
            get_logs,
            clear_logs,
            export_config_json,
            import_config_json,
            get_hook_status,
            trigger_hook_state,
            clear_hook_state,
            get_claude_hooks_status,
            install_claude_hooks,
            uninstall_claude_hooks,
            get_antigravity_hooks_status,
            install_antigravity_hooks,
            uninstall_antigravity_hooks,
            get_update_status,
            check_for_updates,
            open_release_page,
        ])
        .build(tauri::generate_context!())
        .expect("Error while building VibeKey Configurer")
        .run(|app_handle, event| match event {
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen {
                has_visible_windows: false,
                ..
            } => {
                tray::show_main_window(app_handle);
            }
            tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit => {
                if let Some(state) = app_handle.try_state::<AppState>() {
                    state.hooks.shutdown();
                    state.driver.shutdown();
                }
            }
            _ => {}
        });
}
