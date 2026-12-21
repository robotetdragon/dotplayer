//! Interface : un « appareil » avec écran dot-matrix, touches, molette de volume.

use crate::dotmatrix as dm;
use crate::f;
use crate::langue::{self, tr, Langue};
use crate::maj;
use crate::library::{self, fmt_dur, Source, Track};
use crate::os::{self, MediaControlEvent, Mode, Request};
use crate::player::{Event, Player, State};
use crate::theme::{self, mono, sans, Pal};
use crate::taskbar::{Thumb, ThumbCmd};
use crate::youtube;
use egui::text::{LayoutJob, TextWrapping};
use egui::{pos2, vec2, Align2, Color32, Context, FontId, Painter, Rect, Response, Sense, Shape, Stroke, Ui, ViewportCommand};
use rustfft::num_complex::Complex;
use serde::{Deserialize, Serialize};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ROW_H: f32 = 42.0;
const NB: usize = 24;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Queue,
    YouTube,
    System,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    /// anciennes sauvegardes : la file est maintenant rangée à part, sous la clé `FILE`
    #[serde(default)]
    queue: Vec<Track>,
    current: Option<usize>,
    volume: f32,
    dark: bool,
    shuffle: bool,
    repeat: Repeat,
    /// 0 CLAIR, 1 SOMBRE, 2 PHOSPHORE (absent dans les anciennes sauvegardes : déduit de `dark`)
    #[serde(default)]
    theme: Option<usize>,
    #[serde(default)]
    accent: Option<[u8; 3]>,
    #[serde(default)]
    mini: bool,
    /// dernière vérification de mise à jour de yt-dlp (secondes Unix)
    #[serde(default)]
    ytdlp_checked: u64,
    /// dernière position et taille du lecteur complet (x, y, l, h en points)
    #[serde(default)]
    win: Option<[f32; 4]>,
    #[serde(default = "crate::hotkeys::defaults")]
    hotkeys: Vec<Option<crate::hotkeys::Combo>>,
    #[serde(default = "yes")]
    close_to_tray: bool,
    #[serde(default)]
    viz: usize,
    /// celle de Windows tant qu'elle n'a pas été choisie
    #[serde(default)]
    langue: Option<Langue>,
    /// chercher une nouvelle version au démarrage
    #[serde(default = "yes")]
    cherche_versions: bool,
}

/// La nouvelle version à proposer.
struct Maj {
    neuve: maj::Neuve,
    en_cours: bool,
}

enum MsgMaj {
    Trouvee(maj::Neuve),
    Prete(Result<std::path::PathBuf, String>),
}

fn yes() -> bool {
    true
}

enum Act {
    PlayIndex(usize),
    Toggle,
    Next,
    Prev,
    Seek(f32),
    Volume(f32),
    Remove(usize),
    /// retirer une cassette entière : pistes `début..fin`
    RemoveRange(usize, usize),
    /// ouvrir ou replier la cassette de ce dossier
    Bascule(PathBuf),
    PlayNext(usize),
    /// déplacer la piste `from` à la position d'insertion `to` (indices avant déplacement)
    Move(usize, usize),
    Clear,
    AddFolder,
    AddFiles,
    Reveal(usize),
    YtSearch,
    YtAdd(usize),
    YtPlay(usize),
    YtAddAll,
    Shuffle,
    Repeat,
    Theme(usize),
    Accent(Option<[u8; 3]>),
    Register(bool),
    CloseToTray,
    Minimize,
    Close,
    Mini,
    UpdateYtdlp,
    Langue(Langue),
    ChercheVersions(bool),
    MetAJour,
    HotkeyCapture(usize),
    HotkeyClear(usize),
    HotkeyReset,
}

struct Job {
    mode: Mode,
    items: Vec<String>,
}

/// Un morceau du résultat d'une demande : les dossiers arrivent au fur et à mesure.
struct JobDone {
    mode: Mode,
    /// le premier morceau applique le mode (remplacer ou ajouter), les suivants s'ajoutent
    first: bool,
    /// dernier morceau de la demande
    last: bool,
    tracks: Vec<Track>,
    errors: Vec<String>,
    /// dossiers lus / dossiers en tout, pour l'écran
    progress: Option<(usize, usize)>,
}

fn spawn_scanner(ctx: Context) -> (Sender<Job>, Receiver<JobDone>) {
    let (jtx, jrx) = channel::<Job>();
    let (dtx, drx) = channel();
    std::thread::Builder::new()
        .name("scanner".into())
        .spawn(move || {
            for job in jrx {
                let mut errors = Vec::new();
                // tant que rien n'est parti, le morceau suivant applique le mode
                let mut first = true;
                let send = |tracks: Vec<Track>, errors: Vec<String>, progress, first: &mut bool, last| {
                    let f = *first && !tracks.is_empty();
                    if f {
                        *first = false;
                    }
                    let _ = dtx.send(JobDone { mode: job.mode, first: f, last, tracks, errors, progress });
                    ctx.request_repaint();
                };
                for item in &job.items {
                    if youtube::looks_like_url(item) {
                        match youtube::expand_url(item) {
                            Ok(t) => send(t, vec![], None, &mut first, false),
                            Err(e) => errors.push(e),
                        }
                    } else {
                        library::scan_par_dossiers(std::path::Path::new(item), |t, faits, total| {
                            send(t, vec![], Some((faits, total)), &mut first, false)
                        });
                    }
                }
                send(vec![], errors, None, &mut first, true);
            }
        })
        .unwrap();
    (jtx, drx)
}

struct Spectrum {
    fft: Arc<dyn rustfft::Fft<f32>>,
    buf: Vec<Complex<f32>>,
    snap: Vec<f32>,
    bands: [f32; NB],
    /// crêtes du spectre en traits (tiennent puis retombent)
    peaks: [f32; NB],
    /// forme d'onde affichée par l'oscilloscope, calée sur un passage à zéro montant
    wave: Vec<f32>,
    last: Instant,
}

impl Spectrum {
    fn new() -> Self {
        let fft = rustfft::FftPlanner::new().plan_fft_forward(1024);
        Self { fft, buf: vec![Complex::default(); 1024], snap: Vec::new(), bands: [0.0; NB], peaks: [0.0; NB], wave: vec![0.0; WAVE_LEN], last: Instant::now() }
    }

    fn update(&mut self, viz: &crate::player::Viz, active: bool) {
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        if !active {
            for b in &mut self.bands {
                *b = (*b - dt * 2.5).max(0.0);
            }
            for p in &mut self.peaks {
                *p = (*p - dt * 0.8).max(0.0);
            }
            let k = (1.0 - dt * 6.0).max(0.0);
            self.wave.iter_mut().for_each(|w| *w *= k);
            return;
        }
        viz.snapshot(&mut self.snap);
        let n = 1024;
        let s = &self.snap[self.snap.len() - n..];
        for i in 0..n {
            let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (n - 1) as f32).cos();
            self.buf[i] = Complex::new(s[i] * w, 0.0);
        }
        self.fft.process(&mut self.buf);
        let sr = viz.sample_rate.load(std::sync::atomic::Ordering::Relaxed).max(8000) as f32;
        let bin_hz = sr / n as f32;
        let (lo, hi) = (45.0f32, 15000.0f32);
        for b in 0..NB {
            let f0 = lo * (hi / lo).powf(b as f32 / NB as f32);
            let f1 = lo * (hi / lo).powf((b + 1) as f32 / NB as f32);
            // fichier à basse fréquence d'échantillonnage (22 kHz…) : les bandes du haut sont au-delà
            // de la moitié de la FFT, on les cale sur la dernière case au lieu de déborder
            let i0 = ((f0 / bin_hz) as usize).clamp(1, n / 2 - 1);
            let i1 = ((f1 / bin_hz) as usize).max(i0 + 1).min(n / 2);
            let mag = self.buf[i0..i1].iter().map(|c| c.norm()).fold(0.0f32, f32::max) * 4.0 / n as f32;
            let db = 20.0 * (mag + 1e-9).log10() + b as f32 * 0.6;
            let target = ((db + 58.0) / 52.0).clamp(0.0, 1.0);
            let cur = &mut self.bands[b];
            *cur = if target > *cur { *cur * 0.35 + target * 0.65 } else { (*cur - dt * 1.6).max(target) };
            let pk = &mut self.peaks[b];
            *pk = if *cur >= *pk { *cur } else { (*pk - dt * 0.45).max(*cur) };
        }
        // oscilloscope : les WAVE_LEN derniers échantillons après un passage à zéro
        // montant, cherché dans la fenêtre précédente pour que la courbe reste stable
        let len = self.snap.len();
        let search = len.saturating_sub(2 * WAVE_LEN);
        let mut start = len - WAVE_LEN;
        for i in (search + 1..len - WAVE_LEN).rev() {
            if self.snap[i - 1] < 0.0 && self.snap[i] >= 0.0 {
                start = i;
                break;
            }
        }
        self.wave.clear();
        self.wave.extend_from_slice(&self.snap[start..start + WAVE_LEN]);
    }
}

pub struct App {
    player: Player,
    queue: Vec<Track>,
    current: Option<usize>,
    history: Vec<usize>,
    shuffle: bool,
    repeat: Repeat,
    dark: bool,
    theme: usize,
    accent: Option<[u8; 3]>,
    mini: bool,
    full_size: Option<egui::Vec2>,
    /// rouvrir en mini-lecteur (état sauvegardé), appliqué à la première frame
    start_mini: bool,
    hotkeys: Vec<Option<crate::hotkeys::Combo>>,
    hk: Option<crate::hotkeys::Hotkeys>,
    /// pour chaque raccourci : enregistré auprès de Windows ?
    hk_ok: Vec<bool>,
    /// raccourci en cours de saisie
    hk_capture: Option<usize>,
    hk_dirty: bool,
    win: Option<[f32; 4]>,
    ytdlp_checked: u64,
    /// état de la dernière mise à jour de yt-dlp (affiché dans SYSTÈME)
    ytdlp_update: Arc<Mutex<Option<(String, bool)>>>,
    tab: Tab,
    seed: u64,
    fails: u32,

    jobs: Sender<Job>,
    done: Receiver<JobDone>,
    pending_jobs: usize,
    /// dossiers lus / en tout, pendant la lecture d'un dossier
    scan_progress: Option<(usize, usize)>,
    /// pistes reçues pour la demande en cours
    job_tracks: usize,
    /// cassettes dont l'ouverture a été basculée à la main (la cassette en cours est ouverte d'office)
    ouvertes: std::collections::HashSet<PathBuf>,
    /// dossier de la cassette en cours, pour remettre les bascules à zéro quand elle change
    cassette_courante: Option<PathBuf>,
    /// angle des deux bobines (degrés) et dernière image, pour le visualiseur à bobines
    bobines: [f32; 2],
    bobines_t: Instant,
    /// empreinte de la file à la dernière sauvegarde
    file_ecrite: u64,
    ipc: Receiver<Request>,
    last_play_req: Option<Instant>,

    yt_query: String,
    yt_results: Vec<Track>,
    yt_busy: bool,
    yt_seq: u64,
    yt_tx: Sender<(u64, Result<Vec<Track>, String>)>,
    yt_rx: Receiver<(u64, Result<Vec<Track>, String>)>,
    ytdlp: Arc<Mutex<Option<Option<String>>>>,

    media: Option<os::Media>,
    media_rx: Receiver<MediaControlEvent>,
    thumb: Option<Thumb>,
    close_to_tray: bool,
    in_tray: Option<Instant>,
    quitting: bool,
    #[cfg(debug_assertions)]
    essai: Option<crate::essai::Essai>,
    langue: Option<Langue>,
    cherche_versions: bool,
    maj: Option<Maj>,
    maj_tx: Sender<MsgMaj>,
    maj_rx: Receiver<MsgMaj>,
    /// la copie qui attend la fermeture pour installer
    copie: Option<std::process::Child>,
    thumb_rx: Receiver<ThumbCmd>,
    media_state: (State, Instant),

    spectrum: Spectrum,
    seek_drag: Option<f32>,
    toast: Option<(String, Instant, bool)>,
    scroll_to_current: bool,
    registered: bool,
    t0: Instant,
    /// piste en cours de déplacement dans la file (glisser la poignée)
    drag: Option<usize>,
    /// visualisation de l'écran : 0 spectre en points, 1 oscilloscope, 2 spectre en traits
    viz: usize,
    /// clic simple sur l'écran en attente (annulé si c'est un double-clic)
    viz_click: Option<Instant>,
}

