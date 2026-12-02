//! Music library: folders, tracks, favorites, playlists (manual and smart), history, stats.
pub mod scan;
pub mod smart;

use crate::{AppState, CmdResult, db, err};
use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, State};

static SCANNING: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: i64,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<i64>,
    pub track_no: Option<i64>,
    pub disc_no: Option<i64>,
    pub duration: f64,
    pub codec: Option<String>,
    pub sample_rate: Option<i64>,
    pub bit_depth: Option<i64>,
    pub channels: Option<i64>,
    pub bitrate: Option<i64>,
    pub cover: Option<String>,
    pub missing: bool,
    pub favorite: bool,
    pub plays: i64,
    pub added_at: i64,
    /// Integrated loudness measured on the file as it is now (LUFS), if it was measured.
    pub loudness: Option<f64>,
    /// Highest sample measured (1.0 = full scale).
    pub peak: Option<f64>,
}

/// Number of columns in `TRACK_COLS`: what a query selects after them starts at this index.
pub const TRACK_N: usize = 23;

/// Columns matching `Track`, in order. `t` = tracks.
pub const TRACK_COLS: &str = "t.id, t.path, t.title, t.artist, t.album, t.album_artist, t.genre, t.year, t.track_no, t.disc_no,
    t.duration, t.codec, t.sample_rate, t.bit_depth, t.channels, t.bitrate, t.cover, t.missing,
    (f.track_id IS NOT NULL) AS favorite, (SELECT count(*) FROM plays p WHERE p.track_id = t.id) AS plays, t.added_at,
    CASE WHEN t.loudness_mtime = t.mtime THEN t.loudness END, CASE WHEN t.loudness_mtime = t.mtime THEN t.peak END";
pub const TRACK_FROM: &str = "FROM tracks t LEFT JOIN favorites f ON f.track_id = t.id";

pub fn track_from_row(r: &Row) -> rusqlite::Result<Track> {
    Ok(Track {
        id: r.get(0)?,
        path: r.get(1)?,
        title: r.get(2)?,
        artist: r.get(3)?,
        album: r.get(4)?,
        album_artist: r.get(5)?,
        genre: r.get(6)?,
        year: r.get(7)?,
        track_no: r.get(8)?,
        disc_no: r.get(9)?,
        duration: r.get(10)?,
        codec: r.get(11)?,
        sample_rate: r.get(12)?,
        bit_depth: r.get(13)?,
        channels: r.get(14)?,
        bitrate: r.get(15)?,
        cover: r.get(16)?,
        missing: r.get(17)?,
        favorite: r.get(18)?,
        plays: r.get(19)?,
        added_at: r.get(20)?,
        loudness: r.get(21)?,
        peak: r.get(22)?,
    })
}

fn query_tracks(c: &Connection, sql_tail: &str, args: &[&dyn rusqlite::ToSql]) -> rusqlite::Result<Vec<Track>> {
    let sql = format!("SELECT {TRACK_COLS} {TRACK_FROM} {sql_tail}");
    let mut st = c.prepare(&sql)?;
    st.query_map(args, track_from_row)?.collect()
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TrackFilter {
    pub query: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub favorites: bool,
    pub include_missing: bool,
}

// shortcut: the whole filtered list is sent at once (≈250 B/track); page it if libraries above ~50k tracks feel slow.
#[tauri::command]
pub async fn library_tracks(filter: TrackFilter, state: State<'_, AppState>) -> CmdResult<Vec<Track>> {
    let c = state.db.lock().map_err(err)?;
    let mut cond = vec!["1=1".to_string()];
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if !filter.include_missing {
        cond.push("t.missing = 0".into());
    }
    if let Some(q) = filter.query.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        for word in scan::fold(q).split_whitespace() {
            args.push(Box::new(format!("%{}%", word.replace('%', "\\%").replace('_', "\\_"))));
            cond.push(format!("t.search LIKE ?{} ESCAPE '\\'", args.len()));
        }
    }
    for (col, val) in [
        ("t.artist", &filter.artist),
        ("t.album", &filter.album),
        ("COALESCE(t.album_artist, t.artist)", &filter.album_artist),
        ("t.genre", &filter.genre),
    ] {
        if let Some(v) = val {
            args.push(Box::new(v.clone()));
            cond.push(format!("{col} = ?{}", args.len()));
        }
    }
    if filter.favorites {
        cond.push("f.track_id IS NOT NULL".into());
    }
    let tail = format!(
        "WHERE {} ORDER BY t.artist COLLATE NOCASE, t.album COLLATE NOCASE, t.disc_no, t.track_no, t.title COLLATE NOCASE",
        cond.join(" AND ")
    );
    let refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
    query_tracks(&c, &tail, &refs).map_err(err)
}

