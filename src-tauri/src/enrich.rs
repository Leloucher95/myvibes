//! Completes what the files do not say (album, year, cover) from MusicBrainz and the Cover Art
//! Archive. Off until the user switches it on: the artist and the title of the incomplete tracks
//! are sent to those two services. Only empty fields are filled, in the database only (audio
//! files are never touched), and what was filled is noted so that it can be taken back.

use crate::library::scan::{self, UNKNOWN_ALBUM, UNKNOWN_ARTIST};
use crate::{AppState, CmdResult, db, err};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

const SETTING: &str = "library.enrich";
/// The application's name and version, nothing about the user: MusicBrainz turns away clients
/// that do not name themselves.
// MusicBrainz asks every client for a way to reach its author: the public repository.
const UA: &str = concat!("Myvibes/", env!("CARGO_PKG_VERSION"), " ( https://github.com/Leloucher95/myvibes )");
const SEARCH_URL: &str = "https://musicbrainz.org/ws/2/recording";
const MAX_COVER: u64 = 5 * 1024 * 1024;
/// MusicBrainz asks for one request per second at most.
const PACE: Duration = Duration::from_millis(1100);
/// MusicBrainz answers 503 now and then even at this pace: the same track is asked again after
/// these waits, and the run stops only when they are used up in a row.
const RETRY: [Duration; 3] = [Duration::from_secs(5), Duration::from_secs(15), Duration::from_secs(60)];

// ---------------------------------------------------------------- choosing a release

#[derive(Deserialize, Default)]
pub struct Search {
    #[serde(default)]
    recordings: Vec<Recording>,
}

#[derive(Deserialize)]
struct Recording {
    id: String,
    title: String,
    /// Milliseconds.
    length: Option<f64>,
    #[serde(rename = "artist-credit", default)]
    credit: Vec<Credit>,
    #[serde(default)]
    releases: Vec<Release>,
}

#[derive(Deserialize)]
struct Credit {
    name: String,
}

#[derive(Deserialize)]
struct Release {
    title: String,
    status: Option<String>,
    date: Option<String>,
    #[serde(rename = "artist-credit", default)]
    credit: Vec<Credit>,
    #[serde(rename = "release-group")]
    group: Option<Group>,
}

#[derive(Deserialize)]
struct Group {
    id: String,
    #[serde(rename = "primary-type")]
    primary: Option<String>,
    #[serde(rename = "secondary-types", default)]
    secondary: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub struct Found {
    /// MusicBrainz id of the recording.
    mbid: String,
    album: String,
    year: Option<i64>,
    /// MusicBrainz id of the release group, which the Cover Art Archive files covers under.
    group: String,
}

/// The part of an artist tag before "feat." and the like: the artist a release is filed under.
fn lead_artist(artist: &str) -> &str {
    // ASCII lowercase keeps byte offsets identical, so slicing `artist` stays valid.
    let lower = artist.to_ascii_lowercase();
    let cut = [" feat. ", " feat ", " ft. ", " ft ", " featuring "].iter().filter_map(|k| lower.find(k)).min();
    cut.map_or(artist, |i| &artist[..i]).trim()
}

fn valid_mbid(id: &str) -> bool {
    id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// The release a track most plausibly comes from, or None when nothing is sure enough. A search
/// by title and artist also returns covers, remixes and compilations: a result counts only if its
/// title and first artist are the track's, its length is within 3 s of the file's, and the release
/// is an official album, EP or single published under that same artist. Albums come before EPs
/// and singles; among equals, the earliest. `album` is the album the file itself names, if it
/// names one: then only a release of that very title counts, since its year and its cover would
/// otherwise be those of another record.
pub fn choose(artist: &str, title: &str, duration: f64, album: Option<&str>, found: &Search) -> Option<Found> {
    let same = |a: &str, b: &str| scan::fold(a.trim()) == scan::fold(b.trim());
    let ours = |credit: &[Credit]| credit.first().is_some_and(|c| same(&c.name, artist) || same(&c.name, lead_artist(artist)));
    let rank = |g: &Group| match g.primary.as_deref() {
        Some("Album") => Some(0),
        Some("EP") => Some(1),
        Some("Single") => Some(2),
        _ => None,
    };
    found
        .recordings
        .iter()
        .filter(|r| valid_mbid(&r.id) && same(&r.title, title) && ours(&r.credit))
        .filter(|r| duration > 0.0 && r.length.is_some_and(|ms| (ms / 1000.0 - duration).abs() <= 3.0))
        .flat_map(|r| r.releases.iter().map(move |rel| (r, rel)))
        .filter(|(_, rel)| rel.status.as_deref() == Some("Official") && ours(&rel.credit))
        .filter(|(_, rel)| !rel.title.trim().is_empty() && rel.title.len() <= 200)
        .filter(|(_, rel)| album.is_none_or(|named| same(&rel.title, named)))
        .filter_map(|(r, rel)| {
            let g = rel.group.as_ref().filter(|g| g.secondary.is_empty() && valid_mbid(&g.id))?;
            Some(((rank(g)?, rel.date.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| "9999".into())), r, rel, g))
        })
        .min_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, r, rel, g)| Found {
            mbid: r.id.clone(),
            album: rel.title.trim().to_string(),
            year: rel.date.as_deref().and_then(|d| d.get(..4)).and_then(|y| y.parse().ok()).filter(|y| (1000..=9999).contains(y)),
            group: g.id.clone(),
        })
}

