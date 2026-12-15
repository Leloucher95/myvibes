//! Download center: search, analysis, queue, verification and filing into the library.
//! Port of the legacy pipeline (docs/AUDIT_PHASE0.md §2) with the gaps it lists fixed:
//! minimum quality floor, queue with parallel jobs / priority / pause / resume, chosen destination.
pub mod classify;
pub mod tools;

use crate::library::scan::{self, fold};
use crate::{AppState, CmdResult, db, err};
use classify::{Candidate, Mode, Prefs, Version};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tools::{Handle, Integrity, Tools};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Queued,
    Analyzing,
    Downloading,
    Verifying,
    Paused,
    Done,
    Skipped,
    Failed,
    Canceled,
}

impl Status {
    fn active(self) -> bool {
        matches!(self, Status::Analyzing | Status::Downloading | Status::Verifying)
    }
    fn finished(self) -> bool {
        matches!(self, Status::Done | Status::Skipped | Status::Failed | Status::Canceled)
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: i64,
    pub input: String,
    pub mode: Mode,
    pub status: Status,
    pub priority: i64,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub source: Option<String>,
    /// Real format read by ffprobe once verified; the expected format before that.
    pub format: Option<String>,
    pub path: Option<String>,
    pub error: Option<String>,
    pub note: Option<String>,
    pub progress: f64,
    pub speed: f64,
    pub eta: f64,
    pub size: f64,
    pub created_at: i64,
    pub finished_at: Option<i64>,
    #[serde(skip)]
    version: Option<Version>,
    #[serde(skip)]
    handle: Handle,
    #[serde(skip)]
    stop: Option<Status>,
    /// A worker thread currently owns this job: the scheduler must never start a second one.
    #[serde(skip)]
    running: bool,
}

#[derive(Default)]
pub struct JobQueue {
    jobs: Vec<Job>,
    dirty: bool,
}

pub struct Downloads {
    pub mgr: Arc<Mutex<JobQueue>>,
    pub installing: AtomicBool,
    /// yt-dlp is replacing itself: no new job starts meanwhile.
    pub updating: AtomicBool,
}

/// yt-dlp breaks whenever platforms change: Myvibes' own copy is refreshed at most once a day.
const YTDLP_CHECK_EVERY: i64 = 24 * 3600;
const YTDLP_CHECKED_AT: &str = "downloads.ytdlpCheckedAt";

struct Settings {
    parallel: usize,
    prefs: Prefs,
    candidates: usize,
    soundcloud: bool,
    accepted: bool,
    dest: PathBuf,
}

fn settings(c: &Connection, app: &AppHandle) -> Settings {
    let get = |k: &str| db::get_setting(c, k);
    let flag = |k: &str, d: bool| get(k).map_or(d, |v| v == "1" || v == "true");
    let first_folder: Option<String> = c.query_row("SELECT path FROM folders ORDER BY id LIMIT 1", [], |r| r.get(0)).ok();
    let dest = get("downloads.dest")
        .or(first_folder)
        .map(PathBuf::from)
        .or_else(|| app.path().audio_dir().ok().map(|d| d.join("Myvibes")))
        .unwrap_or_else(|| PathBuf::from("Musique"));
    Settings {
        parallel: get("downloads.parallel").and_then(|v| v.parse().ok()).unwrap_or(2usize).clamp(1, 4),
        prefs: Prefs {
            include_8d: flag("downloads.include8d", true),
            floor: get("downloads.floor").and_then(|v| v.parse().ok()).unwrap_or(0u8).min(4),
        },
        candidates: get("downloads.candidates").and_then(|v| v.parse().ok()).unwrap_or(4usize).clamp(1, 10),
        soundcloud: flag("downloads.soundcloud", true),
        accepted: flag("downloads.warningAccepted", false),
        dest,
    }
}

pub(crate) fn bin_dir(app: &AppHandle) -> PathBuf {
    app.state::<AppState>().data_dir.join("bin")
}

fn open_db(app: &AppHandle) -> Result<Connection, String> {
    db::open(&app.state::<AppState>().data_dir.join("myvibes.db")).map_err(err)
}

// ---------------------------------------------------------------- analysis (search → ranked versions)

fn base_args(t: &Tools) -> Vec<String> {
    // Never any cookie or account option: only what is publicly reachable.
    let mut a: Vec<String> = ["--encoding", "utf-8", "--no-warnings", "--no-playlist"].map(String::from).to_vec();
    if t.deno {
        a.extend(["--js-runtimes".into(), "deno".into()]);
    }
    a
}

fn ytdlp_json(t: &Tools, extra: &[&str], target: &str, timeout: u64) -> Result<Value, String> {
    let exe = t.ytdlp.as_ref().ok_or("yt-dlp introuvable")?;
    let mut args = base_args(t);
    args.extend(extra.iter().map(|s| s.to_string()));
    args.push(target.to_string());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let o = tools::run(exe, &refs, Duration::from_secs(timeout), None).map_err(err)?;
    if o.code != 0 {
        log::warn!("yt-dlp failed on {target}: {}", o.err.lines().last().unwrap_or(""));
        return Err(classify::friendly_error(&o.err));
    }
    serde_json::from_str(&o.out).map_err(err)
}

/// Runs `f` over `items` with at most `n` threads at a time, keeping the order.
fn parallel<T: Sync, R: Send>(items: &[T], n: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let mut out = Vec::with_capacity(items.len());
    for chunk in items.chunks(n.max(1)) {
        let res: Vec<R> = std::thread::scope(|s| {
            let hs: Vec<_> = chunk.iter().map(|it| s.spawn(|| f(it))).collect();
            hs.into_iter().map(|h| h.join().expect("analysis thread")).collect()
        });
        out.extend(res);
    }
    out
}

fn is_url(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://")
}

fn find_candidates(t: &Tools, query: &str, mode: Mode, s: &Settings) -> Vec<Candidate> {
    let n = s.candidates;
    let mut specs = vec![("YouTube", format!("ytsearch{}:{query}", n + 3))];
    if mode == Mode::Immersion {
        specs.push(("YouTube", format!("ytsearch3:{query} Dolby Atmos spatial audio")));
        if s.prefs.include_8d {
            specs.push(("YouTube", format!("ytsearch3:{query} 8D audio binaural")));
        }
    }
    if s.soundcloud {
        specs.push(("SoundCloud", format!("scsearch{n}:{query}")));
    }
    let results = parallel(&specs, 3, |(_, spec)| ytdlp_json(t, &["--flat-playlist", "--dump-single-json"], spec, 90));
    let mut all = Vec::new();
    for ((src, _), r) in specs.iter().zip(results) {
        let Ok(j) = r else { continue };
        for e in j.get("entries").and_then(Value::as_array).into_iter().flatten() {
            let url = e.get("url").or_else(|| e.get("webpage_url")).and_then(Value::as_str).unwrap_or("");
            if url.is_empty() {
                continue;
            }
            all.push(Candidate {
                url: url.into(),
                title: e.get("title").and_then(Value::as_str).unwrap_or("").into(),
                uploader: e.get("channel").or_else(|| e.get("uploader")).and_then(Value::as_str).unwrap_or("").into(),
                duration: e.get("duration").and_then(Value::as_f64).unwrap_or(0.0),
                source: (*src).into(),
                idx: all.len(),
                rel: 1.0,
            });
        }
    }
    classify::select_candidates(all, query, n + if mode == Mode::Immersion { 3 } else { 0 })
}

/// Quality class of the best copy of this song already in the library: (spatial, quality).
fn library_quality(c: &Connection, artist: &str, title: &str) -> Option<(u8, u8)> {
    let (fa, ft) = (fold(artist), fold(title));
    let mut st = c
        .prepare("SELECT artist, title, codec, sample_rate, bit_depth, channels, bitrate FROM tracks WHERE missing = 0 AND search LIKE ?1")
        .ok()?;
    let rows = st
        .query_map([format!("%{}%", ft.replace('%', ""))], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, Option<i64>>(5)?,
                r.get::<_, Option<i64>>(6)?,
            ))
        })
        .ok()?;
    rows.flatten()
        .filter(|(a, t, ..)| fold(a) == fa && fold(t) == ft)
        .map(|(_, _, codec, sr, bits, ch, br)| {
            let codec = codec.unwrap_or_default();
            let lossless = matches!(codec.as_str(), "FLAC" | "ALAC" | "PCM/WAV" | "PCM/AIFF" | "WavPack" | "APE");
            let q = if lossless {
                if sr.unwrap_or(0) > 48_000 || bits.unwrap_or(0) > 16 { 4 } else { 3 }
            } else if codec == "MP3" || br.is_some_and(|b| b < 96) {
                1
            } else {
                2
            };
            (if ch.unwrap_or(2) > 2 { 6 } else { 0 }, q)
        })
        .max()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub versions: Vec<Version>,
    /// Index of the version to download (first eligible), if any.
    pub best: Option<usize>,
    pub reason: String,
    pub analysed: usize,
}

