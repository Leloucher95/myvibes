//! Local bridge for MyVibes Studio, a separate application: it lists the library's tracks, opens
//! the real immersive mode for one of them and drives its playback, nothing more (protocol:
//! `docs/PONT_STUDIO.md`). Studio films the window and makes the video; MyVibes stays the owner
//! of its player, its database and its themes.
//!
//! Security: a named pipe with a random name, an ACL that admits this Windows user alone, remote
//! clients refused. Its name and a secret are written in this user's temp folder
//! (`myvibes-bridge.json`, removed on exit); each side proves it knows the secret over fresh
//! nonces, so a pipe created by someone else, or a replayed exchange, is refused.

use crate::audio::queue::{QueueItem, Repeat};
use crate::audio::{Cmd, PlayerState, Status};
use crate::{AppState, CmdResult, db, library};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, oneshot};

/// Version of the protocol spoken here. A client speaking another one is told so and refused.
pub const PROTOCOL: u32 = 1;
const MAX_LINE: u64 = 1 << 20;
const MAX_TRACKS: usize = 200;
/// The interface opens the immersive mode, waits for fonts, cover and lyrics (1.5 s), then answers.
const UI_TIMEOUT: Duration = Duration::from_secs(25);

// ---------------------------------------------------------------- what the bridge exposes

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrackInfo {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub genre: Option<String>,
    pub year: Option<i64>,
    /// Absolute path of the cover image MyVibes extracted, if any.
    pub cover: Option<String>,
    pub missing: bool,
    /// The audio file: sent only when a session starts (Studio adds its sound to the video).
    #[serde(skip)]
    pub path: String,
}

