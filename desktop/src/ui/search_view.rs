//! Search — instant, local, across songs, albums and artists.

use eframe::egui::{self, Rounding, Sense, Stroke, Vec2};

use crate::app::{Route, SearchTab, StashApp};
use crate::icons::{self, Icon};
use crate::theme::{body, display_bold, Palette};

use super::components;

impl StashApp {
    pub fn search_screen(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(
            egui::RichText::new("Search")
                .font(display_bold(38.0))
                .color(p.text),
        );
        ui.add_space(16.0);

        egui::Frame::none()
            .fill(p.elevated)
            .rounding(Rounding::same(12.0))
            .stroke(Stroke::new(1.0_f32, p.border))
            .inner_margin(egui::Margin::symmetric(14.0, 10.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                    icons::draw(ui.painter(), r, Icon::Search, p.text_tertiary);
                    let width = ui.available_width();
                    let response = ui.add_sized(
                        [width, 28.0],
                        egui::TextEdit::singleline(&mut self.search)
                            .hint_text("Songs, albums, artists…")
                            .frame(false)
                            .desired_width(width)
                            .font(body(15.0)),
                    );
                    if self.focus_search {
                        response.request_focus();
                        self.focus_search = false;
                    }
                    if !self.search.is_empty()
                        && components::small_icon_button(ui, p, Icon::Close, 14.0, false, "Clear")
                            .clicked()
                    {
                        self.search.clear();
                    }
                });
            });
        ui.add_space(12.0);

        let tabs = [
            (SearchTab::All, "All"),
            (SearchTab::Songs, "Songs"),
            (SearchTab::Albums, "Albums"),
            (SearchTab::Artists, "Artists"),
        ];
        ui.horizontal(|ui| {
            for (tab, label) in tabs {
                if components::chip(ui, p, label, self.search_tab == tab).clicked() {
                    self.search_tab = tab;
                }
            }
        });
        ui.add_space(12.0);

        let query = self.search.trim().to_lowercase();
        if query.is_empty() {
            self.search_browse(ui, p);
            return;
        }

        let song_ids: Vec<usize> = self
            .library
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                t.title.to_lowercase().contains(&query)
                    || t.artist.to_lowercase().contains(&query)
                    || t.album.to_lowercase().contains(&query)
            })
            .map(|(i, _)| i)
            .collect();
        let album_ids: Vec<usize> = self
            .library
            .albums
            .iter()
            .filter(|a| {
                a.title.to_lowercase().contains(&query) || a.artist.to_lowercase().contains(&query)
            })
            .map(|a| a.id)
            .collect();
        let artist_ids: Vec<usize> = self
            .library
            .artists
            .iter()
            .filter(|a| a.name.to_lowercase().contains(&query))
            .map(|a| a.id)
            .collect();

        if song_ids.is_empty() && album_ids.is_empty() && artist_ids.is_empty() {
            components::empty_state(
                ui,
                p,
                Icon::Search,
                "Nothing matched",
                "Try a different title, artist or album.",
                None,
            );
            return;
        }

        egui::ScrollArea::vertical()
            .id_salt("search-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let show_songs = matches!(self.search_tab, SearchTab::All | SearchTab::Songs);
                let show_albums = matches!(self.search_tab, SearchTab::All | SearchTab::Albums);
                let show_artists = matches!(self.search_tab, SearchTab::All | SearchTab::Artists);
                let mut go: Option<Route> = None;

                if show_artists && !artist_ids.is_empty() {
                    let title = if matches!(self.search_tab, SearchTab::All) {
                        "Artists"
                    } else {
                        ""
                    };
                    if !title.is_empty() {
                        components::section_header(ui, p, title, None);
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(18.0, 18.0);
                        for id in artist_ids.iter().take(12) {
                            let Some(artist) = self.library.artists.get(*id).cloned() else {
                                continue;
                            };
                            if components::artist_card(
                                ui,
                                p,
                                &mut self.covers,
                                &self.library,
                                &artist,
                                132.0,
                            )
                            .clicked()
                            {
                                go = Some(Route::Artist(*id));
                            }
                        }
                    });
                    ui.add_space(14.0);
                }

                if show_albums && !album_ids.is_empty() {
                    if matches!(self.search_tab, SearchTab::All) {
                        components::section_header(ui, p, "Albums", None);
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(18.0, 18.0);
                        for id in album_ids.iter().take(12) {
                            let Some(album) = self.library.albums.get(*id).cloned() else {
                                continue;
                            };
                            if components::album_card(
                                ui,
                                p,
                                &mut self.covers,
                                &self.library,
                                &album,
                                148.0,
                                false,
                            )
                            .clicked()
                            {
                                go = Some(Route::Album(*id));
                            }
                        }
                    });
                    ui.add_space(14.0);
                }

                if show_songs && !song_ids.is_empty() {
                    if matches!(self.search_tab, SearchTab::All) {
                        components::section_header(ui, p, "Songs", None);
                    }
                    let limit = if matches!(self.search_tab, SearchTab::All) {
                        8
                    } else {
                        song_ids.len()
                    };
                    self.track_list(
                        ui,
                        p,
                        &song_ids[..limit.min(song_ids.len())],
                        "search",
                        true,
                    );
                }

                if let Some(route) = go {
                    self.go(route);
                }
                ui.add_space(24.0);
            });
    }

    fn search_browse(&mut self, ui: &mut egui::Ui, p: &Palette) {
        egui::ScrollArea::vertical()
            .id_salt("search-browse")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if !self.recent_tracks.is_empty() {
                    components::section_header(ui, p, "Back to", None);
                    let ids: Vec<usize> = self.recent_tracks.iter().copied().take(6).collect();
                    self.track_list(ui, p, &ids, "search-recent", true);
                    ui.add_space(20.0);
                }

                let albums: Vec<usize> =
                    self.library.albums.iter().map(|a| a.id).take(10).collect();
                if !albums.is_empty() {
                    components::section_header(ui, p, "Browse albums", None);
                    let mut go = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(18.0, 20.0);
                        for id in albums {
                            let Some(album) = self.library.albums.get(id).cloned() else {
                                continue;
                            };
                            if components::album_card(
                                ui,
                                p,
                                &mut self.covers,
                                &self.library,
                                &album,
                                148.0,
                                false,
                            )
                            .clicked()
                            {
                                go = Some(Route::Album(id));
                            }
                        }
                    });
                    if let Some(route) = go {
                        self.go(route);
                    }
                }

                ui.add_space(20.0);
                let artists: Vec<usize> =
                    self.library.artists.iter().map(|a| a.id).take(10).collect();
                if !artists.is_empty() {
                    components::section_header(ui, p, "Browse artists", None);
                    let mut go = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(18.0, 20.0);
                        for id in artists {
                            let Some(artist) = self.library.artists.get(id).cloned() else {
                                continue;
                            };
                            if components::artist_card(
                                ui,
                                p,
                                &mut self.covers,
                                &self.library,
                                &artist,
                                132.0,
                            )
                            .clicked()
                            {
                                go = Some(Route::Artist(id));
                            }
                        }
                    });
                    if let Some(route) = go {
                        self.go(route);
                    }
                }
                ui.add_space(24.0);
            });
    }
}
