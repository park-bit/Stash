//! Now Playing — cinematic full-window view with ambient wash, lyrics and queue.

use eframe::egui::{
    self, Align, Align2, Color32, Layout, Pos2, Rect, Rounding, Sense, Stroke, Vec2,
};

use crate::app::{Route, StashApp};
use crate::icons::{self, Icon};
use crate::model::{fmt_duration, path_key};
use crate::theme::{self, body, display, medium, semibold, with_alpha, Palette};

use super::components;

impl StashApp {
    pub fn now_playing(&mut self, ctx: &egui::Context, p: &Palette) {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        let Some(item) = self.player.current_item().cloned() else {
            self.back();
            return;
        };
        let snap = self.player.snapshot();
        let duration = if snap.duration > 0.0 {
            snap.duration
        } else {
            item.duration
        };
        let tint = item
            .art
            .and_then(|a| self.library.artworks.get(a))
            .map(|a| a.tint)
            .unwrap_or(p.violet);
        let liked = item
            .track_id
            .map(|id| self.is_liked(id))
            .unwrap_or_else(|| self.state.liked.contains(&path_key(&item.path)));

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(p.bg)
                    .inner_margin(egui::Margin::symmetric(36.0, 20.0)),
            )
            .show(ctx, |ui| {
                // Ambient wash behind everything.
                let bounds = ui.max_rect();
                let painter = ui.painter().with_clip_rect(bounds);
                theme::radial_glow(
                    &painter,
                    Pos2::new(
                        bounds.left() + bounds.width() * 0.24,
                        bounds.top() + bounds.height() * 0.38,
                    ),
                    bounds.width() * 0.46,
                    tint,
                    16,
                );
                theme::radial_glow(
                    &painter,
                    Pos2::new(bounds.right() - 90.0, bounds.bottom() - 120.0),
                    bounds.width() * 0.34,
                    with_alpha(tint, 200),
                    12,
                );

                // Top bar.
                ui.horizontal(|ui| {
                    if components::small_icon_button(ui, p, Icon::ChevronDown, 18.0, false, "Close")
                        .clicked()
                    {
                        self.back();
                    }
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("NOW PLAYING")
                            .font(semibold(10.5))
                            .color(p.text_tertiary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
                            if self.show_queue {
                                self.show_lyrics = false;
                            }
                        }
                        if components::small_icon_button(
                            ui,
                            p,
                            Icon::Music,
                            17.0,
                            self.show_lyrics && !self.show_queue,
                            "Lyrics",
                        )
                        .clicked()
                        {
                            self.show_lyrics = !self.show_lyrics;
                            if self.show_lyrics {
                                self.show_queue = false;
                            }
                        }
                    });
                });

                ui.add_space(10.0);
                let avail = ui.available_size();
                ui.horizontal_top(|ui| {
                    let total_w = ui.available_width();
                    let left_w = (total_w * 0.44).clamp(340.0, 560.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, avail.y),
                        Layout::top_down(Align::Center),
                        |ui| {
                            let art_size = (left_w * 0.90).min(avail.y * 0.54).max(220.0);
                            ui.add_space(6.0);
                            let (art_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(art_size), Sense::hover());
                            let painter = ui.painter();
                            painter.rect_filled(
                                art_rect.translate(Vec2::new(0.0, 12.0)).expand(2.0),
                                Rounding::same(16.0),
                                Color32::from_black_alpha(90),
                            );
                            components::paint_cover(
                                ui,
                                &mut self.covers,
                                &self.library,
                                art_rect,
                                item.art,
                                &item.title,
                                16.0,
                            );

                            ui.add_space(22.0);
                            ui.label(
                                egui::RichText::new(components::ellipsize(
                                    &item.title,
                                    left_w * 0.9,
                                    28.0,
                                ))
                                .font(display(29.0))
                                .color(p.text),
                            );
                            ui.add_space(2.0);
                            let name_w = ui
                                .painter()
                                .layout_no_wrap(item.artist.clone(), medium(15.0), p.text_secondary)
                                .size()
                                .x;
                            ui.allocate_ui_with_layout(
                                Vec2::new(name_w + 34.0, 30.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    let name = egui::RichText::new(&item.artist)
                                        .font(medium(15.0))
                                        .color(p.text_secondary);
                                    let resp = ui.add(egui::Label::new(name).sense(Sense::click()));
                                    if resp
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        if let Some(aid) = self
                                            .library
                                            .artists
                                            .iter()
                                            .find(|a| a.name.eq_ignore_ascii_case(&item.artist))
                                            .map(|a| a.id)
                                        {
                                            self.go(Route::Artist(aid));
                                        }
                                    }
                                    ui.add_space(2.0);
                                    if components::small_icon_button(
                                        ui,
                                        p,
                                        if liked {
                                            Icon::HeartFilled
                                        } else {
                                            Icon::Heart
                                        },
                                        16.0,
                                        liked,
                                        if liked { "Unlike" } else { "Like" },
                                    )
                                    .clicked()
                                    {
                                        if let Some(id) = item.track_id {
                                            self.toggle_like(id);
                                        }
                                    }
                                },
                            );

                            let quality = if item.is_lossless() {
                                match (item.bit_depth, item.sample_rate) {
                                    (Some(b), Some(r)) => format!(
                                        "{} · {}-bit / {:.1} kHz",
                                        item.format,
                                        b,
                                        r as f64 / 1000.0
                                    ),
                                    _ => item.format.clone(),
                                }
                            } else {
                                item.format.clone()
                            };
                            ui.label(egui::RichText::new(quality).font(semibold(11.0)).color(
                                if item.is_lossless() {
                                    p.cyan
                                } else {
                                    p.text_tertiary
                                },
                            ));
                            if let Some(status) = &snap.status {
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(
                                        egui::RichText::new(status).font(body(11.0)).color(p.cyan),
                                    );
                                });
                            }

