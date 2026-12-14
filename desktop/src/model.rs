//! Core domain types shared by the library, player and UI.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use eframe::egui::Color32;
use serde::{Deserialize, Serialize};

/// Where a track came from. The desktop build is local-first, but the model
/// keeps the same source vocabulary as the Android app so future importers
/// (Spotify / YouTube Music libraries) drop straight in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[allow(dead_code)]
pub enum Source {
    #[default]
    Local,
    Spotify,
    YouTube,
    Qobuz,
}

#[allow(dead_code)]
impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Local => "Local",
            Source::Spotify => "Spotify",
            Source::YouTube => "YouTube",
            Source::Qobuz => "Qobuz",
        }
    }

    /// Brand dot colour used in list rows.
    pub fn color(self) -> Color32 {
        match self {
            Source::Local => Color32::from_rgb(0x8B, 0x5C, 0xF6),
            Source::Spotify => Color32::from_rgb(0x1D, 0xD7, 0x60),
            Source::YouTube => Color32::from_rgb(0xEF, 0x44, 0x44),
            Source::Qobuz => Color32::from_rgb(0x22, 0xD3, 0xEE),
        }
    }
}

/// Cover art kept compressed in memory; decoded into a GPU texture on first use.
pub struct Artwork {
    /// JPEG bytes for the down-scaled cover.
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// Cached dominant colour, used for ambient washes.
    pub tint: Color32,
}

impl Artwork {
    pub fn new(data: Vec<u8>, width: u32, height: u32, tint: Color32) -> Self {
        Self {
            data,
            width,
            height,
            tint,
        }
    }
}

/// Average the artwork down to a mid-saturation accent that still reads on a
/// near-black canvas.
pub fn dominant_color(rgba: &[u8]) -> Color32 {
    if rgba.len() < 4 {
        return Color32::from_rgb(0x6D, 0x28, 0xD9);
    }
    let mut r = 0u64;
    let mut g = 0u64;
    let mut b = 0u64;
    let mut n = 0u64;
    for px in rgba.chunks_exact(4).step_by(7) {
        let (pr, pg, pb, pa) = (px[0] as u64, px[1] as u64, px[2] as u64, px[3] as u64);
        if pa < 32 {
            continue;
        }
        r += pr * pr;
        g += pg * pg;
        b += pb * pb;
        n += 1;
    }
    if n == 0 {
        return Color32::from_rgb(0x6D, 0x28, 0xD9);
    }
    let mut r = (r / n) as f32;
    let mut g = (g / n) as f32;
    let mut b = (b / n) as f32;
    // Lift very dark art so the wash is still visible; tame blown-out white art.
    let lum = (0.2126 * r + 0.7152 * g + 0.0722 * b).sqrt();
    if lum < 28.0 {
        r = r.max(60.0);
        g = g.max(45.0);
        b = b.max(90.0);
    }
    let boost = |v: f32| v.clamp(0.0, 255.0) as u8;
    Color32::from_rgb(boost(r), boost(g), boost(b))
}

#[derive(Clone, Debug)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub track_no: Option<u32>,
    pub disc_no: Option<u32>,
    pub year: Option<u32>,
    pub duration: f64,
    /// Upper-case codec label, e.g. `FLAC`, `MP3`, `AAC`.
    pub format: String,
    pub bit_depth: Option<u8>,
    pub sample_rate: Option<u32>,
    pub art: Option<usize>,
}

impl Track {
    pub fn is_lossless(&self) -> bool {
        matches!(self.format.as_str(), "FLAC" | "ALAC" | "WAV" | "AIFF")
    }

    /// The quality chip shown next to titles: `FLAC 24/48`, `MP3 320`.
    pub fn quality_label(&self) -> Option<String> {
        if !self.is_lossless() {
            return None;
        }
        match (self.bit_depth, self.sample_rate) {
            (Some(bits), Some(rate)) => Some(format!("{} {}/{}", self.format, bits, rate / 1000)),
            _ => Some(self.format.clone()),
        }
    }

    pub fn quality_detail(&self) -> String {
        match (self.bit_depth, self.sample_rate) {
            (Some(bits), Some(rate)) => format!(
                "{} · {}-bit / {:.1} kHz",
                self.format,
                bits,
                rate as f64 / 1000.0
            ),
            _ => self.format.clone(),
        }
    }

    pub fn playable(&self, id: usize) -> Playable {
        Playable {
            track_id: Some(id),
            path: self.path.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            duration: self.duration,
            format: self.format.clone(),
            bit_depth: self.bit_depth,
            sample_rate: self.sample_rate,
            art: self.art,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Album {
    pub id: usize,
    pub title: String,
    pub artist: String,
    pub year: Option<u32>,
    pub track_ids: Vec<usize>,
    pub art: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Artist {
    pub id: usize,
    pub name: String,
    pub album_ids: Vec<usize>,
    pub track_count: usize,
    pub art: Option<usize>,
}

/// A queue entry detached from the library, so playback survives a rescan.
#[derive(Clone, Debug)]
pub struct Playable {
    pub track_id: Option<usize>,
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub format: String,
    pub bit_depth: Option<u8>,
    pub sample_rate: Option<u32>,
    pub art: Option<usize>,
}

impl Playable {
    pub fn is_lossless(&self) -> bool {
        matches!(self.format.as_str(), "FLAC" | "ALAC" | "WAV" | "AIFF")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Repeat {
    Off,
    All,
    One,
}

impl Default for Repeat {
    fn default() -> Self {
        Repeat::Off
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Playlist {
    pub id: u64,
    pub name: String,
    /// Stored as strings so the file stays portable between machines.
    pub tracks: Vec<String>,
    #[serde(default)]
    pub created: i64,
}

impl Playlist {
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            tracks: Vec::new(),
            created: now_unix(),
        }
    }
}

pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn path_key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

pub fn fmt_duration(secs: f64) -> String {
    if !secs.is_finite() || secs <= 0.0 {
        return "0:00".to_string();
    }
    let total = secs.round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

pub fn fmt_total(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    if h > 0 {
        format!("{h} hr {m} min")
    } else {
        format!("{m} min")
    }
}

/// Persistent app state (playlists, likes, folders, preferences).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistedState {
    pub version: u32,
    pub folders: Vec<PathBuf>,
    pub theme: ThemePref,
    pub volume: f32,
    pub playlists: Vec<Playlist>,
    pub liked: HashSet<String>,
    pub recent: Vec<String>,
    pub last_route: String,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            version: 1,
            folders: Vec::new(),
            theme: ThemePref::Dark,
            volume: 0.8,
            playlists: Vec::new(),
            liked: HashSet::new(),
            recent: Vec::new(),
            last_route: "home".into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePref {
    Dark,
    Light,
    Black,
}

impl ThemePref {
    pub fn label(self) -> &'static str {
        match self {
            ThemePref::Dark => "Dark",
            ThemePref::Light => "Light",
            ThemePref::Black => "Pure black",
        }
    }
}
