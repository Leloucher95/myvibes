mod db;
mod paths;

use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;

pub struct AppState {
    pub db: Mutex<rusqlite::Connection>,
    pub data_dir: PathBuf,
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
async fn app_info(app: tauri::AppHandle, state: tauri::State<'_, AppState>) -> CmdResult<AppInfo> {
    Ok(AppInfo {
        version: app.package_info().version.to_string(),
        data_dir: state.data_dir.display().to_string(),
        portable: paths::is_portable(),
    })
}

#[tauri::command]
async fn get_setting(key: String, state: tauri::State<'_, AppState>) -> CmdResult<Option<String>> {
    let db = state.db.lock().map_err(err)?;
    Ok(db::get_setting(&db, &key))
}

#[tauri::command]
async fn set_setting(key: String, value: String, state: tauri::State<'_, AppState>) -> CmdResult<()> {
    let db = state.db.lock().map_err(err)?;
    db::set_setting(&db, &key, &value).map_err(err)
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = paths::data_dir(&app.path().app_data_dir()?);
    std::fs::create_dir_all(&data_dir)?;
    // Covers and theme assets live under the data dir, which may be the portable folder.
    app.asset_protocol_scope().allow_directory(&data_dir, true)?;

    let mut conn = db::open(&data_dir.join("myvibes.db"))?;
    db::migrate(&mut conn)?;
    log::info!("Myvibes {} started, data dir {}", app.package_info().version, data_dir.display());

    app.manage(AppState { db: Mutex::new(conn), data_dir });
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .max_file_size(2_000_000)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .setup(setup)
        .invoke_handler(tauri::generate_handler![app_info, get_setting, set_setting])
        .run(tauri::generate_context!())
        .expect("error while running Myvibes");
}
