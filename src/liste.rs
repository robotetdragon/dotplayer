//! La file de lecture et son découpage en cassettes.

use crate::library::{self, Track};
use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

/// La file. Elle se lit comme une tranche de pistes ; toute modification passe par
/// `modifie`, ce qui invalide le découpage en cassettes et signale qu'il faut l'écrire.
#[derive(Default)]
pub struct Liste {
    pistes: Vec<Track>,
    /// découpage gardé d'une image à l'autre : le refaire 60 fois par seconde se sentait
    vue: OnceCell<Rc<Vue>>,
    a_ecrire: bool,
}

/// Ce qui se déduit de la file.
pub struct Vue {
    pub cassettes: Vec<Cassette>,
    pub duree: Duration,
}

impl Vue {
    /// Rang de la cassette qui contient la piste `i`.
    pub fn cassette_de(&self, i: usize) -> Option<usize> {
        let k = self.cassettes.partition_point(|c| c.fin <= i);
        (k < self.cassettes.len()).then_some(k)
    }
}

impl std::ops::Deref for Liste {
    type Target = [Track];
    fn deref(&self) -> &[Track] {
        &self.pistes
    }
}

impl Liste {
    /// `ecrite` : la file vient de la sauvegarde telle quelle, inutile de la réécrire.
    pub fn new(pistes: Vec<Track>, ecrite: bool) -> Self {
        Self { pistes, vue: OnceCell::new(), a_ecrire: !ecrite }
    }

    pub fn modifie(&mut self) -> &mut Vec<Track> {
        self.vue.take();
        self.a_ecrire = true;
        &mut self.pistes
    }

    pub fn vue(&self) -> Rc<Vue> {
        self.vue
            .get_or_init(|| Rc::new(Vue { cassettes: cassettes(&self.pistes), duree: self.pistes.iter().filter_map(|t| t.duration).sum() }))
            .clone()
    }

    /// Les pistes, si elles ont changé depuis le dernier appel.
    pub fn a_ecrire(&mut self) -> Option<&Vec<Track>> {
        std::mem::take(&mut self.a_ecrire).then_some(&self.pistes)
    }
}

/// Nouveau rang de la piste `i` quand celle de rang `de` est retirée puis réinsérée au rang `a`.
pub fn rang_apres_deplacement(i: usize, de: usize, a: usize) -> usize {
    if i == de {
        return a;
    }
    let i = if de < i { i - 1 } else { i };
    if a <= i { i + 1 } else { i }
}

/// Une cassette : les pistes d'un même dossier qui se suivent dans la file.
/// Les pistes YouTube forment des cassettes sans dossier, montrées comme de simples pistes.
#[derive(Debug, PartialEq)]
pub struct Cassette {
    pub debut: usize,
    pub fin: usize,
    pub dossier: Option<PathBuf>,
    pub titre: String,
    pub artiste: String,
    pub duree: Duration,
}

/// Nom d'une cassette sans tag d'album : celui du dossier, précédé du dossier parent
/// quand il ne dit rien seul (« CD1 », « Disc 2 », « Disque 1 »…).
fn nom_de_dossier(d: &Path) -> String {
    let nom = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let bas = nom.to_lowercase();
    let generique = ["cd", "disc", "disk", "disque", "dvd", "vol", "volume", "face", "side"].iter().any(|m| {
        bas.strip_prefix(m).is_some_and(|r| {
            let r = r.trim_start_matches([' ', '.', '_', '-']);
            !r.is_empty() && r.chars().all(|c| c.is_ascii_alphanumeric()) && r.len() <= 2
        })
    });
    match d.parent().and_then(|p| p.file_name()) {
        Some(p) if generique => format!("{} — {}", p.to_string_lossy(), nom),
        _ => nom,
    }
}

