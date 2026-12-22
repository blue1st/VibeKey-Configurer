import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  AlertTriangle,
  AppWindow,
  BatteryCharging,
  BatteryFull,
  BatteryLow,
  BatteryMedium,
  Bell,
  Copy,
  Download,
  ExternalLink,
  Keyboard,
  Layers,
  Play,
  Plus,
  RefreshCw,
  Sliders,
  Trash2,
  X,
} from "lucide-react";

import { api } from "./api";
import { ActionEditor } from "./components/ActionEditor";
import { AppProfilesPanel } from "./components/AppProfilesPanel";
import { DeviceSettingsPanel } from "./components/DeviceSettingsPanel";
import { DeviceVisualizer } from "./components/DeviceVisualizer";
import { HooksPanel } from "./components/HooksPanel";
import { MonitorPanel } from "./components/MonitorPanel";
import { LAYER_PRESETS } from "./presets";
import type {
  ActionFiredEvent,
  ActiveContext,
  AppConfig,
  ControlBinding,
  ControlId,
  DeviceSnapshot,
  HookStatus,
  KeyCatalogItem,
  Layer,
  PacketLogEntry,
  PermissionStatus,
  RawKeyNotice,
  UpdateStatus,
} from "./types";

type NavTab = "keymap" | "profiles" | "hooks" | "device" | "monitor";

const LAYER_COLORS = ["#38bdf8", "#a78bfa", "#34d399", "#fbbf24", "#f472b6", "#fb7185"];

const EMPTY_PRESSED: Record<ControlId, boolean> = {
  key_top: false,
  key_middle: false,
  key_bottom: false,
  knob_press: false,
  knob_cw: false,
  knob_ccw: false,
};

function makeEmptyLayer(idx: number): Layer {
  const emptyBinding = (): ControlBinding => ({
    single: { type: "none" },
    double: { type: "none" },
    long: { type: "none" },
    label: "",
  });
  return {
    id: `layer-${Date.now()}`,
    name: `Layer ${idx + 1}`,
    color: LAYER_COLORS[idx % LAYER_COLORS.length],
    bindings: {
      key_top: emptyBinding(),
      key_middle: emptyBinding(),
      key_bottom: emptyBinding(),
      knob_press: emptyBinding(),
      knob_cw: emptyBinding(),
      knob_ccw: emptyBinding(),
    },
  };
}

