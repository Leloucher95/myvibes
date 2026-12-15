//! Studio: records the immersive mode of the main window into an MP4, with the track's own sound.
//!
//! Two FFmpeg runs. The first captures the main window alone (`gfxcapture`, Windows Graphics
//! Capture: no desktop, taskbar, notification or cursor) into a temporary MKV, each frame stamped
//! with the wall clock; FFmpeg prints the time of the first one (`start:`). Playback starts once the
//! capture runs, and the engine's states give the wall-clock origin of the playback. The second run
//! adds the audio of the track file itself (no sound card: no echo, nothing else that plays), delayed
//! by the gap between the two origins and cut where the playback ended.

use crate::audio::queue::QueueItem;
use crate::audio::{Cmd, PlayerState, Status};
use crate::downloads::{self, classify::safe_name, tools};
use crate::{AppState, CmdResult, err, taskbar};
use serde::Serialize;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

// ---------------------------------------------------------------- pure parts

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    /// Output size; None = the window's own size.
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: u32,
    /// Video bitrate, kbit/s.
    pub kbps: u32,
}

/// The presets of the Studio screen (`QUALITIES` in `studio.svelte.ts`).
pub fn quality(name: &str) -> Quality {
    let (width, height, fps, kbps) = match name {
        "performance" => (Some(1280), Some(720), 30, 5_000),
        "balanced" => (Some(1920), Some(1080), 30, 8_000),
        "quality" => (Some(1920), Some(1080), 60, 12_000),
        _ => (None, None, 30, 8_000),
    };
    Quality { width, height, fps, kbps }
}

/// Captures the window `hwnd` without its cursor, scaled on the GPU, converted to 4:2:0 BT.709.
pub fn capture_filter(hwnd: u64, q: &Quality) -> String {
    let size = match (q.width, q.height) {
        (Some(w), Some(h)) => format!("width={w}:height={h}:resize_mode=scale_aspect"),
        // The window's own size, rounded down to even numbers (4:2:0 needs them).
        _ => "width=-2:height=-2".into(),
    };
    format!(
        "gfxcapture=hwnd={hwnd}:capture_cursor=0:display_border=0:max_framerate={}:{size},hwdownload,format=bgra,scale=out_color_matrix=bt709:out_range=tv,format=nv12",
        q.fps
    )
}

/// Tried in this order: the first that works on this computer is kept (`encoder`).
pub const ENCODERS: [&str; 5] = ["h264_nvenc", "h264_qsv", "h264_amf", "h264_mf", "libx264"];

pub fn encoder_args(enc: &str, q: &Quality) -> Vec<String> {
    let (b, max, buf) = (format!("{}k", q.kbps), format!("{}k", q.kbps * 3 / 2), format!("{}k", q.kbps * 2));
    let (b, max, buf) = (b.as_str(), max.as_str(), buf.as_str());
    let rate: Vec<&str> = match enc {
        "h264_nvenc" => vec!["-preset", "p4", "-rc", "vbr", "-b:v", b, "-maxrate", max, "-bufsize", buf],
        "h264_qsv" => vec!["-preset", "veryfast", "-b:v", b, "-maxrate", max],
        "h264_amf" => vec!["-quality", "speed", "-rc", "vbr_peak", "-b:v", b, "-maxrate", max],
        "h264_mf" => vec!["-b:v", b],
        // Software: the fastest presets keep up in real time on a modest processor.
        _ => vec!["-preset", "superfast", "-b:v", b, "-maxrate", max, "-bufsize", buf],
    };
    let gop = (q.fps * 2).to_string();
    ["-c:v", enc].into_iter().chain(rate).chain(["-g", gop.as_str()]).chain(BT709).map(String::from).collect()
}

const BT709: [&str; 6] = ["-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709"];

/// The live run: frames stamped with the wall clock, constant frame rate, never over a file.
pub fn capture_args(hwnd: u64, q: &Quality, enc: &str, out: &Path) -> Vec<String> {
    let fps = q.fps.to_string();
    let head = ["-hide_banner", "-nostats", "-use_wallclock_as_timestamps", "1", "-analyzeduration", "0", "-probesize", "32"];
    let mut a: Vec<String> = head.into_iter().map(String::from).collect();
    a.extend(["-f".into(), "lavfi".into(), "-i".into(), capture_filter(hwnd, q)]);
    a.extend(["-fps_mode", "cfr", "-r", fps.as_str()].map(String::from));
    a.extend(encoder_args(enc, q));
    a.extend(["-n".into(), out.display().to_string()]);
    a
}

