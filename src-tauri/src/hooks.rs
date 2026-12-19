use std::fs;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use chrono::Local;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config::{HookLedPatterns, HooksConfig};
use crate::driver::DeviceDriver;

const VIBEKEY_HOOK_MARKER: &str = "# vibekey-hook";
const ANTIGRAVITY_HOOK_KEY: &str = "vibekey-led-sync";
const CLAUDE_HOOK_EVENTS: &[(&str, bool)] = &[
    ("UserPromptSubmit", false),
    ("PreToolUse", true),
    ("PermissionRequest", true),
    ("Notification", true),
    ("Stop", false),
    ("SessionEnd", false),
];
const ANTIGRAVITY_HOOK_EVENTS: &[(&str, bool)] = &[
    ("PreInvocation", false),
    ("PreToolUse", true),
    ("PostToolUse", true),
    ("Stop", false),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookEventLog {
    pub timestamp: String,
    pub source: String,
    pub state: String,
    pub leds: [u8; 4],
    pub message: String,
    pub applied: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookStatus {
    pub enabled: bool,
    pub running: bool,
    pub port: u16,
    pub bind_error: Option<String>,
    pub current_state: String,
    pub current_leds: [u8; 4],
    pub current_source: Option<String>,
    pub current_message: Option<String>,
    pub updated_at: Option<String>,
    pub recent_events: Vec<HookEventLog>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaudeHooksStatus {
    pub settings_path: String,
    pub file_exists: bool,
    pub installed: bool,
    pub installed_events: Vec<String>,
    pub installed_port: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AntigravityHooksStatus {
    pub hooks_path: String,
    pub file_exists: bool,
    pub installed: bool,
    pub installed_events: Vec<String>,
    pub installed_port: Option<u16>,
}

#[derive(Debug, Deserialize)]
struct StateRequest {
    state: Option<String>,
    leds: Option<[u8; 4]>,
    source: Option<String>,
    message: Option<String>,
    ttl_sec: Option<u32>,
}

pub type HookStatusCallback = Arc<dyn Fn(HookStatus) + Send + Sync>;

struct Inner {
    config: HooksConfig,
    running: bool,
    bind_error: Option<String>,
    current_state: String,
    current_leds: [u8; 4],
    current_source: Option<String>,
    current_message: Option<String>,
    updated_at: Option<String>,
    recent_events: Vec<HookEventLog>,
    generation: u64,
}

struct ServerHandle {
    port: u16,
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

#[derive(Clone)]
pub struct HookManager {
    inner: Arc<Mutex<Inner>>,
    server: Arc<Mutex<Option<ServerHandle>>>,
    driver: DeviceDriver,
    rt: tokio::runtime::Handle,
    on_status: Arc<Mutex<Option<HookStatusCallback>>>,
}

impl HookManager {
    pub fn new(
        initial_config: HooksConfig,
        driver: DeviceDriver,
        rt: tokio::runtime::Handle,
    ) -> Self {
        let idle_leds = initial_config.patterns.idle;
        let inner = Arc::new(Mutex::new(Inner {
            config: initial_config,
            running: false,
            bind_error: None,
            current_state: "idle".into(),
            current_leds: idle_leds,
            current_source: None,
            current_message: None,
            updated_at: None,
            recent_events: Vec::new(),
            generation: 0,
        }));
        Self {
            inner,
            server: Arc::new(Mutex::new(None)),
            driver,
            rt,
            on_status: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_callback(&self, cb: HookStatusCallback) {
        *self.on_status.lock().unwrap() = Some(cb);
    }

    pub fn start(&self) {
        let cfg = self.inner.lock().unwrap().config.clone();
        if cfg.enabled {
            self.start_server_on(cfg.port);
        }
        self.emit_status();
    }

    pub fn update_config(&self, next: HooksConfig) {
        let (prev_enabled, prev_port) = {
            let mut st = self.inner.lock().unwrap();
            let prev = (st.config.enabled, st.config.port);
            st.config = next.clone();
            if st.current_state == "idle" {
                st.current_leds = next.patterns.idle;
            }
            prev
        };

        if !next.enabled {
            self.stop_server();
        } else if !prev_enabled || prev_port != next.port || !self.is_running() {
            self.stop_server();
            self.start_server_on(next.port);
        }
        self.emit_status();
    }

    pub fn shutdown(&self) {
        self.stop_server();
    }

    pub fn status(&self) -> HookStatus {
        let st = self.inner.lock().unwrap();
        HookStatus {
            enabled: st.config.enabled,
            running: st.running,
            port: st.config.port,
            bind_error: st.bind_error.clone(),
            current_state: st.current_state.clone(),
            current_leds: st.current_leds,
            current_source: st.current_source.clone(),
            current_message: st.current_message.clone(),
            updated_at: st.updated_at.clone(),
            recent_events: st.recent_events.clone(),
        }
    }

    /// Called when any physical key is pressed on AU05.
    /// If configured, clears waiting/done/attention alerts back to idle.
    pub fn on_device_key_pressed(&self) {
        let should_clear = {
            let st = self.inner.lock().unwrap();
            st.config.enabled
                && st.config.clear_on_key_press
                && matches!(
                    st.current_state.as_str(),
                    "waiting" | "done" | "attention" | "custom"
                )
        };
        if should_clear {
            let mgr = self.clone();
            self.rt.spawn_blocking(move || {
                let _ = mgr.apply_state(
                    "idle",
                    None,
                    "device-key".into(),
                    "キー操作により通知をクリア".into(),
                    None,
                );
            });
        }
    }

    pub fn clear_state(&self, source: &str) -> HookStatus {
        self.apply_state("idle", None, source.into(), "待機状態へ復帰".into(), None)
    }

    pub fn apply_state(
        &self,
        raw_state: &str,
        explicit_leds: Option<[u8; 4]>,
        source: String,
        message: String,
        ttl_override: Option<u32>,
    ) -> HookStatus {
        let canonical = normalize_state_name(raw_state);
        let (leds, ttl_sec, gen) = {
            let mut st = self.inner.lock().unwrap();
            let resolved_leds = explicit_leds
                .map(clamp_leds)
                .unwrap_or_else(|| pattern_for_state(&st.config.patterns, canonical));
            let ttl = match ttl_override {
                Some(v) => v,
                None if canonical == "done" => st.config.auto_clear_done_seconds,
                None => 0,
            };
            st.generation = st.generation.wrapping_add(1);
            (resolved_leds, ttl, st.generation)
        };

        // Avoid redundant USB writes during rapid tool-call loops if hardware already matches
        // and no LED is in timed breathing mode (type == 2).
        let has_breathing = leds.iter().any(|&v| v == 2);
        let skip_hid_write = source != "ui-test" && !has_breathing && {
            let snap = self.driver.snapshot();
            let cur_state_matches =
                self.inner.lock().unwrap().current_state == canonical && explicit_leds.is_none();
            cur_state_matches
                && snap.device_online
                && snap
                    .indicator
                    .as_ref()
                    .is_some_and(|ind| ind.mode == 2 && ind.led_types == leds)
        };
        let applied = if skip_hid_write {
            true
        } else {
            self.driver.apply_work_leds(leds, has_breathing).is_ok()
        };
        let now_str = Local::now().format("%H:%M:%S").to_string();

        {
            let mut st = self.inner.lock().unwrap();
            let resolved_state = if explicit_leds.is_some() && raw_state == "custom" {
                "custom".to_string()
            } else {
                canonical.to_string()
            };
            st.current_state = resolved_state.clone();
            st.current_leds = leds;
            st.current_source = Some(source.clone());
            st.current_message = if message.is_empty() {
                None
            } else {
                Some(message.clone())
            };
            st.updated_at = Some(now_str.clone());
            st.recent_events.push(HookEventLog {
                timestamp: now_str,
                source,
                state: resolved_state,
                leds,
                message,
                applied,
            });
            if st.recent_events.len() > 30 {
                let drain = st.recent_events.len() - 30;
                st.recent_events.drain(0..drain);
            }
        }

        // Keep firmware breathing active across AU05's ~10s workTime window until cleared/changed.
        if has_breathing && canonical != "idle" && applied {
            let mgr = self.clone();
            let max_cycles: u32 = if ttl_sec > 0 {
                (ttl_sec / 8).max(1)
            } else {
                36 // up to ~4.8 minutes while awaiting approval/input
            };
            self.rt.spawn(async move {
                for _ in 0..max_cycles {
                    tokio::time::sleep(Duration::from_secs(8)).await;
                    let still_same = mgr.inner.lock().unwrap().generation == gen;
                    if !still_same || !mgr.driver.snapshot().device_online {
                        break;
                    }
                    let drv = mgr.driver.clone();
                    let _ = tokio::task::spawn_blocking(move || drv.apply_work_leds(leds, true)).await;
                }
            });
        }

        if ttl_sec > 0 && canonical != "idle" {
            let mgr = self.clone();
            self.rt.spawn(async move {
                tokio::time::sleep(Duration::from_secs(ttl_sec as u64)).await;
                let still_same = mgr.inner.lock().unwrap().generation == gen;
                if still_same {
                    let mgr_clear = mgr.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        let _ = mgr_clear.apply_state(
                            "idle",
                            None,
                            "auto-clear".into(),
                            format!("{ttl_sec}秒経過により待機状態へ自動復帰"),
                            Some(0),
                        );
                    })
                    .await;
                }
            });
        }

        self.emit_status();
        self.status()
    }

    fn is_running(&self) -> bool {
        self.inner.lock().unwrap().running
    }

    fn emit_status(&self) {
        let cb = self.on_status.lock().unwrap().clone();
        if let Some(f) = cb {
            f(self.status());
        }
    }

    fn start_server_on(&self, port: u16) {
        let addr = format!("127.0.0.1:{port}");
        let listener = match TcpListener::bind(&addr) {
            Ok(l) => l,
            Err(e) => {
                let mut st = self.inner.lock().unwrap();
                st.running = false;
                st.bind_error = Some(format!("ポート {port} の待受に失敗: {e}"));
                return;
            }
        };

        let _ = listener.set_nonblocking(false);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let mgr = self.clone();

        let join = thread::Builder::new()
            .name(format!("au05-hooks-http-{port}"))
            .spawn(move || {
                tracing::info!("VibeKey local LED hook server listening on http://127.0.0.1:{port}");
                for stream in listener.incoming() {
                    if stop_thread.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Ok(stream) = stream {
                        let mgr_req = mgr.clone();
                        thread::spawn(move || {
                            handle_client(stream, &mgr_req);
                        });
                    }
                }
                tracing::info!("VibeKey local LED hook server stopped (port {port})");
            })
            .ok();

        {
            let mut st = self.inner.lock().unwrap();
            st.running = join.is_some();
            st.bind_error = if join.is_some() {
                None
            } else {
                Some("HTTP サーバースレッドの起動に失敗しました".into())
            };
        }

        *self.server.lock().unwrap() = Some(ServerHandle { port, stop, join });
    }

    fn stop_server(&self) {
        let handle = self.server.lock().unwrap().take();
        if let Some(mut h) = handle {
            h.stop.store(true, Ordering::SeqCst);
            // Wake up blocking accept() on localhost
            if let Ok(s) = TcpStream::connect_timeout(
                &format!("127.0.0.1:{}", h.port).parse().unwrap(),
                Duration::from_millis(200),
            ) {
                let _ = s.shutdown(Shutdown::Both);
            }
            if let Some(j) = h.join.take() {
                let _ = j.join();
            }
        }
        let mut st = self.inner.lock().unwrap();
        st.running = false;
    }
}

pub fn normalize_state_name(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "idle" | "off" | "clear" | "reset" => "idle",
        "working" | "thinking" | "busy" | "running" | "active" => "working",
        "waiting" | "approval" | "confirm" | "permission" | "input" | "pending" => "waiting",
        "attention" | "error" | "failed" | "fail" | "cancel" | "alert" | "interrupted" => {
            "attention"
        }
        "listening" | "voice" | "mic" | "recording" => "listening",
        "done" | "complete" | "completed" | "notify" | "ready" | "success" => "done",
        _ => "waiting",
    }
}

pub fn pattern_for_state(patterns: &HookLedPatterns, state: &str) -> [u8; 4] {
    match state {
        "idle" => clamp_leds(patterns.idle),
        "working" => clamp_leds(patterns.working),
        "waiting" => clamp_leds(patterns.waiting),
        "attention" => clamp_leds(patterns.attention),
        "listening" => clamp_leds(patterns.listening),
        "done" => clamp_leds(patterns.done),
        _ => clamp_leds(patterns.waiting),
    }
}

fn clamp_leds(leds: [u8; 4]) -> [u8; 4] {
    [
        leds[0].min(2),
        leds[1].min(2),
        leds[2].min(2),
        leds[3].min(2),
    ]
}

// --- Minimal Zero-Dependency Localhost HTTP/1.1 Server ---

struct HttpRequest {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    body: Vec<u8>,
}

fn read_http_request(stream: &mut TcpStream) -> Option<HttpRequest> {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));

    let mut buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 2048];
    let header_end;
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => return None,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if let Some(pos) = find_header_end(&buf) {
                    header_end = pos;
                    break;
                }
                if buf.len() > 16 * 1024 {
                    return None;
                }
            }
            Err(_) => return None,
        }
    }

    let (method, raw_target, content_length) = {
        let header_str = std::str::from_utf8(&buf[..header_end]).ok()?;
        let mut lines = header_str.lines();
        let req_line = lines.next()?;
        let mut parts = req_line.split_whitespace();
        let method = parts.next()?.to_ascii_uppercase();
        let raw_target = parts.next()?.to_string();

        let mut content_length: usize = 0;
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                if k.trim().eq_ignore_ascii_case("content-length") {
                    content_length = v.trim().parse::<usize>().unwrap_or(0).min(64 * 1024);
                }
            }
        }
        (method, raw_target, content_length)
    };

    let body_start = header_end + 4;
    while buf.len() < body_start + content_length {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(_) => break,
        }
    }

    let body = if body_start <= buf.len() {
        let end = (body_start + content_length).min(buf.len());
        buf[body_start..end].to_vec()
    } else {
        Vec::new()
    };

    let (path, query_str) = match raw_target.split_once('?') {
        Some((p, q)) => (p.to_string(), q),
        None => (raw_target.to_string(), ""),
    };

    let query = query_str
        .split('&')
        .filter(|s| !s.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((k, v)) => (percent_decode(k), percent_decode(v)),
            None => (percent_decode(pair), String::new()),
        })
        .collect();

    Some(HttpRequest {
        method,
        path,
        query,
        body,
    })
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_get<'a>(query: &'a [(String, String)], key: &str) -> Option<&'a str> {
    query
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.as_str())
}