                            ui.add_space(18.0);
                            if let Some(target) = np_progress(
                                ui,
                                p,
                                snap.position,
                                duration,
                                (art_size - 6.0).max(200.0),
                            ) {
                                self.player.seek(target);
                            }
                            ui.allocate_ui_with_layout(
                                Vec2::new(art_size, 20.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(fmt_duration(snap.position))
                                            .font(body(11.5))
                                            .color(p.text_secondary),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let remaining = (duration - snap.position).max(0.0);
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "-{}",
                                                fmt_duration(remaining)
                                            ))
                                            .font(body(11.5))
                                            .color(p.text_secondary),
                                        );
                                    });
                                },
                            );

                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                let controls_w = 4.0 * 30.0 + 60.0 + 6.0;
                                ui.add_space(((left_w - controls_w) / 2.0).max(0.0));
                                if components::small_icon_button(
                                    ui,
                                    p,
                                    Icon::Shuffle,
                                    18.0,
                                    self.player.shuffle,
                                    "Shuffle",
                                )
                                .clicked()
                                {
                                    self.player.toggle_shuffle();
                                }
                                if components::small_icon_button(
                                    ui,
                                    p,
                                    Icon::Prev,
                                    22.0,
                                    false,
                                    "Previous",
                                )
                                .clicked()
                                {
                                    self.player.previous();
                                }
                                ui.add_space(3.0);
                                if components::play_circle(ui, p, 60.0, snap.playing).clicked() {
                                    self.player.toggle();
                                    if !snap.playing {
                                        self.record_play();
                                    }
                                }
                                ui.add_space(3.0);
                                if components::small_icon_button(
                                    ui,
                                    p,
                                    Icon::Next,
                                    22.0,
                                    false,
                                    "Next",
                                )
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
                                    18.0,
                                    self.player.repeat != crate::model::Repeat::Off,
                                    "Repeat",
                                )
                                .clicked()
                                {
                                    self.player.cycle_repeat();
                                }
                            });
                        },
                    );

                    ui.add_space(28.0);

                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), avail.y),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            egui::Frame::none()
                                .fill(theme::with_alpha(
                                    if p.is_light { p.surface } else { p.surface },
                                    210,
                                ))
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .rounding(Rounding::same(18.0))
                                .inner_margin(egui::Margin::same(24.0))
                                .show(ui, |ui| {
                                    ui.set_min_height(avail.y - 8.0);
                                    if self.show_queue {
                                        self.queue_panel(ui, p);
                                    } else if self.show_lyrics {
                                        self.lyrics_panel(ui, p, snap.position);
                                    } else {
                                        self.about_panel(ui, p, &item);
                                    }
                                });
                        },
                    );
                });
            });
    }

    fn lyrics_panel(&mut self, ui: &mut egui::Ui, p: &Palette, pos: f64) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("LYRICS")
                    .font(semibold(10.5))
                    .color(p.text_tertiary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(lyrics) = &self.lyrics {
                    if lyrics.synced {
                        ui.label(
                            egui::RichText::new("SYNCED")
                                .font(semibold(10.0))
                                .color(p.cyan),
                        );
                    }
                }
                if let Some(provider) = &self.lyrics_provider {
                    ui.label(
                        egui::RichText::new(components::ellipsize(provider, 240.0, 10.0))
                            .font(body(10.0))
                            .color(p.text_tertiary),
                    );
                }
            });
        });
        ui.add_space(14.0);

        let mut seek_to: Option<f64> = None;
        let width = ui.available_width();
        egui::ScrollArea::vertical()
            .id_salt("lyrics-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                match &self.lyrics {
                    Some(lyrics) if lyrics.synced && !lyrics.lines.is_empty() => {
                        let active = lyrics.active_index(pos);
                        let active_changed = active != self.last_lyric_active;
                        self.last_lyric_active = active;
                        ui.add_space(30.0);
                        for (i, line) in lyrics.lines.iter().enumerate() {
                            let is_active = Some(i) == active;
                            let color = if is_active { p.text } else { p.text_tertiary };
                            let font = if is_active { display(22.0) } else { display(18.0) };
                            let galley = ui.painter().layout(
                                line.text.clone(),
                                font,
                                color,
                                width - 8.0,
                            );
                            let height = galley.size().y + 20.0;
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(width, height),
                                Sense::click(),
                            );
                            let resp =
                                resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if is_active {
                                ui.painter().rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(rect.left() - 4.0, rect.top()),
                                        Vec2::new(width + 8.0, rect.height()),
                                    ),
                                    Rounding::same(8.0),
                                    with_alpha(p.violet, if p.is_light { 22 } else { 26 }),
                                );
                                ui.painter().rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(rect.left() - 4.0, rect.top() + 8.0),
                                        Vec2::new(3.0, rect.height() - 16.0),
                                    ),
                                    Rounding::same(2.0),
                                    p.violet,
                                );
                            }
                            ui.painter().galley(
                                Pos2::new(rect.left() + 12.0, rect.top() + 10.0),
                                galley,
                                color,
                            );
                            if is_active && active_changed {
                                ui.scroll_to_rect(rect, Some(Align::Center));
                            }
                            if resp.clicked() {
                                seek_to = Some(line.time);
                            }
                        }
                        ui.add_space(60.0);
                    }
                    Some(lyrics) => {
                        ui.add_space(20.0);
                        let text = lyrics
                            .fallback
                            .clone()
                            .unwrap_or_else(|| "Lyrics".to_string());
                        for line in text.lines() {
                            if line.trim().is_empty() {
                                ui.add_space(8.0);
                            } else {
                                ui.label(
                                    egui::RichText::new(line)
                                        .font(display(19.0))
                                        .color(p.text_secondary),
                                );
                                ui.add_space(6.0);
                            }
                        }
                    }
                    None => {
                        ui.add_space(70.0);
                        ui.vertical_centered(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 32.0, p.elevated);
                            icons::draw(
                                ui.painter(),
                                Rect::from_center_size(rect.center(), Vec2::splat(28.0)),
                                Icon::Music,
                                p.violet,
                            );
                            ui.add_space(16.0);
                            ui.label(
                                egui::RichText::new("No lyrics for this track")
                                    .font(display(19.0))
                                    .color(p.text),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(
                                    "Drop a matching .lrc file next to the song and it appears here, synced.",
                                )
                                .font(body(12.5))
                                .color(p.text_secondary),
                            );
                        });
                    }
                }
            });
        if let Some(t) = seek_to {
            self.player.seek(t);
        }
    }

    fn queue_panel(&mut self, ui: &mut egui::Ui, p: &Palette) {
        let order = self.player.order.clone();
        let cursor = self.player.cursor;
        let max = order.len().saturating_sub(cursor);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("UP NEXT")
                    .font(semibold(10.5))
                    .color(p.text_tertiary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{max} in queue"))
                        .font(body(11.0))
                        .color(p.text_tertiary),
                );
            });
        });
        ui.add_space(12.0);

        let mut jump: Option<usize> = None;
        egui::ScrollArea::vertical()
            .id_salt("queue-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (pos_in_order, &queue_idx) in order.iter().enumerate().skip(cursor) {
                    let Some(item) = self.player.queue.get(queue_idx).cloned() else {
                        continue;
                    };
                    let is_current = pos_in_order == cursor;
                    let (rect, resp) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if ui.is_rect_visible(rect) {
                        let painter = ui.painter();
                        if is_current {
                            painter.rect_filled(rect, Rounding::same(8.0), p.violet_soft);
                        } else if resp.hovered() {
                            painter.rect_filled(rect, Rounding::same(8.0), p.surface);
                        }
                        let art_rect = Rect::from_min_size(
                            Pos2::new(rect.left() + 6.0, rect.center().y - 20.0),
                            Vec2::splat(40.0),
                        );
                        components::paint_cover(
                            ui,
                            &mut self.covers,
                            &self.library,
                            art_rect,
                            item.art,
                            &item.title,
                            5.0,
                        );
                        painter.text(
                            Pos2::new(art_rect.right() + 12.0, rect.center().y - 9.0),
                            Align2::LEFT_CENTER,
                            components::ellipsize(&item.title, rect.width() - 160.0, 13.5),
                            semibold(13.5),
                            if is_current { p.violet } else { p.text },
                        );
                        painter.text(
                            Pos2::new(art_rect.right() + 12.0, rect.center().y + 10.0),
                            Align2::LEFT_CENTER,
                            components::ellipsize(&item.artist, rect.width() - 160.0, 11.5),
                            body(11.5),
                            p.text_secondary,
                        );
                        painter.text(
                            Pos2::new(rect.right() - 10.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            fmt_duration(item.duration),
                            body(11.5),
                            p.text_tertiary,
                        );
                    }
                    if resp.clicked() {
                        jump = Some(queue_idx);
                    }
                }
            });
        if let Some(idx) = jump {
            self.player.jump_to(idx);
            self.record_play();
        }
    }

    fn about_panel(&mut self, ui: &mut egui::Ui, p: &Palette, item: &crate::model::Playable) {
        ui.label(
            egui::RichText::new("ABOUT THIS TRACK")
                .font(semibold(10.5))
                .color(p.text_tertiary),
        );
        ui.add_space(14.0);
        ui.label(
            egui::RichText::new(&item.title)
                .font(display(22.0))
                .color(p.text),
        );
        ui.label(
            egui::RichText::new(&item.artist)
                .font(body(14.0))
                .color(p.text_secondary),
        );
        ui.add_space(16.0);
        let rows = [
            ("Album", item.album.clone()),
            ("Format", item.format.clone()),
            (
                "Quality",
                if item.is_lossless() {
                    "Lossless".to_string()
                } else {
                    "Lossy".to_string()
                },
            ),
            (
                "File",
                item.path
                    .file_name()
                    .map(|f| f.to_string_lossy().to_string())
                    .unwrap_or_default(),
            ),
        ];
        for (label, value) in rows {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(label)
                        .font(body(12.0))
                        .color(p.text_tertiary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(components::ellipsize(
                            &value,
                            ui.available_width() - 20.0,
                            12.0,
                        ))
                        .font(body(12.0))
                        .color(p.text_secondary),
                    );
                });
            });
            ui.add_space(6.0);
        }
    }
}

fn np_progress(
    ui: &mut egui::Ui,
    p: &Palette,
    position: f64,
    duration: f64,
    width: f32,
) -> Option<f64> {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::click_and_drag());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let frac = if duration > 0.0 {
        (position / duration).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let line = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 5.0));
        painter.rect_filled(line, Rounding::same(3.0), p.border);
        let filled = Rect::from_min_size(line.min, Vec2::new(line.width() * frac, line.height()));
        painter.rect_filled(filled, Rounding::same(3.0), p.violet);
        let dot = Pos2::new(line.left() + line.width() * frac, line.center().y);
        let r = if resp.hovered() || resp.dragged() {
            7.0
        } else {
            5.0
        };
        painter.circle_filled(dot, r, p.violet_hover);
    }
    if (resp.clicked() || resp.dragged()) && duration > 0.0 {
        if let Some(pos) = resp.interact_pointer_pos() {
            let frac = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            return Some(frac as f64 * duration);
        }
    }
    None
}
