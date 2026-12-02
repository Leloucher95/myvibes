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
    /// Source and licence of a downloaded scene; None for the user's own files.
    #[serde(default)]
    pub credit: Option<Credit>,
    /// Id it was downloaded under (`commons:…`, `pixabay:…`).
    #[serde(default)]
    pub remote_id: Option<String>,
}

use crate::themes::{IMAGE_EXT, VIDEO_EXT};

/// Where a downloaded scene comes from and under which licence (shown next to it, prompt §4 and §18).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Credit {
    pub source: String,
    pub author: String,
    pub license: String,
    pub license_url: String,
    pub page_url: String,
}

/// A scene that can be downloaded: from the bundled catalogue or from a search.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RemoteScene {
    /// `commons:<slug>` or `pixabay:<number>`.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub category: Option<String>,
    pub author: String,
    pub license: String,
    pub license_url: String,
    pub page_url: String,
    /// Never handed to the UI: it asks for a download by id, the URL stays on this side.
    #[serde(skip_serializing)]
    pub video_url: String,
    #[serde(default)]
    pub poster_url: String,
    pub height: u32,
    pub size: u64,
    pub duration: u32,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub installed: bool,
}

pub const MAX_REMOTE_BYTES: u64 = 64 * 1024 * 1024;

const ALLOWED_HOSTS: &[&str] = &["upload.wikimedia.org", "thumb.wikimedia.org", "cdn.pixabay.com"];

/// The bundled catalogue: free videos from Wikimedia Commons, each checked (licence, author, file)
/// on the date written in the file. Nothing is downloaded until the user asks for a scene.
pub fn catalog() -> &'static [RemoteScene] {
    static CATALOG: std::sync::OnceLock<Vec<RemoteScene>> = std::sync::OnceLock::new();
    CATALOG.get_or_init(|| {
        #[derive(Deserialize)]
        struct File {
            source: String,
            scenes: Vec<RemoteScene>,
        }
        let file: File = serde_json::from_str(include_str!("scene_catalog.json")).expect("scene_catalog.json is valid");
        file.scenes
            .into_iter()
            .map(|mut s| {
                s.id = format!("commons:{}", s.id);
                s.source = file.source.clone();
                s
            })
            .collect()
    })
}

/// HTTPS on one of the known hosts, nothing else (an exact host match also rejects `user@host` and `host:port`).
pub fn allowed_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    ALLOWED_HOSTS.contains(&rest.split(['/', '?', '#']).next().unwrap_or(""))
}

/// Downloads a scene into `<dir>/<id>/`. The files arrive in a hidden temporary folder that is renamed
/// at the end: an interrupted download leaves nothing listed and nothing in the way of a retry.
pub fn install_remote(dir: &Path, r: &RemoteScene, fetch: &dyn Fn(&str, &Path) -> Result<(), String>) -> Result<Scene, String> {
    let id = r.id.replace(':', "-");
    if !valid_id(&id) {
        return Err("Identifiant invalide".into());
    }
    let path = r.video_url.split(['?', '#']).next().unwrap_or("");
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|e| VIDEO_EXT.contains(&e.as_str()))
        .ok_or("Format vidéo non pris en charge (WebM ou MP4 attendu).")?;
    if !allowed_url(&r.video_url) {
        return Err("Téléchargement refusé : l'adresse ne vient pas d'une source autorisée.".into());
    }
    let dest = dir.join(&id);
    if let Some(s) = read_scene(&dest) {
        return Ok(s);
    }
    let tmp = dir.join(format!(".tmp-{id}"));
    let _ = std::fs::remove_dir_all(&tmp);
    let done = (|| {
        std::fs::create_dir_all(&tmp).map_err(err)?;
        fetch(&r.video_url, &tmp.join(format!("media.{ext}")))?;
        // The poster doubles as the still image shown if the video cannot play. Doing without it is fine.
        let poster = tmp.join("fallback.jpg");
        if !allowed_url(&r.poster_url) || fetch(&r.poster_url, &poster).is_err() {
            let _ = std::fs::remove_file(&poster);
            let _ = std::fs::remove_file(poster.with_extension("part"));
        }
        let credit = Credit {
            source: r.source.clone(),
            author: r.author.clone(),
            license: r.license.clone(),
            license_url: r.license_url.clone(),
            page_url: r.page_url.clone(),
        };
        let meta = serde_json::json!({ "name": r.name, "credit": credit, "remoteId": r.id });
        std::fs::write(tmp.join("scene.json"), meta.to_string()).map_err(err)?;
        let _ = std::fs::remove_dir_all(&dest);
        std::fs::rename(&tmp, &dest).map_err(err)
    })();
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    done?;
    read_scene(&dest).ok_or_else(|| "Scène illisible".into())
}