/// The wall-clock time of the first frame, from FFmpeg's `Duration: N/A, start: 1797365873.067455, …`.
pub fn parse_start(line: &str) -> Option<f64> {
    if !line.contains("Duration:") {
        return None;
    }
    line.split_once("start: ")?.1.split(',').next()?.trim().parse().ok()
}

/// Wall-clock origin of the playback (time of a state − position it reports), from the engine's states.
#[derive(Default)]
pub struct Clock {
    origins: Vec<f64>,
}

/// States kept to estimate the origin (about ten seconds of them).
const CLOCK_SAMPLES: usize = 41;

impl Clock {
    /// Records a state sent while playing; false when the position jumped (seek, device reopened).
    pub fn push(&mut self, at: f64, pos: f64) -> bool {
        let o = at - pos;
        if self.origin().is_some_and(|m| (o - m).abs() > 0.5) {
            return false;
        }
        if self.origins.len() < CLOCK_SAMPLES {
            self.origins.push(o);
        }
        true
    }

    /// The median: the first state after « play » comes before the sound card has taken anything.
    pub fn origin(&self) -> Option<f64> {
        let mut v = self.origins.clone();
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied()
    }
}

#[derive(Clone, Debug)]
pub struct Sample {
    /// Wall clock (Unix seconds) when the engine sent the state.
    pub at: f64,
    pub status: Status,
    pub position: f64,
    pub duration: f64,
    pub path: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum End {
    Complete,
    Incomplete(String),
}

/// Whether a state that is not « playing this track » ends a recording that has started.
/// `last_pos` and `duration` come from the last « playing » state (a stop clears both).
pub fn judge(s: &Sample, path: &str, last_pos: f64, duration: f64) -> Option<End> {
    if s.path.as_deref() != Some(path) {
        return Some(End::Incomplete("le morceau a changé".into()));
    }
    match s.status {
        Status::Playing => None,
        Status::Paused => Some(End::Incomplete("la lecture a été mise en pause".into())),
        // At its natural end the engine reports « stopped » on the same track.
        Status::Stopped if last_pos >= duration - 1.0 => Some(End::Complete),
        Status::Stopped => Some(End::Incomplete("la lecture a été arrêtée".into())),
    }
}

/// `Artiste - Titre.mp4`, then `(2)`… : never over an existing file.
pub fn names(artist: &str, title: &str) -> impl Iterator<Item = String> {
    let title = if title.trim().is_empty() { "Sans titre" } else { title };
    let base = if artist.trim().is_empty() {
        safe_name(title, 120)
    } else {
        format!("{} - {}", safe_name(artist, 60), safe_name(title, 120))
    };
    std::iter::once(format!("{base}.mp4")).chain((2..100).map(move |i| format!("{base} ({i}).mp4")))
}

/// Room needed: the capture and the final file exist together for a moment.
fn needed_bytes(q: &Quality, secs: f64) -> u64 {
    let per_sec = (q.kbps as f64 + 192.0) * 1000.0 / 8.0;
    (per_sec * secs.max(1.0) * 2.0) as u64 + 200_000_000
}

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

// ---------------------------------------------------------------- FFmpeg runs

/// The live capture: FFmpeg running, the time of its first frame, the end of its log.
struct Capture {
    child: Child,
    stdin: Option<ChildStdin>,
    v0: f64,
    log: Arc<Mutex<VecDeque<String>>>,
}

impl Capture {
    /// Starts FFmpeg and waits until it has captured its first frame.
    fn start(ffmpeg: &Path, args: &[String]) -> Result<Capture, String> {
        let mut cmd = tools::command(ffmpeg, &args.iter().map(String::as_str).collect::<Vec<_>>());
        cmd.stdin(Stdio::piped()).stdout(Stdio::null());
        let mut child = cmd.spawn().map_err(|e| format!("FFmpeg n'a pas pu démarrer : {e}"))?;
        let stderr = child.stderr.take().expect("piped");
        let log: Arc<Mutex<VecDeque<String>>> = Default::default();
        let (tx, rx) = mpsc::channel();
        let log2 = log.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).split(b'\n').map_while(Result::ok) {
                let line = String::from_utf8_lossy(&line).trim_end().to_string();
                if let Some(v0) = parse_start(&line) {
                    let _ = tx.send(v0);
                }
                let mut l = log2.lock().unwrap();
                l.push_back(line);
                if l.len() > 40 {
                    l.pop_front();
                }
            }
        });
        let stdin = child.stdin.take();
        let mut cap = Capture { child, stdin, v0: 0.0, log };
        match rx.recv_timeout(Duration::from_secs(15)) {
            Ok(v0) => {
                cap.v0 = v0;
                Ok(cap)
            }
            Err(_) => {
                let why = cap.why();
                cap.abort();
                Err(format!("La capture de la fenêtre n'a pas démarré. {why}"))
            }
        }
    }

    fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// The last error lines FFmpeg wrote, in a form the user can act on.
    fn why(&self) -> String {
        let log = self.log.lock().unwrap();
        if log.iter().any(|l| l.contains("No space left")) {
            return "Plus assez d'espace sur le disque.".into();
        }
        let last: Vec<&str> = log
            .iter()
            .rev()
            .filter(|l| !l.trim().is_empty())
            .take(3)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if last.is_empty() { String::new() } else { format!("FFmpeg : {}", last.join(" / ")) }
    }

    /// Asks FFmpeg to stop (« q »), so that it closes the file properly.
    fn finish(mut self) -> Result<(), String> {
        if let Some(mut i) = self.stdin.take() {
            let _ = i.write_all(b"q");
        }
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            match self.child.try_wait() {
                Ok(Some(st)) if st.success() => return Ok(()),
                Ok(Some(_)) => return Err(format!("La capture s'est mal terminée. {}", self.why())),
                Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
                _ => {
                    // MKV stays readable up to the last frame written.
                    self.abort();
                    return Ok(());
                }
            }
        }
    }

    fn abort(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Adds the track's own sound to the capture: `delay` seconds of real silence first (the frames
/// before playback started), cut at `delay + length`.
fn mux(ffmpeg: &Path, video: &Path, item: &QueueItem, delay: f64, length: f64, out: &Path) -> Result<(), String> {
    let ms = (delay * 1000.0).round().max(0.0) as u64;
    let (v, o) = (video.display().to_string(), out.display().to_string());
    let (af, t) = (format!("adelay=delays={ms}:all=1"), format!("{:.3}", delay + length));
    let (title, artist) = (format!("title={}", item.title), format!("artist={}", item.artist));
    let args = [
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostdin",
        "-i",
        &v,
        "-i",
        &item.path,
        "-map",
        "0:v:0",
        "-map",
        "1:a:0",
        "-c:v",
        "copy",
        "-af",
        &af,
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-ar",
        "48000",
        "-t",
        &t,
        "-map_metadata",
        "-1",
        "-metadata",
        &title,
        "-metadata",
        &artist,
        "-movflags",
        "+faststart",
        "-n",
        &o,
    ];
    let timeout = Duration::from_secs(120 + length as u64);
    let r = tools::run(ffmpeg, &args, timeout, None).map_err(err)?;
    if r.code == 0 {
        return Ok(());
    }
    let _ = std::fs::remove_file(out);
    let detail = r.err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("délai dépassé").to_string();
    Err(if detail.contains("No space left") { "Plus assez d'espace sur le disque.".into() } else { detail })
}

/// Whether this FFmpeg can capture one window (`gfxcapture`, in recent builds only).
fn can_capture(ffmpeg: &Path) -> bool {
    tools::run(ffmpeg, &["-hide_banner", "-h", "filter=gfxcapture"], Duration::from_secs(15), None)
        .is_ok_and(|o| o.out.contains("hwnd") || o.err.contains("hwnd"))
}

/// The first H.264 encoder that works on this computer, tried once per FFmpeg copy.
fn encoder(ffmpeg: &Path) -> Option<String> {
    static CHOSEN: Mutex<Option<(PathBuf, String)>> = Mutex::new(None);
    if let Some((p, e)) = CHOSEN.lock().unwrap().as_ref()
        && p == ffmpeg
    {
        return Some(e.clone());
    }
    let q = quality("performance");
    let found = ENCODERS.into_iter().find(|enc| {
        let mut args: Vec<String> = [
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=1280x720:r=30,format=nv12",
            "-frames:v",
            "15",
        ]
        .map(String::from)
        .to_vec();
        args.extend(encoder_args(enc, &q));
        args.extend(["-f", "null", "-"].map(String::from));
        let ok = tools::run(ffmpeg, &args.iter().map(String::as_str).collect::<Vec<_>>(), Duration::from_secs(20), None)
            .is_ok_and(|o| o.code == 0);
        log::info!("studio: encoder {enc} {}", if ok { "works" } else { "unavailable" });
        ok
    })?;
    *CHOSEN.lock().unwrap() = Some((ffmpeg.to_path_buf(), found.to_string()));
    Some(found.to_string())
}

fn free_space(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::core::PCWSTR;
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free as *mut u64), None, None) }.ok()?;
    Some(free)
}

