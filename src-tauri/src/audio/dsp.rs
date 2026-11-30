//! Audio processing inserted between the decoder and the output: equalizer and analyzer tap.
//! Parameters change live through shared state; the audio callback never blocks on the UI.
use rodio::source::SeekError;
use rodio::{ChannelCount, SampleRate, Source};
use rustfft::{FftPlanner, num_complex::Complex};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EqBand {
    pub freq: f32,
    pub gain: f32,
    #[serde(default = "default_q")]
    pub q: f32,
}

fn default_q() -> f32 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EqSettings {
    pub enabled: bool,
    /// dB, applied before the bands (negative values leave headroom for boosts).
    pub preamp: f32,
    /// Low shelf at 100 Hz, dB.
    pub bass: f32,
    /// High shelf at 8 kHz, dB.
    pub treble: f32,
    pub bands: Vec<EqBand>,
}

impl Default for EqSettings {
    fn default() -> Self {
        Self { enabled: false, preamp: 0.0, bass: 0.0, treble: 0.0, bands: Vec::new() }
    }
}

impl EqSettings {
    /// Gains are clamped to ±15 dB and frequencies to the audible range.
    pub fn sanitized(mut self) -> Self {
        self.preamp = self.preamp.clamp(-24.0, 12.0);
        self.bass = self.bass.clamp(-15.0, 15.0);
        self.treble = self.treble.clamp(-15.0, 15.0);
        self.bands.truncate(31);
        for b in &mut self.bands {
            b.freq = b.freq.clamp(20.0, 20_000.0);
            b.gain = b.gain.clamp(-15.0, 15.0);
            b.q = b.q.clamp(0.1, 10.0);
        }
        self
    }
}

/// EQ settings shared with the audio callback. `version` tells the filter to recompute.
#[derive(Default)]
pub struct SharedEq {
    pub settings: Mutex<EqSettings>,
    pub version: AtomicU64,
    /// Before/after comparison: the signal passes untouched while set. Never saved.
    pub bypass: AtomicBool,
}

impl SharedEq {
    pub fn set(&self, s: EqSettings) {
        *self.settings.lock().unwrap() = s.sanitized();
        self.version.fetch_add(1, Ordering::Release);
    }
}

// ---------------------------------------------------------------- biquads (RBJ cookbook)

#[derive(Clone, Copy, Default)]
struct Coef {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

#[derive(Clone, Copy, Default)]
struct State {
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

enum Shape {
    Peak,
    LowShelf,
    HighShelf,
}

fn coef(shape: Shape, freq: f32, gain_db: f32, q: f32, rate: f32) -> Coef {
    let a = 10f32.powf(gain_db / 40.0);
    let w0 = 2.0 * PI * (freq.min(rate * 0.45)) / rate;
    let (sin, cos) = w0.sin_cos();
    let (b0, b1, b2, a0, a1, a2) = match shape {
        Shape::Peak => {
            let alpha = sin / (2.0 * q);
            (1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a)
        }
        Shape::LowShelf | Shape::HighShelf => {
            let alpha = sin / 2.0 * (2f32).sqrt(); // shelf slope 1
            let sq = 2.0 * a.sqrt() * alpha;
            if matches!(shape, Shape::LowShelf) {
                (
                    a * ((a + 1.0) - (a - 1.0) * cos + sq),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                    a * ((a + 1.0) - (a - 1.0) * cos - sq),
                    (a + 1.0) + (a - 1.0) * cos + sq,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                    (a + 1.0) + (a - 1.0) * cos - sq,
                )
            } else {
                (
                    a * ((a + 1.0) + (a - 1.0) * cos + sq),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                    a * ((a + 1.0) + (a - 1.0) * cos - sq),
                    (a + 1.0) - (a - 1.0) * cos + sq,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos),
                    (a + 1.0) - (a - 1.0) * cos - sq,
                )
            }
        }
    };
    Coef { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 }
}

#[inline]
fn run(c: &Coef, s: &mut State, x: f32) -> f32 {
    let y = c.b0 * x + c.b1 * s.x1 + c.b2 * s.x2 - c.a1 * s.y1 - c.a2 * s.y2;
    s.x2 = s.x1;
    s.x1 = x;
    s.y2 = s.y1;
    s.y1 = y;
    y
}

/// Equalizer as a rodio source. Bypassed entirely when disabled (bit-exact passthrough).
pub struct Equalizer<S: Source> {
    inner: S,
    shared: Arc<SharedEq>,
    seen: u64,
    enabled: bool,
    preamp: f32,
    coefs: Vec<Coef>,
    /// states[channel * coefs.len() + filter]
    states: Vec<State>,
    channels: usize,
    rate: u32,
    ch: usize,
}

impl<S: Source> Equalizer<S> {
    pub fn new(inner: S, shared: Arc<SharedEq>) -> Self {
        let mut e = Equalizer {
            channels: inner.channels().get() as usize,
            rate: inner.sample_rate().get(),
            inner,
            shared,
            seen: u64::MAX,
            enabled: false,
            preamp: 1.0,
            coefs: Vec::new(),
            states: Vec::new(),
            ch: 0,
        };
        e.refresh();
        e
    }

