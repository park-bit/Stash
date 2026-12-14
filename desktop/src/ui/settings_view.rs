//! Settings — folders, theme, playback and the local-first contract.

use eframe::egui::{self, Align, Layout, Pos2, Rounding, Sense, Stroke, Ui, Vec2};

use crate::app::StashApp;
use crate::icons::{self, Icon};
use crate::model::ThemePref;
use crate::storage;
use crate::theme::{body, display_bold, semibold, Palette};

use super::components;

impl StashApp {
    pub fn settings_screen(&mut self, ui: &mut egui::Ui, p: &Palette) {
        ui.label(
            egui::RichText::new("Settings")
                .font(display_bold(38.0))
                .color(p.text),
        );
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new("Small surface, no accounts. Everything here is local.")
                .font(body(12.5))
                .color(p.text_tertiary),
        );
        ui.add_space(20.0);

        egui::ScrollArea::vertical()
            .id_salt("settings-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(820.0);
                self.folders_card(ui, p);
                ui.add_space(16.0);
                self.appearance_card(ui, p);
                ui.add_space(16.0);
                self.playback_card(ui, p);
                ui.add_space(16.0);
                self.about_card(ui, p);
                ui.add_space(30.0);
            });
    }

    fn folders_card(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let mut remove: Option<usize> = None;
        let mut add = false;
        let mut rescan = false;
        card(ui, p, |ui| {
            heading(ui, p, "Music folders", Some("Where Stash looks for audio"));
            ui.add_space(12.0);
            if self.library.folders.is_empty() {
                ui.label(
                    egui::RichText::new("No folders yet. Add one to build your library.")
                        .font(body(13.0))
                        .color(p.text_secondary),
                );
            }
            let folders = self.library.folders.clone();
            for (i, folder) in folders.iter().enumerate() {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::hover());
                ui.painter()
                    .rect_filled(rect, Rounding::same(8.0), p.elevated);
                icons::draw(
                    ui.painter(),
                    egui::Rect::from_center_size(
                        Pos2::new(rect.left() + 20.0, rect.center().y),
                        Vec2::splat(16.0),
                    ),
                    Icon::Folder,
                    p.violet,
                );
                ui.painter().text(
                    Pos2::new(rect.left() + 38.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    components::ellipsize(&folder.to_string_lossy(), rect.width() - 90.0, 12.5),
                    body(12.5),
                    p.text_secondary,
                );
                let btn = egui::Rect::from_center_size(
                    Pos2::new(rect.right() - 22.0, rect.center().y),
                    Vec2::splat(24.0),
                );
                let resp = ui
                    .interact(btn, ui.id().with(("remove-folder", i)), Sense::click())
                    .on_hover_text("Remove folder")
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                icons::draw(
                    ui.painter(),
                    egui::Rect::from_center_size(btn.center(), Vec2::splat(13.0)),
                    Icon::Minus,
                    if resp.hovered() {
                        p.red
                    } else {
                        p.text_tertiary
                    },
                );
                if resp.clicked() {
                    remove = Some(i);
                }
                ui.add_space(6.0);
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if components::pill_button(ui, p, "Add folder", Some(Icon::Plus), true, 34.0)
                    .clicked()
                {
                    add = true;
                }
                if components::pill_button(ui, p, "Rescan", Some(Icon::Repeat), false, 34.0)
                    .clicked()
                {
                    rescan = true;
                }
                if self.library.scanning {
                    ui.label(
                        egui::RichText::new(format!("Scanning… {} files", self.library.scan_found))
                            .font(body(11.5))
                            .color(p.cyan),
                    );
                } else if !self.library.tracks.is_empty() {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} tracks · {} albums · {} artists",
                            self.library.tracks.len(),
                            self.library.albums.len(),
                            self.library.artists.len()
                        ))
                        .font(body(11.5))
                        .color(p.text_tertiary),
                    );
                }
            });
            if let Some(err) = &self.library.scan_error {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(err).font(body(11.5)).color(p.red));
            }
        });
        if let Some(i) = remove {
            self.remove_folder(i);
        } else if add {
            self.add_folder();
        } else if rescan {
            self.start_scan();
            self.toast("Rescanning your folders");
        }
    }

    fn appearance_card(&mut self, ui: &mut egui::Ui, p: &Palette) {
        card(ui, p, |ui| {
            heading(
                ui,
                p,
                "Appearance",
                Some("Near-black canvas, violet accent, no noise"),
            );
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                for pref in [ThemePref::Dark, ThemePref::Light, ThemePref::Black] {
                    if components::chip(ui, p, pref.label(), self.state.theme == pref).clicked() {
                        self.state.theme = pref;
                        self.save();
                    }
                }
            });
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new(
                    "Titles are set in Space Grotesk, body copy in Inter — the same type pairing as Stash on Android.",
                )
                .font(body(11.5))
                .color(p.text_tertiary),
            );
        });
    }

    fn playback_card(&mut self, ui: &mut egui::Ui, p: &Palette) {
        card(ui, p, |ui| {
            heading(ui, p, "Playback", Some("Symphonia decoders · rodio output"));
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Volume")
                        .font(body(12.5))
                        .color(p.text_secondary),
                );
                let mut vol = self.state.volume;
                let slider = egui::Slider::new(&mut vol, 0.0..=1.0).show_value(false);
                if ui.add_sized([280.0, 20.0], slider).changed() {
                    self.state.volume = vol;
                    self.player.set_volume(vol);
                    self.save();
                }
                ui.label(
                    egui::RichText::new(format!("{}%", (self.state.volume * 100.0).round() as i32))
                        .font(semibold(11.5))
                        .color(p.text_tertiary),
                );
            });
            ui.add_space(14.0);
            let shortcuts = [
                ("Space", "Play / pause"),
                ("Ctrl + →", "Next track"),
                ("Ctrl + ←", "Previous track"),
                ("Ctrl + F", "Search your library"),
                ("Esc", "Close Now Playing or a menu"),
            ];
            for (keys, action) in shortcuts {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(86.0, 24.0), Sense::hover());
                    ui.painter()
                        .rect_filled(rect, Rounding::same(6.0), p.elevated);
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        keys,
                        semibold(10.5),
                        p.text_secondary,
                    );
                    ui.label(
                        egui::RichText::new(action)
                            .font(body(12.0))
                            .color(p.text_secondary),
                    );
                });
                ui.add_space(4.0);
            }
        });
    }

    fn about_card(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let mut open_data = false;
        card(ui, p, |ui| {
            heading(ui, p, "About", Some("Stash for Windows"));
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new("Stash Desktop 0.1.0")
                    .font(semibold(13.5))
                    .color(p.text),
            );
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(
                    "A native Rust port of Stash. Local library, lossless-aware playback, synced lyrics and the same design language. No Stash account, no analytics.",
                )
                .font(body(12.0))
                .color(p.text_secondary),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width() - 130.0, 30.0),
                    Sense::hover(),
                );
                ui.painter()
                    .rect_filled(rect, Rounding::same(6.0), p.elevated);
                ui.painter().text(
                    Pos2::new(rect.left() + 10.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    components::ellipsize(
                        &storage::data_dir().to_string_lossy(),
                        rect.width() - 20.0,
                        11.0,
                    ),
                    body(11.0),
                    p.text_tertiary,
                );
                if components::pill_button(ui, p, "Open", None, false, 30.0).clicked() {
                    open_data = true;
                }
            });
            ui.add_space(14.0);
            ui.separator();
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("What's here")
                    .font(semibold(12.0))
                    .color(p.text),
            );
            for line in [
                "Local library scan with tags, artwork and lossless quality badges",
                "Queue, shuffle, repeat, seek, volume and keyboard control",
                "Word-synced .lrc lyrics with an auto-following highlight",
                "Playlists, Liked Songs, search and album/artist pages",
                "Dark, light and pure-black themes",
            ] {
                bullet(ui, p, line);
            }
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("Not in this build")
                    .font(semibold(12.0))
                    .color(p.text),
            );
            for line in [
                "Spotify and YouTube Music sync (Android uses private web sessions)",
                "Lossless relay, casting and Listen Together",
            ] {
                bullet(ui, p, line);
            }
        });
        if open_data {
            let path = storage::data_dir();
            let _ = std::process::Command::new("explorer").arg(path).spawn();
        }
    }
}

fn card(ui: &mut Ui, p: &Palette, add: impl FnOnce(&mut Ui)) {
    egui::Frame::none()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .rounding(Rounding::same(14.0))
        .inner_margin(egui::Margin::same(22.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn heading(ui: &mut Ui, p: &Palette, title: &str, sub: Option<&str>) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(title)
                .font(display_bold(20.0))
                .color(p.text),
        );
        if let Some(sub) = sub {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(sub)
                        .font(body(11.0))
                        .color(p.text_tertiary),
                );
            });
        }
    });
}

fn bullet(ui: &mut Ui, p: &Palette, text: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 20.0), Sense::hover());
        icons::draw(
            ui.painter(),
            egui::Rect::from_center_size(rect.center(), Vec2::splat(11.0)),
            Icon::Check,
            p.cyan,
        );
        ui.label(
            egui::RichText::new(text)
                .font(body(12.0))
                .color(p.text_secondary),
        );
    });
    ui.add_space(3.0);
}
