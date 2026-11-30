//! Optional scene search on Pixabay, with the user's own API key (https://pixabay.com/api/docs/).
//! Their terms: say where the videos come from, cache answers for 24 hours, no mass download.
//! Pexels is deliberately absent: its API guidelines forbid offering its content as wallpapers.

use crate::scenes::{MAX_REMOTE_BYTES, RemoteScene, allowed_url, remember};
use crate::{AppState, CmdResult, db, err};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Manager};

const KEY: &str = "scenes.pixabayKey";
const CACHE_FOR: Duration = Duration::from_secs(24 * 3600);

/// Scenes of a Pixabay answer. A hit without a usable rendition is skipped, never guessed.
pub fn parse_pixabay(v: &Value) -> Vec<RemoteScene> {
    let Some(hits) = v["hits"].as_array() else { return vec![] };
    hits.iter()
        .filter_map(|h| {
            let id = h["id"].as_u64()?;
            // "medium" is Full HD (720p for old videos); "small" when it is missing or too heavy.
            let rendition = |k: &str| {
                let r = &h["videos"][k];
                let url = r["url"].as_str()?;
                let size = r["size"].as_u64()?;
                let ok = allowed_url(url) && url.to_ascii_lowercase().ends_with(".mp4") && size > 0 && size <= MAX_REMOTE_BYTES;
                ok.then(|| {
                    (
                        url.to_string(),
                        r["thumbnail"].as_str().unwrap_or("").to_string(),
                        r["height"].as_u64().unwrap_or(0) as u32,
                        size,
                    )
                })
            };
            let (video_url, poster, height, size) = rendition("medium").or_else(|| rendition("small"))?;
            let tags: Vec<&str> =
                h["tags"].as_str().unwrap_or("").split(',').map(str::trim).filter(|t| !t.is_empty()).take(3).collect();
            Some(RemoteScene {
                id: format!("pixabay:{id}"),
                name: if tags.is_empty() { format!("Vidéo {id}") } else { tags.join(", ") },
                category: None,
                author: h["user"].as_str().unwrap_or("").to_string(),
                license: "Licence de contenu Pixabay".into(),
                license_url: "https://pixabay.com/service/license-summary/".into(),
                page_url: h["pageURL"]
                    .as_str()
                    .filter(|u| u.starts_with("https://pixabay.com/"))
                    .unwrap_or("https://pixabay.com/videos/")
                    .to_string(),
                video_url,
                poster_url: if allowed_url(&poster) { poster } else { String::new() },
                height,
                size,
                duration: h["duration"].as_u64().unwrap_or(0) as u32,
                source: "Pixabay".into(),
                installed: false,
            })
        })
        .collect()
}

pub fn cache_file(dir: &Path, query: &str, page: u32, lang: &str) -> PathBuf {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(format!("{}|{page}|{lang}", query.trim().to_lowercase()).as_bytes());
    dir.join(format!("{}.json", hash.iter().take(8).map(|b| format!("{b:02x}")).collect::<String>()))
}

/// Pixabay asks for answers to be cached 24 hours.
pub fn fresh(file: &Path, now: SystemTime) -> bool {
    std::fs::metadata(file).and_then(|m| m.modified()).is_ok_and(|t| now.duration_since(t).is_ok_and(|age| age < CACHE_FOR))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    scenes: Vec<RemoteScene>,
    total: u64,
    /// Served from the 24-hour cache.
    cached: bool,
}

// Errors never quote the request address: it carries the key.
fn ask_pixabay(key: &str, query: &str, page: u32, lang: &str) -> Result<String, String> {
    let agent: ureq::Agent =
        ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).http_status_as_error(false).build().into();
    let mut resp = agent
        .get("https://pixabay.com/api/videos/")
        .query("key", key)
        .query("q", query)
        .query("lang", lang)
        .query("safesearch", "true")
        .query("min_width", "1280")
        .query("per_page", "24")
        .query("page", page.to_string())
        .call()
        .map_err(|_| "Pixabay est injoignable : vérifiez la connexion Internet.")?;
    match resp.status().as_u16() {
        200 => resp.body_mut().read_to_string().map_err(|_| "Réponse de Pixabay illisible.".into()),
        400 | 401 | 403 => Err("Pixabay a refusé la demande : vérifiez votre clé, ou relancez la recherche.".into()),
        429 => Err("Quota Pixabay atteint : réessayez dans une minute.".into()),
        s => Err(format!("Pixabay a répondu par une erreur ({s}).")),
    }
}

