//! Library — songs, liked, playlists, artists and albums.

use eframe::egui::{self, Align, Layout, Pos2, Rounding, Sense, Stroke, Vec2};

use crate::app::{LibraryTab, PlaylistRef, Route, StashApp};
use crate::icons::{self, Icon};
use crate::theme::{body, display_bold, semibold, Palette};

use super::components::{self};

impl StashApp {
    pub fn library_screen(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Library")
                    .font(display_bold(38.0))
                    .color(p.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if components::small_icon_button(ui, p, Icon::Search, 17.0, false, "Search")
                    .clicked()
                {
                    self.go(Route::Search);
                    self.focus_search = true;
                }
                if components::small_icon_button(ui, p, Icon::Plus, 17.0, false, "New playlist")
                    .clicked()
                {
                    self.new_playlist_open = true;
                    self.new_playlist_name.clear();
                }
                if components::small_icon_button(ui, p, Icon::Shuffle, 17.0, false, "Shuffle all")
                    .clicked()
                {
                    let ids: Vec<usize> = (0..self.library.tracks.len()).collect();
                    self.play_shuffled(&ids);
                }
            });
        });
        ui.add_space(14.0);

        let tabs = [
            (LibraryTab::Songs, "Songs"),
            (LibraryTab::Liked, "Liked"),
            (LibraryTab::Playlists, "Playlists"),
            (LibraryTab::Artists, "Artists"),
            (LibraryTab::Albums, "Albums"),
        ];
        ui.horizontal(|ui| {
            for (tab, label) in tabs {
                if components::chip(ui, p, label, self.library_tab == tab).clicked() {
                    self.library_tab = tab;
                }
            }
        });
        ui.add_space(14.0);

        if self.library.tracks.is_empty() {
            if self.library.scanning {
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
            if components::empty_state(
                ui,
                p,
                Icon::Music,
                "Nothing here yet",
                "Add a music folder, or rescan if you've just copied files in.",
                Some("Add music folder"),
            ) {
                self.add_folder();
            }
            return;
        }

        egui::ScrollArea::vertical()
            .id_salt("library-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| match self.library_tab {
                LibraryTab::Songs => self.library_songs(ui, p),
                LibraryTab::Liked => self.library_liked(ui, p),
                LibraryTab::Playlists => self.library_playlists(ui, p),
                LibraryTab::Artists => self.library_artists(ui, p),
                LibraryTab::Albums => self.library_albums(ui, p),
            });
    }

    fn library_songs(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let ids: Vec<usize> = (0..self.library.tracks.len()).collect();
        self.track_list(ui, p, &ids, "library-songs", true);
        ui.add_space(30.0);
    }

    fn library_liked(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let ids = self.liked_ids();
        if ids.is_empty() {
            components::empty_state(
                ui,
                p,
                Icon::Heart,
                "No liked songs yet",
                "Right-click any track and choose Like. It gathers here.",
                None,
            );
            return;
        }
        ui.label(
            egui::RichText::new(format!("{} liked songs", ids.len()))
                .font(semibold(12.0))
                .color(p.text_tertiary),
        );
        ui.add_space(8.0);
        self.track_list(ui, p, &ids, "library-liked", true);
    }

    fn library_playlists(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let w = ui.available_width();
        let card_w = ((w - 48.0) / 4.0).clamp(140.0, 190.0);
        let music_w = ui.available_width();
        let _ = music_w;
        let mut action: Option<Route> = None;
        let mut new_playlist = false;

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(18.0, 20.0);

            let liked_ids = self.liked_ids();
            if components::playlist_card(
                ui,
                p,
                &mut self.covers,
                &self.library,
                "Liked Songs",
                &liked_ids,
                card_w,
            )
            .clicked()
            {
                action = Some(Route::Playlist(PlaylistRef::Liked));
            }

            let playlists: Vec<(u64, String)> = self
                .state
                .playlists
                .iter()
                .map(|pl| (pl.id, pl.name.clone()))
                .collect();
            for (id, name) in playlists {
                let ids = self.playlist_ids(id);
                if components::playlist_card(
                    ui,
                    p,
                    &mut self.covers,
                    &self.library,
                    &name,
                    &ids,
                    card_w,
                )
                .clicked()
                {
                    action = Some(Route::Playlist(PlaylistRef::User(id)));
                }
            }

            // New playlist tile.
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(card_w, card_w + 52.0), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let painter = ui.painter();
            let art = egui::Rect::from_min_size(rect.min, Vec2::splat(card_w));
            painter.rect(
                art,
                Rounding::same(8.0),
                if resp.hovered() { p.hover } else { p.surface },
                Stroke::new(1.0_f32, p.border),
            );
            icons::draw(
                painter,
                egui::Rect::from_center_size(art.center(), Vec2::splat(34.0)),
                Icon::Plus,
                p.violet,
            );
            painter.text(
                Pos2::new(rect.left(), art.bottom() + 14.0),
                egui::Align2::LEFT_TOP,
                "New playlist",
                semibold(14.0),
                p.text,
            );
            painter.text(
                Pos2::new(rect.left(), art.bottom() + 34.0),
                egui::Align2::LEFT_TOP,
                "Build your own",
                body(12.0),
                p.text_secondary,
            );
            if resp.clicked() {
                new_playlist = true;
            }
        });

        if new_playlist {
            self.new_playlist_open = true;
            self.new_playlist_name.clear();
        }
        if let Some(route) = action {
            self.go(route);
        }
    }

    fn library_artists(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let w = ui.available_width();
        let card_w = ((w - 60.0) / 5.0).clamp(120.0, 160.0);
        let mut action: Option<usize> = None;
        let artists: Vec<_> = self.library.artists.clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(20.0, 22.0);
            for artist in &artists {
                if components::artist_card(ui, p, &mut self.covers, &self.library, artist, card_w)
                    .clicked()
                {
                    action = Some(artist.id);
                }
            }
        });
        if let Some(id) = action {
            self.go(Route::Artist(id));
        }
    }

    fn library_albums(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let w = ui.available_width();
        let card_w = ((w - 60.0) / 5.0).clamp(130.0, 172.0);
        let mut action: Option<usize> = None;
        let albums: Vec<_> = self.library.albums.clone();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(18.0, 22.0);
            for album in &albums {
                if components::album_card(
                    ui,
                    p,
                    &mut self.covers,
                    &self.library,
                    album,
                    card_w,
                    false,
                )
                .clicked()
                {
                    action = Some(album.id);
                }
            }
        });
        if let Some(id) = action {
            self.go(Route::Album(id));
        }
    }
}