/// Une cassette : les pistes d'un même dossier qui se suivent dans la file.
/// Les pistes YouTube forment des cassettes sans dossier, montrées comme de simples pistes.
#[derive(Debug, PartialEq)]
struct Cassette {
    debut: usize,
    fin: usize,
    dossier: Option<PathBuf>,
    titre: String,
    artiste: String,
    duree: Duration,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Ligne {
    Cassette(usize),
    Piste(usize),
}

/// Nom d'une cassette sans tag d'album : celui du dossier, précédé du dossier parent
/// quand il ne dit rien seul (« CD1 », « Disc 2 », « Disque 1 »…).
fn nom_de_dossier(d: &std::path::Path) -> String {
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
    let titres: Vec<String> = out.iter().map(|c| c.titre.clone()).collect();
    for c in out.iter_mut() {
        if titres.iter().filter(|t| **t == c.titre).count() > 1 {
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

/// Rayon de la bande sur chaque bobine (grille de 360 × 132) selon la part de la cassette jouée.
fn rayons_bande(avance: f32) -> [f32; 2] {
    [24.0 + 33.0 * (1.0 - avance), 24.0 + 33.0 * avance]
}

/// Deux bobines de magnétophone : flasque en métal ajouré de trois fenêtres, la bande se voit au travers.
/// Elles tournent en lecture (angles en degrés), la plus pleine moins vite, comme à vitesse de bande constante.
fn dessine_bobines(p: &Painter, area: Rect, pal: &Pal, angles: [f32; 2], packs: [f32; 2]) {
    // dessin fait sur une grille de 360 × 132, mis à l'échelle de la zone
    let k = (area.height() / 132.0).min(area.width() / 360.0);
    let rgb = |c: u32| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
    let metal = rgb(if pal.dark { 0xD9D9D4 } else { 0xE4E4DF });
    let arete = rgb(if pal.dark { 0x9A9A94 } else { 0xA8A8A2 });
    let (bande, spire, moyeu) = (rgb(0x3B2E26), rgb(0x4C3B30), rgb(0x202020));
    let ecart = 88.0 * k;
    for (n, cx) in [area.center().x - ecart, area.center().x + ecart].into_iter().enumerate() {
        let c = pos2(cx, area.center().y);
        let at = |r: f32, a: f32| c + vec2(a.cos(), a.sin()) * r * k;
        let phi = angles[n].to_radians();
        let r_bande = packs[n];
        p.circle_filled(c, 61.0 * k, metal);
        p.circle_stroke(c, 61.0 * k, Stroke::new(0.8, arete));
        p.circle_stroke(c, 58.0 * k, Stroke::new(0.6, arete));
        // trois fenêtres : plus larges au bord qu'au moyeu
        let demi = |r: f32| 0.42 + 0.20 * (r - 21.0) / 32.0;
        for f in 0..3 {
            let centre = phi - std::f32::consts::FRAC_PI_2 + f as f32 * std::f32::consts::TAU / 3.0;
            let bande_entre = |r0: f32, r1: f32, col: Color32| {
                if r1 <= r0 {
                    return;
                }
                let mut m = egui::Mesh::default();
                let seg = 14;
                for i in 0..=seg {
                    let t = i as f32 / seg as f32 * 2.0 - 1.0;
                    m.colored_vertex(at(r0, centre + t * demi(r0)), col);
                    m.colored_vertex(at(r1, centre + t * demi(r1)), col);
                }
                for i in 0..seg as u32 {
                    let b = i * 2;
                    m.add_triangle(b, b + 1, b + 3);
                    m.add_triangle(b, b + 3, b + 2);
                }
                p.add(Shape::mesh(m));
            };
            bande_entre(21.0, r_bande.min(53.0), bande);
            bande_entre(r_bande.max(21.0), 53.0, pal.disp_bg);
            let mut r = 30.0;
            while r < r_bande.min(53.0) {
                let pts: Vec<egui::Pos2> = (0..=10).map(|i| at(r, centre + (i as f32 / 5.0 - 1.0) * demi(r))).collect();
                p.add(Shape::line(pts, Stroke::new(0.7, spire)));
                r += 6.0;
            }
            let mut bord: Vec<egui::Pos2> = (0..=12).map(|i| at(53.0, centre + (i as f32 / 6.0 - 1.0) * demi(53.0))).collect();
            bord.extend((0..=12).rev().map(|i| at(21.0, centre + (i as f32 / 6.0 - 1.0) * demi(21.0))));
            p.add(Shape::closed_line(bord, Stroke::new(0.8, arete)));
        }
        // un repère d'accent sur le bord, pour voir tourner
        p.circle_filled(at(53.0, phi + std::f32::consts::PI * 7.0 / 6.0), 2.6 * k, pal.accent);
        // le moyeu et ses trois ergots
        p.circle_filled(c, 13.0 * k, moyeu);
        p.circle_stroke(c, 13.0 * k, Stroke::new(1.0, arete));
        for e in 0..3 {
            let a = phi + e as f32 * std::f32::consts::TAU / 3.0;
            p.line_segment([at(5.0, a), at(10.0, a)], Stroke::new(2.4 * k, metal));
        }
        p.circle_filled(c, 3.0 * k, metal);
    }
}


/// Fenêtre sans bordure système : saisir son bord gauche ou droit la redimensionne,
/// comme la poignée du coin en bas à droite.
fn bords(ctx: &Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let Some(q) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let r = ctx.screen_rect();
    let b = 6.0;
    let dir = if q.x < r.left() + b {
        egui::ResizeDirection::West
    } else if q.x > r.right() - b {
        egui::ResizeDirection::East
    } else {
        return;
    };
    ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}

/// Clé de la file dans la sauvegarde, à part du reste de l'état.
const FILE: &str = "file";

/// Empreinte de la file : change dès qu'une piste est ajoutée, retirée, déplacée ou complétée.
fn empreinte(queue: &[Track]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for t in queue {
        match &t.source {
            Source::Local(p) => p.hash(&mut h),
            Source::YouTube(id) => id.hash(&mut h),
        }
        (&t.title, &t.artist, &t.album, t.duration).hash(&mut h);
    }
    queue.len().hash(&mut h);
    h.finish()
}

fn elided(p: &Painter, text: &str, font: FontId, color: Color32, max_w: f32) -> Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping { max_width: max_w.max(10.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    p.layout_job(job)
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, req: Request, listener: Option<TcpListener>) -> Self {
        let ctx = cc.egui_ctx.clone();
        theme::install_fonts(&ctx);

        let saved: Option<Saved> = cc.storage.and_then(|s| eframe::get_value(s, eframe::APP_KEY));
        let file: Option<Vec<Track>> = cc.storage.and_then(|s| eframe::get_value(s, FILE));

        let (ipc_tx, ipc) = channel();
        if let Some(l) = listener {
            os::serve(l, ipc_tx.clone(), ctx.clone());
        }
        if req.mode != Mode::Focus {
            let _ = ipc_tx.send(req);
        }

        let (media_tx, media_rx) = channel();
        let hwnd = {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            cc.window_handle().ok().and_then(|h| match h.as_raw() {
                RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
                _ => None,
            })
        };
        if let Some(h) = hwnd {
            crate::taskbar::set_window_icon(h);
            crate::taskbar::set_round_corners(h);
        }
        let media = hwnd.and_then(|h| os::Media::new(h as *mut std::ffi::c_void, media_tx, ctx.clone()));
        let (thumb_tx, thumb_rx) = channel();
        let thumb = hwnd.and_then(|h| Thumb::new(h, thumb_tx, ctx.clone()));

        let ytdlp = Arc::new(Mutex::new(None));
        {
            let y = ytdlp.clone();
            std::thread::spawn(move || *y.lock().unwrap() = Some(youtube::version()));
        }

        let (jobs, done) = spawn_scanner(ctx.clone());
        let (yt_tx, yt_rx) = channel();
        let (maj_tx, maj_rx) = channel();
        let mut app = Self {
            player: Player::new(ctx.clone()),
            queue: Vec::new(),
            current: None,
            history: Vec::new(),
            shuffle: false,
            repeat: Repeat::Off,
            dark: false,
            theme: 0,
            accent: None,
            mini: false,
            full_size: None,
            start_mini: false,
            hotkeys: crate::hotkeys::defaults(),
            hk: hwnd.map(crate::hotkeys::Hotkeys::new),
            hk_ok: Vec::new(),
            hk_capture: None,
            hk_dirty: true,
            win: None,
            ytdlp_checked: 0,
            ytdlp_update: Arc::new(Mutex::new(None)),
            tab: Tab::Queue,
            seed: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1,
            fails: 0,
            jobs,
            done,
            pending_jobs: 0,
            scan_progress: None,
            job_tracks: 0,
            ouvertes: Default::default(),
            cassette_courante: None,
            bobines: [0.0, 0.0],
            bobines_t: Instant::now(),
            file_ecrite: 0,
            ipc,
            last_play_req: None,
            yt_query: String::new(),
            yt_results: Vec::new(),
            yt_busy: false,
            yt_seq: 0,
            yt_tx,
            yt_rx,
            ytdlp,
            media,
            media_rx,
            thumb,
            thumb_rx,
            close_to_tray: true,
            in_tray: None,
            quitting: false,
            #[cfg(debug_assertions)]
            essai: crate::essai::Essai::depuis_env(),
            langue: None,
            cherche_versions: true,
            maj: None,
            maj_tx,
            maj_rx,
            copie: None,
            media_state: (State::Stopped, Instant::now()),
            spectrum: Spectrum::new(),
            seek_drag: None,
            toast: None,
            scroll_to_current: true,
            registered: os::is_registered(),
            t0: Instant::now(),
            drag: None,
            viz: 0,
            viz_click: None,
        };
        if let Some(s) = saved {
            app.queue = file.unwrap_or(s.queue);
            app.file_ecrite = empreinte(&app.queue);
            app.current = s.current.filter(|&c| c < app.queue.len());
            app.player.set_volume(s.volume);
            app.dark = s.dark;
            app.theme = s.theme.unwrap_or(if s.dark { 1 } else { 0 });
            app.accent = s.accent;
            app.start_mini = s.mini;
            app.ytdlp_checked = s.ytdlp_checked;
            if let Some([x, y, w, h]) = s.win.filter(|g| g[2] >= 360.0 && g[3] >= 560.0 && g[0] > -200.0 && g[1] > -50.0) {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(x, y)));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(w, h)));
                app.win = Some([x, y, w, h]);
                app.full_size = Some(vec2(w, h));
            } else {
                // pas encore de géométrie à nous : ignorer celle d'eframe, parfois enregistrée réduite
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(440.0, 780.0)));
            }
            app.hotkeys = s.hotkeys;
            app.hotkeys.resize(crate::hotkeys::ACTIONS.len(), None);
            app.shuffle = s.shuffle;
            app.repeat = s.repeat;
            app.close_to_tray = s.close_to_tray;
            app.viz = s.viz % VIZ_MODES;
            app.cherche_versions = s.cherche_versions;
            app.langue = s.langue;
            langue::choisit(app.langue);
        }
        theme::apply(&ctx, &app.pal());
        // mise à jour automatique de yt-dlp une fois par semaine
        if unix_now().saturating_sub(app.ytdlp_checked) > 7 * 24 * 3600 {
            app.update_ytdlp(&ctx);
        }
        for a in std::env::args() {
            match a.as_str() {
                maj::FAITE => app.toast(f!("DOTPLAYER {} EST INSTALLÉ", env!("CARGO_PKG_VERSION")), false),
                maj::RATEE => app.toast(tr("LA MISE À JOUR N'A PAS ÉTÉ INSTALLÉE"), true),
                _ => {}
            }
        }
        if let Some(t) = &mut app.toast {
            // la fenêtre met un moment à s'ouvrir
            t.1 += Duration::from_secs(6);
        }
        if app.cherche_versions {
            app.cherche_version(&ctx);
        }
        app
    }

    fn pal(&self) -> Pal {
        theme::palette(self.theme, self.accent)
    }

    fn rand(&mut self) -> u64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        self.seed
    }

    fn toast(&mut self, msg: impl Into<String>, err: bool) {
        self.toast = Some((msg.into(), Instant::now(), err));
    }

    // ───────────────────────── zone de notification ─────────────────────────

    /// « Cache » la fenêtre : réduite + sans bouton dans la barre des tâches.
    /// Une fenêtre vraiment masquée ne reçoit plus de frames (plus d'enchaînement).
    fn hide_to_tray(&mut self, ctx: &Context) {
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        if let Some(t) = &mut self.thumb {
            t.set_taskbar_button(false);
        }
        self.in_tray = Some(Instant::now());
    }

