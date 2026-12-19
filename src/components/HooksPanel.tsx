import { useEffect, useState } from "react";
import {
  Bell,
  Check,
  Copy,
  Download,
  Radio,
  RefreshCw,
  Rocket,
  RotateCcw,
  Sparkles,
  Terminal,
  Trash2,
} from "lucide-react";

import { api } from "../api";
import type {
  AntigravityHooksStatus,
  ClaudeHooksStatus,
  DeviceSnapshot,
  HookLedPatterns,
  HooksConfig,
  HookStatus,
} from "../types";

interface Props {
  hooksConfig: HooksConfig;
  hookStatus: HookStatus;
  snapshot: DeviceSnapshot;
  onChangeConfig: (next: HooksConfig) => void;
  onHookStatusChange: (st: HookStatus) => void;
  onNotify: (msg: string) => void;
}

type StateKey = keyof HookLedPatterns;

const STATE_META: {
  key: StateKey;
  label: string;
  desc: string;
  badgeColor: string;
}[] = [
  {
    key: "waiting",
    label: "承認・入力待ち",
    desc: "PermissionRequest / idle_prompt（呼吸で待機を通知）",
    badgeColor: "#fbbf24",
  },
  {
    key: "working",
    label: "AI 処理中",
    desc: "UserPromptSubmit / PreToolUse（実行中インジケータ）",
    badgeColor: "#38bdf8",
  },
  {
    key: "attention",
    label: "エラー・要確認",
    desc: "異常終了・キャンセル・割り込み通知",
    badgeColor: "#f87171",
  },
  {
    key: "listening",
    label: "音声入力中",
    desc: "マイク録音・音声コマンド待機",
    badgeColor: "#a78bfa",
  },
  {
    key: "done",
    label: "タスク完了",
    desc: "Stop / ビルド完了（設定秒数後に待機へ自動復帰）",
    badgeColor: "#4ade80",
  },
  {
    key: "idle",
    label: "通常待機 (Idle)",
    desc: "通知解除後・セッション終了後のベース状態",
    badgeColor: "#94a3b8",
  },
];

const DEFAULT_PATTERNS: HookLedPatterns = {
  idle: [0, 0, 0, 0],
  working: [0, 0, 0, 1],
  waiting: [0, 2, 0, 0],
  attention: [0, 0, 2, 0],
  listening: [2, 0, 0, 0],
  done: [2, 2, 2, 2],
};

const LED_SHORT = ["K1", "K2", "K3", "Knob"];
const LED_MODE_TEXT = ["消灯", "常灯", "呼吸"];

function LedPill({ idx, mode, onClick }: { idx: number; mode: number; onClick?: () => void }) {
  const cls = mode === 2 ? "led-dot breathe" : mode === 1 ? "led-dot solid" : "led-dot off";
  if (onClick) {
    return (
      <button
        type="button"
        className={`led-chip ${mode === 2 ? "is-breathe" : mode === 1 ? "is-solid" : ""}`}
        onClick={onClick}
        title={`${LED_SHORT[idx]}: ${LED_MODE_TEXT[mode] ?? "消灯"}（クリックで切替）`}
      >
        <span className={cls} />
        <span>{LED_SHORT[idx]}</span>
        <span className="led-chip-mode">{LED_MODE_TEXT[mode] ?? "消灯"}</span>
      </button>
    );
  }
  return (
    <span className={`led-chip static ${mode === 2 ? "is-breathe" : mode === 1 ? "is-solid" : ""}`}>
      <span className={cls} />
      <span>{LED_SHORT[idx]}</span>
      <span className="led-chip-mode">{LED_MODE_TEXT[mode] ?? "消灯"}</span>
    </span>
  );
}

