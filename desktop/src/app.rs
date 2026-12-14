//! Application shell: navigation, sidebar, docked player, menus and state.

use std::path::PathBuf;
use std::time::Instant;

use crossbeam_channel::Receiver;
use eframe::egui::{
    self, Align, Align2, Color32, Layout, Pos2, Rect, Rounding, Sense, Stroke, Vec2,
};

use crate::icons::{self, Icon};
use crate::library::{spawn_scan, Library, ScanMsg};
use crate::lyrics::{self, Lyrics};
use crate::model::{fmt_duration, path_key, Playable, Playlist, ThemePref};
use crate::player::Player;
use crate::storage;
use crate::theme::{self, body, display, display_bold, semibold, Palette, PLAYER_H, SIDEBAR_W};
use crate::ui::components::{self, CoverCache};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryTab {
    Songs,
    Liked,
    Playlists,
    Artists,
    Albums,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchTab {
    All,
    Songs,
    Albums,
    Artists,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaylistRef {
    User(u64),
    Liked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Home,
    Library,
    Search,
    Settings,
    Album(usize),
    Artist(usize),
    Playlist(PlaylistRef),
    NowPlaying,
}

impl Route {
    fn is_tab(&self) -> bool {
        matches!(
            self,
            Route::Home | Route::Library | Route::Search | Route::Settings
        )
    }
}

#[derive(Clone)]
pub struct TrackMenu {
    pub track_id: usize,
    pub pos: Pos2,
    pub playlist: Option<u64>,
}

enum MenuAction {
    Play,
    PlayNext,
    Queue,
    Like,
    AddTo(u64),
    RemoveFrom(u64),
    Album(usize),
    Artist(usize),
}

pub struct StashApp {
    pub state: crate::model::PersistedState,
    pub library: Library,
    pub player: Player,
    pub covers: CoverCache,
    pub route: Route,
    pub history: Vec<Route>,
    pub np_return: Route,
    pub library_tab: LibraryTab,
    pub search: String,
    pub search_tab: SearchTab,
    pub focus_search: bool,
    pub scan_rx: Option<Receiver<ScanMsg>>,
    pub toast: Option<(String, Instant)>,
    pub menu: Option<TrackMenu>,
    pub applied_theme: Option<ThemePref>,
    pub lyrics: Option<Lyrics>,
    pub lyrics_path: Option<PathBuf>,
    pub show_queue: bool,
    pub show_lyrics: bool,
    pub last_lyric_active: Option<usize>,
    pub daily_mix: Vec<usize>,
    pub recent_tracks: Vec<usize>,
    pub new_playlist_open: bool,
    pub new_playlist_name: String,
    pub rename: Option<(u64, String)>,
    pub confirm_delete: Option<u64>,
    pub audio_error_shown: bool,
}

impl StashApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let state = storage::load();
        let mut library = Library::default();
        library.folders = state.folders.clone();
        let player = Player::new(state.volume);
        let mut app = Self {
            state,
            library,
            player,
            covers: CoverCache::new(),
            route: Route::Home,
            history: Vec::new(),
            np_return: Route::Home,
            library_tab: LibraryTab::Songs,
            search: String::new(),
            search_tab: SearchTab::All,
            focus_search: false,
            scan_rx: None,
            toast: None,
            menu: None,
            applied_theme: None,
            lyrics: None,
            lyrics_path: None,
            show_queue: false,
            show_lyrics: true,
            last_lyric_active: None,
            daily_mix: Vec::new(),
            recent_tracks: Vec::new(),
            new_playlist_open: false,
            new_playlist_name: String::new(),
            rename: None,
            confirm_delete: None,
            audio_error_shown: false,
        };
        app.restore_route();
        if !app.library.folders.is_empty() {
            app.start_scan();
        }
        app
    }

    fn restore_route(&mut self) {
        self.route = match self.state.last_route.as_str() {
            "library" => Route::Library,
            "search" => Route::Search,
            "settings" => Route::Settings,
            _ => Route::Home,
        };
    }

    // -----------------------------------------------------------------------
    // Navigation
    // -----------------------------------------------------------------------

    pub fn go(&mut self, route: Route) {
        if self.route == Route::NowPlaying {
            self.np_return = route.clone();
            self.route = route;
            return;
        }
        if route.is_tab() {
            self.history.clear();
            self.state.last_route = match route {
                Route::Home => "home",
                Route::Library => "library",
                Route::Search => "search",
                Route::Settings => "settings",
                _ => "home",
            }
            .into();
            self.save();
        } else if route != Route::NowPlaying && route != self.route {
            self.history.push(self.route.clone());
        }
        self.route = route;
    }

    pub fn back(&mut self) {
        if self.route == Route::NowPlaying {
            let back = self.np_return.clone();
            self.route = back;
            return;
        }
        if let Some(prev) = self.history.pop() {
            self.route = prev;
        } else {
            self.route = Route::Home;
        }
    }

    pub fn open_now_playing(&mut self) {
        if self.route == Route::NowPlaying || self.player.current_item().is_none() {
            return;
        }
        self.np_return = self.route.clone();
        self.route = Route::NowPlaying;
    }

    // -----------------------------------------------------------------------
    // Library / scanning
    // -----------------------------------------------------------------------

    pub fn add_folder(&mut self) {
        let picked = rfd::FileDialog::new()
            .set_title("Choose a folder with your music")
            .pick_folder();
        if let Some(dir) = picked {
            if !self.library.folders.iter().any(|f| f == &dir) {
                self.library.folders.push(dir);
                self.start_scan();
            }
        }
    }

    pub fn remove_folder(&mut self, index: usize) {
        if index < self.library.folders.len() {
            self.library.folders.remove(index);
            self.start_scan();
        }
    }

    pub fn start_scan(&mut self) {
        self.state.folders = self.library.folders.clone();
        self.save();
        if self.library.folders.is_empty() {
            self.library.tracks.clear();
            self.library.albums.clear();
            self.library.artists.clear();
            self.library.artworks.clear();
            self.covers.clear();
            self.daily_mix.clear();
            self.recent_tracks.clear();
            return;
        }
        let (tx, rx) = crossbeam_channel::unbounded();
        self.scan_rx = Some(rx);
        self.library.scanning = true;
        self.library.scan_error = None;
        self.library.scan_found = 0;
        spawn_scan(self.library.folders.clone(), tx);
    }

    fn poll_scan(&mut self, ctx: &egui::Context) {
        let mut done = None;
        let mut failed = None;
        if let Some(rx) = &self.scan_rx {
            loop {
                match rx.try_recv() {
                    Ok(ScanMsg::Progress(n)) => self.library.scan_found = n,
                    Ok(ScanMsg::Done {
                        folders,
                        tracks,
                        artworks,
                    }) => {
                        done = Some((folders, tracks, artworks));
                        break;
                    }
                    Ok(ScanMsg::Failed(e)) => {
                        failed = Some(e);
                        break;
                    }
                    Err(crossbeam_channel::TryRecvError::Empty) => break,
                    Err(crossbeam_channel::TryRecvError::Disconnected) => {
                        failed = Some("Scan stopped unexpectedly".into());
                        break;
                    }
                }
            }
        }

        if let Some((folders, tracks, artworks)) = done {
            let count = tracks.len();
            self.library.replace(folders, tracks, artworks);
            self.scan_rx = None;
            self.covers.clear();
            self.rebuild_home();
            self.refresh_player_meta();
            self.state.folders = self.library.folders.clone();
            self.save();
            self.toast(format!("Library ready — {count} tracks"));
            ctx.request_repaint();
        } else if let Some(e) = failed {
            self.library.scanning = false;
            self.scan_rx = None;
            self.library.scan_error = Some(e.clone());
            self.toast(format!("Scan failed: {e}"));
        } else if self.library.scanning {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    fn rebuild_home(&mut self) {
        let mut recent: Vec<usize> = self
            .state
            .recent
            .iter()
            .filter_map(|p| self.library.track_by_path(std::path::Path::new(p)))
            .collect();
        for id in self.library.recently_added(30) {
            if !recent.contains(&id) {
                recent.push(id);
            }
        }
        recent.truncate(30);
        self.recent_tracks = recent;
        let mut ids: Vec<usize> = (0..self.library.tracks.len()).collect();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() / 86_400)
            .unwrap_or(1)
            | 1;
        let mut state = seed;
        for i in (1..ids.len()).rev() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let j = (state as usize) % (i + 1);
            ids.swap(i, j);
        }
        ids.truncate(40);
        self.daily_mix = ids;
    }

    fn refresh_player_meta(&mut self) {
        for item in &mut self.player.queue {
            if let Some(id) = self.library.track_by_path(&item.path) {
                let track = &self.library.tracks[id];
                item.track_id = Some(id);
                item.art = track.art;
                item.title = track.title.clone();
                item.artist = track.artist.clone();
                item.album = track.album.clone();
                item.duration = track.duration;
                item.format = track.format.clone();
                item.bit_depth = track.bit_depth;
                item.sample_rate = track.sample_rate;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Playback helpers
    // -----------------------------------------------------------------------

    pub fn play_ids(&mut self, ids: &[usize], start: usize, autoplay: bool) {
        let items: Vec<Playable> = ids
            .iter()
            .filter_map(|&i| self.library.tracks.get(i).map(|t| t.playable(i)))
            .collect();
        if items.is_empty() {
            return;
        }
        self.player.set_queue(items, start, autoplay);
        if autoplay {
            self.record_play();
        }
    }

    pub fn play_shuffled(&mut self, ids: &[usize]) {
        if ids.is_empty() {
            return;
        }
        let mut ids = ids.to_vec();
        let mut state = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x517C_C1B7)
            | 1;
        for i in (1..ids.len()).rev() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let j = (state as usize) % (i + 1);
            ids.swap(i, j);
        }
        let was_shuffle = self.player.shuffle;
        self.player.shuffle = false;
        self.play_ids(&ids, 0, true);
        self.player.shuffle = was_shuffle;
        self.toast("Shuffling your selection");
    }

    pub fn toggle_track(&mut self, track_id: usize) {
        if let Some(current) = self.player.current_item() {
            if current.track_id == Some(track_id) {
                self.player.toggle();
                return;
            }
        }
        self.play_ids(&[track_id], 0, true);
    }

    pub fn record_play(&mut self) {
        if let Some(item) = self.player.current_item() {
            let key = path_key(&item.path);
            self.state.recent.retain(|k| k != &key);
            self.state.recent.insert(0, key);
            self.state.recent.truncate(50);
            if let Some(id) = item.track_id {
                self.recent_tracks.retain(|x| *x != id);
                self.recent_tracks.insert(0, id);
                self.recent_tracks.truncate(30);
            }
            self.save();
        }
    }

    pub fn refresh_lyrics(&mut self) {
        let path = self.player.current_item().map(|p| p.path.clone());
        if path == self.lyrics_path {
            return;
        }
        self.lyrics_path = path.clone();
        self.lyrics = path.and_then(|p| lyrics::load_for(&p));
        self.last_lyric_active = None;
    }

    pub fn is_current(&self, track_id: usize) -> bool {
        self.player
            .current_item()
            .map(|t| t.track_id == Some(track_id))
            .unwrap_or(false)
    }

    pub fn current_playing(&self) -> bool {
        self.player.snapshot().playing
    }

    // -----------------------------------------------------------------------
    // Likes & playlists
    // -----------------------------------------------------------------------

    pub fn is_liked(&self, track_id: usize) -> bool {
        self.library
            .tracks
            .get(track_id)
            .map(|t| self.state.liked.contains(&path_key(&t.path)))
            .unwrap_or(false)
    }

    pub fn toggle_like(&mut self, track_id: usize) {
        let Some(track) = self.library.tracks.get(track_id) else {
            return;
        };
        let key = path_key(&track.path);
        if !self.state.liked.remove(&key) {
            self.state.liked.insert(key);
            self.toast("Added to Liked Songs");
        } else {
            self.toast("Removed from Liked Songs");
        }
        self.save();
    }

    pub fn liked_ids(&self) -> Vec<usize> {
        self.library
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| self.state.liked.contains(&path_key(&t.path)))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn create_playlist(&mut self) -> u64 {
        let id = self.state.playlists.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        let name = format!("My Playlist #{}", self.state.playlists.len() + 1);
        self.state.playlists.push(Playlist::new(id, name));
        self.save();
        id
    }

    pub fn playlist(&self, id: u64) -> Option<&Playlist> {
        self.state.playlists.iter().find(|p| p.id == id)
    }

    pub fn playlist_ids(&self, id: u64) -> Vec<usize> {
        let Some(pl) = self.playlist(id) else {
            return Vec::new();
        };
        pl.tracks
            .iter()
            .filter_map(|p| self.library.track_by_path(std::path::Path::new(p)))
            .collect()
    }

    pub fn add_to_playlist(&mut self, playlist_id: u64, track_id: usize) {
        let Some(track) = self.library.tracks.get(track_id) else {
            return;
        };
        let key = track.path.to_string_lossy().to_string();
        let mut name = String::new();
        if let Some(pl) = self
            .state
            .playlists
            .iter_mut()
            .find(|p| p.id == playlist_id)
        {
            if !pl.tracks.iter().any(|p| p.eq_ignore_ascii_case(&key)) {
                pl.tracks.push(key);
                name = pl.name.clone();
            } else {
                self.toast("Already in that playlist");
                return;
            }
        }
        if !name.is_empty() {
            self.save();
            self.toast(format!("Added to {name}"));
        }
    }

    pub fn remove_from_playlist(&mut self, playlist_id: u64, track_id: usize) {
        let Some(track) = self.library.tracks.get(track_id) else {
            return;
        };
        let key = track.path.to_string_lossy().to_string();
        if let Some(pl) = self
            .state
            .playlists
            .iter_mut()
            .find(|p| p.id == playlist_id)
        {
            pl.tracks.retain(|p| !p.eq_ignore_ascii_case(&key));
        }
        self.save();
        self.toast("Removed from playlist");
    }

    pub fn delete_playlist(&mut self, id: u64) {
        self.state.playlists.retain(|p| p.id != id);
        self.save();
        self.back();
        self.toast("Playlist deleted");
    }

    pub fn save(&mut self) {
        self.state.folders = self.library.folders.clone();
        if let Err(e) = storage::save(&self.state) {
            eprintln!("stash: failed to save state: {e}");
        }
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn open_track_menu(&mut self, track_id: usize, pos: Pos2, playlist: Option<u64>) {
        self.menu = Some(TrackMenu {
            track_id,
            pos,
            playlist,
        });
    }

    // -----------------------------------------------------------------------
    // Frame
    // -----------------------------------------------------------------------

    fn poll_playback(&mut self, ctx: &egui::Context) {
        let snap = self.player.snapshot();
        if let Some(err) = &snap.error {
            if !self.audio_error_shown {
                self.audio_error_shown = true;
                self.toast(err.clone());
            }
        } else {
            self.audio_error_shown = false;
        }
        if self.player.track_finished() {
            if snap.error.is_some() {
                self.player.repeat = crate::model::Repeat::Off;
            }
            self.player.next(true);
            self.record_play();
        }
        self.refresh_lyrics();
        if snap.playing || self.player.current_item().is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }

    fn handle_keys(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let (space, right, left, escape, ctrl_f) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::ArrowRight) && i.modifiers.command,
                i.key_pressed(egui::Key::ArrowLeft) && i.modifiers.command,
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::F) && i.modifiers.command,
            )
        });
        if ctrl_f {
            self.go(Route::Search);
            self.focus_search = true;
        }
        if escape {
            if self.menu.is_some() {
                self.menu = None;
            } else if self.route == Route::NowPlaying {
                self.back();
            } else if !self.history.is_empty() {
                self.back();
            }
        }
        if space && self.player.current_item().is_some() {
            self.player.toggle();
        }
        if right {
            self.player.next(false);
            self.record_play();
        }
        if left {
            self.player.previous();
        }
    }
}

