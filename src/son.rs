//! Les clics des commandes de l'onglet SYSTÈME, fabriqués par calcul. Les mêmes que dans Oto Reader (`src/son.rs`).

use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Son {
    /// Cran léger d'une molette ou d'un curseur, un peu plus aigu vers le haut (0 à 1).
    Cran(f32),
    /// Un sélecteur ou un interrupteur tombe dans sa position.
    Position,
    Enfonce,
    Relache,
}

pub const CADENCE: u32 = 48_000;

/// Volume de 0 (coupés) à 10. L'oreille entend mal les petits écarts en haut : la courbe monte de plus en plus vite.
fn gain(volume: u8) -> f32 {
    2.0 * (volume.min(10) as f32 / 10.0).powf(1.5)
}

/// Un son : du bruit très bref pour l'attaque, puis quelques résonances vite éteintes,
/// comme une bille qui tombe dans un cran.
pub fn onde(s: Son, volume: u8, graine: u32) -> Vec<f32> {
    // (hertz, force, extinction en millisecondes)
    let (bruit, modes, ton): (f32, [(f32, f32, f32); 3], f32) = match s {
        Son::Cran(h) => (0.10, [(3400.0, 0.07, 2.2), (1750.0, 0.08, 3.5), (420.0, 0.05, 5.0)], 0.92 + 0.16 * h.clamp(0.0, 1.0)),
        Son::Position => (0.15, [(2100.0, 0.10, 3.5), (880.0, 0.15, 7.0), (190.0, 0.16, 14.0)], 1.0),
        Son::Enfonce => (0.09, [(1500.0, 0.07, 3.0), (620.0, 0.13, 6.0), (160.0, 0.16, 13.0)], 1.0),
        Son::Relache => (0.09, [(2900.0, 0.07, 2.4), (1450.0, 0.08, 4.0), (340.0, 0.05, 6.0)], 1.0),
    };
    let mut x = graine | 1;
    let mut hasard = || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    // deux clics ne sont jamais tout à fait pareils : à la suite, ils sonneraient comme une machine
    hasard();
    let ton = ton * (1.0 + 0.025 * hasard());
    let force = gain(volume) * (1.0 + 0.10 * hasard());
    let duree = modes.iter().fold(0.0_f32, |m, v| m.max(v.2)) * 7.0;
    let mut avant = 0.0;
    (0..(duree / 1000.0 * CADENCE as f32) as usize)
        .map(|i| {
            let ms = i as f32 / CADENCE as f32 * 1000.0;
            // la différence entre deux tirages ne garde que l'aigu
            let b = hasard();
            let aigu = (b - avant) * 0.5;
            avant = b;
            let corps: f32 = modes.iter().map(|&(hz, f, fin)| f * (-ms / fin).exp() * (TAU * hz * ton * ms / 1000.0).sin()).sum();
            // une fin douce : une coupure nette s'entendrait
            let fin = ((duree - ms) / 2.0).clamp(0.0, 1.0);
            (bruit * (-ms / 0.5).exp() * aigu + corps) * force * fin
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Brefs, sans saturation même à fond, muets à zéro, et sans coupure à la fin.
    #[test]
    fn clics_brefs_et_doux() {
        let haut = |o: &[f32]| o.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        for s in [Son::Cran(0.0), Son::Cran(1.0), Son::Position, Son::Enfonce, Son::Relache] {
            for graine in [1, 77, 123_456_789] {
                let o = onde(s, 6, graine);
                assert!((0.05..0.45).contains(&haut(&o)), "{s:?} {}", haut(&o));
                assert!(o.len() < 48 * 110 && o[o.len() - 1].abs() < 0.001, "{s:?}");
                assert!(haut(&onde(s, 10, graine)) < 1.0, "{s:?} sature");
                assert_eq!(haut(&onde(s, 0, graine)), 0.0);
            }
        }
    }
}
