//! Playlist detail (user playlists and Liked Songs).

use eframe::egui::{self, Align2, Pos2, Rounding, Sense, Stroke, Vec2};

use crate::app::{PlaylistRef, Route, StashApp};
use crate::icons::Icon;
use crate::model::fmt_total;
use crate::theme::{self, body, display_bold, semibold, Palette};

use super::components::{self, RowStyle};

impl StashApp {
    pub fn playlist_screen(&mut self, ui: &mut egui::Ui, p: &Palette, playlist: PlaylistRef) {
        let (name, ids, is_liked, user_id) = match playlist {
            PlaylistRef::Liked => ("Liked Songs".to_string(), self.liked_ids(), true, None),
            PlaylistRef::User(id) => {
                let Some(pl) = self.playlist(id) else {
                    components::empty_state(
                        ui,
                        p,
                        Icon::Music,
                        "Playlist not found",
                        "It may have been deleted.",
                        None,
                    );
                    return;
                };
                (pl.name.clone(), self.playlist_ids(id), false, Some(id))
            }
        };

        ui.horizontal(|ui| {
            if components::small_icon_button(ui, p, Icon::ChevronLeft, 18.0, false, "Back")
                .clicked()
            {
                self.back();
            }
            ui.label(
                egui::RichText::new(if is_liked { "LIKED SONGS" } else { "PLAYLIST" })
                    .font(semibold(10.5))
                    .color(p.text_tertiary),
            );
        });
        ui.add_space(16.0);

        let total: f64 = ids
            .iter()
            .filter_map(|&i| self.library.tracks.get(i))
            .map(|t| t.duration)
            .sum();

        let mut play = false;
        let mut shuffle = false;
        let mut find = false;
        let mut delete = false;
        let mut start_rename = false;
        let mut save_rename = false;

        let editing = user_id
            .map(|id| self.rename.as_ref().map(|(r, _)| *r == id).unwrap_or(false))
            .unwrap_or(false);

        ui.horizontal(|ui| {
            let size = 208.0;
            let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
            let arts: Vec<Option<usize>> = ids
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
                &name,
                theme::RADIUS_MD,
            );

            ui.add_space(26.0);
            ui.vertical(|ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if editing {
                        let (_, text) = self.rename.as_mut().unwrap();
                        let response = ui.add_sized(
                            [320.0, 36.0],
                            egui::TextEdit::singleline(text)
                                .font(display_bold(26.0))
                                .desired_width(320.0),
                        );
                        response.request_focus();
                        if ui
                            .input(|i| i.key_pressed(egui::Key::Enter))
                            .then(|| ())
                            .is_some()
                        {
                            save_rename = true;
                        }
                        if components::pill_button(ui, p, "Save", Some(Icon::Check), true, 32.0)
                            .clicked()
                        {
                            save_rename = true;
                        }
                    } else {
                        ui.label(
                            egui::RichText::new(&name)
                                .font(display_bold(36.0))
                                .color(p.text),
                        );
                        if let Some(_id) = user_id {
                            if components::small_icon_button(
                                ui,
                                p,
                                Icon::More,
                                16.0,
                                false,
                                "Rename",
                            )
                            .clicked()
                            {
                                start_rename = true;
                            }
                        }
                    }
                });

                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(format!("{} songs  ·  {}", ids.len(), fmt_total(total)))
                        .font(body(12.5))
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
                    if let Some(_id) = user_id {
                        if components::pill_button(ui, p, "Delete", None, false, 38.0).clicked() {
                            delete = true;
                        }
                    }
                });
            });
        });

        if play {
            self.play_ids(&ids, 0, true);
        } else if shuffle {
            self.play_shuffled(&ids);
        } else if save_rename {
            if let Some((id, _)) = self.rename.clone() {
                if let Some(new_name) = self.rename.as_ref().map(|(_, n)| n.trim().to_string()) {
                    if let Some(pl) = self.state.playlists.iter_mut().find(|x| x.id == id) {
                        if !new_name.is_empty() {
                            pl.name = new_name;
                        }
                    }
                }
                self.rename = None;
                self.save();
            }
        } else if start_rename {
            if let Some(id) = user_id {
                self.rename = Some((id, name.clone()));
            }
        } else if delete {
            if let Some(id) = user_id {
                self.confirm_delete = Some(id);
            }
        }

        ui.add_space(18.0);

        if ids.is_empty() {
            if components::empty_state(
                ui,
                p,
                Icon::Music,
                if is_liked {
                    "No liked songs yet"
                } else {
                    "This playlist is empty"
                },
                if is_liked {
                    "Right-click any track and choose Like."
                } else {
                    "Search for a song, then add it from the right-click menu."
                },
                if is_liked { None } else { Some("Find songs") },
            ) {
                find = true;
            }
        } else {
            egui::ScrollArea::vertical()
                .id_salt("playlist-scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let mut click: Option<usize> = None;
                    let mut menu: Option<(usize, Pos2)> = None;
                    for &id in &ids {
                        let Some(track) = self.library.tracks.get(id).cloned() else {
                            continue;
                        };
                        let mut style = RowStyle::default();
                        style.current = self.is_current(id);
                        style.playing = self.current_playing();
                        style.salt = "playlist";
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
                        self.open_track_menu(id, pos, user_id);
                    } else if let Some(id) = click {
                        self.toggle_track(id);
                    }
                });
        }

        if find {
            self.search.clear();
            self.go(Route::Search);
            self.focus_search = true;
        }

        // Delete confirmation.
        if let Some(id) = self.confirm_delete {
            let mut open = true;
            egui::Window::new("Delete playlist")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .frame(
                    egui::Frame::none()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .rounding(Rounding::same(14.0))
                        .inner_margin(egui::Margin::same(22.0)),
                )
                .show(ui.ctx(), |ui| {
                    ui.set_width(320.0);
                    ui.label(
                        egui::RichText::new("Delete this playlist?")
                            .font(display_bold(22.0))
                            .color(p.text),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("The songs stay in your library.")
                            .font(body(13.0))
                            .color(p.text_secondary),
                    );
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if components::pill_button(ui, p, "Delete", None, true, 34.0).clicked() {
                            self.delete_playlist(id);
                            self.confirm_delete = None;
                            open = false;
                        }
                        if components::pill_button(ui, p, "Cancel", None, false, 34.0).clicked() {
                            self.confirm_delete = None;
                            open = false;
                        }
                    });
                });
            let _ = open;
        }
    }
}
