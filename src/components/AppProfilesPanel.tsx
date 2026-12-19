import { useEffect, useState } from "react";
import { AppWindow, Plus, RefreshCw, Trash2 } from "lucide-react";
import { api } from "../api";
import type { ActiveContext, AppConfig, AppRule, RunningAppInfo } from "../types";

interface Props {
  config: AppConfig;
  context: ActiveContext | null;
  onUpdateConfig: (next: AppConfig) => void;
}

export function AppProfilesPanel({ config, context, onUpdateConfig }: Props) {
  const [runningApps, setRunningApps] = useState<RunningAppInfo[]>([]);
  const [selectedAppBundle, setSelectedAppBundle] = useState("");
  const [selectedLayerId, setSelectedLayerId] = useState(config.layers[0]?.id ?? "");

  const loadRunningApps = async () => {
    try {
      const apps = await api.listRunningApps();
      setRunningApps(apps);
      if (!selectedAppBundle && apps.length > 0) {
        setSelectedAppBundle(apps[0].bundle_id);
      }
    } catch {
      // ignore
    }
  };

  useEffect(() => {
    loadRunningApps();
  }, []);

  const addRuleFromPicker = () => {
    const app = runningApps.find((a) => a.bundle_id === selectedAppBundle);
    if (!app || !selectedLayerId) return;
    if (config.app_rules.some((r) => r.bundle_id === app.bundle_id)) return;
    const rule: AppRule = {
      id: `rule-${Date.now()}`,
      app_name: app.name,
      bundle_id: app.bundle_id,
      layer_id: selectedLayerId,
      enabled: true,
    };
    onUpdateConfig({
      ...config,
      app_rules: [...config.app_rules, rule],
    });
  };

  const addManualRule = () => {
    const rule: AppRule = {
      id: `rule-${Date.now()}`,
      app_name: "New App",
      bundle_id: "",
      layer_id: config.layers[0]?.id ?? "",
      enabled: true,
    };
    onUpdateConfig({
      ...config,
      app_rules: [...config.app_rules, rule],
    });
  };

  const updateRule = (id: string, patch: Partial<AppRule>) => {
    onUpdateConfig({
      ...config,
      app_rules: config.app_rules.map((r) => (r.id === id ? { ...r, ...patch } : r)),
    });
  };

  const removeRule = (id: string) => {
    onUpdateConfig({
      ...config,
      app_rules: config.app_rules.filter((r) => r.id !== id),
    });
  };

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <div className="card">
        <div className="row" style={{ justifyContent: "space-between", marginBottom: 10 }}>
          <div>
            <h3 className="card-title">
              <AppWindow size={16} /> アプリ別自動レイヤー切替
            </h3>
            <p className="card-desc" style={{ marginBottom: 0 }}>
              最前面の macOS アプリ（Bundle ID）に応じて自動的に指定レイヤーへ切り替えます。
            </p>
          </div>
          <label className="switch-row" style={{ fontWeight: 600 }}>
            <span>自動切替を有効にする</span>
            <input
              type="checkbox"
              {...({ switch: "" } as Record<string, string>)}
              checked={config.settings.auto_switch_app_profile}
              onChange={(e) =>
                onUpdateConfig({
                  ...config,
                  settings: {
                    ...config.settings,
                    auto_switch_app_profile: e.target.checked,
                  },
                })
              }
            />
          </label>
        </div>

        <div
          style={{
            padding: "9px 12px",
            borderRadius: 10,
            background: "var(--surface-elev)",
            border: "1px solid var(--border)",
            fontSize: 12,
            display: "flex",
            justifyContent: "space-between",
            alignItems: "center",
            gap: 12,
          }}
        >
          <span>
            現在の最前面アプリ:{" "}
            <strong>{context?.frontmost_app?.name ?? "検出中..."}</strong>{" "}
            <code style={{ color: "var(--text-muted)", fontFamily: "var(--font-mono)" }}>
              {context?.frontmost_app?.bundle_id ?? ""}
            </code>
          </span>
          <span className="badge">
            有効レイヤー: {context?.effective_layer_name ?? "-"}
          </span>
        </div>
      </div>

      <div className="card">
        <h3 className="card-title">起動中のアプリから追加</h3>
        <p className="card-desc">
          現在開いているアプリを選んで、割り当てたいレイヤーをワンクリックで追加できます。
        </p>

        <div className="row-wrap">
          <select
            className="select"
            style={{ flex: "1 1 240px" }}
            value={selectedAppBundle}
            onChange={(e) => setSelectedAppBundle(e.target.value)}
          >
            {runningApps.map((a) => (
              <option key={a.bundle_id} value={a.bundle_id}>
                {a.name} ({a.bundle_id})
              </option>
            ))}
          </select>

          <select
            className="select"
            style={{ flex: "0 1 180px" }}
            value={selectedLayerId}
            onChange={(e) => setSelectedLayerId(e.target.value)}
          >
            {config.layers.map((l) => (
              <option key={l.id} value={l.id}>
                {l.name}
              </option>
            ))}
          </select>

          <button type="button" className="btn btn-primary" onClick={addRuleFromPicker}>
            <Plus size={14} /> 追加
          </button>
          <button type="button" className="btn" onClick={loadRunningApps} title="起動中アプリを再取得">
            <RefreshCw size={14} />
          </button>
          <button type="button" className="btn" onClick={addManualRule}>
            手動入力で追加
          </button>
        </div>
      </div>

      <div className="card">
        <h3 className="card-title">登録済みプロファイルルール ({config.app_rules.length})</h3>
        <p className="card-desc">
          一致するルールがないアプリでは、手動で選択したベースレイヤーが使われます。
        </p>

        {config.app_rules.length === 0 ? (
          <div style={{ padding: 20, textAlign: "center", color: "var(--text-muted)" }}>
            まだルールがありません。上のメニューから起動中のアプリを追加してください。
          </div>
        ) : (
          config.app_rules.map((rule) => (
            <div key={rule.id} className="rule-row">
              <input
                type="checkbox"
                {...({ switch: "" } as Record<string, string>)}
                checked={rule.enabled}
                aria-label={`${rule.app_name} ルールを有効化`}
                onChange={(e) => updateRule(rule.id, { enabled: e.target.checked })}
              />
              <input
                className="input"
                value={rule.app_name}
                placeholder="アプリ名"
                onChange={(e) => updateRule(rule.id, { app_name: e.target.value })}
              />
              <input
                className="input"
                style={{ fontFamily: "var(--font-mono)", fontSize: 12 }}
                value={rule.bundle_id}
                placeholder="com.example.App"
                onChange={(e) => updateRule(rule.id, { bundle_id: e.target.value })}
              />
              <select
                className="select"
                value={rule.layer_id}
                onChange={(e) => updateRule(rule.id, { layer_id: e.target.value })}
              >
                {config.layers.map((l) => (
                  <option key={l.id} value={l.id}>
                    {l.name}
                  </option>
                ))}
              </select>
              <button
                type="button"
                className="btn btn-danger btn-sm"
                onClick={() => removeRule(rule.id)}
                title="削除"
              >
                <Trash2 size={14} />
              </button>
            </div>
          ))
        )}
      </div>
    </div>
  );
}