/// Mini-lecteur : petite fenêtre toujours au premier plan (écran + trois touches).
    fn set_mini(&mut self, on: bool, ctx: &Context) {
        if on == self.mini {
            return;
        }
        self.mini = on;
        if on {
            self.full_size = ctx.input(|i| i.viewport().inner_rect).map(|r| r.size());
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(MINI_SIZE));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(MINI_SIZE));
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop));
        } else {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(egui::WindowLevel::Normal));
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(vec2(360.0, 560.0)));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(self.full_size.unwrap_or(vec2(440.0, 780.0))));
        }
    }

    fn mini_view(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let pal = self.pal();
        let resp = self.display(ui, true);
        if resp.double_clicked() {
            acts.push(Act::Mini);
        }
        resp.on_hover_text(tr("clic : visualisation · double-clic : lecteur complet"));
        let playing = matches!(self.player.state, State::Playing) || (self.player.state == State::Loading && self.player.pending_play);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let k = vec2(44.0, 40.0);
            if self.key(ui, k, false, None, |p, r, c| icon_prev(p, r, c)).clicked() {
                acts.push(Act::Prev);
            }
            if self.key(ui, vec2(54.0, 40.0), true, None, |p, r, c| if playing { icon_pause(p, r, c) } else { icon_play(p, r, c) }).clicked() {
                acts.push(Act::Toggle);
            }
            if self.key(ui, k, false, None, |p, r, c| icon_next(p, r, c)).clicked() {
                acts.push(Act::Next);
            }
            // zone de prise pour déplacer la fenêtre
            let w = (ui.available_width() - 2.0 * 28.0).max(10.0);
            let (grip, g) = ui.allocate_exact_size(vec2(w, 40.0), Sense::click_and_drag());
            if g.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
                ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
            }
            if g.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
            }
            for i in 0..3 {
                for j in 0..2 {
                    ui.painter().circle_filled(grip.center() + vec2((i as f32 - 1.0) * 6.0, (j as f32 - 0.5) * 6.0), 1.3, pal.dim);
                }
            }
            let small = |ui: &mut Ui, id: &str, tip: &str, draw: &dyn Fn(&Painter, egui::Pos2, Color32)| {
                let (r, b) = ui.allocate_exact_size(vec2(20.0, 40.0), Sense::click());
                let c = r.center();
                ui.painter().circle_filled(c, 9.0, if b.hovered() { pal.accent } else { pal.key_down });
                draw(ui.painter(), c, if b.hovered() { pal.on_accent } else { pal.ink });
                let _ = id;
                b.on_hover_text(tip).clicked()
            };
            if small(ui, "full", tr("lecteur complet"), &|p, c, col| {
                p.rect_stroke(Rect::from_center_size(c, vec2(8.0, 8.0)), 1.0, Stroke::new(1.3, col));
            }) {
                acts.push(Act::Mini);
            }
            if small(ui, "close", tr("fermer"), &|p, c, col| {
                p.line_segment([c + vec2(-3.0, -3.0), c + vec2(3.0, 3.0)], Stroke::new(1.5, col));
                p.line_segment([c + vec2(-3.0, 3.0), c + vec2(3.0, -3.0)], Stroke::new(1.5, col));
            }) {
                acts.push(Act::Close);
            }
        });
    }

    /// Saisie d'un raccourci global : les raccourcis sont désactivés pendant la saisie,
    /// sinon la combinaison serait interceptée par Windows avant d'arriver ici.
    fn hotkey_capture(&mut self, ctx: &Context) {
        if let Some(i) = self.hk_capture {
            let got = ctx.input(|inp| {
                inp.events.iter().find_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                    _ => None,
                })
            });
            if let Some((key, m)) = got {
                if key == egui::Key::Escape {
                    self.hk_capture = None;
                } else if let Some(c) = crate::hotkeys::Combo::capture(key, m) {
                    // une même combinaison ne sert qu'à une action
                    for (j, h) in self.hotkeys.iter_mut().enumerate() {
                        if j != i && h.as_ref() == Some(&c) {
                            *h = None;
                        }
                    }
                    self.hotkeys[i] = Some(c);
                    self.hk_capture = None;
                }
                self.hk_dirty = true;
            }
        }
        if self.hk_dirty {
            self.hk_dirty = false;
            if let Some(hk) = &mut self.hk {
                if self.hk_capture.is_some() {
                    hk.clear();
                } else {
                    self.hk_ok = hk.apply(&self.hotkeys);
                }
            }
        }
    }

    // ───────────────────────── nouvelle version ─────────────────────────

    fn cherche_version(&self, ctx: &Context) {
        if !maj::possible() {
            return;
        }
        let (tx, ctx) = (self.maj_tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            maj::menage();
            if let Some(n) = maj::cherche() {
                let _ = tx.send(MsgMaj::Trouvee(n));
                ctx.request_repaint();
            }
        });
    }

    fn met_a_jour(&mut self, ctx: &Context) {
        let Some(m) = &mut self.maj else { return };
        if std::mem::replace(&mut m.en_cours, true) {
            return;
        }
        let (tx, ctx, n) = (self.maj_tx.clone(), ctx.clone(), m.neuve.clone());
        std::thread::spawn(move || {
            let _ = tx.send(MsgMaj::Prete(maj::telecharge(&n)));
            ctx.request_repaint();
        });
    }

    fn suit_mise_a_jour(&mut self, ctx: &Context) {
        while let Ok(m) = self.maj_rx.try_recv() {
            match m {
                MsgMaj::Trouvee(neuve) if self.cherche_versions && self.maj.is_none() => self.maj = Some(Maj { neuve, en_cours: false }),
                MsgMaj::Trouvee(_) => {}
                MsgMaj::Prete(r) => match r.and_then(|f| maj::lance(&f)) {
                    Ok(copie) => {
                        self.copie = Some(copie);
                        self.quitting = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    Err(e) => {
                        self.toast(e, true);
                        if let Some(m) = &mut self.maj {
                            m.en_cours = false;
                        }
                    }
                },
            }
        }
    }

    /// Lance `yt-dlp -U` en arrière-plan, puis relit la version.
    fn update_ytdlp(&mut self, ctx: &Context) {
        if self.ytdlp_update.lock().unwrap().as_ref().is_some_and(|(m, _)| m == tr("VÉRIFICATION…")) {
            return;
        }
        self.ytdlp_checked = unix_now();
        *self.ytdlp_update.lock().unwrap() = Some((tr("VÉRIFICATION…").into(), true));
        let (status, version, ctx) = (self.ytdlp_update.clone(), self.ytdlp.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = youtube::self_update();
            *status.lock().unwrap() = Some(match r {
                Ok(m) => (m, true),
                Err(e) => (f!("ÉCHEC : {}", e), false),
            });
            *version.lock().unwrap() = Some(youtube::version());
            ctx.request_repaint();
        });
    }

    fn show_window(&mut self, ctx: &Context) {
        if let Some(t) = &mut self.thumb {
            t.set_taskbar_button(true);
        }
        self.in_tray = None;
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }

    // ───────────────────────── lecture ─────────────────────────

    fn play_index(&mut self, i: usize, ctx: &Context) {
        let Some(t) = self.queue.get(i).cloned() else { return };
        self.current = Some(i);
        self.player.load(&t, true);
        self.scroll_to_current = true;
        if let Some(m) = &mut self.media {
            m.metadata(&t.title, &t.artist, &t.album, t.duration);
        }
        ctx.send_viewport_cmd(ViewportCommand::Title(format!("{} — {}", t.title, os::APP)));
    }

    fn advance(&mut self, dir: i32, auto: bool, ctx: &Context) {
        let n = self.queue.len();
        if n == 0 {
            return;
        }
        if auto && self.repeat == Repeat::One {
            if let Some(c) = self.current {
                return self.play_index(c, ctx);
            }
        }
        let next = if self.shuffle && n > 1 {
            if dir < 0 {
                self.history.pop().unwrap_or(0)
            } else {
                if let Some(c) = self.current {
                    self.history.push(c);
                }
                let mut r = (self.rand() % n as u64) as usize;
                if Some(r) == self.current {
                    r = (r + 1) % n;
                }
                r
            }
        } else {
            let c = self.current.map(|c| c as i64).unwrap_or(-1) + dir as i64;
            if c >= n as i64 || c < 0 {
                if auto && self.repeat == Repeat::Off {
                    self.player.stop();
                    return;
                }
                c.rem_euclid(n as i64) as usize
            } else {
                c as usize
            }
        };
        self.play_index(next, ctx);
    }

    fn toggle(&mut self, ctx: &Context) {
        match self.player.state {
            State::Playing => self.player.pause(),
            State::Loading => {
                if self.player.pending_play {
                    self.player.pause()
                } else {
                    self.player.play()
                }
            }
            State::Paused => self.player.play(),
            State::Stopped => {
                if let Some(c) = self.current.or((!self.queue.is_empty()).then_some(0)) {
                    self.play_index(c, ctx);
                }
            }
        }
    }

    fn prev(&mut self, ctx: &Context) {
        if self.player.position() > Duration::from_secs(3) {
            self.player.seek(Duration::ZERO);
        } else {
            self.advance(-1, false, ctx);
        }
    }

    fn seek_rel(&mut self, secs: f64) {
        let p = self.player.position().as_secs_f64() + secs;
        let max = self.player.duration.map(|d| d.as_secs_f64()).unwrap_or(f64::MAX);
        self.player.seek(Duration::from_secs_f64(p.clamp(0.0, max)));
    }

    fn submit(&mut self, mode: Mode, items: Vec<String>) {
        if items.is_empty() {
            return;
        }
        self.pending_jobs += 1;
        let _ = self.jobs.send(Job { mode, items });
    }

    fn apply_job(&mut self, d: JobDone, ctx: &Context) {
        if let Some(p) = d.progress {
            self.scan_progress = Some(p);
        }
        if let Some(e) = d.errors.first() {
            self.toast(e.clone(), true);
        }
        let n = d.tracks.len();
        if d.first {
            self.job_tracks = 0;
            match d.mode {
                Mode::Play => {
                    self.player.stop();
                    self.queue = d.tracks;
                    self.history.clear();
                    self.current = None;
                    self.ouvertes.clear();
                    if self.shuffle {
                        self.advance(1, false, ctx);
                    } else {
                        self.play_index(0, ctx);
                    }
                }
                Mode::Enqueue | Mode::Focus => {
                    let start = self.queue.len();
                    self.queue.extend(d.tracks);
                    if self.player.state == State::Stopped {
                        self.play_index(start, ctx);
                    }
                }
            }
        } else {
            // la suite d'un dossier en cours de lecture : on ajoute sans toucher à la lecture
            self.queue.extend(d.tracks);
        }
        self.job_tracks += n;
        if d.last {
            self.pending_jobs = self.pending_jobs.saturating_sub(1);
            if self.pending_jobs == 0 {
                self.scan_progress = None;
            }
            let total = std::mem::take(&mut self.job_tracks);
            if total == 0 {
                if d.errors.is_empty() {
                    self.toast(tr("AUCUN FICHIER AUDIO"), true);
                }
            } else if d.mode == Mode::Play {
                self.toast(f!("{} PISTES", total), false);
            } else {
                self.toast(f!("+{} DANS LA FILE", total), false);
            }
        }
    }

    // ───────────────────────── entrées ─────────────────────────

    fn handle_events(&mut self, ctx: &Context) {
        while let Ok(mut r) = self.ipc.try_recv() {
            self.show_window(ctx);
            if r.mode == Mode::Play {
                // Explorateur : une sélection multiple lance un process par élément.
                if self.last_play_req.is_some_and(|t| t.elapsed() < Duration::from_millis(2500)) {
                    r.mode = Mode::Enqueue;
                }
                self.last_play_req = Some(Instant::now());
            }
            if r.mode != Mode::Focus {
                self.submit(r.mode, r.items);
            }
        }
        while let Ok(d) = self.done.try_recv() {
            self.apply_job(d, ctx);
        }
        while let Ok((seq, res)) = self.yt_rx.try_recv() {
            if seq == self.yt_seq {
                self.yt_busy = false;
                match res {
                    Ok(r) => {
                        if r.is_empty() {
                            self.toast(tr("AUCUN RÉSULTAT"), true);
                        }
                        self.yt_results = r;
                    }
                    Err(e) => self.toast(e, true),
                }
            }
        }
        while let Ok(c) = self.thumb_rx.try_recv() {
            match c {
                ThumbCmd::Prev => self.prev(ctx),
                ThumbCmd::Toggle => self.toggle(ctx),
                ThumbCmd::Next => self.advance(1, false, ctx),
                ThumbCmd::Show => self.show_window(ctx),
                ThumbCmd::Hotkey(i) => match i {
                    0 => self.toggle(ctx),
                    1 => self.advance(1, false, ctx),
                    2 => self.prev(ctx),
                    3 => self.player.set_volume(self.player.volume + 0.05),
                    4 => self.player.set_volume(self.player.volume - 0.05),
                    5 => self.set_mini(!self.mini, ctx),
                    _ => {
                        let minimized = ctx.input(|i| i.viewport().minimized).unwrap_or(false);
                        if self.in_tray.is_some() || minimized {
                            self.show_window(ctx)
                        } else {
                            self.hide_to_tray(ctx)
                        }
                    }
                },
                ThumbCmd::ToggleWindow => {
                    let minimized = ctx.input(|i| i.viewport().minimized).unwrap_or(false);
                    if self.in_tray.is_some() || minimized {
                        self.show_window(ctx)
                    } else {
                        self.hide_to_tray(ctx)
                    }
                }
                ThumbCmd::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
        while let Ok(e) = self.media_rx.try_recv() {
            use souvlaki::SeekDirection;
            match e {
                MediaControlEvent::Play => {
                    if self.player.state == State::Stopped {
                        self.toggle(ctx)
                    } else {
                        self.player.play()
                    }
                }
                MediaControlEvent::Pause => self.player.pause(),
                MediaControlEvent::Toggle => self.toggle(ctx),
                MediaControlEvent::Next => self.advance(1, false, ctx),
                MediaControlEvent::Previous => self.prev(ctx),
                MediaControlEvent::Stop => self.player.stop(),
                MediaControlEvent::SetPosition(p) => self.player.seek(p.0),
                MediaControlEvent::Seek(SeekDirection::Forward) => self.seek_rel(10.0),
                MediaControlEvent::Seek(SeekDirection::Backward) => self.seek_rel(-10.0),
                MediaControlEvent::SeekBy(SeekDirection::Forward, d) => self.seek_rel(d.as_secs_f64()),
                MediaControlEvent::SeekBy(SeekDirection::Backward, d) => self.seek_rel(-d.as_secs_f64()),
                MediaControlEvent::Raise => ctx.send_viewport_cmd(ViewportCommand::Focus),
                MediaControlEvent::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
                _ => {}
            }
        }
        match self.player.poll() {
            Some(Event::Started) => {
                self.fails = 0;
                if let (Some(m), Some(t)) = (&mut self.media, self.current.and_then(|c| self.queue.get(c))) {
                    m.metadata(&t.title, &t.artist, &t.album, self.player.duration);
                }
                if let (Some(c), Some(d)) = (self.current, self.player.duration) {
                    if let Some(t) = self.queue.get_mut(c) {
                        t.duration = Some(d);
                    }
                }
            }
            Some(Event::Failed(e)) => {
                self.toast(e, true);
                self.fails += 1;
                if self.fails < 3 && self.queue.len() > 1 {
                    self.advance(1, true, ctx);
                }
            }
            Some(Event::Ended) => self.advance(1, true, ctx),
            None => {}
        }

        // SMTC : état + position
        let st = self.player.state;
        if let Some(m) = &mut self.media {
            if st != self.media_state.0 || self.media_state.1.elapsed() > Duration::from_secs(5) {
                m.playback(st, self.player.position());
                self.media_state = (st, Instant::now());
            }
        }

        // glisser-déposer
        let dropped: Vec<String> = ctx.input(|i| {
            i.raw.dropped_files.iter().filter_map(|f| f.path.as_ref().map(|p| p.to_string_lossy().into_owned())).collect()
        });
        if !dropped.is_empty() {
            // déposer = remplacer la file ; Ctrl + déposer = ajouter
            let mode = if ctrl_held() && !self.queue.is_empty() { Mode::Enqueue } else { Mode::Play };
            self.submit(mode, dropped);
        }

        // clavier
        if !ctx.wants_keyboard_input() {
            use egui::Key;
            let (space, left, right, up, down, ctrl, o) = ctx.input(|i| {
                (
                    i.key_pressed(Key::Space),
                    i.key_pressed(Key::ArrowLeft),
                    i.key_pressed(Key::ArrowRight),
                    i.key_pressed(Key::ArrowUp),
                    i.key_pressed(Key::ArrowDown),
                    i.modifiers.ctrl,
                    i.key_pressed(Key::O),
                )
            });
            if space {
                self.toggle(ctx);
            }
            if left {
                if ctrl {
                    self.prev(ctx)
                } else {
                    self.seek_rel(-5.0)
                }
            }
            if right {
                if ctrl {
                    self.advance(1, false, ctx)
                } else {
                    self.seek_rel(5.0)
                }
            }
            if up {
                self.player.set_volume(self.player.volume + 0.05);
            }
            if down {
                self.player.set_volume(self.player.volume - 0.05);
            }
            if ctrl && o {
                if let Some(d) = rfd::FileDialog::new().pick_folder() {
                    self.submit(Mode::Play, vec![d.to_string_lossy().into_owned()]);
                }
            }
        }
    }

    fn run(&mut self, acts: Vec<Act>, ctx: &Context) {
        for a in acts {
            match a {
                Act::PlayIndex(i) => self.play_index(i, ctx),
                Act::Toggle => self.toggle(ctx),
                Act::Next => self.advance(1, false, ctx),
                Act::Prev => self.prev(ctx),
                Act::Seek(f) => {
                    if let Some(d) = self.player.duration {
                        self.player.seek(d.mul_f32(f.clamp(0.0, 0.999)));
                    }
                }
                Act::Volume(v) => self.player.set_volume(v),
                Act::Remove(i) => {
                    if i < self.queue.len() {
                        self.queue.remove(i);
                        self.history.clear();
                        match self.current {
                            Some(c) if c == i => {
                                self.player.stop();
                                self.current = None;
                            }
                            Some(c) if c > i => self.current = Some(c - 1),
                            _ => {}
                        }
                    }
                }
                Act::RemoveRange(a, b) => {
                    let b = b.min(self.queue.len());
                    if a < b {
                        self.queue.drain(a..b);
                        self.history.clear();
                        match self.current {
                            Some(c) if c >= a && c < b => {
                                self.player.stop();
                                self.current = None;
                            }
                            Some(c) if c >= b => self.current = Some(c - (b - a)),
                            _ => {}
                        }
                    }
                }
                Act::Bascule(d) => {
                    if !self.ouvertes.remove(&d) {
                        self.ouvertes.insert(d);
                    }
                }
                Act::Move(from, to) => {
                    let len = self.queue.len();
                    if from < len && to <= len && to != from && to != from + 1 {
                        let t = self.queue.remove(from);
                        let dest = if to > from { to - 1 } else { to };
                        self.queue.insert(dest, t);
                        self.current = self.current.map(|c| {
                            if c == from {
                                dest
                            } else {
                                let c = if from < c { c - 1 } else { c };
                                if dest <= c { c + 1 } else { c }
                            }
                        });
                        self.history.clear();
                    }
                }
                Act::PlayNext(i) => {
                    if let Some(c) = self.current {
                        if i != c && i < self.queue.len() {
                            let t = self.queue.remove(i);
                            let c = if i < c { c - 1 } else { c };
                            self.queue.insert(c + 1, t);
                            self.current = Some(c);
                        }
                    }
                }
                Act::Clear => {
                    self.player.stop();
                    self.queue.clear();
                    self.history.clear();
                    self.current = None;
                    ctx.send_viewport_cmd(ViewportCommand::Title(os::APP.into()));
                }
                Act::AddFolder => {
                    if let Some(d) = rfd::FileDialog::new().set_title(tr("Ajouter un dossier")).pick_folder() {
                        let mode = if self.queue.is_empty() { Mode::Play } else { Mode::Enqueue };
                        self.submit(mode, vec![d.to_string_lossy().into_owned()]);
                    }
                }
                Act::AddFiles => {
                    if let Some(f) = rfd::FileDialog::new().add_filter("Audio", library::AUDIO_EXT).pick_files() {
                        let mode = if self.queue.is_empty() { Mode::Play } else { Mode::Enqueue };
                        self.submit(mode, f.into_iter().map(|p| p.to_string_lossy().into_owned()).collect());
                    }
                }
                Act::Reveal(i) => match self.queue.get(i).map(|t| &t.source) {
                    Some(Source::Local(p)) => {
                        let _ = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn();
                    }
                    Some(Source::YouTube(id)) => {
                        let _ = std::process::Command::new("explorer").arg(format!("https://www.youtube.com/watch?v={}", id)).spawn();
                    }
                    None => {}
                },
                Act::YtSearch => {
                    let q = self.yt_query.trim().to_string();
                    if !q.is_empty() {
                        self.yt_seq += 1;
                        self.yt_busy = true;
                        let (seq, tx, ctx) = (self.yt_seq, self.yt_tx.clone(), ctx.clone());
                        std::thread::spawn(move || {
                            let r = if youtube::looks_like_url(&q) { youtube::expand_url(&q) } else { youtube::search(&q, 20) };
                            let _ = tx.send((seq, r));
                            ctx.request_repaint();
                        });
                    }
                }
                Act::YtAdd(i) => {
                    if let Some(t) = self.yt_results.get(i).cloned() {
                        self.queue.push(t);
                        self.toast(tr("+1 DANS LA FILE"), false);
                        if self.player.state == State::Stopped && self.current.is_none() {
                            self.play_index(self.queue.len() - 1, ctx);
                        }
                    }
                }
                Act::YtPlay(i) => {
                    if let Some(t) = self.yt_results.get(i).cloned() {
                        let at = self.current.map(|c| c + 1).unwrap_or(self.queue.len()).min(self.queue.len());
                        self.queue.insert(at, t);
                        self.play_index(at, ctx);
                    }
                }
                Act::YtAddAll => {
                    let n = self.yt_results.len();
                    let start = self.queue.len();
                    self.queue.extend(self.yt_results.iter().cloned());
                    self.toast(f!("+{} DANS LA FILE", n), false);
                    if self.player.state == State::Stopped && n > 0 {
                        self.play_index(start, ctx);
                    }
                }
                Act::Shuffle => {
                    self.shuffle = !self.shuffle;
                    self.history.clear();
                }
                Act::Repeat => {
                    self.repeat = match self.repeat {
                        Repeat::Off => Repeat::All,
                        Repeat::All => Repeat::One,
                        Repeat::One => Repeat::Off,
                    }
                }
                Act::Theme(i) => {
                    self.theme = i;
                    self.dark = i != 0;
                    theme::apply(ctx, &self.pal());
                }
                Act::Accent(a) => {
                    self.accent = a;
                    theme::apply(ctx, &self.pal());
                }
                Act::Register(on) => {
                    let r = if on { os::register().map(Some) } else { os::unregister().map(|_| None) };
                    match r {
                        Ok(Some((m, complet))) => self.toast(m, !complet),
                        Ok(None) => self.toast(tr("MENU CLIC DROIT RETIRÉ"), false),
                        Err(e) => self.toast(e.to_string(), true),
                    }
                    self.registered = os::is_registered();
                }
                Act::Minimize => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                Act::CloseToTray => self.close_to_tray = !self.close_to_tray,
                Act::Close => ctx.send_viewport_cmd(ViewportCommand::Close),
                Act::Mini => self.set_mini(!self.mini, ctx),
                Act::UpdateYtdlp => self.update_ytdlp(ctx),
                Act::Langue(l) => {
                    self.langue = Some(l);
                    langue::choisit(self.langue);
                }
                Act::ChercheVersions(oui) => {
                    self.cherche_versions = oui;
                    if oui {
                        self.cherche_version(ctx);
                    } else {
                        self.maj = None;
                    }
                }
                Act::MetAJour => self.met_a_jour(ctx),
                Act::HotkeyCapture(i) => {
                    self.hk_capture = if self.hk_capture == Some(i) { None } else { Some(i) };
                    self.hk_dirty = true;
                }
                Act::HotkeyClear(i) => {
                    self.hotkeys[i] = None;
                    self.hk_capture = None;
                    self.hk_dirty = true;
                }
                Act::HotkeyReset => {
                    self.hotkeys = crate::hotkeys::defaults();
                    self.hk_capture = None;
                    self.hk_dirty = true;
                }
            }
        }
    }

    // ───────────────────────── dessin ─────────────────────────

    fn titlebar(&self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let pal = self.pal();
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click_and_drag());
        if resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
        let p = ui.painter();
        p.circle_filled(pos2(rect.left() + 4.0, rect.center().y), 4.0, pal.accent);
        p.text(pos2(rect.left() + 16.0, rect.center().y), Align2::LEFT_CENTER, "DOTPLAYER", mono(11.0), pal.ink);
        if let Some(m) = &self.maj {
            let t = if m.en_cours { tr("TÉLÉCHARGEMENT…").into() } else { f!("METTRE À JOUR : {}", m.neuve.version) };
            let g = p.layout_no_wrap(t, mono(10.5), pal.on_accent);
            let z = Rect::from_min_size(pos2(rect.left() + 92.0, rect.center().y - 10.0), vec2(g.size().x + 18.0, 20.0));
            p.rect_filled(z, 10.0, if m.en_cours { pal.dim } else { pal.accent });
            p.galley(z.center() - g.size() / 2.0, g, pal.on_accent);
            let r = ui.interact(z, ui.id().with("maj"), Sense::click());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr("METTRE À JOUR")));
            if r.on_hover_text(tr("Télécharge la nouvelle version, l'installe et rouvre DotPlayer")).clicked() {
                acts.push(Act::MetAJour);
            }
        } else {
            p.text(pos2(rect.left() + 92.0, rect.center().y), Align2::LEFT_CENTER, env!("CARGO_PKG_VERSION"), mono(11.0), pal.dim);
        }

        let btn = |i: f32, id: &str| {
            let c = pos2(rect.right() - 9.0 - i * 26.0, rect.center().y);
            let r = Rect::from_center_size(c, vec2(20.0, 20.0));
            (c, ui.interact(r, ui.id().with(id), Sense::click()))
        };
        let (c_close, close) = btn(0.0, "close");
        let (c_min, min) = btn(1.0, "min");
        let (c_mini, mini) = btn(2.0, "mini");
        p.circle_filled(c_mini, 8.0, if mini.hovered() { pal.line } else { pal.key_down });
        p.rect_stroke(Rect::from_center_size(c_mini + vec2(0.0, 1.5), vec2(7.0, 4.0)), 0.5, Stroke::new(1.3, pal.ink));
        if mini.on_hover_text(tr("mini-lecteur")).clicked() {
            acts.push(Act::Mini);
        }
        p.circle_filled(c_close, 8.0, if close.hovered() { pal.accent } else { pal.key_down });
        p.line_segment([c_close + vec2(-3.0, -3.0), c_close + vec2(3.0, 3.0)], Stroke::new(1.5, if close.hovered() { pal.on_accent } else { pal.ink }));
        p.line_segment([c_close + vec2(-3.0, 3.0), c_close + vec2(3.0, -3.0)], Stroke::new(1.5, if close.hovered() { pal.on_accent } else { pal.ink }));
        p.circle_filled(c_min, 8.0, if min.hovered() { pal.line } else { pal.key_down });
        p.line_segment([c_min + vec2(-3.5, 0.0), c_min + vec2(3.5, 0.0)], Stroke::new(1.5, pal.ink));
        if close.clicked() {
            acts.push(Act::Close);
        }
        if min.clicked() {
            acts.push(Act::Minimize);
        }
    }

    fn display(&mut self, ui: &mut Ui, mini: bool) -> Response {
        let pal = self.pal();
        let t = self.t0.elapsed().as_secs_f64();
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), if mini { 132.0 } else if self.viz == VIZ_BOBINES { 236.0 } else { 190.0 }), Sense::click());
        // clic simple : visualisation suivante ; attendre de savoir si c'est un double-clic
        if resp.double_clicked() {
            self.viz_click = None;
        } else if resp.clicked() {
            self.viz_click = Some(Instant::now());
        }
        if self.viz_click.is_some_and(|t| t.elapsed() > Duration::from_millis(320)) {
            self.viz_click = None;
            self.viz = (self.viz + 1) % VIZ_MODES;
        }
        let p = ui.painter().clone();
        if pal.dark {
            p.rect_filled(rect, 18.0, pal.disp_bg);
            p.rect_stroke(rect, 18.0, Stroke::new(1.0, pal.line));
        } else {
            p.rect_filled(rect.expand(3.0), 16.0, pal.key_shadow);
            p.rect_filled(rect, 14.0, pal.disp_bg);
        }
        let inner = rect.shrink2(vec2(16.0, 14.0));
        let track = self.current.and_then(|c| self.queue.get(c));

        // ligne d'état
        let sp = 2.2;
        let state = match self.player.state {
            State::Playing => "PLAY",
            State::Paused => "PAUSE",
            State::Loading => {
                if (t * 3.0) as i64 % 2 == 0 {
                    "LOAD"
                } else {
                    "    "
                }
            }
            State::Stopped => "STOP",
        };
        let counter = match self.current {
            Some(c) => format!(" {:03}/{:03}", c + 1, self.queue.len()),
            None => format!(" ---/{:03}", self.queue.len()),
        };
        let st_col = if self.player.state == State::Loading { pal.accent } else { pal.dot_on };
        let w0 = dm::draw_text(&p, inner.left_top(), state, sp, st_col);
        dm::draw_text(&p, inner.left_top() + vec2(w0, 0.0), &counter, sp, pal.dot_dim);
        let flags = format!(
            "{}{}{}",
            match track {
                Some(t) if t.is_youtube() => "YT",
                Some(_) => "LOC",
                None => "",
            },
            if self.shuffle { " RND" } else { "" },
            match self.repeat {
                Repeat::Off => "",
                Repeat::All => " RPT",
                Repeat::One => " RP1",
            }
        );
        let fw = dm::text_cols(&flags) as f32 * sp;
        dm::draw_text(&p, pos2(inner.right() - fw, inner.top()), &flags, sp, pal.dot_dim);

        // titre
        let tp = 4.0;
        let mut y = inner.top() + 7.0 * sp + 12.0;
        let title_rect = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), 7.0 * tp));
        let title = track.map(|t| t.title.clone()).unwrap_or_else(|| "DOTPLAYER".into());
        dm::draw_grid(&p, title_rect, tp, pal.dot_off);
        if dm::coverage(&title) >= 0.6 {
            dm::marquee(&p, title_rect, &title, tp, pal.dot_on, t);
        } else {
            let g = elided(&p, &title, sans(22.0), pal.dot_on, inner.width());
            p.galley(pos2(inner.left(), title_rect.center().y - g.size().y / 2.0), g, pal.dot_on);
        }
        y += 7.0 * tp + 8.0;

        // sous-titre ou message
        let toast = self.toast.as_ref().filter(|t| t.1.elapsed() < Duration::from_secs(4));
        let lecture_dossier = self.scan_progress.filter(|_| self.pending_jobs > 0).map(|(n, total)| f!("LECTURE DU DOSSIER · {}/{}", n, total));
        let (sub, sub_col) = match (toast, track) {
            (Some((m, _, err)), _) => (m.to_uppercase(), if *err { pal.accent } else { pal.dot_on }),
            (None, Some(_)) if lecture_dossier.is_some() => (lecture_dossier.clone().unwrap_or_default(), pal.dot_dim),
            (None, Some(t)) => {
                let s = if t.album.is_empty() { t.artist.clone() } else { format!("{}  ·  {}", t.artist, t.album) };
                (s.to_uppercase(), pal.dot_dim)
            }
            (None, None) if self.pending_jobs > 0 => (lecture_dossier.clone().unwrap_or_else(|| tr("LECTURE DU DOSSIER…").into()), pal.dot_dim),
            (None, None) => (tr("CLIC DROIT SUR UN DOSSIER · OU GLISSE-LE ICI").into(), pal.dot_dim),
        };
        let bobines = !mini && self.viz == VIZ_BOBINES;
        if bobines {
            // les bobines prennent la place de la ligne artiste · album ; un message passe par-dessus
            let area = Rect::from_min_size(pos2(inner.left(), y - 4.0), vec2(inner.width(), 8.0 * 5.0 + 22.0 + 46.0 + 4.0));
            let avance = self.avance_cassette();
            let packs = rayons_bande(avance);
            let dt = self.bobines_t.elapsed().as_secs_f32().min(0.1);
            self.bobines_t = Instant::now();
            if self.player.state == State::Playing {
                for (a, r) in self.bobines.iter_mut().zip(packs) {
                    *a = (*a - dt * 1540.0 / r).rem_euclid(360.0);
                }
            }
            dessine_bobines(&p, area, &pal, self.bobines, packs);
            if toast.is_some() || track.is_none() || lecture_dossier.is_some() {
                let g = elided(&p, &sub, sans(12.5), sub_col, inner.width() - 40.0);
                let r = Rect::from_center_size(pos2(area.center().x, area.bottom() - 10.0), g.size() + vec2(16.0, 6.0));
                p.rect_filled(r, 6.0, pal.disp_bg);
                p.galley(r.min + vec2(8.0, 3.0), g, sub_col);
            }
            y = area.bottom() + 10.0;
        } else if !mini {
            let g = elided(&p, &sub, sans(12.5), sub_col, inner.width());
            p.galley(pos2(inner.left(), y), g, sub_col);
            y += 22.0;
        }

        // visualiseur
        let vp = 5.0;
        let rows = if mini { 3 } else { 8 };
        let cols = (inner.width() / vp).floor() as usize;
        let ox = inner.left() + (inner.width() - cols as f32 * vp) / 2.0;
        let area = Rect::from_min_size(pos2(ox, y), vec2(cols as f32 * vp, rows as f32 * vp));
        // le mini-lecteur n'a pas la place des bobines : spectre à la place
        match if bobines { usize::MAX } else if self.viz == VIZ_BOBINES { 0 } else { self.viz } {
            usize::MAX => {}
            1 => {
                // oscilloscope : trait continu sur une ligne de base pointillée
                for c in 0..cols {
                    p.circle_filled(pos2(ox + c as f32 * vp + vp / 2.0, area.center().y), vp * 0.2, pal.dot_off);
                }
                let w = &self.spectrum.wave;
                let n = (area.width() / 1.5) as usize;
                let half = area.height() / 2.0 - 1.5;
                let pts: Vec<egui::Pos2> = (0..=n)
                    .map(|k| {
                        let f = k as f32 / n as f32;
                        let v = w[((f * (w.len() - 1) as f32) as usize).min(w.len() - 1)];
                        pos2(area.left() + f * area.width(), area.center().y - (v * 1.8).clamp(-1.0, 1.0) * half)
                    })
                    .collect();
                p.add(Shape::line(pts, Stroke::new(if mini { 1.4 } else { 1.8 }, pal.dot_on)));
            }
            2 => {
                // spectre en traits fins, crêtes en couleur d'accent
                let pitch = 7.0;
                let n = (area.width() / pitch).floor() as usize;
                let x0 = area.left() + (area.width() - (n as f32 - 1.0) * pitch) / 2.0;
                let (top, bottom) = (area.top() + 2.0, area.bottom() - 1.0);
                for k in 0..n {
                    let f = k as f32 * (NB - 1) as f32 / (n.max(2) - 1) as f32;
                    let (i0, t) = (f.floor() as usize, f.fract());
                    let i1 = (i0 + 1).min(NB - 1);
                    let lerp = |a: &[f32; NB]| a[i0] * (1.0 - t) + a[i1] * t;
                    let (lvl, pk) = (lerp(&self.spectrum.bands), lerp(&self.spectrum.peaks));
                    let x = x0 + k as f32 * pitch;
                    let h = bottom - top;
                    p.line_segment([pos2(x, bottom), pos2(x, bottom - h)], Stroke::new(2.0, pal.dot_off));
                    if lvl > 0.01 {
                        p.line_segment([pos2(x, bottom), pos2(x, bottom - lvl * h)], Stroke::new(2.0, pal.dot_on));
                    }
                    if pk > 0.04 {
                        let yy = bottom - pk * h - 3.0;
                        p.line_segment([pos2(x - 2.5, yy), pos2(x + 2.5, yy)], Stroke::new(1.6, pal.accent));
                    }
                }
            }
            _ => {
                for c in 0..cols {
                    let band = (c * NB / cols.max(1)).min(NB - 1);
                    let lvl = (self.spectrum.bands[band] * rows as f32).round() as usize;
                    for r in 0..rows {
                        let center = pos2(ox + c as f32 * vp + vp / 2.0, y + (rows - 1 - r) as f32 * vp + vp / 2.0);
                        let col = if r < lvl {
                            if r + 1 == lvl && lvl >= 3 {
                                pal.accent
                            } else {
                                pal.dot_on
                            }
                        } else {
                            pal.dot_off
                        };
                        p.circle_filled(center, vp * 0.34, col);
                    }
                }
            }
        }
        if !bobines {
            y += rows as f32 * vp + if mini { 7.0 } else { 10.0 };
        }

        // temps
        let tp2 = 2.8;
        let dur = self.player.duration.or(track.and_then(|t| t.duration));
        let pos = match (self.seek_drag, dur) {
            (Some(f), Some(d)) => d.mul_f32(f),
            _ => self.player.position(),
        };
        let shown_pos = if self.player.state == State::Stopped { None } else { Some(pos) };
        dm::draw_text(&p, pos2(inner.left(), y), &fmt_dur(shown_pos), tp2, pal.dot_on);
        let right = match (dur, shown_pos) {
            (Some(d), Some(ps)) => format!("-{}", fmt_dur(Some(d.saturating_sub(ps)))),
            (d, _) => fmt_dur(d),
        };
        let rw = dm::text_cols(&right) as f32 * tp2;
        dm::draw_text(&p, pos2(inner.right() - rw, y), &right, tp2, pal.dot_dim);
        // volume centré entre les deux temps, seulement s'il y a la place (mini-lecteur)
        let vol = format!("VOL {:03}", (self.player.volume * 100.0).round() as i32);
        let vw = dm::text_cols(&vol) as f32 * sp;
        let lw = dm::text_cols(&fmt_dur(shown_pos)) as f32 * tp2;
        let (gap_l, gap_r) = (inner.left() + lw + 10.0, inner.right() - rw - 10.0);
        if gap_r - gap_l >= vw {
            let x = (inner.center().x - vw / 2.0).clamp(gap_l, gap_r - vw);
            dm::draw_text(&p, pos2(x, y + (7.0 * tp2 - 7.0 * sp) / 2.0), &vol, sp, pal.dot_dim);
        }
        resp
    }

    /// Part de la cassette en cours déjà jouée, de 0 à 1 : la bande passe de la bobine de gauche à celle de droite.
    fn avance_cassette(&self) -> f32 {
        let Some(c) = self.current.filter(|&c| c < self.queue.len()) else { return 0.0 };
        let pos = self.player.position();
        let d = library::dossier(&self.queue[c]);
        let mut debut = c;
        while debut > 0 && d.is_some() && library::dossier(&self.queue[debut - 1]) == d {
            debut -= 1;
        }
        let mut fin = c + 1;
        while fin < self.queue.len() && d.is_some() && library::dossier(&self.queue[fin]) == d {
            fin += 1;
        }
        let duree = |t: &Track| t.duration.unwrap_or_default();
        let avant: Duration = self.queue[debut..c].iter().map(duree).sum();
        let tout: Duration = self.queue[debut..fin].iter().map(duree).sum();
        if tout.is_zero() {
            return 0.0;
        }
        ((avant + pos).as_secs_f32() / tout.as_secs_f32()).clamp(0.0, 1.0)
    }

    fn progress(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let pal = self.pal();
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click_and_drag());
        let dur = self.player.duration.filter(|d| !d.is_zero());
        let frac_at = |x: f32| ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        if dur.is_some() && resp.is_pointer_button_down_on() {
            if let Some(pp) = resp.interact_pointer_pos() {
                self.seek_drag = Some(frac_at(pp.x));
            }
        }
        if resp.drag_stopped() || resp.clicked() {
            if let Some(f) = self.seek_drag.take() {
                acts.push(Act::Seek(f));
            }
        }
        let frac = self.seek_drag.unwrap_or_else(|| match dur {
            Some(d) if self.player.state != State::Stopped => (self.player.position().as_secs_f32() / d.as_secs_f32()).clamp(0.0, 1.0),
            _ => 0.0,
        });
        let p = ui.painter();
        let pitch = 6.0;
        let n = (rect.width() / pitch).floor() as usize;
        let cy = rect.center().y;
        for i in 0..n {
            let x = rect.left() + pitch / 2.0 + i as f32 * pitch;
            let lit = (x - rect.left()) / rect.width() <= frac && self.player.state != State::Stopped;
            p.circle_filled(pos2(x, cy), if lit { 1.9 } else { 1.4 }, if lit { pal.ink } else { pal.line });
        }
        if self.player.state != State::Stopped {
            let x = rect.left() + frac * rect.width();
            p.circle_filled(pos2(x, cy), if resp.hovered() || self.seek_drag.is_some() { 6.5 } else { 5.0 }, pal.accent);
        }
    }

    fn key(&self, ui: &mut Ui, size: egui::Vec2, accent: bool, led: Option<bool>, icon: impl FnOnce(&Painter, Rect, Color32)) -> Response {
        let pal = self.pal();
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let p = ui.painter();
        let pressed = resp.is_pointer_button_down_on();
        let r = if pal.dark { size.y.min(size.x) / 2.0 } else { 12.0 };
        let mut face = rect;
        if !pal.dark {
            p.rect_filled(rect.translate(vec2(0.0, 2.5)), r, pal.key_shadow);
        }
        if pressed {
            face = face.translate(vec2(0.0, if pal.dark { 0.0 } else { 2.0 }));
        }
        let fill = if accent {
            if pressed {
                pal.accent.gamma_multiply(0.85)
            } else {
                pal.accent
            }
        } else if pressed || resp.hovered() {
            pal.key_down
        } else {
            pal.key
        };
        p.rect_filled(face, r, fill);
        if pal.dark && !accent {
            p.rect_stroke(face, r, Stroke::new(1.0, pal.line));
        }
        if let Some(on) = led {
            let c = if size.y < 30.0 {
                // petite touche : LED à droite, à mi-hauteur de l'icône
                pos2(face.right() - 11.0, face.center().y)
            } else if pal.dark {
                pos2(face.center().x, face.top() + 9.0)
            } else {
                face.right_top() + vec2(-10.0, 10.0)
            };
            p.circle_filled(c, 2.6, if on { pal.accent } else { pal.line });
        }
        icon(p, face, if accent { pal.on_accent } else { pal.ink });
        resp
    }

    /// Bouton discret : pas de touche, seulement l'icône et sa LED. L'icône est
    /// atténuée quand le mode est coupé ; un léger fond apparaît au survol.
    fn flat_toggle(&self, ui: &mut Ui, size: egui::Vec2, on: bool, icon: impl FnOnce(&Painter, Rect, Color32)) -> Response {
        let pal = self.pal();
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        let p = ui.painter();
        if resp.hovered() || resp.is_pointer_button_down_on() {
            p.rect_filled(rect, size.y / 2.0, pal.key_down.gamma_multiply(if resp.is_pointer_button_down_on() { 1.0 } else { 0.6 }));
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        p.circle_filled(pos2(rect.right() - 11.0, rect.center().y), 2.6, if on { pal.accent } else { pal.line });
        icon(p, rect, if on { pal.ink } else { pal.dim });
        resp
    }

    fn knob(&self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let pal = self.pal();
        let size = 64.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
        let mut v = self.player.volume;
        if resp.dragged() {
            let d = resp.drag_delta();
            v += (d.x - d.y) * 0.005;
        }
        if resp.hovered() {
            let s = ui.input(|i| i.smooth_scroll_delta.y);
            v += s * 0.0012;
        }
        if resp.double_clicked() {
            v = 0.8;
        }
        if (v - self.player.volume).abs() > 1e-4 {
            acts.push(Act::Volume(v.clamp(0.0, 1.0)));
        }
        let v = v.clamp(0.0, 1.0);
        let p = ui.painter();
        let c = rect.center();
        let start = 135f32.to_radians();
        let sweep = 270f32.to_radians();
        let ticks = 19;
        for i in 0..ticks {
            let f = i as f32 / (ticks - 1) as f32;
            let a = start + f * sweep;
            let lit = f <= v + 1e-3 && v > 0.0;
            p.circle_filled(c + vec2(a.cos(), a.sin()) * 29.0, if lit { 1.9 } else { 1.4 }, if lit { pal.accent } else { pal.line });
        }
        if !pal.dark {
            p.circle_filled(c + vec2(0.0, 2.0), 21.0, pal.key_shadow);
        }
        p.circle_filled(c, 21.0, if resp.hovered() || resp.dragged() { pal.key_down } else { pal.key });
        if pal.dark {
            p.circle_stroke(c, 21.0, Stroke::new(1.0, pal.line));
        }
        let a = start + v * sweep;
        let dir = vec2(a.cos(), a.sin());
        p.line_segment([c + dir * 7.0, c + dir * 16.0], Stroke::new(3.0, pal.ink));
    }

    fn transport(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let pal = self.pal();
        let playing = matches!(self.player.state, State::Playing) || (self.player.state == State::Loading && self.player.pending_play);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let k = vec2(58.0, 58.0);
            if self.key(ui, k, false, None, |p, r, c| icon_prev(p, r, c)).clicked() {
                acts.push(Act::Prev);
            }
            if self.key(ui, vec2(72.0, 58.0), true, None, |p, r, c| if playing { icon_pause(p, r, c) } else { icon_play(p, r, c) }).clicked() {
                acts.push(Act::Toggle);
            }
            if self.key(ui, k, false, None, |p, r, c| icon_next(p, r, c)).clicked() {
                acts.push(Act::Next);
            }
            // bloc RND/RPT + volume calé sur le bord droit de l'écran
            ui.add_space((ui.available_width() - 46.0 - 64.0 - 2.0 * 10.0).max(4.0));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                let s = vec2(46.0, 25.0);
                if self.flat_toggle(ui, s, self.shuffle, icon_shuffle).on_hover_text(tr("Lecture aléatoire")).clicked() {
                    acts.push(Act::Shuffle);
                }
                let one = self.repeat == Repeat::One;
                let tip = match self.repeat {
                    Repeat::Off => tr("Répéter : non"),
                    Repeat::All => tr("Répéter : toute la file"),
                    Repeat::One => tr("Répéter : ce morceau"),
                };
                if self.flat_toggle(ui, s, self.repeat != Repeat::Off, |p, r, c| icon_repeat(p, r, c, one)).on_hover_text(tip).clicked() {
                    acts.push(Act::Repeat);
                }
            });
            ui.vertical(|ui| {
                ui.add_space(-3.0);
                self.knob(ui, acts);
            });
        });
        let _ = pal;
    }

    fn tabs(&mut self, ui: &mut Ui) {
        let pal = self.pal();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (tab, name) in [(Tab::Queue, tr("FILE")), (Tab::YouTube, "YOUTUBE"), (Tab::System, tr("SYSTÈME"))] {
                let g = ui.painter().layout_no_wrap(name.into(), mono(11.0), pal.ink);
                let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 24.0, 26.0), Sense::click());
                let active = self.tab == tab;
                let p = ui.painter();
                if active {
                    p.rect_filled(rect, 13.0, pal.ink);
                } else if resp.hovered() {
                    p.rect_stroke(rect, 13.0, Stroke::new(1.0, pal.line));
                }
                caps_text(&p, rect.center(), name, mono(11.0), if active { pal.body } else if resp.hovered() { pal.ink } else { pal.dim });
                if resp.clicked() {
                    self.tab = tab;
                }
            }
            if self.tab == Tab::Queue && !self.queue.is_empty() {
                let total: Duration = self.queue.iter().filter_map(|t| t.duration).sum();
                let s = total.as_secs();
                let txt = f!("{} PISTES · {}H{}", self.queue.len(), s / 3600, format!("{:02}", (s / 60) % 60));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(txt).font(mono(10.5)).color(pal.dim));
                });
            }
        });
    }

    fn chip(&self, ui: &mut Ui, text: &str, accent: bool) -> Response {
        let pal = self.pal();
        let g = ui.painter().layout_no_wrap(text.into(), mono(10.5), pal.ink);
        let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 18.0, 24.0), Sense::click());
        let p = ui.painter();
        let (fill, fg) = if accent {
            (pal.accent, pal.on_accent)
        } else if resp.hovered() {
            (pal.ink, pal.body)
        } else {
            (Color32::TRANSPARENT, pal.ink)
        };
        p.rect_filled(rect, 12.0, fill);
        if !accent {
            p.rect_stroke(rect, 12.0, Stroke::new(1.0, if resp.hovered() { pal.ink } else { pal.line }));
        }
        caps_text(p, rect.center(), text, mono(10.5), fg);
        resp
    }

    fn track_row(&self, ui: &mut Ui, idx: usize, t: &Track, current: bool, right_pad: f32) -> Response {
        self.track_row_ex(ui, idx, t, current, right_pad, false, None).0
    }

    /// Ligne de piste. Avec `tools`, le survol fait apparaître une poignée (glisser
    /// pour déplacer) et un bouton ✕ (retirer), renvoyés en plus de la ligne.
    /// `num` : numéro dans la cassette, à la place de la position dans la file.
    fn track_row_ex(&self, ui: &mut Ui, idx: usize, t: &Track, current: bool, right_pad: f32, tools: bool, num: Option<usize>) -> (Response, Option<RowTools>) {
        let pal = self.pal();
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
        let dragging = self.drag.is_some();
        let dragged = self.drag == Some(idx);
        let hot = (resp.contains_pointer() && !dragging) || dragged;
        let p = ui.painter();
        if dragged {
            p.rect_stroke(rect.shrink2(vec2(0.5, 1.5)), 8.0, Stroke::new(1.0, pal.line));
        } else if hot {
            p.rect_filled(rect.shrink2(vec2(0.0, 1.0)), 8.0, if pal.dark { pal.key } else { pal.key });
        }
        let left = rect.left() + 8.0;
        let cy = rect.center().y;
        if current {
            let playing = self.player.state == State::Playing;
            let tt = self.t0.elapsed().as_secs_f32();
            for k in 0..3 {
                let h = if playing { 2.0 + ((tt * 7.0 + k as f32 * 1.7).sin() * 0.5 + 0.5) * 3.0 } else { 1.0 };
                for j in 0..h.round() as i32 {
                    p.circle_filled(pos2(left + 3.0 + k as f32 * 5.0, cy + 6.0 - j as f32 * 4.0), 1.6, pal.accent);
                }
            }
        } else {
            let n = match num {
                Some(n) => format!("{:02}", n),
                None => format!("{:03}", idx + 1),
            };
            p.text(pos2(left, cy), Align2::LEFT_CENTER, n, mono(10.5), pal.dim);
        }
        let tx = left + 34.0;
        let dur = fmt_dur(t.duration);
        let right = rect.right() - 10.0 - right_pad;
        p.text(pos2(right, cy), Align2::RIGHT_CENTER, &dur, mono(10.5), pal.dim);
        let mut maxw = right - tx - 48.0;
        let mut row_tools = None;
        if tools && hot {
            // ✕ puis poignée, à gauche de la durée
            let del = Rect::from_center_size(pos2(right - 52.0, cy), vec2(24.0, 24.0));
            let grip = Rect::from_center_size(pos2(right - 78.0, cy), vec2(24.0, 28.0));
            let del_r = ui.interact(del, ui.id().with(("row-del", idx)), Sense::click()).on_hover_text(tr("Retirer de la file"));
            let grip_r = ui.interact(grip, ui.id().with(("row-grip", idx)), Sense::drag());
            let grip_r = if dragging { grip_r } else { grip_r.on_hover_text(tr("Glisser pour déplacer")) };
            if grip_r.hovered() || dragged {
                ui.ctx().set_cursor_icon(if dragging { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
            }
            let p = ui.painter();
            let gc = if grip_r.hovered() || dragged { pal.ink } else { pal.dim };
            for (dx, dy) in [(-2.5, -5.0), (2.5, -5.0), (-2.5, 0.0), (2.5, 0.0), (-2.5, 5.0), (2.5, 5.0)] {
                p.circle_filled(grip.center() + vec2(dx, dy), 1.5, gc);
            }
            let dc = if del_r.hovered() { pal.accent } else { pal.dim };
            if del_r.hovered() {
                p.circle_filled(del.center(), 11.0, pal.key_down);
            }
            let m = del.center();
            p.line_segment([m + vec2(-4.0, -4.0), m + vec2(4.0, 4.0)], Stroke::new(1.6, dc));
            p.line_segment([m + vec2(-4.0, 4.0), m + vec2(4.0, -4.0)], Stroke::new(1.6, dc));
            maxw -= 56.0;
            row_tools = Some(RowTools { del: del_r, grip: grip_r });
        }
        let p = ui.painter();
        if t.is_youtube() && row_tools.is_none() {
            let b = Rect::from_min_size(pos2(right - 66.0, cy - 7.0), vec2(20.0, 14.0));
            p.rect_stroke(b, 3.0, Stroke::new(1.0, pal.dim));
            caps_text(&p, b.center(), "YT", mono(8.5), pal.dim);
            maxw -= 26.0;
        }
        let tc = if current { pal.accent } else { pal.ink };
        let g = elided(p, &t.title, sans(14.0), tc, maxw);
        p.galley(pos2(tx, rect.top() + 6.0), g, tc);
        let sub = if t.album.is_empty() { t.artist.clone() } else { format!("{} · {}", t.artist, t.album) };
        let g = elided(p, &sub, sans(11.5), pal.dim, maxw);
        p.galley(pos2(tx, rect.top() + 24.0), g, pal.dim);
        (resp, row_tools)
    }

    fn queue_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let pal = self.pal();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if self.chip(ui, tr("+ DOSSIER"), false).clicked() {
                acts.push(Act::AddFolder);
            }
            if self.chip(ui, tr("+ FICHIERS"), false).clicked() {
                acts.push(Act::AddFiles);
            }
            if !self.queue.is_empty() && self.chip(ui, tr("VIDER"), false).clicked() {
                acts.push(Act::Clear);
            }
        });
        ui.add_space(6.0);
        if self.queue.is_empty() {
            let rect = ui.available_rect_before_wrap();
            let p = ui.painter();
            let txt = tr("VIDE");
            let pitch = 5.0;
            let w = dm::text_cols(txt) as f32 * pitch;
            dm::draw_text(p, pos2(rect.center().x - w / 2.0, rect.top() + 40.0), txt, pitch, pal.line);
            for (i, l) in [tr("Clic droit sur un dossier → « Lire avec DotPlayer »"), tr("ou glisse des dossiers / fichiers ici"), tr("ou cherche sur YouTube")].iter().enumerate() {
                p.text(pos2(rect.center().x, rect.top() + 100.0 + i as f32 * 20.0), Align2::CENTER_TOP, *l, sans(12.5), pal.dim);
            }
            return;
        }
        // cassettes : une par dossier ; la liste simple tant qu'il n'y en a pas au moins deux
        let cs = cassettes(&self.queue);
        let en_cassettes = cs.iter().filter(|c| c.dossier.is_some()).count() >= 2;
        let courante = self.current.and_then(|c| cs.iter().position(|k| k.debut <= c && c < k.fin));
        let dossier_courant = courante.and_then(|k| cs[k].dossier.clone());
        if dossier_courant != self.cassette_courante {
            // nouvelle cassette en cours : elle s'ouvre, les autres reprennent leur état replié
            self.ouvertes.clear();
            self.cassette_courante = dossier_courant;
        }
        let mut lignes = Vec::new();
        if en_cassettes {
            for (k, c) in cs.iter().enumerate() {
                match &c.dossier {
                    Some(d) => {
                        lignes.push(Ligne::Cassette(k));
                        if (courante == Some(k)) != self.ouvertes.contains(d) {
                            lignes.extend((c.debut..c.fin).map(Ligne::Piste));
                        }
                    }
                    None => lignes.extend((c.debut..c.fin).map(Ligne::Piste)),
                }
            }
        } else {
            lignes.extend((0..self.queue.len()).map(Ligne::Piste));
        }

        let mut sa = egui::ScrollArea::vertical().auto_shrink([false; 2]);
        if self.scroll_to_current {
            let rang = self.current.and_then(|c| lignes.iter().position(|l| *l == Ligne::Piste(c)).or(courante.and_then(|k| lignes.iter().position(|l| *l == Ligne::Cassette(k)))));
            if let Some(r) = rang {
                let h = ui.available_height();
                sa = sa.vertical_scroll_offset((r as f32 * ROW_H - h / 2.0 + ROW_H).max(0.0));
            }
            self.scroll_to_current = false;
        }
        ui.push_id("queue", |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let out = sa.show_rows(ui, ROW_H, lignes.len(), |ui, range| {
                let pointer = ui.ctx().pointer_latest_pos();
                let (first, last) = (range.start, range.end);
                let mut drop_at = None;
                let mut start_drag = None;
                for r in range {
                    let i = match lignes[r] {
                        Ligne::Cassette(k) => {
                            let c = &cs[k];
                            let ouverte = lignes.get(r + 1) == Some(&Ligne::Piste(c.debut));
                            let resp = self.cassette_row(ui, c, ouverte, acts);
                            if resp.clicked() {
                                if let Some(d) = &c.dossier {
                                    acts.push(Act::Bascule(d.clone()));
                                }
                            }
                            resp.context_menu(|ui| {
                                if menu_item(ui, tr("LIRE"), &self.pal()) {
                                    acts.push(Act::PlayIndex(c.debut));
                                    ui.close_menu();
                                }
                                if menu_item(ui, tr("AFFICHER DANS L'EXPLORATEUR"), &self.pal()) {
                                    acts.push(Act::Reveal(c.debut));
                                    ui.close_menu();
                                }
                                if menu_item(ui, tr("RETIRER LA CASSETTE"), &self.pal()) {
                                    acts.push(Act::RemoveRange(c.debut, c.fin));
                                    ui.close_menu();
                                }
                            });
                            continue;
                        }
                        Ligne::Piste(i) => i,
                    };
                    let t = &self.queue[i];
                    let num = if en_cassettes { cs.iter().find(|c| c.debut <= i && i < c.fin && c.dossier.is_some()).map(|c| i - c.debut + 1) } else { None };
                    let (resp, tools) = self.track_row_ex(ui, i, t, Some(i) == self.current, 0.0, true, num);
                    if let Some(tl) = &tools {
                        if tl.del.clicked() {
                            acts.push(Act::Remove(i));
                        }
                        if tl.grip.drag_started() {
                            start_drag = Some(i);
                        }
                    }
                    if let (Some(_), Some(pp)) = (self.drag, pointer) {
                        let rr = resp.rect;
                        if pp.y >= rr.top() && pp.y < rr.bottom() {
                            drop_at = Some(if pp.y < rr.center().y { i } else { i + 1 });
                        } else if r == first && pp.y < rr.top() {
                            drop_at = Some(i);
                        } else if r + 1 == last && pp.y >= rr.bottom() {
                            drop_at = Some(i + 1);
                        }
                        // repère d'insertion
                        if drop_at == Some(i) || (drop_at == Some(i + 1) && (r + 1 == last || lignes.get(r + 1) != Some(&Ligne::Piste(i + 1)))) {
                            let y = if drop_at == Some(i) { rr.top() } else { rr.bottom() };
                            let p = ui.painter();
                            p.hline(rr.left() + 4.0..=rr.right() - 4.0, y, Stroke::new(2.0, pal.accent));
                            p.circle_filled(pos2(rr.left() + 4.0, y), 3.0, pal.accent);
                        }
                    }
                    if resp.double_clicked() {
                        acts.push(Act::PlayIndex(i));
                    }
                    resp.context_menu(|ui| {
                        if menu_item(ui, tr("LIRE"), &self.pal()) {
                            acts.push(Act::PlayIndex(i));
                            ui.close_menu();
                        }
                        if self.current.is_some() && menu_item(ui, tr("LIRE ENSUITE"), &self.pal()) {
                            acts.push(Act::PlayNext(i));
                            ui.close_menu();
                        }
                        let open = if t.is_youtube() { tr("OUVRIR SUR YOUTUBE") } else { tr("AFFICHER DANS L'EXPLORATEUR") };
                        if menu_item(ui, open, &self.pal()) {
                            acts.push(Act::Reveal(i));
                            ui.close_menu();
                        }
                        if menu_item(ui, tr("RETIRER"), &self.pal()) {
                            acts.push(Act::Remove(i));
                            ui.close_menu();
                        }
                    });
                }
                (drop_at, start_drag)
            });
            if let Some(i) = out.inner.1 {
                self.drag = Some(i);
            }
            // glisser-déposer : défilement près des bords, dépôt au relâchement
            if let Some(from) = self.drag {
                let view = out.inner_rect;
                if let Some(pp) = ui.ctx().pointer_latest_pos() {
                    let edge = 36.0;
                    if pp.y < view.top() + edge {
                        ui.scroll_with_delta(vec2(0.0, 8.0));
                    } else if pp.y > view.bottom() - edge {
                        ui.scroll_with_delta(vec2(0.0, -8.0));
                    }
                }
                if !ui.input(|i| i.pointer.primary_down()) {
                    if let Some(to) = out.inner.0 {
                        acts.push(Act::Move(from, to));
                    }
                    self.drag = None;
                }
            }
        });
    }

    /// Ligne d'une cassette. Repliée : nom, artiste, pistes, durée et ▶. Ouverte : son étiquette.
    /// Un clic ouvre ou replie (géré par l'appelant), ▶ la lance depuis le début.
    fn cassette_row(&self, ui: &mut Ui, c: &Cassette, ouverte: bool, acts: &mut Vec<Act>) -> Response {
        let pal = self.pal();
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
        let p = ui.painter().clone();
        let cy = rect.center().y;
        let infos = if c.artiste.is_empty() { f!("{} PISTES", c.fin - c.debut) } else { f!("{} · {} PISTES", c.artiste.to_uppercase(), c.fin - c.debut) };
        let duree = fmt_dur(Some(c.duree));
        if ouverte {
            // l'étiquette, discrète : un fin trait d'accent à gauche, le titre en capitales
            let l = rect.shrink2(vec2(0.0, 4.0));
            if resp.hovered() {
                p.rect_filled(rect.shrink2(vec2(0.0, 1.0)), 8.0, pal.key);
            }
            p.rect_filled(Rect::from_min_size(pos2(l.left() + 2.0, l.top() + 3.0), vec2(2.0, l.height() - 6.0)), 1.0, pal.accent);
            let x = l.left() + 12.0;
            let droite = format!("{} · {}", f!("{} PISTES", c.fin - c.debut), duree);
            let dw = p.layout_no_wrap(droite.clone(), mono(10.0), pal.dim).size().x;
            let bas = l.bottom() - 7.0;
            p.text(pos2(l.right() - 10.0, bas), Align2::RIGHT_CENTER, &droite, mono(10.0), pal.dim);
            let g = elided(&p, &c.titre.to_uppercase(), mono(11.5), pal.ink, l.width() - 24.0);
            p.galley(pos2(x, l.top() + 3.0), g, pal.ink);
            let g = elided(&p, &c.artiste.to_uppercase(), mono(10.0), pal.dim, l.width() - 36.0 - dw);
            p.galley(pos2(x, bas - g.size().y / 2.0), g, pal.dim);
            return resp.on_hover_text(tr("Replier la cassette"));
        }
        if resp.hovered() {
            p.rect_filled(rect.shrink2(vec2(0.0, 1.0)), 8.0, pal.key);
        }
        // ▶ : lancer la cassette depuis le début
        let b = Rect::from_center_size(pos2(rect.right() - 20.0, cy), vec2(26.0, 26.0));
        let br = ui.interact(b, ui.id().with(("k7-play", c.debut)), Sense::click()).on_hover_text(tr("Lire la cassette"));
        p.circle_stroke(b.center(), 12.0, Stroke::new(1.0, if br.hovered() { pal.ink } else { pal.line }));
        let (cx, cy2) = (b.center().x + 1.0, b.center().y);
        p.add(Shape::convex_polygon(vec![pos2(cx - 3.0, cy2 - 4.5), pos2(cx + 4.5, cy2), pos2(cx - 3.0, cy2 + 4.5)], pal.ink, Stroke::NONE));
        if br.clicked() {
            acts.push(Act::PlayIndex(c.debut));
        }
        p.text(pos2(b.left() - 12.0, cy), Align2::RIGHT_CENTER, &duree, mono(10.5), pal.dim);
        let dw = p.layout_no_wrap(duree.clone(), mono(10.5), pal.dim).size().x;
        let maxw = b.left() - 24.0 - dw - (rect.left() + 10.0);
        let g = elided(&p, &c.titre, sans(14.0), pal.ink, maxw);
        p.galley(pos2(rect.left() + 10.0, cy - 1.0 - g.size().y), g, pal.ink);
        let g = elided(&p, &infos, mono(10.0), pal.dim, maxw);
        p.galley(pos2(rect.left() + 10.0, cy + 2.0), g, pal.dim);
        resp.on_hover_text(tr("Ouvrir la cassette"))
    }

    fn youtube_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let pal = self.pal();
        let missing = matches!(*self.ytdlp.lock().unwrap(), Some(None));
        if missing {
            ui.add_space(20.0);
            ui.label(egui::RichText::new(tr("YT-DLP INTROUVABLE")).font(mono(12.0)).color(pal.accent));
            ui.add_space(6.0);
            ui.label(egui::RichText::new(tr("Installe-le puis relance DotPlayer :")).color(pal.dim));
            ui.label(egui::RichText::new("winget install yt-dlp.yt-dlp DenoLand.Deno").font(mono(12.0)));
            ui.label(egui::RichText::new(tr("(ou place yt-dlp.exe à côté de dotplayer.exe)")).color(pal.dim).small());
            return;
        }
        ui.horizontal(|ui| {
            // GO calé à droite, le champ prend exactement la place restante
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.chip(ui, " GO ", true).clicked() {
                    acts.push(Act::YtSearch);
                }
                let te = egui::TextEdit::singleline(&mut self.yt_query)
                    .hint_text(tr("RECHERCHER OU COLLER UNE URL…"))
                    .font(sans(14.0))
                    .margin(vec2(10.0, 6.0));
                let r = ui.add_sized([ui.available_width(), 30.0], te);
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    acts.push(Act::YtSearch);
                }
            });
        });
        ui.add_space(6.0);
        if self.yt_busy {
            let n = (self.t0.elapsed().as_secs_f32() * 4.0) as usize % 4;
            let rect = ui.available_rect_before_wrap();
            dm::draw_text(ui.painter(), pos2(rect.left() + 6.0, rect.top() + 14.0), &f!("RECHERCHE{}", ".".repeat(n)), 3.0, pal.dim);
            return;
        }
        if self.yt_results.is_empty() {
            return;
        }
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(f!("{} RÉSULTATS · DOUBLE-CLIC = LIRE", self.yt_results.len())).font(mono(10.5)).color(pal.dim));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.chip(ui, tr("TOUT AJOUTER"), false).clicked() {
                    acts.push(Act::YtAddAll);
                }
            });
        });
        ui.add_space(4.0);
        ui.push_id("yt", |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical().auto_shrink([false; 2]).show_rows(ui, ROW_H, self.yt_results.len(), |ui, range| {
                for i in range {
                    let t = &self.yt_results[i];
                    let resp = self.track_row(ui, i, t, false, 28.0);
                    let c = pos2(resp.rect.right() - 12.0, resp.rect.center().y);
                    let add = ui.interact(Rect::from_center_size(c, vec2(26.0, 26.0)), ui.id().with(("add", i)), Sense::click());
                    let p = ui.painter();
                    p.circle_filled(c, 11.0, if add.hovered() { pal.accent } else { pal.key_down });
                    let col = if add.hovered() { pal.on_accent } else { pal.ink };
                    p.line_segment([c + vec2(-4.5, 0.0), c + vec2(4.5, 0.0)], Stroke::new(1.6, col));
                    p.line_segment([c + vec2(0.0, -4.5), c + vec2(0.0, 4.5)], Stroke::new(1.6, col));
                    if add.clicked() {
                        acts.push(Act::YtAdd(i));
                    } else if resp.double_clicked() {
                        acts.push(Act::YtPlay(i));
                    }
                    resp.context_menu(|ui| {
                        if menu_item(ui, tr("LIRE MAINTENANT"), &self.pal()) {
                            acts.push(Act::YtPlay(i));
                            ui.close_menu();
                        }
                        if menu_item(ui, tr("AJOUTER À LA FILE"), &self.pal()) {
                            acts.push(Act::YtAdd(i));
                            ui.close_menu();
                        }
                    });
                }
            });
        });
    }

    fn system_tab(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let pal = self.pal();
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            let section = |ui: &mut Ui, title: &str, value: &str, on: bool| {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.0, if on { pal.accent } else { pal.line });
                    ui.label(egui::RichText::new(title).font(mono(11.0)).color(pal.dim));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(value).font(mono(11.0)).color(pal.ink));
                    });
                });
            };

            section(ui, tr("MENU CLIC DROIT EXPLORATEUR"), if self.registered { tr("ACTIF") } else { tr("INACTIF") }, self.registered);
            ui.label(egui::RichText::new(tr("Ajoute « Lire avec DotPlayer » sur les dossiers, lecteurs et fichiers audio, plus « Ouvrir avec ». Windows 11 : sous « Afficher plus d'options » (Maj+F10).")).color(pal.dim).small());
            ui.horizontal(|ui| {
                if !self.registered && self.chip(ui, tr("INSTALLER"), true).clicked() {
                    acts.push(Act::Register(true));
                }
                if self.registered && self.chip(ui, tr("RETIRER"), false).clicked() {
                    acts.push(Act::Register(false));
                }
            });

            section(ui, tr("✕ FERME DANS LA ZONE DE NOTIFICATION"), if self.close_to_tray { tr("OUI") } else { tr("NON") }, self.close_to_tray);
            ui.label(egui::RichText::new(tr("La musique continue ; clic sur l'icône pour rouvrir, clic droit → Quitter.")).color(pal.dim).small());
            if self.chip(ui, tr("BASCULER"), false).clicked() {
                acts.push(Act::CloseToTray);
            }

            section(ui, tr("THÈME"), tr(theme::THEMES[self.theme.min(2)].0), true);
            ui.horizontal(|ui| {
                for (i, (name, _)) in theme::THEMES.iter().enumerate() {
                    if self.chip(ui, tr(name), i == self.theme).clicked() {
                        acts.push(Act::Theme(i));
                    }
                }
            });
            let nom_langue = Langue::TOUTES.iter().find(|(l, _)| *l == langue::courante()).map_or("", |x| x.1).to_uppercase();
            section(ui, tr("LANGUE"), &nom_langue, true);
            ui.horizontal_wrapped(|ui| {
                for (l, nom) in Langue::TOUTES {
                    if self.chip(ui, &nom.to_uppercase(), l == langue::courante()).clicked() {
                        acts.push(Act::Langue(l));
                    }
                }
            });
            section(ui, tr("COULEUR D'ACCENT"), if self.accent.is_some() { tr("PERSONNALISÉE") } else { tr("DU THÈME") }, self.accent.is_some());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let base = theme::THEMES[self.theme.min(2)].1.accent;
                let swatch = |ui: &mut Ui, c: Color32, selected: bool, tip: &str| {
                    let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                    ui.painter().circle_filled(r.center(), 9.0, c);
                    if selected {
                        ui.painter().circle_stroke(r.center(), 10.5, Stroke::new(1.5, pal.ink));
                    }
                    resp.on_hover_text(tip).clicked()
                };
                if swatch(ui, base, self.accent.is_none(), tr("accent du thème")) {
                    acts.push(Act::Accent(None));
                }
                for c in theme::ACCENTS {
                    let rgb = [(c >> 16) as u8, (c >> 8) as u8, c as u8];
                    if swatch(ui, Color32::from_rgb(rgb[0], rgb[1], rgb[2]), self.accent == Some(rgb), &format!("#{:06X}", c)) {
                        acts.push(Act::Accent(Some(rgb)));
                    }
                }
                let mut rgb = self.accent.unwrap_or([base.r(), base.g(), base.b()]);
                if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).on_hover_text(tr("autre couleur")).changed() {
                    acts.push(Act::Accent(Some(rgb)));
                }
            });

            section(ui, tr("NOUVELLES VERSIONS"), concat!("DOTPLAYER ", env!("CARGO_PKG_VERSION")), self.cherche_versions);
            ui.horizontal_wrapped(|ui| {
                for (oui, nom) in [(true, tr("SIGNALÉES")), (false, tr("IGNORÉES"))] {
                    if self.chip(ui, nom, self.cherche_versions == oui).clicked() {
                        acts.push(Act::ChercheVersions(oui));
                    }
                }
                if let Some(m) = &self.maj {
                    let t = if m.en_cours { tr("TÉLÉCHARGEMENT…").into() } else { f!("METTRE À JOUR : {}", m.neuve.version) };
                    if self.chip(ui, &t, true).clicked() {
                        acts.push(Act::MetAJour);
                    }
                }
            });

            let y = self.ytdlp.lock().unwrap().clone();
            let (yv, yon) = match &y {
                None => ("…".to_string(), false),
                Some(Some(v)) => (v.clone(), true),
                Some(None) => (tr("ABSENT").to_string(), false),
            };
            section(ui, "YT-DLP", &yv, yon);
            let upd = self.ytdlp_update.lock().unwrap().clone();
            ui.horizontal(|ui| {
                if self.chip(ui, tr("METTRE À JOUR"), false).clicked() {
                    acts.push(Act::UpdateYtdlp);
                }
                let (txt, ok) = upd.unwrap_or_else(|| {
                    let days = unix_now().saturating_sub(self.ytdlp_checked) / 86400;
                    (if self.ytdlp_checked == 0 { tr("jamais vérifié").into() } else { f!("vérifié il y a {} j · automatique chaque semaine", days) }, true)
                });
                ui.label(egui::RichText::new(txt).color(if ok { pal.dim } else { pal.accent }).small());
            });
            section(ui, tr("SORTIE AUDIO"), if self.player.has_output() { "WASAPI · OK" } else { tr("AUCUNE") }, self.player.has_output());
            section(ui, tr("TOUCHES MÉDIA / PANNEAU WINDOWS"), if self.media.is_some() { "OK" } else { tr("INDISPONIBLE") }, self.media.is_some());

            let n_ok = self.hk_ok.iter().filter(|x| **x).count();
            section(ui, tr("RACCOURCIS GLOBAUX"), &f!("{} ACTIFS", n_ok), n_ok > 0);
            ui.label(egui::RichText::new(tr("Fonctionnent même quand DotPlayer est en arrière-plan. Clic sur une combinaison puis appuie sur la nouvelle (Ctrl ou Alt obligatoire) ; Échap annule.")).color(pal.dim).small());
            for (i, name) in crate::hotkeys::ACTIONS.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.add_sized([130.0, 24.0], egui::Label::new(egui::RichText::new(tr(name)).color(pal.ink).small()).truncate());
                    let capturing = self.hk_capture == Some(i);
                    let text = if capturing {
                        tr("APPUIE…").to_string()
                    } else {
                        self.hotkeys[i].as_ref().map(|c| c.label()).unwrap_or_else(|| "—".into())
                    };
                    if self.chip(ui, &text, capturing).clicked() {
                        acts.push(Act::HotkeyCapture(i));
                    }
                    if self.hotkeys[i].is_some() && !capturing {
                        if !self.hk_ok.get(i).copied().unwrap_or(false) && self.hk_capture.is_none() {
                            ui.label(egui::RichText::new(tr("PRIS PAR UN AUTRE PROGRAMME")).color(pal.accent).small());
                        }
                        if self.chip(ui, "✕", false).on_hover_text(tr("retirer")).clicked() {
                            acts.push(Act::HotkeyClear(i));
                        }
                    }
                });
            }
            if self.chip(ui, tr("PAR DÉFAUT"), false).clicked() {
                acts.push(Act::HotkeyReset);
            }

            section(ui, tr("RACCOURCIS DE LA FENÊTRE"), "", false);
            for (k, v) in [
                (tr("ESPACE"), tr("lecture / pause")),
                ("← →", "-5 s / +5 s"),
                (tr("CTRL ← →"), tr("piste préc. / suiv.")),
                ("↑ ↓", tr("volume")),
                (tr("CTRL O"), tr("ouvrir un dossier")),
                (tr("MOLETTE"), tr("volume (survol du bouton)")),
            ] {
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.label(egui::RichText::new(format!("{:<9}", k)).font(mono(11.0)).color(pal.ink));
                    ui.label(egui::RichText::new(v).color(pal.dim).small());
                });
            }
        });
    }

    fn footer(&self, ui: &mut Ui) {
        let pal = self.pal();
        let rect = ui.max_rect();
        let grip = Rect::from_min_max(rect.right_bottom() - vec2(16.0, 16.0), rect.right_bottom() + vec2(8.0, 8.0));
        let r = ui.interact(grip, ui.id().with("grip"), Sense::drag());
        if r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed()) {
            ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(egui::ResizeDirection::SouthEast));
        }
        if r.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
        }
        let p = ui.painter();
        for (dx, dy) in [(0.0, 0.0), (-5.0, 0.0), (0.0, -5.0), (-10.0, 0.0), (-5.0, -5.0), (0.0, -10.0)] {
            p.circle_filled(rect.right_bottom() + vec2(dx + 4.0, dy + 4.0), 1.2, pal.dim);
        }
    }
}

