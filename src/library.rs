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

/// Dossier → pistes (récursif), triées par dossier puis disque/piste/nom.
/// Un fichier seul est aussi accepté.
pub fn scan(paths: &[PathBuf]) -> Vec<Track> {
    let mut out = Vec::new();
    for root in paths {
        if root.is_file() {
            if is_audio(root) {
                out.push(read_track(root).0);
            }
            continue;
        }
        let mut items: Vec<(PathBuf, Track, (u32, u32))> = walkdir::WalkDir::new(root)
            .follow_links(true)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file() && is_audio(e.path()))
            .map(|e| {
                let (t, o) = read_track(e.path());
                (e.path().parent().map(|p| p.to_path_buf()).unwrap_or_default(), t, o)
            })
            .collect();
        items.sort_by(|a, b| {
            let fa = match &a.1.source { Source::Local(p) => p.file_name().map(|s| s.to_ascii_lowercase()), _ => None };
            let fb = match &b.1.source { Source::Local(p) => p.file_name().map(|s| s.to_ascii_lowercase()), _ => None };
            a.0.cmp(&b.0).then(a.2.cmp(&b.2)).then(fa.cmp(&fb))
        });
        out.extend(items.into_iter().map(|(_, t, _)| t));
    }
    out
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
