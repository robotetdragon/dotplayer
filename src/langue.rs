//! La langue de l'appli. Le texte français sert de clé ; ce qui manque s'affiche en français.

use crate::textes::TEXTES;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Langue {
    Fr,
    En,
    Es,
    De,
}

impl Langue {
    pub const TOUTES: [(Self, &'static str); 4] = [(Self::Fr, "Français"), (Self::En, "English"), (Self::Es, "Español"), (Self::De, "Deutsch")];

    pub fn code(self) -> &'static str {
        ["fr", "en", "es", "de"][self as usize]
    }

    /// Celle du système, ou l'anglais s'il parle une autre langue.
    pub fn du_systeme() -> Self {
        Self::depuis(&crate::os::langue())
    }

    fn depuis(code: &str) -> Self {
        let debut = code.get(..2).unwrap_or_default().to_lowercase();
        Self::TOUTES.iter().map(|(l, _)| *l).find(|l| l.code() == debut).unwrap_or(Self::En)
    }
}

static COURANTE: AtomicU8 = AtomicU8::new(0);

pub fn choisit(l: Option<Langue>) {
    COURANTE.store(l.unwrap_or_else(Langue::du_systeme) as u8, Ordering::Relaxed);
}

pub fn courante() -> Langue {
    Langue::TOUTES[COURANTE.load(Ordering::Relaxed) as usize].0
}

pub fn tr(fr: &'static str) -> &'static str {
    dans(courante(), fr).unwrap_or(fr)
}

/// Dans une langue précise, sans toucher au réglage.
pub fn tr_en(l: Langue, fr: &'static str) -> &'static str {
    dans(l, fr).unwrap_or(fr)
}

fn dans(l: Langue, fr: &str) -> Option<&'static str> {
    static INDEX: OnceLock<HashMap<&'static str, &'static [&'static str; 4]>> = OnceLock::new();
    INDEX.get_or_init(|| TEXTES.iter().map(|x| (x[0], x)).collect()).get(fr).map(|x| x[l as usize])
}

/// Comme `format!`, avec un texte traduit. Les valeurs remplacent les `{}` dans l'ordre.
#[macro_export]
macro_rules! f {
    ($fr:literal $(, $v:expr)* $(,)?) => {
        $crate::langue::remplit($crate::langue::tr($fr), &[$(&$v as &dyn std::fmt::Display),*])
    };
}

pub fn remplit(modele: &str, valeurs: &[&dyn Display]) -> String {
    let mut s = String::new();
    for (i, bout) in modele.split("{}").enumerate() {
        if i > 0 {
            if let Some(v) = valeurs.get(i - 1) {
                s += &v.to_string();
            }
        }
        s += bout;
    }
    s
}



#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memes_valeurs_partout() {
        let mut vus = std::collections::HashSet::new();
        for x in TEXTES {
            assert!(vus.insert(x[0]), "en double : {}", x[0]);
            for t in x {
                assert!(!t.is_empty() && t.matches("{}").count() == x[0].matches("{}").count(), "{x:?}");
                assert!(t.matches('{').count() == t.matches("{}").count(), "{x:?}");
            }
        }
    }

    /// Un texte passé à `tr("…")` ou `f!("…")` sans traduction resterait en français sans prévenir.
    #[test]
    fn tout_est_traduit() {
        let mut dossiers = vec![std::path::PathBuf::from("src")];
        let mut n = 0;
        while let Some(d) = dossiers.pop() {
            for e in std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()) {
                if e.is_dir() {
                    dossiers.push(e);
                    continue;
                }
                if e.ends_with("langue.rs") {
                    continue;
                }
                let s = std::fs::read_to_string(&e).unwrap();
                for debut in ["tr(\"", "f!(\""] {
                    for (i, _) in s.match_indices(debut) {
                        if s[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                            continue;
                        }
                        let fr = s[i + debut.len()..].split('"').next().unwrap();
                        assert!(dans(Langue::En, fr).is_some(), "{} : {fr}", e.display());
                        n += 1;
                    }
                }
            }
        }
        assert!(n > 100, "{n}");
    }

    #[test]
    fn noms_traduits_a_l_affichage() {
        let noms = crate::hotkeys::ACTIONS.iter().chain(crate::theme::THEMES.iter().map(|(n, _)| n));
        for n in noms {
            assert!(dans(Langue::En, n).is_some(), "{n}");
        }
    }

    #[test]
    fn langues() {
        assert_eq!(Langue::depuis("de_AT.UTF-8"), Langue::De);
        assert_eq!(Langue::depuis("FR-ca"), Langue::Fr);
        assert_eq!(Langue::depuis("ja"), Langue::En);
        assert_eq!(Langue::depuis("C"), Langue::En);
    }
}