fn write_json_response(stream: &mut TcpStream, status_line: &str, body: &Value) {
    let payload = serde_json::to_string(body).unwrap_or_else(|_| "{}".into());
    let resp = format!(
        "HTTP/1.1 {status_line}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        payload.len(),
        payload
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

fn handle_client(mut stream: TcpStream, mgr: &HookManager) {
    let Some(req) = read_http_request(&mut stream) else {
        return;
    };

    let path = req.path.trim_end_matches('/');
    let path = if path.is_empty() { "/" } else { path };

    match (req.method.as_str(), path) {
        ("GET", "/") | ("GET", "/health") | ("GET", "/state") => {
            let status = mgr.status();
            let device_online = mgr.driver.snapshot().device_online;
            write_json_response(
                &mut stream,
                "200 OK",
                &json!({
                    "ok": true,
                    "service": "VibeKey Configurer Local LED Hook Server",
                    "device_online": device_online,
                    "state": status.current_state,
                    "leds": status.current_leds,
                    "source": status.current_source,
                    "message": status.current_message,
                    "updated_at": status.updated_at,
                }),
            );
        }
        ("GET", "/clear") | ("POST", "/clear") => {
            let source = query_get(&req.query, "source").unwrap_or("http");
            let st = mgr.clear_state(source);
            write_json_response(
                &mut stream,
                "200 OK",
                &json!({
                    "ok": true,
                    "state": st.current_state,
                    "leds": st.current_leds,
                }),
            );
        }
        ("POST", "/state") => {
            let parsed: Result<StateRequest, _> = if req.body.is_empty() {
                Ok(StateRequest {
                    state: query_get(&req.query, "state").map(str::to_string),
                    leds: None,
                    source: query_get(&req.query, "source").map(str::to_string),
                    message: query_get(&req.query, "message").map(str::to_string),
                    ttl_sec: query_get(&req.query, "ttl_sec").and_then(|s| s.parse().ok()),
                })
            } else {
                serde_json::from_slice(&req.body)
            };

            match parsed {
                Ok(body) => {
                    let state_name = body
                        .state
                        .as_deref()
                        .unwrap_or(if body.leds.is_some() { "custom" } else { "waiting" });
                    let source = body.source.unwrap_or_else(|| "http".into());
                    let msg = body.message.unwrap_or_default();
                    let st = mgr.apply_state(state_name, body.leds, source, msg, body.ttl_sec);
                    write_json_response(
                        &mut stream,
                        "200 OK",
                        &json!({
                            "ok": true,
                            "state": st.current_state,
                            "leds": st.current_leds,
                        }),
                    );
                }
                Err(e) => {
                    write_json_response(
                        &mut stream,
                        "400 Bad Request",
                        &json!({ "ok": false, "error": format!("Invalid JSON: {e}") }),
                    );
                }
            }
        }
        ("GET" | "POST", p) if p.starts_with("/state/") => {
            let state_name = p.trim_start_matches("/state/");
            let source = query_get(&req.query, "source")
                .unwrap_or("http")
                .to_string();
            let msg = query_get(&req.query, "message")
                .unwrap_or("")
                .to_string();
            let ttl = query_get(&req.query, "ttl_sec").and_then(|s| s.parse().ok());
            let st = mgr.apply_state(state_name, None, source, msg, ttl);
            write_json_response(
                &mut stream,
                "200 OK",
                &json!({
                    "ok": true,
                    "state": st.current_state,
                    "leds": st.current_leds,
                }),
            );
        }
        ("POST" | "GET", "/hooks/claude") => {
            let payload: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let event_hint = query_get(&req.query, "event");
            let (state_name, message) = map_claude_hook(&payload, event_hint);
            let st = mgr.apply_state(state_name, None, "claude-code".into(), message, None);
            write_json_response(
                &mut stream,
                "200 OK",
                &json!({
                    "ok": true,
                    "state": st.current_state,
                    "leds": st.current_leds,
                }),
            );
        }
        ("POST" | "GET", "/hooks/codex") => {
            let payload: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let event_hint = query_get(&req.query, "event");
            let (state_name, message) = map_codex_hook(&payload, event_hint);
            let st = mgr.apply_state(state_name, None, "codex".into(), message, None);
            write_json_response(
                &mut stream,
                "200 OK",
                &json!({
                    "ok": true,
                    "state": st.current_state,
                    "leds": st.current_leds,
                }),
            );
        }
        ("POST" | "GET", "/hooks/antigravity") => {
            let payload: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let event_hint = query_get(&req.query, "event");
            let (state_name, message) = map_antigravity_hook(&payload, event_hint);
            let st = mgr.apply_state(state_name, None, "antigravity".into(), message, None);
            write_json_response(
                &mut stream,
                "200 OK",
                &json!({
                    "ok": true,
                    "state": st.current_state,
                    "leds": st.current_leds,
                }),
            );
        }
        _ => {
            write_json_response(
                &mut stream,
                "404 Not Found",
                &json!({
                    "ok": false,
                    "error": "Not found",
                    "endpoints": [
                        "GET /health",
                        "GET /state",
                        "GET|POST /state/<idle|working|waiting|attention|listening|done>",
                        "POST /state",
                        "POST /hooks/claude",
                        "POST /hooks/codex",
                        "POST /hooks/antigravity",
                        "GET|POST /clear"
                    ]
                }),
            );
        }
    }
}

/// Maps Claude Code hook payload JSON (and optional ?event= query hint) to (state, message).
pub fn map_claude_hook(payload: &Value, event_hint: Option<&str>) -> (&'static str, String) {
    let event = payload
        .get("hook_event_name")
        .and_then(|v| v.as_str())
        .or(event_hint)
        .unwrap_or("");
    let notif_type = payload
        .get("notification_type")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let tool_name = payload
        .get("tool_name")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let raw_msg = payload
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    match event {
        "PermissionRequest" => {
            let msg = if !tool_name.is_empty() {
                format!("承認待ち: {tool_name}")
            } else {
                "承認待ち (PermissionRequest)".into()
            };
            ("waiting", msg)
        }
        "Notification" => match notif_type {
            "permission_prompt" | "elicitation_dialog" => (
                "waiting",
                if raw_msg.is_empty() {
                    "承認・確認待ち".into()
                } else {
                    truncate_msg(raw_msg, 60)
                },
            ),
            "idle_prompt" => (
                "waiting",
                if raw_msg.is_empty() {
                    "入力待ち (idle_prompt)".into()
                } else {
                    truncate_msg(raw_msg, 60)
                },
            ),
            _ => (
                "attention",
                if raw_msg.is_empty() {
                    "通知 (Notification)".into()
                } else {
                    truncate_msg(raw_msg, 60)
                },
            ),
        },
        "UserPromptSubmit" => ("working", "プロンプト処理中".into()),
        "PreToolUse" | "PostToolUse" => {
            let msg = if !tool_name.is_empty() {
                format!("ツール実行中: {tool_name}")
            } else {
                "処理中".into()
            };
            ("working", msg)
        }
        "Stop" | "SubagentStop" => ("done", "応答完了".into()),
        "SessionEnd" => ("idle", "セッション終了".into()),
        other => {
            if !other.is_empty() {
                (normalize_state_name(other), format!("Event: {other}"))
            } else {
                ("waiting", "Claude Code 通知".into())
            }
        }
    }
}

/// Maps Codex CLI / Codex App hook payload JSON to (state, message).
pub fn map_codex_hook(payload: &Value, event_hint: Option<&str>) -> (&'static str, String) {
    let raw_event = payload
        .get("type")
        .or_else(|| payload.get("hook_event_name"))
        .or_else(|| payload.get("event"))
        .and_then(|v| v.as_str())
        .or(event_hint)
        .unwrap_or("");
    let lower = raw_event.to_ascii_lowercase();
    let msg_field = payload
        .get("last-assistant-message")
        .or_else(|| payload.get("message"))
        .and_then(|v| v.as_str())
        .unwrap_or("");

    if lower.contains("approval")
        || lower.contains("permission")
        || lower.contains("confirm")
        || lower.contains("wait")
        || lower.contains("input")
    {
        (
            "waiting",
            if msg_field.is_empty() {
                format!("承認・入力待ち ({raw_event})")
            } else {
                truncate_msg(msg_field, 60)
            },
        )
    } else if lower.contains("error")
        || lower.contains("fail")
        || lower.contains("cancel")
        || lower.contains("interrupt")
    {
        ("attention", format!("要確認 ({raw_event})"))
    } else if lower.contains("start")
        || lower.contains("working")
        || lower.contains("think")
        || lower.contains("tool")
        || lower.contains("progress")
    {
        ("working", format!("処理中 ({raw_event})"))
    } else if lower.contains("idle") || lower.contains("end") || lower.contains("clear") {
        ("idle", "待機状態へ復帰".into())
    } else if lower.contains("complete") || lower.contains("done") || lower.contains("stop") {
        (
            "done",
            if msg_field.is_empty() {
                "ターン完了".into()
            } else {
                truncate_msg(msg_field, 60)
            },
        )
    } else {
        ("done", "Codex 通知".into())
    }
}

/// Maps Antigravity lifecycle hook payload JSON (camelCase protojson) to (state, message).
pub fn map_antigravity_hook(payload: &Value, event_hint: Option<&str>) -> (&'static str, String) {
    let event = payload
        .get("hookEventName")
        .and_then(|v| v.as_str())
        .or(event_hint)
        .unwrap_or("");
    let tool_name = payload
        .get("toolCall")
        .and_then(|tc| tc.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let tool_error = payload.get("error").and_then(|v| v.as_str()).unwrap_or("");
    let termination_reason = payload
        .get("terminationReason")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    match event {
        "PreInvocation" => {
            let inv = payload
                .get("invocationNum")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            if inv == 0 {
                ("working", "思考開始 (PreInvocation)".into())
            } else {
                ("working", format!("推論中 (#{})", inv + 1))
            }
        }
        "PreToolUse" => {
            if tool_name == "ask_question" {
                ("waiting", "質問への回答待ち (ask_question)".into())
            } else if !tool_name.is_empty() {
                ("working", format!("ツール実行: {tool_name}"))
            } else {
                ("working", "ツール実行中".into())
            }
        }
        "PostToolUse" => {
            if !tool_error.is_empty() {
                let msg = if !tool_name.is_empty() {
                    format!("ツールエラー ({tool_name}): {}", truncate_msg(tool_error, 40))
                } else {
                    format!("ツールエラー: {}", truncate_msg(tool_error, 48))
                };
                ("attention", msg)
            } else if !tool_name.is_empty() {
                ("working", format!("ツール完了: {tool_name}"))
            } else {
                ("working", "ツール完了".into())
            }
        }
        "Stop" => match termination_reason {
            "ERROR" => {
                let msg = if !tool_error.is_empty() {
                    format!("エラー停止: {}", truncate_msg(tool_error, 48))
                } else {
                    "エラーにより停止".into()
                };
                ("attention", msg)
            }
            "USER_CANCELED" => ("idle", "ユーザーによりキャンセル".into()),
            "MAX_INVOCATIONS" | "MAX_FORCED_INVOCATIONS" | "MAX_TOKEN_BUDGET_EXCEEDED" => {
                ("attention", format!("上限到達 ({termination_reason})"))
            }
            _ => ("done", "応答完了・入力待ち".into()),
        },
        "SessionStart" => ("idle", "セッション開始".into()),
        other => {
            if !other.is_empty() {
                (normalize_state_name(other), format!("Event: {other}"))
            } else {
                ("done", "Antigravity 通知".into())
            }
        }
    }
}

fn truncate_msg(s: &str, max_chars: usize) -> String {
    let clean = s.replace('\n', " ");
    let mut chars = clean.chars();
    let out: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{out}…")
    } else {
        out
    }
}

// --- Claude Code (~/.claude/settings.json) Safe Installer & Uninstaller ---

pub fn claude_settings_path() -> Result<PathBuf, String> {
    let home = dirs::home_dir().ok_or_else(|| "ホームディレクトリを取得できません".to_string())?;
    Ok(home.join(".claude").join("settings.json"))
}

pub fn build_claude_hook_command(port: u16, event: &str) -> String {
    format!(
        "curl -sS --max-time 1 -X POST \"http://127.0.0.1:{port}/hooks/claude?event={event}\" -H \"Content-Type: application/json\" --data-binary @- >/dev/null 2>&1 || true {VIBEKEY_HOOK_MARKER}"
    )
}

fn is_vibekey_hook_entry(entry: &Value) -> bool {
    if let Some(hooks) = entry.get("hooks").and_then(|h| h.as_array()) {
        for h in hooks {
            if let Some(cmd) = h.get("command").and_then(|c| c.as_str()) {
                if cmd.contains(VIBEKEY_HOOK_MARKER) {
                    return true;
                }
            }
        }
    }
    false
}

fn extract_port_from_command(cmd: &str) -> Option<u16> {
    let marker = "http://127.0.0.1:";
    let idx = cmd.find(marker)?;
    let rest = &cmd[idx + marker.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u16>().ok()
}

pub fn inspect_claude_hooks_value(val: &Value) -> (Vec<String>, Option<u16>) {
    let mut events = Vec::new();
    let mut detected_port = None;
    if let Some(hooks_obj) = val.get("hooks").and_then(|h| h.as_object()) {
        for (ev_name, entries) in hooks_obj {
            if let Some(arr) = entries.as_array() {
                for entry in arr {
                    if is_vibekey_hook_entry(entry) {
                        events.push(ev_name.clone());
                        if detected_port.is_none() {
                            if let Some(cmd) = entry
                                .get("hooks")
                                .and_then(|h| h.as_array())
                                .and_then(|a| a.first())
                                .and_then(|o| o.get("command"))
                                .and_then(|c| c.as_str())
                            {
                                detected_port = extract_port_from_command(cmd);
                            }
                        }
                        break;
                    }
                }
            }
        }
    }
    events.sort();
    (events, detected_port)
}

pub fn merge_claude_hooks_value(root: &mut Value, port: u16) -> Result<(), String> {
    if !root.is_object() {
        *root = json!({});
    }
    let root_obj = root.as_object_mut().unwrap();
    if !root_obj.get("hooks").is_some_and(|v| v.is_object()) {
        root_obj.insert("hooks".into(), json!({}));
    }
    let hooks_obj = root_obj.get_mut("hooks").unwrap().as_object_mut().unwrap();

    for &(event, has_matcher) in CLAUDE_HOOK_EVENTS {
        let arr = hooks_obj
            .entry(event.to_string())
            .or_insert_with(|| json!([]));
        if !arr.is_array() {
            *arr = json!([]);
        }
        let vec = arr.as_array_mut().unwrap();
        // Remove any previous VibeKey hook entry for idempotent update
        vec.retain(|e| !is_vibekey_hook_entry(e));

        let cmd = build_claude_hook_command(port, event);
        let new_entry = if has_matcher {
            json!({
                "matcher": "",
                "hooks": [{
                    "type": "command",
                    "command": cmd
                }]
            })
        } else {
            json!({
                "hooks": [{
                    "type": "command",
                    "command": cmd
                }]
            })
        };
        vec.push(new_entry);
    }

    Ok(())
}

pub fn remove_claude_hooks_value(root: &mut Value) {
    let Some(root_obj) = root.as_object_mut() else {
        return;
    };
    let Some(hooks_obj) = root_obj.get_mut("hooks").and_then(|v| v.as_object_mut()) else {
        return;
    };

    let mut empty_keys = Vec::new();
    for (k, v) in hooks_obj.iter_mut() {
        if let Some(arr) = v.as_array_mut() {
            arr.retain(|e| !is_vibekey_hook_entry(e));
            if arr.is_empty() {
                empty_keys.push(k.clone());
            }
        }
    }
    for k in empty_keys {
        hooks_obj.remove(&k);
    }
    if hooks_obj.is_empty() {
        root_obj.remove("hooks");
    }
}

pub fn get_claude_hooks_status() -> Result<ClaudeHooksStatus, String> {
    let path = claude_settings_path()?;
    let exists = path.exists();
    let (events, port) = if exists {
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("settings.json の読み込みに失敗: {e}"))?;
        let val: Value = serde_json::from_str(&raw).unwrap_or(json!({}));
        inspect_claude_hooks_value(&val)
    } else {
        (Vec::new(), None)
    };
    Ok(ClaudeHooksStatus {
        settings_path: path.to_string_lossy().into_owned(),
        file_exists: exists,
        installed: !events.is_empty(),
        installed_events: events,
        installed_port: port,
    })
}

pub fn install_claude_hooks(port: u16) -> Result<ClaudeHooksStatus, String> {
    let path = claude_settings_path()?;
    let mut root = if path.exists() {
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("settings.json の読み込みに失敗: {e}"))?;
        if raw.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&raw)
                .map_err(|e| format!("既存の settings.json が不正な JSON です: {e}"))?
        }
    } else {
        json!({})
    };

    merge_claude_hooks_value(&mut root, port)?;

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("~/.claude ディレクトリ作成に失敗: {e}"))?;
    }
    let out = serde_json::to_string_pretty(&root)
        .map_err(|e| format!("JSON シリアライズ失敗: {e}"))?;
    fs::write(&path, format!("{out}\n"))
        .map_err(|e| format!("settings.json の書き込みに失敗: {e}"))?;

    get_claude_hooks_status()
}

