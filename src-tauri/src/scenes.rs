//! Personal background scenes: images or videos chosen by the user, copied into
//! `data_dir/scenes/<id>/`, independent of any theme (they never touch the user's files).

use crate::{AppState, CmdResult, err};
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::{AppHandle, Manager};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    pub id: String,
    pub name: String,
    /// "image" | "video"
    pub kind: String,
    pub path: String,
    pub fallback_path: Option<String>,
}

use crate::themes::{IMAGE_EXT, VIDEO_EXT};

const MAX_BYTES: u64 = 300 * 1024 * 1024;

fn ext_of(p: &Path) -> Option<String> {
    p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase)
}

/// Ids are generated here, but arrive back from the UI: validated before any path join.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn new_id(src: &Path) -> String {
    use sha2::{Digest, Sha256};
    let stem = src.file_stem().and_then(|s| s.to_str()).unwrap_or("scene").to_ascii_lowercase();
    let mut slug = String::new();
    for c in stem.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug: String = slug.trim_matches('-').chars().take(40).collect();
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let hash = Sha256::digest(format!("{}{nanos}", src.display()).as_bytes());
    let hex: String = hash.iter().take(3).map(|b| format!("{b:02x}")).collect();
    format!("{}-{hex}", if slug.is_empty() { "scene" } else { &slug })
}

/// Copies a picked file in as `media.<ext>`, after checking type and size.
fn copy_checked(src: &Path, dest_dir: &Path, stem: &str, allowed: &[&str]) -> Result<std::path::PathBuf, String> {
    let ext =
        ext_of(src).filter(|e| allowed.contains(&e.as_str())).ok_or("Formats acceptés : JPG, PNG, WebP, AVIF, MP4, WebM.")?;
    if std::fs::metadata(src).map_err(err)?.len() > MAX_BYTES {
        return Err("Fichier trop volumineux (300 Mo maximum).".into());
    }
    std::fs::create_dir_all(dest_dir).map_err(err)?;
    let dest = dest_dir.join(format!("{stem}.{ext}"));
    std::fs::copy(src, &dest).map_err(err)?;
    Ok(dest)
}

fn add_in(dir: &Path, src: &Path, name: Option<&str>) -> Result<Scene, String> {
    let media_ext = [IMAGE_EXT, VIDEO_EXT].concat();
    let id = new_id(src);
    let folder = dir.join(&id);
    copy_checked(src, &folder, "media", &media_ext).inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&folder);
    })?;
    let name =
        name.map(str::to_string).unwrap_or_else(|| src.file_stem().and_then(|s| s.to_str()).unwrap_or("Scène").to_string());
    std::fs::write(folder.join("scene.json"), serde_json::json!({ "name": name }).to_string()).map_err(err)?;
    read_scene(&folder).ok_or_else(|| "Scène illisible".into())
}

fn find(folder: &Path, stem: &str, exts: &[&str]) -> Option<std::path::PathBuf> {
    exts.iter().map(|e| folder.join(format!("{stem}.{e}"))).find(|p| p.is_file())
}

fn read_scene(folder: &Path) -> Option<Scene> {
    let id = folder.file_name()?.to_str()?.to_string();
    if !valid_id(&id) {
        return None;
    }
    let media = find(folder, "media", &[IMAGE_EXT, VIDEO_EXT].concat())?;
    let kind = if VIDEO_EXT.contains(&ext_of(&media)?.as_str()) { "video" } else { "image" };
    let name = std::fs::read_to_string(folder.join("scene.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v["name"].as_str().map(str::to_string))
        .unwrap_or_else(|| id.clone());
    Some(Scene {
        id,
        name,
        kind: kind.into(),
        path: media.display().to_string(),
        fallback_path: find(folder, "fallback", IMAGE_EXT).map(|p| p.display().to_string()),
    })
}

fn list_in(dir: &Path) -> Vec<Scene> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<Scene> = rd.flatten().filter(|e| e.path().is_dir()).filter_map(|e| read_scene(&e.path())).collect();
    out.sort_by_key(|s| s.name.to_lowercase());
    out
}

fn delete_in(dir: &Path, id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err("Identifiant invalide".into());
    }
    let folder = dir.join(id);
    if folder.is_dir() {
        // Only a copy Myvibes made in its own data folder; the user's original stays where it was.
        std::fs::remove_dir_all(folder).map_err(err)?;
    }
    Ok(())
}