/// Searches Pixabay videos. Needs the user's key; without it only the bundled catalogue is offered.
#[tauri::command]
pub async fn scene_search(query: String, page: u32, lang: Option<String>, app: AppHandle) -> CmdResult<SearchResult> {
    // Words typed by the user are French; the category shortcuts are English (Pixabay's main index).
    let lang = if lang.as_deref() == Some("fr") { "fr" } else { "en" };
    let query: String = query.trim().chars().take(100).collect();
    if query.is_empty() {
        return Err("Saisissez un ou plusieurs mots à chercher.".into());
    }
    let state = app.state::<AppState>();
    let key = db::get_setting(&*state.db.lock().map_err(err)?, KEY).filter(|k| !k.trim().is_empty());
    let key = key.ok_or("Ajoutez d'abord votre clé Pixabay : sans clé, seul le catalogue fourni est disponible.")?;
    let data = state.data_dir.clone();
    let page = page.clamp(1, 20);
    tauri::async_runtime::spawn_blocking(move || {
        let file = cache_file(&data.join("scenes-cache"), &query, page, lang);
        let cached = fresh(&file, SystemTime::now());
        let text =
            if cached { std::fs::read_to_string(&file).map_err(err)? } else { ask_pixabay(key.trim(), &query, page, lang)? };
        let v: Value = serde_json::from_str(&text).map_err(|_| "Réponse de Pixabay illisible.")?;
        // Kept only once it has been read: an unreadable answer must not be served again for a day.
        if !cached && let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::write(&file, &text);
        }
        let mut scenes = parse_pixabay(&v);
        for s in &mut scenes {
            s.installed = data.join("scenes").join(s.id.replace(':', "-")).is_dir();
        }
        remember(&scenes);
        Ok(SearchResult { scenes, total: v["totalHits"].as_u64().unwrap_or(0), cached })
    })
    .await
    .map_err(err)?
}