fn analyse(app: &AppHandle, t: &Tools, query: &str, mode: Mode, s: &Settings) -> Result<Analysis, String> {
    let cands = if is_url(query) {
        vec![Candidate {
            url: query.into(),
            title: String::new(),
            uploader: String::new(),
            duration: 0.0,
            source: classify::source_name(query),
            idx: 0,
            rel: 1.0,
        }]
    } else {
        let _ = app.emit("downloads://analysis", "Recherche des versions…");
        find_candidates(t, query, mode, s)
    };
    if cands.is_empty() {
        return Err("Aucun résultat exploitable.".into());
    }
    let _ = app.emit("downloads://analysis", format!("Analyse des flux réels de {} version(s)…", cands.len()));
    let infos = parallel(&cands, 3, |c| ytdlp_json(t, &["--skip-download", "--dump-single-json"], &c.url, 120));
    let mut first_err = None;
    let mut vers: Vec<Version> = Vec::new();
    for (c, r) in cands.iter().zip(infos) {
        match r {
            Ok(info) => vers.extend(classify::new_version(&info, Some(c))),
            Err(e) => {
                first_err.get_or_insert(e);
            }
        }
    }
    if vers.is_empty() {
        return Err(first_err.unwrap_or_else(|| "Aucune version analysable (source indisponible ou protégée).".into()));
    }
    let analysed = vers.len();
    if let Ok(c) = open_db(app) {
        for v in vers.iter_mut() {
            v.in_library = library_quality(&c, &v.meta.artist, &v.meta.title);
        }
    }
    let versions = classify::rank(vers, mode, &s.prefs);
    let best = versions.iter().position(|v| v.eligible);
    let reason = match best {
        Some(i) => classify::reason(&versions[i], analysed, mode),
        None => format!(
            "Aucune version n'atteint votre seuil minimal ({}) ou n'est admise dans ce mode : rien ne sera téléchargé.",
            classify::floor_label(s.prefs.floor)
        ),
    };
    Ok(Analysis { versions, best, reason, analysed })
}

