//! Stash "Premium Crisp" design language, ported from `core:ui` on Android.
//!
//! Near-black canvas, violet as the single accent, cyan for signal/quality,
//! Space Grotesk for titles and numerals, Inter for body text.

use eframe::egui::{self, Color32, FontFamily, FontId, Rounding, Stroke, TextStyle};

// ---------------------------------------------------------------------------
// Spacing / motion tokens (multiples of 4, matching the Android spec)
// ---------------------------------------------------------------------------
pub const GAP_SM: f32 = 8.0;
pub const RADIUS_SM: f32 = 8.0;
pub const RADIUS_MD: f32 = 12.0;
pub const SIDEBAR_W: f32 = 236.0;
pub const PLAYER_H: f32 = 92.0;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub elevated: Color32,
    pub hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_tertiary: Color32,
    pub violet: Color32,
    pub violet_hover: Color32,
    pub violet_soft: Color32,
    pub cyan: Color32,
    pub red: Color32,
    pub on_violet: Color32,
    pub is_light: bool,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(0x06, 0x06, 0x0C),
            surface: Color32::from_rgb(0x0D, 0x0D, 0x16),
            elevated: Color32::from_rgb(0x17, 0x17, 0x22),
            hover: Color32::from_rgb(0x20, 0x20, 0x2C),
            border: Color32::from_rgb(0x26, 0x26, 0x33),
            text: Color32::from_rgb(0xF5, 0xF5, 0xFA),
            text_secondary: Color32::from_rgb(0xA2, 0xA2, 0xB4),
            text_tertiary: Color32::from_rgb(0x70, 0x70, 0x84),
            violet: Color32::from_rgb(0x8B, 0x5C, 0xF6),
            violet_hover: Color32::from_rgb(0xA7, 0x8B, 0xFA),
            violet_soft: Color32::from_rgba_unmultiplied(0x8B, 0x5C, 0xF6, 0x33),
            cyan: Color32::from_rgb(0x06, 0xB6, 0xD4),
            red: Color32::from_rgb(0xEF, 0x44, 0x44),
            on_violet: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            is_light: false,
        }
    }

    pub fn light() -> Self {
        Self {
            bg: Color32::from_rgb(0xF6, 0xF3, 0xFF),
            surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            elevated: Color32::from_rgb(0xEF, 0xEA, 0xFB),
            hover: Color32::from_rgb(0xE7, 0xE0, 0xF8),
            border: Color32::from_rgb(0xE1, 0xD9, 0xF2),
            text: Color32::from_rgb(0x17, 0x13, 0x1F),
            text_secondary: Color32::from_rgb(0x5F, 0x58, 0x72),
            text_tertiary: Color32::from_rgb(0x8B, 0x84, 0x9C),
            violet: Color32::from_rgb(0x7C, 0x3A, 0xED),
            violet_hover: Color32::from_rgb(0x6D, 0x28, 0xD9),
            violet_soft: Color32::from_rgba_unmultiplied(0x7C, 0x3A, 0xED, 0x24),
            cyan: Color32::from_rgb(0x08, 0x91, 0xB2),
            red: Color32::from_rgb(0xDC, 0x26, 0x26),
            on_violet: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            is_light: true,
        }
    }

    pub fn black() -> Self {
        let mut p = Self::dark();
        p.bg = Color32::BLACK;
        p.surface = Color32::from_rgb(0x0A, 0x0A, 0x0A);
        p.elevated = Color32::from_rgb(0x14, 0x14, 0x14);
        p.hover = Color32::from_rgb(0x1D, 0x1D, 0x1D);
        p.border = Color32::from_rgb(0x22, 0x22, 0x22);
        p
    }
}

pub fn palette(pref: crate::model::ThemePref) -> Palette {
    match pref {
        crate::model::ThemePref::Dark => Palette::dark(),
        crate::model::ThemePref::Light => Palette::light(),
        crate::model::ThemePref::Black => Palette::black(),
    }
}