// ---------------------------------------------------------------- network

/// The search sent to MusicBrainz (Lucene syntax): the title and the lead artist as exact phrases.
fn query_for(artist: &str, title: &str) -> String {
    let quote = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    format!("recording:\"{}\" AND artist:\"{}\" AND status:official", quote(title.trim()), quote(lead_artist(artist)))
}

/// Addresses a cover may be read from: the Cover Art Archive, which answers with a redirect to
/// the Internet Archive, where the pictures are stored. Checked before every hop.
pub fn cover_url_allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let plain = !host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    plain && (host == "coverartarchive.org" || host == "archive.org" || host.ends_with(".archive.org"))
}

/// The type of a picture from its first bytes; anything that is not a JPEG or a PNG is not kept.
pub fn image_mime(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else {
        None
    }
}

fn agent() -> ureq::Agent {
    // No redirect is followed blindly: each address is checked first (see `fetch_cover`).
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent(UA)
        .build()
        .into()
}

/// What stops a run: the network is down or the service is busy. The track is asked again later.
struct Later(String);

fn search(agent: &ureq::Agent, artist: &str, title: &str) -> Result<Search, Later> {
    let mut resp = agent
        .get(SEARCH_URL)
        .query("query", query_for(artist, title))
        .query("fmt", "json")
        .query("limit", "25")
        .call()
        .map_err(|e| Later(format!("MusicBrainz : {e}")))?;
    let status = resp.status().as_u16();
    let text = if status == 200 {
        resp.body_mut().read_to_string().map_err(|e| Later(format!("MusicBrainz : {e}")))?
    } else {
        String::new()
    };
    read_answer(status, &text)
}

/// What an answer means. A refusal of this one request (a title the search cannot take, an
/// address too long) will not change: no result, the next track is looked up. A busy or failing
/// service, or an answer that is not its usual JSON, concludes nothing: the run stops there and
/// the track is asked again later, instead of every track being marked as looked up for nothing.
fn read_answer(status: u16, body: &str) -> Result<Search, Later> {
    match status {
        200 => serde_json::from_str(body).map_err(|e| Later(format!("réponse de MusicBrainz illisible : {e}"))),
        429 | 500..=599 => Err(Later(format!("MusicBrainz a répondu {status}"))),
        _ => Ok(Search::default()),
    }
}