pub fn uninstall_claude_hooks() -> Result<ClaudeHooksStatus, String> {
    let path = claude_settings_path()?;
    if !path.exists() {
        return get_claude_hooks_status();
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("settings.json の読み込みに失敗: {e}"))?;
    let mut root: Value = serde_json::from_str(&raw)
        .map_err(|e| format!("既存の settings.json が不正な JSON です: {e}"))?;

    remove_claude_hooks_value(&mut root);

    let out = serde_json::to_string_pretty(&root)
        .map_err(|e| format!("JSON シリアライズ失敗: {e}"))?;
    fs::write(&path, format!("{out}\n"))
        .map_err(|e| format!("settings.json の書き込みに失敗: {e}"))?;

    get_claude_hooks_status()
}

// --- Antigravity (~/.gemini/config/hooks.json) Safe Installer & Uninstaller ---

pub fn antigravity_hooks_path() -> Result<PathBuf, String> {
    let home = dirs::home_dir().ok_or_else(|| "ホームディレクトリを取得できません".to_string())?;
    Ok(home.join(".gemini").join("config").join("hooks.json"))
}

pub fn build_antigravity_hook_command(port: u16, event: &str) -> String {
    let stdout_json = if event == "Stop" {
        r#"{"decision":"stop"}"#
    } else {
        "{}"
    };
    format!(
        "curl -sS --connect-timeout 0.2 --max-time 0.8 -X POST \"http://127.0.0.1:{port}/hooks/antigravity?event={event}\" -H \"Content-Type: application/json\" --data-binary @- >/dev/null 2>&1 || true; printf '{stdout_json}' {VIBEKEY_HOOK_MARKER}"
    )
}