// ---------------------------------------------------------------- the recording

/// The recording in progress: where engine states go, and a stop asked by the interface.
struct Active {
    tx: Sender<Sample>,
    stop: Arc<Mutex<Option<String>>>,
}

static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);

/// Called by the engine's event sink for each state, on the audio thread: never waits.
pub fn observe(s: &PlayerState) {
    let at = now();
    let Ok(g) = ACTIVE.try_lock() else { return };
    if let Some(a) = g.as_ref() {
        let path = s.current.as_ref().map(|c| c.path.clone());
        let _ = a.tx.send(Sample { at, status: s.status, position: s.position, duration: s.duration, path });
    }
}

#[derive(Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct StudioEvent {
    /// recording | finalizing | done | error
    phase: &'static str,
    path: Option<String>,
    incomplete: bool,
    reason: Option<String>,
    message: Option<String>,
}

struct Job {
    ffmpeg: PathBuf,
    encoder: String,
    hwnd: u64,
    quality: Quality,
    item: QueueItem,
    dir: PathBuf,
    rx: Receiver<Sample>,
    stop: Arc<Mutex<Option<String>>>,
}

/// Records `item` (already loaded, paused at 0:00, immersive mode open) into `dest`
/// (default: Vidéos\Myvibes). Resolves to the folder once everything is checked; the rest is told by
/// `studio://state` events.
#[tauri::command]
pub async fn studio_start(item: QueueItem, quality: String, dest: Option<String>, app: AppHandle) -> CmdResult<String> {
    let (tx, rx) = mpsc::channel();
    let stop: Arc<Mutex<Option<String>>> = Default::default();
    {
        let mut a = ACTIVE.lock().unwrap();
        if a.is_some() {
            return Err("Un enregistrement est déjà en cours.".into());
        }
        *a = Some(Active { tx, stop: stop.clone() });
    }
    let prepared = prepare(&app, item, &quality, dest).await;
    let job = match prepared {
        Ok(f) => f(rx, stop),
        Err(e) => {
            *ACTIVE.lock().unwrap() = None;
            return Err(e);
        }
    };
    let dir = job.dir.display().to_string();
    std::thread::Builder::new().name("studio".into()).spawn(move || record(app, job)).map_err(|e| {
        *ACTIVE.lock().unwrap() = None;
        err(e)
    })?;
    Ok(dir)
}