fn fetch_cover(agent: &ureq::Agent, group: &str) -> Result<Option<Vec<u8>>, String> {
    let mut url = format!("https://coverartarchive.org/release-group/{group}/front-500");
    for _ in 0..5 {
        if !cover_url_allowed(&url) {
            return Err("adresse de pochette refusée".into());
        }
        let mut resp = agent.get(&url).call().map_err(err)?;
        match resp.status().as_u16() {
            200 => {
                let mut data = Vec::new();
                resp.body_mut().as_reader().take(MAX_COVER + 1).read_to_end(&mut data).map_err(err)?;
                return Ok(Some(data).filter(|d| d.len() as u64 <= MAX_COVER && image_mime(d).is_some()));
            }
            301 | 302 | 303 | 307 | 308 => {
                url = resp.headers().get("location").and_then(|v| v.to_str().ok()).ok_or("redirection sans adresse")?.to_string();
            }
            404 => return Ok(None),
            s => return Err(format!("la Cover Art Archive a répondu {s}")),
        }
    }
    Err("trop de redirections".into())
}

// ---------------------------------------------------------------- database

/// Tracks worth a lookup: read from a file as it is (not corrected by the user), with a known
/// artist and length, something missing, and not looked up yet.
fn incomplete() -> String {
    format!(
        "missing = 0 AND edited = 0 AND enriched IS NULL AND duration > 0 AND artist != '{UNKNOWN_ARTIST}'
         AND (album = '{UNKNOWN_ALBUM}' OR year IS NULL OR cover IS NULL)"
    )
}

#[derive(Debug, PartialEq)]
struct Todo {
    id: i64,
    title: String,
    artist: String,
    /// The album the file names; None when it names none.
    album: Option<String>,
    duration: f64,
    has_cover: bool,
}

fn next_todo(c: &Connection) -> rusqlite::Result<Option<Todo>> {
    c.query_row(
        &format!(
            "SELECT id, title, artist, NULLIF(album, '{UNKNOWN_ALBUM}'), duration, cover IS NOT NULL FROM tracks
             WHERE {} ORDER BY id LIMIT 1",
            incomplete()
        ),
        [],
        |r| {
            Ok(Todo {
                id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration: r.get(4)?,
                has_cover: r.get(5)?,
            })
        },
    )
    .optional()
}

/// A transaction that takes the write lock at once: `fill` and `undo` come from two threads, and
/// each must see what the other committed, never a view taken before it.
fn writing(c: &Connection) -> rusqlite::Result<rusqlite::Transaction<'_>> {
    rusqlite::Transaction::new_unchecked(c, rusqlite::TransactionBehavior::Immediate)
}

/// Writes what was found into the fields that are still empty, notes which ones, and marks the
/// track as looked up. Returns the fields filled. A track the user corrected meanwhile is left
/// alone. So is everything once completion is switched off: a lookup may end after the user took
/// it all back, and its answer must then go nowhere.
fn fill(c: &Connection, id: i64, found: Option<&Found>, cover: Option<&str>) -> rusqlite::Result<Vec<&'static str>> {
    let tx = writing(c)?;
    let mut filled = Vec::new();
    if !enabled(&tx) {
        return Ok(filled);
    }
    if let Some(f) = found {
        let album = tx.execute(
            "UPDATE tracks SET album = ?2 WHERE id = ?1 AND edited = 0 AND album = ?3",
            params![id, f.album, UNKNOWN_ALBUM],
        )?;
        let year = match f.year {
            Some(y) => tx.execute("UPDATE tracks SET year = ?2 WHERE id = ?1 AND edited = 0 AND year IS NULL", params![id, y])?,
            None => 0,
        };
        let pic = match cover {
            Some(p) => {
                tx.execute("UPDATE tracks SET cover = ?2 WHERE id = ?1 AND edited = 0 AND cover IS NULL", params![id, p])?
            }
            None => 0,
        };
        filled.extend([("album", album), ("year", year), ("cover", pic)].iter().filter(|(_, n)| *n > 0).map(|(k, _)| *k));
        if album > 0 {
            scan::refresh_search(&tx, id)?;
        }
    }
    tx.execute(
        "UPDATE tracks SET enriched = ?2, mbid = ?3 WHERE id = ?1",
        params![id, filled.join(","), found.map(|f| &f.mbid)],
    )?;
    tx.commit()?;
    Ok(filled)
}

