import { useState } from "react";
import {
  Activity,
  Copy,
  Download,
  ExternalLink,
  RefreshCw,
  ShieldCheck,
  Sliders,
  Trash2,
  Upload,
} from "lucide-react";
import { api } from "../api";
import type {
  ActionFiredEvent,
  AppConfig,
  PacketLogEntry,
  PermissionStatus,
  UpdateStatus,
} from "../types";

interface Props {
  config: AppConfig;
  permissions: PermissionStatus;
  updateStatus: UpdateStatus | null;
  actionLogs: ActionFiredEvent[];
  packetLogs: PacketLogEntry[];
  onUpdateConfig: (next: AppConfig) => void;
  onCheckForUpdates: () => void;
  onOpenReleasePage: (url?: string) => void;
  onClearLogs: () => void;
  onRefreshPermissions: () => void;
  onNotify: (msg: string) => void;
}

export function MonitorPanel({
  config,
  permissions,
  updateStatus,
  actionLogs,
  packetLogs,
  onUpdateConfig,
  onCheckForUpdates,
  onOpenReleasePage,
  onClearLogs,
  onRefreshPermissions,
  onNotify,
}: Props) {
  const [jsonDraft, setJsonDraft] = useState("");
  const [showJsonBox, setShowJsonBox] = useState(false);

  const handleExport = async () => {
    try {
      const json = await api.exportConfigJson();
      setJsonDraft(json);
      setShowJsonBox(true);
      await navigator.clipboard.writeText(json).catch(() => {});
      onNotify("設定 JSON をクリップボードにコピーしました");
    } catch (e) {
      onNotify(`エクスポート失敗: ${String(e)}`);
    }
  };

  const handleImport = async () => {
    try {
      const imported = await api.importConfigJson(jsonDraft);
      onUpdateConfig(imported);
      setShowJsonBox(false);
      onNotify("設定 JSON をインポートしました");
    } catch (e) {
      onNotify(`インポート失敗: ${String(e)}`);
    }
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="settings-grid">
        {/* macOS Permissions */}
        <div className="card">
          <h3 className="card-title">
            <ShieldCheck size={16} /> macOS プライバシー権限
          </h3>
          <p className="card-desc">
            ショートカット送信には「アクセシビリティ」、HID 受信には「入力監視」の許可が必要です。
          </p>

          <div
            className="row"
            style={{
              justifyContent: "space-between",
              padding: "10px 12px",
              borderRadius: 10,
              background: "var(--surface-elev)",
              marginBottom: 10,
            }}
          >
            <span>アクセシビリティ権限</span>
            <span className={`pill ${permissions.accessibility_trusted ? "pill-online" : "pill-offline"}`}>
              <span className="dot" />
              {permissions.accessibility_trusted ? "許可済み" : "未許可"}
            </span>
          </div>

          <div className="row-wrap">
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => api.openPrivacySettings("accessibility")}
            >
              アクセシビリティを開く
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => api.openPrivacySettings("input_monitoring")}
            >
              入力監視を開く
            </button>
            <button type="button" className="btn" onClick={onRefreshPermissions}>
              状態を再チェック
            </button>
          </div>
        </div>

        {/* Timing & Runtime Settings */}
        <div className="card">
          <h3 className="card-title">
            <Sliders size={16} /> ジェスチャー判定 & 動作設定
          </h3>
          <p className="card-desc">ダブルタップ・長押しの判定時間とアイドル省電力設定。</p>

          <div className="row" style={{ gap: 10 }}>
            <div className="field" style={{ flex: 1 }}>
              <label className="field-label" htmlFor="dt-ms">
                ダブルタップ判定 (ms)
              </label>
              <input
                id="dt-ms"
                type="number"
                className="input"
                min={100}
                max={600}
                value={config.settings.double_tap_ms}
                onChange={(e) =>
                  onUpdateConfig({
                    ...config,
                    settings: {
                      ...config.settings,
                      double_tap_ms: Math.max(100, Number(e.target.value) || 260),
                    },
                  })
                }
              />
            </div>

            <div className="field" style={{ flex: 1 }}>
              <label className="field-label" htmlFor="lp-ms">
                長押し判定 (ms)
              </label>
              <input
                id="lp-ms"
                type="number"
                className="input"
                min={200}
                max={1500}
                value={config.settings.long_press_ms}
                onChange={(e) =>
                  onUpdateConfig({
                    ...config,
                    settings: {
                      ...config.settings,
                      long_press_ms: Math.max(200, Number(e.target.value) || 450),
                    },
                  })
                }
              />
            </div>
          </div>

          <div className="field">
            <label className="field-label" htmlFor="idle-sec">
              アイドル時ホスト制御一時停止（秒・0で無効 / 本体省電力用）
            </label>
            <input
              id="idle-sec"
              type="number"
              className="input"
              min={0}
              max={7200}
              value={config.settings.idle_pause_seconds}
              onChange={(e) =>
                onUpdateConfig({
                  ...config,
                  settings: {
                    ...config.settings,
                    idle_pause_seconds: Math.max(0, Number(e.target.value) || 0),
                  },
                })
              }
            />
          </div>

          <label className="switch-row">
            <span>起動時にメニューバーへ最小化して常駐</span>
            <input
              type="checkbox"
              {...({ switch: "" } as Record<string, string>)}
              checked={config.settings.start_minimized}
              onChange={(e) =>
                onUpdateConfig({
                  ...config,
                  settings: { ...config.settings, start_minimized: e.target.checked },
                })
              }
            />
          </label>
        </div>
      </div>

      {/* App Update Check */}
      <div className="card">
        <div className="row" style={{ justifyContent: "space-between", marginBottom: 10 }}>
          <div>
            <h3 className="card-title">
              <Download size={16} /> アプリのアップデート確認
            </h3>
            <p className="card-desc" style={{ marginBottom: 0 }}>
              GitHub Releases を 1 日 1 回自動確認し、新しいバージョンが公開されたらお知らせします。
            </p>
          </div>
          {updateStatus && (
            <span
              className={`pill ${
                updateStatus.update_available ? "pill-sleep" : "pill-online"
              }`}
            >
              <span className="dot" />
              {updateStatus.update_available && updateStatus.latest_version
                ? `v${updateStatus.latest_version} あり`
                : `最新 (v${updateStatus.current_version})`}
            </span>
          )}
        </div>

        <div
          className="row-wrap"
          style={{
            justifyContent: "space-between",
            padding: "10px 12px",
            borderRadius: 10,
            background: "var(--surface-elev)",
            marginBottom: 10,
            fontSize: 12.5,
          }}
        >
          <span>
            現在: <strong>v{updateStatus?.current_version ?? "-"}</strong>
            {updateStatus?.latest_version && (
              <>
                {" "}
                / 最新: <strong>v{updateStatus.latest_version}</strong>
              </>
            )}
          </span>
          <span style={{ color: "var(--text-muted)" }}>
            最終確認: {updateStatus?.last_checked_at ?? "未確認"}
          </span>
        </div>

        {updateStatus?.last_error && (
          <div style={{ color: "var(--danger)", fontSize: 12, marginBottom: 10 }}>
            確認エラー: {updateStatus.last_error}
          </div>
        )}

        <label className="switch-row" style={{ marginBottom: 12 }}>
          <span>1 日 1 回自動でバージョンアップを確認する</span>
          <input
            type="checkbox"
            {...({ switch: "" } as Record<string, string>)}
            checked={config.settings.auto_check_updates}
            onChange={(e) =>
              onUpdateConfig({
                ...config,
                settings: { ...config.settings, auto_check_updates: e.target.checked },
              })
            }
          />
        </label>

        <div className="row-wrap">
          <button
            type="button"
            className="btn btn-primary"
            disabled={updateStatus?.checking}
            onClick={onCheckForUpdates}
          >
            <RefreshCw size={14} className={updateStatus?.checking ? "spin" : ""} />
            {updateStatus?.checking ? "確認中..." : "今すぐ確認"}
          </button>
          <button
            type="button"
            className="btn"
            onClick={() => onOpenReleasePage(updateStatus?.release_url)}
          >
            <ExternalLink size={14} /> GitHub Releases を開く
          </button>
          {updateStatus?.update_available && (
            <button
              type="button"
              className="btn"
              onClick={async () => {
                await navigator.clipboard
                  .writeText("brew upgrade --cask vibe-key-configurer")
                  .catch(() => {});
                onNotify("brew upgrade コマンドをコピーしました");
              }}
            >
              <Copy size={14} /> brew コマンドをコピー
            </button>
          )}
        </div>
      </div>

      {/* Config Backup / Restore */}
      <div className="card">
        <div className="row" style={{ justifyContent: "space-between", marginBottom: showJsonBox ? 10 : 0 }}>
          <div>
            <h3 className="card-title">設定のバックアップ / インポート (JSON)</h3>
            <p className="card-desc" style={{ marginBottom: 0 }}>
              レイヤー・キーマップ・アプリルールを JSON として保存・復元できます。
            </p>
          </div>
          <div className="row">
            <button type="button" className="btn" onClick={handleExport}>
              <Download size={14} /> JSON エクスポート
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => setShowJsonBox((v) => !v)}
            >
              <Upload size={14} /> JSON インポート
            </button>
          </div>
        </div>

        {showJsonBox && (
          <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
            <textarea
              className="textarea"
              rows={8}
              value={jsonDraft}
              placeholder="設定 JSON を貼り付け..."
              onChange={(e) => setJsonDraft(e.target.value)}
            />
            <div className="row" style={{ justifyContent: "flex-end" }}>
              <button type="button" className="btn" onClick={() => setShowJsonBox(false)}>
                閉じる
              </button>
              <button type="button" className="btn btn-primary" onClick={handleImport}>
                この JSON を適用
              </button>
            </div>
          </div>
        )}
      </div>

      {/* Live Action & HID Packet Logs */}
      <div className="card">
        <div className="row" style={{ justifyContent: "space-between", marginBottom: 10 }}>
          <h3 className="card-title" style={{ margin: 0 }}>
            <Activity size={16} /> ライブアクション & HID パケットモニター
          </h3>
          <button type="button" className="btn btn-sm" onClick={onClearLogs}>
            <Trash2 size={13} /> ログクリア
          </button>
        </div>

        <div className="settings-grid">
          <div>
            <div className="field-label" style={{ marginBottom: 6 }}>
              発火したアクション ({actionLogs.length})
            </div>
            <div className="log-box">
              {actionLogs.length === 0 ? (
                <div style={{ color: "var(--text-muted)", padding: 10 }}>
                  実機のキーやノブを操作するとここに表示されます
                </div>
              ) : (
                [...actionLogs].reverse().map((a, i) => (
                  <div key={`${a.timestamp}-${i}`} className="log-line">
                    <span style={{ color: "var(--text-muted)" }}>{a.timestamp}</span>
                    <span className="badge">{a.trigger}</span>
                    <span>{a.control}</span>
                    <span>{a.summary}</span>
                  </div>
                ))
              )}
            </div>
          </div>

          <div>
            <div className="field-label" style={{ marginBottom: 6 }}>
              復号済み HID フレーム ({packetLogs.length})
            </div>
            <div className="log-box">
              {packetLogs.length === 0 ? (
                <div style={{ color: "var(--text-muted)", padding: 10 }}>
                  送受信ログはまだありません
                </div>
              ) : (
                [...packetLogs].reverse().map((p, i) => (
                  <div key={`${p.timestamp}-${i}`} className="log-line">
                    <span style={{ color: "var(--text-muted)" }}>{p.timestamp}</span>
                    <span className={`badge ${p.direction === "TX" ? "badge-tx" : "badge-rx"}`}>
                      {p.direction}
                    </span>
                    <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      {p.kind}
                    </span>
                    <span style={{ color: "var(--text-muted)" }}>{p.hex}</span>
                  </div>
                ))
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