impl eframe::App for StashApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.applied_theme != Some(self.state.theme) {
            let p = theme::palette(self.state.theme);
            theme::apply_style(ctx, &p);
            self.applied_theme = Some(self.state.theme);
        }
        let p = theme::palette(self.state.theme);

        self.poll_scan(ctx);
        self.poll_playback(ctx);
        self.handle_keys(ctx);

        if self.route == Route::NowPlaying {
            self.now_playing(ctx, &p);
        } else {
            if self.player.current_item().is_some() {
                egui::TopBottomPanel::bottom("mini-player")
                    .exact_height(PLAYER_H)
                    .frame(
                        egui::Frame::none()
                            .fill(theme::frosted(&p))
                            .stroke(Stroke::new(1.0_f32, p.border)),
                    )
                    .show(ctx, |ui| self.player_bar(ui, &p));
            }

            egui::SidePanel::left("sidebar")
                .exact_width(SIDEBAR_W)
                .resizable(false)
                .frame(
                    egui::Frame::none()
                        .fill(p.bg)
                        .inner_margin(egui::Margin::symmetric(16.0, 20.0)),
                )
                .show(ctx, |ui| self.sidebar(ui, &p));

            egui::CentralPanel::default()
                .frame(
                    egui::Frame::none()
                        .fill(p.bg)
                        .inner_margin(egui::Margin::symmetric(30.0, 22.0)),
                )
                .show(ctx, |ui| match self.route.clone() {
                    Route::Home => self.home_screen(ui, &p),
                    Route::Library => self.library_screen(ui, &p),
                    Route::Search => self.search_screen(ui, &p),
                    Route::Settings => self.settings_screen(ui, &p),
                    Route::Album(id) => self.album_screen(ui, &p, id),
                    Route::Artist(id) => self.artist_screen(ui, &p, id),
                    Route::Playlist(r) => self.playlist_screen(ui, &p, r),
                    Route::NowPlaying => {}
                });
        }

        self.render_track_menu(ctx, &p);
        self.render_toast(ctx, &p);
        self.render_playlist_prompt(ctx, &p);
    }
}

