//! Volume normalisation, at the ReplayGain 2.0 reference level. The loudness of each track is
//! measured once in a background thread (EBU R128 integrated loudness, and its highest sample),
//! kept in the database, and playback applies a gain computed from it. Audio files are only
//! ever read: nothing is written into them.

use crate::audio::source::FileSource;
use crate::{AppState, CmdResult, db, err};
use ebur128::{EbuR128, Mode};
use rodio::Source;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use tauri::{AppHandle, Emitter, Manager, State};

/// ReplayGain 2.0 plays every track at this integrated loudness.
pub const TARGET_LUFS: f64 = -18.0;

/// What was measured on one track: integrated loudness in LUFS, highest sample (1.0 = full scale).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub lufs: f64,
    pub peak: f64,
}

impl Measure {
    /// Linear gain that brings the track to the target loudness, stopped where its highest sample
    /// would reach full scale: a quiet track is never raised into clipping.
    pub fn gain(self) -> f32 {
        let wanted = 10f64.powf((TARGET_LUFS - self.lufs) / 20.0);
        let ceiling = if self.peak > 0.0 { 1.0 / self.peak } else { f64::MAX };
        wanted.min(ceiling) as f32
    }
}

/// Measures a stream of interleaved samples.
pub struct Meter {
    ebu: EbuR128,
    channels: u32,
}

impl Meter {
    pub fn new(channels: u32, rate: u32) -> Result<Self, String> {
        let ebu = EbuR128::new(channels, rate, Mode::I | Mode::SAMPLE_PEAK).map_err(|e| format!("mesure impossible : {e}"))?;
        Ok(Self { ebu, channels })
    }

    /// `interleaved` holds whole frames (a multiple of the channel count).
    pub fn feed(&mut self, interleaved: &[f32]) -> Result<(), String> {
        self.ebu.add_frames_f32(interleaved).map_err(|e| format!("mesure impossible : {e}"))
    }

    /// None when there was nothing to measure (silence, or less than one 400 ms block).
    pub fn finish(&self) -> Option<Measure> {
        let lufs = self.ebu.loudness_global().ok().filter(|l| l.is_finite())?;
        let peak = (0..self.channels).filter_map(|c| self.ebu.sample_peak(c).ok()).fold(0.0, f64::max);
        Some(Measure { lufs, peak })
    }
}

/// Decodes a whole file and measures it. `Ok(None)`: the file holds nothing measurable.
/// `stop` is asked between blocks; once it answers true the measure is abandoned.
pub fn measure_file(path: &Path, stop: &dyn Fn() -> bool) -> Result<Option<Measure>, String> {
    let mut src = FileSource::open(path)?;
    let (channels, rate) = (src.channels().get() as u32, src.sample_rate().get());
    let mut meter = Meter::new(channels, rate)?;
    let block = channels as usize * 8192;
    let mut buf = Vec::with_capacity(block);
    loop {
        buf.clear();
        buf.extend(src.by_ref().take(block));
        if buf.is_empty() {
            break;
        }
        if stop() {
            return Err("mesure interrompue".into());
        }
        if src.channels().get() as u32 != channels || src.sample_rate().get() != rate {
            return Err("le format du flux change en cours de fichier".into());
        }
        meter.feed(&buf[..buf.len() - buf.len() % channels as usize])?;
    }
    if src.failed.load(Ordering::Relaxed) {
        return Err("fichier endommagé".into());
    }
    Ok(meter.finish())
}

/// Modification time of a file in whole seconds, as the library scan records it.
pub fn file_mtime(path: &Path) -> Option<i64> {
    crate::library::scan::stat(path).map(|(_, mtime)| mtime)
}

/// What the audio thread reads to play a track at the right level. Kept in memory, so that the
/// audio thread never waits on the database.
#[derive(Default)]
pub struct Gains {
    on: AtomicBool,
    /// Per track: its measure, and the modification time of the file it was made on.
    known: RwLock<HashMap<i64, (Measure, i64)>>,
}