/// Takes back everything completion filled in (tracks the user corrected since keep their values).
/// Returns how many tracks were given back their empty fields.
fn undo(c: &Connection) -> rusqlite::Result<usize> {
    let has = |field: &str| format!("edited = 0 AND instr(',' || enriched || ',', ',{field},') > 0");
    let tx = writing(c)?;
    let albums: Vec<i64> = tx
        .prepare(&format!("SELECT id FROM tracks WHERE {}", has("album")))?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let restored: i64 = tx.query_row("SELECT count(*) FROM tracks WHERE edited = 0 AND enriched != ''", [], |r| r.get(0))?;
    tx.execute(&format!("UPDATE tracks SET album = ?1 WHERE {}", has("album")), [UNKNOWN_ALBUM])?;
    tx.execute(&format!("UPDATE tracks SET year = NULL WHERE {}", has("year")), [])?;
    tx.execute(&format!("UPDATE tracks SET cover = NULL WHERE {}", has("cover")), [])?;
    tx.execute("UPDATE tracks SET enriched = NULL, mbid = NULL WHERE enriched IS NOT NULL", [])?;
    for id in albums {
        scan::refresh_search(&tx, id)?;
    }
    tx.commit()?;
    Ok(restored as usize)
}

// ---------------------------------------------------------------- background run

static RUNNING: AtomicBool = AtomicBool::new(false);

fn enabled(c: &Connection) -> bool {
    db::get_setting(c, SETTING).as_deref() == Some("1")
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    enabled: bool,
    running: bool,
    /// Incomplete tracks not looked up yet.
    pending: i64,
    /// Tracks looked up, whatever the result.
    looked_up: i64,
    /// Tracks where at least one field was filled.
    completed: i64,
}

fn status(c: &Connection) -> rusqlite::Result<Status> {
    let count = |cond: &str| c.query_row(&format!("SELECT count(*) FROM tracks WHERE {cond}"), [], |r| r.get(0));
    Ok(Status {
        enabled: enabled(c),
        running: RUNNING.load(Ordering::SeqCst),
        pending: count(&incomplete())?,
        looked_up: count("enriched IS NOT NULL")?,
        completed: count("enriched != ''")?,
    })
}

fn run(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let c = db::open(&state.data_dir.join("myvibes.db")).map_err(err)?;
    let covers = state.data_dir.join("covers");
    let agent = agent();
    let mut unseen = 0; // completed tracks the interface has not been told about yet
    let mut failures = 0; // busy answers in a row
    let outcome = (|| {
        while enabled(&c) {
            let Some(t) = next_todo(&c).map_err(err)? else { break };
            let found = match search(&agent, &t.artist, &t.title) {
                Ok(found) => found,
                Err(Later(why)) => {
                    let Some(wait) = RETRY.get(failures) else { return Err(why) };
                    failures += 1;
                    log::info!("enrich: {why}, asking again in {} s", wait.as_secs());
                    std::thread::sleep(*wait);
                    continue;
                }
            };
            failures = 0;
            let chosen = choose(&t.artist, &t.title, t.duration, t.album.as_deref(), &found);
            // A cover that cannot be fetched does not hold the rest back.
            let cover = chosen.as_ref().filter(|_| !t.has_cover).and_then(|f| match fetch_cover(&agent, &f.group) {
                Ok(data) => data.and_then(|d| scan::save_cover(&covers, &d, image_mime(&d))),
                Err(e) => {
                    log::warn!("enrich: cover of {}: {e}", f.group);
                    None
                }
            });
            if !fill(&c, t.id, chosen.as_ref(), cover.as_deref()).map_err(err)?.is_empty() {
                unseen += 1;
            }
            if unseen >= 20 {
                unseen = 0;
                let _ = app.emit("library://changed", ());
            }
            let _ = app.emit("enrich://progress", status(&c).map_err(err)?);
            std::thread::sleep(PACE);
        }
        Ok(())
    })();
    if unseen > 0 {
        let _ = app.emit("library://changed", ());
    }
    outcome
}

