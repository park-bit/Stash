//! Audio playback: rodio + symphonia on a dedicated thread, with a queue,
//! shuffle, repeat and seek.

use std::io::BufReader;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crossbeam_channel::{unbounded, Sender};
use rodio::{Decoder, OutputStream, Sink, Source};

use crate::model::{Playable, Repeat};

#[derive(Clone, Default)]
pub struct AudioSnapshot {
    pub position: f64,
    pub duration: f64,
    pub playing: bool,
    pub loaded: bool,
    pub finished: bool,
    pub volume: f32,
    pub error: Option<String>,
}

enum Cmd {
    Load {
        path: PathBuf,
        duration: f64,
        autoplay: bool,
    },
    Toggle,
    Seek(f64),
    Volume(f32),
    Stop,
}

pub struct Player {
    tx: Option<Sender<Cmd>>,
    shared: Arc<Mutex<AudioSnapshot>>,
    pub queue: Vec<Playable>,
    pub order: Vec<usize>,
    pub cursor: usize,
    pub current: Option<usize>,
    pub shuffle: bool,
    pub repeat: Repeat,
}

impl Player {
    pub fn new(volume: f32) -> Self {
        let shared = Arc::new(Mutex::new(AudioSnapshot {
            volume,
            ..Default::default()
        }));
        let (tx, rx) = unbounded::<Cmd>();
        let audio_shared = shared.clone();
        std::thread::spawn(move || audio_loop(rx, audio_shared));
        Self {
            tx: Some(tx),
            shared,
            queue: Vec::new(),
            order: Vec::new(),
            cursor: 0,
            current: None,
            shuffle: false,
            repeat: Repeat::Off,
        }
    }

    pub fn snapshot(&self) -> AudioSnapshot {
        self.shared.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn track_finished(&self) -> bool {
        if let Ok(mut s) = self.shared.lock() {
            if s.finished {
                s.finished = false;
                return true;
            }
        }
        false
    }

    pub fn set_queue(&mut self, tracks: Vec<Playable>, start: usize, autoplay: bool) {
        self.queue = tracks;
        if self.queue.is_empty() {
            self.current = None;
            self.order.clear();
            self.cursor = 0;
            self.stop();
            return;
        }
        let start = start.min(self.queue.len() - 1);
        self.rebuild_order(start);
        self.play_current(autoplay);
    }

    pub fn play_current(&mut self, autoplay: bool) {
        let Some(index) = self.order.get(self.cursor).copied() else {
            return;
        };
        let Some(item) = self.queue.get(index).cloned() else {
            return;
        };
        self.current = Some(index);
        if let Some(tx) = &self.tx {
            let _ = tx.send(Cmd::Load {
                path: item.path,
                duration: item.duration,
                autoplay,
            });
        }
    }

    pub fn toggle(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Cmd::Toggle);
        }
    }

    pub fn seek(&self, secs: f64) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Cmd::Seek(secs));
        }
    }

    pub fn set_volume(&self, volume: f32) {
        let volume = volume.clamp(0.0, 1.0);
        if let Ok(mut s) = self.shared.lock() {
            s.volume = volume;
        }
        if let Some(tx) = &self.tx {
            let _ = tx.send(Cmd::Volume(volume));
        }
    }

    pub fn stop(&mut self) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Cmd::Stop);
        }
        self.current = None;
    }

    pub fn current_item(&self) -> Option<&Playable> {
        self.current.and_then(|i| self.queue.get(i))
    }

    pub fn next(&mut self, auto: bool) {
        if self.queue.is_empty() {
            return;
        }
        if auto && self.repeat == Repeat::One {
            self.play_current(true);
            return;
        }
        if self.cursor + 1 < self.order.len() {
            self.cursor += 1;
            self.play_current(auto);
        } else if self.repeat == Repeat::All {
            self.cursor = 0;
            self.play_current(auto);
        } else if auto {
            if let Some(tx) = &self.tx {
                let _ = tx.send(Cmd::Stop);
            }
            self.current = None;
        }
    }

    pub fn previous(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        let pos = self.snapshot().position;
        if pos > 3.5 {
            self.seek(0.0);
            return;
        }
        if self.cursor > 0 {
            self.cursor -= 1;
        } else if self.repeat == Repeat::All {
            self.cursor = self.order.len().saturating_sub(1);
        }
        self.play_current(true);
    }

    pub fn insert_next(&mut self, item: Playable) {
        let idx = self.queue.len();
        self.queue.push(item);
        if self.current.is_none() {
            self.order = vec![idx];
            self.cursor = 0;
            self.play_current(true);
            return;
        }
        let at = (self.cursor + 1).min(self.order.len());
        self.order.insert(at, idx);
    }

    pub fn push_back(&mut self, item: Playable) {
        let idx = self.queue.len();
        self.queue.push(item);
        self.order.push(idx);
        if self.current.is_none() {
            self.cursor = 0;
            self.play_current(true);
        }
    }

    pub fn jump_to(&mut self, queue_index: usize) {
        if let Some(order_pos) = self.order.iter().position(|&i| i == queue_index) {
            self.cursor = order_pos;
            self.play_current(true);
        }
    }

    pub fn toggle_shuffle(&mut self) {
        self.shuffle = !self.shuffle;
        let current = self.current.unwrap_or(0);
        self.rebuild_order(current);
    }

    pub fn cycle_repeat(&mut self) {
        self.repeat = match self.repeat {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        };
    }

    fn rebuild_order(&mut self, first: usize) {
        let len = self.queue.len();
        if len == 0 {
            self.order.clear();
            self.cursor = 0;
            return;
        }
        if self.shuffle {
            let mut rest: Vec<usize> = (0..len).filter(|&i| i != first).collect();
            // Deterministic-enough shuffle without pulling in `rand`.
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0x9E37_79B9);
            let mut state = seed | 1;
            for i in (1..rest.len()).rev() {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                let j = (state as usize) % (i + 1);
                rest.swap(i, j);
            }
            self.order = std::iter::once(first).chain(rest).collect();
            self.cursor = 0;
        } else {
            self.order = (0..len).collect();
            self.cursor = first.min(len - 1);
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.tx = None;
    }
}

