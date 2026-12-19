export type ControlId =
  | "key_top"
  | "key_middle"
  | "key_bottom"
  | "knob_press"
  | "knob_cw"
  | "knob_ccw";

export type Modifier = "command" | "shift" | "option" | "control" | "fn";

export type MediaAction =
  | "volume_up"
  | "volume_down"
  | "mute"
  | "play_pause"
  | "next_track"
  | "prev_track"
  | "brightness_up"
  | "brightness_down";

export type LayerSwitchMode = "set" | "next" | "prev" | "momentary";

export type Action =
  | { type: "none" }
  | { type: "shortcut"; modifiers: Modifier[]; key: string }
  | { type: "hold_key"; modifiers: Modifier[]; key: string }
  | { type: "media_key"; media: MediaAction }
  | { type: "scroll"; dx: number; dy: number }
  | { type: "switch_layer"; mode: LayerSwitchMode; target_layer_id: string | null }
  | { type: "shell_command"; command: string }
  | { type: "type_text"; text: string };

export interface ControlBinding {
  single: Action;
  double: Action;
  long: Action;
  label: string;
}

export interface Layer {
  id: string;
  name: string;
  color: string;
  bindings: Record<ControlId, ControlBinding>;
}

export interface AppRule {
  id: string;
  app_name: string;
  bundle_id: string;
  layer_id: string;
  enabled: boolean;
}

export interface RuntimeSettings {
  host_control_enabled: boolean;
  idle_pause_seconds: number;
  double_tap_ms: number;
  long_press_ms: number;
  auto_switch_app_profile: boolean;
  start_minimized: boolean;
  auto_check_updates: boolean;
}

export interface HookLedPatterns {
  idle: [number, number, number, number];
  working: [number, number, number, number];
  waiting: [number, number, number, number];
  attention: [number, number, number, number];
  listening: [number, number, number, number];
  done: [number, number, number, number];
}

export interface HooksConfig {
  enabled: boolean;
  port: number;
  auto_clear_done_seconds: number;
  clear_on_key_press: boolean;
  patterns: HookLedPatterns;
}

export interface HookEventLog {
  timestamp: string;
  source: string;
  state: string;
  leds: [number, number, number, number];
  message: string;
  applied: boolean;
}

export interface HookStatus {
  enabled: boolean;
  running: boolean;
  port: number;
  bind_error: string | null;
  current_state: string;
  current_leds: [number, number, number, number];
  current_source: string | null;
  current_message: string | null;
  updated_at: string | null;
  recent_events: HookEventLog[];
}

export interface ClaudeHooksStatus {
  settings_path: string;
  file_exists: boolean;
  installed: boolean;
  installed_events: string[];
  installed_port: number | null;
}

export interface AntigravityHooksStatus {
  hooks_path: string;
  file_exists: boolean;
  installed: boolean;
  installed_events: string[];
  installed_port: number | null;
}

export interface UpdateStatus {
  current_version: string;
  latest_version: string | null;
  update_available: boolean;
  release_url: string;
  release_name: string | null;
  release_notes: string | null;
  published_at: string | null;
  last_checked_at: string | null;
  checking: boolean;
  last_error: string | null;
  auto_check_enabled: boolean;
}

export interface AppConfig {
  active_layer_id: string;
  layers: Layer[];
  app_rules: AppRule[];
  settings: RuntimeSettings;
  hooks: HooksConfig;
}

export interface BatteryInfo {
  voltage_mv: number;
  percent: number;
  charging: boolean;
}

export interface IndicatorSettings {
  mode: number;
  all_on_brightness: number;
  led_types: [number, number, number, number];
  breathe_enabled: boolean | null;
  raw_bytes: number[];
}

export interface MicNrSettings {
  mic1_low: number;
  mic1_high: number;
  mic2_low: number;
  mic2_high: number;
}

export interface OnboardKeyEntry {
  page: number;
  sign: boolean;
  usage: number;
}

export interface OnboardSlotInfo {
  index: number;
  control: ControlId;
  entries: OnboardKeyEntry[];
  display: string;
}