// ---------------------------------------------------------------------------
// Sidebar
// ---------------------------------------------------------------------------

impl StashApp {
    fn sidebar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let mut action: Option<Route> = None;

        ui.horizontal(|ui| {
            paint_wordmark(ui, p);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(2.0);
                if components::small_icon_button(ui, p, Icon::Plus, 16.0, false, "Add music folder")
                    .clicked()
                {
                    self.add_folder();
                }
            });
        });
        ui.add_space(22.0);

        let tabs = [
            (Icon::Home, "Home", Route::Home),
            (Icon::Library, "Library", Route::Library),
            (Icon::Search, "Search", Route::Search),
            (Icon::Settings, "Settings", Route::Settings),
        ];
        for (icon, label, route) in tabs {
            if nav_item(ui, p, icon, label, &self.route, &route) {
                action = Some(route);
            }
            ui.add_space(2.0);
        }

        ui.add_space(22.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("YOUR LIBRARY")
                    .font(semibold(10.5))
                    .color(p.text_tertiary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if components::small_icon_button(ui, p, Icon::Plus, 14.0, false, "New playlist")
                    .clicked()
                {
                    self.new_playlist_open = true;
                    self.new_playlist_name.clear();
                }
            });
        });
        ui.add_space(8.0);

        let liked = self.state.liked.len();
        if mini_row(
            ui,
            p,
            Icon::HeartFilled,
            "Liked Songs",
            Some(&format!("{liked} songs")),
            self.route == Route::Playlist(PlaylistRef::Liked),
            Color32::from_rgb(0xEF, 0x44, 0x44),
        ) {
            action = Some(Route::Playlist(PlaylistRef::Liked));
        }

        egui::ScrollArea::vertical()
            .id_salt("sidebar-playlists")
            .auto_shrink([false, false])
            .max_height((ui.available_height() - 130.0).max(100.0))
            .show(ui, |ui| {
                let playlists: Vec<(u64, String, usize)> = self
                    .state
                    .playlists
                    .iter()
                    .map(|pl| (pl.id, pl.name.clone(), pl.tracks.len()))
                    .collect();
                for (id, name, count) in playlists {
                    let selected = self.route == Route::Playlist(PlaylistRef::User(id));
                    if mini_row(
                        ui,
                        p,
                        Icon::Music,
                        &name,
                        Some(&format!("{count} songs")),
                        selected,
                        p.violet,
                    ) {
                        action = Some(Route::Playlist(PlaylistRef::User(id)));
                    }
                }
                if self.state.playlists.is_empty() {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("Playlists you make live here.")
                            .font(body(11.5))
                            .color(p.text_tertiary),
                    );
                }
            });

        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            ui.add_space(4.0);
            if !self.library.folders.is_empty() {
                let text = if self.library.scanning {
                    format!("Scanning… {} files", self.library.scan_found)
                } else {
                    format!(
                        "{} tracks · {} albums",
                        self.library.tracks.len(),
                        self.library.albums.len()
                    )
                };
                ui.label(
                    egui::RichText::new(text)
                        .font(body(11.0))
                        .color(p.text_tertiary),
                );
            } else {
                ui.label(
                    egui::RichText::new("No music folders yet")
                        .font(body(11.0))
                        .color(p.text_tertiary),
                );
            }
            ui.add_space(6.0);
            if let Some(err) = &self.library.scan_error {
                ui.label(
                    egui::RichText::new(components::ellipsize(err, SIDEBAR_W - 32.0, 11.0))
                        .font(body(11.0))
                        .color(p.red),
                );
            }
        });

        if let Some(route) = action {
            self.go(route);
        }
    }

    // -----------------------------------------------------------------------
    // Docked player
    // -----------------------------------------------------------------------

    fn player_bar(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let snap = self.player.snapshot();
        let Some(item) = self.player.current_item().cloned() else {
            return;
        };
        let duration = if snap.duration > 0.0 {
            snap.duration
        } else {
            item.duration
        };

        // Progress line (click / drag to seek).
        let (bar_rect, bar_resp) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 4.0),
            Sense::click_and_drag(),
        );
        let progress = if duration > 0.0 {
            (snap.position / duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let painter = ui.painter();
        painter.rect_filled(bar_rect, Rounding::ZERO, p.border);
        painter.rect_filled(
            Rect::from_min_size(
                bar_rect.min,
                Vec2::new(bar_rect.width() * progress, bar_rect.height()),
            ),
            Rounding::ZERO,
            p.violet,
        );
        if bar_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if let Some(pos) = bar_resp.hover_pos() {
                let dot_x = bar_rect.left() + bar_rect.width() * progress;
                painter.circle_filled(Pos2::new(dot_x, bar_rect.center().y), 5.0, p.violet_hover);
                let _ = pos;
            }
        }
        if bar_resp.clicked() || bar_resp.dragged() {
            if let Some(pos) = bar_resp.interact_pointer_pos() {
                let frac = ((pos.x - bar_rect.left()) / bar_rect.width()).clamp(0.0, 1.0);
                self.player.seek(frac as f64 * duration);
            }
        }

        ui.add_space(4.0);
        let row_h = PLAYER_H - 28.0;
        ui.horizontal(|ui| {
            let total_w = ui.available_width();
            let left_w = (total_w * 0.30).max(230.0);
            let right_w = (total_w * 0.28).max(210.0);

            ui.allocate_ui_with_layout(
                Vec2::new(left_w, row_h),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let art_size = 56.0;
                    let (art_rect, resp) =
                        ui.allocate_exact_size(Vec2::splat(art_size), Sense::click());
                    components::paint_cover(
                        ui,
                        &mut self.covers,
                        &self.library,
                        art_rect,
                        item.art,
                        &item.title,
                        8.0,
                    );
                    if resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.open_now_playing();
                    }
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let title = components::ellipsize(&item.title, left_w * 0.62, 14.0);
                        ui.label(
                            egui::RichText::new(title)
                                .font(semibold(13.5))
                                .color(p.text),
                        );
                        ui.label(
                            egui::RichText::new(components::ellipsize(
                                &item.artist,
                                left_w * 0.62,
                                12.0,
                            ))
                            .font(body(12.0))
                            .color(p.text_secondary),
                        );
                    });
                },
            );

            let center_w = total_w - left_w - right_w;
            ui.allocate_ui_with_layout(
                Vec2::new(center_w, row_h),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let controls_w = 3.0 * 44.0 + 2.0 * 40.0 + 16.0;
                    ui.add_space(((center_w - controls_w) / 2.0).max(0.0));
                    if components::small_icon_button(
                        ui,
                        p,
                        Icon::Shuffle,
                        17.0,
                        self.player.shuffle,
                        "Shuffle",
                    )
                    .clicked()
                    {
                        self.player.toggle_shuffle();
                    }
                    if components::small_icon_button(ui, p, Icon::Prev, 20.0, false, "Previous")
                        .clicked()
                    {
                        self.player.previous();
                    }
                    ui.add_space(4.0);
                    if components::play_circle(ui, p, 40.0, snap.playing).clicked() {
                        self.player.toggle();
                        if !snap.playing {
                            self.record_play();
                        }
                    }
                    ui.add_space(4.0);
                    if components::small_icon_button(ui, p, Icon::Next, 20.0, false, "Next")
                        .clicked()
                    {
                        self.player.next(false);
                        self.record_play();
                    }
                    let repeat_icon = match self.player.repeat {
                        crate::model::Repeat::One => Icon::RepeatOne,
                        _ => Icon::Repeat,
                    };
                    if components::small_icon_button(
                        ui,
                        p,
                        repeat_icon,
                        17.0,
                        self.player.repeat != crate::model::Repeat::Off,
                        "Repeat",
                    )
                    .clicked()
                    {
                        self.player.cycle_repeat();
                    }
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(fmt_duration(snap.position))
                            .font(body(11.0))
                            .color(p.text_tertiary),
                    );
                    ui.label(
                        egui::RichText::new("/")
                            .font(body(11.0))
                            .color(p.text_tertiary),
                    );
                    ui.label(
                        egui::RichText::new(fmt_duration(duration))
                            .font(body(11.0))
                            .color(p.text_tertiary),
                    );
                },
            );

            ui.allocate_ui_with_layout(
                Vec2::new(right_w, row_h),
                Layout::right_to_left(Align::Center),
                |ui| {
                    if components::small_icon_button(
                        ui,
                        p,
                        Icon::Queue,
                        17.0,
                        self.show_queue,
                        "Queue",
                    )
                    .clicked()
                    {
                        self.show_queue = !self.show_queue;
                        self.open_now_playing();
                    }
                    if components::small_icon_button(ui, p, Icon::Music, 17.0, false, "Lyrics")
                        .clicked()
                    {
                        self.show_lyrics = true;
                        self.open_now_playing();
                    }
                    ui.add_space(6.0);
                    let mut vol = self.state.volume;
                    let slider = egui::Slider::new(&mut vol, 0.0..=1.0).show_value(false);
                    if ui
                        .add_sized([86.0, 18.0], slider)
                        .on_hover_text("Volume")
                        .changed()
                    {
                        self.state.volume = vol;
                        self.player.set_volume(vol);
                        self.save();
                    }
                    icons::draw(
                        ui.painter(),
                        Rect::from_center_size(
                            Pos2::new(ui.min_rect().right() - 8.0, ui.min_rect().center().y),
                            Vec2::splat(16.0),
                        ),
                        Icon::Volume,
                        p.text_secondary,
                    );
                    ui.add_space(22.0);
                },
            );
        });
    }

    // -----------------------------------------------------------------------
    // Track menu
    // -----------------------------------------------------------------------

    fn render_track_menu(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(menu) = self.menu.clone() else {
            return;
        };
        let Some(track) = self.library.tracks.get(menu.track_id) else {
            self.menu = None;
            return;
        };
        let track_path = track.path.clone();
        let track_artist = track.artist.clone();
        let liked = self.state.liked.contains(&path_key(&track_path));
        let album_id = self
            .library
            .albums
            .iter()
            .find(|a| {
                a.track_ids.iter().any(|&t| {
                    self.library
                        .tracks
                        .get(t)
                        .map(|x| x.path == track_path)
                        .unwrap_or(false)
                })
            })
            .map(|a| a.id);
        let artist_id = self
            .library
            .artists
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(&track_artist))
            .map(|a| a.id);
        let mut actions: Vec<MenuAction> = Vec::new();
        let mut closed = false;

        let area = egui::Area::new(egui::Id::new("track-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(menu.pos)
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(p.elevated)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(egui::Margin::same(6.0))
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 8.0),
                        blur: 24.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(120),
                    })
                    .show(ui, |ui| {
                        ui.set_min_width(230.0);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        menu_item(
                            ui,
                            p,
                            "Play now",
                            Some(Icon::Play),
                            &mut actions,
                            MenuAction::Play,
                        );
                        menu_item(
                            ui,
                            p,
                            "Play next",
                            Some(Icon::Next),
                            &mut actions,
                            MenuAction::PlayNext,
                        );
                        menu_item(
                            ui,
                            p,
                            "Add to queue",
                            Some(Icon::Queue),
                            &mut actions,
                            MenuAction::Queue,
                        );
                        ui.separator();
                        menu_item(
                            ui,
                            p,
                            if liked { "Remove from Liked" } else { "Like" },
                            Some(if liked {
                                Icon::HeartFilled
                            } else {
                                Icon::Heart
                            }),
                            &mut actions,
                            MenuAction::Like,
                        );
                        ui.menu_button(
                            egui::RichText::new("Add to playlist").font(body(13.0)),
                            |ui| {
                                ui.set_min_width(190.0);
                                let playlists: Vec<(u64, String)> = self
                                    .state
                                    .playlists
                                    .iter()
                                    .map(|pl| (pl.id, pl.name.clone()))
                                    .collect();
                                for (id, name) in playlists {
                                    if ui.button(name).clicked() {
                                        actions.push(MenuAction::AddTo(id));
                                        ui.close_menu();
                                    }
                                }
                                if ui.button("+ New playlist").clicked() {
                                    let id = self.create_playlist();
                                    actions.push(MenuAction::AddTo(id));
                                    ui.close_menu();
                                }
                            },
                        );
                        ui.separator();
                        if let Some(album_id) = album_id {
                            menu_item(
                                ui,
                                p,
                                "Go to album",
                                Some(Icon::Library),
                                &mut actions,
                                MenuAction::Album(album_id),
                            );
                        }
                        if let Some(artist_id) = artist_id {
                            menu_item(
                                ui,
                                p,
                                "Go to artist",
                                Some(Icon::Music),
                                &mut actions,
                                MenuAction::Artist(artist_id),
                            );
                        }
                        if let Some(pl) = menu.playlist {
                            ui.separator();
                            menu_item(
                                ui,
                                p,
                                "Remove from this playlist",
                                Some(Icon::Close),
                                &mut actions,
                                MenuAction::RemoveFrom(pl),
                            );
                        }
                    });
            });

        if ctx.input(|i| i.pointer.any_click()) && !area.response.hovered() {
            closed = true;
        }

        for action in actions {
            closed = true;
            match action {
                MenuAction::Play => self.play_ids(&[menu.track_id], 0, true),
                MenuAction::PlayNext => {
                    if let Some(track) = self.library.tracks.get(menu.track_id) {
                        self.player.insert_next(track.playable(menu.track_id));
                        self.toast("Playing next");
                    }
                }
                MenuAction::Queue => {
                    if let Some(track) = self.library.tracks.get(menu.track_id) {
                        self.player.push_back(track.playable(menu.track_id));
                        self.toast("Added to queue");
                    }
                }
                MenuAction::Like => self.toggle_like(menu.track_id),
                MenuAction::AddTo(id) => self.add_to_playlist(id, menu.track_id),
                MenuAction::RemoveFrom(id) => self.remove_from_playlist(id, menu.track_id),
                MenuAction::Album(id) => self.go(Route::Album(id)),
                MenuAction::Artist(id) => self.go(Route::Artist(id)),
            }
        }
        if closed {
            self.menu = None;
        }
    }

    // -----------------------------------------------------------------------
    // Toast + playlist prompt
    // -----------------------------------------------------------------------

    fn render_toast(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some((msg, at)) = self.toast.clone() else {
            return;
        };
        let elapsed = at.elapsed().as_secs_f32();
        if elapsed > 3.4 {
            self.toast = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
        let alpha = ((3.4 - elapsed) / 0.4).clamp(0.0, 1.0);
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("toast"))
            .order(egui::Order::Tooltip)
            .fixed_pos(Pos2::new(
                screen.center().x,
                screen.bottom() - PLAYER_H - 36.0,
            ))
            .pivot(Align2::CENTER_CENTER)
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(theme::with_alpha(p.elevated, (245.0 * alpha) as u8))
                    .stroke(Stroke::new(
                        1.0_f32,
                        theme::with_alpha(p.border, (200.0 * alpha) as u8),
                    ))
                    .rounding(Rounding::same(20.0))
                    .inner_margin(egui::Margin::symmetric(18.0, 10.0))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(msg.as_str())
                                .font(semibold(12.5))
                                .color(theme::with_alpha(p.text, (255.0 * alpha) as u8)),
                        );
                    });
            });
    }

    fn render_playlist_prompt(&mut self, ctx: &egui::Context, p: &Palette) {
        if !self.new_playlist_open {
            return;
        }
        let mut open = true;
        egui::Window::new("New playlist")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .frame(
                egui::Frame::none()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(egui::Margin::same(20.0)),
            )
            .show(ctx, |ui| {
                ui.set_width(300.0);
                ui.label(
                    egui::RichText::new("Name your playlist")
                        .font(display(20.0))
                        .color(p.text),
                );
                ui.add_space(10.0);
                let edit = ui.add_sized(
                    [280.0, 34.0],
                    egui::TextEdit::singleline(&mut self.new_playlist_name)
                        .hint_text("Late night drive"),
                );
                if !edit.has_focus() && self.new_playlist_name.is_empty() {
                    edit.request_focus();
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if components::pill_button(ui, p, "Create", None, true, 34.0).clicked() {
                        let name = if self.new_playlist_name.trim().is_empty() {
                            "New playlist".to_string()
                        } else {
                            self.new_playlist_name.trim().to_string()
                        };
                        let id = self.create_playlist();
                        if let Some(pl) = self.state.playlists.iter_mut().find(|x| x.id == id) {
                            pl.name = name;
                        }
                        self.save();
                        self.new_playlist_open = false;
                        self.go(Route::Playlist(PlaylistRef::User(id)));
                    }
                    if components::pill_button(ui, p, "Cancel", None, false, 34.0).clicked() {
                        self.new_playlist_open = false;
                    }
                });
            });
        if !open {
            self.new_playlist_open = false;
        }
    }
}