#[tauri::command]
pub async fn downloads_search(query: String, mode: Mode, app: AppHandle) -> CmdResult<Analysis> {
    let query = query.trim().to_string();
    if query.is_empty() {
        return Err("Saisissez un titre, un artiste ou un lien.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let t = tools::locate(&bin_dir(&app));
        if t.ytdlp.is_none() {
            return Err("yt-dlp n'est pas installé : Réglages → Téléchargements → Installer les outils.".to_string());
        }
        let s = settings(&open_db(&app)?, &app);
        analyse(&app, &t, &query, mode, &s)
    })
    .await
    .map_err(err)?
}

// ---------------------------------------------------------------- queue

fn persist(c: &Connection, j: &Job) {
    let version = j.version.as_ref().and_then(|v| serde_json::to_string(v).ok());
    let _ = c.execute(
        "UPDATE downloads SET status=?2, priority=?3, title=?4, artist=?5, source=?6, format=?7, path=?8, error=?9, note=?10,
         size=?11, finished_at=?12, version=?13 WHERE id=?1",
        params![
            j.id,
            serde_json::to_value(j.status).ok().and_then(|v| v.as_str().map(str::to_string)),
            j.priority,
            j.title,
            j.artist,
            j.source,
            j.format,
            j.path,
            j.error,
            j.note,
            j.size,
            j.finished_at,
            version
        ],
    );
}

fn new_job(c: &Connection, input: &str, mode: Mode, version: Option<Version>, priority: i64) -> Result<Job, String> {
    let now = db::now();
    let mode_s = serde_json::to_value(mode).map_err(err)?.as_str().unwrap_or("immersion").to_string();
    c.execute(
        "INSERT INTO downloads(input, mode, status, priority, created_at) VALUES (?1, ?2, 'queued', ?3, ?4)",
        params![input, mode_s, priority, now],
    )
    .map_err(err)?;
    let mut j = Job {
        id: c.last_insert_rowid(),
        input: input.into(),
        mode,
        status: Status::Queued,
        priority,
        title: version.as_ref().map(|v| v.meta.title.clone()),
        artist: version.as_ref().map(|v| v.meta.artist.clone()),
        source: version.as_ref().map(|v| v.source.clone()),
        format: version.as_ref().and_then(|v| v.chosen()).map(|f| f.label.clone()),
        path: None,
        error: None,
        note: None,
        progress: 0.0,
        speed: 0.0,
        eta: 0.0,
        size: 0.0,
        created_at: now,
        finished_at: None,
        version,
        handle: Default::default(),
        stop: None,
        running: false,
    };
    persist(c, &j);
    j.handle = Default::default();
    Ok(j)
}

/// Loads history and puts interrupted jobs back in the queue (resume after a crash or a restart).
pub fn load(c: &Connection) -> JobQueue {
    let mut jobs = Vec::new();
    if let Ok(mut st) = c.prepare(
        "SELECT id, input, mode, status, priority, title, artist, source, format, path, error, note, size, created_at, finished_at, version
         FROM downloads ORDER BY id DESC LIMIT 300",
    ) {
        let rows = st.query_map([], |r| {
            let status: String = r.get(3)?;
            let mode: String = r.get(2)?;
            let version: Option<String> = r.get(15)?;
            Ok(Job {
                id: r.get(0)?,
                input: r.get(1)?,
                mode: serde_json::from_value(Value::String(mode)).unwrap_or(Mode::Immersion),
                status: serde_json::from_value(Value::String(status)).unwrap_or(Status::Failed),
                priority: r.get(4)?,
                title: r.get(5)?,
                artist: r.get(6)?,
                source: r.get(7)?,
                format: r.get(8)?,
                path: r.get(9)?,
                error: r.get(10)?,
                note: r.get(11)?,
                progress: 0.0,
                speed: 0.0,
                eta: 0.0,
                size: r.get::<_, Option<f64>>(12)?.unwrap_or(0.0),
                created_at: r.get(13)?,
                finished_at: r.get(14)?,
                version: version.and_then(|v| serde_json::from_str(&v).ok()),
                handle: Default::default(),
                stop: None,
                running: false,
            })
        });
        if let Ok(rows) = rows {
            jobs.extend(rows.flatten());
        }
    }
    for j in jobs.iter_mut().filter(|j| j.status.active()) {
        j.status = Status::Queued;
        persist(c, j);
    }
    jobs.reverse();
    JobQueue { jobs, dirty: true }
}

fn snapshot(m: &JobQueue) -> Vec<Job> {
    m.jobs.iter().rev().take(200).cloned().collect()
}

/// Background loop: starts queued jobs up to the parallel limit and pushes the list to the UI.
pub fn start_scheduler(app: AppHandle) {
    std::thread::Builder::new()
        .name("downloads".into())
        .spawn(move || {
            let mut parallel = 2;
            let mut tick = 0u32;
            loop {
                std::thread::sleep(Duration::from_millis(300));
                let dl = app.state::<Downloads>();
                // The parallel limit is a setting: re-read it every ~3 s, not on every tick.
                if tick.is_multiple_of(10) {
                    parallel = open_db(&app).map(|c| settings(&c, &app).parallel).unwrap_or(parallel);
                }
                tick = tick.wrapping_add(1);
                if tick.is_multiple_of(100) {
                    maybe_auto_update(&app);
                }
                let updating = dl.updating.load(Ordering::SeqCst);
                let (to_start, jobs) = {
                    let mut m = dl.mgr.lock().unwrap();
                    // While yt-dlp updates itself, nothing new starts (its exe is being swapped).
                    let running = if updating { usize::MAX } else { m.jobs.iter().filter(|j| j.status.active()).count() };
                    let mut queued: Vec<(i64, i64)> =
                        m.jobs.iter().filter(|j| j.status == Status::Queued && !j.running).map(|j| (j.priority, j.id)).collect();
                    queued.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
                    let start: Vec<i64> = queued.iter().take(parallel.saturating_sub(running)).map(|q| q.1).collect();
                    for id in &start {
                        if let Some(j) = m.jobs.iter_mut().find(|j| j.id == *id) {
                            j.status = if j.version.is_some() { Status::Downloading } else { Status::Analyzing };
                            j.error = None;
                            j.stop = None;
                            j.running = true;
                            m.dirty = true;
                        }
                    }
                    let jobs = std::mem::take(&mut m.dirty).then(|| snapshot(&m));
                    (start, jobs)
                };
                if let Some(jobs) = jobs {
                    let _ = app.emit("downloads://jobs", jobs);
                }
                for id in to_start {
                    let app = app.clone();
                    let _ = std::thread::Builder::new().name(format!("download-{id}")).spawn(move || run_job(&app, id));
                }
            }
        })
        .expect("spawn download scheduler");
}