/// Whether a key is saved, and its last characters only (the key itself stays out of the UI).
#[tauri::command]
pub async fn scene_key_status(app: AppHandle) -> CmdResult<(bool, String)> {
    let state = app.state::<AppState>();
    let key = db::get_setting(&*state.db.lock().map_err(err)?, KEY).unwrap_or_default();
    let key = key.trim();
    let tail: String = key.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    Ok((!key.is_empty(), if key.chars().count() > 8 { tail } else { String::new() }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The example of https://pixabay.com/api/docs/#api_search_videos.
    fn documented() -> Value {
        json!({ "total": 42, "totalHits": 42, "hits": [{
            "id": 125, "pageURL": "https://pixabay.com/videos/id-125/", "type": "film", "tags": "flowers, yellow, blossom", "duration": 12,
            "videos": {
                "large": { "url": "https://cdn.pixabay.com/video/2015/08/08/125-135736646_large.mp4", "width": 1920, "height": 1080, "size": 6615235, "thumbnail": "https://cdn.pixabay.com/video/2015/08/08/125-135736646_large.jpg" },
                "medium": { "url": "https://cdn.pixabay.com/video/2015/08/08/125-135736646_medium.mp4", "width": 1280, "height": 720, "size": 3562083, "thumbnail": "https://cdn.pixabay.com/video/2015/08/08/125-135736646_medium.jpg" },
                "small": { "url": "https://cdn.pixabay.com/video/2015/08/08/125-135736646_small.mp4", "width": 640, "height": 360, "size": 1030736, "thumbnail": "https://cdn.pixabay.com/video/2015/08/08/125-135736646_small.jpg" },
                "tiny": { "url": "https://cdn.pixabay.com/video/2015/08/08/125-135736646_tiny.mp4", "width": 480, "height": 270, "size": 426799, "thumbnail": "https://cdn.pixabay.com/video/2015/08/08/125-135736646_tiny.jpg" }
            },
            "views": 4462, "downloads": 1464, "likes": 18, "comments": 0, "user_id": 1281706, "user": "Coverr-Free-Footage",
            "userImageURL": "https://cdn.pixabay.com/user/2015/10/16/09-28-45-303_250x250.png"
        }]})
    }

    #[test]
    fn parses_the_documented_answer() {
        let s = parse_pixabay(&documented());
        assert_eq!(s.len(), 1);
        let s = &s[0];
        assert_eq!(
            (s.id.as_str(), s.name.as_str(), s.author.as_str()),
            ("pixabay:125", "flowers, yellow, blossom", "Coverr-Free-Footage")
        );
        assert_eq!(s.video_url, "https://cdn.pixabay.com/video/2015/08/08/125-135736646_medium.mp4");
        assert_eq!(s.poster_url, "https://cdn.pixabay.com/video/2015/08/08/125-135736646_medium.jpg");
        assert_eq!((s.height, s.size, s.duration), (720, 3_562_083, 12));
        assert_eq!((s.source.as_str(), s.page_url.as_str()), ("Pixabay", "https://pixabay.com/videos/id-125/"));
        // The download address is not part of what the UI receives.
        assert!(!serde_json::to_string(s).unwrap().contains("_medium.mp4"));
    }

    #[test]
    fn skips_unusable_hits() {
        let hit = |videos: Value| json!({ "id": 1, "pageURL": "javascript:alert(1)", "tags": "", "duration": "x", "user": 3, "videos": videos });
        let small = json!({ "url": "https://cdn.pixabay.com/video/1_small.mp4", "height": 720, "size": 1000, "thumbnail": "https://evil.example/t.jpg" });
        let v = json!({ "hits": [
            hit(json!({ "medium": { "url": "", "size": 0 }, "small": { "url": "https://evil.example/1_small.mp4", "size": 10 } })),
            hit(json!({ "medium": { "url": "https://cdn.pixabay.com/video/1_medium.mp4", "size": 200_000_000u64 }, "small": small })),
            json!({ "id": 2 }),
            json!("garbage"),
            hit(json!({ "medium": { "url": "https://cdn.pixabay.com/video/1_medium.exe", "size": 10 } })),
        ]});
        let s = parse_pixabay(&v);
        assert_eq!(s.len(), 1, "only the hit with a usable small rendition");
        assert_eq!(s[0].video_url, "https://cdn.pixabay.com/video/1_small.mp4");
        assert_eq!(
            (s[0].name.as_str(), s[0].poster_url.as_str(), s[0].page_url.as_str(), s[0].duration),
            ("Vidéo 1", "", "https://pixabay.com/videos/", 0)
        );
        assert!(parse_pixabay(&json!({ "hits": "nope" })).is_empty());
        assert!(parse_pixabay(&json!(null)).is_empty());
    }

    #[test]
    fn cache_is_fresh_for_a_day() {
        let dir = std::env::temp_dir().join(format!("myvibes-scene-cache-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = cache_file(&dir, " Forest ", 1, "en");
        assert_eq!(f, cache_file(&dir, "forest", 1, "en"));
        assert_ne!(f, cache_file(&dir, "forest", 2, "en"));
        assert_ne!(f, cache_file(&dir, "forest", 1, "fr"), "the same words in another language are another search");
        assert!(!fresh(&f, SystemTime::now()));
        std::fs::write(&f, "{}").unwrap();
        assert!(fresh(&f, SystemTime::now()));
        assert!(!fresh(&f, SystemTime::now() + Duration::from_secs(25 * 3600)));
    }
}
