//! Spotify sign-in and library sync.
//!
//! Sign-in uses the same `sp_dc` cookie the web player keeps. The cookie mints
//! a short-lived web access token, and the token mints a client token; both are
//! sent with the Web Player's persisted GraphQL operations, written by the
//! Web Player itself. Operation hashes mirror the persisted queries bundled by
//! Myspoti / Revera (GPL-3.0) and can drift when Spotify ships a new build —
//! errors are surfaced in Settings rather than guessed around.
//!
//! Spotify audio is DRM-protected and is not streamed here. Synced tracks are a
//! library mirror: browse, search, queue and mirror them into playlists. The
//! player can optionally resolve a track through a locally installed `yt-dlp`.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

use crossbeam_channel::{unbounded, Receiver};
use eframe::egui::Color32;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::model::{Artwork, Source, Track};
use crate::storage;

const GRAPHQL_URL: &str = "https://api-partner.spotify.com/pathfinder/v2/query";
const TOKEN_URL: &str =
    "https://open.spotify.com/get_access_token?reason=transport&productType=web_player";
const CLIENT_TOKEN_URL: &str = "https://clienttoken.spotify.com/v1/clienttoken";
const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36";
/// Used when the token answer does not carry the web player's build number.
const FALLBACK_WEB_VERSION: &str = "1.2.70.171.g29a4c15e";

const HASH_FETCH_LIBRARY_TRACKS: &str =
    "087278b20b743578a6262c2b0b4bcd20d879c503cc359a2285baf083ef944240";