export interface DeviceSnapshot {
  dongle_connected: boolean;
  device_online: boolean;
  host_control_enabled: boolean;
  host_control_active: boolean;
  idle_paused: boolean;
  serial_number: string | null;
  dongle_version: string | null;
  device_version: string | null;
  battery: BatteryInfo | null;
  standby_seconds: number | null;
  sleep_seconds: number | null;
  indicator: IndicatorSettings | null;
  mic_enabled: boolean | null;
  mic_nr: MicNrSettings | null;
  mic_ui_flick: boolean | null;
  onboard_keys: OnboardSlotInfo[];
  last_error: string | null;
}

export interface RunningAppInfo {
  name: string;
  bundle_id: string;
}

export interface ActiveContext {
  effective_layer_id: string;
  effective_layer_name: string;
  effective_layer_color: string;
  manual_layer_id: string;
  app_override_layer_id: string | null;
  momentary_layer_id: string | null;
  frontmost_app: RunningAppInfo | null;
}

export interface RawKeyNotice {
  control: ControlId;
  pressed: boolean;
  logical_code: number;
}

export interface ActionFiredEvent {
  timestamp: string;
  control: ControlId;
  trigger: string;
  layer_name: string;
  summary: string;
}

export interface PacketLogEntry {
  timestamp: string;
  direction: string;
  kind: string;
  hex: string;
}

export interface PermissionStatus {
  accessibility_trusted: boolean;
}

export interface KeyCatalogItem {
  name: string;
  label: string;
  hid_usage: number;
  is_modifier: boolean;
}

export const CONTROL_META: Record<
  ControlId,
  { index: number; short: string; title: string; isRotation: boolean }
> = {
  key_top: { index: 0, short: "KEY 1", title: "Key 1 (Top / Voice)", isRotation: false },
  key_middle: { index: 1, short: "KEY 2", title: "Key 2 (Middle / Confirm)", isRotation: false },
  key_bottom: { index: 2, short: "KEY 3", title: "Key 3 (Bottom / Cancel)", isRotation: false },
  knob_press: { index: 3, short: "PRESS", title: "Knob Press", isRotation: false },
  knob_cw: { index: 4, short: "CW ↻", title: "Knob Turn Right (CW)", isRotation: true },
  knob_ccw: { index: 5, short: "CCW ↺", title: "Knob Turn Left (CCW)", isRotation: true },
};

export const MEDIA_LABELS: Record<MediaAction, string> = {
  volume_up: "音量上げる (Volume +)",
  volume_down: "音量下げる (Volume -)",
  mute: "ミュート (Mute)",
  play_pause: "再生 / 一時停止 (Play/Pause)",
  next_track: "次のトラック (Next)",
  prev_track: "前のトラック (Prev)",
  brightness_up: "画面輝度上げる (Brightness +)",
  brightness_down: "画面輝度下げる (Brightness -)",
};

export function formatActionShort(action: Action, layers: Layer[]): string {
  switch (action.type) {
    case "none":
      return "未設定";
    case "shortcut": {
      const mods = action.modifiers.map(modSymbol).join("");
      return `${mods}${action.key}`;
    }
    case "hold_key": {
      const mods = action.modifiers.map(modSymbol).join("");
      return `Hold ${mods}${action.key}`;
    }
    case "media_key":
      return MEDIA_LABELS[action.media] ?? action.media;
    case "scroll":
      if (action.dy > 0) return `Scroll ↑ (${action.dy})`;
      if (action.dy < 0) return `Scroll ↓ (${Math.abs(action.dy)})`;
      if (action.dx > 0) return `Scroll → (${action.dx})`;
      if (action.dx < 0) return `Scroll ← (${Math.abs(action.dx)})`;
      return "Scroll (0)";
    case "switch_layer": {
      if (action.mode === "next") return "次のレイヤー";
      if (action.mode === "prev") return "前のレイヤー";
      const target = layers.find((l) => l.id === action.target_layer_id)?.name ?? "指定レイヤー";
      return action.mode === "momentary" ? `押下中: ${target}` : `切替: ${target}`;
    }
    case "shell_command":
      return action.command ? `$ ${action.command.slice(0, 18)}` : "シェルコマンド";
    case "type_text":
      return action.text ? `"${action.text.slice(0, 14)}"` : "テキスト入力";
  }
}

export function modSymbol(m: Modifier): string {
  switch (m) {
    case "command":
      return "⌘";
    case "shift":
      return "⇧";
    case "option":
      return "⌥";
    case "control":
      return "⌃";
    case "fn":
      return "🌐";
  }
}
