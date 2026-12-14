//! Persisted preferences, playlists and likes.

use std::path::PathBuf;

use crate::model::PersistedState;

pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("STASH_DATA_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    let base = dirs::data_dir()
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Stash")
}

fn state_path() -> PathBuf {
    data_dir().join("state.json")
}

pub fn load() -> PersistedState {
    let path = state_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return PersistedState::default();
    };
    let text = text.trim_start_matches('\u{feff}');
    match serde_json::from_str(text) {
        Ok(state) => state,
        Err(e) => {
            eprintln!("stash: ignoring unreadable state file ({e})");
            PersistedState::default()
        }
    }
}

pub fn save(state: &PersistedState) -> std::io::Result<()> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    let path = state_path();
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(state)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(&tmp, text)?;
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    std::fs::rename(&tmp, &path)
}
