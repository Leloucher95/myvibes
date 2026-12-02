//! Audio engine. Runs on its own thread and only talks through messages, so the UI
//! (WebView) can reload or hang without ever interrupting playback.
pub mod dsp;
pub mod queue;
pub mod source;

use crate::loudness::Gains;
use dsp::{Analysis, Analyzer, EqSettings, Equalizer, SharedEq, Tap, Tapped};
use queue::{Queue, QueueItem, Repeat};
use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use serde::{Deserialize, Serialize};
use source::FileSource;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// Commands accepted by the engine. Also the JSON shape sent by the UI:
/// `{ "type": "seek", "secs": 12.5 }`.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Cmd {
    SetQueue {
        items: Vec<QueueItem>,
        start: usize,
        play: bool,
        #[serde(default)]
        position: f64,
    },
    Append {
        items: Vec<QueueItem>,
    },
    PlayNext {
        items: Vec<QueueItem>,
    },
    Remove {
        index: usize,
    },
    Move {
        from: usize,
        to: usize,
    },
    Jump {
        index: usize,
    },
    Play,
    Pause,
    Toggle,
    Next,
    Prev,
    Seek {
        secs: f64,
    },
    SeekBy {
        secs: f64,
    },
    Volume {
        value: f32,
    },
    Mute {
        muted: bool,
    },
    Shuffle {
        on: bool,
    },
    Repeat {
        mode: Repeat,
    },
    Eq {
        settings: EqSettings,
    },
    /// Before/after comparison: bypass the equalizer without changing or saving its settings.
    EqBypass {
        on: bool,
    },
    /// Volume normalisation: play each measured track at the reference loudness.
    Normalize {
        on: bool,
    },
    /// Start/stop analysing the signal (only while a visualizer is visible).
    Analysis {
        on: bool,
    },
    /// Output device by name; None = system default (follows Windows changes).
    Device {
        name: Option<String>,
    },
    Stop,
    /// Re-emit full state and queue (e.g. after the UI reloaded).
    Snapshot,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Stopped,
    Playing,
    Paused,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub status: Status,
    pub position: f64,
    pub duration: f64,
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub index: Option<usize>,
    pub current: Option<QueueItem>,
    pub device_ok: bool,
    pub device: Option<String>,
    /// Gain applied to the current track by volume normalisation, in dB; None = played untouched.
    pub gain_db: Option<f32>,
}

pub enum Event {
    State(PlayerState),
    Queue {
        items: Vec<QueueItem>,
        index: Option<usize>,
    },
    /// A track was listened to long enough to count as a play (stats/history).
    Played {
        track_id: i64,
        listened: f64,
    },
    /// Measures of the signal being played (about 30 per second while requested); None = nothing plays.
    Analysis(Option<Analysis>),
    Error(String),
}

pub type Emit = Arc<dyn Fn(Event) + Send + Sync>;

#[derive(Clone)]
pub struct Engine {
    tx: Sender<Cmd>,
}

impl Engine {
    pub fn spawn(emit: Emit, volume: f32, gains: Arc<Gains>) -> Engine {
        let (tx, rx) = mpsc::channel();
        let tap = Arc::new(Tap::default());
        let playing = Arc::new(AtomicBool::new(false));
        let (tap2, playing2, emit2) = (tap.clone(), playing.clone(), emit.clone());
        std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || Worker::new(emit, volume, tap, playing, gains).run(rx))
            .expect("spawn audio thread");
        std::thread::Builder::new()
            .name("analysis".into())
            .spawn(move || analysis_loop(tap2, playing2, emit2))
            .expect("spawn analysis thread");
        Engine { tx }
    }

    pub fn send(&self, cmd: Cmd) {
        // The audio thread never exits while the app runs; a failure here means it panicked.
        if self.tx.send(cmd).is_err() {
            log::error!("audio thread is gone");
        }
    }
}