// ---------------------------------------------------------------------------
// Typography
// ---------------------------------------------------------------------------
const INTER: &str = "inter";
const INTER_MEDIUM: &str = "inter_medium";
const INTER_SEMIBOLD: &str = "inter_semibold";
const GROTESK_SEMIBOLD: &str = "grotesk_semibold";
const GROTESK_BOLD: &str = "grotesk_bold";

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        INTER.into(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/inter_regular.ttf")),
    );
    fonts.font_data.insert(
        INTER_MEDIUM.into(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/inter_medium.ttf")),
    );
    fonts.font_data.insert(
        INTER_SEMIBOLD.into(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/inter_semibold.ttf")),
    );
    fonts.font_data.insert(
        GROTESK_SEMIBOLD.into(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/space_grotesk_semibold.ttf")),
    );
    fonts.font_data.insert(
        GROTESK_BOLD.into(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/space_grotesk_bold.ttf")),
    );

    let fallbacks = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let family = |head: &str| {
        let mut v = vec![head.to_owned()];
        v.extend(fallbacks.iter().cloned());
        v
    };

    fonts
        .families
        .insert(FontFamily::Proportional, family(INTER));
    fonts
        .families
        .insert(FontFamily::Name("medium".into()), family(INTER_MEDIUM));
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), family(INTER_SEMIBOLD));
    fonts
        .families
        .insert(FontFamily::Name("display".into()), family(GROTESK_SEMIBOLD));
    fonts.families.insert(
        FontFamily::Name("display_bold".into()),
        family(GROTESK_BOLD),
    );

    ctx.set_fonts(fonts);
}

pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

pub fn display_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display_bold".into()))
}

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn apply_style(ctx: &egui::Context, p: &Palette) {
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (TextStyle::Heading, display(26.0)),
        (TextStyle::Body, body(14.0)),
        (TextStyle::Button, semibold(14.0)),
        (TextStyle::Small, body(11.5)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into();

    style.spacing.item_spacing = egui::vec2(GAP_SM, GAP_SM);
    style.spacing.button_padding = egui::vec2(14.0, 8.0);
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.bar_inner_margin = 2.0;
    style.spacing.scroll.floating = false;
    style.spacing.indent = 16.0;
    style.spacing.interact_size.y = 30.0;

    let mut v = if p.is_light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.override_text_color = Some(p.text);
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.window_rounding = Rounding::same(RADIUS_MD);
    v.menu_rounding = Rounding::same(RADIUS_MD);
    v.extreme_bg_color = p.elevated;
    v.faint_bg_color = p.surface;
    v.code_bg_color = p.elevated;
    v.selection.bg_fill = p.violet_soft;
    v.selection.stroke = Stroke::new(1.0_f32, p.violet);
    v.hyperlink_color = p.violet_hover;
    v.widgets.noninteractive.bg_fill = p.surface;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_secondary);
    v.widgets.noninteractive.rounding = Rounding::same(RADIUS_SM);
    v.widgets.inactive.bg_fill = p.elevated;
    v.widgets.inactive.weak_bg_fill = p.elevated;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.rounding = Rounding::same(RADIUS_SM);
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.hovered.rounding = Rounding::same(RADIUS_SM);
    v.widgets.active.bg_fill = p.violet_soft;
    v.widgets.active.weak_bg_fill = p.violet_soft;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.violet);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.active.rounding = Rounding::same(RADIUS_SM);
    v.widgets.open.bg_fill = p.elevated;
    v.widgets.open.weak_bg_fill = p.elevated;
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text);
    style.visuals = v;
    ctx.set_style(style);
}

/// Transparent-ish panel fill used for the frosted chrome.
pub fn frosted(p: &Palette) -> Color32 {
    if p.is_light {
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0xE6)
    } else {
        Color32::from_rgba_unmultiplied(0x0D, 0x0D, 0x16, 0xEE)
    }
}

pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Soft radial glow, approximated with stacked translucent circles.
pub fn radial_glow(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    color: Color32,
    steps: usize,
) {
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let r = radius * (1.0 - t * 0.75);
        let a = (10.0 * (1.0 - t)).max(1.0) as u8;
        painter.circle_filled(center, r, with_alpha(color, a));
    }
}