export function App() {
  const [tab, setTab] = useState<NavTab>("keymap");
  const [snapshot, setSnapshot] = useState<DeviceSnapshot>({
    dongle_connected: false,
    device_online: false,
    host_control_enabled: true,
    host_control_active: false,
    idle_paused: false,
    serial_number: null,
    dongle_version: null,
    device_version: null,
    battery: null,
    standby_seconds: null,
    sleep_seconds: null,
    indicator: null,
    mic_enabled: null,
    mic_nr: null,
    mic_ui_flick: null,
    onboard_keys: [],
    last_error: null,
  });
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [context, setContext] = useState<ActiveContext | null>(null);
  const [permissions, setPermissions] = useState<PermissionStatus>({
    accessibility_trusted: true,
  });
  const [keyCatalog, setKeyCatalog] = useState<KeyCatalogItem[]>([]);
  const [editingLayerId, setEditingLayerId] = useState<string>("");
  const [selectedControl, setSelectedControl] = useState<ControlId>("key_top");
  const [pressedControls, setPressedControls] =
    useState<Record<ControlId, boolean>>(EMPTY_PRESSED);
  const [actionLogs, setActionLogs] = useState<ActionFiredEvent[]>([]);
  const [packetLogs, setPacketLogs] = useState<PacketLogEntry[]>([]);
  const [hookStatus, setHookStatus] = useState<HookStatus>({
    enabled: true,
    running: false,
    port: 17385,
    bind_error: null,
    current_state: "idle",
    current_leds: [0, 0, 0, 0],
    current_source: null,
    current_message: null,
    updated_at: null,
    recent_events: [],
  });
  const [updateStatus, setUpdateStatus] = useState<UpdateStatus | null>(null);
  const [dismissedUpdateVersion, setDismissedUpdateVersion] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  const toastTimer = useRef<number | null>(null);
  const pulseTimers = useRef<Partial<Record<ControlId, number>>>({});

  const notify = (msg: string) => {
    setToast(msg);
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 2800);
  };

  useEffect(() => {
    let mounted = true;
    (async () => {
      const [snap, cfg, ctx, perm, catalog, logs, hStatus, uStatus] = await Promise.all([
        api.getDeviceSnapshot(),
        api.getConfig(),
        api.getActiveContext(),
        api.getPermissions(),
        api.getKeyCatalog(),
        api.getLogs(),
        api.getHookStatus(),
        api.getUpdateStatus(),
      ]);
      if (!mounted) return;
      setSnapshot(snap);
      setConfig(cfg);
      setContext(ctx);
      setPermissions(perm);
      setKeyCatalog(catalog);
      setActionLogs(logs[0]);
      setPacketLogs(logs[1]);
      setHookStatus(hStatus);
      setUpdateStatus(uStatus);
      setEditingLayerId(cfg.active_layer_id || cfg.layers[0]?.id || "");
    })();

    const unlistenPromises = [
      listen<DeviceSnapshot>("au05://status", (e) => setSnapshot(e.payload)),
      listen<ActiveContext>("au05://context", (e) => setContext(e.payload)),
      listen<HookStatus>("au05://hook-status", (e) => setHookStatus(e.payload)),
      listen<UpdateStatus>("au05://update-status", (e) => setUpdateStatus(e.payload)),
      listen<RawKeyNotice>("au05://key-event", (e) => {
        const { control, pressed } = e.payload;
        const isRot = control === "knob_cw" || control === "knob_ccw";
        if (isRot) {
          setPressedControls((prev) => ({ ...prev, [control]: true }));
          if (pulseTimers.current[control]) {
            window.clearTimeout(pulseTimers.current[control]);
          }
          pulseTimers.current[control] = window.setTimeout(() => {
            setPressedControls((prev) => ({ ...prev, [control]: false }));
          }, 180);
        } else {
          setPressedControls((prev) => ({ ...prev, [control]: pressed }));
        }
      }),
      listen<ActionFiredEvent>("au05://action-fired", (e) => {
        setActionLogs((prev) => [...prev.slice(-119), e.payload]);
      }),
      listen<PacketLogEntry>("au05://packet-log", (e) => {
        setPacketLogs((prev) => [...prev.slice(-199), e.payload]);
      }),
    ];

    return () => {
      mounted = false;
      unlistenPromises.forEach((p) => p.then((un) => un()));
    };
  }, []);

  // Poll accessibility status while untrusted so the banner clears automatically once granted
  useEffect(() => {
    if (permissions.accessibility_trusted) return;
    const check = () => {
      api.getPermissions().then(setPermissions).catch(() => {});
    };
    const id = window.setInterval(check, 2000);
    window.addEventListener("focus", check);
    return () => {
      window.clearInterval(id);
      window.removeEventListener("focus", check);
    };
  }, [permissions.accessibility_trusted]);

  const persistConfig = async (next: AppConfig) => {
    setConfig(next);
    try {
      const ctx = await api.saveConfig(next);
      setContext(ctx);
    } catch (e) {
      notify(`設定の保存に失敗しました: ${String(e)}`);
    }
  };

  const handleCheckForUpdates = async () => {
    try {
      const st = await api.checkForUpdates();
      setUpdateStatus(st);
      if (st.last_error) {
        notify(`アップデート確認エラー: ${st.last_error}`);
      } else if (st.update_available && st.latest_version) {
        setDismissedUpdateVersion(null);
        notify(`新しいバージョン v${st.latest_version} が公開されています`);
      } else {
        notify(`最新バージョンです (v${st.current_version})`);
      }
    } catch (e) {
      notify(`アップデート確認に失敗しました: ${String(e)}`);
    }
  };

  const handleOpenReleasePage = async (url?: string) => {
    try {
      await api.openReleasePage(url);
    } catch (e) {
      notify(`リリースページを開けませんでした: ${String(e)}`);
    }
  };

  const handleRefresh = async () => {
    try {
      const snap = await api.refreshDevice();
      setSnapshot(snap);
      notify("本体から最新状態を読み込みました");
    } catch (e) {
      notify(`読み込み失敗: ${String(e)}`);
    }
  };

  const handleToggleHostControl = async (enabled: boolean) => {
    try {
      await api.setHostControl(enabled);
      if (config) {
        setConfig({
          ...config,
          settings: { ...config.settings, host_control_enabled: enabled },
        });
      }
      notify(
        enabled
          ? "ホスト制御モード ON（カスタムキーマップ＆ジェスチャー有効）"
          : "ホスト制御モード OFF（本体のオンボード設定で動作）"
      );
    } catch (e) {
      notify(`切替エラー: ${String(e)}`);
    }
  };

  const editingLayer: Layer | undefined =
    config?.layers.find((l) => l.id === editingLayerId) ?? config?.layers[0];

  const updateEditingLayer = (updater: (l: Layer) => Layer) => {
    if (!config || !editingLayer) return;
    const next: AppConfig = {
      ...config,
      layers: config.layers.map((l) => (l.id === editingLayer.id ? updater(l) : l)),
    };
    persistConfig(next);
  };

  const addLayer = () => {
    if (!config) return;
    const nl = makeEmptyLayer(config.layers.length);
    const next: AppConfig = { ...config, layers: [...config.layers, nl] };
    setEditingLayerId(nl.id);
    persistConfig(next);
    notify(`レイヤー "${nl.name}" を追加しました`);
  };

  const addLayerFromPreset = (presetId: string) => {
    if (!config) return;
    const preset = LAYER_PRESETS.find((p) => p.id === presetId);
    if (!preset) return;
    const nl: Layer = {
      id: `layer-${Date.now()}`,
      name: preset.name,
      color: preset.color,
      bindings: structuredClone(preset.bindings),
    };
    const next: AppConfig = { ...config, layers: [...config.layers, nl] };
    setEditingLayerId(nl.id);
    persistConfig(next);
    notify(`プリセット "${preset.name}" からレイヤーを追加しました`);
  };

  const deleteEditingLayer = () => {
    if (!config || !editingLayer || config.layers.length <= 1) return;
    const remaining = config.layers.filter((l) => l.id !== editingLayer.id);
    const nextActive =
      config.active_layer_id === editingLayer.id ? remaining[0].id : config.active_layer_id;
    setEditingLayerId(remaining[0].id);
    persistConfig({
      ...config,
      active_layer_id: nextActive,
      layers: remaining,
    });
    notify(`レイヤー "${editingLayer.name}" を削除しました`);
  };

  const activateEditingLayer = async () => {
    if (!editingLayer) return;
    const ctx = await api.setActiveLayer(editingLayer.id);
    setContext(ctx);
    if (config) {
      setConfig({ ...config, active_layer_id: editingLayer.id });
    }
    notify(`アクティブレイヤーを "${editingLayer.name}" に切り替えました`);
  };

  const renderBatteryIcon = () => {
    const b = snapshot.battery;
    if (!b) return <BatteryMedium size={15} />;
    if (b.charging) return <BatteryCharging size={15} style={{ color: "var(--success)" }} />;
    if (b.percent <= 20) return <BatteryLow size={15} style={{ color: "var(--danger)" }} />;
    if (b.percent <= 60) return <BatteryMedium size={15} style={{ color: "var(--warn)" }} />;
    return <BatteryFull size={15} style={{ color: "var(--success)" }} />;
  };

  const statusPill = !snapshot.dongle_connected ? (
    <span className="pill pill-offline">
      <span className="dot" /> 未接続
    </span>
  ) : !snapshot.device_online ? (
    <span className="pill pill-sleep">
      <span className="dot" /> スリープ中
    </span>
  ) : (
    <span className="pill pill-online">
      <span className="dot" /> オンライン
    </span>
  );

  return (
    <div className="app-shell">
      {/* Sidebar */}
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-mark" aria-hidden="true">
            <svg width="20" height="28" viewBox="0 0 20 28" fill="none">
              <rect x="2.5" y="1" width="15" height="26" rx="4" fill="rgba(255,255,255,0.22)" stroke="white" strokeWidth="1.4" />
              <line x1="6.5" y1="3.8" x2="6.5" y2="6.2" stroke="white" strokeWidth="1.1" strokeLinecap="round" />
              <line x1="10" y1="3.8" x2="10" y2="6.2" stroke="white" strokeWidth="1.1" strokeLinecap="round" />
              <line x1="13.5" y1="3.8" x2="13.5" y2="6.2" stroke="white" strokeWidth="1.1" strokeLinecap="round" />
              <circle cx="10" cy="11.5" r="3.4" stroke="white" strokeWidth="1.4" fill="rgba(255,224,150,0.35)" />
              <rect x="6" y="16.8" width="8" height="2.2" rx="0.8" fill="white" />
              <rect x="6" y="20.1" width="8" height="2.2" rx="0.8" fill="white" />
              <rect x="6" y="23.4" width="8" height="2.2" rx="0.8" fill="white" />
            </svg>
          </div>
          <div>
            <div className="brand-title">VibeKey Configurer</div>
            <div className="brand-sub">Ulanzi AU05 Native Driver</div>
          </div>
        </div>

        {/* Device Status Card */}
        <div className="status-card">
          <div className="status-row">
            {statusPill}
            <button
              type="button"
              className="btn btn-sm"
              onClick={handleRefresh}
              title="デバイス状態を再読込"
            >
              <RefreshCw size={12} />
            </button>
          </div>

          {snapshot.dongle_connected && snapshot.device_online && snapshot.battery && (
            <div className="battery-bar-wrap">
              <div className="battery-meta">
                <span className="row" style={{ gap: 5 }}>
                  {renderBatteryIcon()}
                  <strong>
                    {snapshot.battery.percent}%{snapshot.battery.charging ? " 充電中" : ""}
                  </strong>
                </span>
                <span>{snapshot.battery.voltage_mv} mV</span>
              </div>
              <div className="battery-track">
                <div
                  className={`battery-fill ${
                    snapshot.battery.percent <= 20
                      ? "low"
                      : snapshot.battery.percent <= 50
                        ? "mid"
                        : ""
                  }`}
                  style={{ width: `${Math.min(100, snapshot.battery.percent)}%` }}
                />
              </div>
            </div>
          )}

          <label className="switch-row">
            <span>ホスト制御モード</span>
            <input
              type="checkbox"
              {...({ switch: "" } as Record<string, string>)}
              checked={snapshot.host_control_enabled}
              onChange={(e) => handleToggleHostControl(e.target.checked)}
            />
          </label>

          {snapshot.idle_paused && (
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={async () => {
                await api.resumeKeepalive();
                notify("ホスト制御を再開しました");
              }}
            >
              <Play size={12} /> アイドル一時停止から再開
            </button>
          )}
        </div>

        {/* Navigation */}
        <nav className="nav-list" aria-label="メインメニュー">
          <button
            type="button"
            className={`nav-btn ${tab === "keymap" ? "active" : ""}`}
            onClick={() => setTab("keymap")}
          >
            <Keyboard size={16} /> キーマップ & レイヤー
          </button>
          <button
            type="button"
            className={`nav-btn ${tab === "profiles" ? "active" : ""}`}
            onClick={() => setTab("profiles")}
          >
            <AppWindow size={16} /> アプリ別プロファイル
          </button>
          <button
            type="button"
            className={`nav-btn ${tab === "hooks" ? "active" : ""}`}
            onClick={() => setTab("hooks")}
          >
            <Bell size={16} />
            <span style={{ flex: 1 }}>AI連携 & LED通知</span>
            {hookStatus.current_state !== "idle" && (
              <span className="led-dot breathe" title={`現在: ${hookStatus.current_state}`} />
            )}
          </button>
          <button
            type="button"
            className={`nav-btn ${tab === "device" ? "active" : ""}`}
            onClick={() => setTab("device")}
          >
            <Sliders size={16} /> 本体設定 & オンボード
          </button>
          <button
            type="button"
            className={`nav-btn ${tab === "monitor" ? "active" : ""}`}
            onClick={() => setTab("monitor")}
          >
            <Activity size={16} />
            <span style={{ flex: 1 }}>モニター & システム</span>
            {updateStatus?.update_available && (
              <span
                className="badge"
                style={{
                  background: "var(--accent)",
                  color: "#06131f",
                  fontWeight: 800,
                  fontSize: 10,
                }}
                title={`新バージョン v${updateStatus.latest_version} が利用可能`}
              >
                NEW
              </span>
            )}
          </button>
        </nav>

        {/* Footer Hardware Info */}
        <div className="sidebar-footer">
          <div className="row" style={{ justifyContent: "space-between" }}>
            <span>アプリ</span>
            <strong>v{updateStatus?.current_version ?? "-"}</strong>
          </div>
          <div className="row" style={{ justifyContent: "space-between" }}>
            <span>FW (本体 / ドングル)</span>
            <strong>
              {snapshot.device_version ?? "-"} / {snapshot.dongle_version ?? "-"}
            </strong>
          </div>
          <div className="row" style={{ justifyContent: "space-between" }}>
            <span>有効レイヤー</span>
            <strong style={{ color: context?.effective_layer_color ?? "var(--accent)" }}>
              {context?.effective_layer_name ?? "-"}
            </strong>
          </div>
          <div style={{ fontSize: 10.5, opacity: 0.8 }}>
            ウィンドウを閉じてもメニューバーに常駐します
          </div>
        </div>
      </aside>

      {/* Main Area */}
      <main className="main-area">
        <header className="topbar">
          <div className="topbar-title">
            {tab === "keymap" && (
              <>
                <Layers size={17} /> キーマップ & レイヤー設定
              </>
            )}
            {tab === "profiles" && (
              <>
                <AppWindow size={17} /> アプリ別自動切替プロファイル
              </>
            )}
            {tab === "hooks" && (
              <>
                <Bell size={17} /> AI エージェント連携 & ローカル LED 通知
              </>
            )}
            {tab === "device" && (
              <>
                <Sliders size={17} /> AU05 本体ハードウェア設定
              </>
            )}
            {tab === "monitor" && (
              <>
                <Activity size={17} /> ライブモニター & システム設定
              </>
            )}
          </div>

          {context?.frontmost_app && (
            <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
              最前面: <strong>{context.frontmost_app.name}</strong>
              {context.app_override_layer_id && (
                <span className="badge" style={{ marginLeft: 8 }}>
                  自動プロファイル適用中
                </span>
              )}
            </div>
          )}
        </header>

        <div className="content-scroll">
          {/* Update Available Banner */}
          {updateStatus?.update_available &&
            updateStatus.latest_version &&
            dismissedUpdateVersion !== updateStatus.latest_version && (
              <div className="banner banner-info">
                <div className="row">
                  <Download size={16} />
                  <span>
                    新しいバージョン <strong>v{updateStatus.latest_version}</strong>{" "}
                    が公開されています（現在: v{updateStatus.current_version}）
                  </span>
                </div>
                <div className="row-wrap">
                  <button
                    type="button"
                    className="btn btn-sm btn-primary"
                    onClick={() => handleOpenReleasePage(updateStatus.release_url)}
                  >
                    <ExternalLink size={12} /> リリースページを開く
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={async () => {
                      await navigator.clipboard
                        .writeText("brew upgrade --cask vibe-key-configurer")
                        .catch(() => {});
                      notify("Homebrew 更新コマンドをコピーしました");
                    }}
                  >
                    <Copy size={12} /> brew コマンドをコピー
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm"
                    aria-label="アップデート通知を閉じる"
                    onClick={() => setDismissedUpdateVersion(updateStatus.latest_version)}
                  >
                    <X size={12} />
                  </button>
                </div>
              </div>
            )}

          {/* Permission / Error Banners */}
          {!permissions.accessibility_trusted && (
            <div className="banner banner-warn">
              <div className="row">
                <AlertTriangle size={16} />
                <span>
                  macOS の「アクセシビリティ」権限が未許可のため、カスタムショートカット送信がブロックされます。
                  （アップデート後に消えない場合は、システム設定から一度「−」削除して再追加し、アプリを再起動してください）
                </span>
              </div>
              <div className="row">
                <button
                  type="button"
                  className="btn btn-sm btn-primary"
                  onClick={async () => {
                    const p = await api.requestAccessibilityPermission();
                    setPermissions(p);
                    if (!p.accessibility_trusted) {
                      await api.openPrivacySettings("accessibility");
                    }
                  }}
                >
                  権限をリクエスト
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => setPermissions(await api.getPermissions())}
                >
                  再確認
                </button>
              </div>
            </div>
          )}

          {snapshot.last_error && (
            <div className="banner banner-error">
              <div className="row">
                <AlertTriangle size={16} />
                <span>{snapshot.last_error}</span>
              </div>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => api.openPrivacySettings("input_monitoring")}
              >
                入力監視を開く
              </button>
            </div>
          )}

          {/* TAB: Keymap & Layers */}
          {tab === "keymap" && config && editingLayer && (
            <>
              <div className="layer-strip">
                {config.layers.map((layer) => {
                  const isEditing = layer.id === editingLayer.id;
                  const isActive = layer.id === context?.effective_layer_id;
                  return (
                    <button
                      key={layer.id}
                      type="button"
                      className={`layer-chip ${isEditing ? "active" : ""}`}
                      style={{ ["--layer-color" as string]: layer.color }}
                      onClick={() => setEditingLayerId(layer.id)}
                    >
                      <span className="layer-swatch" style={{ background: layer.color }} />
                      <span>{layer.name}</span>
                      {isActive && (
                        <span
                          style={{
                            fontSize: 10,
                            padding: "1px 5px",
                            borderRadius: 4,
                            background: "var(--accent)",
                            color: "#06131f",
                            fontWeight: 800,
                          }}
                        >
                          ACTIVE
                        </span>
                      )}
                    </button>
                  );
                })}
                <button type="button" className="btn btn-sm" onClick={addLayer}>
                  <Plus size={13} /> 空レイヤー追加
                </button>
                <select
                  className="select"
                  style={{ width: "auto", minWidth: 185, fontSize: 12, padding: "5px 8px" }}
                  aria-label="プリセットから新規レイヤー追加"
                  value=""
                  onChange={(e) => {
                    if (e.target.value) addLayerFromPreset(e.target.value);
                  }}
                >
                  <option value="">＋ プリセットから追加...</option>
                  {LAYER_PRESETS.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name}
                    </option>
                  ))}
                </select>
              </div>

              {/* Layer Metadata Bar */}
              <div
                className="card"
                style={{
                  marginBottom: 16,
                  padding: "12px 16px",
                  display: "flex",
                  flexWrap: "wrap",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: 12,
                }}
              >
                <div className="row" style={{ flex: "1 1 280px" }}>
                  <input
                    type="color"
                    aria-label="レイヤーアクセントカラー"
                    value={editingLayer.color}
                    onChange={(e) =>
                      updateEditingLayer((l) => ({ ...l, color: e.target.value }))
                    }
                    style={{
                      width: 30,
                      height: 30,
                      border: "none",
                      background: "transparent",
                      cursor: "pointer",
                    }}
                  />
                  <input
                    className="input"
                    style={{ maxWidth: 240, fontWeight: 600 }}
                    value={editingLayer.name}
                    onChange={(e) =>
                      updateEditingLayer((l) => ({ ...l, name: e.target.value }))
                    }
                  />
                </div>
                <div className="row-wrap">
                  <select
                    className="select"
                    style={{ width: "auto", minWidth: 190, fontSize: 12, padding: "5px 8px" }}
                    aria-label="プリセットをこのレイヤーに適用"
                    value=""
                    onChange={(e) => {
                      const preset = LAYER_PRESETS.find((p) => p.id === e.target.value);
                      if (!preset) return;
                      updateEditingLayer((l) => ({
                        ...l,
                        name: preset.name,
                        color: preset.color,
                        bindings: structuredClone(preset.bindings),
                      }));
                      notify(`プリセット "${preset.name}" を適用しました`);
                    }}
                  >
                    <option value="">プリセットを適用...</option>
                    {LAYER_PRESETS.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.name}
                      </option>
                    ))}
                  </select>
                  {context?.effective_layer_id !== editingLayer.id && (
                    <button
                      type="button"
                      className="btn btn-primary btn-sm"
                      onClick={activateEditingLayer}
                    >
                      このレイヤーをアクティブにする
                    </button>
                  )}
                  <button
                    type="button"
                    className="btn btn-danger btn-sm"
                    disabled={config.layers.length <= 1}
                    onClick={deleteEditingLayer}
                  >
                    <Trash2 size={13} /> レイヤー削除
                  </button>
                </div>
              </div>

              <div className="keymap-layout">
                <div className="card">
                  <DeviceVisualizer
                    layer={editingLayer}
                    layers={config.layers}
                    selected={selectedControl}
                    pressedControls={pressedControls}
                    onSelect={setSelectedControl}
                  />
                </div>

                <ActionEditor
                  controlId={selectedControl}
                  binding={
                    editingLayer.bindings[selectedControl] ?? {
                      single: { type: "none" },
                      double: { type: "none" },
                      long: { type: "none" },
                      label: "",
                    }
                  }
                  layers={config.layers}
                  keyCatalog={keyCatalog}
                  onChange={(nextBinding) =>
                    updateEditingLayer((l) => ({
                      ...l,
                      bindings: { ...l.bindings, [selectedControl]: nextBinding },
                    }))
                  }
                />
              </div>
            </>
          )}

          {/* TAB: App Profiles */}
          {tab === "profiles" && config && (
            <AppProfilesPanel
              config={config}
              context={context}
              onUpdateConfig={persistConfig}
            />
          )}

          {/* TAB: AI Hooks & LED Notifications */}
          {tab === "hooks" && config && (
            <HooksPanel
              hooksConfig={config.hooks}
              hookStatus={hookStatus}
              snapshot={snapshot}
              onChangeConfig={(nextHooks) =>
                persistConfig({ ...config, hooks: nextHooks })
              }
              onHookStatusChange={setHookStatus}
              onNotify={notify}
            />
          )}

          {/* TAB: Device Settings */}
          {tab === "device" && (
            <DeviceSettingsPanel
              snapshot={snapshot}
              layers={config?.layers ?? []}
              keyCatalog={keyCatalog}
              onNotify={notify}
              onRefresh={handleRefresh}
            />
          )}

          {/* TAB: Monitor & System */}
          {tab === "monitor" && config && (
            <MonitorPanel
              config={config}
              permissions={permissions}
              updateStatus={updateStatus}
              actionLogs={actionLogs}
              packetLogs={packetLogs}
              onUpdateConfig={persistConfig}
              onCheckForUpdates={handleCheckForUpdates}
              onOpenReleasePage={handleOpenReleasePage}
              onClearLogs={async () => {
                await api.clearLogs();
                setActionLogs([]);
                setPacketLogs([]);
              }}
              onRefreshPermissions={async () => {
                const p = await api.getPermissions();
                setPermissions(p);
                notify(
                  p.accessibility_trusted
                    ? "アクセシビリティ権限を確認しました"
                    : "まだ未許可です（許可後にアプリを再起動すると反映されます）"
                );
              }}
              onNotify={notify}
            />
          )}
        </div>
      </main>

      {toast && <div className="toast">{toast}</div>}
    </div>
  );
}
export default App;
