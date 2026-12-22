//! Les trois visualiseurs qui suivent le son : spectre en points, oscilloscope, spectre en traits.

use crate::theme::Pal;
use egui::{pos2, Painter, Rect, Shape, Stroke};
use rustfft::num_complex::Complex;
use std::sync::Arc;
use std::time::Instant;

const NB: usize = 24;
/// Échantillons affichés par l'oscilloscope (~11 ms à 48 kHz).
const WAVE_LEN: usize = 512;
/// Espacement des points.
pub const PAS: f32 = 5.0;

pub struct Spectrum {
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
    pub fn new() -> Self {
        let fft = rustfft::FftPlanner::new().plan_fft_forward(1024);
        Self { fft, buf: vec![Complex::default(); 1024], snap: Vec::new(), bands: [0.0; NB], peaks: [0.0; NB], wave: vec![0.0; WAVE_LEN], last: Instant::now() }
    }

    pub fn update(&mut self, viz: &crate::player::Viz, active: bool) {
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

    /// Reste-t-il quelque chose à faire retomber à l'écran ?
    pub fn bouge(&self) -> bool {
        self.bands.iter().chain(&self.peaks).any(|v| *v > 0.0)
    }

    /// Dessine le visualiseur `mode` dans `area`, large d'un nombre entier de points.
    pub fn dessine(&self, p: &Painter, area: Rect, mode: usize, pal: &Pal, epaisseur: f32) {
        let vp = PAS;
        let (ox, y) = (area.left(), area.top());
        let (cols, rows) = ((area.width() / vp).round() as usize, (area.height() / vp).round() as usize);
        match mode {
        1 => {
            // oscilloscope : trait continu sur une ligne de base pointillée
            for c in 0..cols {
                p.circle_filled(pos2(ox + c as f32 * vp + vp / 2.0, area.center().y), vp * 0.2, pal.dot_off);
            }
            let w = &self.wave;
            let n = (area.width() / 1.5) as usize;
            let half = area.height() / 2.0 - 1.5;
            let pts: Vec<egui::Pos2> = (0..=n)
                .map(|k| {
                    let f = k as f32 / n as f32;
                    let v = w[((f * (w.len() - 1) as f32) as usize).min(w.len() - 1)];
                    pos2(area.left() + f * area.width(), area.center().y - (v * 1.8).clamp(-1.0, 1.0) * half)
                })
                .collect();
            p.add(Shape::line(pts, Stroke::new(epaisseur, pal.dot_on)));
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
                let (lvl, pk) = (lerp(&self.bands), lerp(&self.peaks));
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
                let lvl = (self.bands[band] * rows as f32).round() as usize;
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
    }
}
