//! Music library scanning, grouping and metadata extraction.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Instant;

use crossbeam_channel::Sender;
use eframe::egui::Color32;
use lofty::prelude::*;
use walkdir::WalkDir;

use crate::model::{Album, Artist, Artwork, Track};

pub const AUDIO_EXTS: &[&str] = &[
    "mp3", "flac", "m4a", "mp4", "aac", "ogg", "oga", "wav", "aiff", "aif",
];

#[derive(Default)]
pub struct Library {
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
    pub artworks: Vec<Artwork>,
    pub folders: Vec<PathBuf>,
    pub scanning: bool,
    pub scan_found: usize,
    pub scan_error: Option<String>,
    pub scanned_at: Option<Instant>,
}

pub enum ScanMsg {
    Progress(usize),
    Done {
        folders: Vec<PathBuf>,
        tracks: Vec<Track>,
        artworks: Vec<Artwork>,
    },
    #[allow(dead_code)]
    Failed(String),
}

impl Library {
    pub fn replace(&mut self, folders: Vec<PathBuf>, tracks: Vec<Track>, artworks: Vec<Artwork>) {
        self.folders = folders;
        self.artworks = artworks;
        self.tracks = tracks;
        self.index();
        self.scanning = false;
        self.scan_error = None;
        self.scanned_at = Some(Instant::now());
    }

    pub fn index(&mut self) {
        self.tracks.sort_by(|a, b| {
            a.album
                .to_lowercase()
                .cmp(&b.album.to_lowercase())
                .then(a.disc_no.cmp(&b.disc_no))
                .then(a.track_no.cmp(&b.track_no))
                .then(a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });

        // Albums are keyed by (album, album artist) so compilations don't merge
        // into every participating artist's discography.
        let mut grouped: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
        for (i, t) in self.tracks.iter().enumerate() {
            let artist = if t.album_artist.is_empty() {
                t.artist.clone()
            } else {
                t.album_artist.clone()
            };
            grouped
                .entry((t.album.to_lowercase(), artist.to_lowercase()))
                .or_default()
                .push(i);
        }

        self.albums.clear();
        for ((_, _), ids) in grouped {
            let first = &self.tracks[ids[0]];
            let art = ids.iter().find_map(|&i| self.tracks[i].art);
            let album = Album {
                id: self.albums.len(),
                title: if first.album.is_empty() {
                    "Unknown Album".into()
                } else {
                    first.album.clone()
                },
                artist: if first.album_artist.is_empty() {
                    first.artist.clone()
                } else {
                    first.album_artist.clone()
                },
                year: first.year,
                track_ids: ids,
                art,
            };
            self.albums.push(album);
        }

        let mut by_artist: BTreeMap<String, (String, Vec<usize>, usize, Option<usize>)> =
            BTreeMap::new();
        for album in &self.albums {
            let key = album.artist.to_lowercase();
            if key.is_empty() {
                continue;
            }
            let entry = by_artist
                .entry(key)
                .or_insert_with(|| (album.artist.clone(), Vec::new(), 0, album.art));
            entry.1.push(album.id);
            entry.2 += album.track_ids.len();
            if entry.3.is_none() {
                entry.3 = album.art;
            }
        }

        self.artists.clear();
        for (_, (name, album_ids, track_count, art)) in by_artist {
            let mut album_ids = album_ids;
            album_ids.sort_by(|a, b| {
                let ay = self.albums[*a].year.unwrap_or(9999);
                let by = self.albums[*b].year.unwrap_or(9999);
                ay.cmp(&by)
                    .then(self.albums[*a].title.cmp(&self.albums[*b].title))
            });
            self.artists.push(Artist {
                id: self.artists.len(),
                name,
                album_ids,
                track_count,
                art,
            });
        }

        self.albums
            .sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        // Re-id after sorting so album ids stay index-aligned.
        for (i, a) in self.albums.iter_mut().enumerate() {
            a.id = i;
        }
        for artist in &mut self.artists {
            artist.album_ids.sort_unstable();
            artist.album_ids.dedup();
        }
    }

    pub fn album_of_track(&self, track_id: usize) -> Option<usize> {
        self.albums
            .iter()
            .find(|a| a.track_ids.contains(&track_id))
            .map(|a| a.id)
    }

    pub fn track_by_path(&self, path: &Path) -> Option<usize> {
        let key = crate::model::path_key(path);
        self.tracks
            .iter()
            .position(|t| crate::model::path_key(&t.path) == key)
    }

    pub fn album_duration(&self, album: &Album) -> f64 {
        album
            .track_ids
            .iter()
            .filter_map(|&i| self.tracks.get(i))
            .map(|t| t.duration)
            .sum()
    }

    pub fn artist_tracks(&self, artist: &Artist) -> Vec<usize> {
        let album_ids: HashSet<usize> = artist.album_ids.iter().copied().collect();
        self.albums
            .iter()
            .filter(|a| album_ids.contains(&a.id))
            .flat_map(|a| a.track_ids.iter().copied())
            .collect()
    }

    pub fn recently_added(&self, limit: usize) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..self.tracks.len()).collect();
        idx.sort_by_key(|&i| {
            std::cmp::Reverse(
                std::fs::metadata(&self.tracks[i].path)
                    .and_then(|m| m.modified())
                    .ok(),
            )
        });
        idx.truncate(limit);
        idx
    }
}