pub fn inspect_antigravity_hooks_value(val: &Value) -> (Vec<String>, Option<u16>) {
    let mut events = Vec::new();
    let mut detected_port = None;
    let Some(spec) = val.get(ANTIGRAVITY_HOOK_KEY).and_then(|v| v.as_object()) else {
        return (events, detected_port);
    };

    for &(ev_name, has_matcher) in ANTIGRAVITY_HOOK_EVENTS {
        let Some(arr) = spec.get(ev_name).and_then(|v| v.as_array()) else {
            continue;
        };
        if arr.is_empty() {
            continue;
        }
        events.push(ev_name.to_string());
        if detected_port.is_none() {
            let cmd = if has_matcher {
                arr.first()
                    .and_then(|g| g.get("hooks"))
                    .and_then(|h| h.as_array())
                    .and_then(|a| a.first())
                    .and_then(|o| o.get("command"))
                    .and_then(|c| c.as_str())
            } else {
                arr.first()
                    .and_then(|o| o.get("command"))
                    .and_then(|c| c.as_str())
            };
            if let Some(c) = cmd {
                detected_port = extract_port_from_command(c);
            }
        }
    }
    events.sort();
    (events, detected_port)
}

pub fn merge_antigravity_hooks_value(root: &mut Value, port: u16) -> Result<(), String> {
    if !root.is_object() {
        *root = json!({});
    }
    let root_obj = root.as_object_mut().unwrap();
    let mut spec = serde_json::Map::new();

    for &(event, has_matcher) in ANTIGRAVITY_HOOK_EVENTS {
        let cmd = build_antigravity_hook_command(port, event);
        let handler = json!({
            "type": "command",
            "command": cmd,
            "timeout": 3
        });
        let value = if has_matcher {
            json!([{
                "matcher": "",
                "hooks": [handler]
            }])
        } else {
            json!([handler])
        };
        spec.insert(event.to_string(), value);
    }

    root_obj.insert(ANTIGRAVITY_HOOK_KEY.to_string(), Value::Object(spec));
    Ok(())
}