    fn refresh(&mut self) {
        let s = self.shared.settings.lock().unwrap().clone();
        self.seen = self.shared.version.load(Ordering::Acquire);
        self.enabled = s.enabled;
        self.preamp = 10f32.powf(s.preamp / 20.0);
        let r = self.rate as f32;
        let mut c = Vec::new();
        if s.bass.abs() > 0.05 {
            c.push(coef(Shape::LowShelf, 100.0, s.bass, 0.7, r));
        }
        if s.treble.abs() > 0.05 {
            c.push(coef(Shape::HighShelf, 8000.0, s.treble, 0.7, r));
        }
        c.extend(s.bands.iter().filter(|b| b.gain.abs() > 0.05).map(|b| coef(Shape::Peak, b.freq, b.gain, b.q, r)));
        // Keep filter memory when only gains move, so live adjustments don't click.
        if c.len() != self.coefs.len() {
            self.states = vec![State::default(); c.len() * self.channels.max(1)];
        }
        self.coefs = c;
    }
}

impl<S: Source> Iterator for Equalizer<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let x = self.inner.next()?;
        if self.ch == 0 {
            // Spans may change rate or channel count; settings may have changed.
            let (ch, rate) = (self.inner.channels().get() as usize, self.inner.sample_rate().get());
            if ch != self.channels || rate != self.rate {
                self.channels = ch;
                self.rate = rate;
                self.coefs.clear();
                self.seen = u64::MAX;
            }
            if self.seen != self.shared.version.load(Ordering::Relaxed) {
                self.refresh();
            }
        }
        let ch = self.ch;
        self.ch = (self.ch + 1) % self.channels.max(1);
        if !self.enabled || self.shared.bypass.load(Ordering::Relaxed) {
            return Some(x);
        }
        let n = self.coefs.len();
        let mut y = x * self.preamp;
        for (i, c) in self.coefs.iter().enumerate() {
            y = run(c, &mut self.states[ch * n + i], y);
        }
        // Hard ceiling: a boosted EQ must never wrap around into loud distortion.
        Some(y.clamp(-1.0, 1.0))
    }
}

impl<S: Source> Source for Equalizer<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }
    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.states.iter_mut().for_each(|s| *s = State::default());
        self.ch = 0;
        self.inner.try_seek(pos)
    }
}

// ---------------------------------------------------------------- analyzer

/// Mono samples of what is being played, kept only while a visualizer is open.
pub struct Tap {
    pub on: AtomicBool,
    pub buf: Mutex<VecDeque<f32>>,
    pub rate: AtomicU64,
}

