use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{Local, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config;

pub const GITHUB_REPO: &str = "blue1st/VibeKey-Configurer";
pub const RELEASES_PAGE_URL: &str = "https://github.com/blue1st/VibeKey-Configurer/releases";
const LATEST_API_URL: &str =
    "https://api.github.com/repos/blue1st/VibeKey-Configurer/releases/latest";
const LATEST_WEB_URL: &str = "https://github.com/blue1st/VibeKey-Configurer/releases/latest";
pub const CHECK_INTERVAL_SECS: i64 = 24 * 60 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateStatus {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_url: String,
    pub release_name: Option<String>,
    pub release_notes: Option<String>,
    pub published_at: Option<String>,
    pub last_checked_at: Option<String>,
    pub checking: bool,
    pub last_error: Option<String>,
    pub auto_check_enabled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct CachedUpdateState {
    last_checked_unix: Option<i64>,
    last_checked_at: Option<String>,
    latest_version: Option<String>,
    release_url: Option<String>,
    release_name: Option<String>,
    release_notes: Option<String>,
    published_at: Option<String>,
}

#[derive(Debug, Clone)]
struct FetchedRelease {
    tag_name: String,
    html_url: String,
    name: Option<String>,
    body: Option<String>,
    published_at: Option<String>,
}

pub type UpdateStatusCallback = Arc<dyn Fn(UpdateStatus) + Send + Sync>;

struct Inner {
    auto_check_enabled: bool,
    checking: bool,
    last_checked_unix: Option<i64>,
    last_checked_at: Option<String>,
    latest_version: Option<String>,
    release_url: Option<String>,
    release_name: Option<String>,
    release_notes: Option<String>,
    published_at: Option<String>,
    last_error: Option<String>,
}

#[derive(Clone)]
pub struct UpdateManager {
    inner: Arc<Mutex<Inner>>,
    rt: tokio::runtime::Handle,
    on_status: Arc<Mutex<Option<UpdateStatusCallback>>>,
}

impl UpdateManager {
    pub fn new(auto_check_enabled: bool, rt: tokio::runtime::Handle) -> Self {
        let cached = load_cache();
        let inner = Inner {
            auto_check_enabled,
            checking: false,
            last_checked_unix: cached.last_checked_unix,
            last_checked_at: cached.last_checked_at,
            latest_version: cached.latest_version,
            release_url: cached.release_url,
            release_name: cached.release_name,
            release_notes: cached.release_notes,
            published_at: cached.published_at,
            last_error: None,
        };
        Self {
            inner: Arc::new(Mutex::new(inner)),
            rt,
            on_status: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_callback(&self, cb: UpdateStatusCallback) {
        *self.on_status.lock().unwrap() = Some(cb);
    }

    pub fn current_version() -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    pub fn status(&self) -> UpdateStatus {
        let st = self.inner.lock().unwrap();
        let current = Self::current_version().to_string();
        let update_available = st
            .latest_version
            .as_deref()
            .is_some_and(|latest| is_newer_version(&current, latest));
        let release_url = st
            .release_url
            .clone()
            .unwrap_or_else(|| RELEASES_PAGE_URL.to_string());

        UpdateStatus {
            current_version: current,
            latest_version: st.latest_version.clone(),
            update_available,
            release_url,
            release_name: st.release_name.clone(),
            release_notes: st.release_notes.clone(),
            published_at: st.published_at.clone(),
            last_checked_at: st.last_checked_at.clone(),
            checking: st.checking,
            last_error: st.last_error.clone(),
            auto_check_enabled: st.auto_check_enabled,
        }
    }

    pub fn set_auto_check_enabled(&self, enabled: bool) {
        let should_check = {
            let mut st = self.inner.lock().unwrap();
            let was_enabled = st.auto_check_enabled;
            st.auto_check_enabled = enabled;
            enabled && !was_enabled && is_check_due(st.last_checked_unix, Utc::now().timestamp())
        };
        self.emit_status();
        if should_check {
            self.trigger_background_check();
        }
    }

    pub fn start_background_loop(&self) {
        let mgr = self.clone();
        self.rt.spawn(async move {
            // Brief startup delay so network & UI settle first
            tokio::time::sleep(Duration::from_secs(5)).await;
            loop {
                let due = {
                    let st = mgr.inner.lock().unwrap();
                    st.auto_check_enabled
                        && !st.checking
                        && is_check_due(st.last_checked_unix, Utc::now().timestamp())
                };
                if due {
                    let mgr_check = mgr.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        let _ = mgr_check.check_now_blocking();
                    })
                    .await;
                }
                // Wake up hourly and compare against wall-clock (handles macOS sleep cleanly)
                tokio::time::sleep(Duration::from_secs(3600)).await;
            }
        });
    }

    pub fn trigger_background_check(&self) {
        let mgr = self.clone();
        self.rt.spawn(async move {
            let _ = tokio::task::spawn_blocking(move || {
                let _ = mgr.check_now_blocking();
            })
            .await;
        });
    }

    pub fn check_now_blocking(&self) -> UpdateStatus {
        {
            let mut st = self.inner.lock().unwrap();
            if st.checking {
                drop(st);
                return self.status();
            }
            st.checking = true;
            st.last_error = None;
        }
        self.emit_status();

        let fetched = fetch_latest_release(Self::current_version());
        let now_unix = Utc::now().timestamp();
        let now_display = Local::now().format("%Y-%m-%d %H:%M").to_string();

        let cache_to_save = {
            let mut st = self.inner.lock().unwrap();
            st.checking = false;
            match fetched {
                Ok(rel) => {
                    let normalized = normalize_version(&rel.tag_name).to_string();
                    st.last_checked_unix = Some(now_unix);
                    st.last_checked_at = Some(now_display);
                    st.latest_version = Some(normalized);
                    st.release_url = Some(rel.html_url);
                    st.release_name = rel.name;
                    st.release_notes = rel.body;
                    st.published_at = rel.published_at;
                    st.last_error = None;
                    Some(CachedUpdateState {
                        last_checked_unix: st.last_checked_unix,
                        last_checked_at: st.last_checked_at.clone(),
                        latest_version: st.latest_version.clone(),
                        release_url: st.release_url.clone(),
                        release_name: st.release_name.clone(),
                        release_notes: st.release_notes.clone(),
                        published_at: st.published_at.clone(),
                    })
                }
                Err(err) => {
                    st.last_error = Some(err);
                    None
                }
            }
        };

        if let Some(cache) = cache_to_save {
            save_cache(&cache);
        }

        let status = self.status();
        self.emit_status();
        status
    }

    fn emit_status(&self) {
        let status = self.status();
        if let Some(cb) = self.on_status.lock().unwrap().clone() {
            cb(status);
        }
    }
}

fn cache_path() -> PathBuf {
    let base = config::config_path();
    base.parent()
        .map(|p| p.join("update_check.json"))
        .unwrap_or_else(|| PathBuf::from("update_check.json"))
}

fn load_cache() -> CachedUpdateState {
    let path = cache_path();
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_cache(state: &CachedUpdateState) {
    let path = cache_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(state) {
        let _ = fs::write(path, json);
    }
}

pub fn is_check_due(last_checked_unix: Option<i64>, now_unix: i64) -> bool {
    match last_checked_unix {
        None => true,
        Some(prev) => now_unix.saturating_sub(prev) >= CHECK_INTERVAL_SECS,
    }
}

pub fn normalize_version(raw: &str) -> &str {
    raw.trim().trim_start_matches(['v', 'V'])
}

fn parse_semver_parts(raw: &str) -> Option<((u64, u64, u64), Option<String>)> {
    let trimmed = normalize_version(raw);
    if trimmed.is_empty() {
        return None;
    }
    let without_build = trimmed.split('+').next().unwrap_or(trimmed);
    let mut split = without_build.splitn(2, '-');
    let core = split.next()?;
    let prerelease = split.next().map(|s| s.to_string());

    let mut nums = core.split('.');
    let major = nums.next()?.parse::<u64>().ok()?;
    let minor = nums.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = nums.next().unwrap_or("0").parse::<u64>().ok()?;
    if nums.next().is_some() {
        return None;
    }
    Some(((major, minor, patch), prerelease))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let (Some((cur_core, cur_pre)), Some((lat_core, lat_pre))) =
        (parse_semver_parts(current), parse_semver_parts(latest))
    else {
        return false;
    };
    if lat_core != cur_core {
        return lat_core > cur_core;
    }
    // Same numeric core: stable release is newer than a prerelease
    match (cur_pre, lat_pre) {
        (Some(_), None) => true,
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

fn parse_github_api_response(body: &str) -> Result<FetchedRelease, String> {
    let val: Value =
        serde_json::from_str(body).map_err(|e| format!("Invalid GitHub API JSON: {e}"))?;
    if val.get("draft").and_then(Value::as_bool).unwrap_or(false)
        || val
            .get("prerelease")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    {
        return Err("Latest GitHub release is draft or prerelease".into());
    }
    let tag_name = val
        .get("tag_name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "GitHub release JSON missing tag_name".to_string())?
        .to_string();
    let html_url = val
        .get("html_url")
        .and_then(Value::as_str)
        .filter(|s| s.starts_with("https://github.com/"))
        .map(ToString::to_string)
        .unwrap_or_else(|| format!("{RELEASES_PAGE_URL}/tag/{tag_name}"));
    let name = val
        .get("name")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let notes = val
        .get("body")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let published_at = val
        .get("published_at")
        .and_then(Value::as_str)
        .map(ToString::to_string);

    Ok(FetchedRelease {
        tag_name,
        html_url,
        name,
        body: notes,
        published_at,
    })
}

fn parse_redirect_url(effective_url: &str) -> Option<FetchedRelease> {
    let trimmed = effective_url.trim();
    let marker = "/releases/tag/";
    let idx = trimmed.find(marker)?;
    let tag_raw = &trimmed[idx + marker.len()..];
    let tag = tag_raw
        .split(['?', '#', '/'])
        .next()
        .unwrap_or("")
        .trim();
    if tag.is_empty() {
        return None;
    }
    Some(FetchedRelease {
        tag_name: tag.to_string(),
        html_url: format!("{RELEASES_PAGE_URL}/tag/{tag}"),
        name: Some(format!("VibeKey Configurer {tag}")),
        body: None,
        published_at: None,
    })
}

fn curl_binary() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "/usr/bin/curl"
    }
    #[cfg(not(target_os = "macos"))]
    {
        "curl"
    }
}

fn fetch_latest_release(current_version: &str) -> Result<FetchedRelease, String> {
    let ua = format!("VibeKey-Configurer/{current_version}");

    // Primary: GitHub REST API for latest stable release
    let api_out = Command::new(curl_binary())
        .args([
            "-fsSL",
            "--max-time",
            "12",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "X-GitHub-Api-Version: 2022-11-28",
            "-H",
            &format!("User-Agent: {ua}"),
            LATEST_API_URL,
        ])
        .output();

    if let Ok(out) = api_out {
        if out.status.success() {
            if let Ok(body) = String::from_utf8(out.stdout) {
                if let Ok(rel) = parse_github_api_response(&body) {
                    return Ok(rel);
                }
            }
        }
    }

    // Fallback: follow redirect of /releases/latest (immune to GitHub REST API rate limits)
    let web_out = Command::new(curl_binary())
        .args([
            "-fsSLI",
            "--max-time",
            "12",
            "-o",
            "/dev/null",
            "-w",
            "%{url_effective}",
            "-H",
            &format!("User-Agent: {ua}"),
            LATEST_WEB_URL,
        ])
        .output()
        .map_err(|e| format!("Failed to invoke curl: {e}"))?;

    if !web_out.status.success() {
        let stderr = String::from_utf8_lossy(&web_out.stderr);
        let reason = stderr.trim();
        return Err(if reason.is_empty() {
            "GitHub リリース情報の取得に失敗しました".to_string()
        } else {
            format!("GitHub リリース情報の取得に失敗しました: {reason}")
        });
    }

    let effective = String::from_utf8_lossy(&web_out.stdout);
    parse_redirect_url(&effective)
        .ok_or_else(|| "GitHub リリースページから最新バージョンを特定できませんでした".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_multi_digit_and_prefix() {
        assert!(is_newer_version("0.1.1", "v0.1.2"));
        assert!(is_newer_version("0.1.9", "v0.1.10"));
        assert!(is_newer_version("0.1.10", "0.2.0"));
        assert!(is_newer_version("0.9.9", "v1.0.0"));
        assert!(!is_newer_version("0.1.2", "v0.1.2"));
        assert!(!is_newer_version("0.1.2", "v0.1.1"));
        assert!(!is_newer_version("0.2.0", "v0.1.99"));
        assert!(is_newer_version("0.1.2-rc.1", "v0.1.2"));
        assert!(!is_newer_version("0.1.2", "v0.1.2-rc.1"));
    }

    #[test]
    fn check_due_enforces_24h_interval() {
        assert!(is_check_due(None, 1_700_000_000));
        assert!(!is_check_due(Some(1_700_000_000), 1_700_000_000 + 3600));
        assert!(!is_check_due(
            Some(1_700_000_000),
            1_700_000_000 + CHECK_INTERVAL_SECS - 1
        ));
        assert!(is_check_due(
            Some(1_700_000_000),
            1_700_000_000 + CHECK_INTERVAL_SECS
        ));
    }

    #[test]
    fn parses_github_api_release_json() {
        let json = r#"{
            "tag_name": "v0.1.2",
            "html_url": "https://github.com/blue1st/VibeKey-Configurer/releases/tag/v0.1.2",
            "name": "VibeKey Configurer v0.1.2",
            "body": "Changelog line",
            "published_at": "2026-12-20T00:00:00Z",
            "draft": false,
            "prerelease": false
        }"#;
        let rel = parse_github_api_response(json).expect("should parse valid release JSON");
        assert_eq!(rel.tag_name, "v0.1.2");
        assert_eq!(
            rel.html_url,
            "https://github.com/blue1st/VibeKey-Configurer/releases/tag/v0.1.2"
        );
        assert_eq!(rel.name.as_deref(), Some("VibeKey Configurer v0.1.2"));
        assert_eq!(rel.body.as_deref(), Some("Changelog line"));
    }

    #[test]
    fn parses_releases_latest_redirect_url() {
        let rel = parse_redirect_url(
            "https://github.com/blue1st/VibeKey-Configurer/releases/tag/v0.2.3\n",
        )
        .expect("should parse redirect URL");
        assert_eq!(rel.tag_name, "v0.2.3");
        assert_eq!(
            rel.html_url,
            "https://github.com/blue1st/VibeKey-Configurer/releases/tag/v0.2.3"
        );
        assert!(parse_redirect_url("https://github.com/blue1st/VibeKey-Configurer/releases").is_none());
    }
}
