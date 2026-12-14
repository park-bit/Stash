//! Home — the discovery surface, built from your own library.

use eframe::egui::{
    self, Align, Align2, Color32, Layout, Pos2, Rect, Rounding, Sense, Stroke, Vec2,
};

use crate::app::{LibraryTab, Route, StashApp};
use crate::icons::{self, Icon};
use crate::theme::{body, display, display_bold, semibold, with_alpha, Palette};

use super::components::{self, RowStyle};

impl StashApp {
    pub fn home_screen(&mut self, ui: &mut egui::Ui, p: &Palette) {
        if self.library.folders.is_empty() && self.library.tracks.is_empty() {
            self.home_header(ui, p);
            ui.add_space(10.0);
            if components::empty_state(
                ui,
                p,
                Icon::Folder,
                "Bring your music",
                "Point Stash at a folder of MP3, FLAC, M4A or WAV files, or sign in to Spotify in Settings. Everything stays on this PC.",
                Some("Add music folder"),
            ) {
                self.add_folder();
            }
            ui.add_space(30.0);
            self.home_pitch(ui, p);
            return;
        }

        self.home_header(ui, p);
        if self.library.scanning && self.library.tracks.is_empty() {
            ui.add_space(8.0);
            components::empty_state(
                ui,
                p,
                Icon::Music,
                "Scanning your library",
                &format!(
                    "Reading tags and artwork… {} files found so far.",
                    self.library.scan_found
                ),
                None,
            );
            return;
        }
        ui.add_space(18.0);

        egui::ScrollArea::vertical()
            .id_salt("home-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(16.0, 16.0);
                self.home_hero(ui, p);
                ui.add_space(14.0);

                // Recently added albums.
                let mut album_ids: Vec<usize> = Vec::new();
                let mut seen = std::collections::HashSet::new();
                for &tid in &self.recent_tracks {
                    if let Some(aid) = self.library.album_of_track(tid) {
                        if seen.insert(aid) {
                            album_ids.push(aid);
                        }
                    }
                    if album_ids.len() >= 10 {
                        break;
                    }
                }
                if !album_ids.is_empty() {
                    self.album_rail(
                        ui,
                        p,
                        "Recently added",
                        album_ids,
                        Some(LibraryTab::Albums),
                        "home-recent",
                    );
                }

                self.playlist_rail(ui, p, "Your playlists", 10);
                self.artist_rail(ui, p, "Artists in your library", 12);
                self.album_rail(
                    ui,
                    p,
                    "Albums in your library",
                    self.library.albums.iter().map(|a| a.id).take(14).collect(),
                    Some(LibraryTab::Albums),
                    "home-albums",
                );

                if !self.recent_tracks.is_empty() {
                    ui.add_space(6.0);
                    let see_all =
                        components::section_header(ui, p, "Jump back in", Some("See all"));
                    if see_all {
                        self.library_tab = LibraryTab::Songs;
                        self.go(Route::Library);
                    }
                    let ids: Vec<usize> = self.recent_tracks.iter().copied().take(7).collect();
                    self.track_list(ui, p, &ids, "home-recent-tracks", true);
                }
                ui.add_space(24.0);
            });
    }

    fn home_header(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("Home")
                        .font(display_bold(38.0))
                        .color(p.text),
                );
                ui.label(
                    egui::RichText::new("Your library, on your desktop")
                        .font(body(12.5))
                        .color(p.text_tertiary),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if components::pill_button(ui, p, "Add folder", Some(Icon::Plus), false, 34.0)
                    .clicked()
                {
                    self.add_folder();
                }
                if components::small_icon_button(ui, p, Icon::Repeat, 16.0, false, "Rescan library")
                    .clicked()
                {
                    self.start_scan();
                }
                if self.library.scanning {
                    status_badge(
                        ui,
                        p,
                        &format!("Scanning · {} files", self.library.scan_found),
                        p.cyan,
                    );
                } else {
                    if self.spotify.store.signed_in() {
                        status_badge(ui, p, "Spotify", crate::model::Source::Spotify.color());
                    }
                    status_badge(
                        ui,
                        p,
                        &format!(
                            "{} tracks · {} albums",
                            self.library.tracks.len(),
                            self.library.albums.len()
                        ),
                        p.cyan,
                    );
                }
            });
        });
    }

    fn home_hero(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let tracks = self.daily_mix.clone();
        if tracks.is_empty() {
            return;
        }
        let width = ui.available_width();
        let height = 238.0;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
        let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if !ui.is_rect_visible(rect) {
            return;
        }

        let tint = tracks
            .iter()
            .find_map(|&i| {
                let t = self.library.tracks.get(i)?;
                let art = self.library.artworks.get(t.art?)?;
                Some(art.tint)
            })
            .unwrap_or(p.violet);

        let painter = ui.painter();
        painter.rect_filled(rect, Rounding::same(20.0), p.surface);
        components::gradient(
            painter,
            rect.shrink(1.0),
            with_alpha(tint, if p.is_light { 34 } else { 74 }),
            p.surface,
        );
        components::round_mask(painter, rect, 20.0, p.bg);
        painter.rect_stroke(rect, Rounding::same(20.0), Stroke::new(1.0_f32, p.border));

        // Artwork collage.
        let art_size = 170.0;
        let art_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 28.0, rect.center().y - art_size / 2.0),
            Vec2::splat(art_size),
        );
        let arts: Vec<Option<usize>> = tracks
            .iter()
            .take(4)
            .map(|&i| self.library.tracks.get(i).and_then(|t| t.art))
            .collect();
        components::paint_collage(
            ui,
            &mut self.covers,
            &self.library,
            art_rect,
            &arts,
            "Daily Discover",
            12.0,
        );

        let text_x = art_rect.right() + 30.0;
        painter.text(
            Pos2::new(text_x, art_rect.top() + 10.0),
            Align2::LEFT_TOP,
            "UPDATED DAILY",
            semibold(10.5),
            p.cyan,
        );
        painter.text(
            Pos2::new(text_x, art_rect.top() + 34.0),
            Align2::LEFT_TOP,
            "Daily",
            display_bold(38.0),
            p.text,
        );
        painter.text(
            Pos2::new(text_x, art_rect.top() + 78.0),
            Align2::LEFT_TOP,
            "Discover",
            display_bold(38.0),
            p.text,
        );
        painter.text(
            Pos2::new(text_x, art_rect.top() + 126.0),
            Align2::LEFT_TOP,
            format!("{} tracks from your library", tracks.len()),
            body(13.0),
            p.text_secondary,
        );

        // Play affordance.
        let center = Pos2::new(rect.right() - 84.0, rect.center().y);
        let hover =
            ui.ctx()
                .animate_bool_with_time(ui.id().with("hero-play"), response.hovered(), 0.15);
        let radius = 33.0 + hover * 3.0;
        painter.circle_filled(
            center,
            radius,
            if response.hovered() {
                p.violet_hover
            } else {
                p.violet
            },
        );
        icons::draw(
            painter,
            Rect::from_center_size(center, Vec2::splat(26.0)),
            Icon::Play,
            p.on_violet,
        );
        painter.text(
            Pos2::new(center.x, center.y + 48.0),
            Align2::CENTER_CENTER,
            "PLAY",
            semibold(10.0),
            p.text_secondary,
        );

        if response.clicked() {
            self.play_ids(&tracks, 0, true);
        }
    }

    fn album_rail(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        title: &str,
        ids: Vec<usize>,
        see_all: Option<LibraryTab>,
        salt: &'static str,
    ) {
        if ids.is_empty() {
            return;
        }
        let mut go_all = false;
        if let Some(tab) = see_all {
            if components::section_header(ui, p, title, Some("See all")) {
                self.library_tab = tab;
                go_all = true;
            }
        } else {
            components::section_header(ui, p, title, None);
        }
        let mut clicked: Option<usize> = None;
        egui::ScrollArea::horizontal()
            .id_salt(salt)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    for id in &ids {
                        let Some(album) = self.library.albums.get(*id).cloned() else {
                            continue;
                        };
                        let playing = self
                            .player
                            .current_item()
                            .map(|t| {
                                t.track_id
                                    .map(|tid| album.track_ids.contains(&tid))
                                    .unwrap_or(false)
                            })
                            .unwrap_or(false);
                        if components::album_card(
                            ui,
                            p,
                            &mut self.covers,
                            &self.library,
                            &album,
                            164.0,
                            playing,
                        )
                        .clicked()
                        {
                            clicked = Some(*id);
                        }
                    }
                });
            });
        if go_all {
            self.go(Route::Library);
        }
        if let Some(id) = clicked {
            self.go(Route::Album(id));
        }
        ui.add_space(6.0);
    }

    fn playlist_rail(&mut self, ui: &mut egui::Ui, p: &Palette, title: &str, limit: usize) {
        #[derive(Clone)]
        enum Pl {
            Liked,
            User(u64, String),
        }
        let mut entries: Vec<Pl> = Vec::new();
        if !self.state.liked.is_empty() {
            entries.push(Pl::Liked);
        }
        for pl in self.state.playlists.iter().take(limit) {
            entries.push(Pl::User(pl.id, pl.name.clone()));
        }
        if entries.is_empty() {
            return;
        }
        components::section_header(ui, p, title, None);
        let mut clicked: Option<Pl> = None;
        egui::ScrollArea::horizontal()
            .id_salt("home-playlists")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    for entry in &entries {
                        let (name, ids): (String, Vec<usize>) = match entry {
                            Pl::Liked => ("Liked Songs".to_string(), self.liked_ids()),
                            Pl::User(id, name) => (name.clone(), self.playlist_ids(*id)),
                        };
                        if components::playlist_card(
                            ui,
                            p,
                            &mut self.covers,
                            &self.library,
                            &name,
                            &ids,
                            164.0,
                        )
                        .clicked()
                        {
                            clicked = Some(entry.clone());
                        }
                    }
                });
            });
        if let Some(entry) = clicked {
            match entry {
                Pl::Liked => self.go(Route::Playlist(crate::app::PlaylistRef::Liked)),
                Pl::User(id, _) => self.go(Route::Playlist(crate::app::PlaylistRef::User(id))),
            }
        }
        ui.add_space(6.0);
    }

    fn artist_rail(&mut self, ui: &mut egui::Ui, p: &Palette, title: &str, limit: usize) {
        let mut ids: Vec<usize> = self
            .library
            .artists
            .iter()
            .filter(|a| a.track_count > 0)
            .map(|a| a.id)
            .collect();
        ids.sort_by_key(|&id| std::cmp::Reverse(self.library.artists[id].track_count));
        ids.truncate(limit);
        if ids.is_empty() {
            return;
        }
        components::section_header(ui, p, title, None);
        let mut clicked: Option<usize> = None;
        egui::ScrollArea::horizontal()
            .id_salt("home-artists")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    for id in &ids {
                        let Some(artist) = self.library.artists.get(*id).cloned() else {
                            continue;
                        };
                        if components::artist_card(
                            ui,
                            p,
                            &mut self.covers,
                            &self.library,
                            &artist,
                            148.0,
                        )
                        .clicked()
                        {
                            clicked = Some(*id);
                        }
                    }
                });
            });
        if let Some(id) = clicked {
            self.go(Route::Artist(id));
        }
        ui.add_space(6.0);
    }

    pub fn track_list(
        &mut self,
        ui: &mut egui::Ui,
        p: &Palette,
        ids: &[usize],
        salt: &'static str,
        show_album: bool,
    ) {
        let mut click: Option<usize> = None;
        let mut menu: Option<(usize, Pos2)> = None;
        for &id in ids {
            let Some(track) = self.library.tracks.get(id).cloned() else {
                continue;
            };
            let current = self.is_current(id);
            let playing = self.current_playing();
            let mut style = RowStyle::default();
            style.current = current;
            style.playing = playing;
            style.salt = salt;
            style.show_album = show_album;
            let row =
                components::track_row(ui, p, &mut self.covers, &self.library, &track, id, &style);
            if row.play.clicked() {
                click = Some(id);
            } else if row.more.clicked() {
                menu = Some((id, row.more.rect.left_bottom()));
            }
        }
        if let Some((id, pos)) = menu {
            self.open_track_menu(id, pos, None);
        } else if let Some(id) = click {
            self.toggle_track(id);
        }
    }

    fn home_pitch(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let w = ui.available_width();
        let cards = [
            (
                Icon::Heart,
                "Liked Songs",
                "Heart anything you love and it collects into one playlist.",
            ),
            (
                Icon::Music,
                "Synced lyrics",
                "Drop a matching .lrc next to a track and the words follow.",
            ),
            (
                Icon::Shield,
                "Yours to keep",
                "Files stay here. Spotify is a read-only mirror; extensions run sandboxed.",
            ),
        ];
        ui.horizontal(|ui| {
            let card_w = (w - 32.0) / 3.0;
            ui.spacing_mut().item_spacing.x = 16.0;
            for (icon, title, text) in cards {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(card_w, 128.0), Sense::hover());
                let painter = ui.painter();
                painter.rect(
                    rect,
                    Rounding::same(14.0),
                    p.surface,
                    Stroke::new(1.0_f32, p.border),
                );
                icons::draw(
                    painter,
                    Rect::from_min_size(rect.min + Vec2::new(18.0, 18.0), Vec2::splat(20.0)),
                    icon,
                    p.violet,
                );
                painter.text(
                    Pos2::new(rect.left() + 18.0, rect.top() + 52.0),
                    Align2::LEFT_TOP,
                    title,
                    display(15.0),
                    p.text,
                );
                let galley = painter.layout(
                    text.to_string(),
                    body(11.5),
                    p.text_secondary,
                    card_w - 36.0,
                );
                painter.galley(
                    Pos2::new(rect.left() + 18.0, rect.top() + 76.0),
                    galley,
                    p.text_secondary,
                );
            }
        });
    }
}

pub fn status_badge(ui: &mut egui::Ui, p: &Palette, text: &str, color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), semibold(11.0), p.text_secondary);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(galley.size().x + 32.0, 28.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(14.0), p.elevated);
    ui.painter()
        .circle_filled(Pos2::new(rect.left() + 13.0, rect.center().y), 3.5, color);
    ui.painter().galley(
        Pos2::new(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0),
        galley,
        p.text_secondary,
    );
}