/// Daily background refresh of Myvibes' own yt-dlp, only while no download is running.
fn maybe_auto_update(app: &AppHandle) {
    let dl = app.state::<Downloads>();
    if dl.updating.load(Ordering::SeqCst) || dl.installing.load(Ordering::SeqCst) {
        return;
    }
    if dl.mgr.lock().unwrap().jobs.iter().any(|j| j.running) {
        return;
    }
    let Ok(c) = open_db(app) else { return };
    let last = db::get_setting(&c, YTDLP_CHECKED_AT).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    if db::now() - last < YTDLP_CHECK_EVERY {
        return;
    }
    // Recorded first: a failed or skipped check waits for tomorrow instead of retrying every 30 s.
    let _ = db::set_setting(&c, YTDLP_CHECKED_AT, &db::now().to_string());
    let app = app.clone();
    std::thread::spawn(move || {
        let bin = bin_dir(&app);
        // A system copy (winget, pip...) is updated by its own package manager, not by Myvibes.
        if !tools::locate(&bin).ytdlp.is_some_and(|p| p.starts_with(&bin)) {
            return;
        }
        match update_ytdlp_now(&app) {
            Ok((msg, true)) => {
                log::info!("{msg}");
                let _ = app.emit("downloads://tools-changed", Some(msg));
            }
            Ok(_) => {}
            Err(e) => log::warn!("yt-dlp auto-update: {e}"),
        }
    });
}

/// Runs `yt-dlp -U` (one at a time). Returns a French summary and whether the version changed.
fn update_ytdlp_now(app: &AppHandle) -> Result<(String, bool), String> {
    let dl = app.state::<Downloads>();
    if dl.updating.swap(true, Ordering::SeqCst) {
        return Err("Mise à jour de yt-dlp déjà en cours.".into());
    }
    let _ = app.emit("downloads://tools-changed", None::<String>);
    let bin = bin_dir(app);
    let before = tools::locate(&bin);
    let res = before.ytdlp.as_ref().ok_or_else(|| "yt-dlp introuvable".to_string()).and_then(|p| tools::update_ytdlp(p));
    dl.updating.store(false, Ordering::SeqCst);
    let res = res.map(|_| {
        if let Ok(c) = open_db(app) {
            let _ = db::set_setting(&c, YTDLP_CHECKED_AT, &db::now().to_string());
        }
        let old = before.ytdlp_version.unwrap_or_else(|| "?".into());
        match tools::locate(&bin).ytdlp_version {
            Some(new) if new != old => (format!("yt-dlp mis à jour : {old} → {new}"), true),
            v => (format!("yt-dlp est déjà à jour ({}).", v.unwrap_or(old)), false),
        }
    });
    let _ = app.emit("downloads://tools-changed", None::<String>);
    res
}

fn with_job<R>(app: &AppHandle, id: i64, f: impl FnOnce(&mut Job) -> R) -> Option<R> {
    let dl = app.state::<Downloads>();
    let mut m = dl.mgr.lock().unwrap();
    m.dirty = true;
    m.jobs.iter_mut().find(|j| j.id == id).map(f)
}

fn finish(app: &AppHandle, id: i64, status: Status, error: Option<String>) {
    let job = with_job(app, id, |j| {
        // A cancel that arrived meanwhile wins, unless the file really was filed.
        if j.status == Status::Canceled && status != Status::Done {
            return j.clone();
        }
        j.status = status;
        j.error = error;
        j.speed = 0.0;
        j.eta = 0.0;
        if status.finished() {
            j.finished_at = Some(db::now());
        }
        j.clone()
    });
    if let (Some(j), Ok(c)) = (job, open_db(app)) {
        persist(&c, &j);
    }
}

fn stage_dir(app: &AppHandle, id: i64) -> PathBuf {
    app.state::<AppState>().data_dir.join("tmp").join(format!("job_{id}"))
}

fn run_job(app: &AppHandle, id: i64) {
    if let Err((status, msg)) = pipeline(app, id) {
        if status == Status::Canceled || status.finished() {
            let _ = std::fs::remove_dir_all(stage_dir(app, id));
        }
        finish(app, id, status, msg);
    }
    with_job(app, id, |j| {
        j.running = false;
        j.stop = None;
    });
}

type Stop = (Status, Option<String>);

fn fail(msg: impl Into<String>) -> Stop {
    (Status::Failed, Some(msg.into()))
}

