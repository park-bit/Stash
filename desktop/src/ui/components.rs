//! Reusable Stash components: cards, chips, badges, track rows and buttons.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use eframe::egui::{
    self, Align2, Color32, FontId, Pos2, Rect, Response, Rounding, Sense, Stroke, TextureHandle,
    TextureOptions, Ui, Vec2,
};

use crate::icons::{self, Icon};
use crate::library::Library;
use crate::model::{fmt_duration, Album, Artist, Source, Track};
use crate::theme::{self, body, display, semibold, Palette};

pub type CoverCache = HashMap<usize, TextureHandle>;

// ---------------------------------------------------------------------------
// Painted artwork
// ---------------------------------------------------------------------------

pub fn ensure_cover(
    ctx: &egui::Context,
    cache: &mut CoverCache,
    lib: &Library,
    idx: usize,
) -> Option<egui::TextureId> {
    if let Some(t) = cache.get(&idx) {
        return Some(t.id());
    }
    let art = lib.artworks.get(idx)?;
    let decoded = image::load_from_memory(&art.data).ok()?.to_rgba8();
    let (w, h) = decoded.dimensions();
    let image =
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], decoded.as_raw());
    let handle = ctx.load_texture(format!("art-{idx}"), image, TextureOptions::LINEAR);
    let id = handle.id();
    cache.insert(idx, handle);
    Some(id)
}

/// Square centre-crop UV so non-square covers fill without distortion.
fn square_uv(w: u32, h: u32) -> Rect {
    if w == 0 || h == 0 {
        return Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    }
    if w >= h {
        let frac = h as f32 / w as f32;
        let pad = (1.0 - frac) * 0.5;
        Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
    } else {
        let frac = w as f32 / h as f32;
        let pad = (1.0 - frac) * 0.5;
        Rect::from_min_max(Pos2::new(0.0, pad), Pos2::new(1.0, 1.0 - pad))
    }
}

pub fn paint_cover(
    ui: &Ui,
    cache: &mut CoverCache,
    lib: &Library,
    rect: Rect,
    art: Option<usize>,
    seed: &str,
    rounding: f32,
) {
    let painter = ui.painter();
    if let Some(idx) = art {
        if let Some(a) = lib.artworks.get(idx) {
            if let Some(tex) = ensure_cover(ui.ctx(), cache, lib, idx) {
                painter.image(tex, rect, square_uv(a.width, a.height), Color32::WHITE);
                painter.rect_stroke(
                    rect,
                    Rounding::same(rounding),
                    Stroke::new(1.0_f32, Color32::from_white_alpha(20)),
                );
                return;
            }
        }
    }
    paint_placeholder(ui, rect, seed, rounding);
}

pub fn paint_placeholder(ui: &Ui, rect: Rect, seed: &str, rounding: f32) {
    let (a, b) = cover_colors(seed);
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(rounding), a);
    // Diagonal two-tone wash, approximated with a coarse mesh.
    let mut mesh = egui::Mesh::default();
    let i = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), a);
    mesh.colored_vertex(rect.right_top(), b);
    mesh.colored_vertex(rect.right_bottom(), a);
    mesh.colored_vertex(rect.left_bottom(), b);
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
    painter.add(egui::Shape::mesh(mesh));

    let ch = seed
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "S".to_string());
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        ch,
        FontId::new(
            rect.width() * 0.38,
            egui::FontFamily::Name("display_bold".into()),
        ),
        Color32::from_white_alpha(215),
    );
    painter.rect_stroke(
        rect,
        Rounding::same(rounding),
        Stroke::new(1.0_f32, Color32::from_white_alpha(16)),
    );
}