// ───────────────────────── icônes ─────────────────────────

fn icon_play(p: &Painter, r: Rect, c: Color32) {
    let m = r.center() + vec2(2.0, 0.0);
    p.add(Shape::convex_polygon(vec![m + vec2(-7.0, -9.0), m + vec2(9.0, 0.0), m + vec2(-7.0, 9.0)], c, Stroke::NONE));
}
fn icon_pause(p: &Painter, r: Rect, c: Color32) {
    let m = r.center();
    p.rect_filled(Rect::from_center_size(m - vec2(5.0, 0.0), vec2(4.5, 18.0)), 1.0, c);
    p.rect_filled(Rect::from_center_size(m + vec2(5.0, 0.0), vec2(4.5, 18.0)), 1.0, c);
}
fn icon_prev(p: &Painter, r: Rect, c: Color32) {
    let m = r.center();
    p.rect_filled(Rect::from_center_size(m - vec2(7.0, 0.0), vec2(3.0, 14.0)), 0.5, c);
    p.add(Shape::convex_polygon(vec![m + vec2(7.0, -7.0), m + vec2(7.0, 7.0), m + vec2(-5.0, 0.0)], c, Stroke::NONE));
}
fn icon_next(p: &Painter, r: Rect, c: Color32) {
    let m = r.center();
    p.rect_filled(Rect::from_center_size(m + vec2(7.0, 0.0), vec2(3.0, 14.0)), 0.5, c);
    p.add(Shape::convex_polygon(vec![m + vec2(-7.0, -7.0), m + vec2(5.0, 0.0), m + vec2(-7.0, 7.0)], c, Stroke::NONE));
}
/// Entrée de menu contextuel : grande zone cliquable, texte en capitales, survol
/// marqué par un fond et un point d'accent.
fn menu_item(ui: &mut Ui, text: &str, pal: &Pal) -> bool {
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
fn small_icon_center(r: Rect) -> egui::Pos2 {
    r.center() - vec2(5.0, 0.0)
}
fn arrow_head(p: &Painter, tip: egui::Pos2, dir: egui::Vec2, c: Color32) {
    let n = vec2(-dir.y, dir.x);
    p.add(Shape::convex_polygon(vec![tip, tip - dir * 4.0 + n * 3.0, tip - dir * 4.0 - n * 3.0], c, Stroke::NONE));
}
/// Aléatoire : points dispersés, dans l'esprit de l'écran à matrice de points.
fn icon_shuffle(p: &Painter, r: Rect, c: Color32) {
    let m = small_icon_center(r);
    for (x, y) in [(-8.0, 3.0), (-5.0, -4.0), (-2.0, 5.0), (1.0, -1.0), (4.0, -5.0), (7.0, 2.0)] {
        p.circle_filled(m + vec2(x, y), 1.5, c);
    }
}
fn icon_repeat(p: &Painter, r: Rect, c: Color32, one: bool) {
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
fn caps_text(p: &Painter, center: egui::Pos2, text: &str, font: egui::FontId, color: Color32) {
    let g = p.layout_no_wrap(text.to_string(), font.clone(), color);
    let pos = center - g.size() / 2.0 + vec2(0.0, font.size * 0.12);
    p.galley(pos, g, color);
}


impl eframe::App for App {
    #[cfg(debug_assertions)]
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut egui::RawInput) {
        if let Some(e) = &mut self.essai {
            e.joue(ctx, raw);
        }
    }

    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.handle_events(ctx);
        self.suit_mise_a_jour(ctx);
        if std::mem::take(&mut self.start_mini) {
            self.set_mini(true, ctx);
        }
        self.hotkey_capture(ctx);
        if !self.mini {
            bords(ctx);
        }
        // mémoriser la géométrie du lecteur complet, jamais celle d'une fenêtre réduite
        if !self.mini && self.in_tray.is_none() {
            let g = ctx.input(|i| {
                let v = i.viewport();
                match (v.minimized, v.outer_rect, v.inner_rect) {
                    (Some(false), Some(o), Some(r)) if r.width() >= 360.0 && r.height() >= 560.0 => Some([o.min.x, o.min.y, r.width(), r.height()]),
                    _ => None,
                }
            });
            if g.is_some() {
                self.win = g;
            }
        }
        let active = self.player.state == State::Playing;
        let playing = active || (self.player.state == State::Loading && self.player.pending_play);
        let (title, artist) = self.current.and_then(|c| self.queue.get(c)).map(|t| (t.title.clone(), t.artist.clone())).unwrap_or_default();
        if let Some(t) = &mut self.thumb {
            t.update(playing);
            t.set_tray_info(&title, &artist, playing);
        }
        // ✕ / Alt+F4 : vers la zone de notification, sauf « Quitter »
        if ctx.input(|i| i.viewport().close_requested()) && self.close_to_tray && !self.quitting && self.thumb.is_some() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.hide_to_tray(ctx);
        }
        // fenêtre restaurée autrement (Alt+Tab…) : remettre le bouton
        if self.in_tray.is_some_and(|t| t.elapsed() > Duration::from_millis(600)) && ctx.input(|i| i.viewport().minimized) == Some(false) {
            self.show_window(ctx);
        }
        let viz = self.player.viz.clone();
        self.spectrum.update(&viz, active);

        let pal = self.pal();
        let mut acts = Vec::new();
        let frame = egui::Frame::none().fill(pal.body).stroke(Stroke::new(1.0, pal.line)).inner_margin(egui::Margin::same(if self.mini { 10.0 } else { 14.0 }));
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            if self.mini {
                self.mini_view(ui, &mut acts);
                return;
            }
            self.titlebar(ui, &mut acts);
            ui.add_space(2.0);
            if self.display(ui, false).on_hover_text(tr("clic : visualisation · double-clic : mini-lecteur")).double_clicked() {
                acts.push(Act::Mini);
            }
            ui.add_space(2.0);
            self.progress(ui, &mut acts);
            self.transport(ui, &mut acts);
            ui.add_space(4.0);
            let (sep, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter().hline(sep.x_range(), sep.center().y, Stroke::new(1.0, pal.line));
            ui.add_space(2.0);
            self.tabs(ui);
            ui.add_space(2.0);
            match self.tab {
                Tab::Queue => self.queue_tab(ui, &mut acts),
                Tab::YouTube => self.youtube_tab(ui, &mut acts),
                Tab::System => self.system_tab(ui, &mut acts),
            }
            self.footer(ui);
        });

        // survol pendant un glisser-déposer
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let r = ctx.screen_rect();
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop")));
            p.rect_filled(r, 0.0, pal.body.gamma_multiply(0.92));
            p.rect_stroke(r.shrink(14.0), 18.0, Stroke::new(2.0, pal.accent));
            let add = ctrl_held();
            let txt = if add { tr("AJOUTER") } else { tr("REMPLACER") };
            let w = dm::text_cols(txt) as f32 * 6.0;
            dm::draw_text(&p, pos2(r.center().x - w / 2.0, r.center().y - 21.0), txt, 6.0, pal.accent);
            let hint = if add { tr("ajout à la fin de la file") } else { tr("remplace la file · Ctrl pour ajouter") };
            p.text(pos2(r.center().x, r.center().y + 34.0), egui::Align2::CENTER_CENTER, hint, theme::mono(12.0), pal.dim);
            ctx.request_repaint_after(Duration::from_millis(50));
        }

        self.run(acts, ctx);

        let busy = matches!(self.player.state, State::Playing | State::Loading) || self.yt_busy || self.spectrum.bands.iter().any(|b| *b > 0.0);
        ctx.request_repaint_after(if busy { Duration::from_millis(16) } else { Duration::from_millis(60) });
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        // la file n'est recopiée et réécrite que si elle a changé : avec des milliers de pistes,
        // le faire toutes les 15 secondes se sentait
        let e = empreinte(&self.queue);
        if e != self.file_ecrite {
            eframe::set_value(storage, FILE, &self.queue);
            self.file_ecrite = e;
        }
        let s = Saved {
            queue: Vec::new(),
            current: self.current,
            volume: self.player.volume,
            dark: self.dark,
            theme: Some(self.theme),
            accent: self.accent,
            mini: self.mini,
            ytdlp_checked: self.ytdlp_checked,
            win: self.win,
            hotkeys: self.hotkeys.clone(),
            shuffle: self.shuffle,
            repeat: self.repeat,
            close_to_tray: self.close_to_tray,
            viz: self.viz,
            langue: self.langue,
            cherche_versions: self.cherche_versions,
        };
        eframe::set_value(storage, eframe::APP_KEY, &s);
        // eframe relit toujours sa propre géométrie (clé « window ») au démarrage ;
        // on la vide pour que seule `win` compte (jamais une fenêtre réduite)
        storage.set_string("window", String::new());
    }

    fn auto_save_interval(&self) -> Duration {
        Duration::from_secs(15)
    }
}