impl Default for Tap {
    fn default() -> Self {
        Tap { on: AtomicBool::new(false), buf: Mutex::new(VecDeque::with_capacity(8192)), rate: AtomicU64::new(44_100) }
    }
}

const TAP_KEEP: usize = 4096;

pub struct Tapped<S: Source> {
    inner: S,
    tap: Arc<Tap>,
    local: Vec<f32>,
    acc: f32,
    ch: usize,
}

impl<S: Source> Tapped<S> {
    pub fn new(inner: S, tap: Arc<Tap>) -> Self {
        Tapped { inner, tap, local: Vec::with_capacity(512), acc: 0.0, ch: 0 }
    }
}

impl<S: Source> Iterator for Tapped<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let x = self.inner.next()?;
        if self.tap.on.load(Ordering::Relaxed) {
            let chs = self.inner.channels().get() as usize;
            self.acc += x;
            self.ch += 1;
            if self.ch >= chs {
                self.local.push(self.acc / chs as f32);
                self.acc = 0.0;
                self.ch = 0;
                // Batched so the audio callback takes the lock rarely.
                if self.local.len() >= 512
                    && let Ok(mut b) = self.tap.buf.try_lock()
                {
                    b.extend(self.local.drain(..));
                    let extra = b.len().saturating_sub(TAP_KEEP);
                    b.drain(..extra);
                    self.tap.rate.store(self.inner.sample_rate().get() as u64, Ordering::Relaxed);
                }
            }
        }
        Some(x)
    }
}

impl<S: Source> Source for Tapped<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }
    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.inner.try_seek(pos)
    }
}

/// Turns the last samples into `n` log-spaced bands in 0..1 (Hann window + FFT).
pub struct Analyzer {
    fft: Arc<dyn rustfft::Fft<f32>>,
    size: usize,
    window: Vec<f32>,
    smooth: Vec<f32>,
}

pub const BANDS: usize = 48;
pub const WAVE_POINTS: usize = 128;

/// What the visualizers draw: everything here is measured on the signal being played.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    /// Log-spaced bands, 30 Hz - 16 kHz, 0..1.
    pub bands: Vec<f32>,
    /// The last ~23 ms of signal, -1..1.
    pub wave: Vec<f32>,
    /// RMS and peak level on a -60..0 dBFS scale, 0..1.
    pub level: f32,
    pub peak: f32,
    /// Mean of the bands below 250 Hz, 250 Hz - 4 kHz, above 4 kHz.
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
}

impl Analyzer {
    pub fn analyze(&mut self, samples: &[f32], rate: f32) -> Analysis {
        if samples.len() < self.size {
            return Analysis { bands: vec![0.0; BANDS], wave: vec![0.0; WAVE_POINTS], ..Default::default() };
        }
        let bands = self.bands(samples, rate, BANDS);
        let recent = &samples[samples.len() - WAVE_POINTS * 8..];
        // Each point keeps the loudest sample of its chunk, so short transients stay visible.
        let wave = recent
            .chunks(8)
            .map(|c| c.iter().copied().fold(0.0f32, |m, x| if x.abs() > m.abs() { x } else { m }).clamp(-1.0, 1.0))
            .collect();
        let scale = |x: f32| ((20.0 * x.max(1e-6).log10() + 60.0) / 60.0).clamp(0.0, 1.0);
        let rms = (recent.iter().map(|x| x * x).sum::<f32>() / recent.len() as f32).sqrt();
        let peak = recent.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        let (lo, hi) = (30f32, 16_000f32.min(rate / 2.0));
        let mut sums = [(0.0f32, 0u32); 3];
        for (i, v) in bands.iter().enumerate() {
            let centre = lo * (hi / lo).powf((i as f32 + 0.5) / BANDS as f32);
            let s = &mut sums[if centre < 250.0 {
                0
            } else if centre <= 4000.0 {
                1
            } else {
                2
            }];
            *s = (s.0 + v, s.1 + 1);
        }
        let mean = |(s, n): (f32, u32)| if n == 0 { 0.0 } else { s / n as f32 };
        Analysis {
            bands,
            wave,
            level: scale(rms),
            peak: scale(peak),
            bass: mean(sums[0]),
            mid: mean(sums[1]),
            treble: mean(sums[2]),
        }
    }