fn cassettes(queue: &[Track]) -> Vec<Cassette> {
    let mut out: Vec<Cassette> = Vec::new();
    for (i, t) in queue.iter().enumerate() {
        let d = library::dossier(t);
        match out.last_mut() {
            Some(c) if c.dossier.as_deref() == d => {
                c.fin = i + 1;
                c.duree += t.duration.unwrap_or_default();
            }
            _ => {
                let nom = d.map(nom_de_dossier).unwrap_or_else(|| "YOUTUBE".into());
                // sans tag, l'artiste est déjà le nom du dossier : inutile de le répéter
                let sans_tag = d.and_then(|d| d.file_name()).is_some_and(|n| n.to_string_lossy() == t.artist);
                out.push(Cassette {
                    debut: i,
                    fin: i + 1,
                    dossier: d.map(|d| d.to_path_buf()),
                    titre: if t.album.is_empty() { nom } else { t.album.clone() },
                    artiste: if sans_tag { String::new() } else { t.artist.clone() },
                    duree: t.duration.unwrap_or_default(),
                });
            }
        }
    }
    // deux cassettes du même album (disque 1, disque 2…) : on ajoute le nom du dossier
    let mut titres: HashMap<String, usize> = HashMap::new();
    for c in &out {
        *titres.entry(c.titre.clone()).or_default() += 1;
    }
    for c in out.iter_mut() {
        if titres[&c.titre] > 1 {
            if let Some(n) = c.dossier.as_deref().and_then(|d| d.file_name()) {
                let n = n.to_string_lossy();
                if n != c.titre {
                    c.titre = format!("{} — {}", c.titre, n);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Source;

    fn piste(chemin: &str, album: &str, s: u64) -> Track {
        Track { source: Source::Local(PathBuf::from(chemin)), title: "t".into(), artist: "A".into(), album: album.into(), duration: Some(Duration::from_secs(s)) }
    }

    #[test]
    fn une_cassette_par_dossier() {
        let yt = Track { source: Source::YouTube("x".into()), title: "y".into(), artist: String::new(), album: String::new(), duration: None };
        let q = vec![
            piste("m/live/cd1/1.mp3", "Live", 60),
            piste("m/live/cd1/2.mp3", "Live", 30),
            piste("m/live/cd2/1.mp3", "Live", 10),
            piste("m/hiver/1.mp3", "", 5),
            yt.clone(),
            yt,
            piste("m/hiver/2.mp3", "", 5),
        ];
        let c = cassettes(&q);
        let resume: Vec<(usize, usize, &str)> = c.iter().map(|c| (c.debut, c.fin, c.titre.as_str())).collect();
        // même album en deux dossiers : le nom du dossier les distingue ; sans album, le nom du dossier ;
        // un dossier qui revient plus loin dans la file fait une autre cassette
        assert_eq!(resume, [(0, 2, "Live — cd1"), (2, 3, "Live — cd2"), (3, 4, "hiver"), (4, 6, "YOUTUBE"), (6, 7, "hiver")]);
        assert_eq!(c[0].duree, Duration::from_secs(90));
        assert_eq!(c[3].dossier, None);
    }

    #[test]
    fn noms_de_dossier() {
        let n = |p: &str| nom_de_dossier(Path::new(p));
        assert_eq!(n("m/Live 1998/cd1"), "Live 1998 — cd1");
        assert_eq!(n("m/Live 1998/Disc 2"), "Live 1998 — Disc 2");
        assert_eq!(n("m/Live 1998/Disque_A"), "Live 1998 — Disque_A");
        assert_eq!(n("m/Compilation hiver"), "Compilation hiver");
        // un vrai nom qui commence par « cd » ou « vol » reste tel quel
        assert_eq!(n("m/Cdrom Songs"), "Cdrom Songs");
        assert_eq!(n("m/Volcano"), "Volcano");
    }

    #[test]
    fn deplacements() {
        for de in 0..5 {
            for a in 0..5 {
                let mut v = vec![0, 1, 2, 3, 4];
                let x = v.remove(de);
                v.insert(a, x);
                for i in 0..5 {
                    assert_eq!(v[rang_apres_deplacement(i, de, a)], i, "{i} : {de} vers {a}");
                }
            }
        }
    }

    #[test]
    fn la_vue_suit_les_modifications() {
        let mut l = Liste::new(vec![piste("a/1.mp3", "", 5), piste("b/1.mp3", "", 5)], true);
        assert!(l.a_ecrire().is_none());
        assert_eq!(l.vue().cassettes.len(), 2);
        l.modifie().push(piste("c/1.mp3", "", 7));
        assert_eq!((l.vue().cassettes.len(), l.vue().duree), (3, Duration::from_secs(17)));
        assert_eq!((l.vue().cassette_de(2), l.vue().cassette_de(3)), (Some(2), None));
        assert!(l.a_ecrire().is_some() && l.a_ecrire().is_none());
    }
}
