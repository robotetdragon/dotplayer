//! Moteur audio : rodio + symphonia. Le chargement (fichier ou YouTube) se fait
//! dans un thread ; le thread UI ne fait qu'ajouter la source au Sink.

use crate::langue::tr;
use crate::library::{Source as TrackSource, Track};
use crate::youtube;
use rodio::source::SeekError;
use crate::decoder::AudioDecoder;
use rodio::{OutputStream, OutputStreamHandle, Sink, Source};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Dec = AudioDecoder;

pub const VIZ_LEN: usize = 2048;

/// Derniers échantillons (mono) pour le visualiseur.
pub struct Viz {
    pub ring: Mutex<(Vec<f32>, usize)>,
    pub sample_rate: AtomicU32,
}

impl Viz {
    fn new() -> Self {
        Self { ring: Mutex::new((vec![0.0; VIZ_LEN], 0)), sample_rate: AtomicU32::new(44100) }
    }
    /// Copie ordonnée (du plus ancien au plus récent).
    pub fn snapshot(&self, out: &mut Vec<f32>) {
        let g = self.ring.lock().unwrap();
        out.clear();
        out.extend_from_slice(&g.0[g.1..]);
        out.extend_from_slice(&g.0[..g.1]);
    }
    pub fn clear(&self) {
        let mut g = self.ring.lock().unwrap();
        g.0.iter_mut().for_each(|x| *x = 0.0);
    }
}

/// Source qui recopie le signal vers le visualiseur.
struct Tap<S> {
    inner: S,
    viz: Arc<Viz>,
    local: Vec<f32>,
    channels: u16,
    ch: u16,
    acc: f32,
}

impl<S: Source<Item = i16>> Iterator for Tap<S> {
    type Item = i16;
    fn next(&mut self) -> Option<i16> {
        let s = self.inner.next()?;
        self.acc += s as f32 / 32768.0;
        self.ch += 1;
        if self.ch >= self.channels {
            self.local.push(self.acc / self.channels as f32);
            self.acc = 0.0;
            self.ch = 0;
            if self.local.len() >= 256 {
                if let Ok(mut g) = self.viz.ring.try_lock() {
                    let (buf, idx) = &mut *g;
                    for &x in &self.local {
                        buf[*idx] = x;
                        *idx = (*idx + 1) % VIZ_LEN;
                    }
                }
                self.local.clear();
            }
        }
        Some(s)
    }
}

impl<S: Source<Item = i16>> Source for Tap<S> {
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }
    fn channels(&self) -> u16 {
        self.inner.channels()
    }
    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.ch = 0;
        self.acc = 0.0;
        self.inner.try_seek(pos)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Stopped,
    Loading,
    Playing,
    Paused,
}

pub enum Event {
    Started,
    Failed(String),
    Ended,
}

struct Loaded {
    gen: u64,
    result: Result<(Dec, Option<Duration>), String>,
}

pub struct Player {
    out: Option<(OutputStream, OutputStreamHandle)>,
    sink: Option<Sink>,
    gen: u64,
    tx: Sender<Loaded>,
    rx: Receiver<Loaded>,
    ctx: egui::Context,
    pub state: State,
    pub volume: f32,
    pub duration: Option<Duration>,
    pub viz: Arc<Viz>,
    pub pending_play: bool,
}

fn open_source(track: &Track) -> Result<(Dec, Option<Duration>), String> {
    let dec = match &track.source {
        TrackSource::Local(p) => {
            let f = std::fs::File::open(p).map_err(|e| format!("{}: {}", p.display(), e))?;
            let len = f.metadata().ok().map(|m| m.len());
            let ext = p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase());
            AudioDecoder::new(Box::new(f), len, ext.as_deref(), false)?
        }
        TrackSource::YouTube(id) => {
            // d'abord sans runtime JS (≈ 2× plus rapide), sinon méthode complète
            let (s, d, ext) = youtube::open_stream(id, true).or_else(|e| {
                if std::env::var("DOTPLAYER_DEBUG").is_ok() {
                    eprintln!("[yt] méthode rapide KO : {}", e);
                }
                youtube::open_stream(id, false)
            })?;
            let len = s.expected();
            let dec = AudioDecoder::new(Box::new(s), len, Some(ext.as_deref().unwrap_or("m4a")), true)?;
            // la durée annoncée par YouTube est plus fiable que celle du conteneur DASH
            let dur = d.or(dec.duration()).or(track.duration);
            return Ok((dec, dur));
        }
    };
    let dur = dec.duration().or(track.duration);
    Ok((dec, dur))
}