impl From<library::Track> for TrackInfo {
    fn from(t: library::Track) -> Self {
        TrackInfo {
            id: t.id,
            title: t.title,
            artist: t.artist,
            album: t.album,
            duration: t.duration,
            genre: t.genre,
            year: t.year,
            cover: t.cover,
            missing: t.missing,
            path: t.path,
        }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ThemeInfo {
    pub id: String,
    pub name: String,
    pub universe: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Themes {
    /// The theme chosen by the user; None = the default one (`DEFAULT_THEME` in the interface).
    pub active: Option<String>,
    pub themes: Vec<ThemeInfo>,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct Window {
    /// Native handle of the main window (what Windows Graphics Capture films).
    pub hwnd: u64,
    pub width: u32,
    pub height: u32,
}

/// What the bridge needs from MyVibes. The application is `App`; the tests use a fake.
pub trait Host: Send + Sync + 'static {
    fn version(&self) -> String;
    /// Blocking (database): called from `spawn_blocking`.
    fn search(&self, query: &str, limit: usize) -> Result<Vec<TrackInfo>, String>;
    /// Blocking (database): called from `spawn_blocking`.
    fn track(&self, id: i64) -> Result<Option<TrackInfo>, String>;
    fn themes(&self) -> impl Future<Output = Result<Themes, String>> + Send;
    /// Blocking (file system): called from `spawn_blocking`.
    fn ffmpeg(&self) -> Option<String>;
    /// Loads the track alone, paused at 0:00, opens the immersive mode and waits until it is drawn.
    fn begin(&self, track: TrackInfo, theme: Option<String>) -> impl Future<Output = Result<Window, String>> + Send;
    fn play(&self);
    /// Leaves the immersive mode and puts back what played before. Must not wait.
    fn end(&self);
}

// ---------------------------------------------------------------- pure parts

/// `SHA-256(secret ":" label ":" nonce)` in hex. The label ("server" / "client") keeps one
/// side's proof from being sent back as the other's.
pub fn proof(secret: &str, label: &str, nonce: &str) -> String {
    hex(&Sha256::digest(format!("{secret}:{label}:{nonce}").as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn random_hex(len: usize) -> String {
    let mut b = vec![0u8; len];
    getrandom::fill(&mut b).expect("system random source");
    hex(&b)
}

/// Same length and same bytes, in a time that does not depend on where they differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn valid_nonce(n: &str) -> bool {
    (32..=128).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_hexdigit())
}

#[derive(Debug, PartialEq)]
pub struct Fail {
    pub code: &'static str,
    pub message: String,
}

fn fail(code: &'static str, message: impl Into<String>) -> Fail {
    Fail { code, message: message.into() }
}

#[derive(Deserialize)]
struct Request {
    id: u64,
    method: String,
    #[serde(default)]
    params: Value,
}

fn reply(id: u64, r: Result<Value, Fail>) -> Value {
    match r {
        Ok(v) => json!({ "id": id, "result": v }),
        Err(f) => json!({ "id": id, "error": { "code": f.code, "message": f.message } }),
    }
}

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

// ---------------------------------------------------------------- one bridge, its clients

pub struct Shared<H> {
    host: H,
    secret: String,
    /// The client that owns the session in progress (one at a time).
    session: Mutex<Option<u64>>,
    /// Where engine states go while a session is open (read from the audio thread: never waits).
    events: Mutex<Option<mpsc::UnboundedSender<Value>>>,
}

impl<H: Host> Shared<H> {
    pub fn new(host: H, secret: String) -> Self {
        Shared { host, secret, session: Mutex::new(None), events: Mutex::new(None) }
    }

    /// Sends an event to the session's client, if there is one. Never waits.
    pub fn notify(&self, event: &str, data: Value) {
        if let Ok(g) = self.events.try_lock()
            && let Some(tx) = g.as_ref()
        {
            let _ = tx.send(json!({ "event": event, "data": data }));
        }
    }

    fn listening(&self) -> bool {
        self.events.try_lock().is_ok_and(|g| g.is_some())
    }

    /// Ends the session of `conn`, if it holds one: MyVibes gets its queue back.
    fn release(&self, conn: u64) {
        let mine = {
            let mut s = self.session.lock().unwrap();
            let mine = *s == Some(conn);
            if mine {
                *s = None;
            }
            mine
        };
        if mine {
            *self.events.lock().unwrap() = None;
            self.host.end();
        }
    }
}

struct Conn {
    id: u64,
    authed: bool,
    challenge: Option<String>,
}

fn str_param<'a>(p: &'a Value, k: &str) -> Result<&'a str, Fail> {
    p.get(k).and_then(Value::as_str).ok_or_else(|| fail("bad_request", format!("Paramètre « {k} » manquant.")))
}

fn id_param(p: &Value) -> Result<i64, Fail> {
    p.get("trackId").and_then(Value::as_i64).ok_or_else(|| fail("bad_request", "Paramètre « trackId » manquant."))
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, Fail> {
    tokio::task::spawn_blocking(f).await.map_err(|e| fail("internal", e.to_string()))?.map_err(|e| fail("internal", e))
}

async fn handle<H: Host>(
    req: &Request,
    c: &mut Conn,
    sh: &Arc<Shared<H>>,
    tx: &mpsc::UnboundedSender<Value>,
) -> Result<Value, Fail> {
    let p = &req.params;
    if !c.authed {
        return match req.method.as_str() {
            "hello" => {
                let protocol = p.get("protocol").and_then(Value::as_u64).unwrap_or(0);
                if protocol != PROTOCOL as u64 {
                    return Err(fail(
                        "protocol",
                        format!("Version du protocole non prise en charge : MyVibes parle la version {PROTOCOL}."),
                    ));
                }
                let nonce = str_param(p, "nonce")?;
                if !valid_nonce(nonce) {
                    return Err(fail("bad_request", "Nonce invalide."));
                }
                let challenge = random_hex(16);
                c.challenge = Some(challenge.clone());
                Ok(json!({
                    "protocol": PROTOCOL,
                    "app": "myvibes",
                    "version": sh.host.version(),
                    "proof": proof(&sh.secret, "server", nonce),
                    "challenge": challenge,
                }))
            }
            "auth" => {
                let given = str_param(p, "proof")?;
                match c.challenge.take() {
                    Some(ch) if same(given, &proof(&sh.secret, "client", &ch)) => {
                        c.authed = true;
                        Ok(json!({}))
                    }
                    _ => Err(fail("auth", "Preuve refusée : ce client ne connaît pas le secret du pont.")),
                }
            }
            _ => Err(fail("auth", "Authentification requise.")),
        };
    }
    let owner = || *sh.session.lock().unwrap() == Some(c.id);
    match req.method.as_str() {
        "status" => Ok(json!({ "version": sh.host.version(), "session": sh.session.lock().unwrap().is_some() })),
        "tracks.search" => {
            let query = p.get("query").and_then(Value::as_str).unwrap_or("").to_string();
            let limit = p.get("limit").and_then(Value::as_u64).map_or(50, |l| (l as usize).min(MAX_TRACKS));
            let s = sh.clone();
            let tracks = blocking(move || s.host.search(&query, limit)).await?;
            Ok(json!({ "tracks": tracks }))
        }
        "tracks.get" => {
            let (id, s) = (id_param(p)?, sh.clone());
            Ok(json!({ "track": blocking(move || s.host.track(id)).await? }))
        }
        "themes.list" => Ok(serde_json::to_value(sh.host.themes().await.map_err(|e| fail("internal", e))?).unwrap_or_default()),
        "tools" => {
            let s = sh.clone();
            Ok(json!({ "ffmpeg": blocking(move || Ok(s.host.ffmpeg())).await? }))
        }
        "session.begin" => {
            let id = id_param(p)?;
            let theme = p.get("theme").and_then(Value::as_str).map(str::to_string);
            {
                let mut s = sh.session.lock().unwrap();
                if s.is_some() {
                    return Err(fail("busy", "Une session d'enregistrement est déjà en cours."));
                }
                *s = Some(c.id);
            }
            *sh.events.lock().unwrap() = Some(tx.clone());
            let s = sh.clone();
            let found = blocking(move || {
                let t = s.host.track(id)?;
                Ok(t.map(|t| {
                    let readable = std::fs::File::open(&t.path).is_ok();
                    (t, readable)
                }))
            })
            .await;
            let track = match found {
                Ok(Some((t, true))) => t,
                Ok(Some((t, false))) => {
                    sh.release(c.id);
                    return Err(fail("not_found", format!("Fichier absent ou illisible : {}", t.path)));
                }
                Ok(None) => {
                    sh.release(c.id);
                    return Err(fail("not_found", "Ce morceau n'est pas dans la bibliothèque."));
                }
                Err(e) => {
                    sh.release(c.id);
                    return Err(e);
                }
            };
            match sh.host.begin(track.clone(), theme).await {
                Ok(window) => Ok(json!({ "track": track, "path": track.path, "window": window })),
                Err(e) => {
                    sh.release(c.id);
                    Err(fail("ui", e))
                }
            }
        }
        "session.play" if owner() => {
            sh.host.play();
            Ok(json!({}))
        }
        "session.end" if owner() => {
            sh.release(c.id);
            Ok(json!({}))
        }
        "session.play" | "session.end" => Err(fail("busy", "Aucune session ouverte par ce client.")),
        m => Err(fail("not_found", format!("Méthode inconnue : {m}"))),
    }
}

/// Serves one client until it leaves; a session it left open is ended.
pub async fn serve_client<H: Host, S: AsyncRead + AsyncWrite + Send + 'static>(io: S, id: u64, sh: Arc<Shared<H>>) {
    let (r, mut w) = tokio::io::split(io);
    let (tx, mut rx) = mpsc::unbounded_channel::<Value>();
    let writer = tokio::spawn(async move {
        while let Some(v) = rx.recv().await {
            let mut line = v.to_string();
            line.push('\n');
            if w.write_all(line.as_bytes()).await.is_err() || w.flush().await.is_err() {
                break;
            }
        }
    });
    let mut reader = BufReader::new(r);
    let mut c = Conn { id, authed: false, challenge: None };
    loop {
        let mut buf = Vec::new();
        match (&mut reader).take(MAX_LINE + 1).read_until(b'\n', &mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(_) if buf.len() as u64 > MAX_LINE => {
                let _ = tx.send(reply(0, Err(fail("bad_request", "Message trop long."))));
                break;
            }
            Ok(_) => {}
        }
        let req: Request = match serde_json::from_slice(&buf) {
            Ok(r) => r,
            Err(e) => {
                let _ = tx.send(reply(0, Err(fail("bad_request", format!("JSON invalide : {e}")))));
                continue;
            }
        };
        let r = handle(&req, &mut c, &sh, &tx).await;
        let close = matches!(&r, Err(f) if f.code == "auth" || f.code == "protocol");
        let _ = tx.send(reply(req.id, r));
        if close {
            break;
        }
    }
    sh.release(id);
    drop(tx);
    let _ = writer.await;
}

// ---------------------------------------------------------------- the named pipe

/// A security descriptor that grants everything to the current Windows user and nothing to anyone
/// else, freed on drop.
struct UserOnly(windows::Win32::Security::PSECURITY_DESCRIPTOR);

impl UserOnly {
    fn new() -> windows::core::Result<Self> {
        use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
        use windows::Win32::Security::Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
        };
        use windows::Win32::Security::{GetTokenInformation, PSECURITY_DESCRIPTOR, TOKEN_QUERY, TOKEN_USER, TokenUser};
        use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
        use windows::core::{HSTRING, PWSTR};
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
            let mut len = 0u32;
            let _ = GetTokenInformation(token, TokenUser, None, 0, &mut len);
            // u64 cells: TOKEN_USER holds pointers and needs their alignment.
            let mut buf = vec![0u64; (len as usize).div_ceil(8)];
            let got = GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr().cast()), len, &mut len);
            let _ = CloseHandle(token);
            got?;
            let user = &*(buf.as_ptr() as *const TOKEN_USER);
            let mut sid = PWSTR::null();
            ConvertSidToStringSidW(user.User.Sid, &mut sid)?;
            let sid_text = sid.to_string().unwrap_or_default();
            let _ = LocalFree(Some(HLOCAL(sid.0.cast())));
            // Protected DACL (P): nothing inherited; one entry: generic all to this user.
            let sddl = HSTRING::from(format!("D:P(A;;GA;;;{sid_text})"));
            let mut sd = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(&sddl, SDDL_REVISION_1, &mut sd, None)?;
            Ok(UserOnly(sd))
        }
    }
}