/// Analyses the tap and sends the result; idle (no CPU) when nobody listens.
fn analysis_loop(tap: Arc<Tap>, playing: Arc<AtomicBool>, emit: Emit) {
    let mut analyzer = Analyzer::new(2048);
    let mut was_active = false;
    loop {
        std::thread::sleep(Duration::from_millis(33));
        let active = tap.on.load(Ordering::Relaxed) && playing.load(Ordering::Relaxed);
        if !active {
            if was_active {
                tap.buf.lock().unwrap().clear();
                emit(Event::Analysis(None));
            }
            was_active = false;
            continue;
        }
        was_active = true;
        let samples: Vec<f32> = tap.buf.lock().unwrap().iter().copied().collect();
        let rate = tap.rate.load(Ordering::Relaxed) as f32;
        emit(Event::Analysis(Some(analyzer.analyze(&samples, rate))));
    }
}

/// Output devices as Windows names them, and the default one.
pub fn output_devices() -> (Vec<String>, Option<String>) {
    let host = rodio::cpal::default_host();
    let name = |d: &rodio::Device| d.description().ok().map(|x| x.name().to_string());
    let list = host.output_devices().map(|it| it.filter_map(|d| name(&d)).collect()).unwrap_or_default();
    (list, host.default_output_device().and_then(|d| name(&d)))
}

struct Worker {
    emit: Emit,
    eq: Arc<SharedEq>,
    tap: Arc<Tap>,
    playing: Arc<AtomicBool>,
    device_name: Option<String>,
    sink: Option<MixerDeviceSink>,
    device_lost: Arc<AtomicBool>,
    player: Option<Player>,
    queue: Queue,
    status: Status,
    volume: f32,
    muted: bool,
    duration: f64,
    /// Position the current source was started at (pre-seeked before `append`).
    offset: f64,
    listened: f64,
    last_tick: Instant,
    last_emit: Instant,
    /// Set by the current source if it stopped on a decoding error.
    source_failed: Arc<AtomicBool>,
    /// While no output device is available: where to resume, and when to try again.
    resume_at: f64,
    resume_playing: bool,
    retry_at: Instant,
    retry_delay: Duration,
    device_error_shown: bool,
    /// Loudness of the measured tracks, and whether normalisation is on.
    gains: Arc<Gains>,
    /// Gain the current source was started with.
    gain: Option<f32>,
}

/// Unreadable files skipped in a row before playback stops (a whole missing drive, for instance).
const MAX_SKIPS: usize = 5;

impl Worker {
    fn new(emit: Emit, volume: f32, tap: Arc<Tap>, playing: Arc<AtomicBool>, gains: Arc<Gains>) -> Self {
        let mut w = Worker {
            emit,
            eq: Default::default(),
            tap,
            playing,
            device_name: None,
            sink: None,
            device_lost: Arc::new(AtomicBool::new(false)),
            player: None,
            queue: Queue::default(),
            status: Status::Stopped,
            volume: volume.clamp(0.0, 1.0),
            muted: false,
            duration: 0.0,
            offset: 0.0,
            listened: 0.0,
            last_tick: Instant::now(),
            last_emit: Instant::now(),
            source_failed: Default::default(),
            resume_at: 0.0,
            resume_playing: false,
            retry_at: Instant::now(),
            retry_delay: Duration::from_secs(1),
            device_error_shown: false,
            gains,
            gain: None,
        };
        w.open_device();
        w
    }

    fn open_device(&mut self) {
        let lost = self.device_lost.clone();
        let chosen = self.device_name.as_ref().and_then(|want| {
            let host = rodio::cpal::default_host();
            let found = host.output_devices().ok()?.find(|d| d.description().is_ok_and(|x| x.name() == want));
            if found.is_none() {
                log::warn!("output device {want} not found, using the default one");
            }
            found
        });
        let builder = match chosen {
            Some(d) => DeviceSinkBuilder::from_device(d),
            None => DeviceSinkBuilder::from_default_device(),
        };
        let sink = builder.and_then(|b| {
            b.with_error_callback(move |e| {
                log::warn!("audio device error: {e}");
                lost.store(true, Ordering::SeqCst);
            })
            .open_stream()
        });
        match sink {
            Ok(mut s) => {
                s.log_on_drop(false);
                self.device_lost.store(false, Ordering::SeqCst);
                self.sink = Some(s);
                self.device_error_shown = false;
                self.retry_delay = Duration::from_secs(1);
            }
            Err(e) => {
                self.sink = None;
                // Retried with a growing delay; the user is told once, not on every attempt.
                if !self.device_error_shown {
                    log::error!("no audio output: {e}");
                    (self.emit)(Event::Error(format!("Aucune sortie audio disponible : {e}")));
                    self.device_error_shown = true;
                }
                self.device_lost.store(true, Ordering::SeqCst);
                self.retry_at = Instant::now() + self.retry_delay;
                self.retry_delay = (self.retry_delay * 2).min(Duration::from_secs(30));
            }
        }
    }

