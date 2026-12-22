//! Icônes et textes dessinés à la main : touches, menus contextuels, capitales centrées.

use crate::theme::{mono, Pal};
use egui::{pos2, vec2, Color32, Painter, Rect, Sense, Shape, Stroke, Ui};

pub fn icon_play(p: &Painter, r: Rect, c: Color32) {
    let m = r.center() + vec2(2.0, 0.0);
    p.add(Shape::convex_polygon(vec![m + vec2(-7.0, -9.0), m + vec2(9.0, 0.0), m + vec2(-7.0, 9.0)], c, Stroke::NONE));
}

pub fn icon_pause(p: &Painter, r: Rect, c: Color32) {
    let m = r.center();
    p.rect_filled(Rect::from_center_size(m - vec2(5.0, 0.0), vec2(4.5, 18.0)), 1.0, c);
    p.rect_filled(Rect::from_center_size(m + vec2(5.0, 0.0), vec2(4.5, 18.0)), 1.0, c);
}

pub fn icon_prev(p: &Painter, r: Rect, c: Color32) {
    let m = r.center();
    p.rect_filled(Rect::from_center_size(m - vec2(7.0, 0.0), vec2(3.0, 14.0)), 0.5, c);
    p.add(Shape::convex_polygon(vec![m + vec2(7.0, -7.0), m + vec2(7.0, 7.0), m + vec2(-5.0, 0.0)], c, Stroke::NONE));
}

pub fn icon_next(p: &Painter, r: Rect, c: Color32) {
    let m = r.center();
    p.rect_filled(Rect::from_center_size(m + vec2(7.0, 0.0), vec2(3.0, 14.0)), 0.5, c);
    p.add(Shape::convex_polygon(vec![m + vec2(-7.0, -7.0), m + vec2(5.0, 0.0), m + vec2(-7.0, 7.0)], c, Stroke::NONE));
}

/// Entrée de menu contextuel : grande zone cliquable, texte en capitales, survol
/// marqué par un fond et un point d'accent.
pub fn menu_item(ui: &mut Ui, text: &str, pal: &Pal) -> bool {
    let font = mono(13.0);
    let w = ui.painter().layout_no_wrap(text.to_string(), font.clone(), pal.ink).size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2((w + 48.0).max(240.0), 38.0), Sense::click());
    let p = ui.painter();
    let hot = resp.hovered();
    if hot {
        p.rect_filled(rect, 6.0, pal.key_down);
        p.circle_filled(pos2(rect.left() + 14.0, rect.center().y), 3.0, pal.accent);
    }
    let g = p.layout_no_wrap(text.to_string(), font.clone(), pal.ink);
    let pos = pos2(rect.left() + 26.0, rect.center().y - g.size().y / 2.0 + font.size * 0.12);
    p.galley(pos, g, pal.ink);
    if hot {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// Centre de l'icône d'une petite touche à LED (la LED occupe la droite).
pub fn small_icon_center(r: Rect) -> egui::Pos2 {
    r.center() - vec2(5.0, 0.0)
}

pub fn arrow_head(p: &Painter, tip: egui::Pos2, dir: egui::Vec2, c: Color32) {
    let n = vec2(-dir.y, dir.x);
    p.add(Shape::convex_polygon(vec![tip, tip - dir * 4.0 + n * 3.0, tip - dir * 4.0 - n * 3.0], c, Stroke::NONE));
}

/// Aléatoire : points dispersés, dans l'esprit de l'écran à matrice de points.
pub fn icon_shuffle(p: &Painter, r: Rect, c: Color32) {
    let m = small_icon_center(r);
    for (x, y) in [(-8.0, 3.0), (-5.0, -4.0), (-2.0, 5.0), (1.0, -1.0), (4.0, -5.0), (7.0, 2.0)] {
        p.circle_filled(m + vec2(x, y), 1.5, c);
    }
}

pub fn icon_repeat(p: &Painter, r: Rect, c: Color32, one: bool) {
    let m = small_icon_center(r);
    let s = Stroke::new(1.5, c);
    let (l, rt, t, b, k) = (m.x - 9.0, m.x + 9.0, m.y - 6.0, m.y + 6.0, 3.5);
    let arc = |cx: f32, cy: f32, a0: f32, a1: f32| -> Vec<egui::Pos2> {
        (0..=6).map(|i| {
            let a = (a0 + (a1 - a0) * i as f32 / 6.0).to_radians();
            pos2(cx + k * a.cos(), cy + k * a.sin())
        }).collect()
    };
    // deux demi-boucles ouvertes ; chaque flèche s'arrête dans l'ouverture d'un coin
    let mut top = vec![pos2(l, b - 2.0)];
    top.extend(arc(l + k, t + k, 180.0, 270.0));
    top.push(pos2(rt - 5.0, t));
    p.add(Shape::line(top, s));
    arrow_head(p, pos2(rt - 1.0, t), vec2(1.0, 0.0), c);
    let mut bot = vec![pos2(rt, t + 2.0)];
    bot.extend(arc(rt - k, b - k, 0.0, 90.0));
    bot.push(pos2(l + 5.0, b));
    p.add(Shape::line(bot, s));
    arrow_head(p, pos2(l + 1.0, b), vec2(-1.0, 0.0), c);
    if one {
        caps_text(p, m, "1", mono(9.0), c);
    }
}

/// Texte en capitales centré à l'œil : `CENTER_CENTER` centre la ligne entière
/// (jambages et interligne compris), ce qui place les capitales trop haut.
pub fn caps_text(p: &Painter, center: egui::Pos2, text: &str, font: egui::FontId, color: Color32) {
    let g = p.layout_no_wrap(text.to_string(), font.clone(), color);
    let pos = center - g.size() / 2.0 + vec2(0.0, font.size * 0.12);
    p.galley(pos, g, color);
}