impl Drop for UserOnly {
    fn drop(&mut self) {
        use windows::Win32::Foundation::{HLOCAL, LocalFree};
        unsafe {
            let _ = LocalFree(Some(HLOCAL(self.0.0)));
        }
    }
}

/// One instance of the pipe; the first one also claims the name (a pipe that already exists under
/// it belongs to someone else: refused).
pub fn create_pipe(name: &str, first: bool) -> std::io::Result<tokio::net::windows::named_pipe::NamedPipeServer> {
    use tokio::net::windows::named_pipe::ServerOptions;
    use windows::Win32::Security::SECURITY_ATTRIBUTES;
    let sd = UserOnly::new().map_err(std::io::Error::other)?;
    let mut attrs = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd.0.0,
        bInheritHandle: false.into(),
    };
    let mut opts = ServerOptions::new();
    opts.first_pipe_instance(first).reject_remote_clients(true);
    // Safety: `attrs` and the descriptor it points to live until the call returns.
    unsafe { opts.create_with_security_attributes_raw(name, (&mut attrs as *mut SECURITY_ATTRIBUTES).cast()) }
}

/// Accepts clients one after another on `name`, each served in its own task.
pub async fn listen<H: Host>(name: String, sh: Arc<Shared<H>>, first: tokio::net::windows::named_pipe::NamedPipeServer) {
    let mut server = first;
    let mut next_id = 1u64;
    loop {
        if let Err(e) = server.connect().await {
            log::warn!("bridge: connection failed: {e}");
        } else {
            let id = next_id;
            next_id += 1;
            let sh2 = sh.clone();
            let connected = server;
            tokio::spawn(serve_client(connected, id, sh2));
        }
        server = match create_pipe(&name, false) {
            Ok(s) => s,
            Err(e) => {
                log::warn!("bridge: stopped, {e}");
                return;
            }
        };
    }
}

