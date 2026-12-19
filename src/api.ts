import { invoke } from "@tauri-apps/api/core";
import type {
  ActionFiredEvent,
  ActiveContext,
  AntigravityHooksStatus,
  AppConfig,
  ClaudeHooksStatus,
  DeviceSnapshot,
  HookStatus,
  KeyCatalogItem,
  MicNrSettings,
  OnboardKeyEntry,
  PacketLogEntry,
  PermissionStatus,
  RunningAppInfo,
  UpdateStatus,
} from "./types";

export const api = {
  getDeviceSnapshot: () => invoke<DeviceSnapshot>("get_device_snapshot"),
  refreshDevice: () => invoke<DeviceSnapshot>("refresh_device"),
  getConfig: () => invoke<AppConfig>("get_config"),
  saveConfig: (newConfig: AppConfig) =>
    invoke<ActiveContext>("save_app_config", { newConfig }),
  getActiveContext: () => invoke<ActiveContext>("get_active_context"),
  setActiveLayer: (layerId: string) =>
    invoke<ActiveContext>("set_active_layer", { layerId }),
  setHostControl: (enabled: boolean) =>
    invoke<void>("set_host_control", { enabled }),
  resumeKeepalive: () => invoke<void>("resume_keepalive"),
  setStandbyTime: (seconds: number) =>
    invoke<void>("set_standby_time", { seconds }),
  setSleepTime: (seconds: number) =>
    invoke<void>("set_sleep_time", { seconds }),
  setLedMode: (mode: number) => invoke<void>("set_led_mode", { mode }),
  setLedBrightness: (level: number) =>
    invoke<void>("set_led_brightness", { level }),
  setLedTypes: (types: [number, number, number, number], focusIndex: number) =>
    invoke<void>("set_led_types", { types, focusIndex }),
  setIndicatorBreathe: (enabled: boolean) =>
    invoke<void>("set_indicator_breathe", { enabled }),
  setMicEnable: (enabled: boolean) =>
    invoke<void>("set_mic_enable", { enabled }),
  setMicNr: (settings: MicNrSettings) =>
    invoke<void>("set_mic_nr", { settings }),
  setMicUiFlick: (enabled: boolean) =>
    invoke<void>("set_mic_ui_flick", { enabled }),
  setOnboardShortcut: (index: number, entries: OnboardKeyEntry[]) =>
    invoke<void>("set_onboard_shortcut", { index, entries }),
  getPermissions: () => invoke<PermissionStatus>("get_permissions"),
  requestAccessibilityPermission: () =>
    invoke<PermissionStatus>("request_accessibility_permission"),
  openPrivacySettings: (pane: "accessibility" | "input_monitoring") =>
    invoke<void>("open_privacy_settings", { pane }),
  listRunningApps: () => invoke<RunningAppInfo[]>("list_running_apps"),
  getKeyCatalog: () => invoke<KeyCatalogItem[]>("get_key_catalog"),
  getLogs: () => invoke<[ActionFiredEvent[], PacketLogEntry[]]>("get_logs"),
  clearLogs: () => invoke<void>("clear_logs"),
  exportConfigJson: () => invoke<string>("export_config_json"),
  importConfigJson: (json: string) =>
    invoke<AppConfig>("import_config_json", { json }),
  getHookStatus: () => invoke<HookStatus>("get_hook_status"),
  triggerHookState: (
    stateName: string,
    leds?: [number, number, number, number],
    message?: string,
    ttlSec?: number
  ) =>
    invoke<HookStatus>("trigger_hook_state", {
      stateName,
      leds: leds ?? null,
      message: message ?? null,
      ttlSec: ttlSec ?? null,
    }),
  clearHookState: () => invoke<HookStatus>("clear_hook_state"),
  getClaudeHooksStatus: () => invoke<ClaudeHooksStatus>("get_claude_hooks_status"),
  installClaudeHooks: () => invoke<ClaudeHooksStatus>("install_claude_hooks"),
  uninstallClaudeHooks: () => invoke<ClaudeHooksStatus>("uninstall_claude_hooks"),
  getAntigravityHooksStatus: () =>
    invoke<AntigravityHooksStatus>("get_antigravity_hooks_status"),
  installAntigravityHooks: () =>
    invoke<AntigravityHooksStatus>("install_antigravity_hooks"),
  uninstallAntigravityHooks: () =>
    invoke<AntigravityHooksStatus>("uninstall_antigravity_hooks"),
  getUpdateStatus: () => invoke<UpdateStatus>("get_update_status"),
  checkForUpdates: () => invoke<UpdateStatus>("check_for_updates"),
  openReleasePage: (url?: string) =>
    invoke<void>("open_release_page", { url: url ?? null }),
};