/// Looks up the incomplete tracks one at a time. Does nothing while completion is off or a run is
/// already going. Returns whether a run was started.
pub fn start(app: AppHandle) -> bool {
    let on = app.state::<AppState>().db.lock().map(|c| enabled(&c)).unwrap_or(false);
    if !on || RUNNING.swap(true, Ordering::SeqCst) {
        return false;
    }
    let spawned = std::thread::Builder::new().name("enrich".into()).spawn(move || {
        if let Err(e) = run(&app) {
            log::warn!("enrich: stopped for now: {e}");
        }
        RUNNING.store(false, Ordering::SeqCst);
        if let Ok(s) = app.state::<AppState>().db.lock().map_err(err).and_then(|c| status(&c).map_err(err)) {
            let _ = app.emit("enrich://progress", s);
        }
    });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::SeqCst);
    }
    spawned.is_ok()
}

#[tauri::command]
pub async fn enrich_status(state: State<'_, AppState>) -> CmdResult<Status> {
    let c = state.db.lock().map_err(err)?;
    status(&c).map_err(err)
}

/// Switches completion on or off. On: the incomplete tracks are looked up in the background.
#[tauri::command]
pub async fn enrich_set(on: bool, app: AppHandle, state: State<'_, AppState>) -> CmdResult<Status> {
    {
        let c = state.db.lock().map_err(err)?;
        db::set_setting(&c, SETTING, if on { "1" } else { "0" }).map_err(err)?;
    }
    if on {
        start(app);
    }
    let c = state.db.lock().map_err(err)?;
    status(&c).map_err(err)
}