impl Gains {
    pub fn set_on(&self, on: bool) {
        self.on.store(on, Ordering::SeqCst);
    }

    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::SeqCst)
    }

    /// Reads every measure the database holds for the files as it knows them now.
    pub fn load(&self, c: &Connection) -> rusqlite::Result<()> {
        let mut st = c.prepare(
            "SELECT id, loudness, peak, loudness_mtime FROM tracks WHERE loudness IS NOT NULL AND loudness_mtime = mtime",
        )?;
        let rows = st.query_map([], |r| {
            Ok((r.get(0)?, (Measure { lufs: r.get(1)?, peak: r.get::<_, Option<f64>>(2)?.unwrap_or(0.0) }, r.get(3)?)))
        })?;
        let known = rows.collect::<Result<HashMap<i64, (Measure, i64)>, _>>()?;
        *self.known.write().unwrap_or_else(|e| e.into_inner()) = known;
        Ok(())
    }

    /// `mtime`: modification time of the file the measure was made on.
    pub fn put(&self, track_id: i64, measure: Option<Measure>, mtime: i64) {
        let mut known = self.known.write().unwrap_or_else(|e| e.into_inner());
        match measure {
            Some(m) => known.insert(track_id, (m, mtime)),
            None => known.remove(&track_id),
        };
    }

    /// The gain to play a file with. `mtime` is the modification time of the file right now: a
    /// measure made on another version of it (the file was replaced, or the track id now names
    /// another file) does not apply. None also while normalisation is off, for a file that is not
    /// in the library, and for a track that is not measured yet: all those play untouched.
    pub fn gain(&self, track_id: Option<i64>, mtime: Option<i64>) -> Option<f32> {
        if !self.is_on() {
            return None;
        }
        let known = self.known.read().unwrap_or_else(|e| e.into_inner());
        let (measure, made_on) = known.get(&track_id?)?;
        (Some(*made_on) == mtime).then(|| measure.gain())
    }
}

// ---------------------------------------------------------------- background measuring

static RUNNING: AtomicBool = AtomicBool::new(false);

/// A track is to measure when it never was, or when its file changed since.
const PENDING: &str = "missing = 0 AND (loudness_mtime IS NULL OR loudness_mtime != mtime)";

fn next_pending(c: &Connection) -> rusqlite::Result<Option<(i64, String, i64)>> {
    c.query_row(&format!("SELECT id, path, mtime FROM tracks WHERE {PENDING} ORDER BY id LIMIT 1"), [], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    })
    .optional()
}

/// Records the result for the file as it was when measured (`mtime`); `None` = nothing measurable.
/// False when the track left the library or its file changed meanwhile: nothing is recorded, and
/// the measure must not be used.
fn store(c: &Connection, id: i64, mtime: i64, m: Option<Measure>) -> rusqlite::Result<bool> {
    let recorded = c.execute(
        "UPDATE tracks SET loudness = ?2, peak = ?3, loudness_mtime = ?4 WHERE id = ?1 AND mtime = ?4",
        params![id, m.map(|m| m.lufs), m.map(|m| m.peak), mtime],
    )?;
    Ok(recorded > 0)
}

#[derive(Debug, PartialEq)]
enum Step {
    /// Nothing is left to measure.
    Idle,
    Measured,
    /// `stop` said yes while measuring: nothing was recorded, the track stays to measure.
    Interrupted,
}

/// Measures the next track that needs it, if any.
fn measure_next(c: &Connection, gains: &Gains, stop: &dyn Fn() -> bool) -> rusqlite::Result<Step> {
    let Some((id, path, mtime)) = next_pending(c)? else { return Ok(Step::Idle) };
    let interrupted = std::cell::Cell::new(false);
    let measured = measure_file(Path::new(&path), &|| {
        interrupted.set(interrupted.get() || stop());
        interrupted.get()
    });
    if interrupted.get() {
        return Ok(Step::Interrupted);
    }
    let m = measured.unwrap_or_else(|e| {
        log::warn!("loudness: {path}: {e}");
        None
    });
    if store(c, id, mtime, m)? {
        gains.put(id, m, mtime);
    }
    Ok(Step::Measured)
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    enabled: bool,
    running: bool,
    /// Tracks with a measure that matches their file.
    measured: i64,
    /// Tracks still to measure.
    pending: i64,
    /// Tracks that could not be measured (unreadable, or silent).
    unmeasurable: i64,
}

fn status(c: &Connection, gains: &Gains) -> rusqlite::Result<Status> {
    let count = |cond: &str| c.query_row(&format!("SELECT count(*) FROM tracks WHERE {cond}"), [], |r| r.get(0));
    Ok(Status {
        enabled: gains.is_on(),
        running: RUNNING.load(Ordering::SeqCst),
        measured: count("missing = 0 AND loudness IS NOT NULL AND loudness_mtime = mtime")?,
        pending: count(PENDING)?,
        unmeasurable: count("missing = 0 AND loudness IS NULL AND loudness_mtime = mtime")?,
    })
}

#[tauri::command]
pub async fn loudness_status(state: State<'_, AppState>) -> CmdResult<Status> {
    let c = state.db.lock().map_err(err)?;
    status(&c, &state.gains).map_err(err)
}

/// Asks Windows to run this thread in the background (processor, disk and memory priority):
/// measuring must never get in the way of playback or of the interface.
fn background_priority() {
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
        // SAFETY: both calls only concern the calling thread, through its own pseudo-handle.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
    }
}