/// Diagnostic console : résout, ouvre et décode quelques secondes.
pub fn probe(arg: &str) {
    let source = if std::path::Path::new(arg).exists() {
        TrackSource::Local(arg.into())
    } else {
        TrackSource::YouTube(arg.to_string())
    };
    let track = Track { source, title: arg.into(), artist: String::new(), album: String::new(), duration: None };
    let t = std::time::Instant::now();
    match open_source(&track) {
        Ok((mut dec, dur)) => {
            eprintln!("ouvert en {:?} : {} Hz, {} canaux, durée {:?}", t.elapsed(), dec.sample_rate(), dec.channels(), dur);
            let want = dec.sample_rate() as usize * dec.channels() as usize * 5;
            let n = dec.by_ref().take(want).count();
            eprintln!("{} échantillons décodés en {:?}", n, t.elapsed());
            eprintln!("seek 60s : {:?}", dec.try_seek(Duration::from_secs(60)));
            let n = dec.by_ref().take(want).count();
            eprintln!("{} échantillons après seek, total {:?}", n, t.elapsed());
            eprintln!("seek arrière 10s : {:?}", dec.try_seek(Duration::from_secs(10)));
            let n = dec.by_ref().take(want).count();
            eprintln!("{} échantillons après seek arrière, total {:?}", n, t.elapsed());
        }
        Err(e) => eprintln!("ERREUR : {}", e),
    }
    if let TrackSource::Local(_) = &track.source {
        // même audio, rééchantillonné à 48 kHz par rodio : directement depuis le
        // décodeur, puis depuis un tampon sans découpage. Doit être identique.
        let (a, _) = open_source(&track).unwrap();
        let rate = a.sample_rate();
        let raw: Vec<i16> = a.take(rate as usize * 2 * 10).collect();
        let r1: Vec<i16> = rodio::source::UniformSourceIterator::<_, i16>::new(rodio::buffer::SamplesBuffer::new(2, rate, raw), 2, 48000).collect();
        let (b, _) = open_source(&track).unwrap();
        let r2: Vec<i16> = rodio::source::UniformSourceIterator::<_, i16>::new(b, 2, 48000).take(r1.len()).collect();
        let diff = r1.iter().zip(&r2).filter(|(x, y)| (**x as i32 - **y as i32).abs() > 2).count();
        eprintln!("rééchantillonnage : {} / {} échantillons différents", diff, r1.len());
    }
}

impl Player {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = channel();
        Self {
            out: OutputStream::try_default().ok(),
            sink: None,
            gen: 0,
            tx,
            rx,
            ctx,
            state: State::Stopped,
            volume: 0.8,
            duration: None,
            viz: Arc::new(Viz::new()),
            pending_play: true,
        }
    }

    pub fn load(&mut self, track: &Track, autoplay: bool) {
        self.gen += 1;
        if let Some(s) = self.sink.take() {
            s.stop();
        }
        self.viz.clear();
        self.state = State::Loading;
        self.pending_play = autoplay;
        self.duration = track.duration;
        let (gen, tx, ctx, track) = (self.gen, self.tx.clone(), self.ctx.clone(), track.clone());
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| open_source(&track)))
                .unwrap_or_else(|_| Err(tr("erreur interne au chargement").into()));
            let _ = tx.send(Loaded { gen, result });
            ctx.request_repaint();
        });
    }

    /// À appeler à chaque frame.
    pub fn poll(&mut self) -> Option<Event> {
        while let Ok(l) = self.rx.try_recv() {
            if l.gen != self.gen {
                continue;
            }
            return Some(match l.result {
                Ok((dec, dur)) => {
                    let Some((_, handle)) = &self.out else {
                        self.state = State::Stopped;
                        return Some(Event::Failed(tr("aucune sortie audio").into()));
                    };
                    let sink = match Sink::try_new(handle) {
                        Ok(s) => s,
                        Err(e) => {
                            self.state = State::Stopped;
                            return Some(Event::Failed(e.to_string()));
                        }
                    };
                    self.viz.sample_rate.store(dec.sample_rate(), Ordering::Relaxed);
                    sink.set_volume(self.volume * self.volume);
                    if !self.pending_play {
                        sink.pause();
                    }
                    let channels = dec.channels().max(1);
                    sink.append(Tap { inner: dec, viz: self.viz.clone(), local: Vec::with_capacity(256), channels, ch: 0, acc: 0.0 });
                    self.sink = Some(sink);
                    self.duration = dur.or(self.duration);
                    self.state = if self.pending_play { State::Playing } else { State::Paused };
                    Event::Started
                }
                Err(e) => {
                    self.state = State::Stopped;
                    Event::Failed(e)
                }
            });
        }
        if self.state == State::Playing && self.sink.as_ref().is_some_and(|s| s.empty()) {
            self.sink = None;
            self.state = State::Stopped;
            return Some(Event::Ended);
        }
        None
    }

    pub fn play(&mut self) {
        match self.state {
            State::Paused => {
                if let Some(s) = &self.sink {
                    s.play();
                }
                self.state = State::Playing;
            }
            State::Loading => self.pending_play = true,
            _ => {}
        }
    }

    pub fn pause(&mut self) {
        match self.state {
            State::Playing => {
                if let Some(s) = &self.sink {
                    s.pause();
                }
                self.state = State::Paused;
            }
            State::Loading => self.pending_play = false,
            _ => {}
        }
    }

    pub fn stop(&mut self) {
        self.gen += 1;
        if let Some(s) = self.sink.take() {
            s.stop();
        }
        self.viz.clear();
        self.state = State::Stopped;
    }

    pub fn seek(&mut self, pos: Duration) {
        if let Some(s) = &self.sink {
            let _ = s.try_seek(pos);
        }
    }

    pub fn position(&self) -> Duration {
        self.sink.as_ref().map(|s| s.get_pos()).unwrap_or_default()
    }

    pub fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, 1.0);
        if let Some(s) = &self.sink {
            s.set_volume(self.volume * self.volume);
        }
    }

    /// Un clic de l'interface, par-dessus la musique et sans passer par les visualiseurs.
    pub fn clic(&self, onde: Vec<f32>) {
        if let Some((_, sortie)) = &self.out {
            let _ = sortie.play_raw(rodio::buffer::SamplesBuffer::new(1, crate::son::CADENCE, onde));
        }
    }

    pub fn has_output(&self) -> bool {
        self.out.is_some()
    }
}