fn pipeline(app: &AppHandle, id: i64) -> Result<(), Stop> {
    let t = tools::locate(&bin_dir(app));
    if !t.ready() {
        return Err(fail("Outils manquants : installez yt-dlp et FFmpeg (Réglages → Téléchargements)."));
    }
    let c = open_db(app).map_err(fail)?;
    let s = settings(&c, app);
    if !s.accepted {
        return Err(fail("Acceptez l'avertissement d'usage personnel avant de télécharger (Téléchargements)."));
    }
    let Some((input, mode, preset)) = with_job(app, id, |j| (j.input.clone(), j.mode, j.version.clone())) else {
        return Ok(());
    };

    // 1-4. Analysis and selection (skipped when the user already chose a version).
    let version = match preset {
        Some(v) => v,
        None => {
            let a = analyse(app, &t, &input, mode, &s).map_err(fail)?;
            let Some(best) = a.best else {
                return Err((Status::Skipped, Some(a.reason)));
            };
            let v = a.versions[best].clone();
            if let (Some((ls, lq)), Some(f)) = (v.in_library, v.chosen())
                && ls >= f.spatial
                && lq >= f.quality
            {
                return Err((Status::Skipped, Some("Déjà dans la bibliothèque dans un format équivalent ou meilleur.".into())));
            }
            v
        }
    };
    let fmt = version.chosen().cloned().ok_or_else(|| fail("Aucun flux audio dans cette version."))?;
    if fmt.quality < s.prefs.floor {
        return Err((
            Status::Skipped,
            Some(format!("Qualité sous votre seuil minimal ({}).", classify::floor_label(s.prefs.floor))),
        ));
    }
    if !is_url(&version.url) || !fmt.format_id.chars().all(|c| c.is_ascii_alphanumeric() || "-_+./".contains(c)) {
        return Err(fail("Version invalide."));
    }
    let handle = with_job(app, id, |j| {
        // Paused or canceled while the analysis was running.
        if let Some(stop) = j.stop.take() {
            return Err(stop);
        }
        j.status = Status::Downloading;
        j.title = Some(version.meta.title.clone());
        j.artist = Some(version.meta.artist.clone());
        j.source = Some(version.source.clone());
        j.format = Some(fmt.label.clone());
        j.version = Some(version.clone());
        Ok(j.handle.clone())
    })
    .ok_or((Status::Canceled, None))?
    .map_err(|stop| (stop, None))?;
    if let Some(j) = with_job(app, id, |j| j.clone()) {
        persist(&c, &j);
    }

    // 5. Download: stream kept as is (no re-encoding), cover + tags embedded.
    let stage = stage_dir(app, id);
    std::fs::create_dir_all(&stage).map_err(|e| fail(format!("Dossier temporaire inaccessible : {e}")))?;
    let ffdir = t.ffmpeg.as_ref().and_then(|p| p.parent()).map(|p| p.display().to_string()).unwrap_or_default();
    let mut args = base_args(&t);
    args.extend(
        [
            "--quiet", "--no-mtime", "--retries", "5", "--fragment-retries", "5", "--socket-timeout", "20", "--progress", "--newline",
            "--progress-template",
            "download:@PRG|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s",
            "--progress-template", "postprocess:@PP|%(progress.postprocessor)s", "--ffmpeg-location", &ffdir, "-x", "--audio-format", "best",
            "--embed-thumbnail", "--convert-thumbnails", "jpg", "--embed-metadata", "--windows-filenames", "-f", &fmt.format_id,
        ]
        .map(String::from),
    );
    args.extend(["-P".into(), stage.display().to_string(), "-o".into(), "%(id)s.%(ext)s".into(), version.url.clone()]);
    let ytdlp = t.ytdlp.clone().expect("checked by ready()");
    let out = tools::run_streaming(&ytdlp, &args, &handle, |line| {
        if let Some(rest) = line.strip_prefix("@PRG|") {
            let p: Vec<f64> = rest.split('|').map(|x| x.parse().unwrap_or(0.0)).collect();
            if p.len() >= 5 {
                let total = if p[1] > 0.0 { p[1] } else { p[2] };
                with_job(app, id, |j| {
                    j.progress = if total > 0.0 { (p[0] / total * 100.0).min(100.0) } else { 0.0 };
                    j.size = total;
                    j.speed = p[3];
                    j.eta = p[4];
                });
            }
        } else if line.starts_with("@PP|") {
            with_job(app, id, |j| j.progress = 100.0);
        }
    })
    .map_err(|e| fail(e.to_string()))?;

    if let Some(stop) = with_job(app, id, |j| j.stop.take()).flatten() {
        // Paused: the stage keeps yt-dlp's .part file, resume continues from it.
        return Err((stop, None));
    }
    let media = std::fs::read_dir(&stage)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            !["jpg", "jpeg", "png", "webp", "part", "ytdl", "temp", "json"].contains(&ext.as_str())
        })
        .max_by_key(|p| p.metadata().map(|m| m.len()).unwrap_or(0));
    let Some(media) = media.filter(|_| out.code == 0) else {
        log::warn!("download {id} failed ({}): {}", out.code, out.err);
        return Err((Status::Failed, Some(classify::friendly_error(&out.err))));
    };

    // 6. Verification: ffprobe is the source of truth, a corrupt file never enters the library.
    with_job(app, id, |j| j.status = Status::Verifying);
    let ffprobe = t.ffprobe.clone().expect("ready");
    let probe = tools::probe(&ffprobe, &media).ok_or_else(|| (Status::Failed, Some("Fichier illisible par FFprobe.".into())))?;
    let mut notes: Vec<String> = Vec::new();
    match tools::check_integrity(t.ffmpeg.as_ref().expect("ready"), &media, probe.duration) {
        Integrity::Ok => {}
        Integrity::ContainerOnly => notes.push("flux non décodable par FFmpeg : seul le conteneur a été vérifié".into()),
        Integrity::Unverified => {
            notes.push("vérification complète interrompue (délai dépassé) : fichier lisible mais non entièrement contrôlé".into())
        }
        Integrity::Corrupt(e) => return Err(fail(format!("Intégrité : fichier corrompu ({e})."))),
    }
    let tf = classify::true_format(&probe);
    if tf.quality < s.prefs.floor {
        return Err(fail(format!("Qualité réelle ({}) sous votre seuil minimal : fichier refusé.", tf.label)));
    }
    if version.duration > 0.0
        && probe.duration > 0.0
        && (version.duration - probe.duration).abs() > (version.duration * 0.03).max(3.0)
    {
        notes.push(format!("durée inattendue : {:.0} s annoncées, {:.0} s obtenues", version.duration, probe.duration));
    }
    if version.claims.iter().any(|c| c == "Dolby Atmos") && !tf.atmos {
        notes.push("la mention « Dolby Atmos » du titre n'est PAS confirmée : ce fichier n'est pas de l'Atmos".into());
    }

    // Canceled during verification: nothing is filed.
    if with_job(app, id, |j| j.stop == Some(Status::Canceled) || j.status == Status::Canceled) == Some(true) {
        return Err((Status::Canceled, None));
    }

    // 7. Filing: "Artist - Title.ext" straight in the chosen folder, then indexed in the library.
    let tag = tf.label.split(" · ").next().unwrap_or("").to_string();
    let final_path = file_into(&s.dest, &media, &version.meta, &tag).map_err(|e| fail(format!("Rangement impossible : {e}")))?;
    let _ = std::fs::remove_dir_all(&stage);
    let folder = crate::library::register_folder(&c, &s.dest).ok();
    let covers = app.state::<AppState>().data_dir.join("covers");
    let mut report = scan::ScanReport::default();
    if let Err(e) = scan::index_file(&c, &covers, &final_path, folder, &mut report) {
        notes.push(format!("ajout à la bibliothèque : {e}"));
    }
    let _ = app.emit("library://changed", ());
    // The new file is measured and completed like any other, each only if switched on.
    crate::loudness::start(app.clone());
    crate::enrich::start(app.clone());

    with_job(app, id, |j| {
        j.format = Some(tf.label.clone());
        j.path = Some(final_path.display().to_string());
        j.note = (!notes.is_empty()).then(|| notes.join(" ; "));
        j.size = probe.size;
        j.progress = 100.0;
    });
    finish(app, id, Status::Done, None);
    let _ = app.emit("downloads://done", (id, version.meta.artist, version.meta.title, tf.label));
    Ok(())
}

