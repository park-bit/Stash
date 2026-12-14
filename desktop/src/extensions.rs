//! Revera-style extensions: `manifest.json` + `main.js` dropped in
//! `%APPDATA%\Stash\extensions`, run in a small JavaScript sandbox (Boa).
//!
//! The action catalogue follows Revera's extension API. This build hosts the
//! `lyrics.provide` and `network` actions, reads `settings.page` declarations
//! as toggles/text fields, and lists other actions as unsupported. Extensions
//! only reach the hosts they declared, only over HTTPS, and only through the
//! host bridge; the sandbox has no filesystem, clock or browser APIs.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use boa_engine::{js_string, property::Attribute, Context, JsValue, NativeFunction, Source};
use crossbeam_channel::{unbounded, Receiver};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::model::PersistedState;
use crate::storage;

const SAMPLE_ID: &str = "app.myspoti.samples.lrclib";
const SAMPLE_MANIFEST: &str = include_str!("../extensions/lrclib/manifest.json");
const SAMPLE_MAIN: &str = include_str!("../extensions/lrclib/main.js");

const BOOTSTRAP: &str = r#"
globalThis.__stash_providers = Object.create(null);
globalThis.__stash_json = Object.create(null);
globalThis.myspoti = {
  log: function (message) { __stash_host('log', String(message)); },
  query: function (o) {
    var parts = [];
    for (var key in o) {
      if (!Object.prototype.hasOwnProperty.call(o, key)) continue;
      if (o[key] === null || o[key] === undefined) continue;
      parts.push(encodeURIComponent(String(key)) + '=' + encodeURIComponent(String(o[key])));
    }
    return parts.join('&');
  },
  settings: {
    get: function (key) { return __stash_host('settings.get', String(key)); },
    set: function (key, value) { return __stash_host('settings.set', { key: String(key), value: value }); }
  },
  http: {
    get: function (url, options) {
      var response = __stash_host('http.get', { url: String(url), timeout: (options && options.timeout) || 8000 });
      if (!response) response = { ok: false, status: 0, text: '' };
      return {
        ok: response.ok, status: response.status, text: response.text,
        json: function () {
          if (response.text in __stash_json) return __stash_json[response.text];
          var parsed = null;
          try { parsed = JSON.parse(response.text); } catch (error) {}
          __stash_json[response.text] = parsed;
          return parsed;
        }
      };
    },
    post: function (url, body, options) {
      var response = __stash_host('http.post', { url: String(url), body: String(body), timeout: (options && options.timeout) || 8000 });
      if (!response) response = { ok: false, status: 0, text: '' };
      return {
        ok: response.ok, status: response.status, text: response.text,
        json: function () {
          if (response.text in __stash_json) return __stash_json[response.text];
          var parsed = null;
          try { parsed = JSON.parse(response.text); } catch (error) {}
          __stash_json[response.text] = parsed;
          return parsed;
        }
      };
    }
  },
  provide: function (kind, callback) { __stash_providers[String(kind)] = callback; }
};
"#;