pub fn remove_antigravity_hooks_value(root: &mut Value) {
    if let Some(root_obj) = root.as_object_mut() {
        root_obj.remove(ANTIGRAVITY_HOOK_KEY);
    }
}

pub fn get_antigravity_hooks_status() -> Result<AntigravityHooksStatus, String> {
    let path = antigravity_hooks_path()?;
    let exists = path.exists();
    let (events, port) = if exists {
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("hooks.json の読み込みに失敗: {e}"))?;
        let val: Value = serde_json::from_str(&raw).unwrap_or(json!({}));
        inspect_antigravity_hooks_value(&val)
    } else {
        (Vec::new(), None)
    };
    Ok(AntigravityHooksStatus {
        hooks_path: path.to_string_lossy().into_owned(),
        file_exists: exists,
        installed: !events.is_empty(),
        installed_events: events,
        installed_port: port,
    })
}

pub fn install_antigravity_hooks(port: u16) -> Result<AntigravityHooksStatus, String> {
    let path = antigravity_hooks_path()?;
    let mut root = if path.exists() {
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("hooks.json の読み込みに失敗: {e}"))?;
        if raw.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&raw)
                .map_err(|e| format!("既存の hooks.json が不正な JSON です: {e}"))?
        }
    } else {
        json!({})
    };

    merge_antigravity_hooks_value(&mut root, port)?;

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("~/.gemini/config ディレクトリ作成に失敗: {e}"))?;
    }
    let out = serde_json::to_string_pretty(&root)
        .map_err(|e| format!("JSON シリアライズ失敗: {e}"))?;
    fs::write(&path, format!("{out}\n"))
        .map_err(|e| format!("hooks.json の書き込みに失敗: {e}"))?;

    get_antigravity_hooks_status()
}