/// Moves the verified file to `<dest>/<Artist> - <Title>.ext` without overwriting anything. No
/// sub-folder: a download lands where the user chose, the library reads artist and album from its tags.
fn file_into(dest: &Path, src: &Path, meta: &classify::Meta, tag: &str) -> std::io::Result<PathBuf> {
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("audio");
    let artist = meta.artist.split([' ']).collect::<Vec<_>>().join(" ");
    // ASCII lowercase keeps byte offsets identical, so slicing `artist` below stays valid.
    let lower = artist.to_ascii_lowercase();
    let cut = [" feat. ", " feat ", " ft. ", " ft ", " featuring "].iter().filter_map(|k| lower.find(k)).min();
    let artist = cut.map_or(artist.as_str(), |i| &artist[..i]).trim();
    let dir = dest;
    std::fs::create_dir_all(dir)?;
    // `safe_name` never returns an empty name: the missing artist is seen before it.
    let prefix = if artist.is_empty() { String::new() } else { format!("{} - ", classify::safe_name(artist, 60)) };
    let tag = classify::safe_name(tag, 30);
    let mut max = 100;
    let mut base = format!("{prefix}{}", classify::safe_name(&meta.title, max));
    while dir.join(format!("{base} [{tag}] (99).{ext}")).display().to_string().len() > 240 && max > 20 {
        max = (max - 30).max(20);
        base = format!("{prefix}{}", classify::safe_name(&meta.title, max));
    }
    let names = std::iter::once(format!("{base}.{ext}"))
        .chain(std::iter::once(format!("{base} [{tag}].{ext}")))
        .chain((2..100).map(|i| format!("{base} [{tag}] ({i}).{ext}")));
    for name in names {
        let target = dir.join(name);
        if place_new(src, &target)? {
            return Ok(target);
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "trop de fichiers du même nom"))
}

/// Moves `src` to `target` only if `target` does not exist, atomically: two parallel jobs
/// can never overwrite each other. Returns false if the name is taken.
pub(crate) fn place_new(src: &Path, target: &Path) -> std::io::Result<bool> {
    use std::io::ErrorKind::AlreadyExists;
    match std::fs::hard_link(src, target) {
        Ok(()) => {
            std::fs::remove_file(src)?;
            Ok(true)
        }
        Err(e) if e.kind() == AlreadyExists => Ok(false),
        // Other volume (or no hard links): exclusive create, copy, and never leave a partial file.
        Err(_) => {
            let mut out = match std::fs::OpenOptions::new().write(true).create_new(true).open(target) {
                Ok(f) => f,
                Err(e) if e.kind() == AlreadyExists => return Ok(false),
                Err(e) => return Err(e),
            };
            let copied = std::fs::File::open(src).and_then(|mut i| std::io::copy(&mut i, &mut out)).and_then(|_| out.sync_all());
            if let Err(e) = copied {
                drop(out);
                let _ = std::fs::remove_file(target);
                return Err(e);
            }
            std::fs::remove_file(src)?;
            Ok(true)
        }
    }
}