#[derive(Clone, Debug, Deserialize)]
pub struct Manifest {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(default)]
    pub settings: Vec<Setting>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Action {
    pub name: String,
    #[serde(default)]
    pub why: String,
    #[serde(default)]
    pub hosts: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Setting {
    pub key: String,
    #[serde(default, rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub default: Value,
}

#[derive(Clone, Debug)]
pub struct Extension {
    pub dir: PathBuf,
    pub manifest: Manifest,
    pub main_js: String,
}

impl Extension {
    pub fn name(&self) -> &str {
        if self.manifest.name.trim().is_empty() {
            &self.manifest.id
        } else {
            &self.manifest.name
        }
    }

    pub fn supports_lyrics(&self) -> bool {
        self.manifest
            .actions
            .iter()
            .any(|a| a.name == "lyrics.provide")
            && self.main_js.trim().len() > 4
    }

    pub fn network_hosts(&self) -> Vec<String> {
        self.manifest
            .actions
            .iter()
            .filter(|a| a.name == "network")
            .flat_map(|a| a.hosts.iter().cloned())
            .collect()
    }

    pub fn unsupported_actions(&self) -> Vec<&Action> {
        self.manifest
            .actions
            .iter()
            .filter(|a| {
                !matches!(
                    a.name.as_str(),
                    "lyrics.provide" | "network" | "settings.page"
                )
            })
            .collect()
    }

    pub fn setting_defaults(&self) -> HashMap<String, Value> {
        let mut out = HashMap::new();
        for setting in &self.manifest.settings {
            let value = if setting.default.is_null() && setting.kind == "toggle" {
                Value::Bool(false)
            } else {
                setting.default.clone()
            };
            out.insert(setting.key.clone(), value);
        }
        out
    }

    pub fn resolved_settings(
        &self,
        saved: Option<&HashMap<String, Value>>,
    ) -> HashMap<String, Value> {
        let mut out = self.setting_defaults();
        if let Some(saved) = saved {
            for (key, value) in saved {
                out.insert(key.clone(), value.clone());
            }
        }
        out
    }
}

pub struct Extensions {
    pub dir: PathBuf,
    pub list: Vec<Extension>,
}

impl Extensions {
    pub fn load(state: &PersistedState) -> Self {
        let dir = extensions_dir();
        let _ = std::fs::create_dir_all(&dir);
        install_sample(&dir);
        let _ = state;
        let mut list = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with('.'))
                    .unwrap_or(false)
                {
                    continue;
                }
                if let Some(ext) = read_extension(&path) {
                    list.push(ext);
                }
            }
        }
        list.sort_by(|a, b| a.name().to_lowercase().cmp(&b.name().to_lowercase()));
        Self { dir, list }
    }

    pub fn reload(&mut self, state: &PersistedState) {
        *self = Self::load(state);
    }

    pub fn enabled(&self, ext: &Extension, state: &PersistedState) -> bool {
        !state.extensions_disabled.contains(&ext.manifest.id)
    }

    pub fn lyrics_extensions(&self, state: &PersistedState) -> Vec<Extension> {
        self.list
            .iter()
            .filter(|e| self.enabled(e, state) && e.supports_lyrics())
            .cloned()
            .collect()
    }

    pub fn install_zip(path: &Path) -> Result<String, String> {
        let file = File::open(path).map_err(|e| format!("Could not open the package: {e}"))?;
        let mut archive =
            zip::ZipArchive::new(file).map_err(|e| format!("Not a readable .zip: {e}"))?;

        let mut manifest_name: Option<String> = None;
        for i in 0..archive.len() {
            let entry = archive
                .by_index(i)
                .map_err(|e| format!("Could not read the package: {e}"))?;
            let name = entry.name().replace('\\', "/");
            if name == "manifest.json" || name.ends_with("/manifest.json") {
                let depth = name.matches('/').count();
                if manifest_name
                    .as_ref()
                    .map(|best| depth < best.matches('/').count())
                    .unwrap_or(true)
                {
                    manifest_name = Some(name);
                }
            }
        }
        let manifest_name =
            manifest_name.ok_or_else(|| "The package has no manifest.json".to_string())?;
        let prefix = manifest_name.trim_end_matches("manifest.json").to_string();

        let manifest_text = {
            let mut entry = archive
                .by_name(&manifest_name)
                .map_err(|e| format!("Could not read manifest.json: {e}"))?;
            let mut text = String::new();
            entry
                .read_to_string(&mut text)
                .map_err(|e| format!("Could not read manifest.json: {e}"))?;
            text
        };
        let manifest: Manifest = serde_json::from_str(&manifest_text)
            .map_err(|e| format!("manifest.json is not valid: {e}"))?;
        if !valid_id(&manifest.id) {
            return Err(
                "The extension id may only use letters, numbers, dots, dashes and underscores"
                    .into(),
            );
        }

        let root = extensions_dir();
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let temp = root.join(format!(".install-{}", manifest.id));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).map_err(|e| e.to_string())?;

        for i in 0..archive.len() {
            let mut entry = archive
                .by_index(i)
                .map_err(|e| format!("Could not read the package: {e}"))?;
            let name = entry.name().replace('\\', "/");
            if !name.starts_with(&prefix) || entry.is_dir() {
                continue;
            }
            let relative = &name[prefix.len()..];
            if relative.is_empty() {
                continue;
            }
            let relative_path = Path::new(relative);
            if !relative_path
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
            {
                return Err("The package contains an unsafe path".into());
            }
            let target = temp.join(relative_path);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut bytes = Vec::new();
            entry
                .read_to_end(&mut bytes)
                .map_err(|e| format!("Could not read a package file: {e}"))?;
            std::fs::write(&target, bytes).map_err(|e| e.to_string())?;
        }
        if !temp.join("main.js").exists() {
            let _ = std::fs::remove_dir_all(&temp);
            return Err("The package has no main.js".into());
        }

        let target = root.join(&manifest.id);
        if target.exists() {
            std::fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&temp, &target).map_err(|e| e.to_string())?;
        Ok(manifest.name)
    }

    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        let dir = self.dir.join(id);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
        }
        self.list.retain(|e| e.manifest.id != id);
        Ok(())
    }

    /// Install a package straight from an HTTPS address. The archive must be
    /// small: a manifest, a script and maybe a few icons.
    pub fn install_url(url: &str) -> Result<String, String> {
        let url = url.trim();
        if !url.starts_with("https://") {
            return Err("Extension packages must be downloaded over HTTPS".into());
        }
        let response = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(8))
            .timeout(Duration::from_secs(60))
            .build()
            .get(url)
            .set("User-Agent", "Stash-Extension/0.2")
            .call();
        let response = match response {
            Ok(response) => response,
            Err(ureq::Error::Status(code, _)) => {
                return Err(format!("Download failed (HTTP {code})"))
            }
            Err(e) => return Err(format!("Download failed: {e}")),
        };
        let mut bytes = Vec::new();
        response
            .into_reader()
            .take(32 * 1024 * 1024)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("Download failed: {e}"))?;
        if bytes.len() > 30 * 1024 * 1024 {
            return Err("That package is too large".into());
        }
        let tmp = std::env::temp_dir().join(format!("stash-ext-{}.zip", std::process::id()));
        std::fs::write(&tmp, &bytes).map_err(|e| format!("Could not stage the download: {e}"))?;
        let result = Self::install_zip(&tmp);
        let _ = std::fs::remove_file(&tmp);
        result
    }
}

