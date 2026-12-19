use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

use crate::config::{Action, AppConfig, ControlBinding, Layer, LayerSwitchMode, Modifier};
use crate::macos::{self, RunningAppInfo};
use crate::protocol::frames::{ControlId, RawKeyNotice};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveContext {
    pub effective_layer_id: String,
    pub effective_layer_name: String,
    pub effective_layer_color: String,
    pub manual_layer_id: String,
    pub app_override_layer_id: Option<String>,
    pub momentary_layer_id: Option<String>,
    pub frontmost_app: Option<RunningAppInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionFiredEvent {
    pub timestamp: String,
    pub control: ControlId,
    pub trigger: String,
    pub layer_name: String,
    pub summary: String,
}

#[derive(Debug, Clone)]
struct ActiveHold {
    modifiers: Vec<Modifier>,
    key: String,
}

#[derive(Default)]
struct ButtonGestureState {
    is_down: bool,
    long_fired: bool,
    long_cancel: Option<oneshot::Sender<()>>,
    pending_single_cancel: Option<oneshot::Sender<()>>,
    active_hold: Option<ActiveHold>,
    momentary_layer_active: bool,
}

pub type ContextCallback = Arc<dyn Fn(ActiveContext, Vec<(String, String)>) + Send + Sync>;
pub type ActionCallback = Arc<dyn Fn(ActionFiredEvent) + Send + Sync>;

struct EngineInner {
    config: AppConfig,
    manual_layer_id: String,
    app_override_layer_id: Option<String>,
    momentary_layer_id: Option<String>,
    frontmost_app: Option<RunningAppInfo>,
    buttons: HashMap<ControlId, ButtonGestureState>,
    on_context: Option<ContextCallback>,
    on_action: Option<ActionCallback>,
}

impl EngineInner {
    fn effective_layer(&self) -> Option<&Layer> {
        let target_id = self
            .momentary_layer_id
            .as_deref()
            .or(self.app_override_layer_id.as_deref())
            .unwrap_or(&self.manual_layer_id);

        self.config
            .layers
            .iter()
            .find(|l| l.id == target_id)
            .or_else(|| self.config.layers.first())
    }

    fn context(&self) -> ActiveContext {
        let layer = self.effective_layer();
        ActiveContext {
            effective_layer_id: layer.map(|l| l.id.clone()).unwrap_or_default(),
            effective_layer_name: layer
                .map(|l| l.name.clone())
                .unwrap_or_else(|| "Default".into()),
            effective_layer_color: layer
                .map(|l| l.color.clone())
                .unwrap_or_else(|| "#38bdf8".into()),
            manual_layer_id: self.manual_layer_id.clone(),
            app_override_layer_id: self.app_override_layer_id.clone(),
            momentary_layer_id: self.momentary_layer_id.clone(),
            frontmost_app: self.frontmost_app.clone(),
        }
    }

    fn layer_list(&self) -> Vec<(String, String)> {
        self.config
            .layers
            .iter()
            .map(|l| (l.id.clone(), l.name.clone()))
            .collect()
    }

    fn prepare_context_emit(&self) -> Option<(ContextCallback, ActiveContext, Vec<(String, String)>)> {
        self.on_context
            .clone()
            .map(|cb| (cb, self.context(), self.layer_list()))
    }

    fn prepare_action_emit(
        &self,
        control: ControlId,
        trigger: &str,
        summary: String,
    ) -> Option<(ActionCallback, ActionFiredEvent)> {
        let cb = self.on_action.clone()?;
        let layer_name = self
            .effective_layer()
            .map(|l| l.name.clone())
            .unwrap_or_default();
        Some((
            cb,
            ActionFiredEvent {
                timestamp: chrono::Local::now().format("%H:%M:%S%.3f").to_string(),
                control,
                trigger: trigger.to_string(),
                layer_name,
                summary,
            },
        ))
    }

    fn binding_for(&self, control: ControlId) -> ControlBinding {
        self.effective_layer()
            .and_then(|l| l.bindings.get(&control))
            .cloned()
            .unwrap_or_default()
    }

    fn recompute_app_override_locked(&mut self) {
        if !self.config.settings.auto_switch_app_profile {
            self.app_override_layer_id = None;
            return;
        }
        let Some(front) = &self.frontmost_app else {
            self.app_override_layer_id = None;
            return;
        };
        let matched = self.config.app_rules.iter().find(|r| {
            r.enabled
                && !r.bundle_id.is_empty()
                && r.bundle_id.eq_ignore_ascii_case(&front.bundle_id)
        });
        self.app_override_layer_id = matched.map(|r| r.layer_id.clone());
    }
}

#[derive(Clone)]
pub struct GestureEngine {
    inner: Arc<Mutex<EngineInner>>,
    rt: tokio::runtime::Handle,
}

impl GestureEngine {
    pub fn new(config: AppConfig, rt: tokio::runtime::Handle) -> Self {
        let manual_layer_id = config.active_layer_id.clone();
        Self {
            inner: Arc::new(Mutex::new(EngineInner {
                config,
                manual_layer_id,
                app_override_layer_id: None,
                momentary_layer_id: None,
                frontmost_app: None,
                buttons: HashMap::new(),
                on_context: None,
                on_action: None,
            })),
            rt,
        }
    }

    pub fn set_callbacks(&self, on_context: ContextCallback, on_action: ActionCallback) {
        let mut inner = self.inner.lock().unwrap();
        inner.on_context = Some(on_context);
        inner.on_action = Some(on_action);
    }

    pub fn get_config(&self) -> AppConfig {
        self.inner.lock().unwrap().config.clone()
    }

    pub fn get_context(&self) -> ActiveContext {
        self.inner.lock().unwrap().context()
    }

    pub fn get_context_and_layers(&self) -> (ActiveContext, Vec<(String, String)>) {
        let inner = self.inner.lock().unwrap();
        (inner.context(), inner.layer_list())
    }

    pub fn update_config(&self, new_config: AppConfig) {
        let emit = {
            let mut inner = self.inner.lock().unwrap();
            let active_exists = new_config
                .layers
                .iter()
                .any(|l| l.id == new_config.active_layer_id);
            inner.manual_layer_id = if active_exists {
                new_config.active_layer_id.clone()
            } else {
                new_config
                    .layers
                    .first()
                    .map(|l| l.id.clone())
                    .unwrap_or_default()
            };
            inner.config = new_config;
            inner.recompute_app_override_locked();
            inner.prepare_context_emit()
        };
        if let Some((cb, ctx, layers)) = emit {
            cb(ctx, layers);
        }
    }

    pub fn set_manual_layer(&self, layer_id: &str) {
        let (cfg_to_save, emit) = {
            let mut inner = self.inner.lock().unwrap();
            if inner.config.layers.iter().any(|l| l.id == layer_id) {
                inner.manual_layer_id = layer_id.to_string();
                inner.config.active_layer_id = layer_id.to_string();
                (Some(inner.config.clone()), inner.prepare_context_emit())
            } else {
                (None, None)
            }
        };
        if let Some(cfg) = cfg_to_save {
            let _ = crate::config::save_config(&cfg);
        }
        if let Some((cb, ctx, layers)) = emit {
            cb(ctx, layers);
        }
    }

    pub fn update_frontmost_app(&self, app: Option<RunningAppInfo>) {
        let emit = {
            let mut inner = self.inner.lock().unwrap();
            if inner.frontmost_app == app {
                return;
            }
            inner.frontmost_app = app;
            inner.recompute_app_override_locked();
            inner.prepare_context_emit()
        };
        if let Some((cb, ctx, layers)) = emit {
            cb(ctx, layers);
        }
    }

    pub fn release_all_holds(&self) {
        let (holds, emit) = {
            let mut inner = self.inner.lock().unwrap();
            let mut list = Vec::new();
            for state in inner.buttons.values_mut() {
                state.is_down = false;
                if let Some(tx) = state.long_cancel.take() {
                    let _ = tx.send(());
                }
                if let Some(tx) = state.pending_single_cancel.take() {
                    let _ = tx.send(());
                }
                if let Some(h) = state.active_hold.take() {
                    list.push(h);
                }
                state.momentary_layer_active = false;
            }
            let emit = if inner.momentary_layer_id.take().is_some() {
                inner.prepare_context_emit()
            } else {
                None
            };
            (list, emit)
        };
        for h in holds {
            let _ = macos::send_key_edge(&h.modifiers, &h.key, false);
        }
        if let Some((cb, ctx, layers)) = emit {
            cb(ctx, layers);
        }
    }

    pub fn handle_key_notice(&self, notice: RawKeyNotice) {
        if notice.control.is_rotation() {
            if notice.pressed {
                let action = {
                    let inner = self.inner.lock().unwrap();
                    inner.binding_for(notice.control).single
                };
                self.execute_action(notice.control, "rotate", action);
            }
            return;
        }

        if notice.pressed {
            self.handle_button_down(notice.control);
        } else {
            self.handle_button_up(notice.control);
        }
    }

    fn handle_button_down(&self, control: ControlId) {
        enum Immediate {
            None,
            Exec(&'static str, Action),
            HoldDown(Vec<Modifier>, String),
            StartLongTimer(u64, Action),
        }

        let (immediate, ctx_emit, act_emit) = {
            let mut inner = self.inner.lock().unwrap();
            let binding = inner.binding_for(control);
            let long_ms = inner.config.settings.long_press_ms;

            let was_pending_single = inner
                .buttons
                .entry(control)
                .or_default()
                .pending_single_cancel
                .take()
                .map(|tx| {
                    let _ = tx.send(());
                    true
                })
                .unwrap_or(false);

            if was_pending_single && binding.double != Action::None {
                let state = inner.buttons.entry(control).or_default();
                state.is_down = true;
                state.long_fired = true;
                (Immediate::Exec("double", binding.double), None, None)
            } else {
                let state = inner.buttons.entry(control).or_default();
                state.is_down = true;
                state.long_fired = false;

                match &binding.single {
                    Action::HoldKey { modifiers, key } => {
                        let mods = modifiers.clone();
                        let key_s = key.clone();
                        state.active_hold = Some(ActiveHold {
                            modifiers: mods.clone(),
                            key: key_s.clone(),
                        });
                        let act = inner.prepare_action_emit(
                            control,
                            "hold_down",
                            format!("Hold {}", format_shortcut(&mods, &key_s)),
                        );
                        (Immediate::HoldDown(mods, key_s), None, act)
                    }
                    Action::SwitchLayer {
                        mode: LayerSwitchMode::Momentary,
                        target_layer_id,
                    } => {
                        let target = target_layer_id.clone();
                        state.momentary_layer_active = true;
                        inner.momentary_layer_id = target.clone();
                        let ctx = inner.prepare_context_emit();
                        let act = inner.prepare_action_emit(
                            control,
                            "momentary_down",
                            format!("Momentary Layer -> {:?}", target),
                        );
                        (Immediate::None, ctx, act)
                    }
                    _ => {
                        let has_double = binding.double != Action::None;
                        let has_long = binding.long != Action::None;
                        if !has_double && !has_long {
                            state.long_fired = true;
                            (Immediate::Exec("single", binding.single), None, None)
                        } else if has_long {
                            (Immediate::StartLongTimer(long_ms, binding.long), None, None)
                        } else {
                            (Immediate::None, None, None)
                        }
                    }
                }
            }
        };

        if let Some((cb, ctx, layers)) = ctx_emit {
            cb(ctx, layers);
        }
        if let Some((cb, ev)) = act_emit {
            cb(ev);
        }

        match immediate {
            Immediate::None => {}
            Immediate::Exec(trigger, action) => self.execute_action(control, trigger, action),
            Immediate::HoldDown(mods, key) => {
                let _ = macos::send_key_edge(&mods, &key, true);
            }
            Immediate::StartLongTimer(ms, long_action) => {
                let (tx, rx) = oneshot::channel::<()>();
                {
                    let mut inner = self.inner.lock().unwrap();
                    let state = inner.buttons.entry(control).or_default();
                    if let Some(old) = state.long_cancel.replace(tx) {
                        let _ = old.send(());
                    }
                }
                let engine = self.clone();
                self.rt.spawn(async move {
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_millis(ms)) => {
                            let should_fire = {
                                let mut inner = engine.inner.lock().unwrap();
                                let state = inner.buttons.entry(control).or_default();
                                if state.is_down && !state.long_fired {
                                    state.long_fired = true;
                                    state.long_cancel = None;
                                    true
                                } else {
                                    false
                                }
                            };
                            if should_fire {
                                engine.execute_action(control, "long", long_action);
                            }
                        }
                        _ = rx => {}
                    }
                });
            }
        }
    }

    fn handle_button_up(&self, control: ControlId) {
        enum ReleaseOutcome {
            None,
            HoldUp(ActiveHold),
            ExecSingle(Action),
            DelaySingle(u64, Action),
        }

        let (outcome, ctx_emit, act_emit) = {
            let mut inner = self.inner.lock().unwrap();
            let binding = inner.binding_for(control);
            let double_ms = inner.config.settings.double_tap_ms;

            let state = inner.buttons.entry(control).or_default();
            state.is_down = false;
            if let Some(tx) = state.long_cancel.take() {
                let _ = tx.send(());
            }

            if let Some(hold) = state.active_hold.take() {
                let act = inner.prepare_action_emit(
                    control,
                    "hold_up",
                    format!("Release {}", format_shortcut(&hold.modifiers, &hold.key)),
                );
                (ReleaseOutcome::HoldUp(hold), None, act)
            } else if state.momentary_layer_active {
                state.momentary_layer_active = false;
                inner.momentary_layer_id = None;
                let ctx = inner.prepare_context_emit();
                (ReleaseOutcome::None, ctx, None)
            } else if state.long_fired {
                state.long_fired = false;
                (ReleaseOutcome::None, None, None)
            } else if binding.double != Action::None {
                (ReleaseOutcome::DelaySingle(double_ms, binding.single), None, None)
            } else {
                (ReleaseOutcome::ExecSingle(binding.single), None, None)
            }
        };

        if let Some((cb, ctx, layers)) = ctx_emit {
            cb(ctx, layers);
        }
        if let Some((cb, ev)) = act_emit {
            cb(ev);
        }

        match outcome {
            ReleaseOutcome::None => {}
            ReleaseOutcome::HoldUp(hold) => {
                let _ = macos::send_key_edge(&hold.modifiers, &hold.key, false);
            }
            ReleaseOutcome::ExecSingle(action) => {
                self.execute_action(control, "single", action);
            }
            ReleaseOutcome::DelaySingle(ms, single_action) => {
                let (tx, rx) = oneshot::channel::<()>();
                {
                    let mut inner = self.inner.lock().unwrap();
                    let state = inner.buttons.entry(control).or_default();
                    if let Some(old) = state.pending_single_cancel.replace(tx) {
                        let _ = old.send(());
                    }
                }
                let engine = self.clone();
                self.rt.spawn(async move {
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_millis(ms)) => {
                            {
                                let mut inner = engine.inner.lock().unwrap();
                                if let Some(state) = inner.buttons.get_mut(&control) {
                                    state.pending_single_cancel = None;
                                }
                            }
                            engine.execute_action(control, "single", single_action);
                        }
                        _ = rx => {}
                    }
                });
            }
        }
    }

    pub fn execute_action(&self, control: ControlId, trigger: &str, action: Action) {
        let summary = match &action {
            Action::None => return,
            Action::Shortcut { modifiers, key } => {
                let _ = macos::send_shortcut(modifiers, key);
                format_shortcut(modifiers, key)
            }
            Action::HoldKey { modifiers, key } => {
                let _ = macos::send_shortcut(modifiers, key);
                format!("Tap {}", format_shortcut(modifiers, key))
            }
            Action::MediaKey { media } => {
                let _ = macos::send_media_key(*media);
                format!("Media::{media:?}")
            }
            Action::Scroll { dx, dy } => {
                let _ = macos::send_scroll(*dx, *dy);
                format!("Scroll({dx}, {dy})")
            }
            Action::SwitchLayer {
                mode,
                target_layer_id,
            } => {
                let next_name = self.apply_layer_switch(*mode, target_layer_id.as_deref());
                format!("Layer -> {next_name}")
            }
            Action::ShellCommand { command } => {
                if !command.trim().is_empty() {
                    macos::run_shell_command(command.clone());
                }
                format!("Shell: {command}")
            }
            Action::TypeText { text } => {
                if !text.is_empty() {
                    let _ = macos::type_text(text);
                }
                format!("Type: \"{}\"", text.chars().take(24).collect::<String>())
            }
        };

        let emit = {
            let inner = self.inner.lock().unwrap();
            inner.prepare_action_emit(control, trigger, summary)
        };
        if let Some((cb, ev)) = emit {
            cb(ev);
        }
    }

    fn apply_layer_switch(&self, mode: LayerSwitchMode, target_id: Option<&str>) -> String {
        let (next_name, cfg_to_save, emit) = {
            let mut inner = self.inner.lock().unwrap();
            if inner.config.layers.is_empty() {
                return String::new();
            }
            let cur_idx = inner
                .config
                .layers
                .iter()
                .position(|l| l.id == inner.manual_layer_id)
                .unwrap_or(0);
            let len = inner.config.layers.len();
            let next_layer = match mode {
                LayerSwitchMode::Set | LayerSwitchMode::Momentary => target_id
                    .and_then(|id| inner.config.layers.iter().find(|l| l.id == id))
                    .or_else(|| inner.config.layers.get(cur_idx))
                    .unwrap(),
                LayerSwitchMode::Next => &inner.config.layers[(cur_idx + 1) % len],
                LayerSwitchMode::Prev => &inner.config.layers[(cur_idx + len - 1) % len],
            };
            let next_id = next_layer.id.clone();
            let next_name = next_layer.name.clone();
            inner.manual_layer_id = next_id.clone();
            inner.config.active_layer_id = next_id;
            inner.app_override_layer_id = None;
            (next_name, inner.config.clone(), inner.prepare_context_emit())
        };
        let _ = crate::config::save_config(&cfg_to_save);
        if let Some((cb, ctx, layers)) = emit {
            cb(ctx, layers);
        }
        next_name
    }
}

fn format_shortcut(modifiers: &[Modifier], key: &str) -> String {
    let mut parts: Vec<&str> = modifiers
        .iter()
        .map(|m| match m {
            Modifier::Command => "⌘",
            Modifier::Shift => "⇧",
            Modifier::Option => "⌥",
            Modifier::Control => "⌃",
            Modifier::Fn => "🌐",
        })
        .collect();
    parts.push(key);
    parts.join("+")
}