fn cover_colors(seed: &str) -> (Color32, Color32) {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    seed.hash(&mut hasher);
    let h = hasher.finish();
    const PAIRS: &[(Color32, Color32)] = &[
        (
            Color32::from_rgb(0x4C, 0x1D, 0x95),
            Color32::from_rgb(0x22, 0x78, 0xBB),
        ),
        (
            Color32::from_rgb(0x7C, 0x2D, 0x12),
            Color32::from_rgb(0xDB, 0x27, 0x77),
        ),
        (
            Color32::from_rgb(0x0F, 0x54, 0x5C),
            Color32::from_rgb(0x16, 0x8A, 0x7E),
        ),
        (
            Color32::from_rgb(0x31, 0x1A, 0x6B),
            Color32::from_rgb(0x8B, 0x5C, 0xF6),
        ),
        (
            Color32::from_rgb(0x4B, 0x12, 0x2C),
            Color32::from_rgb(0xC0, 0x4A, 0x9B),
        ),
        (
            Color32::from_rgb(0x12, 0x3A, 0x2A),
            Color32::from_rgb(0x06, 0xB6, 0xD4),
        ),
    ];
    PAIRS[(h % PAIRS.len() as u64) as usize]
}

/// Paints up to four covers as a 2x2 collage (used by playlists).
pub fn paint_collage(
    ui: &Ui,
    cache: &mut CoverCache,
    lib: &Library,
    rect: Rect,
    arts: &[Option<usize>],
    seed: &str,
    rounding: f32,
) {
    let painter = ui.painter();
    if arts.len() < 2 || arts.iter().all(|a| a.is_none()) {
        paint_placeholder(ui, rect, seed, rounding);
        return;
    }
    painter.rect_filled(rect, Rounding::same(rounding), Color32::BLACK);
    let gap = 2.0;
    let half_w = (rect.width() - gap) / 2.0;
    let half_h = (rect.height() - gap) / 2.0;
    let cells = [
        Rect::from_min_size(rect.min, Vec2::new(half_w, half_h)),
        Rect::from_min_size(
            Pos2::new(rect.left() + half_w + gap, rect.top()),
            Vec2::new(half_w, half_h),
        ),
        Rect::from_min_size(
            Pos2::new(rect.left(), rect.top() + half_h + gap),
            Vec2::new(half_w, half_h),
        ),
        Rect::from_min_size(
            Pos2::new(rect.left() + half_w + gap, rect.top() + half_h + gap),
            Vec2::new(half_w, half_h),
        ),
    ];
    for (i, cell) in cells.iter().enumerate() {
        let art = arts.get(i).copied().flatten();
        if let Some(idx) = art {
            if let Some(a) = lib.artworks.get(idx) {
                if let Some(tex) = ensure_cover(ui.ctx(), cache, lib, idx) {
                    painter.image(tex, *cell, square_uv(a.width, a.height), Color32::WHITE);
                    continue;
                }
            }
        }
        paint_placeholder(ui, *cell, seed, 0.0);
    }
    painter.rect_stroke(
        rect,
        Rounding::same(rounding),
        Stroke::new(1.0_f32, Color32::from_white_alpha(18)),
    );
}

// ---------------------------------------------------------------------------
// Small painted pieces
// ---------------------------------------------------------------------------

pub fn paint_badge(painter: &egui::Painter, pos: Pos2, label: &str, fg: Color32, bg: Color32) {
    let galley = painter.layout_no_wrap(label.to_owned(), semibold(10.0), fg);
    let rect = Rect::from_min_size(pos, galley.size() + Vec2::new(10.0, 4.0));
    painter.rect_filled(rect, Rounding::same(4.0), bg);
    painter.galley(pos + Vec2::new(5.0, 2.0), galley, fg);
}

pub fn quality_badge(painter: &egui::Painter, pos: Pos2, p: &Palette, label: &str) {
    paint_badge(
        painter,
        pos,
        label,
        if p.is_light {
            Color32::from_rgb(0x6D, 0x28, 0xD9)
        } else {
            Color32::from_rgb(0xE9, 0xD5, 0xFF)
        },
        theme::with_alpha(p.violet, if p.is_light { 28 } else { 48 }),
    );
}