type MakeJob = Box<dyn FnOnce(Receiver<Sample>, Arc<Mutex<Option<String>>>) -> Job + Send>;

/// Everything that can refuse before anything starts: file, FFmpeg, encoder, folder, free space.
async fn prepare(app: &AppHandle, item: QueueItem, quality_name: &str, dest: Option<String>) -> Result<MakeJob, String> {
    let w = app.get_webview_window("main").ok_or("Fenêtre principale introuvable.")?;
    let hwnd = w.hwnd().map_err(err)?.0 as usize as u64;
    let dir = match dest.filter(|d| !d.trim().is_empty()) {
        Some(d) => PathBuf::from(d),
        None => app.path().video_dir().map_err(err)?.join("Myvibes"),
    };
    let bin = downloads::bin_dir(app);
    let q = quality(quality_name);
    tauri::async_runtime::spawn_blocking(move || {
        if !Path::new(&item.path).is_file() {
            return Err(format!("Fichier introuvable : {}", item.path));
        }
        let ffmpeg = tools::find(&bin, "ffmpeg.exe")
            .ok_or("FFmpeg est nécessaire pour enregistrer une vidéo : installez-le avec le bouton « Installer FFmpeg ».")?;
        if !can_capture(&ffmpeg) {
            return Err(format!(
                "Cette copie de FFmpeg ({}) ne sait pas capturer une fenêtre. Installez celle de Myvibes (bouton « Installer FFmpeg »).",
                ffmpeg.display()
            ));
        }
        std::fs::create_dir_all(&dir).map_err(|e| format!("Dossier de destination inutilisable : {e}"))?;
        let need = needed_bytes(&q, item.duration);
        if free_space(&dir).is_some_and(|f| f < need) {
            return Err(format!("Espace disque insuffisant : il faut environ {} Mo libres dans {}.", need / 1_000_000, dir.display()));
        }
        let encoder = encoder(&ffmpeg).ok_or("Aucun encodeur vidéo H.264 n'a fonctionné avec cette copie de FFmpeg.")?;
        let make: MakeJob = Box::new(move |rx, stop| Job { ffmpeg, encoder, hwnd, quality: q, item, dir, rx, stop });
        Ok(make)
    })
    .await
    .map_err(err)?
}