fn scenes_dir(app: &AppHandle) -> std::path::PathBuf {
    app.state::<AppState>().data_dir.join("scenes")
}

#[tauri::command]
pub async fn scenes_list(app: AppHandle) -> CmdResult<Vec<Scene>> {
    tauri::async_runtime::spawn_blocking(move || list_in(&scenes_dir(&app))).await.map_err(err)
}

#[tauri::command]
pub async fn scene_add(path: String, name: Option<String>, app: AppHandle) -> CmdResult<Scene> {
    tauri::async_runtime::spawn_blocking(move || add_in(&scenes_dir(&app), Path::new(&path), name.as_deref()))
        .await
        .map_err(err)?
}

#[tauri::command]
pub async fn scene_set_fallback(id: String, path: String, app: AppHandle) -> CmdResult<Scene> {
    tauri::async_runtime::spawn_blocking(move || {
        if !valid_id(&id) {
            return Err("Identifiant invalide".to_string());
        }
        let folder = scenes_dir(&app).join(&id);
        if !folder.is_dir() {
            return Err("Scène introuvable".into());
        }
        for e in IMAGE_EXT {
            let _ = std::fs::remove_file(folder.join(format!("fallback.{e}")));
        }
        copy_checked(Path::new(&path), &folder, "fallback", IMAGE_EXT)?;
        read_scene(&folder).ok_or_else(|| "Scène illisible".into())
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub async fn scene_delete(id: String, app: AppHandle) -> CmdResult<()> {
    tauri::async_runtime::spawn_blocking(move || delete_in(&scenes_dir(&app), &id)).await.map_err(err)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("myvibes-scenes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn clip(root: &Path, name: &str) -> PathBuf {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.wav");
        let p = root.join(name);
        std::fs::copy(fixture, &p).unwrap();
        p
    }

    #[test]
    fn adds_and_lists_a_video_scene() {
        let root = temp("add");
        let dir = root.join("scenes");
        let s = add_in(&dir, &clip(&root, "clip.mp4"), None).unwrap();
        assert_eq!(s.kind, "video");
        assert!(Path::new(&s.path).starts_with(dir.join(&s.id)) && Path::new(&s.path).is_file());
        assert_eq!(list_in(&dir), vec![s]);
    }

    #[test]
    fn rejects_unknown_extensions_and_ids() {
        let root = temp("reject");
        let dir = root.join("scenes");
        assert!(add_in(&dir, &clip(&root, "x.exe"), None).is_err());
        assert!(delete_in(&dir, "../x").is_err());
        assert!(delete_in(&dir, "a/b").is_err());
    }

    #[test]
    fn delete_removes_only_its_folder() {
        let root = temp("delete");
        let dir = root.join("scenes");
        let a = add_in(&dir, &clip(&root, "a.png"), Some("A")).unwrap();
        let b = add_in(&dir, &clip(&root, "b.webm"), Some("B")).unwrap();
        delete_in(&dir, &a.id).unwrap();
        assert_eq!(list_in(&dir), vec![b]);
    }

    #[test]
    fn list_skips_broken_folders() {
        let root = temp("broken");
        let dir = root.join("scenes");
        std::fs::create_dir_all(dir.join("empty-123456")).unwrap();
        assert!(list_in(&dir).is_empty());
        assert!(list_in(&root.join("missing")).is_empty());
    }
}