pub fn equalizer(painter: &egui::Painter, rect: Rect, color: Color32) {
    let t = painter.ctx().input(|i| i.time) as f32;
    let n = 3;
    let gap = 2.0;
    let w = (rect.width() - gap * (n - 1) as f32) / n as f32;
    for i in 0..n {
        let phase = t * 4.6 + i as f32 * 1.7;
        let h = (0.35 + 0.65 * (phase.sin() * 0.5 + 0.5)) * rect.height();
        let x = rect.left() + i as f32 * (w + gap);
        let bar = Rect::from_min_max(
            Pos2::new(x, rect.bottom() - h),
            Pos2::new(x + w, rect.bottom()),
        );
        painter.rect_filled(bar, Rounding::same(1.0), color);
    }
}

pub fn gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    let i = mesh.vertices.len() as u32;
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// Clips a square-cornered painted fill to rounded corners by masking with the
/// background colour. Call after painting a gradient.
pub fn round_mask(painter: &egui::Painter, rect: Rect, radius: f32, bg: Color32) {
    let painter = painter.with_clip_rect(rect);
    for corner in [
        rect.left_top(),
        rect.right_top(),
        rect.left_bottom(),
        rect.right_bottom(),
    ] {
        painter.circle_filled(corner, radius, bg);
    }
}

// ---------------------------------------------------------------------------
// Buttons & controls
// ---------------------------------------------------------------------------

pub fn pill_button(
    ui: &mut Ui,
    p: &Palette,
    label: &str,
    icon: Option<Icon>,
    filled: bool,
    height: f32,
) -> Response {
    let font = semibold(13.5);
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), p.text);
    let icon_w = if icon.is_some() { 18.0 } else { 0.0 } + if icon.is_some() { 8.0 } else { 0.0 };
    let width = text.size().x + icon_w + 34.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let (bg, fg, stroke) = if filled {
            (
                if response.hovered() {
                    p.violet_hover
                } else {
                    p.violet
                },
                p.on_violet,
                Stroke::NONE,
            )
        } else {
            (
                if response.hovered() {
                    p.hover
                } else {
                    Color32::TRANSPARENT
                },
                p.text,
                Stroke::new(1.0_f32, p.border),
            )
        };
        painter.rect(rect, Rounding::same(height / 2.0), bg, stroke);
        let mut x = rect.left() + 17.0;
        if let Some(icon) = icon {
            icons::draw(
                painter,
                Rect::from_min_size(Pos2::new(x, rect.center().y - 9.0), Vec2::splat(18.0)),
                icon,
                fg,
            );
            x += 26.0;
        }
        painter.text(
            Pos2::new(x, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font,
            fg,
        );
    }
    response
}

pub fn play_circle(ui: &mut Ui, p: &Palette, size: f32, playing: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let bg = if response.hovered() {
            p.violet_hover
        } else {
            p.violet
        };
        painter.circle_filled(rect.center(), size / 2.0, bg);
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size * 0.42));
        icons::draw(
            painter,
            icon_rect,
            if playing { Icon::Pause } else { Icon::Play },
            p.on_violet,
        );
    }
    response
}

pub fn small_icon_button(
    ui: &mut Ui,
    p: &Palette,
    icon: Icon,
    size: f32,
    active: bool,
    tooltip: &str,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size + 12.0), Sense::click());
    let response = response
        .on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.hovered() {
            painter.circle_filled(rect.center(), (size + 12.0) / 2.0, p.hover);
        }
        let color = if active { p.violet } else { p.text_secondary };
        icons::draw(
            painter,
            Rect::from_center_size(rect.center(), Vec2::splat(size)),
            icon,
            color,
        );
    }
    response
}

pub fn chip(ui: &mut Ui, p: &Palette, label: &str, active: bool) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), semibold(13.0), p.text);
    let width = galley.size().x + 32.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let (bg, fg) = if active {
            (p.violet, p.on_violet)
        } else if response.hovered() {
            (p.hover, p.text)
        } else {
            (p.elevated, p.text)
        };
        painter.rect_filled(rect, Rounding::same(16.0), bg);
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            semibold(13.0),
            fg,
        );
    }
    response
}