// ---------------------------------------------------------------- inside MyVibes

/// What played before the session, put back afterwards.
struct Saved {
    items: Vec<QueueItem>,
    index: Option<usize>,
    position: f64,
    repeat: Repeat,
}

#[derive(Clone, Copy)]
struct Last {
    index: Option<usize>,
    position: f64,
    repeat: Repeat,
}

pub struct App {
    app: AppHandle,
    saved: Mutex<Option<Saved>>,
}

static BRIDGE: OnceLock<Arc<Shared<App>>> = OnceLock::new();
/// The interface's answer to « open the immersive mode » (`bridge_ready`).
static READY: Mutex<Option<oneshot::Sender<Result<(), String>>>> = Mutex::new(None);
static LAST: Mutex<Option<Last>> = Mutex::new(None);
static DISCOVERY: OnceLock<(PathBuf, String)> = OnceLock::new();

fn discovery_file() -> PathBuf {
    std::env::temp_dir().join("myvibes-bridge.json")
}

impl App {
    fn engine(&self) -> crate::audio::Engine {
        self.app.state::<AppState>().engine.clone()
    }

    fn with_db<T>(&self, f: impl FnOnce(&rusqlite::Connection) -> T) -> Result<T, String> {
        let state = self.app.state::<AppState>();
        let db = state.db.lock().map_err(crate::err)?;
        Ok(f(&db))
    }