    pub fn new(size: usize) -> Self {
        let fft = FftPlanner::new().plan_fft_forward(size);
        let window = (0..size).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / size as f32).cos()).collect();
        Analyzer { fft, size, window, smooth: Vec::new() }
    }

    pub fn bands(&mut self, samples: &[f32], rate: f32, n: usize) -> Vec<f32> {
        if samples.len() < self.size {
            return vec![0.0; n];
        }
        let start = samples.len() - self.size;
        let mut buf: Vec<Complex<f32>> =
            samples[start..].iter().zip(&self.window).map(|(s, w)| Complex::new(s * w, 0.0)).collect();
        self.fft.process(&mut buf);
        let bin_hz = rate / self.size as f32;
        let (lo, hi) = (30f32, 16_000f32.min(rate / 2.0));
        let mut out = Vec::with_capacity(n);
        for b in 0..n {
            let f0 = lo * (hi / lo).powf(b as f32 / n as f32);
            let f1 = lo * (hi / lo).powf((b + 1) as f32 / n as f32);
            let (i0, i1) = ((f0 / bin_hz) as usize, ((f1 / bin_hz) as usize).max((f0 / bin_hz) as usize + 1));
            let peak = buf[i0.min(self.size / 2)..i1.min(self.size / 2)].iter().map(|c| c.norm()).fold(0.0f32, f32::max);
            // Normalise: full-scale sine through a Hann window peaks at size/4.
            let db = 20.0 * (peak / (self.size as f32 / 4.0)).max(1e-6).log10();
            out.push(((db + 70.0) / 70.0).clamp(0.0, 1.0));
        }
        if self.smooth.len() != n {
            self.smooth = out.clone();
        }
        for (s, v) in self.smooth.iter_mut().zip(&out) {
            // Fast attack, slow release: readable motion without lag on beats.
            *s = if *v > *s { *v } else { *s * 0.82 + *v * 0.18 };
        }
        self.smooth.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::buffer::SamplesBuffer;

    fn sine(freq: f32, rate: u32, secs: f32) -> Vec<f32> {
        (0..(rate as f32 * secs) as usize).map(|i| (2.0 * PI * freq * i as f32 / rate as f32).sin() * 0.25).collect()
    }

    fn rms(v: &[f32]) -> f32 {
        (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt()
    }

    fn through_eq(input: Vec<f32>, s: EqSettings) -> Vec<f32> {
        let shared = Arc::new(SharedEq::default());
        shared.set(s);
        let src = SamplesBuffer::new(ChannelCount::new(1).unwrap(), SampleRate::new(48_000).unwrap(), input);
        Equalizer::new(src, shared).collect()
    }

    #[test]
    fn disabled_eq_is_bit_exact() {
        let input = sine(440.0, 48_000, 0.2);
        let out = through_eq(input.clone(), EqSettings { enabled: false, preamp: 6.0, ..Default::default() });
        assert_eq!(out, input);
    }

    #[test]
    fn bypassed_eq_is_bit_exact() {
        let shared = Arc::new(SharedEq::default());
        shared.set(EqSettings {
            enabled: true,
            preamp: 0.0,
            bass: 0.0,
            treble: 0.0,
            bands: vec![EqBand { freq: 1000.0, gain: 6.0, q: 1.0 }],
        });
        let input = sine(1000.0, 48_000, 0.2);
        let pass = |shared: &Arc<SharedEq>| -> Vec<f32> {
            let src = SamplesBuffer::new(ChannelCount::new(1).unwrap(), SampleRate::new(48_000).unwrap(), input.clone());
            Equalizer::new(src, shared.clone()).collect()
        };
        assert_ne!(pass(&shared), input);
        shared.bypass.store(true, Ordering::Relaxed);
        assert_eq!(pass(&shared), input);
        shared.bypass.store(false, Ordering::Relaxed);
        assert_ne!(pass(&shared), input);
    }

    #[test]
    fn peaking_band_boosts_its_frequency_only() {
        let s = EqSettings {
            enabled: true,
            preamp: 0.0,
            bass: 0.0,
            treble: 0.0,
            bands: vec![EqBand { freq: 1000.0, gain: 6.0, q: 1.0 }],
        };
        let at = |f: f32| {
            let input = sine(f, 48_000, 0.5);
            let out = through_eq(input.clone(), s.clone());
            20.0 * (rms(&out[4800..]) / rms(&input[4800..])).log10()
        };
        assert!((at(1000.0) - 6.0).abs() < 0.5, "1 kHz gain {}", at(1000.0));
        assert!(at(100.0).abs() < 0.5, "100 Hz untouched");
        assert!(at(10_000.0).abs() < 0.5, "10 kHz untouched");
    }

    #[test]
    fn shelves_and_preamp() {
        let s = EqSettings { enabled: true, preamp: -6.0, bass: 6.0, treble: 0.0, bands: vec![] };
        let input = sine(40.0, 48_000, 1.0);
        let out = through_eq(input.clone(), s);
        let g = 20.0 * (rms(&out[9600..]) / rms(&input[9600..])).log10();
        assert!(g.abs() < 0.7, "bass +6 with preamp -6 should cancel at 40 Hz, got {g}");
    }

    #[test]
    fn analysis_of_a_low_tone() {
        let a = Analyzer::new(2048).analyze(&sine(60.0, 44_100, 0.2), 44_100.0);
        assert_eq!((a.bands.len(), a.wave.len()), (BANDS, WAVE_POINTS));
        assert!(a.bass > a.mid && a.bass > a.treble, "bass {} mid {} treble {}", a.bass, a.mid, a.treble);
        // 0.25 amplitude sine: RMS -15 dBFS -> 0.75 on the -60..0 dB scale.
        assert!(a.level > 0.7 && a.level < 0.85, "level {}", a.level);
        assert!(a.peak >= a.level);
        assert!(a.wave.iter().all(|v| v.abs() <= 0.26));
        assert!(a.wave.iter().cloned().fold(0.0, f32::max) > 0.2);
    }

    #[test]
    fn analysis_of_a_high_tone() {
        let a = Analyzer::new(2048).analyze(&sine(8000.0, 44_100, 0.2), 44_100.0);
        assert!(a.treble > a.bass, "treble {} bass {}", a.treble, a.bass);
    }

    #[test]
    fn analysis_without_enough_samples() {
        let a = Analyzer::new(2048).analyze(&[0.5; 100], 44_100.0);
        assert_eq!(a.bands, vec![0.0; BANDS]);
        assert_eq!(a.wave, vec![0.0; WAVE_POINTS]);
        assert_eq!(a.level, 0.0);
    }

    #[test]
    fn analyzer_finds_the_tone() {
        let mut a = Analyzer::new(2048);
        let bands = a.bands(&sine(1000.0, 44_100, 0.1), 44_100.0, 32);
        let max = bands.iter().cloned().fold(0.0, f32::max);
        let idx = bands.iter().position(|&b| b == max).unwrap();
        let f0 = 30.0 * (16_000f32 / 30.0).powf(idx as f32 / 32.0);
        let f1 = 30.0 * (16_000f32 / 30.0).powf((idx + 1) as f32 / 32.0);
        assert!(f0 <= 1000.0 && 1000.0 < f1 * 1.2, "peak band {f0}-{f1} Hz");
    }
}