pub fn section_header(ui: &mut Ui, p: &Palette, title: &str, action: Option<&str>) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(title).font(display(21.0)).color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(action) = action {
                let galley =
                    ui.painter()
                        .layout_no_wrap(action.to_owned(), semibold(13.0), p.violet_hover);
                let (rect, resp) =
                    ui.allocate_exact_size(galley.size() + Vec2::new(8.0, 8.0), Sense::click());
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    action,
                    semibold(13.0),
                    if resp.hovered() {
                        p.violet
                    } else {
                        p.violet_hover
                    },
                );
                if resp
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    clicked = true;
                }
            }
        });
    });
    ui.add_space(10.0);
    clicked
}

// ---------------------------------------------------------------------------
// Cards
// ---------------------------------------------------------------------------

pub fn album_card(
    ui: &mut Ui,
    p: &Palette,
    covers: &mut CoverCache,
    lib: &Library,
    album: &Album,
    width: f32,
    playing_album: bool,
) -> Response {
    let art_size = width;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, art_size + 56.0), Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{}\n{}", album.title, album.artist));
    if ui.is_rect_visible(rect) {
        let art_rect = Rect::from_min_size(rect.min, Vec2::splat(art_size));
        paint_cover(
            ui,
            covers,
            lib,
            art_rect,
            album.art,
            &album.title,
            theme::RADIUS_SM,
        );
        let hover = ui.ctx().animate_bool_with_time(
            ui.id().with(("albumhover", album.id)),
            response.hovered(),
            0.12,
        );
        if hover > 0.01 {
            ui.painter().rect_filled(
                art_rect,
                Rounding::same(theme::RADIUS_SM),
                Color32::from_black_alpha((90.0 * hover) as u8),
            );
            let size = art_size * 0.26;
            let center = art_rect.center();
            ui.painter().circle_filled(
                center,
                size * 0.7 * hover,
                theme::with_alpha(p.violet, (235.0 * hover) as u8),
            );
            icons::draw(
                ui.painter(),
                Rect::from_center_size(center, Vec2::splat(size * 0.7)),
                if playing_album {
                    Icon::Pause
                } else {
                    Icon::Play
                },
                p.on_violet,
            );
        }
        if let Some(track) = album.track_ids.first().and_then(|&i| lib.tracks.get(i)) {
            if let Some(label) = track.quality_label() {
                let w = label.chars().count() as f32 * 5.8 + 10.0;
                quality_badge(
                    ui.painter(),
                    Pos2::new(art_rect.right() - 8.0 - w, art_rect.bottom() - 26.0),
                    p,
                    &label,
                );
            }
        }
        ui.painter().text(
            Pos2::new(rect.left(), art_rect.bottom() + 12.0),
            Align2::LEFT_TOP,
            ellipsize(&album.title, width, 14.5),
            semibold(14.5),
            p.text,
        );
        ui.painter().text(
            Pos2::new(rect.left(), art_rect.bottom() + 33.0),
            Align2::LEFT_TOP,
            ellipsize(&album.artist, width, 12.5),
            body(12.5),
            p.text_secondary,
        );
    }
    response
}

pub fn artist_card(
    ui: &mut Ui,
    p: &Palette,
    covers: &mut CoverCache,
    lib: &Library,
    artist: &Artist,
    width: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, width + 50.0), Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(artist.name.clone());
    if ui.is_rect_visible(rect) {
        let art_rect = Rect::from_min_size(rect.min, Vec2::new(width, width));
        paint_cover(ui, covers, lib, art_rect, artist.art, &artist.name, 18.0);
        let hover = ui.ctx().animate_bool_with_time(
            ui.id().with(("artisthover", artist.id)),
            response.hovered(),
            0.12,
        );
        if hover > 0.01 {
            ui.painter().rect_filled(
                art_rect,
                Rounding::same(18.0),
                Color32::from_black_alpha((70.0 * hover) as u8),
            );
        }
        ui.painter().text(
            Pos2::new(rect.center().x, art_rect.bottom() + 12.0),
            Align2::CENTER_TOP,
            ellipsize(&artist.name, width, 14.0),
            semibold(14.0),
            p.text,
        );
        ui.painter().text(
            Pos2::new(rect.center().x, art_rect.bottom() + 32.0),
            Align2::CENTER_TOP,
            format!("{} albums", artist.album_ids.len()),
            body(11.5),
            p.text_tertiary,
        );
    }
    response
}