fn track_by_id(c: &Connection, id: i64) -> rusqlite::Result<Option<Track>> {
    Ok(query_tracks(c, "WHERE t.id = ?1", &[&id])?.pop())
}

/// One track as the library knows it now (the queue only carries what the engine needs to play).
#[tauri::command]
pub async fn library_track(id: i64, state: State<'_, AppState>) -> CmdResult<Option<Track>> {
    let c = state.db.lock().map_err(err)?;
    track_by_id(&c, id).map_err(err)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Album {
    album: String,
    artist: String,
    year: Option<i64>,
    cover: Option<String>,
    tracks: i64,
    duration: f64,
}

#[tauri::command]
pub async fn library_albums(state: State<'_, AppState>) -> CmdResult<Vec<Album>> {
    let c = state.db.lock().map_err(err)?;
    let mut st = c
        .prepare(
            "SELECT album, COALESCE(album_artist, artist) AS aa, max(year), max(cover), count(*), sum(duration)
             FROM tracks WHERE missing = 0 GROUP BY album, aa ORDER BY aa COLLATE NOCASE, max(year), album COLLATE NOCASE",
        )
        .map_err(err)?;
    let rows = st
        .query_map([], |r| {
            Ok(Album {
                album: r.get(0)?,
                artist: r.get(1)?,
                year: r.get(2)?,
                cover: r.get(3)?,
                tracks: r.get(4)?,
                duration: r.get(5)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    name: String,
    tracks: i64,
    albums: i64,
    cover: Option<String>,
}

#[tauri::command]
pub async fn library_groups(by: String, state: State<'_, AppState>) -> CmdResult<Vec<Group>> {
    // `by` is matched against a fixed list: never interpolate user text into SQL.
    let col = match by.as_str() {
        "artist" => "artist",
        "genre" => "genre",
        "year" => "year",
        _ => return Err("regroupement inconnu".into()),
    };
    let c = state.db.lock().map_err(err)?;
    let sql = format!(
        "SELECT CAST({col} AS TEXT), count(*), count(DISTINCT album), max(cover) FROM tracks
         WHERE missing = 0 AND {col} IS NOT NULL GROUP BY {col} ORDER BY {col} COLLATE NOCASE"
    );
    let mut st = c.prepare(&sql).map_err(err)?;
    let rows = st
        .query_map([], |r| Ok(Group { name: r.get(0)?, tracks: r.get(1)?, albums: r.get(2)?, cover: r.get(3)? }))
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

#[tauri::command]
pub async fn library_set_favorite(id: i64, on: bool, state: State<'_, AppState>) -> CmdResult<()> {
    let c = state.db.lock().map_err(err)?;
    if on {
        c.execute("INSERT OR IGNORE INTO favorites(track_id, added_at) VALUES (?1, ?2)", params![id, db::now()])
    } else {
        c.execute("DELETE FROM favorites WHERE track_id = ?1", [id])
    }
    .map_err(err)?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackPatch {
    title: String,
    artist: String,
    album: String,
    album_artist: Option<String>,
    genre: Option<String>,
    year: Option<i64>,
    track_no: Option<i64>,
    disc_no: Option<i64>,
}

/// Corrects metadata in the library only. The audio file itself is never modified.
#[tauri::command]
pub async fn library_update_track(id: i64, patch: TrackPatch, state: State<'_, AppState>) -> CmdResult<()> {
    let title = patch.title.trim();
    if title.is_empty() {
        return Err("Le titre ne peut pas être vide".into());
    }
    let c = state.db.lock().map_err(err)?;
    let clean = |s: Option<String>| s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let (album_artist, genre) = (clean(patch.album_artist), clean(patch.genre));
    let search = scan::fold(&format!(
        "{title} {} {} {} {}",
        patch.artist,
        patch.album,
        album_artist.as_deref().unwrap_or(""),
        genre.as_deref().unwrap_or("")
    ));
    c.execute(
        "UPDATE tracks SET title=?2, artist=?3, album=?4, album_artist=?5, genre=?6, year=?7, track_no=?8, disc_no=?9,
         search=?10, edited=1 WHERE id=?1",
        params![
            id,
            title,
            patch.artist.trim(),
            patch.album.trim(),
            album_artist,
            genre,
            patch.year,
            patch.track_no,
            patch.disc_no,
            search
        ],
    )
    .map_err(err)?;
    Ok(())
}

/// Duplicates = same artist and title (case and accents ignored) and durations within 2 s.
#[tauri::command]
pub async fn library_duplicates(state: State<'_, AppState>) -> CmdResult<Vec<Vec<Track>>> {
    let c = state.db.lock().map_err(err)?;
    let all = query_tracks(&c, "WHERE t.missing = 0", &[]).map_err(err)?;
    let mut groups: std::collections::HashMap<String, Vec<Track>> = Default::default();
    for t in all {
        groups.entry(format!("{}|{}", scan::fold(&t.artist), scan::fold(&t.title))).or_default().push(t);
    }
    let mut out = Vec::new();
    for (_, mut g) in groups {
        g.sort_by(|a, b| a.duration.total_cmp(&b.duration));
        let mut cluster: Vec<Track> = Vec::new();
        for t in g {
            if cluster.last().is_some_and(|l| (t.duration - l.duration).abs() > 2.0) {
                if cluster.len() > 1 {
                    out.push(std::mem::take(&mut cluster));
                } else {
                    cluster.clear();
                }
            }
            cluster.push(t);
        }
        if cluster.len() > 1 {
            out.push(cluster);
        }
    }
    Ok(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    id: i64,
    path: String,
    tracks: i64,
    exists: bool,
}

#[tauri::command]
pub async fn library_folders(state: State<'_, AppState>) -> CmdResult<Vec<Folder>> {
    let c = state.db.lock().map_err(err)?;
    let mut st = c
        .prepare("SELECT f.id, f.path, (SELECT count(*) FROM tracks t WHERE t.folder_id = f.id AND t.missing = 0) FROM folders f ORDER BY f.path")
        .map_err(err)?;
    let rows = st
        .query_map([], |r| {
            let path: String = r.get(1)?;
            Ok(Folder { id: r.get(0)?, exists: PathBuf::from(&path).is_dir(), path, tracks: r.get(2)? })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

#[tauri::command]
pub async fn library_add_folder(path: String, app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    let p = PathBuf::from(&path);
    if !p.is_dir() {
        return Err("Ce dossier n'existe pas".into());
    }
    {
        let c = state.db.lock().map_err(err)?;
        register_folder(&c, &p).map_err(err)?;
    }
    start_scan(app);
    Ok(())
}

/// Registers a library folder without overlaps, so no file is ever indexed twice: a folder inside
/// an existing one reuses it; a folder containing existing ones absorbs them (their tracks move
/// to it in the database, nothing changes on disk).
pub fn register_folder(c: &Connection, path: &Path) -> rusqlite::Result<i64> {
    let norm = |p: &str| p.replace('/', "\\").to_lowercase().trim_end_matches('\\').to_string();
    // "C:\Music" contains "C:\Music\Rock" but not "C:\Music2".
    let inside = |child: &str, parent: &str| child == parent || child.starts_with(&format!("{parent}\\"));
    let new = norm(&path.display().to_string());
    let tx = c.unchecked_transaction()?;
    let folders: Vec<(i64, String)> = tx
        .prepare("SELECT id, path FROM folders")?
        .query_map([], |r| Ok((r.get(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<_, _>>()?;
    if let Some((id, _)) = folders.iter().find(|(_, p)| inside(&new, &norm(p))) {
        return Ok(*id);
    }
    tx.execute("INSERT INTO folders(path, added_at) VALUES (?1, ?2)", params![path.display().to_string(), db::now()])?;
    let id = tx.last_insert_rowid();
    for (child, _) in folders.iter().filter(|(_, p)| inside(&norm(p), &new)) {
        tx.execute("UPDATE tracks SET folder_id = ?1 WHERE folder_id = ?2", params![id, child])?;
        tx.execute("DELETE FROM folders WHERE id = ?1", [child])?;
    }
    tx.commit()?;
    Ok(id)
}

/// Forgets a folder: its tracks leave the library. Files on disk are not touched.
#[tauri::command]
pub async fn library_remove_folder(id: i64, app: AppHandle, state: State<'_, AppState>) -> CmdResult<()> {
    let c = state.db.lock().map_err(err)?;
    c.execute("DELETE FROM folders WHERE id = ?1", [id]).map_err(err)?;
    // Their tracks are gone, and their ids may be given to other files later: the measures held
    // in memory for the audio thread are read again.
    state.gains.load(&c).map_err(err)?;
    let _ = app.emit("library://changed", ());
    Ok(())
}

#[tauri::command]
pub async fn library_scan(app: AppHandle) -> CmdResult<bool> {
    Ok(start_scan(app))
}

/// Starts a background scan unless one is already running. Returns false if one was running.
pub fn start_scan(app: AppHandle) -> bool {
    if SCANNING.swap(true, Ordering::SeqCst) {
        return false;
    }
    std::thread::Builder::new()
        .name("library-scan".into())
        .spawn(move || {
            let state = app.state::<AppState>();
            let covers = state.data_dir.join("covers");
            let result = db::open(&state.data_dir.join("myvibes.db")).and_then(|mut c| {
                let folders: Vec<(i64, PathBuf)> = {
                    let mut st = c.prepare("SELECT id, path FROM folders")?;
                    st.query_map([], |r| Ok((r.get(0)?, PathBuf::from(r.get::<_, String>(1)?))))?.collect::<Result<_, _>>()?
                };
                let _ = app.emit("library://scan", scan::ScanProgress { done: 0, total: 0, current: String::new() });
                Ok(scan::scan(&mut c, &covers, &folders, &|p| {
                    let _ = app.emit("library://scan", p);
                }))
            });
            match result {
                Ok(report) => {
                    log::info!(
                        "scan: {} files, +{} ~{} moved {} missing {} errors {}",
                        report.scanned,
                        report.added,
                        report.updated,
                        report.moved,
                        report.missing,
                        report.errors.len()
                    );
                    for e in report.errors.iter().take(20) {
                        log::warn!("scan: {e}");
                    }
                    let _ = app.emit("library://scanned", report);
                }
                Err(e) => log::error!("scan failed: {e}"),
            }
            SCANNING.store(false, Ordering::SeqCst);
            let _ = app.emit("library://changed", ());
            // New or changed files: measured and completed in their own background threads,
            // each only if the user switched it on.
            crate::loudness::start(app.clone());
            crate::enrich::start(app);
        })
        .map(|_| true)
        .unwrap_or_else(|_| {
            SCANNING.store(false, Ordering::SeqCst);
            false
        })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Play {
    played_at: i64,
    listened: f64,
    track: Track,
}

#[tauri::command]
pub async fn library_history(limit: i64, state: State<'_, AppState>) -> CmdResult<Vec<Play>> {
    let c = state.db.lock().map_err(err)?;
    let sql = format!(
        "SELECT {TRACK_COLS}, p.played_at, p.listened FROM plays p JOIN tracks t ON t.id = p.track_id
         LEFT JOIN favorites f ON f.track_id = t.id ORDER BY p.played_at DESC LIMIT ?1"
    );
    let mut st = c.prepare(&sql).map_err(err)?;
    let rows = st
        .query_map([limit.clamp(1, 1000)], |r| {
            Ok(Play { track: track_from_row(r)?, played_at: r.get(TRACK_N)?, listened: r.get(TRACK_N + 1)? })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    plays: i64,
    listened: f64,
    top_tracks: Vec<(Track, i64)>,
    top_artists: Vec<(String, i64, f64)>,
    /// (bucket label, seconds listened), oldest first.
    timeline: Vec<(String, f64)>,
    library_tracks: i64,
    library_duration: f64,
}

/// period: "day" | "week" | "month" | "year" | "all"
#[tauri::command]
pub async fn library_stats(period: String, state: State<'_, AppState>) -> CmdResult<Stats> {
    let (since, bucket) = match period.as_str() {
        "day" => (db::now() - 86_400, "%H h"),
        "week" => (db::now() - 7 * 86_400, "%d/%m"),
        "month" => (db::now() - 30 * 86_400, "%d/%m"),
        "year" => (db::now() - 365 * 86_400, "%m/%Y"),
        _ => (0, "%Y"),
    };
    let c = state.db.lock().map_err(err)?;
    let (plays, listened): (i64, f64) = c
        .query_row("SELECT count(*), COALESCE(sum(listened), 0) FROM plays WHERE played_at >= ?1", [since], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .map_err(err)?;
    let sql = format!(
        "SELECT {TRACK_COLS}, x.n FROM (SELECT track_id, count(*) n FROM plays WHERE played_at >= ?1 GROUP BY track_id
         ORDER BY n DESC LIMIT 10) x JOIN tracks t ON t.id = x.track_id LEFT JOIN favorites f ON f.track_id = t.id ORDER BY x.n DESC"
    );
    let mut st = c.prepare(&sql).map_err(err)?;
    let top_tracks = st
        .query_map([since], |r| Ok((track_from_row(r)?, r.get(TRACK_N)?)))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let mut st = c
        .prepare(
            "SELECT t.artist, count(*), sum(p.listened) FROM plays p JOIN tracks t ON t.id = p.track_id
             WHERE p.played_at >= ?1 GROUP BY t.artist ORDER BY count(*) DESC LIMIT 10",
        )
        .map_err(err)?;
    let top_artists =
        st.query_map([since], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    let mut st = c
        .prepare(
            "SELECT strftime(?2, played_at, 'unixepoch', 'localtime') b, sum(listened) FROM plays
             WHERE played_at >= ?1 GROUP BY b ORDER BY min(played_at)",
        )
        .map_err(err)?;
    let timeline = st
        .query_map(params![since, bucket], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let (library_tracks, library_duration) = c
        .query_row("SELECT count(*), COALESCE(sum(duration), 0) FROM tracks WHERE missing = 0", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .map_err(err)?;
    Ok(Stats { plays, listened, top_tracks, top_artists, timeline, library_tracks, library_duration })
}

// ---------------------------------------------------------------- playlists

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    id: i64,
    name: String,
    smart: Option<smart::Rules>,
    tracks: i64,
    duration: f64,
    cover: Option<String>,
}

#[tauri::command]
pub async fn playlist_list(state: State<'_, AppState>) -> CmdResult<Vec<Playlist>> {
    let c = state.db.lock().map_err(err)?;
    let mut st = c
        .prepare(
            "SELECT p.id, p.name, p.rules, count(t.id), COALESCE(sum(t.duration), 0), max(t.cover)
             FROM playlists p LEFT JOIN playlist_tracks pt ON pt.playlist_id = p.id LEFT JOIN tracks t ON t.id = pt.track_id
             GROUP BY p.id ORDER BY p.name COLLATE NOCASE",
        )
        .map_err(err)?;
    let rows = st
        .query_map([], |r| {
            let rules: Option<String> = r.get(2)?;
            Ok(Playlist {
                id: r.get(0)?,
                name: r.get(1)?,
                smart: rules.and_then(|s| serde_json::from_str(&s).ok()),
                tracks: r.get(3)?,
                duration: r.get(4)?,
                cover: r.get(5)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

#[tauri::command]
pub async fn playlist_create(name: String, rules: Option<smart::Rules>, state: State<'_, AppState>) -> CmdResult<i64> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Donnez un nom à la playlist".into());
    }
    if let Some(r) = &rules {
        r.validate()?;
    }
    let c = state.db.lock().map_err(err)?;
    let rules = rules.map(|r| serde_json::to_string(&r)).transpose().map_err(err)?;
    c.execute("INSERT INTO playlists(name, rules, created_at) VALUES (?1, ?2, ?3)", params![name, rules, db::now()])
        .map_err(err)?;
    Ok(c.last_insert_rowid())
}

#[tauri::command]
pub async fn playlist_update(id: i64, name: String, rules: Option<smart::Rules>, state: State<'_, AppState>) -> CmdResult<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Donnez un nom à la playlist".into());
    }
    if let Some(r) = &rules {
        r.validate()?;
    }
    let c = state.db.lock().map_err(err)?;
    let rules = rules.map(|r| serde_json::to_string(&r)).transpose().map_err(err)?;
    c.execute("UPDATE playlists SET name = ?2, rules = ?3 WHERE id = ?1", params![id, name, rules]).map_err(err)?;
    Ok(())
}

#[tauri::command]
pub async fn playlist_delete(id: i64, state: State<'_, AppState>) -> CmdResult<()> {
    let c = state.db.lock().map_err(err)?;
    c.execute("DELETE FROM playlists WHERE id = ?1", [id]).map_err(err)?;
    Ok(())
}

#[tauri::command]
pub async fn playlist_tracks(id: i64, state: State<'_, AppState>) -> CmdResult<Vec<Track>> {
    let c = state.db.lock().map_err(err)?;
    let rules: Option<String> = c.query_row("SELECT rules FROM playlists WHERE id = ?1", [id], |r| r.get(0)).map_err(err)?;
    if let Some(rules) = rules {
        let rules: smart::Rules = serde_json::from_str(&rules).map_err(err)?;
        let (tail, args) = rules.to_sql()?;
        let refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
        return query_tracks(&c, &tail, &refs).map_err(err);
    }
    query_tracks(&c, "JOIN playlist_tracks pt ON pt.track_id = t.id WHERE pt.playlist_id = ?1 ORDER BY pt.pos", &[&id])
        .map_err(err)
}

/// Adds tracks at the end of a manual playlist and returns how many entered it: a track already
/// in the playlist is left where it is, never added a second time.
#[tauri::command]
pub async fn playlist_add(id: i64, track_ids: Vec<i64>, state: State<'_, AppState>) -> CmdResult<usize> {
    let mut c = state.db.lock().map_err(err)?;
    add_to_playlist(&mut c, id, &track_ids)
}

fn add_to_playlist(c: &mut Connection, id: i64, track_ids: &[i64]) -> CmdResult<usize> {
    let tx = c.transaction().map_err(err)?;
    let rules: Option<String> = tx
        .query_row("SELECT rules FROM playlists WHERE id = ?1", [id], |r| r.get(0))
        .map_err(|_| "Cette playlist n'existe plus".to_string())?;
    if rules.is_some() {
        return Err("Une playlist intelligente se remplit d'après ses règles".into());
    }
    let mut pos: i64 = tx
        .query_row("SELECT COALESCE(max(pos) + 1, 0) FROM playlist_tracks WHERE playlist_id = ?1", [id], |r| r.get(0))
        .map_err(err)?;
    let mut added = 0;
    for t in track_ids {
        let known: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM tracks WHERE id = ?1)", [t], |r| r.get(0)).map_err(err)?;
        if !known {
            return Err("Ce morceau n'est plus dans la bibliothèque".into());
        }
        let entered = tx
            .execute(
                "INSERT INTO playlist_tracks(playlist_id, track_id, pos) SELECT ?1, ?2, ?3
                 WHERE NOT EXISTS (SELECT 1 FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2)",
                params![id, t, pos],
            )
            .map_err(err)?;
        added += entered;
        pos += entered as i64;
    }
    tx.commit().map_err(err)?;
    Ok(added)
}

/// Rewrites the order of a manual playlist (used for remove and reorder).
#[tauri::command]
pub async fn playlist_set_order(id: i64, track_ids: Vec<i64>, state: State<'_, AppState>) -> CmdResult<()> {
    let mut c = state.db.lock().map_err(err)?;
    let tx = c.transaction().map_err(err)?;
    tx.execute("DELETE FROM playlist_tracks WHERE playlist_id = ?1", [id]).map_err(err)?;
    for (i, t) in track_ids.iter().enumerate() {
        tx.execute("INSERT INTO playlist_tracks(playlist_id, track_id, pos) VALUES (?1, ?2, ?3)", params![id, t, i as i64])
            .map_err(err)?;
    }
    tx.commit().map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A database with `n` tracks (ids 1..=n) and one manual playlist (id 1).
    fn db(n: i64) -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        for i in 1..=n {
            c.execute(
                "INSERT INTO tracks(id, path, size, mtime, title, artist, album, added_at) VALUES (?1, ?2, 1, 1, 't', 'a', 'b', 0)",
                params![i, format!("C:\\m\\{i}.flac")],
            )
            .unwrap();
        }
        c.execute("INSERT INTO playlists(id, name, created_at) VALUES (1, 'P', 0)", []).unwrap();
        c
    }

    fn order(c: &Connection) -> Vec<(i64, i64)> {
        c.prepare("SELECT track_id, pos FROM playlist_tracks WHERE playlist_id = 1 ORDER BY pos")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    #[test]
    fn a_track_enters_a_playlist_only_once() {
        let mut c = db(3);
        assert_eq!(add_to_playlist(&mut c, 1, &[1, 2]).unwrap(), 2);
        // 2 is already there, 3 is asked twice: one new entry, placed after the others.
        assert_eq!(add_to_playlist(&mut c, 1, &[2, 3, 3]).unwrap(), 1);
        assert_eq!(order(&c), [(1, 0), (2, 1), (3, 2)]);
        assert_eq!(add_to_playlist(&mut c, 1, &[1, 2, 3]).unwrap(), 0);
    }

    #[test]
    fn tracks_are_refused_where_they_cannot_go() {
        let mut c = db(1);
        c.execute("INSERT INTO playlists(id, name, rules, created_at) VALUES (2, 'S', '{}', 0)", []).unwrap();
        assert!(add_to_playlist(&mut c, 2, &[1]).is_err(), "a smart playlist is filled by its rules");
        assert!(add_to_playlist(&mut c, 9, &[1]).is_err(), "unknown playlist");
        assert!(add_to_playlist(&mut c, 1, &[42]).is_err(), "unknown track");
        assert!(order(&c).is_empty(), "a refused request leaves nothing behind");
    }

    #[test]
    fn one_track_is_found_by_its_id() {
        let c = db(2);
        c.execute("INSERT INTO favorites(track_id, added_at) VALUES (2, 0)", []).unwrap();
        assert!(track_by_id(&c, 2).unwrap().is_some_and(|t| t.favorite && t.id == 2));
        assert!(track_by_id(&c, 1).unwrap().is_some_and(|t| !t.favorite));
        assert!(track_by_id(&c, 7).unwrap().is_none());
    }
}