/// Kicks off a background scan. Returns immediately; progress arrives on `tx`.
pub fn spawn_scan(folders: Vec<PathBuf>, tx: Sender<ScanMsg>) {
    std::thread::spawn(move || {
        let started = Instant::now();
        let mut paths: Vec<PathBuf> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        for folder in &folders {
            for entry in WalkDir::new(folder)
                .follow_links(true)
                .into_iter()
                .filter_entry(|e| !is_hidden(e.path()))
                .flatten()
            {
                if !entry.file_type().is_file() {
                    continue;
                }
                let path = entry.path();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if !AUDIO_EXTS.contains(&ext.as_str()) {
                    continue;
                }
                if seen.insert(crate::model::path_key(path)) {
                    paths.push(path.to_path_buf());
                }
                if paths.len() % 25 == 0 {
                    let _ = tx.send(ScanMsg::Progress(paths.len()));
                }
            }
        }

        let total = paths.len();
        let mut tracks = Vec::with_capacity(total);
        let mut artworks: Vec<Artwork> = Vec::new();
        let mut art_hash: HashMap<u64, usize> = HashMap::new();
        let mut folder_art: HashMap<PathBuf, Option<usize>> = HashMap::new();

        for (i, path) in paths.iter().enumerate() {
            let (mut track, art_bytes) = read_track(path);
            if let Some(bytes) = art_bytes {
                if let Some((encoded, w, h, tint)) = decode_art(&bytes) {
                    track.art = Some(register_art(
                        &mut artworks,
                        &mut art_hash,
                        encoded,
                        w,
                        h,
                        tint,
                    ));
                }
            }
            if track.art.is_none() {
                let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                let cached = folder_art.get(&dir).copied();
                let idx = match cached {
                    Some(existing) => existing,
                    None => {
                        let idx = folder_cover(path).and_then(|bytes| decode_art(&bytes)).map(
                            |(encoded, w, h, tint)| {
                                register_art(&mut artworks, &mut art_hash, encoded, w, h, tint)
                            },
                        );
                        folder_art.insert(dir, idx);
                        idx
                    }
                };
                track.art = idx;
            }
            tracks.push(track);
            if i % 10 == 0 || i + 1 == total {
                let _ = tx.send(ScanMsg::Progress(i + 1));
            }
        }

        if total == 0 {
            let _ = tx.send(ScanMsg::Done {
                folders,
                tracks,
                artworks,
            });
            return;
        }
        let _ = started;
        let _ = tx.send(ScanMsg::Done {
            folders,
            tracks,
            artworks,
        });
    });
}

fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.starts_with('.'))
        .unwrap_or(false)
}

