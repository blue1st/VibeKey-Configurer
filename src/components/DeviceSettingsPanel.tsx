import { useEffect, useMemo, useState } from "react";
import { Cpu, Lightbulb, Mic, Moon, RefreshCw, Save, Zap } from "lucide-react";
import { api } from "../api";
import { LAYER_PRESETS } from "../presets";
import type {
  Action,
  ControlBinding,
  ControlId,
  DeviceSnapshot,
  KeyCatalogItem,
  Layer,
  MicNrSettings,
  OnboardKeyEntry,
} from "../types";
import { CONTROL_META, modSymbol } from "../types";

interface Props {
  snapshot: DeviceSnapshot;
  layers: Layer[];
  keyCatalog: KeyCatalogItem[];
  onNotify: (msg: string) => void;
  onRefresh: () => void;
}

const LED_NAMES = ["Key 1 (上)", "Key 2 (中)", "Key 3 (下)", "Knob (ノブ)"];
const LED_MODES = [
  { value: 0, label: "全消灯" },
  { value: 1, label: "全灯" },
  { value: 2, label: "ワークモード" },
];
const LED_TYPE_LABELS = ["消灯", "常灯", "呼吸"];

const STANDBY_PRESETS = [
  { label: "1分", sec: 60 },
  { label: "3分", sec: 180 },
  { label: "5分", sec: 300 },
  { label: "10分", sec: 600 },
  { label: "30分", sec: 1800 },
];

const SLEEP_PRESETS = [
  { label: "15分", sec: 900 },
  { label: "30分", sec: 1800 },
  { label: "60分", sec: 3600 },
  { label: "2時間", sec: 7200 },
];

const ALL_CONTROLS: ControlId[] = [
  "key_top",
  "key_middle",
  "key_bottom",
  "knob_press",
  "knob_cw",
  "knob_ccw",
];

// AU05 onboard modifier encoding: page=0x03, left modifiers sign=true (0x01..0x08), right sign=false (0x10..0x80)
const ONBOARD_MOD_ENTRY: Record<string, OnboardKeyEntry> = {
  control: { page: 0x03, sign: true, usage: 0x01 },
  shift: { page: 0x03, sign: true, usage: 0x02 },
  option: { page: 0x03, sign: true, usage: 0x04 },
  command: { page: 0x03, sign: true, usage: 0x08 },
  LeftControl: { page: 0x03, sign: true, usage: 0x01 },
  LeftShift: { page: 0x03, sign: true, usage: 0x02 },
  LeftOption: { page: 0x03, sign: true, usage: 0x04 },
  LeftCommand: { page: 0x03, sign: true, usage: 0x08 },
  RightControl: { page: 0x03, sign: false, usage: 0x10 },
  RightShift: { page: 0x03, sign: false, usage: 0x20 },
  RightOption: { page: 0x03, sign: false, usage: 0x40 },
  RightCommand: { page: 0x03, sign: false, usage: 0x80 },
};

interface ConvertedSlot {
  control: ControlId;
  index: number;
  entries: OnboardKeyEntry[];
  display: string;
  note?: string;
}