export function HooksPanel({
  hooksConfig,
  hookStatus,
  snapshot,
  onChangeConfig,
  onHookStatusChange,
  onNotify,
}: Props) {
  const [portDraft, setPortDraft] = useState(String(hooksConfig.port));
  const [claudeStatus, setClaudeStatus] = useState<ClaudeHooksStatus | null>(null);
  const [agyStatus, setAgyStatus] = useState<AntigravityHooksStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  useEffect(() => {
    setPortDraft(String(hooksConfig.port));
  }, [hooksConfig.port]);

  const refreshClaudeStatus = async () => {
    try {
      const st = await api.getClaudeHooksStatus();
      setClaudeStatus(st);
    } catch (e) {
      onNotify(`Claude Code 設定の読込エラー: ${String(e)}`);
    }
  };

  const refreshAgyStatus = async () => {
    try {
      const st = await api.getAntigravityHooksStatus();
      setAgyStatus(st);
    } catch (e) {
      onNotify(`Antigravity 設定の読込エラー: ${String(e)}`);
    }
  };

  useEffect(() => {
    refreshClaudeStatus();
    refreshAgyStatus();
  }, []);

  const applyPort = () => {
    const parsed = Number(portDraft);
    if (!Number.isInteger(parsed) || parsed < 1024 || parsed > 65535) {
      onNotify("ポート番号は 1024〜65535 の整数を指定してください");
      return;
    }
    onChangeConfig({ ...hooksConfig, port: parsed });
    onNotify(`待受ポートを ${parsed} に更新しました`);
  };

  const triggerTest = async (stateKey: StateKey, label: string) => {
    try {
      const st = await api.triggerHookState(stateKey, undefined, `テスト: ${label}`);
      onHookStatusChange(st);
      if (!snapshot.device_online) {
        onNotify(`状態 "${label}" を記録しました（AU05 オフラインのため LED 未送信）`);
      } else {
        onNotify(`AU05 の LED を「${label}」へ切り替えました`);
      }
    } catch (e) {
      onNotify(`LED 切替エラー: ${String(e)}`);
    }
  };

  const cyclePatternLed = (stateKey: StateKey, ledIdx: number) => {
    const cur = hooksConfig.patterns[stateKey];
    const nextTuple: [number, number, number, number] = [cur[0], cur[1], cur[2], cur[3]];
    nextTuple[ledIdx] = (nextTuple[ledIdx] + 1) % 3;
    onChangeConfig({
      ...hooksConfig,
      patterns: {
        ...hooksConfig.patterns,
        [stateKey]: nextTuple,
      },
    });
  };

  const handleInstallClaude = async () => {
    setBusy(true);
    try {
      const st = await api.installClaudeHooks();
      setClaudeStatus(st);
      onNotify("~/.claude/settings.json に VibeKey Hooks を登録しました");
    } catch (e) {
      onNotify(`Claude Hooks 導入エラー: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleUninstallClaude = async () => {
    setBusy(true);
    try {
      const st = await api.uninstallClaudeHooks();
      setClaudeStatus(st);
      onNotify("~/.claude/settings.json から VibeKey Hooks を解除しました");
    } catch (e) {
      onNotify(`Claude Hooks 解除エラー: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleInstallAgy = async () => {
    setBusy(true);
    try {
      const st = await api.installAntigravityHooks();
      setAgyStatus(st);
      onNotify("~/.gemini/config/hooks.json に Antigravity Hooks を登録しました");
    } catch (e) {
      onNotify(`Antigravity Hooks 導入エラー: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleUninstallAgy = async () => {
    setBusy(true);
    try {
      const st = await api.uninstallAntigravityHooks();
      setAgyStatus(st);
      onNotify("~/.gemini/config/hooks.json から VibeKey Hooks を解除しました");
    } catch (e) {
      onNotify(`Antigravity Hooks 解除エラー: ${String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const copyText = async (id: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedId(id);
      window.setTimeout(() => setCopiedId((cur) => (cur === id ? null : cur)), 1600);
    } catch {
      onNotify("クリップボードへのコピーに失敗しました");
    }
  };

  const baseUrl = `http://127.0.0.1:${hooksConfig.port}`;
  const snippetWaiting = `curl -s ${baseUrl}/state/waiting`;
  const snippetBuild = `npm run build && curl -s ${baseUrl}/state/done || curl -s ${baseUrl}/state/attention`;
  const snippetCustom = `curl -s -X POST ${baseUrl}/state -H 'Content-Type: application/json' -d '{"leds":[0,2,0,1],"message":"レビュー待ち","ttl_sec":30}'`;
  const snippetCodex = `notify = ["sh", "-c", "printf '%s' \\"$1\\" | curl -sS --max-time 1 -X POST ${baseUrl}/hooks/codex -H 'Content-Type: application/json' --data-binary @- >/dev/null 2>&1 || true", "--"]`;

  const portMismatch =
    claudeStatus?.installed &&
    claudeStatus.installed_port !== null &&
    claudeStatus.installed_port !== hooksConfig.port;

  const agyPortMismatch =
    agyStatus?.installed &&
    agyStatus.installed_port !== null &&
    agyStatus.installed_port !== hooksConfig.port;

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="settings-grid">
        {/* Card 1: Local LED Hook Server & Live Test */}
        <div className="card">
          <h3 className="card-title">
            <Radio size={16} /> ローカル LED 通知サーバー
          </h3>
          <p className="card-desc">
            <code>127.0.0.1</code> 専用（外部通信ゼロ）。AI エージェントの承認待ち・完了や任意のシェルコマンドから
            AU05 の 4 灯 LED をリアルタイムに点灯・呼吸させます。
          </p>

          <div className="hook-status-box">
            <div className="row" style={{ justifyContent: "space-between" }}>
              <div className="row" style={{ gap: 8 }}>
                <span className={`dot ${hookStatus.running ? "online" : "offline"}`} />
                <strong>
                  {hookStatus.running
                    ? `待受中: ${baseUrl}`
                    : hooksConfig.enabled
                      ? "停止中（起動エラー）"
                      : "無効"}
                </strong>
              </div>
              <span className="badge">
                現在: {STATE_META.find((m) => m.key === hookStatus.current_state)?.label ?? hookStatus.current_state}
              </span>
            </div>

            {hookStatus.bind_error && (
              <div style={{ fontSize: 12, color: "var(--danger)" }}>{hookStatus.bind_error}</div>
            )}

            <div className="row" style={{ flexWrap: "wrap", gap: 6, marginTop: 4 }}>
              {hookStatus.current_leds.map((m, idx) => (
                <LedPill key={idx} idx={idx} mode={m} />
              ))}
            </div>

            {(hookStatus.current_source || hookStatus.current_message) && (
              <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>
                {hookStatus.updated_at && <span>[{hookStatus.updated_at}] </span>}
                {hookStatus.current_source && <strong>{hookStatus.current_source}</strong>}
                {hookStatus.current_message && <span> — {hookStatus.current_message}</span>}
              </div>
            )}
          </div>

          <div style={{ display: "flex", flexDirection: "column", gap: 10, marginTop: 12 }}>
            <label className="switch-row">
              <span>ローカル HTTP サーバーを有効にする</span>
              <input
                type="checkbox"
                {...({ switch: "" } as Record<string, string>)}
                checked={hooksConfig.enabled}
                onChange={(e) => onChangeConfig({ ...hooksConfig, enabled: e.target.checked })}
              />
            </label>

            <label className="switch-row">
              <span>AU05 のキーを押したら通知（呼吸）を自動クリア</span>
              <input
                type="checkbox"
                {...({ switch: "" } as Record<string, string>)}
                checked={hooksConfig.clear_on_key_press}
                onChange={(e) =>
                  onChangeConfig({ ...hooksConfig, clear_on_key_press: e.target.checked })
                }
              />
            </label>

            <div className="row" style={{ gap: 10, flexWrap: "wrap" }}>
              <div className="field" style={{ flex: "1 1 130px" }}>
                <label className="field-label" htmlFor="hooks-port">
                  ローカルポート
                </label>
                <div className="row" style={{ gap: 6 }}>
                  <input
                    id="hooks-port"
                    type="number"
                    min={1024}
                    max={65535}
                    className="input"
                    value={portDraft}
                    onChange={(e) => setPortDraft(e.target.value)}
                  />
                  <button type="button" className="btn btn-sm" onClick={applyPort}>
                    適用
                  </button>
                </div>
              </div>

              <div className="field" style={{ flex: "1 1 150px" }}>
                <label className="field-label" htmlFor="hooks-done-ttl">
                  完了通知の自動復帰 (秒 / 0=維持)
                </label>
                <input
                  id="hooks-done-ttl"
                  type="number"
                  min={0}
                  max={600}
                  className="input"
                  value={hooksConfig.auto_clear_done_seconds}
                  onChange={(e) =>
                    onChangeConfig({
                      ...hooksConfig,
                      auto_clear_done_seconds: Math.max(0, Number(e.target.value) || 0),
                    })
                  }
                />
              </div>
            </div>
          </div>

          <div className="field" style={{ marginTop: 14 }}>
            <span className="field-label">実機 LED 動作テスト</span>
            <div className="row" style={{ flexWrap: "wrap", gap: 6 }}>
              {STATE_META.map((m) => (
                <button
                  key={m.key}
                  type="button"
                  className={`btn btn-sm ${hookStatus.current_state === m.key ? "btn-primary" : ""}`}
                  onClick={() => triggerTest(m.key, m.label)}
                >
                  <span
                    style={{
                      width: 7,
                      height: 7,
                      borderRadius: "50%",
                      background: m.badgeColor,
                      display: "inline-block",
                    }}
                  />
                  {m.label}
                </button>
              ))}
            </div>
          </div>
        </div>

        {/* Card 2: Claude Code Hooks One-Click Setup */}
        <div className="card">
          <div className="row" style={{ justifyContent: "space-between", alignItems: "flex-start" }}>
            <div>
              <h3 className="card-title">
                <Sparkles size={16} /> Claude Code Hooks 自動連携
              </h3>
              <p className="card-desc">
                <code>~/.claude/settings.json</code> にローカル通知 Hook を安全に追加します。
                既存のユーザー設定や他の Hooks は保持され、アプリ未起動時も Claude Code をブロックしません。
              </p>
            </div>
            <button
              type="button"
              className="btn btn-sm"
              onClick={refreshClaudeStatus}
              title="設定ファイルを再読み込み"
            >
              <RefreshCw size={13} />
            </button>
          </div>

          <div className="hook-status-box">
            <div className="row" style={{ justifyContent: "space-between" }}>
              <div className="row" style={{ gap: 8 }}>
                <span className={`dot ${claudeStatus?.installed ? "online" : "offline"}`} />
                <strong>{claudeStatus?.installed ? "導入済み" : "未導入"}</strong>
              </div>
              {claudeStatus?.installed_port && (
                <span className="badge">Port {claudeStatus.installed_port}</span>
              )}
            </div>
            <div style={{ fontSize: 11.5, color: "var(--text-muted)", wordBreak: "break-all" }}>
              設定ファイル: <code>{claudeStatus?.settings_path ?? "~/.claude/settings.json"}</code>
            </div>
            {claudeStatus && claudeStatus.installed_events.length > 0 && (
              <div className="row" style={{ flexWrap: "wrap", gap: 4 }}>
                {claudeStatus.installed_events.map((ev) => (
                  <span key={ev} className="badge" style={{ fontSize: 10.5 }}>
                    {ev}
                  </span>
                ))}
              </div>
            )}
            {portMismatch && (
              <div style={{ fontSize: 12, color: "var(--warn)" }}>
                ポート番号が変更されています。「再セットアップ」で最新ポート ({hooksConfig.port}) に更新してください。
              </div>
            )}
          </div>

          <div className="row" style={{ gap: 8, marginTop: 12, flexWrap: "wrap" }}>
            <button
              type="button"
              className="btn btn-primary"
              disabled={busy}
              onClick={handleInstallClaude}
            >
              <Download size={14} />
              {claudeStatus?.installed ? "最新設定で再セットアップ" : "Claude Code にワンクリック導入"}
            </button>
            {claudeStatus?.installed && (
              <button
                type="button"
                className="btn btn-danger"
                disabled={busy}
                onClick={handleUninstallClaude}
              >
                <Trash2 size={14} /> Hooks を解除
              </button>
            )}
          </div>

          <div
            style={{
              marginTop: 14,
              padding: "10px 12px",
              borderRadius: "var(--radius-sm)",
              background: "var(--surface-elev)",
              fontSize: 12,
              display: "flex",
              flexDirection: "column",
              gap: 4,
            }}
          >
            <strong>自動マッピングされるイベント</strong>
            <div>
              • <code>PermissionRequest</code> / <code>Notification (承認・入力待ち)</code> →{" "}
              <strong>承認・入力待ち（呼吸）</strong>
            </div>
            <div>
              • <code>UserPromptSubmit</code> / <code>PreToolUse</code> → <strong>AI 処理中</strong>
            </div>
            <div>
              • <code>Stop</code> → <strong>タスク完了（呼吸 → 自動復帰）</strong>
            </div>
            <div>
              • <code>SessionEnd</code> → <strong>通常待機へ復帰</strong>
            </div>
          </div>
        </div>
      </div>

      {/* Card 2.5: Antigravity Hooks One-Click Setup */}
      <div className="card">
        <div className="row" style={{ justifyContent: "space-between", alignItems: "flex-start" }}>
          <div>
            <h3 className="card-title">
              <Rocket size={16} /> Antigravity Hooks 自動連携
              <span className="badge" style={{ marginLeft: 4 }}>
                公式アプリ非対応
              </span>
            </h3>
            <p className="card-desc">
              <code>~/.gemini/config/hooks.json</code> に <code>vibekey-led-sync</code> を安全に追加します。
              既存の他フックはそのまま保持され、推論中・質問待ち・完了・エラーを AU05 の LED へ同期します。
            </p>
          </div>
          <button
            type="button"
            className="btn btn-sm"
            onClick={refreshAgyStatus}
            title="hooks.json を再読み込み"
          >
            <RefreshCw size={13} />
          </button>
        </div>

        <div className="settings-grid" style={{ marginTop: 8 }}>
          <div className="hook-status-box">
            <div className="row" style={{ justifyContent: "space-between" }}>
              <div className="row" style={{ gap: 8 }}>
                <span className={`dot ${agyStatus?.installed ? "online" : "offline"}`} />
                <strong>{agyStatus?.installed ? "導入済み" : "未導入"}</strong>
              </div>
              {agyStatus?.installed_port && (
                <span className="badge">Port {agyStatus.installed_port}</span>
              )}
            </div>
            <div style={{ fontSize: 11.5, color: "var(--text-muted)", wordBreak: "break-all" }}>
              設定ファイル: <code>{agyStatus?.hooks_path ?? "~/.gemini/config/hooks.json"}</code>
            </div>
            {agyStatus && agyStatus.installed_events.length > 0 && (
              <div className="row" style={{ flexWrap: "wrap", gap: 4 }}>
                {agyStatus.installed_events.map((ev) => (
                  <span key={ev} className="badge" style={{ fontSize: 10.5 }}>
                    {ev}
                  </span>
                ))}
              </div>
            )}
            {agyPortMismatch && (
              <div style={{ fontSize: 12, color: "var(--warn)" }}>
                ポート番号が変更されています。「再セットアップ」で最新ポート ({hooksConfig.port}) に更新してください。
              </div>
            )}
            <div className="row" style={{ gap: 8, marginTop: 4, flexWrap: "wrap" }}>
              <button
                type="button"
                className="btn btn-primary"
                disabled={busy}
                onClick={handleInstallAgy}
              >
                <Download size={14} />
                {agyStatus?.installed ? "最新設定で再セットアップ" : "Antigravity にワンクリック導入"}
              </button>
              {agyStatus?.installed && (
                <button
                  type="button"
                  className="btn btn-danger"
                  disabled={busy}
                  onClick={handleUninstallAgy}
                >
                  <Trash2 size={14} /> Hooks を解除
                </button>
              )}
            </div>
          </div>

          <div
            style={{
              padding: "10px 12px",
              borderRadius: "var(--radius-sm)",
              background: "var(--surface-elev)",
              border: "1px solid var(--border)",
              fontSize: 12,
              display: "flex",
              flexDirection: "column",
              gap: 4,
              justifyContent: "center",
            }}
          >
            <strong>自動マッピングされるイベント</strong>
            <div>
              • <code>PreInvocation</code> / <code>PreToolUse</code> → <strong>AI 処理中（ノブ常灯）</strong>
            </div>
            <div>
              • <code>PreToolUse (ask_question)</code> → <strong>質問回答待ち（呼吸）</strong>
            </div>
            <div>
              • <code>PostToolUse (error)</code> / <code>Stop (ERROR)</code> →{" "}
              <strong>エラー・要確認（呼吸）</strong>
            </div>
            <div>
              • <code>Stop (NO_TOOL_CALL)</code> → <strong>応答完了・入力待ち（呼吸 → 自動復帰）</strong>
            </div>
            <div>
              • <code>Stop (USER_CANCELED)</code> → <strong>通常待機へ復帰</strong>
            </div>
          </div>
        </div>
      </div>

      {/* Card 3: Per-state LED pattern customization */}
      <div className="card">
        <div className="row" style={{ justifyContent: "space-between", marginBottom: 10 }}>
          <div>
            <h3 className="card-title">
              <Bell size={16} /> 状態ごとの 4 灯 LED パターン設定
            </h3>
            <p className="card-desc" style={{ marginBottom: 0 }}>
              公式アプリでは固定だった光り方を、各状態 × 4 灯ごとに「消灯 / 常灯 / 呼吸」で自由にカスタマイズできます。
              各チップをクリックすると切り替わります。
            </p>
          </div>
          <button
            type="button"
            className="btn btn-sm"
            onClick={() => {
              onChangeConfig({ ...hooksConfig, patterns: DEFAULT_PATTERNS });
              onNotify("LED パターンを初期設定へ戻しました");
            }}
          >
            <RotateCcw size={13} /> デフォルトに戻す
          </button>
        </div>

        <div className="pattern-table">
          {STATE_META.map((meta) => {
            const tuple = hooksConfig.patterns[meta.key];
            return (
              <div key={meta.key} className="pattern-row">
                <div className="pattern-info">
                  <div className="row" style={{ gap: 7 }}>
                    <span
                      style={{
                        width: 8,
                        height: 8,
                        borderRadius: "50%",
                        background: meta.badgeColor,
                        display: "inline-block",
                      }}
                    />
                    <strong>{meta.label}</strong>
                    <code style={{ fontSize: 11, color: "var(--text-muted)" }}>{meta.key}</code>
                  </div>
                  <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>{meta.desc}</div>
                </div>
                <div className="row" style={{ gap: 6, flexWrap: "wrap" }}>
                  {tuple.map((mode, idx) => (
                    <LedPill
                      key={idx}
                      idx={idx}
                      mode={mode}
                      onClick={() => cyclePatternLed(meta.key, idx)}
                    />
                  ))}
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => triggerTest(meta.key, meta.label)}
                    title="このパターンを AU05 で試す"
                  >
                    試す
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      </div>

      {/* Card 4: Codex & Generic Local API Snippets */}
      <div className="card">
        <h3 className="card-title">
          <Terminal size={16} /> Codex / 汎用ローカル LED API（curl・スクリプト連携）
        </h3>
        <p className="card-desc">
          Claude Code だけでなく、Codex CLI・ビルドスクリプト・CI・タイマーなど、あらゆるローカル処理から
          HTTP 1 行で AU05 の LED を制御できます。
        </p>

        <div className="snippet-grid">
          {[
            { id: "waiting", title: "承認待ち（呼吸）をワンライナーで発火", code: snippetWaiting },
            { id: "build", title: "ビルド成功で完了呼吸 / 失敗で注意呼吸", code: snippetBuild },
            { id: "custom", title: "4灯を直接指定 (0=消灯, 1=常灯, 2=呼吸) + 自動消灯", code: snippetCustom },
            { id: "codex", title: "Codex CLI (~/.codex/config.toml) の notify 設定例", code: snippetCodex },
          ].map((item) => (
            <div key={item.id} className="snippet-box">
              <div className="row" style={{ justifyContent: "space-between", marginBottom: 6 }}>
                <span style={{ fontSize: 12, fontWeight: 600 }}>{item.title}</span>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => copyText(item.id, item.code)}
                >
                  {copiedId === item.id ? <Check size={12} /> : <Copy size={12} />}
                  {copiedId === item.id ? "コピー済" : "コピー"}
                </button>
              </div>
              <pre className="code-pre">{item.code}</pre>
            </div>
          ))}
        </div>
      </div>

      {/* Card 5: Recent Events */}
      <div className="card">
        <div className="row" style={{ justifyContent: "space-between", marginBottom: 8 }}>
          <h3 className="card-title" style={{ margin: 0 }}>
            最近の LED 通知ログ ({hookStatus.recent_events.length})
          </h3>
          <button
            type="button"
            className="btn btn-sm"
            onClick={async () => {
              const st = await api.clearHookState();
              onHookStatusChange(st);
            }}
          >
            待機状態へリセット
          </button>
        </div>

        {hookStatus.recent_events.length === 0 ? (
          <div style={{ fontSize: 12, color: "var(--text-muted)", padding: "8px 0" }}>
            まだ通知イベントはありません。上のテストボタンまたは <code>curl</code> で試せます。
          </div>
        ) : (
          <div className="hook-log-list">
            {[...hookStatus.recent_events].reverse().map((ev, i) => (
              <div key={`${ev.timestamp}-${i}`} className="hook-log-row">
                <span className="mono-muted">{ev.timestamp}</span>
                <span className="badge">{ev.source}</span>
                <strong>{ev.state}</strong>
                <span className="mono-muted">
                  [{ev.leds.map((m) => (m === 2 ? "呼" : m === 1 ? "灯" : "消")).join("/")}]
                </span>
                <span style={{ flex: 1, minWidth: 120, color: "var(--text-muted)" }}>
                  {ev.message || "-"}
                </span>
                <span
                  style={{
                    fontSize: 11,
                    color: ev.applied ? "var(--success)" : "var(--warn)",
                    fontWeight: 600,
                  }}
                >
                  {ev.applied ? "LED反映済" : "本体未接続"}
                </span>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