fn read_extension(dir: &Path) -> Option<Extension> {
    let manifest_text = std::fs::read_to_string(dir.join("manifest.json")).ok()?;
    let manifest: Manifest = serde_json::from_str(&manifest_text).ok()?;
    if !valid_id(&manifest.id) {
        return None;
    }
    let main_js = std::fs::read_to_string(dir.join("main.js")).unwrap_or_default();
    Some(Extension {
        dir: dir.to_path_buf(),
        manifest,
        main_js,
    })
}

fn install_sample(dir: &Path) {
    let target = dir.join(SAMPLE_ID);
    if target.join("manifest.json").exists() {
        return;
    }
    let _ = std::fs::create_dir_all(&target);
    let _ = std::fs::write(target.join("manifest.json"), SAMPLE_MANIFEST);
    let _ = std::fs::write(target.join("main.js"), SAMPLE_MAIN);
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        && !id.starts_with('.')
}

fn extensions_dir() -> PathBuf {
    storage::data_dir().join("extensions")
}

// ---------------------------------------------------------------------------
// Lyrics
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct LyricsQuery {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: f64,
}

#[derive(Clone, Debug)]
pub struct ExtLyricLine {
    pub time: f64,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct ExtLyrics {
    pub provider: String,
    pub extension: String,
    pub lines: Vec<ExtLyricLine>,
    pub plain: Option<String>,
    pub settings: HashMap<String, Value>,
}

impl ExtLyrics {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.plain.is_none()
    }
}

