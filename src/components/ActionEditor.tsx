import { useState } from "react";
import { Keyboard, Mic, Sparkles } from "lucide-react";
import type {
  Action,
  ControlBinding,
  ControlId,
  KeyCatalogItem,
  Layer,
  LayerSwitchMode,
  MediaAction,
  Modifier,
} from "../types";
import { CONTROL_META, MEDIA_LABELS, formatActionShort, modSymbol } from "../types";

interface Props {
  controlId: ControlId;
  binding: ControlBinding;
  layers: Layer[];
  keyCatalog: KeyCatalogItem[];
  onChange: (next: ControlBinding) => void;
}

type GestureSlot = "single" | "double" | "long";

const ALL_MODIFIERS: { id: Modifier; label: string }[] = [
  { id: "command", label: "⌘ Cmd" },
  { id: "shift", label: "⇧ Shift" },
  { id: "option", label: "⌥ Opt" },
  { id: "control", label: "⌃ Ctrl" },
  { id: "fn", label: "🌐 Fn" },
];

function domKeyToCatalogName(e: KeyboardEvent): string | null {
  const code = e.code;
  if (code.startsWith("Key") && code.length === 4) return code.slice(3);
  if (code.startsWith("Digit") && code.length === 6) return code.slice(5);
  const map: Record<string, string> = {
    Enter: "Return",
    Escape: "Escape",
    Backspace: "Backspace",
    Delete: "ForwardDelete",
    Tab: "Tab",
    Space: "Space",
    Minus: "Minus",
    Equal: "Equal",
    BracketLeft: "LeftBracket",
    BracketRight: "RightBracket",
    Backslash: "Backslash",
    Semicolon: "Semicolon",
    Quote: "Quote",
    Backquote: "Grave",
    Comma: "Comma",
    Period: "Period",
    Slash: "Slash",
    ArrowUp: "UpArrow",
    ArrowDown: "DownArrow",
    ArrowLeft: "LeftArrow",
    ArrowRight: "RightArrow",
    Home: "Home",
    End: "End",
    PageUp: "PageUp",
    PageDown: "PageDown",
  };
  if (map[code]) return map[code];
  if (/^F([1-9]|1[0-9]|20)$/.test(code)) return code;
  return null;
}