    fn run(mut self, rx: Receiver<Cmd>) {
        loop {
            let wait = if self.status == Status::Playing { 100 } else { 500 };
            match rx.recv_timeout(Duration::from_millis(wait)) {
                Ok(cmd) => self.handle(cmd),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            self.tick();
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        if self.status == Status::Playing {
            self.listened += now.duration_since(self.last_tick).as_secs_f64();
        }
        self.last_tick = now;

        if self.device_lost.load(Ordering::SeqCst) && now >= self.retry_at {
            // Headphones unplugged, default device changed...: reopen and resume where we were.
            if self.player.is_some() {
                self.resume_at = self.position();
                self.resume_playing = self.status == Status::Playing;
            }
            self.player = None;
            self.open_device();
            if self.queue.current().is_some() {
                if self.sink.is_some() {
                    let (at, playing) = (self.resume_at, self.resume_playing);
                    self.load_keeping_listened(at, playing);
                } else if self.status == Status::Playing {
                    // Nothing can play: pause (no fake progress, no play counted) until a device returns.
                    self.status = Status::Paused;
                }
            }
            self.emit_state();
        }

        if self.status == Status::Playing && self.player.as_ref().is_some_and(|p| p.empty()) {
            if self.source_failed.load(Ordering::Relaxed)
                && let Some(c) = self.queue.current()
            {
                let msg = format!("{} — {} : lecture interrompue, fichier endommagé", c.artist, c.title);
                (self.emit)(Event::Error(msg));
            }
            self.finish_current();
            if self.queue.advance(true) {
                self.load(0.0, true);
            } else {
                self.player = None;
                self.status = Status::Stopped;
                self.offset = 0.0;
            }
            self.emit_queue();
            self.emit_state();
        } else if self.status == Status::Playing && self.last_emit.elapsed() >= Duration::from_millis(250) {
            self.emit_state();
        }
    }

    fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::SetQueue { items, start, play, position } => {
                self.finish_current();
                self.queue.set(items, start);
                if self.queue.current().is_some() {
                    self.load(position, play);
                } else {
                    self.stop();
                }
                self.emit_queue();
            }
            Cmd::Append { items } => {
                let was_empty = self.queue.items.is_empty();
                self.queue.append(items);
                if was_empty {
                    self.load(0.0, false);
                }
                self.emit_queue();
            }
            Cmd::PlayNext { items } => {
                let was_empty = self.queue.items.is_empty();
                self.queue.insert_next(items);
                if was_empty {
                    self.load(0.0, false);
                }
                self.emit_queue();
            }
            Cmd::Remove { index: i } => {
                if self.queue.remove(i) {
                    if self.queue.current().is_some() {
                        self.load(0.0, self.status == Status::Playing);
                    } else {
                        self.stop();
                    }
                }
                self.emit_queue();
            }
            Cmd::Move { from, to } => {
                self.queue.move_item(from, to);
                self.emit_queue();
            }
            Cmd::Jump { index: i } => {
                self.finish_current();
                if self.queue.jump(i) {
                    self.load(0.0, true);
                }
                self.emit_queue();
            }
            Cmd::Play => self.play(),
            Cmd::Pause => self.pause(),
            Cmd::Toggle => {
                if self.status == Status::Playing {
                    self.pause()
                } else {
                    self.play()
                }
            }
            Cmd::Next => {
                // The play is credited before moving, and only when we really move.
                if self.queue.has_next() {
                    self.finish_current();
                    self.queue.advance(false);
                    self.load(0.0, self.status != Status::Paused);
                    self.emit_queue();
                }
            }
            Cmd::Prev => {
                // Like every player: "previous" first restarts the track if it's past 3 s.
                if self.position() > 3.0 || !self.queue.has_prev() {
                    self.seek(0.0);
                } else {
                    self.finish_current();
                    self.queue.back();
                    self.load(0.0, self.status != Status::Paused);
                    self.emit_queue();
                }
            }
            Cmd::Seek { secs } => self.seek(secs),
            Cmd::SeekBy { secs } => self.seek(self.position() + secs),
            Cmd::Volume { value: v } => {
                self.volume = v.clamp(0.0, 1.0);
                self.apply_volume();
            }
            Cmd::Mute { muted: m } => {
                self.muted = m;
                self.apply_volume();
            }
            Cmd::Shuffle { on } => {
                self.queue.set_shuffle(on);
                self.emit_queue();
            }
            Cmd::Repeat { mode } => self.queue.repeat = mode,
            Cmd::Eq { settings } => self.eq.set(settings),
            Cmd::EqBypass { on } => self.eq.bypass.store(on, Ordering::Relaxed),
            Cmd::Normalize { on } => {
                self.gains.set_on(on);
                // Heard at once: the current track is reopened where it is, with or without its gain.
                let wanted = self.queue.current().and_then(|c| self.gain_for(c));
                if self.player.is_some() && wanted != self.gain {
                    let (at, playing) = (self.position(), self.status == Status::Playing);
                    self.load_keeping_listened(at, playing);
                }
            }
            Cmd::Analysis { on } => self.tap.on.store(on, Ordering::Relaxed),
            Cmd::Device { name } => {
                self.device_name = name;
                // Reopened on the next tick, resuming at the same position.
                self.device_lost.store(true, Ordering::SeqCst);
            }
            Cmd::Stop => {
                self.finish_current();
                self.stop();
            }
            Cmd::Snapshot => self.emit_queue(),
        }
        self.emit_state();
    }