/// Search hits of this session, so that a download is asked by id and the URL never comes from the UI.
fn hits() -> &'static std::sync::Mutex<std::collections::HashMap<String, RemoteScene>> {
    static HITS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, RemoteScene>>> =
        std::sync::OnceLock::new();
    HITS.get_or_init(Default::default)
}

/// Held while a scene downloads; a second request for the same scene gets None.
pub struct Claim(String);

pub fn claim(id: &str) -> Option<Claim> {
    busy().lock().ok()?.insert(id.to_string()).then(|| Claim(id.to_string()))
}

impl Drop for Claim {
    fn drop(&mut self) {
        if let Ok(mut b) = busy().lock() {
            b.remove(&self.0);
        }
    }
}

fn busy() -> &'static std::sync::Mutex<std::collections::HashSet<String>> {
    static BUSY: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> = std::sync::OnceLock::new();
    BUSY.get_or_init(Default::default)
}

/// What the user reads when a scene cannot be fetched. No address: it means nothing to them.
pub fn download_error(e: crate::downloads::tools::FetchError) -> String {
    use crate::downloads::tools::FetchError::*;
    match e {
        Status(429) => "La source limite les téléchargements pour le moment : réessayez dans quelques minutes.".into(),
        Status(_) => "Vidéo indisponible à la source (déplacée ou retirée).".into(),
        TooBig => "Fichier trop volumineux pour un arrière-plan.".into(),
        Other(_) => "Téléchargement interrompu : vérifiez la connexion Internet, puis réessayez.".into(),
    }
}

pub fn remember(scenes: &[RemoteScene]) {
    if let Ok(mut h) = hits().lock() {
        h.extend(scenes.iter().map(|s| (s.id.clone(), s.clone())));
    }
}