/// Ends the recording in progress; the file is kept and marked incomplete.
#[tauri::command]
pub async fn studio_stop(reason: String) -> CmdResult<()> {
    if let Some(a) = ACTIVE.lock().unwrap().as_ref() {
        a.stop.lock().unwrap().get_or_insert(reason);
    }
    Ok(())
}

/// Opens a recorded video, or shows it selected in the Explorer.
#[tauri::command]
pub async fn studio_reveal(path: String, open: bool) -> CmdResult<()> {
    let p = PathBuf::from(&path);
    if !p.is_file() || !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4")) {
        return Err("Vidéo introuvable.".into());
    }
    let mut c = std::process::Command::new("explorer");
    if open {
        c.arg(&p);
    } else {
        c.arg(format!("/select,{}", p.display()));
    }
    c.spawn().map_err(err)?;
    Ok(())
}

fn record(app: AppHandle, job: Job) {
    let result = run(&app, &job);
    taskbar::set_progress(None);
    *ACTIVE.lock().unwrap() = None;
    let ev = match result {
        Ok((path, end)) => StudioEvent {
            phase: "done",
            path: Some(path.display().to_string()),
            incomplete: end != End::Complete,
            reason: match end {
                End::Complete => None,
                End::Incomplete(r) => Some(r),
            },
            message: None,
        },
        Err(message) => {
            log::warn!("studio: {message}");
            StudioEvent { phase: "error", message: Some(message), ..Default::default() }
        }
    };
    let _ = app.emit("studio://state", ev);
}