    /// The normalisation gain for a file as it is on disk right now, if it was measured as such.
    fn gain_for(&self, item: &QueueItem) -> Option<f32> {
        self.gains.gain(item.track_id, crate::loudness::file_mtime(Path::new(&item.path)))
    }

    /// Opens the current item (skipping unreadable files) and starts it at `start_at`.
    fn load(&mut self, start_at: f64, autoplay: bool) {
        self.listened = 0.0;
        self.load_keeping_listened(start_at, autoplay);
    }

    /// Same as `load`, for reloads of the same track (seek, device change): listening time is kept.
    fn load_keeping_listened(&mut self, mut start_at: f64, autoplay: bool) {
        self.player = None;
        let asked = self.queue.current_index();
        let mut skipped = 0;
        loop {
            let Some(item) = self.queue.current().cloned() else {
                self.stop();
                return;
            };
            let Some(sink) = &self.sink else {
                // No output yet: remember what to play, it starts as soon as a device is back.
                self.resume_at = start_at;
                self.resume_playing = autoplay;
                self.device_lost.store(true, Ordering::SeqCst);
                self.status = if self.status == Status::Stopped { Status::Stopped } else { Status::Paused };
                return;
            };
            match FileSource::open(Path::new(&item.path)) {
                Ok(mut src) => {
                    self.duration = src.total_duration().map_or(item.duration, |d| d.as_secs_f64());
                    self.offset = 0.0;
                    if start_at > 0.0 && src.try_seek(Duration::from_secs_f64(start_at)).is_ok() {
                        self.offset = start_at;
                    }
                    self.source_failed = src.failed.clone();
                    let player = Player::connect_new(sink.mixer());
                    if !autoplay {
                        player.pause();
                    }
                    // decoder -> normalisation gain -> equalizer -> analyzer tap -> player (volume) -> output
                    self.gain = self.gain_for(&item);
                    let src = src.amplify(self.gain.unwrap_or(1.0));
                    player.append(Tapped::new(Equalizer::new(src, self.eq.clone()), self.tap.clone()));
                    self.player = Some(player);
                    self.apply_volume();
                    self.status = if autoplay { Status::Playing } else { Status::Paused };
                    return;
                }
                Err(e) => {
                    log::warn!("cannot play {}: {e}", item.path);
                    (self.emit)(Event::Error(format!("{} — {} : {e}", item.artist, item.title)));
                    skipped += 1;
                    start_at = 0.0;
                    // Skip a few unreadable files, then stop on the track that was asked for.
                    if skipped >= MAX_SKIPS.min(self.queue.items.len()) || !self.queue.advance(false) {
                        if skipped >= MAX_SKIPS {
                            (self.emit)(Event::Error(format!("{skipped} fichiers illisibles d'affilée : lecture arrêtée.")));
                        }
                        if let Some(i) = asked {
                            self.queue.jump(i);
                        }
                        self.stop();
                        return;
                    }
                }
            }
        }
    }