pub fn uninstall_antigravity_hooks() -> Result<AntigravityHooksStatus, String> {
    let path = antigravity_hooks_path()?;
    if !path.exists() {
        return get_antigravity_hooks_status();
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("hooks.json の読み込みに失敗: {e}"))?;
    let mut root: Value = serde_json::from_str(&raw)
        .map_err(|e| format!("既存の hooks.json が不正な JSON です: {e}"))?;

    remove_antigravity_hooks_value(&mut root);

    let out = serde_json::to_string_pretty(&root)
        .map_err(|e| format!("JSON シリアライズ失敗: {e}"))?;
    fs::write(&path, format!("{out}\n"))
        .map_err(|e| format!("hooks.json の書き込みに失敗: {e}"))?;

    get_antigravity_hooks_status()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_hook_mapping_covers_key_events() {
        let perm = json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash"});
        let (st, msg) = map_claude_hook(&perm, None);
        assert_eq!(st, "waiting");
        assert!(msg.contains("Bash"));

        let notif_perm = json!({
            "hook_event_name": "Notification",
            "notification_type": "permission_prompt",
            "message": "Claude needs approval"
        });
        assert_eq!(map_claude_hook(&notif_perm, None).0, "waiting");

        let notif_idle = json!({
            "hook_event_name": "Notification",
            "notification_type": "idle_prompt"
        });
        assert_eq!(map_claude_hook(&notif_idle, None).0, "waiting");

        let submit = json!({"hook_event_name": "UserPromptSubmit"});
        assert_eq!(map_claude_hook(&submit, None).0, "working");

        let stop = json!({"hook_event_name": "Stop"});
        assert_eq!(map_claude_hook(&stop, None).0, "done");

        let end = json!({"hook_event_name": "SessionEnd"});
        assert_eq!(map_claude_hook(&end, None).0, "idle");
    }

    #[test]
    fn codex_hook_mapping_works() {
        let done = json!({"type": "agent-turn-complete", "last-assistant-message": "All tests pass"});
        assert_eq!(map_codex_hook(&done, None).0, "done");

        let wait = json!({"type": "approval-requested"});
        assert_eq!(map_codex_hook(&wait, None).0, "waiting");

        let err = json!({"event": "task-failed"});
        assert_eq!(map_codex_hook(&err, None).0, "attention");
    }

    #[test]
    fn claude_settings_merge_preserves_existing_hooks_and_uninstalls_cleanly() {
        let mut root = json!({
            "theme": "dark",
            "hooks": {
                "PreToolUse": [
                    {
                        "matcher": "Bash",
                        "hooks": [{ "type": "command", "command": "echo existing-user-hook" }]
                    }
                ]
            }
        });

        merge_claude_hooks_value(&mut root, 17385).unwrap();
        let (events, port) = inspect_claude_hooks_value(&root);
        assert_eq!(port, Some(17385));
        assert_eq!(events.len(), CLAUDE_HOOK_EVENTS.len());
        // Existing PreToolUse hook must remain untouched
        assert_eq!(root["hooks"]["PreToolUse"].as_array().unwrap().len(), 2);
        assert_eq!(root["theme"], "dark");

        // Re-installing with a new port should update idempotently without duplicating
        merge_claude_hooks_value(&mut root, 18000).unwrap();
        let (_, port2) = inspect_claude_hooks_value(&root);
        assert_eq!(port2, Some(18000));
        assert_eq!(root["hooks"]["PreToolUse"].as_array().unwrap().len(), 2);

        // Uninstalling removes only VibeKey entries and keeps existing user hook
        remove_claude_hooks_value(&mut root);
        let (events_after, _) = inspect_claude_hooks_value(&root);
        assert!(events_after.is_empty());
        assert_eq!(root["hooks"]["PreToolUse"].as_array().unwrap().len(), 1);
        assert_eq!(
            root["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
            "echo existing-user-hook"
        );
        assert!(root["hooks"].get("Stop").is_none());
    }

    #[test]
    fn antigravity_hook_mapping_covers_lifecycle_events() {
        let pre_inv = json!({"hookEventName": "PreInvocation", "invocationNum": 0});
        assert_eq!(map_antigravity_hook(&pre_inv, None).0, "working");

        let ask = json!({
            "hookEventName": "PreToolUse",
            "toolCall": { "name": "ask_question" }
        });
        assert_eq!(map_antigravity_hook(&ask, None).0, "waiting");

        let tool_err = json!({
            "hookEventName": "PostToolUse",
            "toolCall": { "name": "run_command" },
            "error": "exit status 1"
        });
        assert_eq!(map_antigravity_hook(&tool_err, None).0, "attention");

        let stop_done = json!({
            "hookEventName": "Stop",
            "terminationReason": "NO_TOOL_CALL",
            "fullyIdle": true
        });
        assert_eq!(map_antigravity_hook(&stop_done, None).0, "done");

        let stop_err = json!({
            "hookEventName": "Stop",
            "terminationReason": "ERROR"
        });
        assert_eq!(map_antigravity_hook(&stop_err, None).0, "attention");

        let stop_cancel = json!({
            "hookEventName": "Stop",
            "terminationReason": "USER_CANCELED"
        });
        assert_eq!(map_antigravity_hook(&stop_cancel, None).0, "idle");
    }

    #[test]
    fn antigravity_hooks_json_merge_preserves_existing_hooks_and_uninstalls_cleanly() {
        let mut root = json!({
            "my-linter": {
                "PostToolUse": [
                    {
                        "matcher": "edit_file",
                        "hooks": [{ "type": "command", "command": "./lint.sh" }]
                    }
                ]
            }
        });

        merge_antigravity_hooks_value(&mut root, 17385).unwrap();
        let (events, port) = inspect_antigravity_hooks_value(&root);
        assert_eq!(port, Some(17385));
        assert_eq!(events.len(), ANTIGRAVITY_HOOK_EVENTS.len());
        assert!(root.get("my-linter").is_some());

        // Re-installing updates port cleanly
        merge_antigravity_hooks_value(&mut root, 19000).unwrap();
        let (_, port2) = inspect_antigravity_hooks_value(&root);
        assert_eq!(port2, Some(19000));

        // Uninstalling removes only vibekey-led-sync
        remove_antigravity_hooks_value(&mut root);
        let (events_after, _) = inspect_antigravity_hooks_value(&root);
        assert!(events_after.is_empty());
        assert!(root.get("my-linter").is_some());
    }
}
