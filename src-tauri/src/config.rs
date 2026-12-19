use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::protocol::frames::ControlId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modifier {
    Command,
    Shift,
    Option,
    Control,
    Fn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaAction {
    VolumeUp,
    VolumeDown,
    Mute,
    PlayPause,
    NextTrack,
    PrevTrack,
    BrightnessUp,
    BrightnessDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerSwitchMode {
    Set,
    Next,
    Prev,
    Momentary,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    None,
    Shortcut {
        modifiers: Vec<Modifier>,
        key: String,
    },
    /// Hold-to-Talk / press-and-hold key (key stays pressed while physical key is held)
    HoldKey {
        modifiers: Vec<Modifier>,
        key: String,
    },
    MediaKey {
        media: MediaAction,
    },
    Scroll {
        dx: i32,
        dy: i32,
    },
    SwitchLayer {
        mode: LayerSwitchMode,
        target_layer_id: Option<String>,
    },
    ShellCommand {
        command: String,
    },
    TypeText {
        text: String,
    },
}

impl Default for Action {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ControlBinding {
    /// For buttons (Key1-3, KnobPress): primary action or HoldKey (PTT).
    /// For knob rotation (KnobCw, KnobCcw): action executed per detent.
    #[serde(default)]
    pub single: Action,
    #[serde(default)]
    pub double: Action,
    #[serde(default)]
    pub long: Action,
    /// Optional human-readable label displayed on the visual keypad.
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layer {
    pub id: String,
    pub name: String,
    pub color: String,
    /// Keyed by snake_case ControlId name: key_top, key_middle, key_bottom, knob_press, knob_cw, knob_ccw
    pub bindings: HashMap<ControlId, ControlBinding>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppRule {
    pub id: String,
    pub app_name: String,
    pub bundle_id: String,
    pub layer_id: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeSettings {
    /// When true, app enters host-online mode (sends heartbeat) and handles gestures/layers.
    /// When false, app stays read-only/passive and device emits its onboard HID shortcuts directly.
    #[serde(default = "default_true")]
    pub host_control_enabled: bool,
    /// Pause host-online keepalive after N seconds of inactivity so hardware can sleep (0 = disabled).
    #[serde(default = "default_idle_pause")]
    pub idle_pause_seconds: u32,
    #[serde(default = "default_double_tap_ms")]
    pub double_tap_ms: u64,
    #[serde(default = "default_long_press_ms")]
    pub long_press_ms: u64,
    #[serde(default = "default_true")]
    pub auto_switch_app_profile: bool,
    #[serde(default)]
    pub start_minimized: bool,
    /// Automatically check GitHub Releases once per day for new app versions.
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
}

fn default_true() -> bool {
    true
}
fn default_idle_pause() -> u32 {
    300
}
fn default_double_tap_ms() -> u64 {
    260
}
fn default_long_press_ms() -> u64 {
    450
}

impl Default for RuntimeSettings {
    fn default() -> Self {
        Self {
            host_control_enabled: true,
            idle_pause_seconds: 300,
            double_tap_ms: 260,
            long_press_ms: 450,
            auto_switch_app_profile: true,
            start_minimized: false,
            auto_check_updates: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookLedPatterns {
    /// Default/idle state: [Key1, Key2, Key3, Knob] (0=Off, 1=Solid, 2=Breathing)
    #[serde(default = "default_pattern_idle")]
    pub idle: [u8; 4],
    /// AI working / thinking / running tool
    #[serde(default = "default_pattern_working")]
    pub working: [u8; 4],
    /// Waiting for approval / user input (breathing!)
    #[serde(default = "default_pattern_waiting")]
    pub waiting: [u8; 4],
    /// Error / cancel / intervention needed
    #[serde(default = "default_pattern_attention")]
    pub attention: [u8; 4],
    /// Voice input active
    #[serde(default = "default_pattern_listening")]
    pub listening: [u8; 4],
    /// Task completed notification
    #[serde(default = "default_pattern_done")]
    pub done: [u8; 4],
}

fn default_pattern_idle() -> [u8; 4] {
    [0, 0, 0, 0]
}
fn default_pattern_working() -> [u8; 4] {
    [0, 0, 0, 1]
}
fn default_pattern_waiting() -> [u8; 4] {
    [0, 2, 1, 0]
}
fn default_pattern_attention() -> [u8; 4] {
    [0, 0, 2, 0]
}
fn default_pattern_listening() -> [u8; 4] {
    [2, 0, 0, 0]
}
fn default_pattern_done() -> [u8; 4] {
    [2, 2, 2, 2]
}

impl Default for HookLedPatterns {
    fn default() -> Self {
        Self {
            idle: default_pattern_idle(),
            working: default_pattern_working(),
            waiting: default_pattern_waiting(),
            attention: default_pattern_attention(),
            listening: default_pattern_listening(),
            done: default_pattern_done(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HooksConfig {
    /// Enable local HTTP LED notification server (127.0.0.1 only)
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Localhost TCP port for LED notifications & AI hooks
    #[serde(default = "default_hooks_port")]
    pub port: u16,
    /// Auto-return from "done" state to "idle" after N seconds (0 = stay until cleared)
    #[serde(default = "default_auto_clear_done_seconds")]
    pub auto_clear_done_seconds: u32,
    /// When true, pressing any key on AU05 clears "waiting" / "done" / "attention" back to "idle"
    #[serde(default = "default_true")]
    pub clear_on_key_press: bool,
    #[serde(default)]
    pub patterns: HookLedPatterns,
}

fn default_hooks_port() -> u16 {
    17385
}
fn default_auto_clear_done_seconds() -> u32 {
    15
}

impl Default for HooksConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            port: default_hooks_port(),
            auto_clear_done_seconds: default_auto_clear_done_seconds(),
            clear_on_key_press: true,
            patterns: HookLedPatterns::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub active_layer_id: String,
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub app_rules: Vec<AppRule>,
    #[serde(default)]
    pub settings: RuntimeSettings,
    #[serde(default)]
    pub hooks: HooksConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut default_bindings = HashMap::new();
        default_bindings.insert(
            ControlId::KeyTop,
            ControlBinding {
                single: Action::Shortcut {
                    modifiers: vec![Modifier::Control],
                    key: "M".into(),
                },
                double: Action::None,
                long: Action::Shortcut {
                    modifiers: vec![Modifier::Option],
                    key: "M".into(),
                },
                label: "音声 ⌃M / ミュート".into(),
            },
        );
        default_bindings.insert(
            ControlId::KeyMiddle,
            ControlBinding {
                single: Action::Shortcut {
                    modifiers: vec![],
                    key: "Return".into(),
                },
                double: Action::None,
                long: Action::Shortcut {
                    modifiers: vec![Modifier::Option],
                    key: "Return".into(),
                },
                label: "送信 ↵ / 承認 ⌥↵".into(),
            },
        );
        default_bindings.insert(
            ControlId::KeyBottom,
            ControlBinding {
                single: Action::Shortcut {
                    modifiers: vec![Modifier::Control],
                    key: "C".into(),
                },
                double: Action::None,
                long: Action::Shortcut {
                    modifiers: vec![Modifier::Option, Modifier::Shift],
                    key: "Backspace".into(),
                },
                label: "停止 ⌃C / 拒否".into(),
            },
        );
        default_bindings.insert(
            ControlId::KnobPress,
            ControlBinding {
                single: Action::Shortcut {
                    modifiers: vec![Modifier::Command],
                    key: "L".into(),
                },
                double: Action::SwitchLayer {
                    mode: LayerSwitchMode::Next,
                    target_layer_id: None,
                },
                long: Action::Shortcut {
                    modifiers: vec![Modifier::Command],
                    key: "N".into(),
                },
                label: "入力欄 ⌘L / 層切替".into(),
            },
        );
        default_bindings.insert(
            ControlId::KnobCw,
            ControlBinding {
                single: Action::Scroll { dx: 0, dy: -3 },
                double: Action::None,
                long: Action::None,
                label: "Scroll ↓".into(),
            },
        );
        default_bindings.insert(
            ControlId::KnobCcw,
            ControlBinding {
                single: Action::Scroll { dx: 0, dy: 3 },
                double: Action::None,
                long: Action::None,
                label: "Scroll ↑".into(),
            },
        );

        let mut media_bindings = HashMap::new();
        media_bindings.insert(
            ControlId::KeyTop,
            ControlBinding {
                single: Action::MediaKey {
                    media: MediaAction::PrevTrack,
                },
                double: Action::None,
                long: Action::None,
                label: "Prev Track".into(),
            },
        );
        media_bindings.insert(
            ControlId::KeyMiddle,
            ControlBinding {
                single: Action::MediaKey {
                    media: MediaAction::PlayPause,
                },
                double: Action::None,
                long: Action::None,
                label: "Play / Pause".into(),
            },
        );
        media_bindings.insert(
            ControlId::KeyBottom,
            ControlBinding {
                single: Action::MediaKey {
                    media: MediaAction::NextTrack,
                },
                double: Action::None,
                long: Action::None,
                label: "Next Track".into(),
            },
        );
        media_bindings.insert(
            ControlId::KnobPress,
            ControlBinding {
                single: Action::MediaKey {
                    media: MediaAction::Mute,
                },
                double: Action::SwitchLayer {
                    mode: LayerSwitchMode::Next,
                    target_layer_id: None,
                },
                long: Action::None,
                label: "Mute / Next Layer".into(),
            },
        );
        media_bindings.insert(
            ControlId::KnobCw,
            ControlBinding {
                single: Action::MediaKey {
                    media: MediaAction::VolumeUp,
                },
                double: Action::None,
                long: Action::None,
                label: "Volume +".into(),
            },
        );
        media_bindings.insert(
            ControlId::KnobCcw,
            ControlBinding {
                single: Action::MediaKey {
                    media: MediaAction::VolumeDown,
                },
                double: Action::None,
                long: Action::None,
                label: "Volume -".into(),
            },
        );

        Self {
            active_layer_id: "default".into(),
            layers: vec![
                Layer {
                    id: "default".into(),
                    name: "Antigravity".into(),
                    color: "#38bdf8".into(),
                    bindings: default_bindings,
                },
                Layer {
                    id: "media".into(),
                    name: "Media Control".into(),
                    color: "#a78bfa".into(),
                    bindings: media_bindings,
                },
            ],
            app_rules: vec![],
            settings: RuntimeSettings::default(),
            hooks: HooksConfig::default(),
        }
    }
}

pub fn config_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("dev.local.vibekey-configurer").join("config.json")
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    if let Ok(data) = fs::read_to_string(&path) {
        if let Ok(cfg) = serde_json::from_str::<AppConfig>(&data) {
            if !cfg.layers.is_empty() {
                return cfg;
            }
        }
    }
    let default_cfg = AppConfig::default();
    let _ = save_config(&default_cfg);
    default_cfg
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
    }
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write config: {e}"))?;
    Ok(())
}
