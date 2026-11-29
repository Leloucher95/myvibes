//! A rodio `Source` backed by symphonia 0.6 (+ pure-Rust Opus decoder).
use rodio::source::SeekError;
use rodio::{ChannelCount, SampleRate, Source};
use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::common::Tier;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Time, TimeBase, Timestamp};

/// Consecutive undecodable packets after which the stream is treated as broken.
const MAX_DECODE_ERRORS: u32 = 64;

fn codecs() -> &'static CodecRegistry {
    static REG: OnceLock<CodecRegistry> = OnceLock::new();
    REG.get_or_init(|| {
        let mut r = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut r);
        r.register_audio_decoder_at_tier::<symphonia_opus::OpusDecoder>(Tier::Fallback);
        r
    })
}

pub struct FileSource {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    time_base: Option<TimeBase>,
    buf: Vec<f32>,
    off: usize,
    channels: ChannelCount,
    rate: SampleRate,
    total: Option<Duration>,
    /// Set when the stream stopped because of errors rather than a clean end of file.
    pub failed: Arc<AtomicBool>,
}

impl FileSource {
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| format!("Impossible d'ouvrir le fichier : {e}"))?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let format = symphonia::default::get_probe()
            .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
            .map_err(|e| format!("Format non reconnu : {e}"))?;
        let track = format
            .default_track(TrackType::Audio)
            .ok_or("Aucune piste audio dans ce fichier")?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or("Paramètres audio absents")?
            .clone();
        let track_id = track.id;
        let time_base = track.time_base;
        let total = match (track.num_frames, params.sample_rate) {
            (Some(n), Some(r)) if r > 0 => Some(Duration::from_secs_f64(n as f64 / r as f64)),
            _ => None,
        };
        let decoder = codecs()
            .make_audio_decoder(&params, &AudioDecoderOptions::default())
            .map_err(|e| format!("Codec non pris en charge : {e}"))?;
        let channels = params.channels.map(|c| c.count() as u16).unwrap_or(2).max(1);
        let mut s = Self {
            format,
            decoder,
            track_id,
            time_base,
            buf: Vec::new(),
            off: 0,
            channels: ChannelCount::new(channels).unwrap(),
            rate: SampleRate::new(params.sample_rate.unwrap_or(44_100).max(1)).unwrap(),
            total,
            failed: Default::default(),
        };
        // Decode the first packet now so errors surface at load time, not mid-playback.
        if !s.refill() {
            return Err("Aucun échantillon audio décodable".into());
        }
        Ok(s)
    }

    /// Decodes packets until one yields audio. Returns false at end of stream.
    fn refill(&mut self) -> bool {
        let mut errors = 0;
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => return false,
                Err(Error::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(e) => {
                    log::warn!("demux error: {e}");
                    self.failed.store(true, Ordering::Relaxed);
                    return false;
                }
            };
            if packet.track_id != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) if decoded.frames() > 0 => {
                    let spec = decoded.spec();
                    self.channels = ChannelCount::new(spec.channels().count().max(1) as u16).unwrap();
                    self.rate = SampleRate::new(spec.rate().max(1)).unwrap();
                    self.buf.resize(decoded.samples_interleaved(), 0.0);
                    decoded.copy_to_slice_interleaved(&mut self.buf);
                    self.off = 0;
                    return true;
                }
                Ok(_) => continue,
                Err(Error::DecodeError(e)) => {
                    errors += 1;
                    if errors >= MAX_DECODE_ERRORS {
                        log::warn!("too many decode errors, last: {e}");
                        self.failed.store(true, Ordering::Relaxed);
                        return false;
                    }
                }
                Err(e) => {
                    log::warn!("decoder error: {e}");
                    self.failed.store(true, Ordering::Relaxed);
                    return false;
                }
            }
        }
    }
}

impl Iterator for FileSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.off >= self.buf.len() && !self.refill() {
            self.buf.clear();
            self.off = 0;
            return None;
        }
        let s = self.buf[self.off];
        self.off += 1;
        Some(s)
    }
}

impl Source for FileSource {
    fn current_span_len(&self) -> Option<usize> {
        Some(self.buf.len().saturating_sub(self.off))
    }
    fn channels(&self) -> ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        self.total
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let target = self.total.map_or(pos, |t| pos.min(t));
        let time = Time::try_from_secs_f64(target.as_secs_f64()).unwrap_or_default();
        let seeked = self
            .format
            .seek(SeekMode::Accurate, SeekTo::Time { time, track_id: Some(self.track_id) })
            .map_err(|e| SeekError::Other(Arc::new(e)))?;
        self.decoder.reset();
        self.buf.clear();
        self.off = 0;
        // The demuxer lands on a packet boundary at or before the target: skip the difference.
        if let Some(tb) = self.time_base {
            let delta = seeked.required_ts.get() - seeked.actual_ts.get();
            if delta > 0 {
                let secs = tb.calc_time(Timestamp::new(delta)).map_or(0.0, |t| t.as_secs_f64());
                let ch = self.channels.get() as usize;
                let mut skip = (secs * self.rate.get() as f64).round() as usize * ch;
                while skip > 0 {
                    if self.off >= self.buf.len() && !self.refill() {
                        break;
                    }
                    let n = skip.min(self.buf.len() - self.off);
                    self.off += n;
                    skip -= n;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decodes every fixture under tests/fixtures (generated by ffmpeg, see that folder's README).
    #[test]
    fn decodes_all_fixture_formats() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let mut checked = 0;
        for entry in std::fs::read_dir(&dir).expect("fixtures folder") {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e == "md") {
                continue;
            }
            let src = FileSource::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let ch = src.channels().get() as usize;
            let rate = src.sample_rate().get() as f64;
            let failed = src.failed.clone();
            let n = src.count();
            let secs = n as f64 / ch as f64 / rate;
            assert!(!failed.load(Ordering::Relaxed), "{} failed", path.display());
            assert!((secs - 2.0).abs() < 0.1, "{}: decoded {secs:.3}s, expected 2s", path.display());
            checked += 1;
        }
        assert!(checked >= 7, "expected the 7 fixture formats, found {checked}");
    }

    #[test]
    fn seek_lands_near_target() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.flac");
        let mut src = FileSource::open(&path).unwrap();
        src.try_seek(Duration::from_millis(1500)).unwrap();
        let ch = src.channels().get() as f64;
        let rate = src.sample_rate().get() as f64;
        let rest = src.count() as f64 / ch / rate;
        assert!((rest - 0.5).abs() < 0.05, "remaining {rest:.3}s after seeking to 1.5s");
    }
}