function convertActionToOnboard(
  control: ControlId,
  action: Action | undefined,
  catalog: KeyCatalogItem[]
): ConvertedSlot {
  const index = CONTROL_META[control].index;
  const findKey = (name: string) =>
    catalog.find((k) => k.name.toLowerCase() === name.toLowerCase());

  if (!action || action.type === "none") {
    return { control, index, entries: [], display: "クリア（空）" };
  }

  if (action.type === "shortcut" || action.type === "hold_key") {
    const entries: OnboardKeyEntry[] = [];
    const labels: string[] = [];
    let skippedFn = false;

    for (const m of action.modifiers) {
      if (m === "fn") {
        skippedFn = true;
        continue;
      }
      const modEntry = ONBOARD_MOD_ENTRY[m];
      if (modEntry && entries.length < 3) {
        entries.push(modEntry);
        labels.push(modSymbol(m));
      }
    }

    const keyDef = findKey(action.key);
    if (keyDef && keyDef.hid_usage > 0) {
      const modOverride = ONBOARD_MOD_ENTRY[keyDef.name];
      if (modOverride) {
        entries.push(modOverride);
      } else {
        entries.push({
          page: 0x02,
          sign: false,
          usage: keyDef.hid_usage,
        });
      }
      labels.push(keyDef.label);
      return {
        control,
        index,
        entries,
        display: labels.join(" + "),
        note: skippedFn ? "Fn修飾はオンボード非対応のため除外" : undefined,
      };
    }

    // Fn / Globe key cannot be emitted natively by USB HID hardware -> safe F13 fallback
    const f13 = findKey("F13");
    if (f13) {
      return {
        control,
        index,
        entries: [{ page: 0x02, sign: false, usage: f13.hid_usage }],
        display: "F13",
        note: `${action.key} は本体単体非対応のため F13 へ代替`,
      };
    }
  }

  if (action.type === "scroll") {
    const arrowName =
      action.dy < 0
        ? "DownArrow"
        : action.dy > 0
          ? "UpArrow"
          : action.dx > 0
            ? "RightArrow"
            : "LeftArrow";
    const arrow = findKey(arrowName);
    if (arrow) {
      return {
        control,
        index,
        entries: [{ page: 0x02, sign: false, usage: arrow.hid_usage }],
        display: arrow.label,
        note: "スクロールは本体単体非対応のため矢印キーへ代替",
      };
    }
  }

  // Fallback for media_key / switch_layer / shell_command / type_text
  const fallbackName = control === "knob_press" ? "F18" : "F13";
  const fallback = findKey(fallbackName);
  if (fallback) {
    return {
      control,
      index,
      entries: [{ page: 0x02, sign: false, usage: fallback.hid_usage }],
      display: fallback.label,
      note: "ホスト専用アクションのため無害キーへ代替",
    };
  }
  return { control, index, entries: [], display: "クリア（空）" };
}