fn read_track(path: &Path) -> (Track, Option<Vec<u8>>) {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_uppercase();

    let mut track = Track {
        path: path.to_path_buf(),
        title: file_title(path),
        artist: "Unknown Artist".into(),
        album: path
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Unknown Album".into()),
        album_artist: String::new(),
        track_no: None,
        disc_no: None,
        year: None,
        duration: 0.0,
        format: ext,
        bit_depth: None,
        sample_rate: None,
        art: None,
        source: crate::model::Source::Local,
        remote_uri: None,
    };

    let mut art_bytes = None;
    if let Ok(tagged) = lofty::probe::Probe::open(path).and_then(|p| p.read()) {
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(t) = tag.title() {
                if !t.trim().is_empty() {
                    track.title = t.trim().to_string();
                }
            }
            if let Some(a) = tag.artist() {
                if !a.trim().is_empty() {
                    track.artist = a.trim().to_string();
                }
            }
            if let Some(al) = tag.album() {
                if !al.trim().is_empty() {
                    track.album = al.trim().to_string();
                }
            }
            if let Some(aa) = tag.get_string(&ItemKey::AlbumArtist) {
                track.album_artist = aa.trim().to_string();
            }
            track.track_no = tag.track();
            track.disc_no = tag.disk();
            track.year = tag.year();
            art_bytes = tag.pictures().first().map(|p| p.data().to_vec());
        }
        let props = tagged.properties();
        track.duration = props.duration().as_secs_f64();
        track.bit_depth = props.bit_depth();
        track.sample_rate = props.sample_rate();
    }

    // ALAC vs AAC share the .m4a container; bit depth is only present for ALAC.
    if track.format == "M4A" || track.format == "MP4" {
        track.format = if track.bit_depth.is_some() {
            "ALAC".into()
        } else {
            "AAC".into()
        };
    }

    if track.artist == "Unknown Artist" {
        if let Some(parent) = path.parent().and_then(|p| p.parent()) {
            if let Some(name) = parent.file_name() {
                let name = name.to_string_lossy().to_string();
                if !name.is_empty() && name != "/" {
                    track.artist = name;
                }
            }
        }
    }

    (track, art_bytes)
}

fn file_title(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Unknown".into());
    let mut s = stem.trim().to_string();
    // Strip a leading track number: "01 - Title", "01. Title", "01 Title".
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    if !digits.is_empty() {
        let rest = s[digits.len()..].trim_start();
        if let Some(r) = rest
            .strip_prefix('-')
            .or_else(|| rest.strip_prefix('.'))
            .or_else(|| rest.strip_prefix('_'))
        {
            let r = r.trim();
            if !r.is_empty() {
                s = r.to_string();
            }
        }
    }
    s
}

fn folder_cover(audio: &Path) -> Option<Vec<u8>> {
    let dir = audio.parent()?;
    for name in [
        "cover.jpg",
        "cover.jpeg",
        "cover.png",
        "folder.jpg",
        "folder.png",
        "front.jpg",
        "front.png",
        "album.jpg",
        "album.png",
    ] {
        let candidate = dir.join(name);
        if candidate.exists() {
            if let Ok(bytes) = std::fs::read(&candidate) {
                return Some(bytes);
            }
        }
    }
    None
}

fn decode_art(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32, Color32)> {
    let img = image::load_from_memory(bytes).ok()?;
    let thumb = img.thumbnail(512, 512);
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

fn register_art(
    artworks: &mut Vec<Artwork>,
    art_hash: &mut HashMap<u64, usize>,
    encoded: Vec<u8>,
    w: u32,
    h: u32,
    tint: Color32,
) -> usize {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    encoded.hash(&mut hasher);
    let hash = hasher.finish();
    *art_hash.entry(hash).or_insert_with(|| {
        artworks.push(Artwork::new(encoded, w, h, tint));
        artworks.len() - 1
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_track_numbers_from_filenames() {
        assert_eq!(file_title(Path::new("C:/m/01 - Song.flac")), "Song");
        assert_eq!(file_title(Path::new("C:/m/02. Other.mp3")), "Other");
        assert_eq!(file_title(Path::new("C:/m/No Number.flac")), "No Number");
    }
}
