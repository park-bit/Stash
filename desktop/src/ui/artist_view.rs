//! Artist detail.

use eframe::egui::{self, Pos2, Sense, Vec2};

use crate::app::{Route, StashApp};
use crate::icons::Icon;
use crate::theme::{body, display_bold, semibold, Palette};

use super::components::{self, RowStyle};

impl StashApp {
    pub fn artist_screen(&mut self, ui: &mut egui::Ui, p: &Palette, artist_id: usize) {
        let Some(artist) = self.library.artists.get(artist_id).cloned() else {
            components::empty_state(
                ui,
                p,
                Icon::Music,
                "Artist not found",
                "It may have moved on disk.",
                None,
            );
            return;
        };

        ui.horizontal(|ui| {
            if components::small_icon_button(ui, p, Icon::ChevronLeft, 18.0, false, "Back")
                .clicked()
            {
                self.back();
            }
            ui.label(
                egui::RichText::new("ARTIST")
                    .font(semibold(10.5))
                    .color(p.text_tertiary),
            );
        });
        ui.add_space(16.0);

        let mut play = false;
        let mut shuffle = false;
        let total: f64 = self
            .library
            .artist_tracks(&artist)
            .iter()
            .filter_map(|&i| self.library.tracks.get(i))
            .map(|t| t.duration)
            .sum();

        ui.horizontal(|ui| {
            let size = 190.0;
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
            components::paint_cover(
                ui,
                &mut self.covers,
                &self.library,
                rect,
                artist.art,
                &artist.name,
                20.0,
            );

            ui.add_space(26.0);
            ui.vertical(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(&artist.name)
                        .font(display_bold(38.0))
                        .color(p.text),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{} albums  ·  {} songs  ·  {}",
                        artist.album_ids.len(),
                        artist.track_count,
                        crate::model::fmt_total(total)
                    ))
                    .font(body(13.0))
                    .color(p.text_secondary),
                );
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    if components::pill_button(ui, p, "Play all", Some(Icon::Play), true, 38.0)
                        .clicked()
                    {
                        play = true;
                    }
                    if components::pill_button(ui, p, "Shuffle", Some(Icon::Shuffle), false, 38.0)
                        .clicked()
                    {
                        shuffle = true;
                    }
                });
            });
        });
        ui.add_space(24.0);

        let track_ids = self.library.artist_tracks(&artist);
        if play {
            self.play_ids(&track_ids, 0, true);
        } else if shuffle {
            self.play_shuffled(&track_ids);
        }

        egui::ScrollArea::vertical()
            .id_salt("artist-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if !artist.album_ids.is_empty() {
                    components::section_header(ui, p, "Albums", None);
                    let mut go = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(18.0, 20.0);
                        for id in &artist.album_ids {
                            let Some(album) = self.library.albums.get(*id).cloned() else {
                                continue;
                            };
                            if components::album_card(
                                ui,
                                p,
                                &mut self.covers,
                                &self.library,
                                &album,
                                158.0,
                                false,
                            )
                            .clicked()
                            {
                                go = Some(*id);
                            }
                        }
                    });
                    if let Some(id) = go {
                        self.go(Route::Album(id));
                    }
                    ui.add_space(20.0);
                }

                if !track_ids.is_empty() {
                    components::section_header(ui, p, "Songs", None);
                    let mut click: Option<usize> = None;
                    let mut menu: Option<(usize, Pos2)> = None;
                    for &id in &track_ids {
                        let Some(track) = self.library.tracks.get(id).cloned() else {
                            continue;
                        };
                        let mut style = RowStyle::default();
                        style.current = self.is_current(id);
                        style.playing = self.current_playing();
                        style.salt = "artist";
                        let row = components::track_row(
                            ui,
                            p,
                            &mut self.covers,
                            &self.library,
                            &track,
                            id,
                            &style,
                        );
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
                ui.add_space(24.0);
            });
    }
}
