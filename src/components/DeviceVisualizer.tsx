import { CheckCircle2, Mic, RotateCcw, RotateCw, XCircle } from "lucide-react";
import type { ControlId, Layer } from "../types";
import { formatActionShort } from "../types";

interface Props {
  layer: Layer;
  layers: Layer[];
  selected: ControlId;
  pressedControls: Record<ControlId, boolean>;
  onSelect: (id: ControlId) => void;
}

const KEY_ICONS: Record<"key_top" | "key_middle" | "key_bottom", typeof Mic> = {
  key_top: Mic,
  key_middle: CheckCircle2,
  key_bottom: XCircle,
};

export function DeviceVisualizer({
  layer,
  layers,
  selected,
  pressedControls,
  onSelect,
}: Props) {
  const getLabel = (id: ControlId) => {
    const b = layer.bindings[id];
    if (!b) return "未設定";
    if (b.label.trim()) return b.label;
    return formatActionShort(b.single, layers);
  };

  const keys: ("key_top" | "key_middle" | "key_bottom")[] = [
    "key_top",
    "key_middle",
    "key_bottom",
  ];

  const knobPressBinding = layer.bindings.knob_press;
  const knobBadges: string[] = [];
  if (knobPressBinding?.double && knobPressBinding.double.type !== "none") knobBadges.push("2x");
  if (knobPressBinding?.long && knobPressBinding.long.type !== "none") knobBadges.push("Long");

  return (
    <div className="au05-stage">
      {/* Knob rotation callouts flanking the top of the vertical body */}
      <div className="au05-rig">
        <div className="au05-turn-rail">
          <button
            type="button"
            className={`au05-turn-pill ${selected === "knob_ccw" ? "selected" : ""} ${
              pressedControls.knob_ccw ? "live-pressed" : ""
            }`}
            onClick={() => onSelect("knob_ccw")}
            title="ノブ左回転 (CCW)"
          >
            <RotateCcw size={14} />
            <span className="au05-turn-dir">左回転</span>
            <span className="au05-turn-val">{getLabel("knob_ccw")}</span>
          </button>

          <button
            type="button"
            className={`au05-turn-pill ${selected === "knob_cw" ? "selected" : ""} ${
              pressedControls.knob_cw ? "live-pressed" : ""
            }`}
            onClick={() => onSelect("knob_cw")}
            title="ノブ右回転 (CW)"
          >
            <RotateCw size={14} />
            <span className="au05-turn-dir">右回転</span>
            <span className="au05-turn-val">{getLabel("knob_cw")}</span>
          </button>
        </div>

        {/* Realistic vertical aluminum stick chassis */}
        <div className="au05-stick-wrap">
          <div className="au05-stick">
            {/* Brand wordmark */}
            <div className="au05-logo">Ulanzi</div>

            {/* 6-slot omnidirectional mic grille */}
            <div className="au05-mic-grille" aria-hidden="true">
              {Array.from({ length: 6 }).map((_, idx) => (
                <span key={idx} className="au05-mic-slit" />
              ))}
            </div>

            {/* Rotary dial with warm LED halo and 4 hairline ticks */}
            <div className="au05-dial-zone">
              <div
                className={`au05-dial-halo ${
                  pressedControls.knob_press ||
                  pressedControls.knob_cw ||
                  pressedControls.knob_ccw
                    ? "active"
                    : ""
                }`}
              />
              <button
                type="button"
                className={`au05-dial ${selected === "knob_press" ? "selected" : ""} ${
                  pressedControls.knob_press ? "live-pressed" : ""
                } ${pressedControls.knob_cw ? "spin-cw" : ""} ${
                  pressedControls.knob_ccw ? "spin-ccw" : ""
                }`}
                onClick={() => onSelect("knob_press")}
                title="ノブ押し込み (Knob Press)"
              >
                <span className="au05-tick au05-tick-t" aria-hidden="true" />
                <span className="au05-tick au05-tick-b" aria-hidden="true" />
                <span className="au05-tick au05-tick-l" aria-hidden="true" />
                <span className="au05-tick au05-tick-r" aria-hidden="true" />
                <span className="au05-dial-caption">PRESS</span>
                <span className="au05-dial-val">{getLabel("knob_press")}</span>
                {knobBadges.length > 0 && (
                  <span className="au05-mini-badges">
                    {knobBadges.map((b) => (
                      <span key={b} className="au05-mini-badge">
                        {b}
                      </span>
                    ))}
                  </span>
                )}
              </button>
            </div>

            {/* 3 vertical white square keycaps with recessed circular dishes & warm LED underglow */}
            <div className="au05-vkeys">
              {keys.map((id) => {
                const Icon = KEY_ICONS[id];
                const b = layer.bindings[id];
                const badges: string[] = [];
                if (b?.single?.type === "hold_key") badges.push("Hold");
                if (b?.double && b.double.type !== "none") badges.push("2x");
                if (b?.long && b.long.type !== "none") badges.push("Long");
                return (
                  <button
                    key={id}
                    type="button"
                    className={`au05-vkey ${selected === id ? "selected" : ""} ${
                      pressedControls[id] ? "live-pressed" : ""
                    }`}
                    onClick={() => onSelect(id)}
                  >
                    <span className="au05-vkey-dish">
                      <Icon size={20} strokeWidth={1.8} />
                    </span>
                    <span className="au05-vkey-label">{getLabel(id)}</span>
                    {badges.length > 0 && (
                      <span className="au05-vkey-badges">
                        {badges.map((tag) => (
                          <span key={tag} className="au05-mini-badge">
                            {tag}
                          </span>
                        ))}
                      </span>
                    )}
                  </button>
                );
              })}
            </div>

            {/* Bottom USB-C port indicator */}
            <div className="au05-usbc" aria-hidden="true" />
          </div>

          {/* Right side physical POWER button detail (non-programmable hardware switch) */}
          <div className="au05-side-edge" aria-hidden="true" title="側面 POWER ボタン (ハードウェア専用)">
            <span className="au05-side-slits">
              <span />
              <span />
            </span>
            <span className="au05-power-dot" />
            <span className="au05-power-text">POWER</span>
          </div>
        </div>
      </div>

      <div style={{ fontSize: 11.5, color: "var(--text-muted)", textAlign: "center" }}>
        キー・ノブをクリックして編集 • 実機を操作するとリアルタイムに発光します
      </div>
    </div>
  );
}