    fn snapshot(&self) -> Saved {
        #[derive(Deserialize)]
        struct Q {
            items: Vec<QueueItem>,
            index: Option<usize>,
        }
        let q: Option<Q> =
            self.with_db(|db| db::get_setting(db, "player.queue")).ok().flatten().and_then(|s| serde_json::from_str(&s).ok());
        let last = (*LAST.lock().unwrap()).unwrap_or(Last { index: None, position: 0.0, repeat: Repeat::Off });
        let (items, index) = q.map_or((Vec::new(), None), |q| (q.items, last.index.or(q.index)));
        Saved { items, index, position: last.position, repeat: last.repeat }
    }
}

impl Host for App {
    fn version(&self) -> String {
        self.app.package_info().version.to_string()
    }

    fn search(&self, query: &str, limit: usize) -> Result<Vec<TrackInfo>, String> {
        let filter = library::TrackFilter { query: Some(query.to_string()), ..Default::default() };
        Ok(self.with_db(|db| library::search_tracks(db, &filter))??.into_iter().take(limit).map(TrackInfo::from).collect())
    }

    fn track(&self, id: i64) -> Result<Option<TrackInfo>, String> {
        Ok(self.with_db(|db| library::track_by_id(db, id))?.map_err(crate::err)?.map(TrackInfo::from))
    }

    async fn themes(&self) -> Result<Themes, String> {
        let active = self.with_db(|db| db::get_setting(db, "theme.active"))?.filter(|s| !s.is_empty());
        let themes = crate::themes::themes_list(self.app.clone())
            .await?
            .into_iter()
            .map(|e| ThemeInfo { universe: e.theme.look.get("universe").cloned(), id: e.theme.id, name: e.theme.name })
            .collect();
        Ok(Themes { active, themes })
    }

    fn ffmpeg(&self) -> Option<String> {
        let bin = crate::downloads::bin_dir(&self.app);
        crate::downloads::tools::find(&bin, "ffmpeg.exe").map(|p| p.display().to_string())
    }

    async fn begin(&self, track: TrackInfo, theme: Option<String>) -> Result<Window, String> {
        let saved = self.snapshot();
        *self.saved.lock().unwrap() = Some(saved);
        let item = QueueItem {
            track_id: Some(track.id),
            path: track.path.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            duration: track.duration,
            cover: track.cover.clone(),
        };
        // Alone in the queue, no repeat: the end of the track is the end of the video.
        let engine = self.engine();
        engine.send(Cmd::Repeat { mode: Repeat::Off });
        engine.send(Cmd::SetQueue { items: vec![item.clone()], start: 0, play: false, position: 0.0 });
        // Studio is in front when the user clicks « Enregistrer »: MyVibes comes forward to be seen
        // (Studio allows it to take the foreground), and a minimised window has nothing to film.
        if let Some(w) = self.app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
        let (tx, rx) = oneshot::channel();
        *READY.lock().unwrap() = Some(tx);
        self.app.emit("bridge://session", json!({ "phase": "begin", "item": item, "theme": theme })).map_err(crate::err)?;
        match tokio::time::timeout(UI_TIMEOUT, rx).await {
            Ok(Ok(Ok(()))) => {}
            Ok(Ok(Err(msg))) => return Err(msg),
            _ => return Err("L'interface de MyVibes n'a pas ouvert le mode plein écran à temps.".into()),
        }
        let w = self.app.get_webview_window("main").ok_or("Fenêtre principale introuvable.")?;
        let size = w.inner_size().map_err(crate::err)?;
        let hwnd = w.hwnd().map_err(crate::err)?.0 as usize as u64;
        Ok(Window { hwnd, width: size.width, height: size.height })
    }

