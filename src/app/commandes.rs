//! Commandes de l'onglet SYSTÈME, venues d'Oto Design : curseurs, molette et interrupteur à bascule.
//! La molette de la souris règle la commande survolée. Un défilement commencé ailleurs continue de faire défiler
//! l'onglet, même s'il amène une commande sous la souris : il ne change aucun réglage au passage.

use super::icones::caps_text;
use crate::theme::{corps, mono, rond, Pal};
use egui::{pos2, vec2, Align2, CursorIcon, EventFilter, Id, Key, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, WidgetInfo, WidgetType};

/// Ce que règle une commande : `rang` parmi `rangs` positions.
pub struct Reglage<'a> {
    /// Ne change jamais, alors que `nom` suit la langue : sinon, changer de langue lâcherait la commande.
    pub cle: &'static str,
    pub nom: &'a str,
    pub valeur: &'a str,
    pub bulle: &'a str,
    pub rang: usize,
    pub rangs: usize,
}

/// Un geste de la molette de la souris : son dernier mouvement, et la commande sur laquelle il a commencé.
#[derive(Clone, Copy, Default)]
struct Geste {
    heure: f64,
    commande: Option<Id>,
    neuf: bool,
    reste: f32,
}

/// Secondes sans molette qui séparent deux gestes.
const PAUSE: f64 = 0.25;

fn geste(ui: &Ui) -> Geste {
    ui.data(|m| m.get_temp(Id::new("geste-molette"))).unwrap_or_default()
}

fn garde_geste(ui: &Ui, g: Geste) {
    ui.data_mut(|m| m.insert_temp(Id::new("geste-molette"), g));
}

/// À appeler avant les commandes de l'onglet : retient quand un geste commence, et empêche
/// l'onglet de défiler tant que le geste appartient à une commande.
pub fn suit_molette(ui: &Ui) {
    let (heure, delta) = ui.input(|i| (i.time, i.raw_scroll_delta.y));
    let mut g = geste(ui);
    g.neuf = delta != 0.0 && heure - g.heure > PAUSE;
    if g.neuf {
        g.commande = None;
        g.reste = 0.0;
    }
    if delta != 0.0 {
        g.heure = heure;
    }
    garde_geste(ui, g);
    // un peu plus que la pause : egui étale le défilement sur les images suivantes
    if g.commande.is_some() && heure - g.heure < PAUSE + 0.15 {
        ui.ctx().input_mut(|i| i.smooth_scroll_delta.y = 0.0);
    }
}

/// Crans faits à la molette sur cette commande : +1 vers le haut. Un cran de souris vaut 40 points ;
/// le reste est oublié, sinon un cran sur trois compterait double.
fn crans(ui: &Ui, rep: &Response) -> i32 {
    const CRAN: f32 = 30.0;
    let delta = ui.input(|i| i.raw_scroll_delta.y);
    if delta == 0.0 || !rep.hovered() {
        return 0;
    }
    let mut g = geste(ui);
    if g.neuf {
        g.commande = Some(rep.id);
        ui.ctx().input_mut(|i| i.smooth_scroll_delta.y = 0.0);
    }
    if g.commande != Some(rep.id) {
        return 0;
    }
    g.reste += delta;
    let n = (g.reste / CRAN).trunc() as i32;
    if n != 0 {
        g.reste = 0.0;
    }
    garde_geste(ui, g);
    n
}

/// Le nom pour les lecteurs d'écran, la bulle, la molette de la souris et les flèches du clavier. Rend les crans à faire.
fn regle(ui: &Ui, mut rep: Response, g: &Reglage) -> (Response, i32) {
    rep = rep.on_hover_cursor(CursorIcon::Grab);
    if !rep.dragged() {
        rep = rep.on_hover_text(g.bulle);
    }
    rep.widget_info(|| {
        let mut w = WidgetInfo::slider(true, g.rang as f64, g.nom);
        w.current_text_value = Some(g.valeur.into());
        w
    });
    let tournes = crans(ui, &rep);
    if !rep.has_focus() {
        return (rep, tournes);
    }
    let fleches = EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
    ui.memory_mut(|m| m.set_focus_lock_filter(rep.id, fleches));
    let pas = ui.input(|i| {
        let n = |k| i.num_presses(k) as i32;
        n(Key::ArrowUp) + n(Key::ArrowRight) - n(Key::ArrowDown) - n(Key::ArrowLeft)
    });
    (rep, tournes + pas)
}

