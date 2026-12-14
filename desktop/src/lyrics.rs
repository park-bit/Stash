//! Sidecar `.lrc` parsing + embedded lyrics lookup.

use std::path::Path;

use lofty::prelude::*;

#[derive(Clone, Debug, Default)]
pub struct Lyrics {
    pub lines: Vec<LyricLine>,
    pub synced: bool,
    pub fallback: Option<String>,
}

#[derive(Clone, Debug)]
pub struct LyricLine {
    pub time: f64,
    pub text: String,
}

impl Lyrics {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.fallback.is_none()
    }

    /// Index of the active line at `pos` seconds, if any.
    pub fn active_index(&self, pos: f64) -> Option<usize> {
        if !self.synced || self.lines.is_empty() {
            return None;
        }
        let mut current = None;
        for (i, line) in self.lines.iter().enumerate() {
            if line.time <= pos + 0.08 {
                current = Some(i);
            } else {
                break;
            }
        }
        current
    }
}

pub fn load_for(audio: &Path) -> Option<Lyrics> {
    if let Some(sidecar) = find_sidecar(audio) {
        if let Ok(text) = std::fs::read_to_string(&sidecar) {
            let parsed = parse_lrc(&text);
            if !parsed.is_empty() {
                return Some(parsed);
            }
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                return Some(Lyrics {
                    lines: Vec::new(),
                    synced: false,
                    fallback: Some(trimmed.to_string()),
                });
            }
        }
    }
    embedded(audio)
}

fn find_sidecar(audio: &Path) -> Option<std::path::PathBuf> {
    let direct = audio.with_extension("lrc");
    if direct.exists() {
        return Some(direct);
    }
    let dir = audio.parent()?;
    let stem = audio.file_stem()?.to_string_lossy().to_lowercase();
    std::fs::read_dir(dir).ok()?.flatten().find_map(|e| {
        let p = e.path();
        if p.extension()
            .map(|x| x.eq_ignore_ascii_case("lrc"))
            .unwrap_or(false)
            && p.file_stem()
                .map(|s| s.to_string_lossy().to_lowercase() == stem)
                .unwrap_or(false)
        {
            Some(p)
        } else {
            None
        }
    })
}

fn embedded(audio: &Path) -> Option<Lyrics> {
    let tagged = lofty::probe::Probe::open(audio).ok()?.read().ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    let raw = tag.get_string(&ItemKey::Lyrics)?;
    let parsed = parse_lrc(raw);
    if parsed.is_empty() {
        Some(Lyrics {
            lines: Vec::new(),
            synced: false,
            fallback: Some(raw.trim().to_string()),
        })
    } else {
        Some(parsed)
    }
}

/// Parses LRC, including multiple timestamps per line and `[offset:]`.
pub fn parse_lrc(text: &str) -> Lyrics {
    let mut offset = 0.0f64;
    let mut lines: Vec<LyricLine> = Vec::new();
    let mut saw_timestamp = false;

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }

        // Metadata tags.
        if let Some(rest) = line.strip_prefix('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[..end];
                if let Some(val) = tag.strip_prefix("offset:") {
                    if let Ok(ms) = val.trim().parse::<f64>() {
                        offset = ms / 1000.0;
                    }
                    continue;
                }
            }
        }

        let mut times: Vec<f64> = Vec::new();
        let mut rest = line;
        loop {
            if !rest.starts_with('[') {
                break;
            }
            let Some(end) = rest.find(']') else { break };
            let tag = &rest[1..end];
            if let Some(t) = parse_timestamp(tag) {
                times.push(t);
                saw_timestamp = true;
                rest = &rest[end + 1..];
            } else {
                // `[Verse 1]` style metadata is not a timestamp.
                break;
            }
        }

        let content = rest.trim();
        if times.is_empty() {
            if !content.is_empty() && !content.starts_with('[') {
                lines.push(LyricLine {
                    time: f64::NEG_INFINITY,
                    text: content.to_string(),
                });
            }
            continue;
        }
        if content.is_empty() {
            continue;
        }
        for t in times {
            lines.push(LyricLine {
                time: t + offset,
                text: content.to_string(),
            });
        }
    }

    if !saw_timestamp {
        // Plain lyrics: keep them as a single untimed block.
        let plain = text.trim();
        return if plain.is_empty() {
            Lyrics::default()
        } else {
            Lyrics {
                lines: Vec::new(),
                synced: false,
                fallback: Some(plain.to_string()),
            }
        };
    }

    lines.retain(|l| l.time.is_finite());
    lines.sort_by(|a, b| {
        a.time
            .partial_cmp(&b.time)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Lyrics {
        lines,
        synced: true,
        fallback: None,
    }
}

fn parse_timestamp(tag: &str) -> Option<f64> {
    let mut parts = tag.split(':');
    let minutes: f64 = parts.next()?.trim().parse().ok()?;
    let seconds: f64 = parts.next()?.trim().parse().ok()?;
    let millis = match parts.next() {
        Some(frac) => {
            let frac = frac.trim();
            let v: f64 = frac.parse().ok()?;
            if frac.len() >= 3 {
                v / 1000.0
            } else {
                v / 10f64.powi(frac.len() as i32)
            }
        }
        None => 0.0,
    };
    if parts.next().is_some() {
        return None;
    }
    Some(minutes * 60.0 + seconds + millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_lrc() {
        let l = parse_lrc("[00:12.50]Hello\n[00:15.00]World\n");
        assert!(l.synced);
        assert_eq!(l.lines.len(), 2);
        assert!((l.lines[0].time - 12.5).abs() < 0.001);
        assert_eq!(l.lines[1].text, "World");
    }

    #[test]
    fn applies_offset_and_multi_timestamp() {
        let l = parse_lrc("[offset:500]\n[00:10.00][00:20.00]again\n");
        assert_eq!(l.lines.len(), 2);
        assert!((l.lines[0].time - 10.5).abs() < 0.001);
        assert!((l.lines[1].time - 20.5).abs() < 0.001);
    }

    #[test]
    fn plain_text_falls_back() {
        let l = parse_lrc("just some words\nover lines");
        assert!(!l.synced);
        assert!(l.fallback.is_some());
    }

    #[test]
    fn active_line_lookup() {
        let l = parse_lrc("[00:01.00]a\n[00:03.00]b\n");
        assert_eq!(l.active_index(0.5), None);
        assert_eq!(l.active_index(2.0), Some(0));
        assert_eq!(l.active_index(4.0), Some(1));
    }
}