    fn play(&self) {
        self.engine().send(Cmd::Play);
    }

    fn end(&self) {
        READY.lock().unwrap().take();
        let _ = self.app.emit("bridge://session", json!({ "phase": "end" }));
        let engine = self.engine();
        match self.saved.lock().unwrap().take() {
            Some(s) if !s.items.is_empty() => {
                engine.send(Cmd::SetQueue { items: s.items, start: s.index.unwrap_or(0), play: false, position: s.position });
                engine.send(Cmd::Repeat { mode: s.repeat });
            }
            Some(s) => {
                engine.send(Cmd::Stop);
                engine.send(Cmd::Repeat { mode: s.repeat });
            }
            None => {}
        }
    }
}

/// Opens the pipe and announces it. A failure only disables the bridge: MyVibes plays on.
pub fn start(app: AppHandle) {
    let name = format!(r"\\.\pipe\myvibes-bridge-{}", random_hex(16));
    let secret = random_hex(32);
    let sh = Arc::new(Shared::new(App { app: app.clone(), saved: Mutex::new(None) }, secret.clone()));
    let _ = BRIDGE.set(sh.clone());
    tauri::async_runtime::spawn(async move {
        // Created inside the runtime: a pipe server registers with its reactor.
        let first = match create_pipe(&name, true) {
            Ok(p) => p,
            Err(e) => return log::warn!("bridge: not started, {e}"),
        };
        let info = json!({
            "protocol": PROTOCOL,
            "pipe": name,
            "secret": secret,
            "pid": std::process::id(),
            "version": app.package_info().version.to_string(),
            "exe": std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(),
        });
        let file = discovery_file();
        let tmp = file.with_extension("json.tmp");
        if let Err(e) = std::fs::write(&tmp, info.to_string()).and_then(|_| std::fs::rename(&tmp, &file)) {
            return log::warn!("bridge: not announced, {e}");
        }
        let _ = DISCOVERY.set((file, name.clone()));
        log::info!("bridge: listening");
        listen(name, sh, first).await;
    });
}

/// On exit: the announcement goes, unless another MyVibes has written its own since.
pub fn stop() {
    if let Some((file, name)) = DISCOVERY.get()
        && std::fs::read_to_string(file).is_ok_and(|t| t.contains(&name.replace('\\', "\\\\")))
    {
        let _ = std::fs::remove_file(file);
    }
}

/// Called by the engine's event sink for each state, on the audio thread: never waits.
pub fn observe(s: &PlayerState) {
    if let Ok(mut l) = LAST.try_lock() {
        *l = Some(Last { index: s.index, position: s.position, repeat: s.repeat });
    }
    let Some(b) = BRIDGE.get() else { return };
    if !b.listening() {
        return;
    }
    let status = match s.status {
        Status::Playing => "playing",
        Status::Paused => "paused",
        Status::Stopped => "stopped",
    };
    let track_id = s.current.as_ref().and_then(|c| c.track_id);
    b.notify(
        "state",
        json!({ "at": now(), "status": status, "position": s.position, "duration": s.duration, "trackId": track_id }),
    );
}

/// The interface's answer: the immersive mode is drawn (`error: None`) or could not be.
#[tauri::command]
pub async fn bridge_ready(error: Option<String>) -> CmdResult<()> {
    if let Some(tx) = READY.lock().unwrap().take() {
        let _ = tx.send(error.map_or(Ok(()), Err));
    }
    Ok(())
}

