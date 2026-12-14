//! Album detail.

use eframe::egui::{self, Pos2, Sense, Vec2};

use crate::app::{Route, StashApp};
use crate::icons::Icon;
use crate::theme::{self, body, display_bold, medium, semibold, Palette};

use super::components::{self, RowStyle};

impl StashApp {
    pub fn album_screen(&mut self, ui: &mut egui::Ui, p: &Palette, album_id: usize) {
        let Some(album) = self.library.albums.get(album_id).cloned() else {
            components::empty_state(
                ui,
                p,
                Icon::Library,
                "Album not found",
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
                egui::RichText::new("ALBUM")
                    .font(semibold(10.5))
                    .color(p.text_tertiary),
            );
        });
        ui.add_space(16.0);

        let mut go_artist = false;
        let mut play = false;
        let mut shuffle = false;

        ui.horizontal(|ui| {
            let art_size = 208.0;
            let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(art_size), Sense::hover());
            components::paint_cover(
                ui,
                &mut self.covers,
                &self.library,
                art_rect,
                album.art,
                &album.title,
                theme::RADIUS_MD,
            );

            ui.add_space(26.0);
            ui.vertical(|ui| {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(&album.title)
                        .font(display_bold(34.0))
                        .color(p.text),
                );
                ui.add_space(4.0);

                let artist_resp = ui.add(
                    egui::Label::new(
                        egui::RichText::new(&album.artist)
                            .font(medium(15.0))
                            .color(p.text_secondary),
                    )
                    .sense(Sense::click()),
                );
                if artist_resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    go_artist = true;
                }

                ui.add_space(8.0);
                let total: f64 = self.library.album_duration(&album);
                let mut meta = String::new();
                if let Some(year) = album.year {
                    meta.push_str(&format!("{year}  ·  "));
                }
                meta.push_str(&format!(
                    "{} tracks  ·  {}",
                    album.track_ids.len(),
                    crate::model::fmt_total(total)
                ));
                ui.label(
                    egui::RichText::new(meta)
                        .font(body(12.5))
                        .color(p.text_tertiary),
                );

                if let Some(track) = album
                    .track_ids
                    .first()
                    .and_then(|&i| self.library.tracks.get(i))
                {
                    ui.add_space(8.0);
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(120.0, 24.0), Sense::hover());
                    components::quality_badge(
                        ui.painter(),
                        Pos2::new(rect.left(), rect.center().y - 10.0),
                        p,
                        &track.quality_detail(),
                    );
                }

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

        ui.add_space(22.0);

        if play {
            self.play_ids(&album.track_ids, 0, true);
        } else if shuffle {
            self.play_shuffled(&album.track_ids);
        } else if go_artist {
            if let Some(a) = self
                .library
                .artists
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case(&album.artist))
                .map(|a| a.id)
            {
                self.go(Route::Artist(a));
            }
        }

        egui::ScrollArea::vertical()
            .id_salt("album-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut click: Option<usize> = None;
                let mut menu: Option<(usize, Pos2)> = None;
                for (n, &id) in album.track_ids.iter().enumerate() {
                    let Some(track) = self.library.tracks.get(id).cloned() else {
                        continue;
                    };
                    let mut style = RowStyle::default();
                    style.number = Some(n + 1);
                    style.current = self.is_current(id);
                    style.playing = self.current_playing();
                    style.salt = "album";
                    style.show_album = false;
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
            });
    }
}
