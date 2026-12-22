//! Le visualiseur à bobines : un magnétophone vu de face, dessiné en vectoriel.
//! En gros plan : les bobines sont plus grandes que l'écran, dont le cadre les coupe.
//! Tout est coté sur une grille de `LARGEUR` × `HAUTEUR`, mise à l'échelle de la zone.

use crate::theme::Pal;
use egui::{pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const LARGEUR: f32 = 236.0;
const HAUTEUR: f32 = 160.0;
/// En dessous, les bobines ne se lisent plus ; la liste cède alors sa place.
const HAUTEUR_MIN: f32 = 174.0;

/// Rayon d'une bobine et distance de son axe au milieu de l'écran.
const FLASQUE: f32 = 86.0;
const ECART: f32 = 98.0;
/// Espace au-dessus des bobines.
const HAUT: f32 = 2.0;
/// Rayons entre lesquels la flasque est ajourée.
const FENETRE: (f32, f32) = (26.0, 77.0);
/// Rayon de la bande sur une bobine vide et sur une bobine pleine.
const BANDE: (f32, f32) = (31.0, 77.0);
/// Vitesse de défilement de la bande, en unités de la grille par seconde.
const DEFILEMENT: f32 = 38.0;

/// Hauteur à donner aux bobines : celle du gros plan sur toute la largeur, si la place le permet.
pub fn hauteur(largeur: f32, place: f32) -> f32 {
    (largeur * HAUTEUR / LARGEUR).min(place).max(HAUTEUR_MIN)
}

/// Rayon de la bande sur chaque bobine selon la part de la cassette jouée. C'est la surface
/// de bande qui passe d'une bobine à l'autre à vitesse constante, pas son rayon.
pub fn rayons(avance: f32) -> [f32; 2] {
    let (vide, pleine) = (BANDE.0 * BANDE.0, BANDE.1 * BANDE.1);
    [1.0 - avance, avance].map(|part| (vide + (pleine - vide) * part.clamp(0.0, 1.0)).sqrt())
}

/// Fait tourner les bobines (angles en degrés) pendant `dt` secondes : la plus pleine va moins vite.
pub fn tourne(angles: &mut [f32; 2], rayons: [f32; 2], dt: f32) {
    for (a, r) in angles.iter_mut().zip(rayons) {
        *a = (*a - (dt * DEFILEMENT / r).to_degrees()).rem_euclid(360.0);
    }
}

struct Teintes {
    metal: Color32,
    arete: Color32,
    bande: Color32,
    spire: Color32,
    moyeu: Color32,
}

/// `zone` va du titre au bas de l'écran, d'un bord à l'autre : rien n'en sort.
pub fn dessine(p: &Painter, zone: Rect, pal: &Pal, angles: [f32; 2], rayons: [f32; 2]) {
    let k = zone.height() / HAUTEUR;
    let axes = zone.top() + (HAUT + FLASQUE) * k;
    let centres = [-ECART, ECART].map(|x| pos2(zone.center().x + x * k, axes));
    let p = &p.with_clip_rect(zone.intersect(p.clip_rect()));
    let t = Teintes {
        metal: Color32::from_rgb(0xE0, 0xE0, 0xDB),
        arete: Color32::from_rgb(0xA0, 0xA0, 0x9A),
        bande: Color32::from_rgb(0x5E, 0x42, 0x33),
        spire: Color32::from_rgb(0x7A, 0x58, 0x45),
        moyeu: Color32::from_rgb(0x20, 0x20, 0x20),
    };
    trajet(p, pos2(zone.center().x, axes), k, &t, pal, rayons);
    for n in 0..2 {
        bobine(p, centres[n], k, &t, pal, angles[n].to_radians(), rayons[n]);
    }
}

/// La bande entre les deux bobines : elle quitte la première par le bas, passe sur
/// deux galets et devant la tête de lecture, puis s'enroule sur la seconde.
fn trajet(p: &Painter, milieu: Pos2, k: f32, t: &Teintes, pal: &Pal, rayons: [f32; 2]) {
    let en = |x: f32, y: f32| milieu + vec2(x, y) * k;
    let (galet, r_galet, bas) = (23.0, 4.0, 66.0);
    // tête de lecture, posée sur la bande
    p.rect_filled(Rect::from_min_max(en(-9.0, 48.0), en(9.0, bas - 1.0)), 2.0 * k, t.arete);
    p.rect_filled(Rect::from_min_max(en(-1.0, 51.0), en(1.0, bas - 1.0)), 0.0, pal.accent);
    let bande = vec![en(-ECART, rayons[0]), en(-galet, bas), en(galet, bas), en(ECART, rayons[1])];
    p.add(Shape::line(bande, Stroke::new(2.0 * k, t.spire)));
    for x in [-galet, galet] {
        let c = en(x, bas - 1.0 - r_galet);
        p.circle_filled(c, r_galet * k, t.metal);
        p.circle_filled(c, 1.3 * k, t.moyeu);
    }
}

fn bobine(p: &Painter, c: Pos2, k: f32, t: &Teintes, pal: &Pal, phi: f32, r_bande: f32) {
    let en = |r: f32, a: f32| c + vec2(a.cos(), a.sin()) * r * k;
    let (r0, r1) = FENETRE;
    p.circle_filled(c, FLASQUE * k, t.metal);
    p.circle_stroke(c, FLASQUE * k, Stroke::new(0.8, t.arete));
    p.circle_stroke(c, (FLASQUE - 3.5) * k, Stroke::new(0.6, t.arete));
    // demi-ouverture d'une fenêtre : les trois rayons de métal gardent la même épaisseur
    let demi = |r: f32| PI / 3.0 - (12.0 / r).asin();
    for f in 0..3 {
        let centre = phi - FRAC_PI_2 + f as f32 * TAU / 3.0;
        let arc = |r: f32| (0..=20).map(move |i| en(r, centre + (i as f32 / 10.0 - 1.0) * demi(r)));
        let anneau = |a: f32, b: f32, col: Color32| {
            if b <= a {
                return;
            }
            let mut m = Mesh::default();
            // les bords d'une fenêtre sont droits : plusieurs couronnes pour les suivre
            let tours = ((b - a) / 10.0).ceil() as u32;
            for j in 0..=tours {
                arc(a + (b - a) * j as f32 / tours as f32).for_each(|q| m.colored_vertex(q, col));
            }
            for j in 0..tours {
                for i in 0..20 {
                    let v = j * 21 + i;
                    m.add_triangle(v, v + 1, v + 22);
                    m.add_triangle(v, v + 22, v + 21);
                }
            }
            p.add(Shape::mesh(m));
        };
        anneau(r0, r_bande.min(r1), t.bande);
        anneau(r_bande.max(r0), r1, pal.disp_bg);
        let mut r = r0 + 6.0;
        while r < r_bande - 1.0 {
            p.add(Shape::line(arc(r).collect(), Stroke::new(0.8, t.spire)));
            r += 5.0;
        }
        let cote = |s: f32| (0..=5).map(move |i| r0 + (r1 - r0) * i as f32 / 5.0).map(move |r| en(r, centre + s * demi(r)));
        let bord: Vec<Pos2> = arc(r1).chain(cote(1.0).rev()).chain(arc(r0).rev()).chain(cote(-1.0)).collect();
        p.add(Shape::closed_line(bord, Stroke::new(1.0, t.arete)));
    }
    // un repère d'accent sur un rayon de métal, pour voir tourner
    p.circle_filled(en(70.0, phi + PI * 7.0 / 6.0), 3.4 * k, pal.accent);
    // le moyeu et ses trois ergots
    p.circle_filled(c, 17.0 * k, t.moyeu);
    p.circle_stroke(c, 17.0 * k, Stroke::new(1.0, t.arete));
    for e in 0..3 {
        let a = phi + e as f32 * TAU / 3.0;
        p.line_segment([en(6.0, a), en(13.0, a)], Stroke::new(3.0 * k, t.metal));
    }
    p.circle_filled(c, 4.0 * k, t.metal);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_bande_passe_d_une_bobine_a_l_autre() {
        assert_eq!(rayons(0.0), [BANDE.1, BANDE.0]);
        assert_eq!(rayons(1.0), [BANDE.0, BANDE.1]);
        let [a, b] = rayons(0.5);
        assert!((a - b).abs() < 1e-3);
        // la surface de bande est la même tout du long
        let surface = |[a, b]: [f32; 2]| a * a + b * b;
        assert!((surface(rayons(0.0)) - surface(rayons(0.3))).abs() < 0.1);
    }

    #[test]
    fn hauteur_selon_la_place() {
        assert_eq!(hauteur(LARGEUR * 2.0, 1000.0), HAUTEUR * 2.0);
        assert_eq!(hauteur(LARGEUR * 2.0, 200.0), 200.0);
        assert_eq!(hauteur(LARGEUR, 20.0), HAUTEUR_MIN);
        // plus larges que l'écran : le cadre les coupe toujours
        assert!(2.0 * (ECART + FLASQUE) > LARGEUR);
        assert!(HAUT + 2.0 * FLASQUE > HAUTEUR);
    }
}
