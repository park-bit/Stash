//! Hand-drawn vector icons so the desktop build keeps a crisp, consistent
//! icon language without shipping an icon font.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    Next,
    Prev,
    Shuffle,
    Repeat,
    RepeatOne,
    Search,
    Plus,
    Close,
    ChevronDown,
    ChevronRight,
    ChevronLeft,
    Home,
    Library,
    Settings,
    Heart,
    HeartFilled,
    More,
    Volume,
    Queue,
    Folder,
    Music,
    Check,
    Minus,
    Clock,
    Shield,
}

fn p(rect: Rect, x: f32, y: f32) -> Pos2 {
    Pos2::new(
        rect.left() + rect.width() * x,
        rect.top() + rect.height() * y,
    )
}

fn line(painter: &egui::Painter, rect: Rect, pts: &[(f32, f32)], stroke: Stroke) {
    let points: Vec<Pos2> = pts.iter().map(|(x, y)| p(rect, *x, *y)).collect();
    painter.add(egui::Shape::line(points, stroke));
}

fn tri(painter: &egui::Painter, rect: Rect, pts: [(f32, f32); 3], color: Color32) {
    let points: Vec<Pos2> = pts.iter().map(|(x, y)| p(rect, *x, *y)).collect();
    painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
}

fn arc(
    painter: &egui::Painter,
    rect: Rect,
    center: Pos2,
    radius: f32,
    start: f32,
    end: f32,
    stroke: Stroke,
) {
    let n = 18;
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = start + (end - start) * (i as f32 / n as f32);
        pts.push(Pos2::new(
            center.x + radius * t.cos(),
            center.y + radius * t.sin(),
        ));
    }
    let _ = rect;
    painter.add(egui::Shape::line(pts, stroke));
}

