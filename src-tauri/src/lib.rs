mod audio;
mod bridge;
mod db;
mod downloads;
mod enrich;
mod library;
mod loudness;
mod lyrics;
mod media_keys;
mod paths;
mod perf;
mod scene_search;
mod scenes;
mod studio;
mod taskbar;
mod themes;

use audio::queue::QueueItem;
use audio::{Cmd, Engine, Event, Status};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager};

pub struct AppState {
    pub db: Mutex<rusqlite::Connection>,
    pub data_dir: PathBuf,
    pub engine: Engine,
    /// Loudness of the measured tracks, shared with the audio thread.
    pub gains: Arc<loudness::Gains>,
}

pub type CmdResult<T> = Result<T, String>;

pub fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: String,
    data_dir: String,
    portable: bool,
}

#[tauri::command]
async fn app_info(app: AppHandle, state: tauri::State<'_, AppState>) -> CmdResult<AppInfo> {
    Ok(AppInfo {
        version: app.package_info().version.to_string(),
        data_dir: state.data_dir.display().to_string(),
        portable: paths::is_portable(),
    })
}

/// Shows the log file in the Explorer, selected: the user reads it or attaches it to a message.
/// Nothing is ever sent by the app itself.
#[tauri::command]
async fn show_log(app: AppHandle) -> CmdResult<String> {
    let file = app.path().app_log_dir().map_err(err)?.join(format!("{}.log", app.package_info().name));
    std::process::Command::new("explorer").arg(format!("/select,{}", file.display())).spawn().map_err(err)?;
    Ok(file.display().to_string())
}

/// Settings the interface never reads back: it only learns whether they are set (see `scene_key_status`).
fn secret_setting(key: &str) -> bool {
    key == "scenes.pixabayKey"
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_api_key_is_not_readable_from_the_interface() {
        assert!(super::secret_setting("scenes.pixabayKey"));
        assert!(!super::secret_setting("scene.choice"));
        assert!(!super::secret_setting("viz.settings"));
    }
}

#[tauri::command]
async fn get_setting(key: String, state: tauri::State<'_, AppState>) -> CmdResult<Option<String>> {
    if secret_setting(&key) {
        return Ok(None);
    }
    let db = state.db.lock().map_err(err)?;
    Ok(db::get_setting(&db, &key))
}

#[tauri::command]
async fn set_setting(key: String, value: String, state: tauri::State<'_, AppState>) -> CmdResult<()> {
    let db = state.db.lock().map_err(err)?;
    db::set_setting(&db, &key, &value).map_err(err)
}

/// Single entry point for every playback command (see `audio::Cmd` for the JSON shape).
#[tauri::command]
async fn player(cmd: Cmd, app: AppHandle, state: tauri::State<'_, AppState>) -> CmdResult<()> {
    // Persist the choices that must survive a restart.
    let saved = match &cmd {
        Cmd::Volume { value } => Some(("player.volume", value.to_string())),
        Cmd::Eq { settings } => Some(("audio.eq", serde_json::to_string(settings).map_err(err)?)),
        Cmd::Device { name } => Some(("audio.device", name.clone().unwrap_or_default())),
        Cmd::Normalize { on } => Some((NORMALIZE, if *on { "1" } else { "0" }.to_string())),
        _ => None,
    };
    let measure = matches!(cmd, Cmd::Normalize { on: true });
    if let Some((k, v)) = saved {
        let db = state.db.lock().map_err(err)?;
        db::set_setting(&db, k, &v).map_err(err)?;
    }
    state.engine.send(cmd);
    if measure {
        // The flag the measuring thread reads is the one the engine is about to set: set it now,
        // so that the run starts whatever the order of the two threads.
        state.gains.set_on(true);
        loudness::start(app);
    }
    Ok(())
}

/// Setting that says whether volume normalisation is on ("1").
const NORMALIZE: &str = "audio.normalize";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Devices {
    devices: Vec<String>,
    default: Option<String>,
}

#[tauri::command]
async fn audio_devices() -> CmdResult<Devices> {
    let (devices, default) = tauri::async_runtime::spawn_blocking(audio::output_devices).await.map_err(err)?;
    Ok(Devices { devices, default })
}