pub fn spawn_lyrics(
    extensions: Vec<Extension>,
    settings: HashMap<String, HashMap<String, Value>>,
    query: LyricsQuery,
) -> Receiver<Result<Option<ExtLyrics>, String>> {
    let (tx, rx) = unbounded();
    std::thread::spawn(move || {
        let mut first_error: Option<String> = None;
        for ext in extensions {
            let saved = settings.get(&ext.manifest.id);
            match run_lyrics(&ext, saved, &query) {
                Ok(Some(found)) if !found.is_empty() => {
                    let _ = tx.send(Ok(Some(found)));
                    return;
                }
                Ok(_) => {}
                Err(e) => {
                    if first_error.is_none() {
                        first_error = Some(format!("{}: {e}", ext.name()));
                    }
                }
            }
        }
        let _ = tx.send(match first_error {
            Some(e) => Err(e),
            None => Ok(None),
        });
    });
    rx
}

struct Host {
    hosts: Vec<String>,
    settings: HashMap<String, Value>,
}

thread_local! {
    static HOST: RefCell<Option<Host>> = RefCell::new(None);
}

fn run_lyrics(
    ext: &Extension,
    saved: Option<&HashMap<String, Value>>,
    query: &LyricsQuery,
) -> Result<Option<ExtLyrics>, String> {
    let settings = ext.resolved_settings(saved);
    HOST.with(|cell| {
        *cell.borrow_mut() = Some(Host {
            hosts: ext.network_hosts(),
            settings: settings.clone(),
        });
    });

    let result = (|| -> Result<Option<ExtLyrics>, String> {
        let mut context = Context::default();
        // An extension that loops forever or recurses without end must not take
        // the lyrics thread with it.
        let mut limits = boa_engine::vm::RuntimeLimits::default();
        limits.set_loop_iteration_limit(2_000_000);
        limits.set_recursion_limit(256);
        limits.set_stack_size_limit(10_240);
        context.set_runtime_limits(limits);

        let host_fn = NativeFunction::from_fn_ptr(host_call);
        let host_value = host_fn.to_js_function(context.realm());
        context
            .register_global_property(js_string!("__stash_host"), host_value, Attribute::all())
            .map_err(|e| e.to_string())?;
        context
            .eval(Source::from_bytes(BOOTSTRAP))
            .map_err(|e| format!("extension bootstrap failed: {e}"))?;
        context
            .eval(Source::from_bytes(&ext.main_js))
            .map_err(|e| format!("main.js failed: {e}"))?;

        let providers = context
            .global_object()
            .get(js_string!("__stash_providers"), &mut context)
            .map_err(|e| e.to_string())?;
        let provider = providers
            .as_object()
            .ok_or_else(|| "provider table missing".to_string())?
            .get(js_string!("lyrics"), &mut context)
            .map_err(|e| e.to_string())?;
        let Some(callable) = provider.as_callable() else {
            return Ok(None);
        };

        let track = JsValue::from_json(
            &json!({
                "title": query.title,
                "artist": query.artist,
                "album": if query.album.is_empty() { Value::Null } else { Value::String(query.album.clone()) },
                "durationMs": if query.duration_ms > 0.0 { json!(query.duration_ms.round()) } else { Value::Null },
            }),
            &mut context,
        )
        .map_err(|e| e.to_string())?;
        let answer = callable
            .call(&JsValue::undefined(), &[track], &mut context)
            .map_err(|e| e.to_string())?;
        if answer.is_null() || answer.is_undefined() {
            return Ok(None);
        }
        let value = answer.to_json(&mut context).map_err(|e| e.to_string())?;
        Ok(parse_lyrics_answer(&value, ext))
    })();

    let settings_out = HOST.with(|cell| {
        cell.borrow_mut()
            .take()
            .map(|host| host.settings)
            .unwrap_or_default()
    });
    result.map(|maybe| {
        maybe.map(|mut lyrics| {
            lyrics.settings = settings_out;
            lyrics
        })
    })
}