pub fn draw(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height());
    let stroke = Stroke::new((s * 0.075).clamp(1.4, 2.4), color);
    match icon {
        Icon::Play => tri(
            painter,
            rect,
            [(0.33, 0.17), (0.33, 0.83), (0.85, 0.5)],
            color,
        ),
        Icon::Pause => {
            painter.rect_filled(
                Rect::from_min_max(p(rect, 0.29, 0.2), p(rect, 0.43, 0.8)),
                0.0,
                color,
            );
            painter.rect_filled(
                Rect::from_min_max(p(rect, 0.57, 0.2), p(rect, 0.71, 0.8)),
                0.0,
                color,
            );
        }
        Icon::Next => {
            tri(
                painter,
                rect,
                [(0.16, 0.19), (0.16, 0.81), (0.64, 0.5)],
                color,
            );
            painter.rect_filled(
                Rect::from_min_max(p(rect, 0.68, 0.2), p(rect, 0.8, 0.8)),
                0.0,
                color,
            );
        }
        Icon::Prev => {
            tri(
                painter,
                rect,
                [(0.84, 0.19), (0.84, 0.81), (0.36, 0.5)],
                color,
            );
            painter.rect_filled(
                Rect::from_min_max(p(rect, 0.2, 0.2), p(rect, 0.32, 0.8)),
                0.0,
                color,
            );
        }
        Icon::Shuffle => {
            line(
                painter,
                rect,
                &[(0.1, 0.74), (0.3, 0.74), (0.7, 0.26), (0.84, 0.26)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.1, 0.26), (0.3, 0.26), (0.7, 0.74), (0.84, 0.74)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.73, 0.15), (0.87, 0.26), (0.73, 0.37)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.73, 0.63), (0.87, 0.74), (0.73, 0.85)],
                stroke,
            );
        }
        Icon::Repeat => {
            line(
                painter,
                rect,
                &[(0.24, 0.32), (0.76, 0.32), (0.76, 0.5)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.76, 0.68), (0.24, 0.68), (0.24, 0.5)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.65, 0.21), (0.77, 0.32), (0.65, 0.43)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.35, 0.57), (0.23, 0.68), (0.35, 0.79)],
                stroke,
            );
        }
        Icon::RepeatOne => {
            line(
                painter,
                rect,
                &[(0.24, 0.28), (0.76, 0.28), (0.76, 0.46)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.76, 0.72), (0.24, 0.72), (0.24, 0.54)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.65, 0.17), (0.77, 0.28), (0.65, 0.39)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.35, 0.61), (0.23, 0.72), (0.35, 0.83)],
                stroke,
            );
            painter.text(
                p(rect, 0.5, 0.5),
                egui::Align2::CENTER_CENTER,
                "1",
                egui::FontId::new(s * 0.3, egui::FontFamily::Proportional),
                color,
            );
        }
        Icon::Search => {
            let c = p(rect, 0.43, 0.43);
            painter.circle_stroke(c, s * 0.26, stroke);
            line(painter, rect, &[(0.63, 0.63), (0.86, 0.86)], stroke);
        }
        Icon::Plus => {
            line(painter, rect, &[(0.5, 0.2), (0.5, 0.8)], stroke);
            line(painter, rect, &[(0.2, 0.5), (0.8, 0.5)], stroke);
        }
        Icon::Close => {
            line(painter, rect, &[(0.24, 0.24), (0.76, 0.76)], stroke);
            line(painter, rect, &[(0.76, 0.24), (0.24, 0.76)], stroke);
        }
        Icon::ChevronDown => {
            line(
                painter,
                rect,
                &[(0.24, 0.38), (0.5, 0.64), (0.76, 0.38)],
                stroke,
            );
        }
        Icon::ChevronRight => {
            line(
                painter,
                rect,
                &[(0.38, 0.22), (0.64, 0.5), (0.38, 0.78)],
                stroke,
            );
        }
        Icon::ChevronLeft => {
            line(
                painter,
                rect,
                &[(0.62, 0.22), (0.36, 0.5), (0.62, 0.78)],
                stroke,
            );
        }
        Icon::Home => {
            line(
                painter,
                rect,
                &[(0.13, 0.5), (0.5, 0.15), (0.87, 0.5)],
                stroke,
            );
            line(
                painter,
                rect,
                &[(0.22, 0.44), (0.22, 0.86), (0.78, 0.86), (0.78, 0.44)],
                stroke,
            );
            line(painter, rect, &[(0.42, 0.86), (0.42, 0.62)], stroke);
        }
        Icon::Library => {
            painter.rect_stroke(
                Rect::from_min_max(p(rect, 0.13, 0.3), p(rect, 0.53, 0.86)),
                egui::Rounding::same(1.0),
                stroke,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(rect, 0.35, 0.16), p(rect, 0.74, 0.72)),
                egui::Rounding::same(1.0),
                stroke,
            );
            line(painter, rect, &[(0.45, 0.28), (0.64, 0.28)], stroke);
            line(painter, rect, &[(0.45, 0.38), (0.64, 0.38)], stroke);
        }
        Icon::Settings => {
            let c = p(rect, 0.5, 0.5);
            painter.circle_stroke(c, s * 0.16, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let inner = Vec2::new(a.cos(), a.sin()) * s * 0.27;
                let outer = Vec2::new(a.cos(), a.sin()) * s * 0.39;
                painter.line_segment([c + inner, c + outer], stroke);
            }
            painter.circle_stroke(p(rect, 0.5, 0.5), s * 0.34, stroke);
        }
        Icon::Heart | Icon::HeartFilled => {
            let fill = matches!(icon, Icon::HeartFilled);
            let col = if fill { color } else { Color32::TRANSPARENT };
            let l = p(rect, 0.31, 0.33);
            let r = p(rect, 0.69, 0.33);
            painter.circle_filled(l, s * 0.17, col);
            painter.circle_filled(r, s * 0.17, col);
            tri(painter, rect, [(0.15, 0.4), (0.85, 0.4), (0.5, 0.87)], col);
            if !fill {
                let pts = vec![
                    p(rect, 0.5, 0.85),
                    p(rect, 0.17, 0.48),
                    p(rect, 0.17, 0.34),
                    p(rect, 0.3, 0.18),
                    p(rect, 0.42, 0.2),
                    p(rect, 0.5, 0.3),
                    p(rect, 0.58, 0.2),
                    p(rect, 0.7, 0.18),
                    p(rect, 0.83, 0.34),
                    p(rect, 0.83, 0.48),
                ];
                painter.add(egui::Shape::closed_line(pts, stroke));
            }
        }
        Icon::More => {
            for i in 0..3 {
                painter.circle_filled(p(rect, 0.5, 0.25 + i as f32 * 0.25), s * 0.055, color);
            }
        }
        Icon::Volume => {
            tri(
                painter,
                rect,
                [(0.16, 0.4), (0.34, 0.4), (0.5, 0.22)],
                color,
            );
            painter.rect_filled(
                Rect::from_min_max(p(rect, 0.16, 0.4), p(rect, 0.5, 0.6)),
                0.0,
                color,
            );
            tri(
                painter,
                rect,
                [(0.5, 0.22), (0.5, 0.78), (0.34, 0.6)],
                color,
            );
            let c = p(rect, 0.52, 0.5);
            arc(painter, rect, c, s * 0.2, -0.7, 0.7, stroke);
            arc(painter, rect, c, s * 0.32, -0.7, 0.7, stroke);
        }
        Icon::Queue => {
            line(painter, rect, &[(0.18, 0.3), (0.6, 0.3)], stroke);
            line(painter, rect, &[(0.18, 0.5), (0.6, 0.5)], stroke);
            line(painter, rect, &[(0.18, 0.7), (0.4, 0.7)], stroke);
            tri(
                painter,
                rect,
                [(0.62, 0.6), (0.62, 0.84), (0.84, 0.72)],
                color,
            );
        }
        Icon::Folder => {
            let pts = vec![
                p(rect, 0.12, 0.26),
                p(rect, 0.42, 0.26),
                p(rect, 0.5, 0.36),
                p(rect, 0.88, 0.36),
                p(rect, 0.88, 0.8),
                p(rect, 0.12, 0.8),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
        Icon::Music => {
            painter.circle_filled(p(rect, 0.32, 0.76), s * 0.12, color);
            painter.circle_filled(p(rect, 0.68, 0.68), s * 0.12, color);
            painter.rect_filled(
                Rect::from_min_max(p(rect, 0.41, 0.2), p(rect, 0.46, 0.76)),
                0.0,
                color,
            );
            painter.rect_filled(
                Rect::from_min_max(p(rect, 0.77, 0.12), p(rect, 0.82, 0.68)),
                0.0,
                color,
            );
            line(painter, rect, &[(0.42, 0.2), (0.8, 0.12)], stroke);
        }
        Icon::Check => {
            line(
                painter,
                rect,
                &[(0.18, 0.52), (0.42, 0.76), (0.84, 0.26)],
                stroke,
            );
        }
        Icon::Minus => {
            line(painter, rect, &[(0.2, 0.5), (0.8, 0.5)], stroke);
        }
        Icon::Clock => {
            painter.circle_stroke(p(rect, 0.5, 0.5), s * 0.34, stroke);
            line(
                painter,
                rect,
                &[(0.5, 0.3), (0.5, 0.52), (0.68, 0.62)],
                stroke,
            );
        }
        Icon::Shield => {
            let pts = vec![
                p(rect, 0.5, 0.12),
                p(rect, 0.84, 0.27),
                p(rect, 0.8, 0.62),
                p(rect, 0.5, 0.88),
                p(rect, 0.2, 0.62),
                p(rect, 0.16, 0.27),
            ];
            painter.add(egui::Shape::closed_line(pts, stroke));
            line(
                painter,
                rect,
                &[(0.36, 0.48), (0.47, 0.6), (0.66, 0.38)],
                stroke,
            );
        }
    }
}

/// A square icon-only button. Returns the click response.
#[allow(dead_code)]
pub fn button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    color: Color32,
    hover: Color32,
    tooltip: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size + 14.0), egui::Sense::click());
    let resp = response
        .on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter().circle_filled(rect.center(), size * 0.7, hover);
        }
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size));
        draw(ui.painter(), icon_rect, icon, color);
    }
    resp
}