/// Opens the mini-player, or brings it forward. One request at a time: Tauri registers a window
/// only after creating it, so two requests in a row (a double click) would both find the name free
/// and open two windows, one of them out of reach.
#[tauri::command]
async fn open_mini(app: AppHandle) -> CmdResult<()> {
    static OPENING: Mutex<()> = Mutex::new(());
    let _one_at_a_time = OPENING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(w) = app.get_webview_window("mini") {
        w.show().map_err(err)?;
        return w.set_focus().map_err(err);
    }
    tauri::WebviewWindowBuilder::new(&app, "mini", tauri::WebviewUrl::App("index.html?mini=1".into()))
        .title("Myvibes — mini-lecteur")
        .inner_size(380.0, 112.0)
        .resizable(false)
        .decorations(false)
        .always_on_top(true)
        .build()
        .map_err(err)?;
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct SavedQueue {
    items: Vec<QueueItem>,
    index: Option<usize>,
}

/// Bridges engine events to the UI, the database (history, resume point) and media keys.
type Keys = Arc<Mutex<Option<media_keys::MediaKeys>>>;

/// Work the audio thread hands off: anything that can block (SQLite under a scan's write lock,
/// Windows media-control calls) runs on this side thread, never on the audio thread.
enum Side {
    State(audio::PlayerState),
    Queue(String),
    Played { track_id: i64, listened: f64 },
}

fn side_thread(app: AppHandle, db_path: PathBuf, keys: Keys) -> std::sync::mpsc::Sender<Side> {
    let (tx, rx) = std::sync::mpsc::channel::<Side>();
    std::thread::Builder::new()
        .name("player-side".into())
        .spawn(move || {
            let conn = db::open(&db_path).expect("open events db");
            let mut last_save = Instant::now();
            for job in rx {
                match job {
                    Side::State(s) => {
                        if let Some(k) = keys.lock().unwrap().as_mut() {
                            k.update(&s);
                        }
                        taskbar::set_playing(s.status == Status::Playing);
                        if s.status != Status::Playing || last_save.elapsed().as_secs() >= 5 {
                            last_save = Instant::now();
                            let resume = serde_json::json!({ "index": s.index, "position": s.position });
                            let _ = db::set_setting(&conn, "player.resume", &resume.to_string());
                        }
                    }
                    Side::Queue(json) => {
                        let _ = db::set_setting(&conn, "player.queue", &json);
                    }
                    Side::Played { track_id, listened } => {
                        let _ = conn.execute(
                            "INSERT INTO plays(track_id, played_at, listened) VALUES (?1, ?2, ?3)",
                            rusqlite::params![track_id, db::now(), listened],
                        );
                        let _ = app.emit("library://played", track_id);
                    }
                }
            }
        })
        .expect("spawn player side thread");
    tx
}

/// Bridges engine events to the UI (immediately) and to the side thread (DB, media keys).
fn event_sink(app: AppHandle, db_path: PathBuf, keys: Keys) -> audio::Emit {
    let side = side_thread(app.clone(), db_path, keys);
    Arc::new(move |ev| match ev {
        Event::State(s) => {
            studio::observe(&s);
            bridge::observe(&s);
            let _ = app.emit("player://state", &s);
            let _ = side.send(Side::State(s));
        }
        Event::Queue { items, index } => {
            let saved = SavedQueue { items, index };
            let _ = app.emit("player://queue", &saved);
            if let Ok(json) = serde_json::to_string(&saved) {
                let _ = side.send(Side::Queue(json));
            }
        }
        Event::Played { track_id, listened } => {
            let _ = side.send(Side::Played { track_id, listened });
        }
        Event::Analysis(frame) => {
            let _ = app.emit("player://analysis", frame);
        }
        Event::Error(msg) => {
            let _ = app.emit("player://error", msg);
        }
    })
}

/// Puts the last queue back, paused at the last position ("reprise de lecture").
fn restore_queue(conn: &rusqlite::Connection, engine: &Engine) {
    let Some(saved) = db::get_setting(conn, "player.queue").and_then(|s| serde_json::from_str::<SavedQueue>(&s).ok()) else {
        return;
    };
    let resume: serde_json::Value =
        db::get_setting(conn, "player.resume").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let start = resume["index"].as_u64().map(|i| i as usize).or(saved.index).unwrap_or(0);
    let position = resume["position"].as_f64().unwrap_or(0.0);
    if !saved.items.is_empty() {
        engine.send(Cmd::SetQueue { items: saved.items, start, play: false, position });
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = paths::data_dir(&app.path().app_data_dir()?);
    std::fs::create_dir_all(&data_dir)?;
    // Covers and theme assets live under the data dir, which may be the portable folder.
    app.asset_protocol_scope().allow_directory(&data_dir, true)?;

    let db_path = data_dir.join("myvibes.db");
    let mut conn = db::open(&db_path)?;
    db::migrate(&mut conn)?;
    log::info!("Myvibes {} started, data dir {}", app.package_info().version, data_dir.display());

    let volume = db::get_setting(&conn, "player.volume").and_then(|v| v.parse().ok()).unwrap_or(0.8);
    let keys: Keys = Default::default();
    let gains = Arc::new(loudness::Gains::default());
    gains.load(&conn)?;
    gains.set_on(db::get_setting(&conn, NORMALIZE).as_deref() == Some("1"));
    let engine = Engine::spawn(event_sink(app.handle().clone(), db_path, keys.clone()), volume, gains.clone());
    // SMTC must be bound to the window from the UI thread; setup runs there.
    if let Some(w) = app.get_webview_window("main") {
        *keys.lock().unwrap() = media_keys::MediaKeys::new(&w, engine.clone());
        // Same thread requirement for the buttons under the taskbar preview.
        if let Ok(hwnd) = w.hwnd() {
            taskbar::install(hwnd.0 as isize, engine.clone());
        }
    }
    if let Some(eq) = db::get_setting(&conn, "audio.eq").and_then(|s| serde_json::from_str(&s).ok()) {
        engine.send(Cmd::Eq { settings: eq });
    }
    if let Some(name) = db::get_setting(&conn, "audio.device").filter(|n| !n.is_empty()) {
        engine.send(Cmd::Device { name: Some(name) });
    }
    restore_queue(&conn, &engine);

    app.manage(downloads::Downloads {
        mgr: Arc::new(Mutex::new(downloads::load(&conn))),
        installing: Default::default(),
        updating: Default::default(),
    });
    app.manage(AppState { db: Mutex::new(conn), data_dir, engine, gains });
    bridge::start(app.handle().clone());
    downloads::start_scheduler(app.handle().clone());
    // Incremental rescan shortly after start, off the startup path.
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        library::start_scan(handle);
    });
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_log::Builder::new().level(log::LevelFilter::Info).max_file_size(2_000_000).build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            app_info,
            show_log,
            get_setting,
            set_setting,
            player,
            audio_devices,
            open_mini,
            library::library_tracks,
            library::library_track,
            library::library_albums,
            library::library_groups,
            library::library_set_favorite,
            library::library_update_track,
            library::cleanup::cleanup_titles,
            library::mixes::library_mixes,
            library::cleanup::cleanup_apply_titles,
            library::cleanup::cleanup_undo_titles,
            library::cleanup::cleanup_duplicates,
            library::cleanup::cleanup_trash,
            library::library_folders,
            library::library_add_folder,
            library::library_remove_folder,
            library::library_scan,
            library::library_history,
            library::library_stats,
            library::playlist_list,
            library::playlist_create,
            library::playlist_update,
            library::playlist_delete,
            library::playlist_tracks,
            library::playlist_add,
            library::playlist_set_order,
            loudness::loudness_status,
            enrich::enrich_status,
            enrich::enrich_set,
            enrich::enrich_undo,
            downloads::downloads_search,
            downloads::downloads_enqueue,
            downloads::downloads_list,
            downloads::downloads_action,
            downloads::downloads_clear_finished,
            downloads::downloads_tools,
            downloads::downloads_install_tools,
            downloads::downloads_update_ytdlp,
            lyrics::lyrics_get,
            lyrics::lyrics_candidates,
            lyrics::lyrics_choose,
            lyrics::lyrics_import,
            lyrics::lyrics_instrumental,
            lyrics::lyrics_correct,
            perf::perf_sample,
            scenes::scenes_list,
            scenes::scenes_catalog,
            scenes::scene_download,
            scene_search::scene_search,
            scene_search::scene_key_status,
            scenes::scene_add,
            scenes::scene_set_fallback,
            scenes::scene_delete,
            themes::themes_list,
            themes::theme_save,
            themes::theme_add_asset,
            themes::theme_delete,
            themes::theme_import,
            themes::theme_export,
            studio::studio_start,
            studio::studio_stop,
            studio::studio_reveal,
            bridge::bridge_ready,
            bridge::bridge_left,
        ])
        .build(tauri::generate_context!())
        .expect("error while running Myvibes")
        .run(|_, e| {
            if let tauri::RunEvent::Exit = e {
                bridge::stop();
            }
        });
}