fn agent() -> ureq::Agent {
    // No redirect is followed: the allow-list is checked on the address asked for, it must be the one served.
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(600)))
        .max_redirects(0)
        .user_agent(concat!(
            "Myvibes/",
            env!("CARGO_PKG_VERSION"),
            " (desktop music player; +https://github.com/Leloucher95/myvibes)"
        ))
        .build()
        .into()
}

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
    let meta = std::fs::read_to_string(folder.join("scene.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .unwrap_or_default();
    let name = meta["name"].as_str().map(str::to_string).unwrap_or_else(|| id.clone());
    Some(Scene {
        id,
        name,
        kind: kind.into(),
        path: media.display().to_string(),
        fallback_path: find(folder, "fallback", IMAGE_EXT).map(|p| p.display().to_string()),
        credit: serde_json::from_value(meta["credit"].clone()).ok(),
        remote_id: meta["remoteId"].as_str().map(str::to_string),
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

/// The catalogue, with what is already on this computer marked as installed.
#[tauri::command]
pub async fn scenes_catalog(app: AppHandle) -> CmdResult<Vec<RemoteScene>> {
    let dir = scenes_dir(&app);
    Ok(catalog()
        .iter()
        .cloned()
        .map(|mut s| {
            s.installed = dir.join(s.id.replace(':', "-")).is_dir();
            s
        })
        .collect())
}

/// Downloads a catalogue scene or a search hit, by id. Progress goes to `scenes://progress`.
#[tauri::command]
pub async fn scene_download(id: String, app: AppHandle) -> CmdResult<Scene> {
    use tauri::Emitter;
    let remote = catalog()
        .iter()
        .find(|s| s.id == id)
        .cloned()
        .or_else(|| hits().lock().ok().and_then(|h| h.get(&id).cloned()))
        .ok_or("Scène introuvable : relancez la recherche.")?;
    let dir = scenes_dir(&app);
    // Two downloads of one scene would write in the same temporary folder and delete each other's files.
    let claim = claim(&id).ok_or("Téléchargement déjà en cours pour cette scène.")?;
    tauri::async_runtime::spawn_blocking(move || {
        let _claim = claim;
        let agent = agent();
        install_remote(&dir, &remote, &|url, dest| {
            let video = dest.file_stem().is_some_and(|s| s == "media");
            crate::downloads::tools::fetch_with(&agent, url, dest, Some(MAX_REMOTE_BYTES), &|done, total| {
                if video {
                    let _ = app.emit("scenes://progress", serde_json::json!({ "id": remote.id, "done": done, "total": total }));
                }
            })
            .map(|_| ())
            .map_err(download_error)
        })
    })
    .await
    .map_err(err)?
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

    fn remote(id: &str, video: &str) -> RemoteScene {
        RemoteScene {
            id: id.into(),
            name: "Lac".into(),
            category: None,
            author: "Quelqu'un".into(),
            license: "CC0".into(),
            license_url: "https://creativecommons.org/publicdomain/zero/1.0/".into(),
            page_url: "https://commons.wikimedia.org/wiki/File:X.webm".into(),
            video_url: video.into(),
            poster_url: "https://thumb.wikimedia.org/x.jpg".into(),
            height: 1080,
            size: 10,
            duration: 12,
            source: "Wikimedia Commons".into(),
            installed: false,
        }
    }

    #[test]
    fn catalog_is_valid() {
        let c = catalog();
        assert!(c.len() >= 10, "{} scenes", c.len());
        let mut ids: Vec<&str> = c.iter().map(|s| s.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), c.len());
        for s in c {
            assert!(s.id.starts_with("commons:") && valid_id(&s.id.replace(':', "-")), "{}", s.id);
            assert!(allowed_url(&s.video_url) && allowed_url(&s.poster_url), "{}", s.id);
            assert!(
                !s.license.is_empty()
                    && !s.author.is_empty()
                    && s.page_url.starts_with("https://commons.wikimedia.org/wiki/File:")
            );
            assert!(s.size > 0 && s.size <= MAX_REMOTE_BYTES, "{} is {} bytes", s.id, s.size);
            assert!(s.video_url.ends_with(".webm") || s.video_url.ends_with(".mp4"), "{}", s.video_url);
            let poster = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../ui/public/scenes")
                .join(format!("{}.jpg", &s.id["commons:".len()..]));
            assert!(poster.is_file(), "poster missing for {}", s.id);
        }
    }

    #[test]
    fn one_download_per_scene_at_a_time() {
        let first = claim("commons:test-claim").expect("free");
        assert!(claim("commons:test-claim").is_none(), "a second download of the same scene must be refused");
        assert!(claim("commons:other-claim").is_some());
        drop(first);
        assert!(claim("commons:test-claim").is_some(), "free again once the first one ended");
    }

    #[test]
    fn download_errors_are_french_and_carry_no_address() {
        use crate::downloads::tools::FetchError;
        let all = [
            FetchError::Status(429),
            FetchError::Status(404),
            FetchError::TooBig,
            FetchError::Other("https://upload.wikimedia.org/x.webm: timeout".into()),
        ];
        let texts: Vec<String> = all.into_iter().map(download_error).collect();
        assert!(texts[0].contains("réessayez dans quelques minutes"));
        assert!(texts[1].contains("indisponible"));
        assert!(texts[2].contains("volumineux"));
        assert!(texts[3].contains("connexion"));
        assert!(texts.iter().all(|t| !t.contains("http")), "{texts:?}");
    }

    #[test]
    fn allow_list() {
        for ok in
            ["https://upload.wikimedia.org/a/b.webm", "https://thumb.wikimedia.org/x.jpg", "https://cdn.pixabay.com/video/1.mp4"]
        {
            assert!(allowed_url(ok), "{ok}");
        }
        for bad in [
            "http://upload.wikimedia.org/a.webm",
            "https://evil.example/x.webm",
            "https://upload.wikimedia.org.evil.example/x.webm",
            "https://user@upload.wikimedia.org/x.webm",
            "https://upload.wikimedia.org:8080/x.webm",
            "file:///C:/x.webm",
            "",
        ] {
            assert!(!allowed_url(bad), "{bad}");
        }
    }

    #[test]
    fn install_remote_writes_scene_and_credit() {
        let dir = temp("remote").join("scenes");
        let r = remote("commons:lac", "https://upload.wikimedia.org/a/Lac.webm");
        let s = install_remote(&dir, &r, &|_, dest| std::fs::write(dest, b"data").map_err(err)).unwrap();
        assert_eq!((s.id.as_str(), s.kind.as_str(), s.name.as_str()), ("commons-lac", "video", "Lac"));
        assert_eq!(s.remote_id.as_deref(), Some("commons:lac"));
        assert_eq!(s.credit.as_ref().map(|c| (c.source.as_str(), c.license.as_str())), Some(("Wikimedia Commons", "CC0")));
        assert!(s.fallback_path.is_some());
        assert_eq!(list_in(&dir), vec![s.clone()]);
        // Asking again does not download again.
        let again = install_remote(&dir, &r, &|_, _| panic!("downloaded twice")).unwrap();
        assert_eq!(again, s);
    }

    #[test]
    fn interrupted_download_leaves_nothing() {
        let dir = temp("cut").join("scenes");
        let r = remote("commons:lac", "https://upload.wikimedia.org/a/Lac.webm");
        let cut = |_: &str, dest: &Path| -> Result<(), String> {
            std::fs::write(dest.with_extension("part"), b"half").map_err(err)?;
            Err("connexion coupée".into())
        };
        assert!(install_remote(&dir, &r, &cut).is_err());
        assert!(list_in(&dir).is_empty());
        assert_eq!(std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0), 0, "leftover folder");
        assert!(install_remote(&dir, &r, &|_, dest| std::fs::write(dest, b"data").map_err(err)).is_ok());
    }

    #[test]
    fn poster_failure_is_not_an_error() {
        let dir = temp("poster").join("scenes");
        let r = remote("pixabay:125", "https://cdn.pixabay.com/video/125_medium.mp4");
        let s = install_remote(&dir, &r, &|url, dest| {
            if url.ends_with(".jpg") { Err("404".into()) } else { std::fs::write(dest, b"data").map_err(err) }
        })
        .unwrap();
        assert_eq!(s.id, "pixabay-125");
        assert!(s.fallback_path.is_none());
    }

    #[test]
    fn refuses_urls_outside_the_allow_list() {
        let dir = temp("refuse").join("scenes");
        let never = |_: &str, _: &Path| -> Result<(), String> { panic!("fetched a refused url") };
        assert!(install_remote(&dir, &remote("commons:x", "https://evil.example/x.webm"), &never).is_err());
        assert!(install_remote(&dir, &remote("commons:x", "https://upload.wikimedia.org/x.exe"), &never).is_err());
        assert!(install_remote(&dir, &remote("../x", "https://upload.wikimedia.org/x.webm"), &never).is_err());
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
