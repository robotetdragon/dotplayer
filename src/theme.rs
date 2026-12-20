//! Trois palettes : « CLAIR » (gris boîtier + orange), « SOMBRE » (noir, blanc, rouge)
//! et « PHOSPHORE » (ardoise, écran vert phosphore). La couleur d'accent peut être remplacée.

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, TextStyle};

#[derive(Clone, Copy)]
pub struct Pal {
    pub dark: bool,
    pub body: Color32,
    pub panel: Color32,
    pub key: Color32,
    pub key_shadow: Color32,
    pub key_down: Color32,
    pub ink: Color32,
    pub dim: Color32,
    pub line: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub disp_bg: Color32,
    pub dot_on: Color32,
    pub dot_off: Color32,
    pub dot_dim: Color32,
}

const fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

pub const CLAIR: Pal = Pal {
    dark: false,
    body: hex(0xE9E9E6),
    panel: hex(0xF4F4F1),
    key: hex(0xFAFAF8),
    key_shadow: hex(0xC4C4BF),
    key_down: hex(0xE2E2DE),
    ink: hex(0x141414),
    dim: hex(0x8C8C86),
    line: hex(0xD2D2CD),
    accent: hex(0xFF4F00),
    on_accent: hex(0xFFFFFF),
    disp_bg: hex(0x121212),
    dot_on: hex(0xF0F0EA),
    dot_off: hex(0x232323),
    dot_dim: hex(0x6E6E6A),
};

pub const SOMBRE: Pal = Pal {
    dark: true,
    body: hex(0x000000),
    panel: hex(0x0B0B0B),
    key: hex(0x1A1A1A),
    key_shadow: hex(0x000000),
    key_down: hex(0x2A2A2A),
    ink: hex(0xF4F4F4),
    dim: hex(0x7C7C7C),
    line: hex(0x262626),
    accent: hex(0xD71921),
    on_accent: hex(0xFFFFFF),
    disp_bg: hex(0x000000),
    dot_on: hex(0xFFFFFF),
    dot_off: hex(0x161616),
    dot_dim: hex(0x5A5A5A),
};

pub const PHOSPHORE: Pal = Pal {
    dark: true,
    body: hex(0x1B211E),
    panel: hex(0x222925),
    key: hex(0x2B332E),
    key_shadow: hex(0x0E1210),
    key_down: hex(0x36403A),
    ink: hex(0xE2EEE5),
    dim: hex(0x7D8E83),
    line: hex(0x36403A),
    accent: hex(0x3DDC84),
    on_accent: hex(0x08130C),
    disp_bg: hex(0x040705),
    dot_on: hex(0x8CFFAE),
    dot_off: hex(0x0D1911),
    dot_dim: hex(0x2E6B44),
};

pub const THEMES: [(&str, &Pal); 3] = [("CLAIR", &CLAIR), ("SOMBRE", &SOMBRE), ("PHOSPHORE", &PHOSPHORE)];

/// Accents proposés (en plus de celui du thème).
pub const ACCENTS: [u32; 7] = [0xFF4F00, 0xD71921, 0xFFC700, 0x3DDC84, 0x2F6BFF, 0xFF4FA3, 0x8B5CF6];

/// Palette du thème `idx`, avec l'accent remplacé si demandé.
pub fn palette(idx: usize, accent: Option<[u8; 3]>) -> Pal {
    let mut p = *THEMES[idx.min(THEMES.len() - 1)].1;
    if let Some([r, g, b]) = accent {
        p.accent = Color32::from_rgb(r, g, b);
        // texte lisible sur l'accent : noir si l'accent est clair
        let lum = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
        p.on_accent = if lum > 150.0 { hex(0x111111) } else { hex(0xFFFFFF) };
    }
    p
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}
pub fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into()) + r"\Fonts\";
    let mut add = |name: &str, file: &str, fam: FontFamily, front: bool| {
        if let Ok(bytes) = std::fs::read(format!("{}{}", dir, file)) {
            fonts.font_data.insert(name.into(), FontData::from_owned(bytes));
            let list = fonts.families.get_mut(&fam).unwrap();
            if front {
                list.insert(0, name.into());
            } else {
                list.push(name.into());
            }
        }
    };
    // Bahnschrift (DIN) : une typo d'appareil, présente dans Windows.
    add("bahn", "bahnschrift.ttf", FontFamily::Proportional, true);
    add("consolas", "consola.ttf", FontFamily::Monospace, true);
    // Repli pour les titres japonais / chinois / coréens / symboles.
    add("symbols", "seguisym.ttf", FontFamily::Proportional, false);
    add("cjk", "msyh.ttc", FontFamily::Proportional, false);
    add("symbols_m", "seguisym.ttf", FontFamily::Monospace, false);
    ctx.set_fonts(fonts);

    ctx.style_mut(|s| {
        s.text_styles = [
            (TextStyle::Heading, sans(20.0)),
            (TextStyle::Body, sans(14.0)),
            (TextStyle::Button, mono(11.5)),
            (TextStyle::Small, sans(11.0)),
            (TextStyle::Monospace, mono(12.0)),
        ]
        .into();
        s.spacing.menu_margin = egui::Margin::same(6.0);
        s.spacing.item_spacing.y = 2.0;
    });
}

pub fn apply(ctx: &egui::Context, p: &Pal) {
    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.body;
    v.window_fill = p.panel;
    v.extreme_bg_color = p.panel;
    v.faint_bg_color = p.panel;
    v.override_text_color = Some(p.ink);
    v.selection.bg_fill = p.accent;
    v.selection.stroke = egui::Stroke::new(1.0, p.on_accent);
    v.hyperlink_color = p.accent;
    v.window_stroke = egui::Stroke::new(1.0, p.line);
    v.window_rounding = egui::Rounding::same(10.0);
    v.menu_rounding = egui::Rounding::same(8.0);
    v.popup_shadow = egui::epaint::Shadow { offset: egui::vec2(0.0, 6.0), blur: 18.0, spread: 0.0, color: Color32::from_black_alpha(60) };
    v.text_cursor.stroke = egui::Stroke::new(2.0, p.accent);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open, &mut v.widgets.noninteractive] {
        w.rounding = egui::Rounding::same(6.0);
        w.fg_stroke.color = p.ink;
        w.bg_stroke = egui::Stroke::new(1.0, p.line);
    }
    v.widgets.noninteractive.bg_fill = p.panel;
    v.widgets.inactive.bg_fill = p.key;
    v.widgets.inactive.weak_bg_fill = p.key;
    v.widgets.hovered.bg_fill = p.key_down;
    v.widgets.hovered.weak_bg_fill = p.key_down;
    v.widgets.active.bg_fill = p.accent;
    v.widgets.active.weak_bg_fill = p.accent;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, p.ink);
    ctx.set_visuals(v);
}