export function DeviceSettingsPanel({
  snapshot,
  layers,
  keyCatalog,
  onNotify,
  onRefresh,
}: Props) {
  const disabled = !snapshot.dongle_connected || !snapshot.device_online;

  const [brightness, setBrightness] = useState(snapshot.indicator?.all_on_brightness ?? 7);
  const [standbySec, setStandbySec] = useState(snapshot.standby_seconds ?? 300);
  const [sleepSec, setSleepSec] = useState(snapshot.sleep_seconds ?? 3600);
  const [nr, setNr] = useState<MicNrSettings>(
    snapshot.mic_nr ?? { mic1_low: 0, mic1_high: 100, mic2_low: 0, mic2_high: 100 }
  );

  // Batch onboard preset/layer flashing
  const [batchSourceId, setBatchSourceId] = useState<string>(
    `preset:${LAYER_PRESETS[0]?.id ?? "antigravity-app"}`
  );
  const [batchProgress, setBatchProgress] = useState<string | null>(null);

  // Onboard key editor draft per slot (0..5): single key + optional Cmd/Shift/Opt/Ctrl
  const [slotDraft, setSlotDraft] = useState<Record<number, { mod: string; key: string }>>({
    0: { mod: "LeftControl", key: "M" },
    1: { mod: "", key: "Return" },
    2: { mod: "", key: "Escape" },
    3: { mod: "", key: "F18" },
    4: { mod: "", key: "RightArrow" },
    5: { mod: "", key: "LeftArrow" },
  });

  useEffect(() => {
    if (snapshot.indicator) setBrightness(snapshot.indicator.all_on_brightness);
    if (snapshot.standby_seconds != null) setStandbySec(snapshot.standby_seconds);
    if (snapshot.sleep_seconds != null) setSleepSec(snapshot.sleep_seconds);
    if (snapshot.mic_nr) setNr(snapshot.mic_nr);
  }, [snapshot]);

  const batchPreview = useMemo<{
    sourceName: string;
    slots: ConvertedSlot[];
  } | null>(() => {
    let sourceName = "";
    let bindings: Record<ControlId, ControlBinding> | undefined;

    if (batchSourceId.startsWith("preset:")) {
      const pid = batchSourceId.slice("preset:".length);
      const p = LAYER_PRESETS.find((x) => x.id === pid);
      if (p) {
        sourceName = p.name;
        bindings = p.bindings;
      }
    } else if (batchSourceId.startsWith("layer:")) {
      const lid = batchSourceId.slice("layer:".length);
      const l = layers.find((x) => x.id === lid);
      if (l) {
        sourceName = l.name;
        bindings = l.bindings;
      }
    }

    if (!bindings) return null;
    const slots = ALL_CONTROLS.map((cid) =>
      convertActionToOnboard(cid, bindings![cid]?.single, keyCatalog)
    );
    return { sourceName, slots };
  }, [batchSourceId, layers, keyCatalog]);

  const runHw = async (label: string, fn: () => Promise<void>) => {
    try {
      await fn();
      onNotify(`${label} を本体に反映しました`);
    } catch (e) {
      onNotify(`エラー (${label}): ${String(e)}`);
    }
  };

  const handleLedTypeChange = (ledIdx: number, nextType: number) => {
    const cur = snapshot.indicator?.led_types ?? [2, 2, 2, 1];
    const next: [number, number, number, number] = [cur[0], cur[1], cur[2], cur[3]];
    next[ledIdx] = nextType;
    runHw(`${LED_NAMES[ledIdx]} LED`, () => api.setLedTypes(next, ledIdx));
  };

  const writeOnboardSlot = (idx: number) => {
    const draft = slotDraft[idx];
    if (!draft) return;
    const entries: OnboardKeyEntry[] = [];
    if (draft.mod && ONBOARD_MOD_ENTRY[draft.mod]) {
      entries.push(ONBOARD_MOD_ENTRY[draft.mod]);
    }
    const k = keyCatalog.find((x) => x.name === draft.key);
    if (k && k.hid_usage > 0) {
      const modOverride = ONBOARD_MOD_ENTRY[k.name];
      entries.push(modOverride ?? { page: 0x02, sign: false, usage: k.hid_usage });
    }
    runHw(`オンボード Slot ${idx}`, () => api.setOnboardShortcut(idx, entries));
  };

  const clearOnboardSlot = (idx: number) => {
    runHw(`オンボード Slot ${idx} クリア`, () => api.setOnboardShortcut(idx, []));
  };

  const writeAllOnboardFromSource = async () => {
    if (!batchPreview || disabled || batchProgress !== null) return;
    try {
      for (let i = 0; i < batchPreview.slots.length; i++) {
        const s = batchPreview.slots[i];
        setBatchProgress(`書込中 ${i + 1} / ${batchPreview.slots.length} (Slot ${s.index})...`);
        await api.setOnboardShortcut(s.index, s.entries);
      }
      setBatchProgress(null);
      onNotify(`"${batchPreview.sourceName}" をオンボード6スロットへ一括書込しました`);
    } catch (e) {
      setBatchProgress(null);
      onNotify(`一括書込エラー: ${String(e)}`);
    }
  };

  const normalKeys = keyCatalog.filter((k) => !k.is_modifier && k.hid_usage > 0);
  const modKeys = keyCatalog.filter((k) => k.is_modifier && k.hid_usage > 0);

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="row" style={{ justifyContent: "space-between" }}>
        <div style={{ fontSize: 12.5, color: "var(--text-muted)" }}>
          ここでの変更は AU05 本体の不揮発性メモリへ直接書き込まれます（アプリ終了後も保持）。
        </div>
        <button type="button" className="btn" onClick={onRefresh}>
          <RefreshCw size={14} /> 本体から再読み込み
        </button>
      </div>

      <div className="settings-grid">
        {/* LED Card */}
        <div className="card">
          <h3 className="card-title">
            <Lightbulb size={16} /> LED インジケータ設定
          </h3>
          <p className="card-desc">バックライトモード・明るさ・各キーの点灯パターンを制御します。</p>

          <div className="field">
            <span className="field-label">点灯モード</span>
            <div className="segmented">
              {LED_MODES.map((m) => (
                <button
                  key={m.value}
                  type="button"
                  disabled={disabled}
                  className={snapshot.indicator?.mode === m.value ? "active" : ""}
                  onClick={() => runHw("LEDモード", () => api.setLedMode(m.value))}
                >
                  {m.label}
                </button>
              ))}
            </div>
          </div>

          <div className="field">
            <div className="row" style={{ justifyContent: "space-between" }}>
              <label className="field-label" htmlFor="led-bright">
                全灯モード明るさ ({brightness} / 20)
              </label>
              <button
                type="button"
                className="btn btn-sm"
                disabled={disabled}
                onClick={() => runHw("LED明るさ", () => api.setLedBrightness(brightness))}
              >
                適用
              </button>
            </div>
            <input
              id="led-bright"
              type="range"
              min={0}
              max={20}
              disabled={disabled}
              value={Math.min(20, brightness)}
              onChange={(e) => setBrightness(Number(e.target.value))}
            />
          </div>

          <div className="field" style={{ marginTop: 12 }}>
            <span className="field-label">ワークモード時の個別 LED パターン</span>
            <div style={{ display: "flex", flexDirection: "column", gap: 8, marginTop: 4 }}>
              {LED_NAMES.map((name, idx) => {
                const cur = snapshot.indicator?.led_types[idx] ?? 0;
                return (
                  <div key={name} className="row" style={{ justifyContent: "space-between" }}>
                    <span style={{ fontSize: 12.5 }}>{name}</span>
                    <div className="segmented">
                      {LED_TYPE_LABELS.map((lbl, t) => (
                        <button
                          key={lbl}
                          type="button"
                          disabled={disabled}
                          className={cur === t ? "active" : ""}
                          onClick={() => handleLedTypeChange(idx, t)}
                        >
                          {lbl}
                        </button>
                      ))}
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

          <label className="switch-row" style={{ marginTop: 12 }}>
            <span>呼吸エフェクト有効化</span>
            <input
              type="checkbox"
              {...({ switch: "" } as Record<string, string>)}
              disabled={disabled}
              checked={Boolean(snapshot.indicator?.breathe_enabled)}
              onChange={(e) =>
                runHw("呼吸エフェクト", () => api.setIndicatorBreathe(e.target.checked))
              }
            />
          </label>
        </div>

        {/* Power & Sleep Card */}
        <div className="card">
          <h3 className="card-title">
            <Moon size={16} /> 電源・自動スリープ管理
          </h3>
          <p className="card-desc">
            スタンバイ（LED消灯・キーで即復帰）とディープスリープまでの秒数を設定します。
          </p>

          <div className="field">
            <label className="field-label" htmlFor="standby-sec">
              スタンバイ移行時間（秒） — 現在: {snapshot.standby_seconds ?? "?"}秒
            </label>
            <div className="row-wrap" style={{ marginBottom: 6 }}>
              {STANDBY_PRESETS.map((p) => (
                <button
                  key={p.sec}
                  type="button"
                  disabled={disabled}
                  className={`btn btn-sm ${standbySec === p.sec ? "btn-primary" : ""}`}
                  onClick={() => {
                    setStandbySec(p.sec);
                    runHw("スタンバイ時間", () => api.setStandbyTime(p.sec));
                  }}
                >
                  {p.label}
                </button>
              ))}
            </div>
            <div className="row">
              <input
                id="standby-sec"
                type="number"
                className="input"
                min={30}
                max={7200}
                value={standbySec}
                onChange={(e) => setStandbySec(Number(e.target.value) || 300)}
              />
              <button
                type="button"
                className="btn"
                disabled={disabled}
                onClick={() => runHw("スタンバイ時間", () => api.setStandbyTime(standbySec))}
              >
                <Save size={14} /> 書込
              </button>
            </div>
          </div>

          <div className="field" style={{ marginTop: 16 }}>
            <label className="field-label" htmlFor="sleep-sec">
              電源オフ / スリープ時間（秒） — 現在: {snapshot.sleep_seconds ?? "?"}秒
            </label>
            <div className="row-wrap" style={{ marginBottom: 6 }}>
              {SLEEP_PRESETS.map((p) => (
                <button
                  key={p.sec}
                  type="button"
                  disabled={disabled}
                  className={`btn btn-sm ${sleepSec === p.sec ? "btn-primary" : ""}`}
                  onClick={() => {
                    setSleepSec(p.sec);
                    runHw("スリープ時間", () => api.setSleepTime(p.sec));
                  }}
                >
                  {p.label}
                </button>
              ))}
            </div>
            <div className="row">
              <input
                id="sleep-sec"
                type="number"
                className="input"
                min={60}
                max={28800}
                value={sleepSec}
                onChange={(e) => setSleepSec(Number(e.target.value) || 3600)}
              />
              <button
                type="button"
                className="btn"
                disabled={disabled}
                onClick={() => runHw("スリープ時間", () => api.setSleepTime(sleepSec))}
              >
                <Save size={14} /> 書込
              </button>
            </div>
          </div>
        </div>

        {/* Microphone & Noise Reduction Card */}
        <div className="card">
          <h3 className="card-title">
            <Mic size={16} /> マイク & ノイズリダクション
          </h3>
          <p className="card-desc">
            内蔵無指向性マイクのハードウェア設定。音声入力自体は macOS 標準機能等を使用します。
          </p>

          <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
            <label className="switch-row">
              <span>本体マイク有効化</span>
              <input
                type="checkbox"
                {...({ switch: "" } as Record<string, string>)}
                disabled={disabled}
                checked={Boolean(snapshot.mic_enabled)}
                onChange={(e) => runHw("マイク有効化", () => api.setMicEnable(e.target.checked))}
              />
            </label>

            <label className="switch-row">
              <span>マイク稼働時 Key 1 LED 点滅</span>
              <input
                type="checkbox"
                {...({ switch: "" } as Record<string, string>)}
                disabled={disabled}
                checked={Boolean(snapshot.mic_ui_flick)}
                onChange={(e) => runHw("マイクLED点滅", () => api.setMicUiFlick(e.target.checked))}
              />
            </label>

            <div style={{ borderTop: "1px solid var(--border)", paddingTop: 10 }}>
              <div className="row" style={{ justifyContent: "space-between", marginBottom: 8 }}>
                <span className="field-label">デュアルマイク ノイズリダクション閾値</span>
                <button
                  type="button"
                  className="btn btn-sm btn-primary"
                  disabled={disabled}
                  onClick={() => runHw("ノイズリダクション", () => api.setMicNr(nr))}
                >
                  <Save size={12} /> 適用
                </button>
              </div>
              <div className="row" style={{ gap: 10 }}>
                <div className="field" style={{ flex: 1, marginBottom: 0 }}>
                  <label className="field-label" htmlFor="nr-m1-l">
                    Mic 1 Low ({nr.mic1_low})
                  </label>
                  <input
                    id="nr-m1-l"
                    type="range"
                    min={0}
                    max={100}
                    value={nr.mic1_low}
                    onChange={(e) => setNr({ ...nr, mic1_low: Number(e.target.value) })}
                  />
                </div>
                <div className="field" style={{ flex: 1, marginBottom: 0 }}>
                  <label className="field-label" htmlFor="nr-m1-h">
                    Mic 1 High ({nr.mic1_high})
                  </label>
                  <input
                    id="nr-m1-h"
                    type="range"
                    min={0}
                    max={100}
                    value={nr.mic1_high}
                    onChange={(e) => setNr({ ...nr, mic1_high: Number(e.target.value) })}
                  />
                </div>
              </div>
              <div className="row" style={{ gap: 10, marginTop: 8 }}>
                <div className="field" style={{ flex: 1, marginBottom: 0 }}>
                  <label className="field-label" htmlFor="nr-m2-l">
                    Mic 2 Low ({nr.mic2_low})
                  </label>
                  <input
                    id="nr-m2-l"
                    type="range"
                    min={0}
                    max={100}
                    value={nr.mic2_low}
                    onChange={(e) => setNr({ ...nr, mic2_low: Number(e.target.value) })}
                  />
                </div>
                <div className="field" style={{ flex: 1, marginBottom: 0 }}>
                  <label className="field-label" htmlFor="nr-m2-h">
                    Mic 2 High ({nr.mic2_high})
                  </label>
                  <input
                    id="nr-m2-h"
                    type="range"
                    min={0}
                    max={100}
                    value={nr.mic2_high}
                    onChange={(e) => setNr({ ...nr, mic2_high: Number(e.target.value) })}
                  />
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* Onboard Fallback Memory Table */}
      <div className="card">
        <h3 className="card-title">
          <Cpu size={16} /> オンボードキーメモリ（アプリ終了時 / ホスト制御 OFF 時の本体出力）
        </h3>
        <p className="card-desc">
          アプリを終了している間やホスト制御 OFF の間、AU05 本体が標準 USB キーボードとして直接送信するキーを書き換えます。
          プリセットや現在のレイヤーから 6 スロットを一発で書き込むこともできます。
        </p>

        {/* One-Click Batch Flash Box */}
        <div
          style={{
            padding: 12,
            borderRadius: 12,
            background: "var(--accent-soft)",
            border: "1px solid rgba(56, 189, 248, 0.28)",
            marginBottom: 14,
            display: "flex",
            flexDirection: "column",
            gap: 10,
          }}
        >
          <div className="row-wrap" style={{ justifyContent: "space-between" }}>
            <div className="row" style={{ flex: "1 1 280px" }}>
              <Zap size={16} style={{ color: "var(--accent)", flexShrink: 0 }} />
              <span style={{ fontWeight: 700, fontSize: 12.5, whiteSpace: "nowrap" }}>
                一括書込ソース:
              </span>
              <select
                className="select"
                style={{ maxWidth: 280 }}
                value={batchSourceId}
                disabled={batchProgress !== null}
                onChange={(e) => setBatchSourceId(e.target.value)}
              >
                <optgroup label="プリセット">
                  {LAYER_PRESETS.map((p) => (
                    <option key={p.id} value={`preset:${p.id}`}>
                      {p.name}
                    </option>
                  ))}
                </optgroup>
                {layers.length > 0 && (
                  <optgroup label="現在のカスタムレイヤー">
                    {layers.map((l) => (
                      <option key={l.id} value={`layer:${l.id}`}>
                        {l.name}
                      </option>
                    ))}
                  </optgroup>
                )}
              </select>
            </div>

            <button
              type="button"
              className="btn btn-primary"
              disabled={disabled || !batchPreview || batchProgress !== null}
              onClick={writeAllOnboardFromSource}
            >
              <Zap size={14} />
              {batchProgress ?? "6スロットをオンボードへ一括書込"}
            </button>
          </div>

          {batchPreview && (
            <div
              style={{
                display: "grid",
                gridTemplateColumns: "repeat(auto-fit, minmax(220px, 1fr))",
                gap: 6,
                fontSize: 11.5,
              }}
            >
              {batchPreview.slots.map((s) => (
                <div
                  key={s.control}
                  style={{
                    padding: "5px 8px",
                    borderRadius: 7,
                    background: "var(--surface)",
                    border: "1px solid var(--border)",
                  }}
                >
                  <div className="row" style={{ justifyContent: "space-between" }}>
                    <span style={{ color: "var(--text-muted)" }}>
                      Slot {s.index} ({CONTROL_META[s.control].short})
                    </span>
                    <strong>{s.display}</strong>
                  </div>
                  {s.note && (
                    <div style={{ fontSize: 10.5, color: "var(--warn)", marginTop: 2 }}>
                      {s.note}
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>

        {/* Individual Slot Editors */}
        <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
          {ALL_CONTROLS.map((cid) => {
            const meta = CONTROL_META[cid];
            const slot = snapshot.onboard_keys.find((s) => s.index === meta.index);
            const draft = slotDraft[meta.index] ?? { mod: "", key: "Return" };
            return (
              <div
                key={cid}
                style={{
                  display: "grid",
                  gridTemplateColumns: "180px 150px 130px 1fr auto auto",
                  gap: 8,
                  alignItems: "center",
                  padding: "8px 10px",
                  borderRadius: 8,
                  background: "var(--surface-elev)",
                  border: "1px solid var(--border)",
                }}
              >
                <div>
                  <div style={{ fontWeight: 600, fontSize: 12.5 }}>{meta.title}</div>
                  <div style={{ fontSize: 11, color: "var(--text-muted)" }}>Slot {meta.index}</div>
                </div>
                <div style={{ fontSize: 12 }}>
                  <span style={{ color: "var(--text-muted)" }}>現在: </span>
                  <strong>{slot?.display ?? "未読込"}</strong>
                </div>
                <select
                  className="select"
                  value={draft.mod}
                  onChange={(e) =>
                    setSlotDraft({
                      ...slotDraft,
                      [meta.index]: { ...draft, mod: e.target.value },
                    })
                  }
                >
                  <option value="">修飾なし</option>
                  {modKeys.map((m) => (
                    <option key={m.name} value={m.name}>
                      {m.label}
                    </option>
                  ))}
                </select>
                <select
                  className="select"
                  value={draft.key}
                  onChange={(e) =>
                    setSlotDraft({
                      ...slotDraft,
                      [meta.index]: { ...draft, key: e.target.value },
                    })
                  }
                >
                  {normalKeys.map((k) => (
                    <option key={k.name} value={k.name}>
                      {k.label} (0x{k.hid_usage.toString(16).toUpperCase().padStart(2, "0")})
                    </option>
                  ))}
                </select>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  disabled={disabled || batchProgress !== null}
                  onClick={() => writeOnboardSlot(meta.index)}
                >
                  書込
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={disabled || batchProgress !== null}
                  onClick={() => clearOnboardSlot(meta.index)}
                  title="空に戻す"
                >
                  クリア
                </button>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}
