import type { ControlBinding, ControlId } from "./types";

export interface LayerPreset {
  id: string;
  name: string;
  description: string;
  color: string;
  bindings: Record<ControlId, ControlBinding>;
}

export const LAYER_PRESETS: LayerPreset[] = [
  {
    id: "antigravity-app",
    name: "Antigravity App",
    description: "音声入力(⌃M)・送信/承認(↵ / ⌥↵)・停止/拒否(⌃C / ⌥⇧⌫)・会話切替(⌥↑↓)",
    color: "#38bdf8",
    bindings: {
      key_top: {
        single: { type: "shortcut", modifiers: ["control"], key: "M" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["option"], key: "M" },
        label: "音声 ⌃M / ミュート",
      },
      key_middle: {
        single: { type: "shortcut", modifiers: [], key: "Return" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["option"], key: "Return" },
        label: "送信 ↵ / 承認 ⌥↵",
      },
      key_bottom: {
        single: { type: "shortcut", modifiers: ["control"], key: "C" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["option", "shift"], key: "Backspace" },
        label: "停止 ⌃C / 拒否",
      },
      knob_press: {
        single: { type: "shortcut", modifiers: ["command"], key: "L" },
        double: { type: "switch_layer", mode: "next", target_layer_id: null },
        long: { type: "shortcut", modifiers: ["command"], key: "N" },
        label: "入力欄 ⌘L / 層切替",
      },
      knob_cw: {
        single: { type: "shortcut", modifiers: ["option"], key: "DownArrow" },
        double: { type: "none" },
        long: { type: "none" },
        label: "次の会話 ⌥↓",
      },
      knob_ccw: {
        single: { type: "shortcut", modifiers: ["option"], key: "UpArrow" },
        double: { type: "none" },
        long: { type: "none" },
        label: "前の会話 ⌥↑",
      },
    },
  },
  {
    id: "antigravity-shift-m",
    name: "Antigravity (⇧M + スクロール)",
    description: "音声(⇧M)・送信/承認(↵ / ⌥↵)・停止/拒否(⌃C / ⌥⇧⌫)・ノブ縦スクロール",
    color: "#0ea5e9",
    bindings: {
      key_top: {
        single: { type: "shortcut", modifiers: ["shift"], key: "M" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["control"], key: "M" },
        label: "音声 ⇧M / ⌃M",
      },
      key_middle: {
        single: { type: "shortcut", modifiers: [], key: "Return" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["option"], key: "Return" },
        label: "送信 ↵ / 承認 ⌥↵",
      },
      key_bottom: {
        single: { type: "shortcut", modifiers: ["control"], key: "C" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["option", "shift"], key: "Backspace" },
        label: "停止 ⌃C / 拒否",
      },
      knob_press: {
        single: { type: "shortcut", modifiers: ["command"], key: "L" },
        double: { type: "switch_layer", mode: "next", target_layer_id: null },
        long: { type: "shortcut", modifiers: ["command"], key: "Slash" },
        label: "入力欄 ⌘L / モデル",
      },
      knob_cw: {
        single: { type: "scroll", dx: 0, dy: -3 },
        double: { type: "none" },
        long: { type: "none" },
        label: "Scroll ↓",
      },
      knob_ccw: {
        single: { type: "scroll", dx: 0, dy: 3 },
        double: { type: "none" },
        long: { type: "none" },
        label: "Scroll ↑",
      },
    },
  },
  {
    id: "codex-app",
    name: "Codex.app",
    description: "音声(Hold Fn)・送信/改行(↵ / ⇧↵)・キャンセル/拒否(Esc)・縦スクロール",
    color: "#10b981",
    bindings: {
      key_top: {
        single: { type: "hold_key", modifiers: [], key: "Fn" },
        double: { type: "none" },
        long: { type: "none" },
        label: "音声 (Hold Fn)",
      },
      key_middle: {
        single: { type: "shortcut", modifiers: [], key: "Return" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["shift"], key: "Return" },
        label: "送信 ↵ / 改行 ⇧↵",
      },
      key_bottom: {
        single: { type: "shortcut", modifiers: [], key: "Escape" },
        double: { type: "none" },
        long: { type: "none" },
        label: "キャンセル Esc",
      },
      knob_press: {
        single: { type: "switch_layer", mode: "next", target_layer_id: null },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["command"], key: "N" },
        label: "層切替 / 新規 ⌘N",
      },
      knob_cw: {
        single: { type: "scroll", dx: 0, dy: -3 },
        double: { type: "none" },
        long: { type: "none" },
        label: "Scroll ↓",
      },
      knob_ccw: {
        single: { type: "scroll", dx: 0, dy: 3 },
        double: { type: "none" },
        long: { type: "none" },
        label: "Scroll ↑",
      },
    },
  },
  {
    id: "opencode",
    name: "OpenCode",
    description: "OS音声(Hold Fn)・送信/改行(↵ / ⇧↵)・安全中断(Esc)・コマンドパレット(⌃P)",
    color: "#f97316",
    bindings: {
      key_top: {
        single: { type: "hold_key", modifiers: [], key: "Fn" },
        double: { type: "none" },
        long: { type: "none" },
        label: "音声 (Hold Fn)",
      },
      key_middle: {
        single: { type: "shortcut", modifiers: [], key: "Return" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["shift"], key: "Return" },
        label: "送信 ↵ / 改行 ⇧↵",
      },
      key_bottom: {
        single: { type: "shortcut", modifiers: [], key: "Escape" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["control"], key: "G" },
        label: "中断 Esc / ⌃G",
      },
      knob_press: {
        single: { type: "shortcut", modifiers: ["control"], key: "P" },
        double: { type: "switch_layer", mode: "next", target_layer_id: null },
        long: { type: "none" },
        label: "パレット ⌃P / 層",
      },
      knob_cw: {
        single: { type: "scroll", dx: 0, dy: -3 },
        double: { type: "none" },
        long: { type: "none" },
        label: "Scroll ↓",
      },
      knob_ccw: {
        single: { type: "scroll", dx: 0, dy: 3 },
        double: { type: "none" },
        long: { type: "none" },
        label: "Scroll ↑",
      },
    },
  },
  {
    id: "vscode",
    name: "VS Code",
    description: "OS音声(Hold Fn)・送信/確定(↵ / ⌘↵)・キャンセル/削除(Esc / ⌘⌫)・チャット(⌘L)",
    color: "#3b82f6",
    bindings: {
      key_top: {
        single: { type: "hold_key", modifiers: [], key: "Fn" },
        double: { type: "none" },
        long: { type: "none" },
        label: "音声 (Hold Fn)",
      },
      key_middle: {
        single: { type: "shortcut", modifiers: [], key: "Return" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["command"], key: "Return" },
        label: "送信 ↵ / 確定 ⌘↵",
      },
      key_bottom: {
        single: { type: "shortcut", modifiers: [], key: "Escape" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["command"], key: "Backspace" },
        label: "取消 Esc / ⌘⌫",
      },
      knob_press: {
        single: { type: "shortcut", modifiers: ["command"], key: "L" },
        double: { type: "switch_layer", mode: "next", target_layer_id: null },
        long: { type: "shortcut", modifiers: ["command"], key: "I" },
        label: "チャット ⌘L / ⌘I",
      },
      knob_cw: {
        single: { type: "scroll", dx: 0, dy: -3 },
        double: { type: "none" },
        long: { type: "none" },
        label: "Scroll ↓",
      },
      knob_ccw: {
        single: { type: "scroll", dx: 0, dy: 3 },
        double: { type: "none" },
        long: { type: "none" },
        label: "Scroll ↑",
      },
    },
  },
  {
    id: "antigravity-cli",
    name: "Antigravity CLI (agy)",
    description: "音声入力(F5) / Live(F6)・送信(↵)・中断(⌃C / Esc)・スクロール",
    color: "#34d399",
    bindings: {
      key_top: {
        single: { type: "shortcut", modifiers: [], key: "F5" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: [], key: "F6" },
        label: "音声 F5 / Live F6",
      },
      key_middle: {
        single: { type: "shortcut", modifiers: [], key: "Return" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["shift"], key: "Return" },
        label: "送信 ↵ / 改行 ⇧↵",
      },
      key_bottom: {
        single: { type: "shortcut", modifiers: ["control"], key: "C" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: [], key: "Escape" },
        label: "中断 ⌃C / Esc",
      },
      knob_press: {
        single: { type: "switch_layer", mode: "next", target_layer_id: null },
        double: { type: "none" },
        long: { type: "none" },
        label: "次のレイヤー",
      },
      knob_cw: {
        single: { type: "scroll", dx: 0, dy: -3 },
        double: { type: "none" },
        long: { type: "none" },
        label: "Scroll ↓",
      },
      knob_ccw: {
        single: { type: "scroll", dx: 0, dy: 3 },
        double: { type: "none" },
        long: { type: "none" },
        label: "Scroll ↑",
      },
    },
  },
  {
    id: "macos-dictation",
    name: "macOS 音声入力 (Fn Hold)",
    description: "Fn長押し音声入力・Enter / ⌘Enter・Esc / ⇧Enter・スクロール",
    color: "#fbbf24",
    bindings: {
      key_top: {
        single: { type: "hold_key", modifiers: [], key: "Fn" },
        double: { type: "none" },
        long: { type: "none" },
        label: "音声 (Hold Fn)",
      },
      key_middle: {
        single: { type: "shortcut", modifiers: [], key: "Return" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["command"], key: "Return" },
        label: "確定 ↵ / ⌘↵",
      },
      key_bottom: {
        single: { type: "shortcut", modifiers: [], key: "Escape" },
        double: { type: "none" },
        long: { type: "shortcut", modifiers: ["shift"], key: "Return" },
        label: "キャンセル / ⇧↵",
      },
      knob_press: {
        single: { type: "media_key", media: "play_pause" },
        double: { type: "switch_layer", mode: "next", target_layer_id: null },
        long: { type: "media_key", media: "mute" },
        label: "再生 / 層切替",
      },
      knob_cw: {
        single: { type: "scroll", dx: 0, dy: -3 },
        double: { type: "none" },
        long: { type: "none" },
        label: "Scroll ↓",
      },
      knob_ccw: {
        single: { type: "scroll", dx: 0, dy: 3 },
        double: { type: "none" },
        long: { type: "none" },
        label: "Scroll ↑",
      },
    },
  },
  {
    id: "media-control",
    name: "Media & Volume",
    description: "前曲 / 再生・一時停止 / 次曲・ノブで音量調整＆ミュート",
    color: "#a78bfa",
    bindings: {
      key_top: {
        single: { type: "media_key", media: "prev_track" },
        double: { type: "none" },
        long: { type: "none" },
        label: "前の曲",
      },
      key_middle: {
        single: { type: "media_key", media: "play_pause" },
        double: { type: "none" },
        long: { type: "none" },
        label: "再生 / 一時停止",
      },
      key_bottom: {
        single: { type: "media_key", media: "next_track" },
        double: { type: "none" },
        long: { type: "none" },
        label: "次の曲",
      },
      knob_press: {
        single: { type: "media_key", media: "mute" },
        double: { type: "switch_layer", mode: "next", target_layer_id: null },
        long: { type: "none" },
        label: "ミュート / 層切替",
      },
      knob_cw: {
        single: { type: "media_key", media: "volume_up" },
        double: { type: "none" },
        long: { type: "none" },
        label: "音量 +",
      },
      knob_ccw: {
        single: { type: "media_key", media: "volume_down" },
        double: { type: "none" },
        long: { type: "none" },
        label: "音量 -",
      },
    },
  },
];