pub fn playlist_card(
    ui: &mut Ui,
    p: &Palette,
    covers: &mut CoverCache,
    lib: &Library,
    name: &str,
    track_ids: &[usize],
    width: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, width + 52.0), Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(name.to_string());
    if ui.is_rect_visible(rect) {
        let art_rect = Rect::from_min_size(rect.min, Vec2::splat(width));
        let arts: Vec<Option<usize>> = track_ids
            .iter()
            .take(4)
            .map(|&i| lib.tracks.get(i).and_then(|t| t.art))
            .collect();
        paint_collage(ui, covers, lib, art_rect, &arts, name, theme::RADIUS_SM);
        let hover = ui.ctx().animate_bool_with_time(
            ui.id().with(("plhover", name)),
            response.hovered(),
            0.12,
        );
        if hover > 0.01 {
            let size = width * 0.24;
            ui.painter().circle_filled(
                art_rect.center(),
                size * 0.72 * hover,
                theme::with_alpha(p.violet, (235.0 * hover) as u8),
            );
            icons::draw(
                ui.painter(),
                Rect::from_center_size(art_rect.center(), Vec2::splat(size * 0.72)),
                Icon::Play,
                p.on_violet,
            );
        }
        ui.painter().text(
            Pos2::new(rect.left(), art_rect.bottom() + 12.0),
            Align2::LEFT_TOP,
            ellipsize(name, width, 14.5),
            semibold(14.5),
            p.text,
        );
        ui.painter().text(
            Pos2::new(rect.left(), art_rect.bottom() + 33.0),
            Align2::LEFT_TOP,
            format!("{} songs", track_ids.len()),
            body(12.0),
            p.text_secondary,
        );
    }
    response
}

// ---------------------------------------------------------------------------
// Rows
// ---------------------------------------------------------------------------

pub struct TrackRow {
    pub play: Response,
    pub more: Response,
}

pub struct RowStyle {
    pub number: Option<usize>,
    pub show_album: bool,
    pub current: bool,
    pub playing: bool,
    pub height: f32,
    pub salt: &'static str,
}

impl Default for RowStyle {
    fn default() -> Self {
        Self {
            number: None,
            show_album: true,
            current: false,
            playing: false,
            height: 58.0,
            salt: "row",
        }
    }
}