    fn play(&mut self) {
        match &self.player {
            Some(p) => {
                p.play();
                self.status = Status::Playing;
            }
            None if self.queue.current().is_some() => self.load(0.0, true),
            None => {}
        }
    }

    fn pause(&mut self) {
        if let Some(p) = &self.player {
            p.pause();
            self.status = Status::Paused;
        }
    }

    fn stop(&mut self) {
        self.player = None;
        self.status = Status::Stopped;
        self.offset = 0.0;
        self.duration = 0.0;
        self.gain = None;
    }

    /// Seeks by reopening the track at the target. `Player::try_seek` waits for the audio
    /// callback, which never answers if the device just died: that would freeze this thread.
    fn seek(&mut self, secs: f64) {
        if self.player.is_none() {
            return;
        }
        let target = secs.clamp(0.0, (self.duration - 0.25).max(0.0));
        let playing = self.status == Status::Playing;
        self.load_keeping_listened(target, playing);
    }

    fn position(&self) -> f64 {
        self.player.as_ref().map_or(0.0, |p| self.offset + p.get_pos().as_secs_f64()).min(if self.duration > 0.0 {
            self.duration
        } else {
            f64::MAX
        })
    }

    fn apply_volume(&self) {
        if let Some(p) = &self.player {
            // Perceptual curve: a linear slider feels far too loud in its lower half.
            p.set_volume(if self.muted { 0.0 } else { self.volume * self.volume });
        }
    }

    /// Reports the current track as played if it was listened to long enough.
    fn finish_current(&mut self) {
        if let Some(id) = self.queue.current().and_then(|c| c.track_id) {
            let enough = self.listened >= 30.0 || (self.duration > 0.0 && self.listened >= self.duration * 0.5);
            if enough {
                (self.emit)(Event::Played { track_id: id, listened: self.listened });
            }
        }
        self.listened = 0.0;
    }

    fn emit_state(&mut self) {
        self.last_emit = Instant::now();
        self.playing.store(self.status == Status::Playing, Ordering::Relaxed);
        (self.emit)(Event::State(PlayerState {
            status: self.status,
            position: self.position(),
            duration: self.duration,
            volume: self.volume,
            muted: self.muted,
            shuffle: self.queue.shuffle,
            repeat: self.queue.repeat,
            index: self.queue.current_index(),
            current: self.queue.current().cloned(),
            device_ok: self.sink.is_some(),
            device: self.device_name.clone(),
            gain_db: self.gain.map(|g| 20.0 * g.log10()),
        }));
    }