/// État réel de la touche Ctrl. Pendant un glisser-déposer depuis l'Explorateur la
/// fenêtre n'a pas le focus clavier : les modificateurs d'egui ne sont pas à jour.
fn ctrl_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
    unsafe { (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 }
}

/// Taille du mini-lecteur (écran + rangée de touches).
/// Boutons d'une ligne de la file, visibles au survol.
struct RowTools {
    del: Response,
    grip: Response,
}

/// Nombre de visualisations de l'écran (clic pour passer à la suivante).
const VIZ_MODES: usize = 4;
/// Visualiseur à bobines : plus haut que les autres, sur le lecteur complet seulement.
const VIZ_BOBINES: usize = 3;
/// Échantillons affichés par l'oscilloscope (~11 ms à 48 kHz).
const WAVE_LEN: usize = 512;

const MINI_SIZE: egui::Vec2 = egui::Vec2::new(340.0, 200.0);

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let n = |p: &str| nom_de_dossier(std::path::Path::new(p));
        assert_eq!(n("m/Live 1998/cd1"), "Live 1998 — cd1");
        assert_eq!(n("m/Live 1998/Disc 2"), "Live 1998 — Disc 2");
        assert_eq!(n("m/Live 1998/Disque_A"), "Live 1998 — Disque_A");
        assert_eq!(n("m/Compilation hiver"), "Compilation hiver");
        // un vrai nom qui commence par « cd » ou « vol » reste tel quel
        assert_eq!(n("m/Cdrom Songs"), "Cdrom Songs");
        assert_eq!(n("m/Volcano"), "Volcano");
    }
}
