//! Recherche et résolution de flux YouTube via yt-dlp (exécutable externe).

use crate::f;
use crate::langue::tr;
use crate::library::{Source, Track};
use crate::pipe_stream::PipeStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// yt-dlp à côté de l'exe, sinon celui du PATH.
fn ytdlp() -> Command {
    let local = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("yt-dlp.exe")))
        .filter(|p| p.exists());
    let mut c = Command::new(local.unwrap_or_else(|| PathBuf::from("yt-dlp")));
    use std::os::windows::process::CommandExt;
    c.creation_flags(CREATE_NO_WINDOW);
    c.arg("--no-warnings").arg("--ignore-config");
    c
}

pub fn version() -> Option<String> {
    let out = ytdlp().arg("--version").output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// `yt-dlp -U` : met yt-dlp à jour (version autonome téléchargée depuis GitHub).
/// Renvoie un résumé court pour l'interface.
pub fn self_update() -> Result<String, String> {
    let out = ytdlp().arg("-U").output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            tr("yt-dlp introuvable").to_string()
        } else {
            e.to_string()
        }
    })?;
    let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let last = text.lines().map(str::trim).filter(|l| !l.is_empty()).last().unwrap_or("").to_string();
    if text.contains("is up to date") {
        Ok(tr("À JOUR").into())
    } else if let Some(l) = text.lines().find(|l| l.contains("Updated yt-dlp to")) {
        Ok(f!("MIS À JOUR : {}", l.split("Updated yt-dlp to").nth(1).unwrap_or("").trim().trim_start_matches("stable@")))
    } else if out.status.success() {
        Ok(last)
    } else {
        Err(last)
    }
}

fn run(cmd: &mut Command) -> Result<String, String> {
    let out = cmd.output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            tr("yt-dlp introuvable (winget install yt-dlp.yt-dlp)").to_string()
        } else {
            e.to_string()
        }
    })?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or(tr("erreur yt-dlp"));
        return Err(line.trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn track_from_json(v: &serde_json::Value) -> Option<Track> {
    let id = v.get("id")?.as_str()?.to_string();
    if v.get("ie_key").and_then(|k| k.as_str()).is_some_and(|k| k != "Youtube") {
        return None; // chaînes / playlists imbriquées
    }
    let title = v.get("title").and_then(|t| t.as_str()).unwrap_or(&id).to_string();
    let artist = v
        .get("channel")
        .or_else(|| v.get("uploader"))
        .and_then(|t| t.as_str())
        .unwrap_or("YouTube")
        .to_string();
    let duration = v
        .get("duration")
        .and_then(|d| d.as_f64())
        .map(Duration::from_secs_f64);
    Some(Track { source: Source::YouTube(id), title, artist, album: String::new(), duration })
}

fn parse_lines(out: &str) -> Vec<Track> {
    out.lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter_map(|v| track_from_json(&v))
        .collect()
}

pub fn search(query: &str, n: usize) -> Result<Vec<Track>, String> {
    let out = run(ytdlp()
        .arg("--flat-playlist")
        .arg("--dump-json")
        .arg(format!("ytsearch{}:{}", n, query)))?;
    Ok(parse_lines(&out))
}

/// URL de vidéo ou de playlist → pistes.
pub fn expand_url(url: &str) -> Result<Vec<Track>, String> {
    let out = run(ytdlp().arg("--flat-playlist").arg("--dump-json").arg(url))?;
    Ok(parse_lines(&out))
}

pub fn looks_like_url(s: &str) -> bool {
    let s = s.trim();
    s.starts_with("http://") || s.starts_with("https://") || s.starts_with("www.") || s.starts_with("youtu")
}

/// Ouvre le flux audio : les URL googlevideo sont liées à la session de yt-dlp
/// (403 pour tout autre client), donc c'est yt-dlp qui télécharge et écrit sur
/// sa sortie standard. On privilégie le m4a/AAC (décodable par symphonia).
pub fn open_stream(id: &str, fast: bool) -> Result<(PipeStream, Option<Duration>, Option<String>), String> {
    let t0 = std::time::Instant::now();
    // Un seul appel : extraction + téléchargement vers stdout. Taille et durée
    // sont écrites dans un petit fichier avant le début du téléchargement.
    let dir = std::env::temp_dir().join("dotplayer");
    let _ = std::fs::create_dir_all(&dir);
    let meta = dir.join(format!("{}.meta", id));
    let _ = std::fs::remove_file(&meta);
    let mut cmd = ytdlp();
    if fast {
        cmd.arg("--no-js-runtimes");
    }
    let child = cmd
        .arg("-f")
        .arg(std::env::var("DOTPLAYER_YT_FORMAT").unwrap_or_else(|_| FORMAT.to_string()))
        .arg("--no-playlist")
        .arg("--print-to-file")
        .arg("%(filesize)s|%(duration)s|%(ext)s")
        .arg(&meta)
        .arg("--no-simulate")
        .arg("-o")
        .arg("-")
        .arg("--quiet")
        .arg("--no-progress")
        .arg("--no-part")
        .arg(format!("https://www.youtube.com/watch?v={}", id))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                tr("yt-dlp introuvable (winget install yt-dlp.yt-dlp)").to_string()
            } else {
                e.to_string()
            }
        })?;
    let mut stream = PipeStream::spawn(child, None).map_err(|e| e.to_string())?;
    // attendre un début de flux avant de laisser le décodeur sonder
    stream.wait_for(256 * 1024, Duration::from_secs(45))?;
    let txt = std::fs::read_to_string(&meta).unwrap_or_default();
    let _ = std::fs::remove_file(&meta);
    let mut parts = txt.trim().split('|');
    let size = parts.next().and_then(|x| x.trim().parse::<u64>().ok());
    let duration = parts.next().and_then(|x| x.trim().parse::<f64>().ok()).map(Duration::from_secs_f64);
    let ext = parts.next().map(|x| x.trim().to_string()).filter(|x| !x.is_empty() && x != "NA");
    stream.set_expected(size);
    if std::env::var("DOTPLAYER_DEBUG").is_ok() {
        eprintln!("[yt] flux prêt après {:?} (taille {:?}, durée {:?}, {:?})", t0.elapsed(), size, duration, ext);
    }
    Ok((stream, duration, ext))
}

/// Opus (WebM, ≈ 130–160 kbit/s) en priorité, sinon AAC (m4a, 128 kbit/s).
const FORMAT: &str = "bestaudio[acodec=opus]/bestaudio[ext=m4a]/bestaudio[acodec^=mp4a]/18";