fn run(app: &AppHandle, job: &Job) -> Result<(PathBuf, End), String> {
    let emit = |phase| {
        let _ = app.emit("studio://state", StudioEvent { phase, ..Default::default() });
    };
    let engine = app.state::<AppState>().engine.clone();
    let item = &job.item;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let tmp = job.dir.join(format!("Myvibes-capture-{stamp}.mkv"));
    let cap = Capture::start(&job.ffmpeg, &capture_args(job.hwnd, &job.quality, &job.encoder, &tmp))?;
    let mut cap = Some(cap);
    let fail = |cap: &mut Option<Capture>, msg: String| -> Result<(PathBuf, End), String> {
        if let Some(c) = cap.take() {
            c.abort();
        }
        let _ = std::fs::remove_file(&tmp);
        Err(msg)
    };

    // Playback starts only now: the frames before it show the track at 0:00.
    while job.rx.try_recv().is_ok() {}
    engine.send(Cmd::Play);
    let play_sent = Instant::now();
    emit("recording");

    let (mut clock, mut started, mut last_pos, mut duration) = (Clock::default(), false, 0.0, item.duration);
    let (end, end_at) = loop {
        if let Some(reason) = job.stop.lock().unwrap().take() {
            if !started {
                return fail(&mut cap, "Enregistrement annulé avant le début de la lecture.".into());
            }
            break (End::Incomplete(reason), now());
        }
        let c = cap.as_mut().expect("capture running");
        if !c.running() {
            let why = c.why();
            return fail(&mut cap, format!("La capture s'est arrêtée. {why}"));
        }
        match job.rx.recv_timeout(Duration::from_millis(200)) {
            Ok(s) if s.status == Status::Playing && s.path.as_deref() == Some(&item.path) => {
                started = true;
                if !clock.push(s.at, s.position) {
                    break (End::Incomplete("la position de lecture a été déplacée".into()), s.at);
                }
                last_pos = s.position;
                if s.duration > 0.0 {
                    duration = s.duration;
                }
                taskbar::set_progress(Some(last_pos / duration.max(0.1)));
            }
            Ok(s) if started => {
                if let Some(e) = judge(&s, &item.path, last_pos, duration) {
                    break (e, s.at);
                }
            }
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return fail(&mut cap, "Le lecteur ne répond plus.".into()),
        }
        if !started && play_sent.elapsed() > Duration::from_secs(8) {
            return fail(&mut cap, "La lecture n'a pas démarré : vérifiez la sortie audio.".into());
        }
    };

    let cap = cap.take().expect("capture running");
    let v0 = cap.v0;
    cap.finish().inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    emit("finalizing");

    let origin = clock.origin().ok_or("La lecture n'a pas démarré.")?;
    let delay = (origin - v0).max(0.0);
    let length = if end == End::Complete { duration } else { (end_at - origin).clamp(0.0, duration) };
    log::info!(
        "studio: {} with {}, image before the first note {:.0} ms, {length:.2} s played ({end:?})",
        item.path,
        job.encoder,
        delay * 1000.0
    );

    let part = job.dir.join(format!("Myvibes-capture-{stamp}.part.mp4"));
    if let Err(e) = mux(&job.ffmpeg, &tmp, item, delay, length, &part) {
        return Err(format!("L'assemblage de la vidéo a échoué : {e}. La capture sans le son reste dans {}.", tmp.display()));
    }
    let _ = std::fs::remove_file(&tmp);
    for name in names(&item.artist, &item.title) {
        let target = job.dir.join(name);
        match downloads::place_new(&part, &target) {
            Ok(true) => return Ok((target, end)),
            Ok(false) => continue,
            Err(e) => return Err(format!("Impossible de ranger la vidéo : {e}. Elle reste dans {}.", part.display())),
        }
    }
    Err(format!("Trop de vidéos du même nom : la vidéo reste dans {}.", part.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(status: Status, position: f64, path: &str) -> Sample {
        Sample { at: 0.0, status, position, duration: 200.0, path: Some(path.into()) }
    }

    #[test]
    fn reads_the_time_of_the_first_frame() {
        assert_eq!(parse_start("  Duration: N/A, start: 1797365873.067455, bitrate: N/A"), Some(1797365873.067455));
        assert_eq!(parse_start("  Stream #0:0: Video: wrapped_avframe, start 1797365873.067455"), None);
        assert_eq!(parse_start("frame=  10 fps=0.0"), None);
    }

    #[test]
    fn the_origin_ignores_the_first_state_and_sees_a_jump() {
        let mut c = Clock::default();
        // The state sent on « play » comes 30 ms before the sound card has taken anything.
        assert!(c.push(100.0, 0.0));
        for i in 1..10 {
            assert!(c.push(100.03 + i as f64 * 0.25, i as f64 * 0.25));
        }
        assert!((c.origin().unwrap() - 100.03).abs() < 1e-9);
        assert!(!c.push(103.0, 30.0), "a seek moves the origin by seconds");
        assert!(c.push(130.04, 30.0), "drift of a few ms is not a jump");
    }

    #[test]
    fn the_end_of_a_recording() {
        let p = "C:\\m\\a.flac";
        assert_eq!(judge(&sample(Status::Playing, 10.0, p), p, 10.0, 200.0), None);
        assert_eq!(judge(&sample(Status::Stopped, 0.0, p), p, 199.8, 200.0), Some(End::Complete));
        assert!(matches!(judge(&sample(Status::Stopped, 0.0, p), p, 50.0, 200.0), Some(End::Incomplete(_))));
        assert!(matches!(judge(&sample(Status::Paused, 50.0, p), p, 50.0, 200.0), Some(End::Incomplete(_))));
        assert!(matches!(judge(&sample(Status::Playing, 1.0, "C:\\m\\b.flac"), p, 50.0, 200.0), Some(End::Incomplete(_))));
    }

    #[test]
    fn file_names_never_reuse_one() {
        let n: Vec<String> = names("X", "Y").take(3).collect();
        assert_eq!(n, ["X - Y.mp4", "X - Y (2).mp4", "X - Y (3).mp4"]);
        assert_eq!(names("", "a/b").next().unwrap(), "a_b.mp4");
        assert_eq!(names("  ", " ").next().unwrap(), "Sans titre.mp4");
        assert_eq!(names("X", "Y").count(), 99);
    }

    #[test]
    fn the_capture_hides_the_cursor_and_scales_on_the_gpu() {
        let f = capture_filter(42, &quality("balanced"));
        assert!(f.starts_with("gfxcapture=hwnd=42:capture_cursor=0:"));
        assert!(f.contains("width=1920:height=1080"));
        assert!(capture_filter(42, &quality("native")).contains("width=-2:height=-2"));
        let a = capture_args(42, &quality("quality"), "libx264", Path::new("C:\\v\\x.mkv"));
        assert!(a.windows(2).any(|w| w == ["-r", "60"]));
        assert!(a.windows(2).any(|w| w == ["-g", "120"]));
        assert_eq!(a.last().unwrap(), "C:\\v\\x.mkv");
        assert_eq!(a[a.len() - 2], "-n", "never over an existing file");
    }

    #[test]
    fn room_for_both_files() {
        assert_eq!(needed_bytes(&quality("balanced"), 100.0), ((8000.0 + 192.0) * 125.0 * 200.0) as u64 + 200_000_000);
    }

    /// Captures a test window for two seconds and adds a fixture's sound. Needs FFmpeg with
    /// `gfxcapture` (and ffplay) on the PATH, a GPU and a desktop: `cargo test -- --ignored`.
    #[test]
    #[ignore = "needs FFmpeg with gfxcapture, ffplay and a desktop"]
    fn records_a_window_with_the_track_sound() {
        use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
        use windows::core::{HSTRING, PCWSTR};
        let none = Path::new("");
        let (ffmpeg, ffprobe, ffplay) = (
            tools::find(none, "ffmpeg.exe").unwrap(),
            tools::find(none, "ffprobe.exe").unwrap(),
            tools::find(none, "ffplay.exe").unwrap(),
        );
        let mut window = std::process::Command::new(ffplay)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-window_title",
                "myvibes-studio-test",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=640x360:r=30",
            ])
            .spawn()
            .unwrap();
        let hwnd = (0..50)
            .find_map(|_| {
                std::thread::sleep(Duration::from_millis(100));
                unsafe { FindWindowW(PCWSTR::null(), &HSTRING::from("myvibes-studio-test")) }.ok().filter(|h| !h.is_invalid())
            })
            .expect("test window")
            .0 as usize as u64;
        let dir = std::env::temp_dir().join(format!("myvibes-studio-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tmp, out) = (dir.join("cap.mkv"), dir.join("out.mp4"));
        let q = quality("performance");
        let enc = encoder(&ffmpeg).expect("an encoder");
        let cap = Capture::start(&ffmpeg, &capture_args(hwnd, &q, &enc, &tmp)).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let origin = now();
        std::thread::sleep(Duration::from_millis(2300));
        let v0 = cap.v0;
        cap.finish().unwrap();
        let _ = window.kill();
        let _ = window.wait();
        let tone = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.flac");
        let item = QueueItem {
            track_id: None,
            path: tone.display().to_string(),
            title: "Tone".into(),
            artist: "Test".into(),
            album: String::new(),
            duration: 2.0,
            cover: None,
        };
        let delay = origin - v0;
        mux(&ffmpeg, &tmp, &item, delay, 2.0, &out).unwrap();
        let probe = |what: &str| {
            let o = tools::run(
                &ffprobe,
                &["-v", "error", "-show_entries", what, "-of", "csv=p=0", &out.display().to_string()],
                Duration::from_secs(20),
                None,
            )
            .unwrap();
            o.out.trim().to_string()
        };
        let codecs = probe("stream=codec_name");
        let duration: f64 = probe("format=duration").parse().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        eprintln!("encoder {enc}, image before the sound {:.0} ms, codecs {codecs:?}, duration {duration}", delay * 1000.0);
        assert_eq!(codecs.lines().collect::<Vec<_>>(), ["h264", "aac"]);
        assert!((duration - (delay + 2.0)).abs() < 0.15, "{duration} vs {}", delay + 2.0);
    }
}