// ---------------------------------------------------------------------------
// Free functions for sidebar widgets
// ---------------------------------------------------------------------------

fn paint_wordmark(ui: &mut egui::Ui, p: &Palette) {
    let font = display_bold(27.0);
    let text = "STASH";
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font.clone(), p.text);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(galley.size().x + 20.0, 34.0), Sense::hover());
    let mut x = rect.left();
    let spacing = 1.0;
    let count = text.chars().count().max(1) as f32;
    for (i, ch) in text.chars().enumerate() {
        let g = ui
            .painter()
            .layout_no_wrap(ch.to_string(), font.clone(), p.text);
        let t = i as f32 / (count - 1.0).max(1.0);
        let color = lerp_color(p.violet, p.text, t * 0.75);
        ui.painter().galley(
            Pos2::new(x, rect.center().y - g.size().y / 2.0),
            g.clone(),
            color,
        );
        x += g.size().x + spacing;
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

fn nav_item(
    ui: &mut egui::Ui,
    p: &Palette,
    icon: Icon,
    label: &str,
    current: &Route,
    target: &Route,
) -> bool {
    let active = tab_of(current) == tab_of(target) && target.is_tab();
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if active {
            painter.rect_filled(rect, Rounding::same(9.0), p.violet_soft);
            painter.rect_filled(
                Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
                Rounding::same(2.0),
                p.violet,
            );
        } else if resp.hovered() {
            painter.rect_filled(rect, Rounding::same(9.0), p.surface);
        }
        icons::draw(
            painter,
            Rect::from_center_size(
                Pos2::new(rect.left() + 24.0, rect.center().y),
                Vec2::splat(17.0),
            ),
            icon,
            if active { p.violet } else { p.text_secondary },
        );
        painter.text(
            Pos2::new(rect.left() + 46.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            if active { semibold(13.0) } else { body(13.0) },
            if active { p.text } else { p.text_secondary },
        );
    }
    resp.clicked()
}

fn tab_of(route: &Route) -> &Route {
    route
}

fn mini_row(
    ui: &mut egui::Ui,
    p: &Palette,
    icon: Icon,
    label: &str,
    sub: Option<&str>,
    active: bool,
    icon_color: Color32,
) -> bool {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if active {
            painter.rect_filled(rect, Rounding::same(9.0), p.violet_soft);
        } else if resp.hovered() {
            painter.rect_filled(rect, Rounding::same(9.0), p.surface);
        }
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(rect.left() + 4.0, rect.center().y - 14.0),
                Vec2::splat(28.0),
            ),
            Rounding::same(6.0),
            theme::with_alpha(icon_color, if p.is_light { 26 } else { 38 }),
        );
        icons::draw(
            painter,
            Rect::from_center_size(
                Pos2::new(rect.left() + 18.0, rect.center().y),
                Vec2::splat(14.0),
            ),
            icon,
            icon_color,
        );
        painter.text(
            Pos2::new(rect.left() + 42.0, rect.center().y - 7.0),
            Align2::LEFT_CENTER,
            components::ellipsize(label, SIDEBAR_W - 80.0, 12.5),
            semibold(12.5),
            if active { p.text } else { p.text_secondary },
        );
        if let Some(sub) = sub {
            painter.text(
                Pos2::new(rect.left() + 42.0, rect.center().y + 8.0),
                Align2::LEFT_CENTER,
                components::ellipsize(sub, SIDEBAR_W - 80.0, 10.5),
                body(10.5),
                p.text_tertiary,
            );
        }
    }
    resp.clicked()
}

fn menu_item(
    ui: &mut egui::Ui,
    p: &Palette,
    label: &str,
    icon: Option<Icon>,
    actions: &mut Vec<MenuAction>,
    action: MenuAction,
) {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if resp.hovered() {
            painter.rect_filled(rect, Rounding::same(6.0), p.hover);
        }
        let mut x = rect.left() + 10.0;
        if let Some(icon) = icon {
            icons::draw(
                painter,
                Rect::from_center_size(Pos2::new(x + 8.0, rect.center().y), Vec2::splat(14.0)),
                icon,
                p.text_secondary,
            );
            x += 26.0;
        }
        painter.text(
            Pos2::new(x, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            body(13.0),
            p.text,
        );
    }
    if resp.clicked() {
        actions.push(action);
    }
}