fn contour_focus(ui: &Ui, pal: &Pal, rep: &Response, rayon: f32) {
    if rep.has_focus() {
        ui.painter().rect_stroke(rep.rect.expand(2.0), rayon, Stroke::new(2.0, pal.accent));
    }
}

/// Crans faits en glissant. Le reste est gardé : la commande suit la main.
fn glisse(ui: &Ui, id: Id, rep: &Response, pas: f32) -> i32 {
    if !rep.dragged() {
        return 0;
    }
    let d = rep.drag_delta();
    let v = if rep.drag_started() { 0.0 } else { ui.data(|m| m.get_temp::<f32>(id)).unwrap_or(0.0) } + d.x - d.y;
    let n = (v / pas).trunc();
    ui.data_mut(|m| m.insert_temp(id, v - n * pas));
    n as i32
}

/// Molette centrée en `c`, son nom au-dessus et sa valeur dessous.
/// Un double clic la remet à `origine`. Rend la nouvelle position.
pub fn molette(ui: &Ui, pal: &Pal, c: Pos2, g: &Reglage, origine: usize) -> Option<usize> {
    const RAYON: f32 = 21.0;
    const COURONNE: f32 = 29.0;
    let id = ui.id().with(("molette", g.cle));
    let dernier = g.rangs - 1;
    let zone = Rect::from_center_size(c, Vec2::splat(COURONNE * 2.0 + 4.0));
    let (rep, pas) = regle(ui, ui.interact(zone, id, Sense::click_and_drag()), g);
    let mut rang = g.rang.min(dernier) as i32 + pas + glisse(ui, id, &rep, (160.0 / dernier as f32).clamp(8.0, 36.0));
    if rep.double_clicked() {
        rang = origine as i32;
    }
    let rang = rang.clamp(0, dernier as i32) as usize;

    let dir = |f: f32| {
        let a = (f * 270.0 - 225.0).to_radians();
        vec2(a.cos(), a.sin())
    };
    let p = ui.painter();
    for i in 0..g.rangs {
        // la couronne s'allume comme celle du volume
        let (r, encre) = if i <= rang && rang > 0 { (1.9, pal.accent) } else { (1.4, pal.line) };
        p.circle_filled(c + dir(i as f32 / dernier as f32) * COURONNE, r, encre);
    }
    let v = dir(ui.ctx().animate_value_with_time(id.with("angle"), rang as f32 / dernier as f32, 0.12));
    if !pal.dark {
        p.circle_filled(c + vec2(0.0, 2.0), RAYON, pal.key_shadow);
    }
    p.circle_filled(c, RAYON, if rep.hovered() || rep.dragged() { pal.key_down } else { pal.key });
    if pal.dark {
        p.circle_stroke(c, RAYON, Stroke::new(1.0, pal.line));
    }
    p.line_segment([c + v * 7.0, c + v * 16.0], Stroke::new(3.0, pal.ink));
    caps_text(p, c - vec2(0.0, COURONNE + 17.0), g.nom, mono(corps::ETIQUETTE), pal.dim);
    caps_text(p, c + vec2(0.0, COURONNE + 14.0), g.valeur, mono(corps::ETIQUETTE), pal.ink);
    contour_focus(ui, pal, &rep, zone.width() / 2.0);
    (rang != g.rang).then_some(rang)
}