// ---------------------------------------------------------------- commands

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsStatus {
    ready: bool,
    ytdlp: Option<String>,
    ffmpeg: bool,
    ffprobe: bool,
    deno: bool,
    own_copy: bool,
    installing: bool,
    updating: bool,
    /// Last successful or attempted yt-dlp update check (Unix seconds).
    checked_at: Option<i64>,
}

#[tauri::command]
pub async fn downloads_tools(app: AppHandle) -> CmdResult<ToolsStatus> {
    tauri::async_runtime::spawn_blocking(move || {
        let bin = bin_dir(&app);
        let t = tools::locate(&bin);
        ToolsStatus {
            ready: t.ready(),
            own_copy: t.ytdlp.as_ref().is_some_and(|p| p.starts_with(&bin)),
            ytdlp: t.ytdlp_version.clone().or_else(|| t.ytdlp.as_ref().map(|_| "?".into())),
            ffmpeg: t.ffmpeg.is_some(),
            ffprobe: t.ffprobe.is_some(),
            deno: t.deno,
            installing: app.state::<Downloads>().installing.load(Ordering::SeqCst),
            updating: app.state::<Downloads>().updating.load(Ordering::SeqCst),
            checked_at: open_db(&app).ok().and_then(|c| db::get_setting(&c, YTDLP_CHECKED_AT)).and_then(|v| v.parse().ok()),
        }
    })
    .await
    .map_err(err)
}

#[tauri::command]
pub async fn downloads_install_tools(app: AppHandle) -> CmdResult<()> {
    let dl = app.state::<Downloads>();
    if dl.installing.swap(true, Ordering::SeqCst) {
        return Err("Installation déjà en cours.".into());
    }
    let res = tauri::async_runtime::spawn_blocking({
        let app = app.clone();
        move || {
            let last = Mutex::new(std::time::Instant::now());
            tools::install(&bin_dir(&app), &|what, done, total| {
                let mut l = last.lock().unwrap();
                if l.elapsed() > Duration::from_millis(200) || done == total {
                    *l = std::time::Instant::now();
                    let _ = app.emit("downloads://tools-progress", (what, done, total));
                }
            })
        }
    })
    .await
    .map_err(err)?;
    app.state::<Downloads>().installing.store(false, Ordering::SeqCst);
    res
}

#[tauri::command]
pub async fn downloads_update_ytdlp(app: AppHandle) -> CmdResult<String> {
    tauri::async_runtime::spawn_blocking(move || update_ytdlp_now(&app).map(|(msg, _)| msg)).await.map_err(err)?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnqueueReq {
    input: String,
    mode: Mode,
    version: Option<Version>,
    #[serde(default)]
    priority: i64,
    /// For a URL that points to a playlist: queue every entry.
    #[serde(default)]
    whole_playlist: bool,
}

#[tauri::command]
pub async fn downloads_enqueue(req: EnqueueReq, app: AppHandle) -> CmdResult<Vec<i64>> {
    let input = req.input.trim().to_string();
    if input.is_empty() {
        return Err("Entrée vide.".into());
    }
    let inputs: Vec<String> = if req.whole_playlist && is_url(&input) && req.version.is_none() {
        let a = app.clone();
        let i2 = input.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let t = tools::locate(&bin_dir(&a));
            let mut args = base_args(&t);
            args.retain(|x| x != "--no-playlist");
            let exe = t.ytdlp.ok_or("yt-dlp introuvable")?;
            args.extend(["--yes-playlist".into(), "--flat-playlist".into(), "--dump-single-json".into(), i2]);
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let o = tools::run(&exe, &refs, Duration::from_secs(120), None).map_err(err)?;
            let j: Value = serde_json::from_str(&o.out).map_err(|_| classify::friendly_error(&o.err))?;
            let urls: Vec<String> = j
                .get("entries")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|e| e.get("url").or_else(|| e.get("webpage_url")).and_then(Value::as_str).map(str::to_string))
                .collect();
            if urls.is_empty() { Err("Playlist vide ou illisible.".to_string()) } else { Ok(urls) }
        })
        .await
        .map_err(err)??
    } else {
        vec![input]
    };
    let c = open_db(&app)?;
    let dl = app.state::<Downloads>();
    let mut ids = Vec::new();
    for (i, inp) in inputs.iter().enumerate() {
        let version = if i == 0 { req.version.clone() } else { None };
        let job = new_job(&c, inp, req.mode, version, req.priority)?;
        ids.push(job.id);
        let mut m = dl.mgr.lock().unwrap();
        m.jobs.push(job);
        m.dirty = true;
    }
    Ok(ids)
}

#[tauri::command]
pub async fn downloads_list(dl: State<'_, Downloads>) -> CmdResult<Vec<Job>> {
    let m = dl.mgr.lock().map_err(|e| e.to_string())?;
    Ok(snapshot(&m))
}

