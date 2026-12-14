//! Settings — accounts, extensions, folders, theme and playback.

use eframe::egui::{self, Align, Layout, Pos2, Rounding, Sense, Stroke, Ui, Vec2};

use crate::app::{open_external, StashApp};
use crate::extensions::{Extension, Extensions};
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
            egui::RichText::new("Your library, a Spotify mirror and sandboxed extensions.")
                .font(body(12.5))
                .color(p.text_tertiary),
        );
        ui.add_space(20.0);

        egui::ScrollArea::vertical()
            .id_salt("settings-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(820.0);
                self.spotify_card(ui, p);
                ui.add_space(16.0);
                self.extensions_card(ui, p);
                ui.add_space(16.0);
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

    // -----------------------------------------------------------------------
    // Accounts
    // -----------------------------------------------------------------------

    fn spotify_card(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let signed_in = self.spotify.store.signed_in();
        let profile = self.spotify.store.profile.clone();
        let synced_at = self.spotify.store.synced_at;
        let track_count = self.spotify.store.tracks.len();
        let playlist_count = self.spotify.store.playlists.len();
        let mut sign_in = false;
        let mut sign_out = false;
        let mut sync = false;

        card(ui, p, |ui| {
            heading(
                ui,
                p,
                "Spotify",
                Some("Library mirror · no DRM audio is fetched"),
            );
            ui.add_space(12.0);
            if signed_in {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                    ui.painter()
                        .circle_filled(rect.center(), 19.0, p.violet_soft);
                    icons::draw(
                        ui.painter(),
                        egui::Rect::from_center_size(rect.center(), Vec2::splat(20.0)),
                        Icon::Music,
                        crate::model::Source::Spotify.color(),
                    );
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(
                                profile
                                    .as_ref()
                                    .map(|p| p.name.as_str())
                                    .filter(|n| !n.is_empty())
                                    .unwrap_or("Spotify account"),
                            )
                            .font(semibold(14.0))
                            .color(p.text),
                        );
                        let mut line = format!(
                            "{} {} · {} {}",
                            track_count,
                            if track_count == 1 { "track" } else { "tracks" },
                            playlist_count,
                            if playlist_count == 1 {
                                "playlist"
                            } else {
                                "playlists"
                            }
                        );
                        if let Some(product) = profile.as_ref().and_then(|p| p.product.as_deref()) {
                            line.push_str(" · ");
                            line.push_str(&product.to_uppercase());
                        }
                        if let Some(at) = synced_at {
                            line.push_str(&format!(
                                " · synced {}",
                                relative_time(crate::model::now_unix() - at)
                            ));
                        }
                        ui.label(
                            egui::RichText::new(line)
                                .font(body(11.5))
                                .color(p.text_tertiary),
                        );
                    });
                });
                ui.add_space(12.0);
                if self.spotify_busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            egui::RichText::new(if self.spotify_status.is_empty() {
                                "Talking to Spotify…"
                            } else {
                                &self.spotify_status
                            })
                            .font(body(11.5))
                            .color(p.cyan),
                        );
                    });
                } else {
                    ui.label(
                        egui::RichText::new(
                            "Liked Songs and playlists are mirrored into your library after each sync. Playback of Spotify tracks is DRM-protected; enable yt-dlp under Playback to resolve them from YouTube.",
                        )
                        .font(body(11.5))
                        .color(p.text_secondary),
                    );
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if components::pill_button(ui, p, "Sync now", Some(Icon::Repeat), true, 34.0)
                        .clicked()
                    {
                        sync = true;
                    }
                    if components::pill_button(ui, p, "Disconnect", None, false, 34.0).clicked() {
                        sign_out = true;
                    }
                });
            } else {
                ui.label(
                    egui::RichText::new(
                        "Sign in with the `sp_dc` cookie from open.spotify.com. Stash uses it only to read your liked songs and playlists; the cookie stays on this machine in %APPDATA%\\Stash\\spotify.json.",
                    )
                    .font(body(12.0))
                    .color(p.text_secondary),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [430.0, 34.0],
                        egui::TextEdit::singleline(&mut self.spotify_cookie)
                            .password(true)
                            .hint_text("sp_dc=…"),
                    );
                    if components::pill_button(ui, p, "Sign in", None, true, 34.0).clicked() {
                        sign_in = true;
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(
                            "In your browser: open Spotify → DevTools → Application → Cookies → open.spotify.com → copy `sp_dc`.",
                        )
                        .font(body(11.0))
                        .color(p.text_tertiary),
                    );
                    if ui
                        .link(egui::RichText::new("Open Spotify").font(semibold(11.0)))
                        .clicked()
                    {
                        open_external("https://open.spotify.com");
                    }
                });
                if self.spotify_busy {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            egui::RichText::new(if self.spotify_status.is_empty() {
                                "Talking to Spotify…"
                            } else {
                                &self.spotify_status
                            })
                            .font(body(11.5))
                            .color(p.cyan),
                        );
                    });
                }
            }
            if let Some(error) = &self.spotify_error {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(components::ellipsize(error, 700.0, 11.5))
                        .font(body(11.5))
                        .color(p.red),
                );
            }
        });

        if sign_in {
            self.spotify_sign_in();
        } else if sign_out {
            self.spotify_sign_out();
        } else if sync {
            self.spotify_sync();
        }
    }

    // -----------------------------------------------------------------------
    // Extensions
    // -----------------------------------------------------------------------

    fn extensions_card(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let mut install = false;
        let mut install_url: Option<String> = None;
        let mut open_folder = false;
        let mut toggle: Option<(String, bool)> = None;
        let mut remove: Option<String> = None;
        let mut reveal: Option<std::path::PathBuf> = None;
        let mut setting_toggle: Option<(String, String, bool)> = None;
        let extensions: Vec<Extension> = self.extensions.list.clone();
        let state = self.state.clone();

        card(ui, p, |ui| {
            ui.horizontal(|ui| {
                heading(
                    ui,
                    p,
                    "Extensions",
                    Some("Revera action catalogue · sandboxed JavaScript"),
                );
            });
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(
                    "Drop a Revera extension (manifest.json + main.js) into the extensions folder, or install its .zip. Extensions run in a sandbox: they see only their declared settings and can reach only the HTTPS hosts they list.",
                )
                .font(body(11.5))
                .color(p.text_secondary),
            );
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if components::pill_button(ui, p, "Install .zip", Some(Icon::Plus), true, 34.0)
                    .clicked()
                {
                    install = true;
                }
                if components::pill_button(ui, p, "Open folder", Some(Icon::Folder), false, 34.0)
                    .clicked()
                {
                    open_folder = true;
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_sized(
                    [430.0, 32.0],
                    egui::TextEdit::singleline(&mut self.ext_url)
                        .hint_text("https://…/extension.zip"),
                );
                if components::pill_button(ui, p, "Install from URL", None, false, 32.0).clicked()
                    && !self.ext_url.trim().is_empty()
                {
                    install_url = Some(self.ext_url.trim().to_string());
                }
            });
            ui.add_space(8.0);

            if extensions.is_empty() {
                ui.label(
                    egui::RichText::new("No extensions installed.")
                        .font(body(12.0))
                        .color(p.text_tertiary),
                );
            }

            for ext in &extensions {
                let id = ext.manifest.id.clone();
                let enabled = !state.extensions_disabled.contains(&id);
                let settings = ext.resolved_settings(state.extension_settings.get(&id));
                ui.add_space(10.0);
                egui::Frame::none()
                    .fill(p.elevated)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .rounding(Rounding::same(10.0))
                    .inner_margin(egui::Margin::symmetric(14.0, 12.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(ext.name())
                                        .font(semibold(13.5))
                                        .color(p.text),
                                );
                                let mut meta = String::new();
                                if !ext.manifest.version.is_empty() {
                                    meta.push_str(&format!("v{}", ext.manifest.version));
                                }
                                if !ext.manifest.author.is_empty() {
                                    if !meta.is_empty() {
                                        meta.push_str(" · ");
                                    }
                                    meta.push_str(&ext.manifest.author);
                                }
                                if !meta.is_empty() {
                                    ui.label(
                                        egui::RichText::new(meta)
                                            .font(body(10.5))
                                            .color(p.text_tertiary),
                                    );
                                }
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if components::pill_button(ui, p, "Remove", None, false, 28.0)
                                    .clicked()
                                {
                                    remove = Some(id.clone());
                                }
                                if components::pill_button(ui, p, "Reveal", None, false, 28.0)
                                    .on_hover_text("Show this extension's files")
                                    .clicked()
                                {
                                    reveal = Some(ext.dir.clone());
                                }
                                let label = if enabled { "Enabled" } else { "Off" };
                                if components::pill_button(ui, p, label, None, enabled, 28.0)
                                    .clicked()
                                {
                                    toggle = Some((id.clone(), !enabled));
                                }
                            });
                        });
                        if !ext.manifest.description.is_empty() {
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(&ext.manifest.description)
                                    .font(body(11.5))
                                    .color(p.text_secondary),
                            );
                        }
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            for action in &ext.manifest.actions {
                                let supported = matches!(
                                    action.name.as_str(),
                                    "lyrics.provide" | "network" | "settings.page"
                                );
                                let color = if supported { p.cyan } else { p.text_tertiary };
                                let label = if action.name == "network" && !action.hosts.is_empty()
                                {
                                    format!("network: {}", action.hosts.join(", "))
                                } else {
                                    action.name.clone()
                                };
                                ui.label(
                                    egui::RichText::new(label).font(semibold(10.0)).color(color),
                                )
                                .on_hover_text(
                                    if action.why.is_empty() {
                                        &action.name
                                    } else {
                                        &action.why
                                    },
                                );
                                ui.add_space(10.0);
                            }
                        });
                        if !ext.manifest.settings.is_empty() {
                            ui.add_space(8.0);
                            for setting in &ext.manifest.settings {
                                let value = settings
                                    .get(&setting.key)
                                    .cloned()
                                    .unwrap_or(serde_json::Value::Bool(false));
                                if setting.kind == "toggle" {
                                    let on = value.as_bool().unwrap_or(false);
                                    let mut next = on;
                                    if ui
                                        .checkbox(
                                            &mut next,
                                            egui::RichText::new(if setting.label.is_empty() {
                                                &setting.key
                                            } else {
                                                &setting.label
                                            })
                                            .font(body(11.5))
                                            .color(p.text_secondary),
                                        )
                                        .changed()
                                    {
                                        setting_toggle =
                                            Some((id.clone(), setting.key.clone(), next));
                                    }
                                } else {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{}: {}",
                                            setting.label, value
                                        ))
                                        .font(body(11.0))
                                        .color(p.text_tertiary),
                                    );
                                }
                            }
                        }
                        let unsupported = ext.unsupported_actions();
                        if !unsupported.is_empty() {
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(format!(
                                    "Not hosted in this build: {}",
                                    unsupported
                                        .iter()
                                        .map(|a| a.name.as_str())
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                ))
                                .font(body(10.5))
                                .color(p.text_tertiary),
                            );
                        }
                    });
            }
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(
                    "Built-in sample: LRCLIB lyrics. Install it from the folder above; it ships as app.myspoti.samples.lrclib and stays off until you enable it.",
                )
                .font(body(10.5))
                .color(p.text_tertiary),
            );
        });

        if let Some((id, enabled)) = toggle {
            if enabled {
                self.state.extensions_disabled.remove(&id);
            } else {
                self.state.extensions_disabled.insert(id);
            }
            self.save();
        } else if let Some(dir) = reveal {
            let _ = std::process::Command::new("explorer").arg(dir).spawn();
        } else if let Some((id, key, value)) = setting_toggle {
            self.state
                .extension_settings
                .entry(id)
                .or_default()
                .insert(key, serde_json::Value::Bool(value));
            self.save();
        } else if let Some(id) = remove {
            if let Err(e) = self.extensions.remove(&id) {
                self.toast(format!("Could not remove extension: {e}"));
            } else {
                self.state.extensions_disabled.remove(&id);
                self.state.extension_settings.remove(&id);
                self.save();
                self.toast("Extension removed");
            }
        } else if let Some(url) = install_url {
            match Extensions::install_url(&url) {
                Ok(name) => {
                    self.extensions.reload(&self.state);
                    self.ext_url.clear();
                    self.toast(format!("Installed {name}"));
                }
                Err(e) => self.toast(format!("Install failed: {e}")),
            }
        } else if install {
            let picked = rfd::FileDialog::new()
                .set_title("Install a Stash extension")
                .add_filter("Extension package", &["zip"])
                .pick_file();
            if let Some(path) = picked {
                match Extensions::install_zip(&path) {
                    Ok(name) => {
                        self.extensions.reload(&self.state);
                        self.toast(format!("Installed {name}"));
                    }
                    Err(e) => self.toast(format!("Install failed: {e}")),
                }
            }
        } else if open_folder {
            let _ = std::fs::create_dir_all(&self.extensions.dir);
            let _ = std::process::Command::new("explorer")
                .arg(&self.extensions.dir)
                .spawn();
        }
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
            let mut ytdlp = self.state.ytdlp_enabled;
            if ui
                .checkbox(
                    &mut ytdlp,
                    egui::RichText::new("Play Spotify tracks through yt-dlp (experimental)")
                        .font(body(12.0))
                        .color(p.text_secondary),
                )
                .on_hover_text(
                    "Spotify audio is DRM-protected. When yt-dlp is installed, Stash resolves the track from YouTube and caches it locally.",
                )
                .changed()
            {
                self.set_ytdlp(ytdlp);
            }
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(if self.state.ytdlp_enabled {
                    "yt-dlp will be used for Spotify tracks when it is on PATH."
                } else {
                    "Spotify tracks stay browse-only unless you turn this on."
                })
                .font(body(10.5))
                .color(p.text_tertiary),
            );
            ui.add_space(14.0);
            let shortcuts = [
                ("Space", "Play / pause"),
                ("Ctrl + →", "Next track"),
                ("Ctrl + ←", "Previous track"),
                ("Ctrl + F", "Search your library"),
                ("N", "Open Now Playing"),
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
                "Spotify sign-in with a mirror of Liked Songs and playlists",
                "Revera-style extensions with sandboxed lyrics providers",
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
                "Spotify DRM audio and Google/YouTube sign-in",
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

fn relative_time(seconds: i64) -> String {
    let seconds = seconds.max(0);
    if seconds < 90 {
        "just now".into()
    } else if seconds < 3_600 {
        format!("{} min ago", seconds / 60)
    } else if seconds < 86_400 {
        format!("{} hr ago", seconds / 3_600)
    } else {
        format!("{} days ago", seconds / 86_400)
    }
}