export function ActionEditor({ controlId, binding, layers, keyCatalog, onChange }: Props) {
  const meta = CONTROL_META[controlId];
  const [slot, setSlot] = useState<GestureSlot>("single");
  const [capturing, setCapturing] = useState(false);

  const activeSlot: GestureSlot = meta.isRotation ? "single" : slot;
  const action: Action = binding[activeSlot] ?? { type: "none" };

  const setAction = (nextAction: Action) => {
    onChange({
      ...binding,
      [activeSlot]: nextAction,
    });
  };

  const changeActionType = (nextType: Action["type"]) => {
    switch (nextType) {
      case "none":
        setAction({ type: "none" });
        break;
      case "shortcut":
        setAction({ type: "shortcut", modifiers: [], key: "Return" });
        break;
      case "hold_key":
        setAction({ type: "hold_key", modifiers: [], key: "Fn" });
        break;
      case "media_key":
        setAction({ type: "media_key", media: "play_pause" });
        break;
      case "scroll":
        setAction({ type: "scroll", dx: 0, dy: controlId === "knob_cw" ? -3 : 3 });
        break;
      case "switch_layer":
        setAction({
          type: "switch_layer",
          mode: "next",
          target_layer_id: layers[0]?.id ?? null,
        });
        break;
      case "shell_command":
        setAction({ type: "shell_command", command: "" });
        break;
      case "type_text":
        setAction({ type: "type_text", text: "" });
        break;
    }
  };

  const toggleModifier = (mod: Modifier) => {
    if (action.type !== "shortcut" && action.type !== "hold_key") return;
    const exists = action.modifiers.includes(mod);
    const nextMods = exists
      ? action.modifiers.filter((m) => m !== mod)
      : [...action.modifiers, mod];
    setAction({ ...action, modifiers: nextMods });
  };

  const startCapture = () => {
    setCapturing(true);
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const keyName = domKeyToCatalogName(e);
      if (!keyName) return; // Wait for non-modifier key
      const mods: Modifier[] = [];
      if (e.metaKey) mods.push("command");
      if (e.shiftKey) mods.push("shift");
      if (e.altKey) mods.push("option");
      if (e.ctrlKey) mods.push("control");

      if (action.type === "hold_key") {
        setAction({ type: "hold_key", modifiers: mods, key: keyName });
      } else {
        setAction({ type: "shortcut", modifiers: mods, key: keyName });
      }
      setCapturing(false);
      window.removeEventListener("keydown", onKeyDown, true);
    };
    window.addEventListener("keydown", onKeyDown, true);
    window.setTimeout(() => {
      setCapturing(false);
      window.removeEventListener("keydown", onKeyDown, true);
    }, 6000);
  };

  const isHoldSingle = !meta.isRotation && binding.single.type === "hold_key";

  return (
    <div className="card">
      <div className="row" style={{ justifyContent: "space-between", marginBottom: 12 }}>
        <div>
          <h3 className="card-title">{meta.title}</h3>
          <p className="card-desc" style={{ marginBottom: 0 }}>
            {meta.isRotation
              ? "ノブを1クリック回すたびに実行するアクションを設定します"
              : "単押し・ダブルタップ・長押し、または Hold-to-Talk（押している間キー維持）を設定できます"}
          </p>
        </div>
        <span className="badge">Slot {meta.index}</span>
      </div>

      <div className="field">
        <label className="field-label" htmlFor="ctrl-label">
          表示ラベル（キーキャップ上の名前）
        </label>
        <input
          id="ctrl-label"
          className="input"
          value={binding.label}
          placeholder={formatActionShort(binding.single, layers)}
          onChange={(e) => onChange({ ...binding, label: e.target.value })}
        />
      </div>

      {!meta.isRotation && (
        <div className="gesture-tabs">
          <button
            type="button"
            className={`gesture-tab ${activeSlot === "single" ? "active" : ""}`}
            onClick={() => setSlot("single")}
          >
            単押し / Hold ({formatActionShort(binding.single, layers)})
          </button>
          <button
            type="button"
            className={`gesture-tab ${activeSlot === "double" ? "active" : ""}`}
            onClick={() => setSlot("double")}
            disabled={isHoldSingle}
            title={isHoldSingle ? "Hold-to-Talk 設定時はダブルタップ無効" : undefined}
          >
            ダブルタップ ({formatActionShort(binding.double, layers)})
          </button>
          <button
            type="button"
            className={`gesture-tab ${activeSlot === "long" ? "active" : ""}`}
            onClick={() => setSlot("long")}
            disabled={isHoldSingle}
            title={isHoldSingle ? "Hold-to-Talk 設定時は長押し無効" : undefined}
          >
            長押し ({formatActionShort(binding.long, layers)})
          </button>
        </div>
      )}

      <div className="field">
        <label className="field-label" htmlFor="action-type">
          アクション種別
        </label>
        <select
          id="action-type"
          className="select"
          value={action.type}
          onChange={(e) => changeActionType(e.target.value as Action["type"])}
        >
          <option value="none">未設定 (無効)</option>
          <option value="shortcut">キーボードショートカット</option>
          {!meta.isRotation && activeSlot === "single" && (
            <option value="hold_key">Hold-to-Talk（押している間キーを維持）</option>
          )}
          <option value="media_key">メディア・音量・画面輝度</option>
          <option value="scroll">マウススクロール（縦 / 横）</option>
          <option value="switch_layer">レイヤー切り替え</option>
          <option value="type_text">定型テキスト入力</option>
          <option value="shell_command">シェルコマンド実行 (zsh)</option>
        </select>
      </div>

      {(action.type === "shortcut" || action.type === "hold_key") && (
        <>
          <div className="field">
            <span className="field-label">修飾キー</span>
            <div className="row-wrap">
              {ALL_MODIFIERS.map((m) => (
                <button
                  key={m.id}
                  type="button"
                  className={`mod-chip ${action.modifiers.includes(m.id) ? "active" : ""}`}
                  onClick={() => toggleModifier(m.id)}
                >
                  {m.label}
                </button>
              ))}
            </div>
          </div>

          <div className="field">
            <label className="field-label" htmlFor="key-select">
              キー
            </label>
            <div className="row">
              <select
                id="key-select"
                className="select"
                value={action.key}
                onChange={(e) => setAction({ ...action, key: e.target.value })}
              >
                {keyCatalog.map((k) => (
                  <option key={k.name} value={k.name}>
                    {k.label} ({k.name})
                  </option>
                ))}
              </select>
              <button
                type="button"
                className={`btn ${capturing ? "btn-primary" : ""}`}
                style={{ whiteSpace: "nowrap" }}
                onClick={startCapture}
              >
                <Keyboard size={14} />
                {capturing ? "キーを入力..." : "キー記録"}
              </button>
            </div>
          </div>

          <div className="row-wrap" style={{ marginTop: 4 }}>
            <span style={{ fontSize: 11.5, color: "var(--text-muted)" }}>クイックプリセット:</span>
            {action.type === "hold_key" ? (
              <>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    setAction({ type: "hold_key", modifiers: ["control"], key: "M" })
                  }
                >
                  <Mic size={12} /> Hold ⌃M (Antigravity 音声)
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    setAction({ type: "hold_key", modifiers: ["shift"], key: "M" })
                  }
                >
                  <Mic size={12} /> Hold ⇧M
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => setAction({ type: "hold_key", modifiers: [], key: "Fn" })}
                >
                  <Mic size={12} /> Hold Fn (macOS 音声入力)
                </button>
              </>
            ) : (
              <>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    setAction({ type: "shortcut", modifiers: ["control"], key: "M" })
                  }
                >
                  ⌃M (AGY音声)
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    setAction({ type: "shortcut", modifiers: ["shift"], key: "M" })
                  }
                >
                  ⇧M (録音)
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    setAction({ type: "shortcut", modifiers: ["option"], key: "M" })
                  }
                >
                  ⌥M (ミュート)
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => setAction({ type: "shortcut", modifiers: [], key: "Return" })}
                >
                  Enter ↵
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    setAction({ type: "shortcut", modifiers: ["option"], key: "Return" })
                  }
                >
                  ⌥Enter (承認)
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    setAction({ type: "shortcut", modifiers: ["control"], key: "C" })
                  }
                >
                  ⌃C (停止)
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    setAction({
                      type: "shortcut",
                      modifiers: ["option", "shift"],
                      key: "Backspace",
                    })
                  }
                >
                  ⌥⇧⌫ (拒否)
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    setAction({ type: "shortcut", modifiers: ["command"], key: "L" })
                  }
                >
                  ⌘L (入力欄)
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    setAction({ type: "shortcut", modifiers: ["shift"], key: "Return" })
                  }
                >
                  ⇧Enter (改行)
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => setAction({ type: "shortcut", modifiers: [], key: "Escape" })}
                >
                  Esc
                </button>
              </>
            )}
          </div>

          <div style={{ marginTop: 12, fontSize: 12, color: "var(--text-muted)" }}>
            プレビュー:{" "}
            <strong style={{ color: "var(--text)" }}>
              {action.type === "hold_key" ? "Hold " : ""}
              {action.modifiers.map(modSymbol).join("+")}
              {action.modifiers.length > 0 ? "+" : ""}
              {action.key}
            </strong>
          </div>
        </>
      )}

      {action.type === "media_key" && (
        <div className="field">
          <label className="field-label" htmlFor="media-select">
            メディアアクション
          </label>
          <select
            id="media-select"
            className="select"
            value={action.media}
            onChange={(e) =>
              setAction({ type: "media_key", media: e.target.value as MediaAction })
            }
          >
            {(Object.keys(MEDIA_LABELS) as MediaAction[]).map((m) => (
              <option key={m} value={m}>
                {MEDIA_LABELS[m]}
              </option>
            ))}
          </select>
        </div>
      )}

      {action.type === "scroll" && (
        <div className="row" style={{ gap: 12 }}>
          <div className="field" style={{ flex: 1 }}>
            <label className="field-label" htmlFor="scroll-dy">
              縦スクロール量 (dy: +上 / -下)
            </label>
            <input
              id="scroll-dy"
              type="number"
              className="input"
              value={action.dy}
              onChange={(e) => setAction({ ...action, dy: Number(e.target.value) || 0 })}
            />
          </div>
          <div className="field" style={{ flex: 1 }}>
            <label className="field-label" htmlFor="scroll-dx">
              横スクロール量 (dx: +左 / -右)
            </label>
            <input
              id="scroll-dx"
              type="number"
              className="input"
              value={action.dx}
              onChange={(e) => setAction({ ...action, dx: Number(e.target.value) || 0 })}
            />
          </div>
        </div>
      )}

      {action.type === "switch_layer" && (
        <>
          <div className="field">
            <label className="field-label" htmlFor="layer-mode">
              切り替え方式
            </label>
            <select
              id="layer-mode"
              className="select"
              value={action.mode}
              onChange={(e) =>
                setAction({ ...action, mode: e.target.value as LayerSwitchMode })
              }
            >
              <option value="next">次のレイヤーへ循環</option>
              <option value="prev">前のレイヤーへ循環</option>
              <option value="set">指定レイヤーへ固定切替</option>
              {!meta.isRotation && activeSlot === "single" && (
                <option value="momentary">押している間だけ一時切替 (MO)</option>
              )}
            </select>
          </div>
          {(action.mode === "set" || action.mode === "momentary") && (
            <div className="field">
              <label className="field-label" htmlFor="layer-target">
                対象レイヤー
              </label>
              <select
                id="layer-target"
                className="select"
                value={action.target_layer_id ?? ""}
                onChange={(e) =>
                  setAction({ ...action, target_layer_id: e.target.value || null })
                }
              >
                {layers.map((l) => (
                  <option key={l.id} value={l.id}>
                    {l.name}
                  </option>
                ))}
              </select>
            </div>
          )}
        </>
      )}

      {action.type === "type_text" && (
        <div className="field">
          <label className="field-label" htmlFor="type-text">
            入力する文字列（日本語・Unicode 対応）
          </label>
          <textarea
            id="type-text"
            className="textarea"
            rows={3}
            value={action.text}
            placeholder="例: LGTM! / お疲れ様です。"
            onChange={(e) => setAction({ type: "type_text", text: e.target.value })}
          />
        </div>
      )}

      {action.type === "shell_command" && (
        <div className="field">
          <label className="field-label" htmlFor="shell-cmd">
            実行コマンド（/bin/zsh -lc で非同期実行）
          </label>
          <input
            id="shell-cmd"
            className="input"
            style={{ fontFamily: "var(--font-mono)" }}
            value={action.command}
            placeholder='例: open -a "Cursor" や osascript -e ...'
            onChange={(e) => setAction({ type: "shell_command", command: e.target.value })}
          />
        </div>
      )}

      {!meta.isRotation && activeSlot === "single" && action.type === "hold_key" && (
        <div
          style={{
            marginTop: 14,
            padding: "9px 11px",
            borderRadius: 8,
            background: "var(--accent-soft)",
            fontSize: 12,
            display: "flex",
            gap: 8,
            alignItems: "flex-start",
          }}
        >
          <Sparkles size={15} style={{ flexShrink: 0, marginTop: 2, color: "var(--accent)" }} />
          <span>
            Hold-to-Talk モードでは物理キーを押した瞬間にキーを押し続け、離した瞬間に解放します。
            macOS の音声入力ショートカット（Fn 押しっぱなし等）とそのまま連携できます。
          </span>
        </div>
      )}
    </div>
  );
}