/// action: "pause" | "resume" | "cancel" | "retry" | "remove" | "up" | "down"
#[tauri::command]
pub async fn downloads_action(id: i64, action: String, app: AppHandle) -> CmdResult<()> {
    let dl = app.state::<Downloads>();
    let mut removed = false;
    let job = {
        let mut m = dl.mgr.lock().map_err(err)?;
        m.dirty = true;
        let pos = m.jobs.iter().position(|j| j.id == id).ok_or("Tâche introuvable")?;
        let j = &mut m.jobs[pos];
        match action.as_str() {
            "pause" if j.status.active() || j.status == Status::Queued => {
                if j.status.active() {
                    j.stop = Some(Status::Paused);
                    tools::kill(&j.handle);
                }
                j.status = Status::Paused;
            }
            "resume" if j.status == Status::Paused => {
                // If the old worker is still finishing its analysis it simply carries on.
                j.stop = None;
                j.status = Status::Queued;
            }
            "retry" if matches!(j.status, Status::Failed | Status::Canceled | Status::Skipped) => {
                j.stop = None;
                j.status = Status::Queued;
                j.error = None;
                j.finished_at = None;
                j.progress = 0.0;
            }
            "cancel" if !j.status.finished() => {
                if j.status.active() {
                    j.stop = Some(Status::Canceled);
                    tools::kill(&j.handle);
                } else {
                    let _ = std::fs::remove_dir_all(stage_dir(&app, id));
                }
                j.status = Status::Canceled;
                j.finished_at = Some(db::now());
            }
            "up" => j.priority += 1,
            "down" => j.priority -= 1,
            "remove" if j.status.finished() => {
                m.jobs.remove(pos);
                removed = true;
            }
            _ => return Err("Action impossible dans cet état.".into()),
        }
        if removed { None } else { Some(m.jobs[pos].clone()) }
    };
    let c = open_db(&app)?;
    match job {
        Some(j) => persist(&c, &j),
        None => {
            c.execute("DELETE FROM downloads WHERE id = ?1", [id]).map_err(err)?;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn downloads_clear_finished(app: AppHandle) -> CmdResult<()> {
    let dl = app.state::<Downloads>();
    dl.mgr.lock().map_err(err)?.jobs.retain(|j| !j.status.finished());
    dl.mgr.lock().map_err(err)?.dirty = true;
    open_db(&app)?.execute("DELETE FROM downloads WHERE status IN ('done','skipped','failed','canceled')", []).map_err(err)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_without_overwriting() {
        let root = std::env::temp_dir().join(format!("myvibes-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.flac");
        let meta = classify::Meta {
            artist: "Artiste feat. Invité".into(),
            title: "Titre [Remix] ?".into(),
            album: "Singles".into(),
            track_no: 0,
            year: String::new(),
        };
        let a = root.join("a.flac");
        std::fs::copy(&fixture, &a).unwrap();
        let d1 = file_into(&root.join("Musique"), &a, &meta, "FLAC").unwrap();
        let b = root.join("b.flac");
        std::fs::copy(&fixture, &b).unwrap();
        let d2 = file_into(&root.join("Musique"), &b, &meta, "FLAC").unwrap();
        assert!(d1.exists() && d2.exists() && d1 != d2, "collision must not overwrite");
        // Straight into the chosen folder, the artist in the file name: no sub-folder is created.
        assert_eq!(d1.parent().unwrap(), root.join("Musique"));
        assert_eq!(std::fs::read_dir(root.join("Musique")).unwrap().filter(|e| e.as_ref().unwrap().path().is_dir()).count(), 0);
        let name = |p: &Path| p.file_name().unwrap().to_string_lossy().to_string();
        assert!(name(&d1).starts_with("Artiste - Titre"), "{}", name(&d1));
        assert!(name(&d2).contains("[FLAC]"));
        // Non-ASCII artist names must not break the "feat." cut (byte offsets).
        let c = root.join("c.flac");
        std::fs::copy(&fixture, &c).unwrap();
        let m3 = classify::Meta { artist: "İbrahim KẞK feat. X".into(), ..meta.clone() };
        let d3 = file_into(&root.join("Musique"), &c, &m3, "FLAC").unwrap();
        assert!(name(&d3).starts_with("İbrahim KẞK - Titre"), "{}", name(&d3));
        // No artist: the title alone, without a stray separator.
        let d = root.join("d.flac");
        std::fs::copy(&fixture, &d).unwrap();
        let m4 = classify::Meta { artist: "  ".into(), title: "Sans artiste".into(), ..meta.clone() };
        assert_eq!(name(&file_into(&root.join("Musique"), &d, &m4, "FLAC").unwrap()), "Sans artiste.flac");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn destination_reuses_parent_library_folder_only() {
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        c.execute("INSERT INTO folders(id, path, added_at) VALUES (1, 'C:\\Music', 0)", []).unwrap();
        let reg = |p: &str| crate::library::register_folder(&c, Path::new(p)).unwrap();
        assert_eq!(reg("C:\\Music"), 1);
        assert_eq!(reg("C:\\music\\Downloads"), 1);
        let other = reg("C:\\Music2");
        assert_ne!(other, 1, "a sibling folder with a common prefix is a different folder");
        // A parent folder absorbs the ones inside it, with their tracks.
        c.execute(
            "INSERT INTO tracks(path, folder_id, size, mtime, title, artist, album, added_at) VALUES ('C:\\Music2\\a.flac', ?1, 1, 1, 'a', '', '', 0)",
            [other],
        )
        .unwrap();
        let parent = reg("C:\\");
        let folders: i64 = c.query_row("SELECT count(*) FROM folders", [], |r| r.get(0)).unwrap();
        let moved: i64 = c.query_row("SELECT folder_id FROM tracks", [], |r| r.get(0)).unwrap();
        assert_eq!((folders, moved), (1, parent));
    }

    #[test]
    fn library_quality_matches_artist_and_title() {
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        c.execute(
            "INSERT INTO tracks(path, size, mtime, title, artist, album, duration, codec, sample_rate, bit_depth, channels, search, added_at)
             VALUES ('x', 1, 1, 'Get Lucky', 'Daft Punk', 'RAM', 248, 'FLAC', 44100, 16, 2, 'get lucky daft punk ram', 0)",
            [],
        )
        .unwrap();
        assert_eq!(library_quality(&c, "Daft Punk", "Get Lucky"), Some((0, 3)));
        assert_eq!(library_quality(&c, "Daft Punk", "One More Time"), None);
    }
}