fn audio_loop(rx: crossbeam_channel::Receiver<Cmd>, shared: Arc<Mutex<AudioSnapshot>>) {
    let (_stream, handle) = match OutputStream::try_default() {
        Ok(v) => v,
        Err(e) => {
            if let Ok(mut s) = shared.lock() {
                s.error = Some(format!("No audio output device: {e}"));
            }
            return;
        }
    };

    let mut sink: Option<Sink> = None;
    let mut loaded = false;

    loop {
        match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(cmd) => match cmd {
                Cmd::Load {
                    path,
                    duration,
                    autoplay,
                } => {
                    loaded = false;
                    sink = None;
                    let file = match std::fs::File::open(&path) {
                        Ok(f) => f,
                        Err(e) => {
                            if let Ok(mut s) = shared.lock() {
                                s.error = Some(format!("Could not open file: {e}"));
                                s.playing = false;
                                s.loaded = true;
                                s.finished = true;
                            }
                            continue;
                        }
                    };
                    let decoder = match Decoder::new(BufReader::new(file)) {
                        Ok(d) => d,
                        Err(e) => {
                            if let Ok(mut s) = shared.lock() {
                                s.error = Some(format!("Could not decode audio: {e}"));
                                s.playing = false;
                                s.loaded = true;
                                s.finished = true;
                            }
                            continue;
                        }
                    };
                    let total = {
                        let d = decoder.total_duration().map(|d| d.as_secs_f64());
                        d.filter(|d| *d > 0.0).unwrap_or(duration)
                    };
                    let new_sink = match Sink::try_new(&handle) {
                        Ok(s) => s,
                        Err(e) => {
                            if let Ok(mut s) = shared.lock() {
                                s.error = Some(format!("Audio sink failed: {e}"));
                                s.playing = false;
                            }
                            continue;
                        }
                    };
                    let vol = shared.lock().map(|s| s.volume).unwrap_or(0.8);
                    new_sink.set_volume(vol);
                    new_sink.append(decoder);
                    if !autoplay {
                        new_sink.pause();
                    }
                    if let Ok(mut s) = shared.lock() {
                        s.position = 0.0;
                        s.duration = total;
                        s.playing = autoplay;
                        s.loaded = true;
                        s.finished = false;
                        s.error = None;
                    }
                    sink = Some(new_sink);
                    loaded = true;
                }
                Cmd::Toggle => {
                    if let Some(sink) = &sink {
                        if sink.is_paused() {
                            sink.play();
                        } else {
                            sink.pause();
                        }
                    }
                }
                Cmd::Seek(pos) => {
                    if let Some(sink) = &sink {
                        let pos = pos.max(0.0);
                        if sink.try_seek(Duration::from_secs_f64(pos)).is_ok() {
                            if let Ok(mut s) = shared.lock() {
                                s.position = pos;
                                s.finished = false;
                            }
                        }
                    }
                }
                Cmd::Volume(v) => {
                    if let Some(sink) = &sink {
                        sink.set_volume(v);
                    }
                }
                Cmd::Stop => {
                    sink = None;
                    loaded = false;
                    if let Ok(mut s) = shared.lock() {
                        s.playing = false;
                        s.loaded = false;
                        s.position = 0.0;
                        s.duration = 0.0;
                        s.finished = false;
                    }
                }
            },
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
        }

        if let Some(sink) = &sink {
            let paused = sink.is_paused();
            let empty = sink.empty();
            let pos = sink.get_pos().as_secs_f64();
            if let Ok(mut s) = shared.lock() {
                s.playing = !paused && !empty;
                if pos > 0.0 {
                    s.position = pos;
                }
                if !s.playing && empty && loaded {
                    // Hold `finished` until the UI consumes it.
                    s.finished = true;
                }
            }
            if empty {
                loaded = false;
            }
        }
    }
}