    fn emit_queue(&self) {
        (self.emit)(Event::Queue { items: self.queue.items.clone(), index: self.queue.current_index() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Plays a fixture on the real default output device. Run with `cargo test -- --ignored`.
    #[test]
    #[ignore = "needs an audio output device"]
    fn plays_seeks_and_advances_on_real_device() {
        let states: Arc<Mutex<Vec<PlayerState>>> = Default::default();
        let s2 = states.clone();
        let engine = Engine::spawn(
            Arc::new(move |ev| {
                if let Event::State(s) = ev {
                    s2.lock().unwrap().push(s);
                }
            }),
            0.0,
            Default::default(),
        );
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let item = |f: &str| QueueItem {
            track_id: None,
            path: dir.join(f).display().to_string(),
            title: f.into(),
            artist: String::new(),
            album: String::new(),
            duration: 2.0,
            cover: None,
        };
        engine.send(Cmd::SetQueue { items: vec![item("tone.opus"), item("tone.flac")], start: 0, play: true, position: 0.0 });
        std::thread::sleep(Duration::from_millis(800));
        let pos: Vec<f64> = states.lock().unwrap().iter().map(|s| s.position).collect();
        eprintln!("positions while playing: {pos:?}");
        assert!(pos.last().copied().unwrap_or(0.0) > 0.4, "position must advance while playing: {pos:?}");
        engine.send(Cmd::Seek { secs: 1.5 });
        std::thread::sleep(Duration::from_millis(1500));
        let last = states.lock().unwrap().last().cloned().unwrap();
        assert_eq!(last.status, Status::Playing);
        assert_eq!(last.index, Some(1), "should have advanced to the second track");
        std::thread::sleep(Duration::from_millis(2500));
        assert_eq!(states.lock().unwrap().last().unwrap().status, Status::Stopped);
    }

    #[test]
    #[ignore = "needs an audio output device"]
    fn normalisation_applies_the_gain_of_a_measured_track_without_stopping_it() {
        let last: Arc<Mutex<Option<PlayerState>>> = Default::default();
        let l2 = last.clone();
        let gains: Arc<Gains> = Default::default();
        let tone = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.flac");
        gains.put(7, Some(crate::loudness::Measure { lufs: -12.0, peak: 0.5 }), crate::loudness::file_mtime(&tone).unwrap());
        let engine = Engine::spawn(
            Arc::new(move |ev| {
                if let Event::State(s) = ev {
                    *l2.lock().unwrap() = Some(s);
                }
            }),
            0.0,
            gains,
        );
        let item = |track_id| QueueItem {
            track_id,
            path: tone.display().to_string(),
            title: "tone".into(),
            artist: String::new(),
            album: String::new(),
            duration: 2.0,
            cover: None,
        };
        let state = || {
            std::thread::sleep(Duration::from_millis(500));
            last.lock().unwrap().clone().unwrap()
        };
        engine.send(Cmd::SetQueue { items: vec![item(Some(7)), item(Some(8))], start: 0, play: true, position: 0.0 });
        assert_eq!(state().gain_db, None, "off: the track plays untouched");
        engine.send(Cmd::Normalize { on: true });
        let on = state();
        assert!((on.gain_db.unwrap() + 6.0).abs() < 0.01, "-12 LUFS is brought to -18: {:?}", on.gain_db);
        assert_eq!(on.status, Status::Playing, "the track goes on where it was");
        assert!(on.position > 0.4, "{}", on.position);
        engine.send(Cmd::Next);
        assert_eq!(state().gain_db, None, "a track that is not measured yet plays untouched");
        engine.send(Cmd::Normalize { on: false });
        engine.send(Cmd::Prev);
        assert_eq!(state().gain_db, None);
    }

    #[test]
    #[ignore = "needs an audio output device"]
    fn stops_after_a_few_unreadable_files() {
        let errors: Arc<Mutex<Vec<String>>> = Default::default();
        let last: Arc<Mutex<Option<PlayerState>>> = Default::default();
        let (e2, l2) = (errors.clone(), last.clone());
        let engine = Engine::spawn(
            Arc::new(move |ev| match ev {
                Event::Error(m) => e2.lock().unwrap().push(m),
                Event::State(s) => *l2.lock().unwrap() = Some(s),
                _ => {}
            }),
            0.0,
            Default::default(),
        );
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.flac");
        let item = |p: String| QueueItem {
            track_id: None,
            path: p,
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            duration: 2.0,
            cover: None,
        };
        // 7 missing files, then a readable one that must never be reached.
        let mut items: Vec<QueueItem> = (0..7).map(|i| item(format!("Z:\\missing\\{i}.flac"))).collect();
        items.push(item(fixture.display().to_string()));
        engine.send(Cmd::SetQueue { items, start: 0, play: true, position: 0.0 });
        std::thread::sleep(Duration::from_millis(800));
        assert_eq!(errors.lock().unwrap().len(), MAX_SKIPS + 1, "one per file, then one summary");
        let s = last.lock().unwrap().clone().unwrap();
        assert_eq!((s.status, s.index), (Status::Stopped, Some(0)), "stops on the track that was asked for");
    }
}