/// Curseur entre quelques choix, un point sous chacun : son nom au-dessus à gauche, le choix en cours à droite.
/// Rend la nouvelle position.
pub fn curseur_choix(ui: &Ui, pal: &Pal, z: Rect, g: &Reglage) -> Option<usize> {
    const TOUCHE: f32 = 24.0;
    let p = ui.painter();
    let y = z.top() + 7.0;
    let v = p.text(pos2(z.right(), y), Align2::RIGHT_CENTER, g.valeur, mono(corps::ETIQUETTE), pal.ink);
    // le nom cède la place si la fenêtre est étroite
    let nom = super::elided(p, g.nom, mono(corps::ETIQUETTE), pal.dim, v.left() - z.left() - 8.0);
    p.galley(pos2(z.left(), y - nom.size().y / 2.0), nom, pal.dim);
    let z = Rect::from_min_max(pos2(z.left(), z.top() + 14.0), z.max);
    let id = ui.id().with(("curseur", g.cle));
    let dernier = g.rangs - 1;
    let y = z.top() + TOUCHE / 2.0 + 2.0;
    let (gauche, course) = (z.left() + TOUCHE / 2.0, z.width() - TOUCHE);
    let x = |rang: usize| gauche + course * rang as f32 / dernier as f32;
    let (rep, pas) = regle(ui, ui.interact(z, id, Sense::click_and_drag()), g);
    let mut rang = g.rang as i32 + pas;
    if let Some(q) = rep.interact_pointer_pos() {
        rang = ((q.x - gauche) / course * dernier as f32).round() as i32;
    }
    let rang = rang.clamp(0, dernier as i32) as usize;

    let p = ui.painter();
    p.rect(Rect::from_min_max(pos2(z.left(), y - 2.0), pos2(z.right(), y + 2.0)), 2.0, pal.key_down, Stroke::new(1.0, pal.line));
    for i in 0..g.rangs {
        let (r, encre) = if i == rang { (2.4, pal.accent) } else { (1.7, pal.dim) };
        p.circle_filled(pos2(x(i), y + TOUCHE / 2.0 + 8.0), r, encre);
    }
    let t = Rect::from_center_size(pos2(x(rang), y), Vec2::splat(TOUCHE));
    if !pal.dark {
        p.rect_filled(t.translate(vec2(0.0, 2.0)), rond::PETIT, pal.key_shadow);
    }
    let bord = if pal.dark { Stroke::new(1.0, pal.trou) } else { Stroke::NONE };
    p.rect(t, rond::PETIT, if rep.hovered() || rep.dragged() { pal.key_down } else { pal.key }, bord);
    p.line_segment([t.center() - vec2(0.0, 7.0), t.center() + vec2(0.0, 7.0)], Stroke::new(3.0, pal.ink));
    contour_focus(ui, pal, &rep, rond::MOYEN);
    (rang != g.rang).then_some(rang)
}

/// Une ligne de réglage : son nom, son état, et l'interrupteur à droite, qui découvre un point d'accent.
/// Toute la ligne se clique. Rend vrai s'il vient de changer.
pub fn bascule(ui: &mut Ui, pal: &Pal, nom: &str, etat: &str, oui: bool) -> bool {
    let (z, rep) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let rep = rep.on_hover_cursor(CursorIcon::PointingHand);
    rep.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, oui, nom));
    let f = ui.ctx().animate_bool_with_time(rep.id, oui, 0.12);
    let p = ui.painter();
    let fond = Rect::from_min_max(pos2(z.right() - 50.0, z.center().y - 12.0), pos2(z.right(), z.center().y + 12.0));
    let bord = Stroke::new(1.0, if pal.dark { pal.trou } else { pal.line });
    p.rect(fond, 12.0, if pal.dark { pal.body } else { pal.key_down }, bord);
    if oui {
        p.circle_filled(pos2(fond.left() + 12.0, fond.center().y), 3.0, pal.accent);
    }
    let t = Rect::from_min_size(fond.min + vec2(3.0 + f * 19.0, 3.0), vec2(25.0, 18.0));
    if !pal.dark {
        p.rect_filled(t.translate(vec2(0.0, 1.5)), 9.0, pal.key_shadow);
    }
    p.rect(t, 9.0, if rep.hovered() && pal.dark { pal.trou } else { pal.key }, if pal.dark { bord } else { Stroke::NONE });
    let e = p.text(pos2(fond.left() - 10.0, z.center().y), Align2::RIGHT_CENTER, etat, mono(corps::ETIQUETTE), pal.ink);
    // le nom cède la place si la fenêtre est étroite
    let g = super::elided(p, nom, mono(corps::ETIQUETTE), pal.dim, e.left() - z.left() - 10.0);
    p.galley(pos2(z.left(), z.center().y - g.size().y / 2.0), g, pal.dim);
    contour_focus(ui, pal, &rep, rond::MOYEN);
    rep.clicked()
}