fn parse_lyrics_answer(value: &Value, ext: &Extension) -> Option<ExtLyrics> {
    if !value.is_object() {
        return None;
    }
    let provider = value
        .get("provider")
        .and_then(Value::as_str)
        .unwrap_or(ext.name())
        .to_string();
    let mut lines = Vec::new();
    if let Some(rows) = value.get("lines").and_then(Value::as_array) {
        for row in rows.iter().take(5000) {
            let time = row
                .get("time")
                .and_then(Value::as_f64)
                .or_else(|| row.get("timeMs").and_then(Value::as_f64))
                .unwrap_or(0.0);
            let Some(text) = row.get("text").and_then(Value::as_str) else {
                continue;
            };
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            lines.push(ExtLyricLine {
                time: time / 1000.0,
                text: text.to_string(),
            });
        }
    }
    lines.sort_by(|a, b| {
        a.time
            .partial_cmp(&b.time)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let plain = value
        .get("plain")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Some(ExtLyrics {
        provider,
        extension: ext.manifest.id.clone(),
        lines,
        plain,
        settings: HashMap::new(),
    })
}

// ---------------------------------------------------------------------------
// Sandbox bridge
// ---------------------------------------------------------------------------

fn host_call(
    _this: &JsValue,
    args: &[JsValue],
    context: &mut Context,
) -> boa_engine::JsResult<JsValue> {
    let op = args
        .first()
        .and_then(|v| v.as_string())
        .map(|s| s.to_std_string_escaped())
        .unwrap_or_default();
    let payload = args
        .get(1)
        .cloned()
        .unwrap_or(JsValue::undefined())
        .to_json(context)
        .unwrap_or(Value::Null);

    let answer = HOST.with(|cell| {
        let mut slot = cell.borrow_mut();
        let Some(host) = slot.as_mut() else {
            return Value::Null;
        };
        match op.as_str() {
            "log" => {
                let message = payload
                    .as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| payload.to_string());
                eprintln!("stash extension: {message}");
                Value::Null
            }
            "settings.get" => {
                let key = payload.as_str().unwrap_or_default();
                host.settings.get(key).cloned().unwrap_or(Value::Null)
            }
            "settings.set" => {
                let key = payload
                    .get("key")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if !key.is_empty() {
                    host.settings.insert(
                        key.to_string(),
                        payload.get("value").cloned().unwrap_or(Value::Null),
                    );
                }
                Value::Bool(true)
            }
            "http.get" | "http.post" => {
                let url = payload.get("url").and_then(Value::as_str).unwrap_or("");
                if !host_allowed(&host.hosts, url) {
                    return json!({
                        "ok": false,
                        "status": 0,
                        "text": "",
                    });
                }
                let timeout = payload
                    .get("timeout")
                    .and_then(Value::as_u64)
                    .unwrap_or(8000)
                    .clamp(1000, 15_000);
                let result = if op == "http.get" {
                    extension_http_get(url, Duration::from_millis(timeout))
                } else {
                    let body = payload
                        .get("body")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    extension_http_post(url, body, Duration::from_millis(timeout))
                };
                match result {
                    Ok((status, text)) => json!({
                        "ok": (200..300).contains(&status),
                        "status": status,
                        "text": text,
                    }),
                    Err(error) => {
                        eprintln!("stash extension: {op} {url} failed: {error}");
                        json!({ "ok": false, "status": 0, "text": "" })
                    }
                }
            }
            _ => Value::Null,
        }
    });

    JsValue::from_json(&answer, context)
}

fn extension_http_get(url: &str, timeout: Duration) -> Result<(u16, String), String> {
    let response = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout(timeout)
        // No redirects: a declared host must not bounce the request somewhere else.
        .redirects(0)
        .build()
        .get(url)
        .set("User-Agent", "Stash-Extension/0.2")
        .set("Accept", "application/json, text/plain, */*")
        .call();
    flatten_response(response)
}

fn extension_http_post(url: &str, body: &str, timeout: Duration) -> Result<(u16, String), String> {
    let response = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout(timeout)
        .redirects(0)
        .build()
        .post(url)
        .set("User-Agent", "Stash-Extension/0.2")
        .set("Content-Type", "application/json")
        .send_string(body);
    flatten_response(response)
}

fn flatten_response(
    response: Result<ureq::Response, ureq::Error>,
) -> Result<(u16, String), String> {
    match response {
        Ok(response) => {
            let status = response.status();
            let text = response.into_string().map_err(|e| e.to_string())?;
            Ok((status, text))
        }
        Err(ureq::Error::Status(status, response)) => {
            let text = response.into_string().unwrap_or_default();
            Ok((status, text))
        }
        Err(e) => Err(e.to_string()),
    }
}

/// A URL is allowed when its host matches one of the declared hosts. `*.x`
/// also allows subdomains; plain `x` is exact. HTTPS only.
fn host_allowed(declared: &[String], url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .rsplit('@')
        .next()
        .unwrap_or_default();
    let host = if authority.starts_with('[') {
        authority.split(']').next().unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or_default()
    }
    .to_ascii_lowercase();
    if host.is_empty() {
        return false;
    }
    declared.iter().any(|pattern| {
        let pattern = pattern.trim().to_ascii_lowercase();
        if let Some(suffix) = pattern.strip_prefix("*.") {
            host == suffix || host.ends_with(&format!(".{suffix}"))
        } else if let Some(suffix) = pattern.strip_prefix('.') {
            host == suffix || host.ends_with(&pattern)
        } else {
            host == pattern
        }
    })
}

/// Ids the UI may switch off: installed extensions plus anything still saved.
#[allow(dead_code)]
pub fn all_ids(extensions: &Extensions, state: &PersistedState) -> HashSet<String> {
    let mut ids: HashSet<String> = extensions
        .list
        .iter()
        .map(|e| e.manifest.id.clone())
        .collect();
    ids.extend(state.extensions_disabled.iter().cloned());
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_hosts_are_exact_or_wildcard() {
        let allowed = vec!["lrclib.net".to_string(), "*.example.com".to_string()];
        assert!(host_allowed(&allowed, "https://lrclib.net/api/get?x=1"));
        assert!(host_allowed(&allowed, "https://cdn.example.com/a"));
        assert!(!host_allowed(
            &allowed,
            "https://evil.example.com.evil.net/"
        ));
        assert!(!host_allowed(&allowed, "http://lrclib.net/api"));
        assert!(!host_allowed(&allowed, "https://notlrclib.net/"));
    }

    #[test]
    fn parses_synced_extension_answer() {
        let ext = Extension {
            dir: PathBuf::new(),
            manifest: Manifest {
                id: "test".into(),
                name: "Test".into(),
                version: "1".into(),
                author: String::new(),
                description: String::new(),
                actions: Vec::new(),
                settings: Vec::new(),
            },
            main_js: String::new(),
        };
        let value = json!({
            "provider": "Sample",
            "lines": [ { "time": 1500, "text": "Hello" }, { "time": 500, "text": "Earlier" } ]
        });
        let lyrics = parse_lyrics_answer(&value, &ext).unwrap();
        assert_eq!(lyrics.lines.len(), 2);
        assert!((lyrics.lines[0].time - 0.5).abs() < 0.001);
        assert_eq!(lyrics.lines[1].text, "Hello");
    }

    fn sandbox_extension(main_js: &str, settings: Vec<Setting>) -> Extension {
        Extension {
            dir: PathBuf::new(),
            manifest: Manifest {
                id: "test.sandbox".into(),
                name: "Sandbox".into(),
                version: "1".into(),
                author: String::new(),
                description: String::new(),
                actions: vec![Action {
                    name: "lyrics.provide".into(),
                    why: String::new(),
                    hosts: Vec::new(),
                }],
                settings,
            },
            main_js: main_js.into(),
        }
    }

    fn query() -> LyricsQuery {
        LyricsQuery {
            title: "Song".into(),
            artist: "Artist".into(),
            album: "Record".into(),
            duration_ms: 61_000.0,
        }
    }

    #[test]
    fn sandbox_runs_a_lyrics_provider() {
        let ext = sandbox_extension(
            r#"
            myspoti.provide('lyrics', function (track) {
              return { provider: 'Unit test', lines: [
                { time: 0, text: track.title },
                { time: 1000, text: track.artist + ' / ' + track.album }
              ] };
            });
            "#,
            Vec::new(),
        );
        let found = run_lyrics(&ext, None, &query()).unwrap().unwrap();
        assert_eq!(found.provider, "Unit test");
        assert_eq!(found.lines.len(), 2);
        assert_eq!(found.lines[0].text, "Song");
        assert_eq!(found.lines[1].text, "Artist / Record");
    }

    #[test]
    fn sandbox_reads_declared_settings() {
        let ext = sandbox_extension(
            r#"
            myspoti.provide('lyrics', function () {
              return { provider: 'Test', plain: myspoti.settings.get('flair') };
            });
            "#,
            vec![Setting {
                key: "flair".into(),
                kind: "text".into(),
                label: "Flair".into(),
                description: String::new(),
                default: json!("shiny"),
            }],
        );
        let found = run_lyrics(&ext, None, &query()).unwrap().unwrap();
        assert_eq!(found.plain.as_deref(), Some("shiny"));
    }

    #[test]
    fn sandbox_without_a_provider_returns_nothing() {
        let ext = sandbox_extension("myspoti.log('nothing here');", Vec::new());
        assert!(run_lyrics(&ext, None, &query()).unwrap().is_none());
    }

    #[test]
    fn sandbox_refuses_urls_outside_declared_hosts() {
        let ext = sandbox_extension(
            r#"
            myspoti.provide('lyrics', function () {
              var r = myspoti.http.get('https://not-declared.example/api');
              return r.ok ? { provider: 'leak', plain: r.text } : null;
            });
            "#,
            Vec::new(),
        );
        assert!(run_lyrics(&ext, None, &query()).unwrap().is_none());
    }

    #[test]
    fn sandbox_loop_limit_stops_runaway_code() {
        let ext = sandbox_extension(
            "myspoti.provide('lyrics', function () { while (true) {} });",
            Vec::new(),
        );
        assert!(run_lyrics(&ext, None, &query()).is_err());
    }

    #[test]
    #[ignore = "calls the live lrclib.net API"]
    fn bundled_sample_finds_live_lyrics() {
        let manifest: Manifest = serde_json::from_str(SAMPLE_MANIFEST).unwrap();
        let ext = Extension {
            dir: extensions_dir().join(&manifest.id),
            manifest,
            main_js: SAMPLE_MAIN.to_string(),
        };
        assert!(ext.supports_lyrics());
        assert_eq!(ext.network_hosts(), vec!["lrclib.net".to_string()]);
        let live = LyricsQuery {
            title: "Never Gonna Give You Up".into(),
            artist: "Rick Astley".into(),
            album: "Whenever You Need Somebody".into(),
            duration_ms: 213_573.0,
        };
        let found = run_lyrics(&ext, None, &live)
            .expect("the sample should run")
            .expect("lrclib should know this song");
        assert!(!found.lines.is_empty() || found.plain.is_some());
    }
}