/// The immersive mode was left, or the window hidden, while a session was open.
#[tauri::command]
pub async fn bridge_left(reason: String) -> CmdResult<()> {
    if let Some(b) = BRIDGE.get() {
        b.notify("session", json!({ "open": false, "reason": reason }));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::net::windows::named_pipe::ClientOptions;

    #[derive(Default)]
    struct Fake {
        ended: AtomicUsize,
        played: AtomicUsize,
    }

    fn fake_track(id: i64) -> TrackInfo {
        TrackInfo {
            id,
            title: "Disfruto".into(),
            artist: "Carla Morrison".into(),
            album: "Déjenme Llorar".into(),
            duration: 247.0,
            genre: None,
            year: Some(2012),
            cover: None,
            missing: false,
            // A file every test machine has and can read.
            path: std::env::current_exe().unwrap().display().to_string(),
        }
    }

    impl Host for Fake {
        fn version(&self) -> String {
            "9.9.9".into()
        }
        fn search(&self, query: &str, limit: usize) -> Result<Vec<TrackInfo>, String> {
            Ok((1..=5).map(fake_track).filter(|_| query != "rien").take(limit).collect())
        }
        fn track(&self, id: i64) -> Result<Option<TrackInfo>, String> {
            Ok(match id {
                1 => Some(fake_track(1)),
                2 => Some(TrackInfo { path: "Z:\\absent\\x.flac".into(), ..fake_track(2) }),
                _ => None,
            })
        }
        async fn themes(&self) -> Result<Themes, String> {
            Ok(Themes { active: None, themes: vec![ThemeInfo { id: "sable".into(), name: "Sable".into(), universe: None }] })
        }
        fn ffmpeg(&self) -> Option<String> {
            None
        }
        async fn begin(&self, _: TrackInfo, theme: Option<String>) -> Result<Window, String> {
            match theme.as_deref() {
                Some("cassé") => Err("Thème inconnu.".into()),
                _ => Ok(Window { hwnd: 42, width: 1920, height: 1080 }),
            }
        }
        fn play(&self) {
            self.played.fetch_add(1, Ordering::SeqCst);
        }
        fn end(&self) {
            self.ended.fetch_add(1, Ordering::SeqCst);
        }
    }

    const SECRET: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    /// A pipe served by a fake MyVibes, as the application serves it.
    async fn bridge() -> (String, Arc<Shared<Fake>>) {
        let name = format!(r"\\.\pipe\myvibes-bridge-test-{}", random_hex(8));
        let sh = Arc::new(Shared::new(Fake::default(), SECRET.into()));
        let first = create_pipe(&name, true).unwrap();
        tokio::spawn(listen(name.clone(), sh.clone(), first));
        (name, sh)
    }

    struct Client {
        r: BufReader<tokio::io::ReadHalf<tokio::net::windows::named_pipe::NamedPipeClient>>,
        w: tokio::io::WriteHalf<tokio::net::windows::named_pipe::NamedPipeClient>,
        next: u64,
    }

    impl Client {
        async fn open(name: &str) -> Client {
            let pipe = ClientOptions::new().open(name).unwrap();
            let (r, w) = tokio::io::split(pipe);
            Client { r: BufReader::new(r), w, next: 1 }
        }
        async fn line(&mut self) -> Value {
            let mut s = String::new();
            tokio::time::timeout(Duration::from_secs(5), self.r.read_line(&mut s)).await.unwrap().unwrap();
            serde_json::from_str(&s).unwrap_or(Value::Null)
        }
        /// Sends a request and returns its answer (events met on the way are skipped).
        async fn call(&mut self, method: &str, params: Value) -> Value {
            let id = self.next;
            self.next += 1;
            let line = format!("{}\n", json!({ "id": id, "method": method, "params": params }));
            self.w.write_all(line.as_bytes()).await.unwrap();
            loop {
                let v = self.line().await;
                if v.is_null() || v["id"] == id {
                    return v;
                }
            }
        }
        async fn authed(name: &str) -> Client {
            let mut c = Client::open(name).await;
            let nonce = random_hex(16);
            let hello = c.call("hello", json!({ "protocol": 1, "client": "test", "version": "0", "nonce": nonce })).await;
            assert_eq!(hello["result"]["proof"], proof(SECRET, "server", &nonce), "the server knows the secret");
            let ch = hello["result"]["challenge"].as_str().unwrap().to_string();
            let ok = c.call("auth", json!({ "proof": proof(SECRET, "client", &ch) })).await;
            assert!(ok["error"].is_null(), "{ok}");
            c
        }
    }

    #[test]
    fn proofs_depend_on_secret_label_and_nonce() {
        let p = proof("s", "server", "n");
        assert_eq!(p.len(), 64);
        assert_ne!(p, proof("s", "client", "n"));
        assert_ne!(p, proof("t", "server", "n"));
        assert_ne!(p, proof("s", "server", "m"));
        assert!(same(&p, &proof("s", "server", "n")) && !same(&p, &p[1..]));
        assert!(valid_nonce(&random_hex(16)) && !valid_nonce("abc") && !valid_nonce(&"z".repeat(32)));
    }

    #[test]
    fn the_pipe_admits_the_current_user_only() {
        let sd = UserOnly::new().unwrap();
        assert!(!sd.0.0.is_null());
    }

    #[tokio::test]
    async fn handshake_then_library_and_themes() {
        let (name, _) = bridge().await;
        let mut c = Client::authed(&name).await;
        let found = c.call("tracks.search", json!({ "query": "carla", "limit": 3 })).await;
        let tracks = found["result"]["tracks"].as_array().unwrap();
        assert_eq!(tracks.len(), 3);
        assert!(tracks[0].get("path").is_none(), "no file path outside a session");
        assert_eq!(tracks[0]["album"], "Déjenme Llorar");
        let themes = c.call("themes.list", json!({})).await;
        assert_eq!(themes["result"]["themes"][0]["id"], "sable");
        let st = c.call("status", json!({})).await;
        assert_eq!(st["result"]["version"], "9.9.9");
    }

    #[tokio::test]
    async fn a_client_without_the_secret_is_refused() {
        let (name, _) = bridge().await;
        let mut c = Client::open(&name).await;
        assert_eq!(c.call("tracks.search", json!({})).await["error"]["code"], "auth", "nothing before the handshake");
        let mut c = Client::open(&name).await;
        let hello = c.call("hello", json!({ "protocol": 1, "nonce": random_hex(16) })).await;
        assert!(hello["result"]["challenge"].is_string());
        let refused = c.call("auth", json!({ "proof": proof("wrong secret", "client", "x") })).await;
        assert_eq!(refused["error"]["code"], "auth");
        assert!(c.line().await.is_null(), "the server hangs up");
        let mut c = Client::open(&name).await;
        let old = c.call("hello", json!({ "protocol": 2, "nonce": random_hex(16) })).await;
        assert_eq!(old["error"]["code"], "protocol");
    }

    #[tokio::test]
    async fn one_session_at_a_time_and_ended_when_its_client_leaves() {
        let (name, sh) = bridge().await;
        let mut a = Client::authed(&name).await;
        let begun = a.call("session.begin", json!({ "trackId": 1 })).await;
        assert_eq!(begun["result"]["window"]["hwnd"], 42, "{begun}");
        assert!(begun["result"]["path"].is_string(), "the file is given to the session's client");
        let mut b = Client::authed(&name).await;
        assert_eq!(b.call("session.begin", json!({ "trackId": 1 })).await["error"]["code"], "busy");
        assert_eq!(b.call("session.play", json!({})).await["error"]["code"], "busy", "only the owner drives playback");
        assert!(a.call("session.play", json!({})).await["error"].is_null());
        assert_eq!(sh.host.played.load(Ordering::SeqCst), 1);
        sh.notify("state", json!({ "status": "playing", "position": 1.0 }));
        let ev = a.line().await;
        assert_eq!(ev["event"], "state");
        drop(a);
        for _ in 0..50 {
            if sh.host.ended.load(Ordering::SeqCst) == 1 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(sh.host.ended.load(Ordering::SeqCst), 1, "MyVibes gets its queue back");
        assert!(b.call("session.begin", json!({ "trackId": 1 })).await["error"].is_null(), "free again");
        assert!(b.call("session.end", json!({})).await["error"].is_null());
        assert_eq!(sh.host.ended.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_session_is_refused_for_a_missing_file_or_a_failing_interface() {
        let (name, sh) = bridge().await;
        let mut c = Client::authed(&name).await;
        assert_eq!(c.call("session.begin", json!({ "trackId": 2 })).await["error"]["code"], "not_found");
        assert_eq!(c.call("session.begin", json!({ "trackId": 99 })).await["error"]["code"], "not_found");
        assert_eq!(c.call("session.begin", json!({ "trackId": 1, "theme": "cassé" })).await["error"]["code"], "ui");
        assert_eq!(sh.host.ended.load(Ordering::SeqCst), 3, "each refused session put the queue back");
        assert!(sh.session.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn a_second_owner_of_the_name_is_refused() {
        let (name, _) = bridge().await;
        assert!(create_pipe(&name, true).is_err(), "a pipe already under this name is someone else's");
    }
}