const HASH_LIBRARY_V3: &str = "390c78e5b951029bad359785e69b07b536a509c581cbcd0aded5e5067f187455";
const HASH_FETCH_PLAYLIST_CONTENTS: &str =
    "21ea11a6ac75a5f3e01fd365d29c18e0a4a8b7dc09f89bbb5d73910190c6acaf";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WebToken {
    pub access: String,
    pub expires_at_ms: i64,
    pub client_id: String,
    pub app_version: String,
    pub anonymous: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClientToken {
    pub token: String,
    pub expires_at_ms: i64,
    pub client_id: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub product: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RemoteTrack {
    pub uri: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration: f64,
    #[serde(default)]
    pub art_url: Option<String>,
    #[serde(default)]
    pub explicit: bool,
    #[serde(default = "default_true")]
    pub playable: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RemotePlaylist {
    pub uri: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub art_url: Option<String>,
    #[serde(default)]
    pub track_uris: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CoverRecord {
    pub file: String,
    pub width: u32,
    pub height: u32,
    pub tint: [u8; 3],
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub sp_dc: Option<String>,
    #[serde(default)]
    pub token: Option<WebToken>,
    #[serde(default)]
    pub client_token: Option<ClientToken>,
    #[serde(default)]
    pub device_id: String,
    #[serde(default)]
    pub profile: Option<Profile>,
    #[serde(default)]
    pub tracks: Vec<RemoteTrack>,
    #[serde(default)]
    pub playlists: Vec<RemotePlaylist>,
    #[serde(default)]
    pub covers: HashMap<String, CoverRecord>,
    #[serde(default)]
    pub synced_at: Option<i64>,
}

impl Store {
    pub fn signed_in(&self) -> bool {
        self.sp_dc.is_some() && self.token.as_ref().map(|t| !t.anonymous).unwrap_or(false)
    }
}

pub enum Msg {
    Progress(String),
    SignedIn(Box<Store>),
    Synced(Box<Store>),
    Error(String),
}

pub struct Spotify {
    pub store: Store,
}

impl Spotify {
    pub fn load() -> Self {
        let path = store_path();
        let store = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| {
                let text = text.trim_start_matches('\u{feff}');
                match serde_json::from_str(text) {
                    Ok(store) => Some(store),
                    Err(e) => {
                        eprintln!("stash: ignoring unreadable Spotify data ({e})");
                        None
                    }
                }
            })
            .unwrap_or_default();
        Self { store }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let dir = storage::data_dir();
        std::fs::create_dir_all(&dir)?;
        let path = store_path();
        let tmp = path.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(&self.store)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(&tmp, text)?;
        if path.exists() {
            let _ = std::fs::remove_file(&path);
        }
        std::fs::rename(&tmp, &path)
    }

    pub fn sign_out(&mut self) {
        self.store = Store {
            device_id: self.store.device_id.clone(),
            ..Default::default()
        };
        let _ = self.save();
    }

    // -----------------------------------------------------------------------
    // Tokens
    // -----------------------------------------------------------------------

    fn tokens(&mut self) -> Result<(WebToken, ClientToken), String> {
        let now = now_ms();
        let web = match &self.store.token {
            Some(t) if !t.anonymous && t.expires_at_ms - now > 60_000 => t.clone(),
            _ => {
                let cookie = self
                    .store
                    .sp_dc
                    .clone()
                    .ok_or_else(|| "Not signed in to Spotify".to_string())?;
                let token = mint_web_token(&cookie)?;
                if token.anonymous {
                    return Err("That Spotify cookie is not signed in".into());
                }
                self.store.token = Some(token.clone());
                token
            }
        };

        let client = match &self.store.client_token {
            Some(t)
                if t.expires_at_ms - now > 3_600_000
                    && (t.client_id.is_empty() || t.client_id == web.client_id) =>
            {
                t.clone()
            }
            _ => {
                if self.store.device_id.is_empty() {
                    self.store.device_id = new_device_id();
                }
                let token = mint_client_token(&web, &self.store.device_id)?;
                self.store.client_token = Some(token.clone());
                token
            }
        };
        Ok((web, client))
    }

    fn gql(&mut self, operation: &str, hash: &str, variables: Value) -> Result<Value, String> {
        let body = json!({
            "variables": variables,
            "operationName": operation,
            "extensions": { "persistedQuery": { "version": 1, "sha256Hash": hash } }
        })
        .to_string();

        let mut last = String::new();
        for attempt in 0..2 {
            let (web, client) = self.tokens()?;
            let headers = [
                ("Authorization", format!("Bearer {}", web.access)),
                ("Client-Token", client.token.clone()),
                ("App-Platform", "WebPlayer".into()),
                ("Spotify-App-Version", web.app_version.clone()),
                ("Content-Type", "application/json;charset=UTF-8".into()),
                ("Accept", "application/json".into()),
                ("Origin", "https://open.spotify.com".into()),
                ("Referer", "https://open.spotify.com/".into()),
                ("User-Agent", USER_AGENT.into()),
            ];
            let (code, text) = http_request("POST", GRAPHQL_URL, Some(&body), &headers)?;
            match code {
                200 => {
                    let value: Value = serde_json::from_str(&text)
                        .map_err(|e| format!("Spotify returned unreadable JSON: {e}"))?;
                    if let Some(errors) = value.get("errors").and_then(Value::as_array) {
                        if !errors.is_empty() {
                            let message = errors
                                .first()
                                .and_then(|e| e.get("message"))
                                .and_then(Value::as_str)
                                .unwrap_or("unknown error");
                            return Err(format!("Spotify {operation}: {message}"));
                        }
                    }
                    return Ok(value);
                }
                401 if attempt == 0 => {
                    self.store.token = None;
                    last = "Spotify session expired, refreshing".into();
                }
                401 => {
                    self.store.token = None;
                    last = "Spotify rejected the session — sign in again".into();
                }
                429 => {
                    return Err(
                        "Spotify is rate limiting this account; try again in a minute".into(),
                    )
                }
                other => {
                    return Err(format!(
                        "Spotify {operation} failed (HTTP {other}): {}",
                        snippet(&text)
                    ))
                }
            }
        }
        Err(last)
    }

    fn refresh_profile(&mut self) -> Result<Profile, String> {
        let (web, client) = self.tokens()?;
        let headers = [
            ("Authorization", format!("Bearer {}", web.access)),
            ("Client-Token", client.token),
            ("Accept", "application/json".into()),
            ("User-Agent", USER_AGENT.into()),
        ];
        let (code, text) = http_request("GET", "https://api.spotify.com/v1/me", None, &headers)?;
        if code != 200 {
            return Err(format!("Spotify profile failed (HTTP {code})"));
        }
        let value: Value =
            serde_json::from_str(&text).map_err(|e| format!("Unreadable profile: {e}"))?;
        let profile = Profile {
            name: value
                .get("display_name")
                .and_then(Value::as_str)
                .unwrap_or("Spotify account")
                .to_string(),
            id: value
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            image: value
                .get("images")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(|i| i.get("url"))
                .and_then(Value::as_str)
                .map(str::to_string),
            product: value
                .get("product")
                .and_then(Value::as_str)
                .map(str::to_string),
        };
        self.store.profile = Some(profile.clone());
        Ok(profile)
    }

    // -----------------------------------------------------------------------
    // Library sync
    // -----------------------------------------------------------------------

    pub fn sync(&mut self, progress: &mut dyn FnMut(String)) -> Result<(), String> {
        progress("Reading your Spotify profile…".into());
        let _ = self.refresh_profile();

        let mut liked: Vec<RemoteTrack> = Vec::new();
        let mut offset = 0i64;
        let limit = 50i64;
        loop {
            progress(format!("Liked Songs — {offset} read"));
            let value = self.gql(
                "fetchLibraryTracks",
                HASH_FETCH_LIBRARY_TRACKS,
                json!({ "offset": offset, "limit": limit }),
            )?;
            let page = value.pointer("/data/me/library/tracks");
            let rows = page
                .and_then(|p| p.get("items"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for row in &rows {
                let data = row.pointer("/track/data").unwrap_or(row);
                let uri_fallback = row.pointer("/track/_uri").and_then(Value::as_str);
                if let Some(track) = parse_track(data, uri_fallback) {
                    liked.push(track);
                }
            }
            let total = page
                .and_then(|p| p.get("totalCount"))
                .and_then(Value::as_i64)
                .unwrap_or(0);
            offset += rows.len() as i64;
            if rows.is_empty() || (total > 0 && offset >= total) {
                break;
            }
            if rows.len() < limit as usize && total == 0 {
                break;
            }
        }

        let mut playlists: Vec<RemotePlaylist> = Vec::new();
        let mut playlist_offset = 0i64;
        let list_limit = 50i64;
        loop {
            progress("Reading your playlists…".into());
            let value = self.gql(
                "libraryV3",
                HASH_LIBRARY_V3,
                json!({
                    "filters": ["Playlists"],
                    "order": Value::Null,
                    "textFilter": "",
                    "features": ["LIKED_SONGS", "YOUR_EPISODES_V2", "PRERELEASES", "PRERELEASES_V2", "CLIPS", "EVENTS"],
                    "limit": list_limit,
                    "offset": playlist_offset,
                    "flatten": true,
                    "expandedFolders": [],
                    "folderUri": Value::Null,
                    "includeFoldersWhenFlattening": true,
                }),
            )?;
            let page = value.pointer("/data/me/libraryV3");
            let rows = page
                .and_then(|p| p.get("items"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for row in &rows {
                if let Some(playlist) = parse_playlist_row(row) {
                    playlists.push(playlist);
                }
            }
            let total = page
                .and_then(|p| p.get("totalCount"))
                .and_then(Value::as_i64)
                .unwrap_or(0);
            playlist_offset += rows.len() as i64;
            if rows.is_empty() || (total > 0 && playlist_offset >= total) {
                break;
            }
            if rows.len() < list_limit as usize && total == 0 {
                break;
            }
        }

        // Every playlist's rows, so mirrored playlists can be played as queues.
        let mut all_tracks: Vec<RemoteTrack> = liked;
        let mut seen: HashSet<String> = all_tracks.iter().map(|t| t.uri.clone()).collect();
        for playlist in &mut playlists {
            progress(format!("Reading playlist “{}”…", playlist.name));
            let mut items = Vec::new();
            let mut offset = 0i64;
            let limit = 100i64;
            loop {
                let value = self.gql(
                    "fetchPlaylistContents",
                    HASH_FETCH_PLAYLIST_CONTENTS,
                    json!({
                        "uri": playlist.uri,
                        "offset": offset,
                        "limit": limit,
                        "includeEpisodeContentRatingsV2": true,
                    }),
                )?;
                let node = value.pointer("/data/playlistV2");
                let rows = node
                    .and_then(|n| n.get("content"))
                    .and_then(|c| c.get("items"))
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                for row in &rows {
                    let data = row
                        .pointer("/itemV2/data")
                        .or_else(|| row.pointer("/item/data"))
                        .unwrap_or(row);
                    let uri_fallback = row
                        .pointer("/itemV2/_uri")
                        .or_else(|| row.pointer("/item/_uri"))
                        .and_then(Value::as_str);
                    if let Some(track) = parse_track(data, uri_fallback) {
                        if seen.insert(track.uri.clone()) {
                            all_tracks.push(track.clone());
                        }
                        items.push(track.uri);
                    }
                }
                let total = node
                    .and_then(|n| n.pointer("/content/totalCount"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                offset += rows.len() as i64;
                if rows.is_empty() || (total > 0 && offset >= total) {
                    break;
                }
                if rows.len() < limit as usize && total == 0 {
                    break;
                }
            }
            playlist.track_uris = items;
        }

        if let Some(profile) = &self.store.profile {
            progress(format!("Syncing for {}…", profile.name));
        }
        self.store.tracks = all_tracks;
        self.store.playlists = playlists;
        self.store.synced_at = Some(now_unix());
        self.cache_covers(progress);
        self.save()
            .map_err(|e| format!("Could not save Spotify data: {e}"))?;
        Ok(())
    }

    fn cache_covers(&mut self, progress: &mut dyn FnMut(String)) {
        let mut urls: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        for track in &self.store.tracks {
            if let Some(url) = &track.art_url {
                if seen.insert(url.clone()) {
                    urls.push(url.clone());
                }
            }
        }
        for playlist in &self.store.playlists {
            if let Some(url) = &playlist.art_url {
                if seen.insert(url.clone()) {
                    urls.push(url.clone());
                }
            }
        }
        let total = urls.len().min(200);
        for (i, url) in urls.into_iter().take(200).enumerate() {
            if self.cover_file(&url).exists() && self.store.covers.contains_key(&url) {
                continue;
            }
            progress(format!("Artwork — {}/{}", i + 1, total));
            let Ok((code, bytes)) = http_bytes(&url) else {
                continue;
            };
            if code != 200 {
                continue;
            }
            let Some((jpeg, w, h, tint)) = decode_cover(&bytes) else {
                continue;
            };
            let name = format!("{:016x}.jpg", hash_str(&url));
            let dir = covers_dir();
            if std::fs::create_dir_all(&dir).is_err() {
                continue;
            }
            if std::fs::write(dir.join(&name), &jpeg).is_err() {
                continue;
            }
            self.store.covers.insert(
                url,
                CoverRecord {
                    file: name,
                    width: w,
                    height: h,
                    tint: [tint.r(), tint.g(), tint.b()],
                },
            );
        }
    }

    fn cover_file(&self, url: &str) -> PathBuf {
        let record = self.store.covers.get(url);
        match record {
            Some(record) => covers_dir().join(&record.file),
            None => covers_dir().join(format!("{:016x}.jpg", hash_str(url))),
        }
    }
}

/// The artwork records this store has on disk, ready to append to the library.
/// Sorted by URL so artwork indices are stable from one merge to the next.
pub fn load_covers(store: &Store) -> Vec<(String, Artwork)> {
    let mut urls: Vec<&String> = store.covers.keys().collect();
    urls.sort();
    let mut out = Vec::new();
    for url in urls {
        let Some(record) = store.covers.get(url) else {
            continue;
        };
        let Ok(bytes) = std::fs::read(covers_dir().join(&record.file)) else {
            continue;
        };
        out.push((
            url.clone(),
            Artwork::new(
                bytes,
                record.width,
                record.height,
                Color32::from_rgb(record.tint[0], record.tint[1], record.tint[2]),
            ),
        ));
    }
    out
}

pub fn remote_track_to_track(remote: &RemoteTrack, art: Option<usize>) -> Track {
    let album_artist = remote
        .artist
        .split(',')
        .next()
        .unwrap_or(&remote.artist)
        .trim()
        .to_string();
    Track {
        path: PathBuf::from(&remote.uri),
        title: if remote.title.trim().is_empty() {
            "Unknown track".into()
        } else {
            remote.title.clone()
        },
        artist: if remote.artist.trim().is_empty() {
            "Unknown Artist".into()
        } else {
            remote.artist.clone()
        },
        album: if remote.album.trim().is_empty() {
            "Spotify".into()
        } else {
            remote.album.clone()
        },
        album_artist,
        track_no: None,
        disc_no: None,
        year: None,
        duration: remote.duration,
        format: "SPOTIFY".into(),
        bit_depth: None,
        sample_rate: None,
        art,
        source: Source::Spotify,
        remote_uri: Some(remote.uri.clone()),
    }
}

// ---------------------------------------------------------------------------
// Background work
// ---------------------------------------------------------------------------

pub fn spawn_sign_in(cookie: String, device_id: String) -> Receiver<Msg> {
    let (tx, rx) = unbounded();
    std::thread::spawn(move || {
        let cookie = clean_cookie(&cookie);
        if cookie.is_empty() {
            let _ = tx.send(Msg::Error("Paste your Spotify `sp_dc` cookie first".into()));
            return;
        }
        let mut spotify = Spotify {
            store: Store {
                sp_dc: Some(cookie),
                device_id: if device_id.is_empty() {
                    new_device_id()
                } else {
                    device_id
                },
                ..Default::default()
            },
        };
        let token = match mint_web_token(spotify.store.sp_dc.as_deref().unwrap_or("")) {
            Ok(token) if !token.anonymous => token,
            Ok(_) => {
                let _ = tx.send(Msg::Error(
                    "That cookie belongs to a signed-out Spotify session".into(),
                ));
                return;
            }
            Err(e) => {
                let _ = tx.send(Msg::Error(format!("Spotify sign-in failed: {e}")));
                return;
            }
        };
        spotify.store.token = Some(token);
        let _ = spotify.refresh_profile();
        let _ = spotify.save();
        let _ = tx.send(Msg::SignedIn(Box::new(spotify.store.clone())));

        let mut progress = |line: String| {
            let _ = tx.send(Msg::Progress(line));
        };
        match spotify.sync(&mut progress) {
            Ok(()) => {
                let _ = tx.send(Msg::Synced(Box::new(spotify.store)));
            }
            Err(e) => {
                let _ = tx.send(Msg::Error(e));
            }
        }
    });
    rx
}

pub fn spawn_sync(store: Store) -> Receiver<Msg> {
    let (tx, rx) = unbounded();
    std::thread::spawn(move || {
        let mut spotify = Spotify { store };
        let mut progress = |line: String| {
            let _ = tx.send(Msg::Progress(line));
        };
        match spotify.sync(&mut progress) {
            Ok(()) => {
                let _ = tx.send(Msg::Synced(Box::new(spotify.store)));
            }
            Err(e) => {
                let _ = tx.send(Msg::Error(e));
            }
        }
    });
    rx
}

fn mint_web_token(cookie: &str) -> Result<WebToken, String> {
    let headers = [
        ("Cookie", format!("sp_dc={cookie}")),
        ("Accept", "application/json".into()),
        ("User-Agent", USER_AGENT.into()),
    ];
    let (code, text) = http_request("GET", TOKEN_URL, None, &headers)?;
    if code != 200 {
        return Err(format!(
            "Spotify refused the cookie (HTTP {code}). Copy a fresh `sp_dc` from open.spotify.com."
        ));
    }
    let value: Value =
        serde_json::from_str(&text).map_err(|e| format!("Unreadable token answer: {e}"))?;
    let access = value
        .get("accessToken")
        .and_then(Value::as_str)
        .ok_or_else(|| "Spotify sent no access token".to_string())?
        .to_string();
    Ok(WebToken {
        access,
        expires_at_ms: value
            .get("expirationTimestampMillis")
            .or_else(|| value.get("accessTokenExpirationTimestampMs"))
            .and_then(Value::as_i64)
            .unwrap_or_else(|| now_ms() + 3_600_000),
        client_id: value
            .get("clientId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        app_version: value
            .get("appVersion")
            .or_else(|| value.get("clientVersion"))
            .and_then(Value::as_str)
            .unwrap_or(FALLBACK_WEB_VERSION)
            .to_string(),
        anonymous: value
            .get("isAnonymous")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

fn mint_client_token(web: &WebToken, device_id: &str) -> Result<ClientToken, String> {
    let mut client_data = json!({
        "client_version": web.app_version,
        "js_sdk_data": {
            "device_brand": "unknown",
            "device_model": "unknown",
            "os": "windows",
            "os_version": "10",
            "device_id": device_id,
            "device_type": "computer"
        }
    });
    if !web.client_id.is_empty() {
        if let Some(object) = client_data.as_object_mut() {
            object.insert("client_id".into(), Value::String(web.client_id.clone()));
        }
    }
    let body = json!({ "client_data": client_data }).to_string();
    let headers = [
        ("Content-Type", "application/json;charset=UTF-8".into()),
        ("Accept", "application/json".into()),
        ("User-Agent", USER_AGENT.into()),
    ];
    let (code, text) = http_request("POST", CLIENT_TOKEN_URL, Some(&body), &headers)?;
    if code != 200 {
        return Err(format!("Spotify client token failed (HTTP {code})"));
    }
    let value: Value =
        serde_json::from_str(&text).map_err(|e| format!("Unreadable client token answer: {e}"))?;
    let granted = value
        .get("granted_token")
        .ok_or_else(|| "Spotify sent no client token".to_string())?;
    Ok(ClientToken {
        token: granted
            .get("token")
            .and_then(Value::as_str)
            .ok_or_else(|| "Spotify sent an empty client token".to_string())?
            .to_string(),
        expires_at_ms: now_ms()
            + granted
                .get("expires_after_seconds")
                .and_then(Value::as_i64)
                .unwrap_or(86_400)
                * 1000,
        client_id: web.client_id.clone(),
    })
}

// ---------------------------------------------------------------------------
// Spotify JSON → model
// ---------------------------------------------------------------------------

fn parse_track(data: &Value, uri_fallback: Option<&str>) -> Option<RemoteTrack> {
    let uri = data
        .get("uri")
        .and_then(Value::as_str)
        .or(uri_fallback)
        .filter(|u| u.starts_with("spotify:track:"))?
        .to_string();
    let title = data
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Unknown track")
        .to_string();
    let artist = artist_names(data);
    let album = data
        .pointer("/albumOfTrack/name")
        .and_then(Value::as_str)
        .unwrap_or("Spotify")
        .to_string();
    let duration = data
        .pointer("/duration/totalMilliseconds")
        .or_else(|| data.pointer("/trackDuration/totalMilliseconds"))
        .and_then(Value::as_i64)
        .unwrap_or(0) as f64
        / 1000.0;
    let art_url = pick_art(data.pointer("/albumOfTrack/coverArt/sources"))
        .or_else(|| pick_art(data.pointer("/coverArt/sources")));
    let explicit = data
        .pointer("/contentRating/label")
        .and_then(Value::as_str)
        .map(|label| label.eq_ignore_ascii_case("EXPLICIT"))
        .unwrap_or(false);
    let playable = data
        .pointer("/playability/playable")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    Some(RemoteTrack {
        uri,
        title,
        artist,
        album,
        duration,
        art_url,
        explicit,
        playable,
    })
}

fn artist_names(data: &Value) -> String {
    let mut names: Vec<String> = data
        .pointer("/artists/items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|a| {
                    a.pointer("/profile/name")
                        .or_else(|| a.get("name"))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();
    if names.is_empty() {
        let mut add = |node: Option<&Value>| {
            if let Some(items) = node.and_then(|n| n.get("items")).and_then(Value::as_array) {
                for a in items {
                    if let Some(name) = a
                        .pointer("/profile/name")
                        .or_else(|| a.get("name"))
                        .and_then(Value::as_str)
                    {
                        names.push(name.to_string());
                    }
                }
            }
        };
        add(data.get("firstArtist"));
        add(data.get("otherArtists"));
    }
    if names.is_empty() {
        "Unknown Artist".into()
    } else {
        names.join(", ")
    }
}

fn parse_playlist_row(row: &Value) -> Option<RemotePlaylist> {
    let data = row
        .pointer("/item/data")
        .or_else(|| row.pointer("/itemV2/data"))?;
    if data
        .get("__typename")
        .and_then(Value::as_str)
        .map(|t| t == "Folder")
        .unwrap_or(false)
    {
        return None;
    }
    let uri = data
        .get("uri")
        .and_then(Value::as_str)
        .or_else(|| row.get("_uri").and_then(Value::as_str))?;
    if !uri.starts_with("spotify:playlist:") {
        return None;
    }
    let name = data
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Spotify playlist")
        .to_string();
    let owner = data
        .pointer("/ownerV2/data/name")
        .or_else(|| data.pointer("/owner/name"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let description = data
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let art_url = pick_art(data.pointer("/images/items/0/sources"))
        .or_else(|| pick_art(data.pointer("/images/items/0/source")))
        .or_else(|| pick_art(data.pointer("/coverArt/sources")));
    Some(RemotePlaylist {
        uri: uri.to_string(),
        name,
        owner,
        description,
        art_url,
        track_uris: Vec::new(),
    })
}

fn pick_art(sources: Option<&Value>) -> Option<String> {
    let arr = sources?.as_array()?;
    let mut best_small: Option<(u64, String)> = None;
    let mut largest: Option<(u64, String)> = None;
    for source in arr {
        let Some(url) = source.get("url").and_then(Value::as_str) else {
            continue;
        };
        let width = source
            .get("width")
            .or_else(|| source.get("maxWidth"))
            .and_then(Value::as_u64)
            .unwrap_or(0);
        if width >= 300 && best_small.as_ref().map(|(w, _)| width < *w).unwrap_or(true) {
            best_small = Some((width, url.to_string()));
        }
        if largest.as_ref().map(|(w, _)| width > *w).unwrap_or(true) {
            largest = Some((width, url.to_string()));
        }
    }
    best_small.or(largest).map(|(_, url)| url)
}

// ---------------------------------------------------------------------------
// HTTP + small helpers
// ---------------------------------------------------------------------------

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(timeout)
        .build()
}

fn http_request(
    method: &str,
    url: &str,
    body: Option<&str>,
    headers: &[(&str, String)],
) -> Result<(u16, String), String> {
    let mut request = agent(Duration::from_secs(25)).request(method, url);
    for (key, value) in headers {
        request = request.set(key, value);
    }
    let result = match body {
        Some(body) => request.send_string(body),
        None => request.call(),
    };
    match result {
        Ok(response) => {
            let code = response.status();
            response
                .into_string()
                .map(|text| (code, text))
                .map_err(|e| e.to_string())
        }
        Err(ureq::Error::Status(code, response)) => {
            let text = response.into_string().unwrap_or_default();
            Ok((code, text))
        }
        Err(e) => Err(e.to_string()),
    }
}

fn http_bytes(url: &str) -> Result<(u16, Vec<u8>), String> {
    let result = agent(Duration::from_secs(20))
        .get(url)
        .set("User-Agent", USER_AGENT)
        .call();
    match result {
        Ok(response) => {
            let code = response.status();
            let mut bytes = Vec::new();
            response
                .into_reader()
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            Ok((code, bytes))
        }
        Err(ureq::Error::Status(code, response)) => {
            let mut bytes = Vec::new();
            let _ = response.into_reader().read_to_end(&mut bytes);
            Ok((code, bytes))
        }
        Err(e) => Err(e.to_string()),
    }
}

fn decode_cover(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32, Color32)> {
    let image = image::load_from_memory(bytes).ok()?;
    let thumb = image.thumbnail(512, 512);
    let rgba = thumb.to_rgba8();
    let (w, h) = rgba.dimensions();
    let tint = crate::model::dominant_color(rgba.as_raw());
    let mut encoded = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut encoded);
    image::DynamicImage::ImageRgb8(thumb.to_rgb8())
        .write_to(&mut cursor, image::ImageFormat::Jpeg)
        .ok()?;
    Some((encoded, w, h, tint))
}

fn clean_cookie(raw: &str) -> String {
    let raw = raw.trim();
    let value = raw.strip_prefix("sp_dc=").unwrap_or(raw);
    value
        .split(';')
        .next()
        .unwrap_or(value)
        .trim()
        .trim_matches('"')
        .to_string()
}

fn new_device_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9);
    let mut state = nanos | 1;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    format!("{:016x}{:016x}", next(), next())
}

fn hash_str(text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

fn snippet(text: &str) -> String {
    text.chars().take(240).collect()
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn now_unix() -> i64 {
    now_ms() / 1000
}

fn store_path() -> PathBuf {
    storage::data_dir().join("spotify.json")
}

fn covers_dir() -> PathBuf {
    storage::data_dir().join("spotify_covers")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookie_is_cleaned() {
        assert_eq!(clean_cookie("  sp_dc=AQtest123; path=/  "), "AQtest123");
        assert_eq!(clean_cookie("AQabc"), "AQabc");
    }

    #[test]
    fn picks_a_mid_sized_cover() {
        let sources = json!([
            { "url": "small", "width": 64 },
            { "url": "mid", "width": 300 },
            { "url": "large", "width": 640 }
        ]);
        assert_eq!(pick_art(Some(&sources)).as_deref(), Some("mid"));
    }

    #[test]
    fn maps_a_playlist_track() {
        let data = json!({
            "uri": "spotify:track:abc",
            "name": "Song",
            "artists": { "items": [
                { "profile": { "name": "Artist One" } },
                { "profile": { "name": "Artist Two" } }
            ]},
            "albumOfTrack": { "name": "Record", "coverArt": { "sources": [
                { "url": "https://i.scdn.co/image/x", "width": 300 }
            ]}},
            "duration": { "totalMilliseconds": 201000 }
        });
        let track = parse_track(&data, None).unwrap();
        assert_eq!(track.title, "Song");
        assert_eq!(track.artist, "Artist One, Artist Two");
        assert_eq!(track.album, "Record");
        assert!((track.duration - 201.0).abs() < 0.01);
        assert_eq!(track.art_url.as_deref(), Some("https://i.scdn.co/image/x"));
    }
}