/// Returns true when the run was cut short because normalisation was switched off.
fn run(app: &AppHandle, gains: &Gains) -> rusqlite::Result<bool> {
    let c = db::open(&app.state::<AppState>().data_dir.join("myvibes.db"))?;
    loop {
        if !gains.is_on() {
            return Ok(true);
        }
        match measure_next(&c, gains, &|| !gains.is_on())? {
            Step::Idle => return Ok(false),
            Step::Interrupted => return Ok(true),
            Step::Measured => {
                let _ = app.emit("loudness://progress", status(&c, gains)?);
            }
        }
    }
}

/// Measures, one at a time, the tracks that are not measured yet. Does nothing while normalisation
/// is off or while a run is already going. Returns whether a run was started.
pub fn start(app: AppHandle) -> bool {
    let gains: Arc<Gains> = app.state::<AppState>().gains.clone();
    if !gains.is_on() || RUNNING.swap(true, Ordering::SeqCst) {
        return false;
    }
    let spawned = std::thread::Builder::new().name("loudness".into()).spawn(move || {
        background_priority();
        let cut_short = run(&app, &gains).unwrap_or_else(|e| {
            log::error!("loudness: {e}");
            false
        });
        RUNNING.store(false, Ordering::SeqCst);
        if let Ok(s) = app.state::<AppState>().db.lock().map_err(err).and_then(|c| status(&c, &gains).map_err(err)) {
            let _ = app.emit("loudness://progress", s);
        }
        // Switched off, then on again while this run was winding down: that request found a run
        // still going and started none. This one is over now: take over.
        if cut_short && gains.is_on() {
            start(app);
        }
    });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::SeqCst);
    }
    spawned.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    /// EBU Tech 3341, test signal 1: a stereo 1 kHz sine at -23 dBFS for 20 s reads -23.0 LUFS (±0.1).
    #[test]
    fn reads_the_ebu_reference_signal() {
        let (rate, amp) = (48_000u32, 10f32.powf(-23.0 / 20.0));
        let mut meter = Meter::new(2, rate).unwrap();
        let frames: Vec<f32> = (0..rate * 20)
            .flat_map(|i| {
                let s = amp * (TAU * 1000.0 * i as f32 / rate as f32).sin();
                [s, s]
            })
            .collect();
        for block in frames.chunks(2 * 4096) {
            meter.feed(block).unwrap();
        }
        let m = meter.finish().unwrap();
        assert!((m.lufs + 23.0).abs() <= 0.1, "{} LUFS", m.lufs);
        assert!((m.peak - amp as f64).abs() < 1e-3, "peak {}", m.peak);
    }

    #[test]
    fn silence_has_no_measure() {
        let mut meter = Meter::new(2, 44_100).unwrap();
        meter.feed(&vec![0.0; 2 * 44_100 * 3]).unwrap();
        assert_eq!(meter.finish(), None);
    }

    #[test]
    fn the_gain_reaches_the_target_without_clipping() {
        let g = |lufs: f64, peak: f64| Measure { lufs, peak }.gain();
        assert!((g(-18.0, 0.5) - 1.0).abs() < 1e-6, "a track at the target is left alone");
        // A loud modern master, -9 LUFS: 9 dB down.
        assert!((20.0 * g(-9.0, 1.0).log10() + 9.0).abs() < 1e-3);
        // A quiet track would need +12 dB; its highest sample only leaves room for +6 dB.
        assert!((g(-30.0, 0.5) - 2.0).abs() < 1e-6);
        // Room enough: the full +6 dB.
        assert!((20.0 * g(-24.0, 0.1).log10() - 6.0).abs() < 1e-3);
    }

    #[test]
    fn measures_a_real_file_and_can_be_interrupted() {
        let tone = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.flac");
        let m = measure_file(&tone, &|| false).unwrap().expect("a tone is measurable");
        assert!(m.lufs < 0.0 && m.lufs > -70.0, "{} LUFS", m.lufs);
        assert!(m.peak > 0.0 && m.peak <= 1.0, "peak {}", m.peak);
        assert!(measure_file(&tone, &|| true).is_err());
        assert!(measure_file(Path::new("nowhere.flac"), &|| false).is_err());
    }

    fn db_with_track() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        c.execute(
            "INSERT INTO tracks(id, path, size, mtime, title, artist, album, added_at) VALUES (1, 'a.flac', 1, 100, 't', 'a', 'b', 0)",
            [],
        )
        .unwrap();
        c
    }

    #[test]
    fn a_track_is_measured_once_per_version_of_its_file() {
        let c = db_with_track();
        assert_eq!(next_pending(&c).unwrap(), Some((1, "a.flac".into(), 100)));
        assert!(store(&c, 1, 100, Some(Measure { lufs: -9.5, peak: 0.98 })).unwrap());
        assert_eq!(next_pending(&c).unwrap(), None);
        // The file is replaced: its measure no longer applies.
        c.execute("UPDATE tracks SET mtime = 200 WHERE id = 1", []).unwrap();
        assert_eq!(next_pending(&c).unwrap().map(|p| p.0), Some(1));
        // A measure that ends after the file changed again, or after the track left the library,
        // is recorded nowhere: it describes a file that is no longer the one in the library.
        assert!(!store(&c, 1, 150, Some(Measure { lufs: -9.5, peak: 0.98 })).unwrap());
        assert!(!store(&c, 99, 200, Some(Measure { lufs: -9.5, peak: 0.98 })).unwrap());
        assert_eq!(next_pending(&c).unwrap().map(|p| p.0), Some(1));
        // An unreadable file is not asked again until it changes.
        assert!(store(&c, 1, 200, None).unwrap());
        assert_eq!(next_pending(&c).unwrap(), None);
        let gains = Gains::default();
        let s = status(&c, &gains).unwrap();
        assert_eq!((s.measured, s.pending, s.unmeasurable), (0, 0, 1));
    }

    #[test]
    fn gains_apply_only_when_on_and_only_to_current_measures() {
        let c = db_with_track();
        c.execute(
            "INSERT INTO tracks(id, path, size, mtime, title, artist, album, added_at, loudness, peak, loudness_mtime)
             VALUES (2, 'b.flac', 1, 100, 't', 'a', 'b', 0, -12.0, 0.9, 100), (3, 'c.flac', 1, 300, 't', 'a', 'b', 0, -12.0, 0.9, 100)",
            [],
        )
        .unwrap();
        let gains = Gains::default();
        gains.load(&c).unwrap();
        assert_eq!(gains.gain(Some(2), Some(100)), None, "off: every track plays untouched");
        gains.set_on(true);
        assert!((20.0 * gains.gain(Some(2), Some(100)).unwrap().log10() + 6.0).abs() < 1e-3);
        assert_eq!(gains.gain(Some(1), Some(100)), None, "not measured yet");
        assert_eq!(gains.gain(Some(3), Some(300)), None, "its file changed since the measure");
        assert_eq!(gains.gain(None, Some(100)), None, "a file outside the library");
        gains.put(1, Some(Measure { lufs: -18.0, peak: 0.5 }), 100);
        assert_eq!(gains.gain(Some(1), Some(100)), Some(1.0));
    }

    /// The table is read while the library goes on changing: a measure only applies to the file
    /// it was made on, whatever the table still holds.
    #[test]
    fn a_measure_never_applies_to_another_version_of_the_file() {
        let gains = Gains::default();
        gains.set_on(true);
        gains.put(7, Some(Measure { lufs: -30.0, peak: 0.5 }), 100);
        assert_eq!(gains.gain(Some(7), Some(100)), Some(2.0));
        assert_eq!(gains.gain(Some(7), Some(101)), None, "the file was replaced (or the id now names another file)");
        assert_eq!(gains.gain(Some(7), None), None, "the file cannot be read");
        gains.put(7, None, 101);
        assert_eq!(gains.gain(Some(7), Some(100)), None, "measured again, nothing measurable");
    }

    #[test]
    fn measuring_goes_one_track_at_a_time_and_an_interrupted_measure_leaves_no_trace() {
        let tone = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.flac");
        let c = db_with_track();
        c.execute("UPDATE tracks SET path = ?1 WHERE id = 1", [tone.display().to_string()]).unwrap();
        let gains = Gains::default();
        gains.set_on(true);

        // Switched off while measuring: the track is neither measured nor given up on.
        assert_eq!(measure_next(&c, &gains, &|| true).unwrap(), Step::Interrupted);
        assert_eq!(next_pending(&c).unwrap().map(|p| p.0), Some(1));
        assert_eq!(gains.gain(Some(1), Some(100)), None);

        assert_eq!(measure_next(&c, &gains, &|| false).unwrap(), Step::Measured);
        assert!(gains.gain(Some(1), Some(100)).is_some(), "usable at once, for the file as it was measured");
        let s = status(&c, &gains).unwrap();
        assert_eq!((s.measured, s.pending, s.unmeasurable), (1, 0, 0));
        assert_eq!(measure_next(&c, &gains, &|| false).unwrap(), Step::Idle);
    }

    #[test]
    fn the_modification_time_is_the_one_the_library_records() {
        let tone = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.flac");
        assert_eq!(file_mtime(&tone), crate::library::scan::stat(&tone).map(|s| s.1));
        assert!(file_mtime(&tone).is_some());
        assert_eq!(file_mtime(Path::new("nowhere.flac")), None);
    }
}
