//! Décodeur symphonia → source rodio (i16 entrelacés).
//! Remplace le Decoder de rodio, qui panique sur les m4a fragmentés (DASH) de YouTube.
//! L'Opus (que symphonia 0.5 sait extraire de l'Ogg et du WebM mais pas décoder) passe
//! par rusty-opus, un décodeur en pur Rust.

use crate::f;
use crate::langue::tr;
use rodio::source::SeekError;
use rodio::Source;
use std::io::{Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder as SymDecoder, DecoderOptions, CODEC_TYPE_NULL, CODEC_TYPE_OPUS};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

pub trait MediaSrc: Read + Seek + Send + Sync {}
impl<T: Read + Seek + Send + Sync> MediaSrc for T {}

struct Src {
    inner: Box<dyn MediaSrc>,
    len: Option<u64>,
    seekable: Arc<AtomicBool>,
}

impl Read for Src {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        self.inner.read(b)
    }
}
impl Seek for Src {
    fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(p)
    }
}
impl MediaSource for Src {
    fn is_seekable(&self) -> bool {
        self.seekable.load(Ordering::Relaxed)
    }
    fn byte_len(&self) -> Option<u64> {
        self.len
    }
}

enum Codec {
    Sym(Box<dyn SymDecoder>),
    Opus {
        dec: Box<rusty_opus::OpusDecoder>,
        pcm: Vec<f32>,
        /// échantillons (par canal) à jeter : pré-saut au début, amorçage après un seek
        skip: usize,
    },
}

/// Taille maximale d'un paquet Opus : 120 ms à 48 kHz.
const OPUS_MAX_FRAME: usize = 5760;

pub struct AudioDecoder {
    format: Box<dyn FormatReader>,
    decoder: Codec,
    track_id: u32,
    buf: Vec<i16>,
    pos: usize,
    channels: u16,
    rate: u32,
    duration: Option<Duration>,
    ended: bool,
}

impl AudioDecoder {
    /// `progressive` : flux en cours de téléchargement. On le déclare non-seekable
    /// pendant le sondage (sinon symphonia parcourt tout le m4a fragmenté avant de
    /// jouer), puis seekable pour permettre l'avance / le retour.
    pub fn new(src: Box<dyn MediaSrc>, len: Option<u64>, ext: Option<&str>, progressive: bool) -> Result<Self, String> {
        let seekable = Arc::new(AtomicBool::new(!progressive));
        let mss = MediaSourceStream::new(Box::new(Src { inner: src, len, seekable: seekable.clone() }), Default::default());
        let mut hint = Hint::new();
        if let Some(e) = ext {
            hint.with_extension(e);
        }
        let probed = symphonia::default::get_probe()
            .format(&hint, mss, &FormatOptions { enable_gapless: true, ..Default::default() }, &MetadataOptions::default())
            .map_err(|e| f!("format non reconnu : {}", e))?;
        let format = probed.format;
        seekable.store(true, Ordering::Relaxed);
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or(tr("aucune piste audio"))?;
        let track_id = track.id;
        let params = track.codec_params.clone();
        let decoder = if params.codec == CODEC_TYPE_OPUS {
            let ch = params.channels.map(|c| c.count()).unwrap_or(2);
            if ch > 2 {
                return Err(f!("Opus {} canaux non supporté", ch));
            }
            // pré-saut : en-tête OpusHead (WebM) ou délai fourni par le démultiplexeur Ogg
            let mut skip = params.delay.unwrap_or(0) as usize;
            if let Some(x) = params.extra_data.as_deref() {
                if x.len() >= 12 && &x[..8] == b"OpusHead" {
                    skip = u16::from_le_bytes([x[10], x[11]]) as usize;
                }
            }
            let dec = rusty_opus::OpusDecoder::new(48_000, ch).map_err(|e| format!("Opus : {:?}", e))?;
            Codec::Opus { dec: Box::new(dec), pcm: vec![0.0; OPUS_MAX_FRAME * ch], skip }
        } else {
            Codec::Sym(
                symphonia::default::get_codecs()
                    .make(&params, &DecoderOptions::default())
                    .map_err(|e| f!("codec non supporté : {}", e))?,
            )
        };
        let opus = matches!(decoder, Codec::Opus { .. });
        let duration = match (params.n_frames, params.sample_rate) {
            (Some(n), Some(r)) if r > 0 && n > 0 => Some(Duration::from_secs_f64(n as f64 / r as f64)),
            _ => None,
        };
        let mut d = Self {
            format,
            decoder,
            track_id,
            buf: Vec::new(),
            pos: 0,
            channels: params.channels.map(|c| c.count() as u16).unwrap_or(2),
            rate: if opus { 48_000 } else { params.sample_rate.unwrap_or(44100) },
            duration,
            ended: false,
        };
        if !d.refill() {
            return Err(tr("aucun son décodé").into());
        }
        Ok(d)
    }