/// Switches completion off and takes back everything it filled in.
#[tauri::command]
pub async fn enrich_undo(app: AppHandle, state: State<'_, AppState>) -> CmdResult<usize> {
    let restored = {
        let c = state.db.lock().map_err(err)?;
        db::set_setting(&c, SETTING, "0").map_err(err)?;
        undo(&c).map_err(err)?
    };
    let _ = app.emit("library://changed", ());
    Ok(restored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const RAM: &str = "aa997ea0-2936-40bd-884d-3af8a0e064dc";
    const SINGLE: &str = "9b7ce16c-8310-4cc5-aad5-09893a5a8297";

    /// Shaped like a real answer to a search for one well-known song: the best scored results
    /// are a cover by another band, a compilation and a remix; the album comes far behind.
    fn answer() -> Search {
        let credit = |names: &[&str]| json!(names.iter().map(|n| json!({ "name": n })).collect::<Vec<_>>());
        let release =
            |title: &str, status: &str, date: Option<&str>, by: &[&str], group: &str, kind: &str, secondary: &[&str]| {
                json!({ "title": title, "status": status, "date": date, "artist-credit": credit(by),
                    "release-group": { "id": group, "primary-type": kind, "secondary-types": secondary } })
            };
        let other = "ecda4e2b-d6c7-4e28-9b9d-92621ac8cbe4";
        serde_json::from_value(json!({ "count": 5, "recordings": [
            { "id": "345e4a72-46b4-48ba-8541-27c6b23c3b8c", "score": 100, "title": "Get Lucky", "length": 237000,
              "artist-credit": credit(&["Daft Punk"]),
              "releases": [release("Undercover, Vol. 2", "Official", None, &["The Infamous Stringdusters"], other, "EP", &[])] },
            { "id": "6e3be8e1-0c63-4fb9-8e7b-9ca536857758", "score": 100, "title": "Get Lucky", "length": null,
              "artist-credit": credit(&["Daft Punk"]),
              "releases": [release("Sans durée", "Official", Some("2015"), &["Daft Punk"], other, "Album", &[])] },
            { "id": "11111111-2222-3333-4444-555555555555", "score": 90, "title": "Get Lucky (WBBL remix)", "length": 248000,
              "artist-credit": credit(&["Daft Punk"]),
              "releases": [release("Freebies", "Official", Some("2015-07-31"), &["Daft Punk"], other, "Album", &[])] },
            { "id": "22222222-2222-3333-4444-555555555555", "score": 81, "title": "Get Lucky", "length": 248000,
              "artist-credit": credit(&["Daft Punk", "Pharrell Williams"]),
              "releases": [
                release("Hits de l'été", "Official", Some("2013-06-01"), &["Various Artists"], other, "Album", &["Compilation"]),
                release("Get Lucky", "Official", Some("2013-07-16"), &["Daft Punk"], SINGLE, "Single", &[]),
                release("Get Lucky (radio edit)", "Official", Some("2013-04-19"), &["Daft Punk"], SINGLE, "Single", &[]),
                release("Get Lucky (promo)", "Promotion", Some("2013-04-01"), &["Daft Punk"], SINGLE, "Single", &[]) ] },
            { "id": "33333333-2222-3333-4444-555555555555", "score": 72, "title": "Get Lucky", "length": 369000,
              "artist-credit": credit(&["Daft Punk", "Pharrell Williams", "Nile Rodgers"]),
              "releases": [
                release("Random Access Memories", "Official", Some("2023-05-12"), &["Daft Punk"], RAM, "Album", &[]),
                release("Random Access Memories", "Official", Some("2013-05-21"), &["Daft Punk"], RAM, "Album", &[]),
                release("Get Lucky", "Official", Some("2013-04-19"), &["Daft Punk"], SINGLE, "Single", &[]) ] }
        ]}))
        .unwrap()
    }

    #[test]
    fn the_length_of_the_file_tells_the_album_version_from_the_single() {
        let a = answer();
        let album = choose("Daft Punk", "Get Lucky", 369.4, None, &a).unwrap();
        assert_eq!((album.album.as_str(), album.year, album.group.as_str()), ("Random Access Memories", Some(2013), RAM));
        let single = choose("Daft Punk", "get lucky", 248.2, None, &a).unwrap();
        assert_eq!((single.album.as_str(), single.year, single.group.as_str()), ("Get Lucky (radio edit)", Some(2013), SINGLE));
        assert_eq!(
            choose("Daft Punk feat. Pharrell Williams", "Get Lucky", 369.0, None, &a).map(|f| f.group),
            Some(RAM.to_string())
        );
    }

    #[test]
    fn nothing_is_chosen_when_nothing_is_sure() {
        let a = answer();
        assert_eq!(choose("Daft Punk", "Get Lucky", 237.0, None, &a), None, "that length only exists as a cover by another band");
        assert_eq!(choose("Daft Punk", "Get Lucky", 300.0, None, &a), None, "no recording of that length");
        assert_eq!(choose("Daft Punk", "Get Lucky", 0.0, None, &a), None, "length unknown");
        assert_eq!(choose("Quelqu'un d'autre", "Get Lucky", 369.0, None, &a), None, "another artist");
        assert_eq!(choose("Daft Punk", "Get Lucky (live)", 369.0, None, &a), None, "another title");
        assert_eq!(choose("Daft Punk", "Get Lucky", 369.0, None, &Search::default()), None);
        assert_eq!(serde_json::from_str::<Search>("{}").unwrap().recordings.len(), 0);
    }

    #[test]
    fn a_file_that_names_its_album_takes_from_that_album_only() {
        let a = answer();
        assert_eq!(
            choose("Daft Punk", "Get Lucky", 369.0, Some("random access memories"), &a).map(|f| (f.album, f.year)),
            Some(("Random Access Memories".into(), Some(2013)))
        );
        assert_eq!(choose("Daft Punk", "Get Lucky", 369.0, Some("Best of Daft Punk"), &a), None, "another album");
        // As long as the single, but filed under the album: the single's year and cover are not this file's.
        assert_eq!(choose("Daft Punk", "Get Lucky", 248.0, Some("Random Access Memories"), &a), None);
    }

    #[test]
    fn an_answer_is_a_result_a_dead_end_or_a_reason_to_come_back_later() {
        let ok = |status, body: &str| read_answer(status, body).map(|s| s.recordings.len()).map_err(|_| ());
        assert_eq!(ok(200, r#"{"recordings":[]}"#), Ok(0));
        assert_eq!(ok(200, r#"{"count":0}"#), Ok(0));
        // What this one title gets will not change: no result, and the next track is looked up.
        for status in [400, 404, 414] {
            assert_eq!(ok(status, ""), Ok(0), "{status}");
        }
        // Busy, down, or answering something else than its usual JSON: nothing is concluded.
        assert_eq!(ok(200, "<html>maintenance</html>"), Err(()));
        for status in [429, 500, 502, 503] {
            assert_eq!(ok(status, r#"{"error":"busy"}"#), Err(()), "{status}");
        }
    }

    #[test]
    fn the_search_quotes_what_it_sends() {
        assert_eq!(
            query_for("AC/DC feat. Quelqu'un", "Say \"Hi\" \\ bye"),
            r#"recording:"Say \"Hi\" \\ bye" AND artist:"AC/DC" AND status:official"#
        );
        assert_eq!(lead_artist("Simon & Garfunkel"), "Simon & Garfunkel");
        assert_eq!(lead_artist("İbrahim KẞK Ft. X"), "İbrahim KẞK");
    }

    #[test]
    fn covers_come_from_the_two_archives_only() {
        for ok in [
            "https://coverartarchive.org/release-group/aa997ea0-2936-40bd-884d-3af8a0e064dc/front-500",
            "https://archive.org/download/mbid-x/mbid-x-1_thumb500.jpg",
            "https://dn721601.ca.archive.org/0/items/mbid-x/mbid-x-1_thumb500.jpg",
        ] {
            assert!(cover_url_allowed(ok), "{ok}");
        }
        for bad in [
            "http://archive.org/a.jpg",
            "https://archive.org.evil.example/a.jpg",
            "https://evil.example/archive.org/a.jpg",
            "https://archive.org@evil.example/a.jpg",
            "https://evil.example@x.archive.org/a.jpg",
            "https://archive.org:8443/a.jpg",
            "https://notarchive.org/a.jpg",
            "/relative/a.jpg",
            "https://",
        ] {
            assert!(!cover_url_allowed(bad), "{bad}");
        }
    }

    #[test]
    fn only_real_pictures_are_kept() {
        assert_eq!(image_mime(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0]), Some("image/jpeg"));
        assert_eq!(image_mime(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0]), Some("image/png"));
        assert_eq!(image_mime(b"<html>not found</html>"), None);
        assert_eq!(image_mime(&[]), None);
    }

    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        db::set_setting(&c, SETTING, "1").unwrap();
        let add = |id: i64, artist: &str, album: &str, year: Option<i64>, cover: Option<&str>, edited: bool| {
            c.execute(
                "INSERT INTO tracks(id, path, size, mtime, title, artist, album, year, cover, edited, duration, search, added_at)
                 VALUES (?1, ?2, 1, 1, 'Get Lucky', ?3, ?4, ?5, ?6, ?7, 369.0, 'old', 0)",
                params![id, format!("C:\\m\\{id}.flac"), artist, album, year, cover, edited],
            )
            .unwrap();
        };
        add(1, "Daft Punk", "Random Access Memories", Some(2013), Some("c.jpg"), false); // complete
        add(2, "Daft Punk", UNKNOWN_ALBUM, None, None, false); // everything missing
        add(3, "Daft Punk", UNKNOWN_ALBUM, None, None, true); // corrected by the user
        add(4, UNKNOWN_ARTIST, UNKNOWN_ALBUM, None, None, false); // nothing to search with
        add(5, "Daft Punk", "Random Access Memories", None, Some("mine.jpg"), false); // only the year is missing
        c
    }

    fn row(c: &Connection, id: i64) -> (String, Option<i64>, Option<String>, Option<String>) {
        c.query_row("SELECT album, year, cover, enriched FROM tracks WHERE id = ?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .unwrap()
    }

    #[test]
    fn only_empty_fields_of_untouched_tracks_are_filled_and_all_can_be_taken_back() {
        let c = db();
        let found = Found {
            mbid: "33333333-2222-3333-4444-555555555555".into(),
            album: "Random Access Memories".into(),
            year: Some(2013),
            group: RAM.into(),
        };

        let first = next_todo(&c).unwrap().unwrap();
        assert_eq!((first.id, first.has_cover, first.album.as_deref()), (2, false, None));
        assert_eq!(fill(&c, 2, Some(&found), Some("found.jpg")).unwrap(), ["album", "year", "cover"]);
        assert_eq!(
            row(&c, 2),
            ("Random Access Memories".into(), Some(2013), Some("found.jpg".into()), Some("album,year,cover".into()))
        );
        let search: String = c.query_row("SELECT search FROM tracks WHERE id = 2", [], |r| r.get(0)).unwrap();
        assert!(search.contains("random access memories"), "{search}");

        // 3 was corrected by the user and 4 has no artist: neither is ever looked up.
        let second = next_todo(&c).unwrap().unwrap();
        assert_eq!((second.id, second.has_cover, second.album.as_deref()), (5, true, Some("Random Access Memories")));
        assert_eq!(fill(&c, 5, Some(&found), None).unwrap(), ["year"]);
        assert_eq!(row(&c, 5), ("Random Access Memories".into(), Some(2013), Some("mine.jpg".into()), Some("year".into())));
        assert_eq!(next_todo(&c).unwrap(), None);

        // Nothing sure enough was found: looked up, nothing filled, not asked again.
        c.execute("UPDATE tracks SET enriched = NULL, year = NULL WHERE id = 5", []).unwrap();
        assert!(fill(&c, 5, None, None).unwrap().is_empty());
        assert_eq!(row(&c, 5).3.as_deref(), Some(""));
        assert_eq!(next_todo(&c).unwrap(), None);

        // Everything is taken back: each track gets its empty fields again, and nothing else moves.
        c.execute("UPDATE tracks SET enriched = 'year', year = 2013 WHERE id = 5", []).unwrap();
        assert_eq!(undo(&c).unwrap(), 2);
        assert_eq!(row(&c, 2), (UNKNOWN_ALBUM.into(), None, None, None));
        assert_eq!(row(&c, 5), ("Random Access Memories".into(), None, Some("mine.jpg".into()), None));
        assert_eq!(row(&c, 1), ("Random Access Memories".into(), Some(2013), Some("c.jpg".into()), None));
    }

    /// « Retirer » while a lookup is on its way: its answer arrives after everything was taken back.
    #[test]
    fn a_lookup_that_ends_after_completion_was_switched_off_writes_nothing() {
        let c = db();
        let found = Found {
            mbid: "33333333-2222-3333-4444-555555555555".into(),
            album: "Random Access Memories".into(),
            year: Some(2013),
            group: RAM.into(),
        };
        db::set_setting(&c, SETTING, "0").unwrap();
        assert_eq!(undo(&c).unwrap(), 0);
        assert!(fill(&c, 2, Some(&found), Some("found.jpg")).unwrap().is_empty());
        assert_eq!(row(&c, 2), (UNKNOWN_ALBUM.into(), None, None, None), "not filled, and not marked as looked up");
    }

    #[test]
    fn a_track_corrected_after_completion_keeps_its_values() {
        let c = db();
        let found = Found {
            mbid: "33333333-2222-3333-4444-555555555555".into(),
            album: "Random Access Memories".into(),
            year: Some(2013),
            group: RAM.into(),
        };
        fill(&c, 2, Some(&found), None).unwrap();
        c.execute("UPDATE tracks SET album = 'RAM (édition 10 ans)', edited = 1 WHERE id = 2", []).unwrap();
        undo(&c).unwrap();
        assert_eq!(row(&c, 2), ("RAM (édition 10 ans)".into(), Some(2013), None, None));
        // Completion never writes over a track the user corrected, even if it was chosen before.
        assert!(fill(&c, 3, Some(&found), Some("x.jpg")).unwrap().is_empty());
        assert_eq!(row(&c, 3).0, UNKNOWN_ALBUM);
    }
}
