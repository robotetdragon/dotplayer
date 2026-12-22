//! Pistes, scan de dossiers et lecture des tags.

use lofty::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const AUDIO_EXT: &[&str] = &["mp3", "flac", "wav", "ogg", "oga", "m4a", "aac", "mp4", "alac", "aif", "aiff", "caf", "mka", "webm", "opus"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Source {
    Local(PathBuf),
    YouTube(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    pub source: Source,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: Option<Duration>,
}

impl Track {
    pub fn is_youtube(&self) -> bool {
        matches!(self.source, Source::YouTube(_))
    }
}

pub fn is_audio(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| AUDIO_EXT.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Lit les tags d'un fichier ; retourne aussi (disque, n° piste) pour le tri.
fn read_track(path: &Path) -> (Track, (u32, u32)) {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string();
    let mut t = Track {
        source: Source::Local(path.to_path_buf()),
        title: stem,
        artist: String::new(),
        album: String::new(),
        duration: None,
    };
    let mut order = (0, 0);
    if let Ok(f) = lofty::read_from_path(path) {
        t.duration = Some(f.properties().duration()).filter(|d| !d.is_zero());
        if let Some(tag) = f.primary_tag().or_else(|| f.first_tag()) {
            if let Some(x) = tag.title() {
                if !x.trim().is_empty() {
                    t.title = x.trim().to_string();
                }
            }
            if let Some(x) = tag.artist() {
                t.artist = x.trim().to_string();
            }
            if let Some(x) = tag.album() {
                t.album = x.trim().to_string();
            }
            order = (tag.disk().unwrap_or(0), tag.track().unwrap_or(0));
        }
    }
    if t.artist.is_empty() {
        t.artist = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
    }
    (t, order)
}

/// Morceau d'un nom pour le tri : les nombres se comparent par leur valeur.
#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Morceau {
    /// longueur sans les zéros de tête, puis chiffres : l'ordre des nombres, quelle que soit leur taille
    Nombre(usize, String),
    Texte(String),
}

/// Clé de tri « naturelle », sans tenir compte des majuscules : « 2 » avant « 10 ».
fn cle(nom: &str) -> Vec<Morceau> {
    let mut out = Vec::new();
    let mut reste = nom;
    while let Some(c) = reste.chars().next() {
        let nombre = c.is_ascii_digit();
        let fin = reste.find(|c: char| c.is_ascii_digit() != nombre).unwrap_or(reste.len());
        let (tete, suite) = reste.split_at(fin);
        out.push(if nombre {
            let n = tete.trim_start_matches('0');
            Morceau::Nombre(n.len(), n.into())
        } else {
            Morceau::Texte(tete.to_lowercase())
        });
        reste = suite;
    }
    out
}

fn cle_chemin(p: &Path) -> Vec<Vec<Morceau>> {
    p.components().map(|c| cle(&c.as_os_str().to_string_lossy())).collect()
}

/// Nombre de fils qui lisent les tags en même temps.
const LECTEURS: usize = 8;
/// Fichiers lus avant d'envoyer un lot, une fois le premier dossier envoyé.
const LOT: usize = 64;

/// Comme `scan`, mais envoie les pistes au fur et à mesure, un ou plusieurs dossiers
/// entiers à la fois, dans l'ordre : `envoie(pistes, dossiers faits, dossiers en tout)`.
/// Le premier dossier part seul, pour que la lecture commence au plus vite.
/// Les tags sont lus sur plusieurs fils.
pub fn scan_par_dossiers(root: &Path, mut envoie: impl FnMut(Vec<Track>, usize, usize)) {
    if root.is_file() {
        if is_audio(root) {
            envoie(vec![read_track(root).0], 1, 1);
        }
        return;
    }
    // d'abord la liste des fichiers, rapide : on sait combien de dossiers il y aura
    let mut dossiers: std::collections::BTreeMap<PathBuf, Vec<PathBuf>> = Default::default();
    for e in walkdir::WalkDir::new(root).follow_links(true).into_iter().filter_map(|e| e.ok()) {
        if e.file_type().is_file() && is_audio(e.path()) {
            let parent = e.path().parent().map(|p| p.to_path_buf()).unwrap_or_default();
            dossiers.entry(parent).or_default().push(e.into_path());
        }
    }
    let mut dossiers: Vec<(PathBuf, Vec<PathBuf>)> = dossiers.into_iter().collect();
    dossiers.sort_by_cached_key(|(d, _)| cle_chemin(d));
    let total = dossiers.len();
    let mut faits = 0;
    let mut lot: Vec<Vec<PathBuf>> = Vec::new();
    let mut n = 0;
    for (_, fichiers) in dossiers {
        n += fichiers.len();
        lot.push(fichiers);
        if faits == 0 || n >= LOT {
            faits += lot.len();
            envoie(lit_dossiers(std::mem::take(&mut lot)), faits, total);
            n = 0;
        }
    }
    if !lot.is_empty() {
        faits += lot.len();
        envoie(lit_dossiers(lot), faits, total);
    }
}

/// Lit les tags de plusieurs dossiers en parallèle ; chaque dossier est trié par disque, piste, nom.
fn lit_dossiers(dossiers: Vec<Vec<PathBuf>>) -> Vec<Track> {
    let fichiers: Vec<&PathBuf> = dossiers.iter().flatten().collect();
    let mut lus: Vec<Option<(Track, (u32, u32))>> = (0..fichiers.len()).map(|_| None).collect();
    let part = fichiers.len().div_ceil(LECTEURS).max(1);
    std::thread::scope(|s| {
        for (morceau, sortie) in fichiers.chunks(part).zip(lus.chunks_mut(part)) {
            s.spawn(move || {
                for (f, o) in morceau.iter().zip(sortie.iter_mut()) {
                    *o = Some(read_track(f));
                }
            });
        }
    });
    let mut lus = lus.into_iter().flatten();
    let mut out = Vec::with_capacity(fichiers.len());
    for d in &dossiers {
        let mut items: Vec<(Track, (u32, u32), Vec<Morceau>)> = d
            .iter()
            .zip(lus.by_ref())
            .map(|(p, (t, o))| (t, o, p.file_name().map(|s| cle(&s.to_string_lossy())).unwrap_or_default()))
            .collect();
        items.sort_by(|a, b| a.1.cmp(&b.1).then(a.2.cmp(&b.2)));
        out.extend(items.into_iter().map(|(t, _, _)| t));
    }
    out
}

/// Dossier d'une piste locale : ce qui fait une cassette.
pub fn dossier(t: &Track) -> Option<&Path> {
    match &t.source {
        Source::Local(p) => p.parent(),
        Source::YouTube(_) => None,
    }
}

pub fn fmt_dur(d: Option<Duration>) -> String {
    match d {
        Some(d) => {
            let s = d.as_secs();
            if s >= 3600 {
                format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
            } else {
                format!("{:02}:{:02}", s / 60, s % 60)
            }
        }
        None => "--:--".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fichier(dir: &Path, nom: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(nom), b"pas un vrai mp3").unwrap();
    }

    #[test]
    fn tri_naturel() {
        let mut v = vec!["10 Fin.mp3", "2 Suite.mp3", "01 Début.mp3", "CD10", "cd2", "Album"];
        v.sort_by_key(|n| cle(n));
        assert_eq!(v, ["01 Début.mp3", "2 Suite.mp3", "10 Fin.mp3", "Album", "cd2", "CD10"]);
        // un dossier passe avant ses sous-dossiers
        assert!(cle_chemin(Path::new("m/a")) < cle_chemin(Path::new("m/a/b")));
    }

    #[test]
    fn scan_envoie_dossier_par_dossier() {
        let base = std::env::temp_dir().join(format!("dotplayer-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        fichier(&base.join("b"), "2.mp3");
        fichier(&base.join("b"), "1.mp3");
        fichier(&base.join("a"), "x.flac");
        fichier(&base.join("a/sous"), "y.ogg");
        fichier(&base.join("a"), "note.txt");
        let mut envois = Vec::new();
        scan_par_dossiers(&base, |t, faits, total| envois.push((t.iter().map(|t| t.title.clone()).collect::<Vec<_>>(), faits, total)));
        // le premier dossier part seul, puis le reste ; ordre des dossiers, puis des noms
        assert_eq!(envois[0], (vec!["x".to_string()], 1, 3));
        assert_eq!(envois.last().unwrap().1, 3);
        let tout: Vec<String> = envois.into_iter().flat_map(|e| e.0).collect();
        assert_eq!(tout, ["x", "y", "1", "2"]);
        let _ = std::fs::remove_dir_all(&base);
    }
}