    /// Réinitialise le décodeur ; `preroll` : échantillons Opus à jeter ensuite.
    fn reset_codec(&mut self, preroll: usize) {
        match &mut self.decoder {
            Codec::Sym(d) => d.reset(),
            Codec::Opus { dec, skip, .. } => {
                if let Ok(d) = rusty_opus::OpusDecoder::new(48_000, self.channels.max(1) as usize) {
                    **dec = d;
                }
                *skip = preroll;
            }
        }
    }

    pub fn duration(&self) -> Option<Duration> {
        self.duration
    }

    /// Décode le paquet suivant. false = fin du flux.
    fn refill(&mut self) -> bool {
        let mut errors = 0;
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(SymError::ResetRequired) => {
                    self.reset_codec(0);
                    continue;
                }
                Err(_) => return false,
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            let decoder = match &mut self.decoder {
                Codec::Sym(d) => d,
                Codec::Opus { dec, pcm, skip } => {
                    let ch = self.channels.max(1) as usize;
                    match dec.decode(&packet.data, OPUS_MAX_FRAME, pcm) {
                        Ok(n) if n > 0 => {
                            let drop = (*skip).min(n);
                            *skip -= drop;
                            if drop == n {
                                continue;
                            }
                            self.buf.clear();
                            self.buf.extend(pcm[drop * ch..n * ch].iter().map(|v| (v * 32768.0).round().clamp(-32768.0, 32767.0) as i16));
                            self.pos = 0;
                            self.rate = 48_000;
                            return true;
                        }
                        Ok(_) => continue,
                        Err(_) if errors < 20 => {
                            errors += 1;
                            continue;
                        }
                        Err(_) => return false,
                    }
                }
            };
            match decoder.decode(&packet) {
                Ok(audio) => {
                    let spec = *audio.spec();
                    if audio.frames() == 0 {
                        continue;
                    }
                    let mut sb = SampleBuffer::<i16>::new(audio.capacity() as u64, spec);
                    sb.copy_interleaved_ref(audio);
                    self.buf.clear();
                    self.buf.extend_from_slice(sb.samples());
                    self.pos = 0;
                    self.channels = spec.channels.count().max(1) as u16;
                    self.rate = spec.rate;
                    return true;
                }
                Err(SymError::DecodeError(_)) | Err(SymError::IoError(_)) if errors < 20 => {
                    errors += 1;
                    continue;
                }
                Err(_) => return false,
            }
        }
    }
}

impl Iterator for AudioDecoder {
    type Item = i16;
    fn next(&mut self) -> Option<i16> {
        if self.pos >= self.buf.len() && !self.refill() {
            self.ended = true;
            return None;
        }
        let s = self.buf[self.pos];
        self.pos += 1;
        Some(s)
    }

    /// Borne basse jamais nulle tant que le flux continue : le convertisseur de canaux
    /// de rodio 0.20 calcule `borne − position` et déborde quand la borne vaut 0.
    fn size_hint(&self) -> (usize, Option<usize>) {
        let rest = self.buf.len().saturating_sub(self.pos);
        if self.ended {
            (rest, Some(rest))
        } else {
            (rest.max(self.channels as usize), None)
        }
    }
}

impl Source for AudioDecoder {
    fn current_frame_len(&self) -> Option<usize> {
        // None = format constant jusqu'à la fin. Renvoyer la taille de chaque paquet
        // forcerait rodio à recréer son rééchantillonneur à chaque paquet (grésillement).
        None
    }
    fn channels(&self) -> u16 {
        self.channels
    }
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let to = SeekTo::Time { time: Time::new(pos.as_secs(), pos.subsec_nanos() as f64 / 1e9), track_id: Some(self.track_id) };
        match self.format.seek(SeekMode::Accurate, to) {
            Ok(_) => {
                // Opus : 20 ms d'amorçage après un saut, le temps que le décodeur converge
                self.reset_codec(960);
                self.ended = false;
                self.buf.clear();
                self.pos = 0;
                Ok(())
            }
            Err(_) => Err(SeekError::NotSupported { underlying_source: "symphonia" }),
        }
    }
}