pub fn track_row(
    ui: &mut Ui,
    p: &Palette,
    covers: &mut CoverCache,
    lib: &Library,
    track: &Track,
    track_id: usize,
    style: &RowStyle,
) -> TrackRow {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, style.height), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let art_size = style.height - 18.0;
    let number_w = if style.number.is_some() { 34.0 } else { 0.0 };
    let art_rect = Rect::from_min_size(
        Pos2::new(
            rect.left() + number_w + 6.0,
            rect.center().y - art_size / 2.0,
        ),
        Vec2::splat(art_size),
    );
    let more_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 22.0, rect.center().y),
        Vec2::splat(28.0),
    );
    let play_rect = Rect::from_min_size(
        Pos2::new(rect.left() + number_w, rect.top()),
        Vec2::new(rect.width() - number_w - 52.0, rect.height()),
    );
    let more = ui.interact(
        more_rect,
        ui.id().with((style.salt, track_id, "more")),
        Sense::click(),
    );
    let more = more.on_hover_cursor(egui::CursorIcon::PointingHand);
    let play = ui.interact(
        play_rect,
        ui.id().with((style.salt, track_id, "play")),
        Sense::click(),
    );

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if response.hovered() || more.hovered() {
            painter.rect_filled(rect, Rounding::same(6.0), p.surface);
        }
        painter.line_segment(
            [
                Pos2::new(rect.left() + number_w + 6.0, rect.bottom()),
                Pos2::new(rect.right(), rect.bottom()),
            ],
            Stroke::new(1.0_f32, theme::with_alpha(p.border, 70)),
        );
        if let Some(n) = style.number {
            if style.current {
                if style.playing {
                    equalizer(
                        painter,
                        Rect::from_center_size(
                            Pos2::new(rect.left() + number_w / 2.0 + 4.0, rect.center().y),
                            Vec2::new(11.0, 14.0),
                        ),
                        p.violet,
                    );
                } else {
                    icons::draw(
                        painter,
                        Rect::from_center_size(
                            Pos2::new(rect.left() + number_w / 2.0 + 4.0, rect.center().y),
                            Vec2::splat(12.0),
                        ),
                        Icon::Play,
                        p.violet,
                    );
                }
            } else {
                painter.text(
                    Pos2::new(rect.left() + number_w / 2.0 + 4.0, rect.center().y),
                    Align2::CENTER_CENTER,
                    n.to_string(),
                    body(12.5),
                    p.text_tertiary,
                );
            }
        }
        paint_cover(ui, covers, lib, art_rect, track.art, &track.title, 5.0);

        let text_x = art_rect.right() + 12.0;
        let title_color = if style.current { p.violet } else { p.text };
        let title = ellipsize(&track.title, rect.right() - text_x - 150.0, 14.0);
        painter.text(
            Pos2::new(text_x, rect.center().y - 10.0),
            Align2::LEFT_CENTER,
            &title,
            semibold(14.0),
            title_color,
        );
        let title_w = painter
            .layout_no_wrap(title, semibold(14.0), p.text)
            .size()
            .x;
        if let Some(label) = track.quality_label() {
            quality_badge(
                painter,
                Pos2::new(text_x + title_w + 8.0, rect.center().y - 16.0),
                p,
                &label,
            );
        }

        let mut sub = track.artist.clone();
        if style.show_album && !track.album.is_empty() && track.album != track.artist {
            sub.push_str("  ·  ");
            sub.push_str(&track.album);
        }
        painter.text(
            Pos2::new(text_x, rect.center().y + 11.0),
            Align2::LEFT_CENTER,
            ellipsize(&sub, rect.right() - text_x - 120.0, 12.0),
            body(12.0),
            p.text_secondary,
        );

        // Source dot + label on the right.
        let duration = fmt_duration(track.duration);
        painter.text(
            Pos2::new(more_rect.left() - 34.0, rect.center().y),
            Align2::RIGHT_CENTER,
            duration.clone(),
            body(12.5),
            p.text_tertiary,
        );
        if track.source != Source::Local {
            let duration_w = painter
                .layout_no_wrap(duration, body(12.5), p.text_tertiary)
                .size()
                .x;
            painter.circle_filled(
                Pos2::new(more_rect.left() - 34.0 - duration_w - 10.0, rect.center().y),
                3.0,
                track.source.color(),
            );
        }

        icons::draw(
            painter,
            Rect::from_center_size(more_rect.center(), Vec2::splat(15.0)),
            Icon::More,
            if more.hovered() {
                p.text
            } else {
                p.text_tertiary
            },
        );
    }

    TrackRow { play, more }
}

// ---------------------------------------------------------------------------
// Misc
// ---------------------------------------------------------------------------

pub fn ellipsize(text: &str, max_width: f32, size: f32) -> String {
    // Approximate with average glyph width; the painter clips overflow anyway.
    let chars = (max_width / (size * 0.56)).floor().max(4.0) as usize;
    if text.chars().count() <= chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

pub fn empty_state(
    ui: &mut Ui,
    p: &Palette,
    icon: Icon,
    title: &str,
    body_text: &str,
    action: Option<&str>,
) -> bool {
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        ui.add_space(60.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(88.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 44.0, p.elevated);
        icons::draw(
            ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(38.0)),
            icon,
            p.violet,
        );
        ui.add_space(18.0);
        ui.label(egui::RichText::new(title).font(display(24.0)).color(p.text));
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(body_text)
                .font(body(13.5))
                .color(p.text_secondary),
        );
        ui.add_space(18.0);
        if let Some(action) = action {
            if pill_button(ui, p, action, Some(Icon::Plus), true, 38.0).clicked() {
                clicked = true;
            }
        }
        ui.add_space(60.0);
    });
    clicked
}
