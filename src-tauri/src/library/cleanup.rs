//! Library clean-up: titles that say nothing ("AUD", "Track 01"), and duplicate files.
//! Nothing here guesses a title or removes a file on its own: it proposes, the user chooses.
use super::scan::{self, Meta};
use super::{TRACK_COLS, TRACK_FROM, TRACK_N, Track, query_tracks, track_from_row};
use crate::{AppState, CmdResult, db, err};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};

// ---------------------------------------------------------------- titles

/// What is left of a generic title once its numbering is taken away (case and accents folded).
const GENERIC: &[&str] = &[
    "aud",
    "audio",
    "track",
    "piste",
    "titre",
    "sans titre",
    "untitled",
    "unknown",
    "inconnu",
    "titre inconnu",
    "new recording",
];

/// "0007", or WhatsApp's "WA0007".
fn numbering(word: &str) -> bool {
    let digits = word.strip_prefix("wa").unwrap_or(word);
    !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
}

/// A title that names nothing: "AUD", "AUD-20240131-WA0007", "Track 01", "03", "".
/// A number of three digits or more alone is left alone: "1979" is a song.
pub fn is_generic(title: &str) -> bool {
    let folded = scan::fold(title);
    let words: Vec<&str> = folded.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let named: Vec<&str> = words.iter().copied().filter(|w| !numbering(w)).collect();
    if named.is_empty() {
        return words.iter().map(|w| w.len()).sum::<usize>() < 3 || words.iter().any(|w| w.starts_with("wa"));
    }
    GENERIC.contains(&named.join(" ").as_str())
}

/// What a file's own tags say, when they can be trusted.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Fix {
    pub title: String,
    pub artist: String,
    pub album: String,
}

/// The correction a file's tags allow: none when it has no title, or one that is generic too.
/// Artist and album stay as the library has them where the file names none.
pub fn propose(artist: &str, album: &str, tags: &Meta) -> Option<Fix> {
    if is_generic(&tags.title) {
        return None;
    }
    let or = |tag: &str, current: &str| if tag.is_empty() { current } else { tag }.to_string();
    Some(Fix { title: tags.title.clone(), artist: or(&tags.artist, artist), album: or(&tags.album, album) })
}

pub fn generic_titles(c: &Connection) -> rusqlite::Result<Vec<Track>> {
    let mut all = query_tracks(c, "WHERE t.missing = 0 ORDER BY t.path COLLATE NOCASE", &[])?;
    all.retain(|t| is_generic(&t.title));
    Ok(all)
}

/// One correction to write; `typed` when the user wrote the title (it then wins over the file).
pub struct Applied {
    pub id: i64,
    pub fix: Fix,
    pub typed: bool,
}

/// Writes corrections in the library only, after keeping what each track said before its first
/// correction (`title_fixes`). Files are not touched.
// shortcut: undo puts back the values of before the clean-up, also over an edit made since; keep a history per edit if that bites.
pub fn apply_titles(c: &mut Connection, fixes: &[Applied]) -> rusqlite::Result<usize> {
    let tx = c.transaction()?;
    let mut done = 0;
    for f in fixes {
        tx.execute(
            "INSERT OR IGNORE INTO title_fixes(track_id, title, artist, album, edited, fixed_at)
             SELECT id, title, artist, album, edited, ?2 FROM tracks WHERE id = ?1",
            params![f.id, db::now()],
        )?;
        let n = tx.execute(
            "UPDATE tracks SET title = ?2, artist = ?3, album = ?4, edited = (edited OR ?5) WHERE id = ?1",
            params![f.id, f.fix.title, f.fix.artist, f.fix.album, f.typed],
        )?;
        if n > 0 {
            scan::refresh_search(&tx, f.id)?;
            done += 1;
        }
    }
    tx.commit()?;
    Ok(done)
}

/// How many tracks `undo_titles` would put back.
pub fn undoable(c: &Connection) -> rusqlite::Result<i64> {
    c.query_row("SELECT count(*) FROM title_fixes", [], |r| r.get(0))
}

/// Puts back what every corrected track said before the clean-up.
pub fn undo_titles(c: &mut Connection) -> rusqlite::Result<usize> {
    let tx = c.transaction()?;
    let ids: Vec<i64> = tx.prepare("SELECT track_id FROM title_fixes")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    tx.execute(
        "UPDATE tracks SET (title, artist, album, edited) = (SELECT title, artist, album, edited FROM title_fixes WHERE track_id = tracks.id)
         WHERE id IN (SELECT track_id FROM title_fixes)",
        [],
    )?;
    for id in &ids {
        scan::refresh_search(&tx, *id)?;
    }
    tx.execute("DELETE FROM title_fixes", [])?;
    tx.commit()?;
    Ok(ids.len())
}

// ---------------------------------------------------------------- duplicates

/// Every present track with the size of its file.
pub fn load(c: &Connection) -> rusqlite::Result<Vec<(Track, i64)>> {
    let sql = format!("SELECT {TRACK_COLS}, t.size {TRACK_FROM} WHERE t.missing = 0 ORDER BY t.id");
    let mut st = c.prepare(&sql)?;
    st.query_map([], |r| Ok((track_from_row(r)?, r.get(TRACK_N)?)))?.collect()
}

/// Same artist and title (case and accents ignored) and durations within 2 s: indices of each set.
fn same_song(items: &[(Track, i64)]) -> Vec<Vec<usize>> {
    let mut by_name: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (i, (t, _)) in items.iter().enumerate() {
        by_name.entry((scan::fold(&t.artist), scan::fold(&t.title))).or_default().push(i);
    }
    let mut out = Vec::new();
    for mut g in by_name.into_values() {
        g.sort_by(|a, b| items[*a].0.duration.total_cmp(&items[*b].0.duration));
        let mut cluster: Vec<usize> = Vec::new();
        for i in g {
            if cluster.last().is_some_and(|l| items[i].0.duration - items[*l].0.duration > 2.0) {
                out.push(std::mem::take(&mut cluster));
            }
            cluster.push(i);
        }
        out.push(cluster);
    }
    out.retain(|c| c.len() > 1);
    out
}

/// The files worth reading: only two files of the same size can be the same bytes.
pub fn candidates(items: &[(Track, i64)]) -> Vec<usize> {
    let mut by_size: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    for (i, (_, size)) in items.iter().enumerate() {
        by_size.entry(*size).or_default().push(i);
    }
    by_size.into_values().filter(|g| g.len() > 1).flatten().collect()
}

/// SHA-256 of the whole file, in hexadecimal.
pub fn fingerprint(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DupTrack {
    pub track: Track,
    pub size: i64,
    /// Files of a group that carry the same number are the same bytes; None: no other file like it.
    pub copy: Option<u32>,
}

#[derive(Serialize, Debug)]
pub struct DupGroup {
    pub tracks: Vec<DupTrack>,
}

/// Groups the tracks tied by their metadata (`same_song`) or by an equal fingerprint (`prints`,
/// by track id). A file without fingerprint is never called identical to another.
pub fn group(items: Vec<(Track, i64)>, prints: &HashMap<i64, String>) -> Vec<DupGroup> {
    // Union-find over the indices of `items`.
    let mut parent: Vec<usize> = (0..items.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut ties = same_song(&items);
    let mut by_print: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, (t, _)) in items.iter().enumerate() {
        if let Some(p) = prints.get(&t.id) {
            by_print.entry(p).or_default().push(i);
        }
    }
    ties.extend(by_print.into_values());
    for tie in ties {
        for i in &tie[1..] {
            let (a, b) = (root(&mut parent, tie[0]), root(&mut parent, *i));
            parent[b.max(a)] = a.min(b);
        }
    }
    let mut groups: BTreeMap<usize, Vec<DupTrack>> = BTreeMap::new();
    for (i, (track, size)) in items.into_iter().enumerate() {
        groups.entry(root(&mut parent, i)).or_default().push(DupTrack { track, size, copy: None });
    }
    let mut out = Vec::new();
    for mut tracks in groups.into_values().filter(|g| g.len() > 1) {
        let mut sets: Vec<&String> = Vec::new();
        let print = |t: &DupTrack| prints.get(&t.track.id);
        let copies: Vec<Option<u32>> = tracks
            .iter()
            .map(|t| {
                let p = print(t).filter(|p| tracks.iter().filter(|o| print(o) == Some(p)).count() > 1)?;
                let n = sets.iter().position(|s| *s == p).unwrap_or_else(|| {
                    sets.push(p);
                    sets.len() - 1
                });
                Some(n as u32)
            })
            .collect();
        for (t, copy) in tracks.iter_mut().zip(copies) {
            t.copy = copy;
        }
        out.push(DupGroup { tracks });
    }
    out
}

/// Reads the candidate files (heavy: never on the UI thread, never under the database lock)
/// and groups the duplicates. `progress` gets (files read, files to read).
pub fn find(items: Vec<(Track, i64)>, progress: &dyn Fn(usize, usize)) -> Vec<DupGroup> {
    let todo = candidates(&items);
    let mut prints = HashMap::new();
    for (n, i) in todo.iter().enumerate() {
        let track = &items[*i].0;
        if let Ok(p) = fingerprint(Path::new(&track.path)) {
            prints.insert(track.id, p);
        }
        progress(n + 1, todo.len());
    }
    group(items, &prints)
}

// ---------------------------------------------------------------- recycle bin

/// Sends a file to the Windows recycle bin. Refused where there is no bin (removable or network
/// drive); if Windows cannot recycle after all, Windows itself asks before destroying anything.
pub fn recycle(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Component, Prefix};
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    use windows::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW,
        SHFileOperationW,
    };
    use windows::core::PCWSTR;
    const DRIVE_FIXED: u32 = 3;

    let letter = match path.components().next() {
        Some(Component::Prefix(p)) => match p.kind() {
            Prefix::Disk(l) | Prefix::VerbatimDisk(l) => Some(l as char),
            _ => None,
        },
        _ => None,
    };
    let no_bin = "Pas de corbeille sur ce disque : le fichier est laissé en place";
    let letter = letter.ok_or(no_bin)?;
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0, 0]).collect::<Vec<u16>>();
    let drive = wide(format!("{letter}:\\").as_ref());
    // SAFETY: `drive` is a NUL-terminated UTF-16 string that outlives the call.
    if unsafe { GetDriveTypeW(PCWSTR(drive.as_ptr())) } != DRIVE_FIXED {
        return Err(no_bin.into());
    }
    // The shell does not take the `\\?\` form; the list of paths ends with two NULs.
    let plain = path.display().to_string();
    let from = wide(plain.trim_start_matches("\\\\?\\").as_ref());
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_SILENT.0 | FOF_NOERRORUI.0 | FOF_WANTNUKEWARNING.0) as u16,
        ..Default::default()
    };
    // SAFETY: `op` and the string it points to live until the call returns.
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 || op.fAnyOperationsAborted.as_bool() || path.exists() {
        return Err(format!("Windows n'a pas mis le fichier à la corbeille (code {code})"));
    }
    Ok(())
}

#[derive(Serialize, Debug)]
pub struct TrashReport {
    pub trashed: usize,
    pub errors: Vec<String>,
}

/// Hands the files of these tracks to `bin` (the recycle bin). A track whose file left stays in
/// the library, flagged missing: its playlists, favourites and history are kept, and it comes
/// back at the next scan if the file is restored. The database is not held while `bin` works.
pub fn trash(db: &Mutex<Connection>, ids: &[i64], bin: &dyn Fn(&Path) -> Result<(), String>) -> Result<TrashReport, String> {
    let mut files: Vec<(i64, PathBuf)> = Vec::new();
    {
        let c = db.lock().map_err(err)?;
        for id in ids {
            let path: Option<String> =
                c.query_row("SELECT path FROM tracks WHERE id = ?1 AND missing = 0", [id], |r| r.get(0)).ok();
            files.extend(path.map(|p| (*id, PathBuf::from(p))));
        }
    }
    let mut report = TrashReport { trashed: 0, errors: Vec::new() };
    let mut gone = Vec::new();
    for (id, path) in files {
        match bin(&path) {
            Ok(()) => gone.push(id),
            Err(e) => report.errors.push(format!("{} : {e}", path.display())),
        }
    }
    let c = db.lock().map_err(err)?;
    for id in gone {
        report.trashed += c.execute("UPDATE tracks SET missing = 1 WHERE id = ?1", [id]).map_err(err)?;
    }
    Ok(report)
}

// ---------------------------------------------------------------- commands

#[derive(Serialize)]
pub struct TitleRow {
    track: Track,
    /// None: the file's tags are missing or doubtful, the user has to type the title.
    proposal: Option<Fix>,
}

#[derive(Serialize)]
pub struct Titles {
    rows: Vec<TitleRow>,
    undoable: i64,
}

fn tags_of(app: &AppHandle, track: &Track) -> Option<Fix> {
    let covers = app.state::<AppState>().data_dir.join("covers");
    scan::read_meta(Path::new(&track.path), &covers).ok().and_then(|m| propose(&track.artist, &track.album, &m))
}

/// The tracks whose title says nothing, each with what its file's tags propose.
#[tauri::command]
pub async fn cleanup_titles(app: AppHandle) -> CmdResult<Titles> {
    tauri::async_runtime::spawn_blocking(move || {
        let (tracks, undoable) = {
            let state = app.state::<AppState>();
            let c = state.db.lock().map_err(err)?;
            (generic_titles(&c).map_err(err)?, undoable(&c).map_err(err)?)
        };
        let rows = tracks.into_iter().map(|track| TitleRow { proposal: tags_of(&app, &track), track }).collect();
        Ok(Titles { rows, undoable })
    })
    .await
    .map_err(err)?
}

#[derive(Deserialize)]
pub struct TitleRequest {
    id: i64,
    /// Typed by the user; None: take what the file's tags say (read again here, never sent by the interface).
    title: Option<String>,
}

/// Applies the corrections the user checked or typed. Returns how many tracks changed.
#[tauri::command]
pub async fn cleanup_apply_titles(requests: Vec<TitleRequest>, app: AppHandle) -> CmdResult<usize> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut tracks = Vec::new();
        {
            let c = state.db.lock().map_err(err)?;
            for r in requests {
                tracks.extend(super::track_by_id(&c, r.id).map_err(err)?.map(|t| (t, r.title)));
            }
        }
        let fixes: Vec<Applied> = tracks
            .into_iter()
            .filter_map(|(t, typed)| match typed.as_deref().map(str::trim) {
                Some("") => None,
                Some(title) => {
                    Some(Applied { id: t.id, fix: Fix { title: title.into(), artist: t.artist, album: t.album }, typed: true })
                }
                None => tags_of(&app, &t).map(|fix| Applied { id: t.id, fix, typed: false }),
            })
            .collect();
        let done = apply_titles(&mut *state.db.lock().map_err(err)?, &fixes).map_err(err)?;
        let _ = app.emit("library://changed", ());
        Ok(done)
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub async fn cleanup_undo_titles(app: AppHandle, state: tauri::State<'_, AppState>) -> CmdResult<usize> {
    let done = undo_titles(&mut *state.db.lock().map_err(err)?).map_err(err)?;
    let _ = app.emit("library://changed", ());
    Ok(done)
}

/// Duplicate groups, identical copies told apart from other versions. Reads files: background task.
#[tauri::command]
pub async fn cleanup_duplicates(app: AppHandle) -> CmdResult<Vec<DupGroup>> {
    tauri::async_runtime::spawn_blocking(move || {
        let items = load(&*app.state::<AppState>().db.lock().map_err(err)?).map_err(err)?;
        Ok(find(items, &|done, total| {
            let _ = app.emit("cleanup://progress", (done, total));
        }))
    })
    .await
    .map_err(err)?
}

/// Sends the files the user chose to the Windows recycle bin.
#[tauri::command]
pub async fn cleanup_trash(ids: Vec<i64>, app: AppHandle) -> CmdResult<TrashReport> {
    tauri::async_runtime::spawn_blocking(move || {
        let report = trash(&app.state::<AppState>().db, &ids, &recycle)?;
        let _ = app.emit("library://changed", ());
        Ok(report)
    })
    .await
    .map_err(err)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_that_names_nothing_is_generic() {
        for t in [
            "AUD",
            "aud",
            " Aud ",
            "AUD-20240131-WA0007",
            "Track 01",
            "Piste 3",
            "audio",
            "Sans titre",
            "Untitled",
            "03",
            "",
            "New Recording 12",
            "Titre inconnu",
        ] {
            assert!(is_generic(t), "{t:?}");
        }
        for t in ["Audrey", "Get Lucky", "Track Record", "Audio Killers", "1979", "L'inconnu du lac", "7 Rings"] {
            assert!(!is_generic(t), "{t:?}");
        }
    }

    fn tags(title: &str, artist: &str, album: &str) -> Meta {
        Meta { title: title.into(), artist: artist.into(), album: album.into(), ..Default::default() }
    }

    #[test]
    fn a_reliable_tag_becomes_a_proposal_and_keeps_what_the_file_does_not_say() {
        let fix = |title: &str, artist: &str, album: &str| {
            Some(Fix { title: title.into(), artist: artist.into(), album: album.into() })
        };
        assert_eq!(
            propose("Artiste inconnu", "Album inconnu", &tags("Get Lucky", "Daft Punk", "RAM")),
            fix("Get Lucky", "Daft Punk", "RAM")
        );
        assert_eq!(propose("Moi", "Mon album", &tags("Get Lucky", "", "")), fix("Get Lucky", "Moi", "Mon album"));
    }

    #[test]
    fn a_missing_or_doubtful_tag_proposes_nothing() {
        assert_eq!(propose("a", "b", &tags("", "Daft Punk", "RAM")), None, "no title in the file");
        assert_eq!(propose("a", "b", &tags("AUD", "Daft Punk", "RAM")), None, "the tag itself is generic");
        assert_eq!(propose("a", "b", &tags("Track 04", "", "")), None);
    }

    fn lib(rows: &[(i64, &str, &str, f64, i64)]) -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        db::migrate(&mut c).unwrap();
        for (id, artist, title, duration, size) in rows {
            c.execute(
                "INSERT INTO tracks(id, path, size, mtime, title, artist, album, duration, added_at)
                 VALUES (?1, ?2, ?5, 1, ?3, ?4, 'Album', ?6, 0)",
                rusqlite::params![id, format!("C:\\m\\{id}.flac"), title, artist, size, duration],
            )
            .unwrap();
        }
        c
    }

    fn titles(c: &Connection, id: i64) -> (String, String, String, bool, String) {
        c.query_row("SELECT title, artist, album, edited, search FROM tracks WHERE id = ?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .unwrap()
    }

    #[test]
    fn only_generic_titles_of_present_files_are_listed() {
        let c = lib(&[(1, "a", "AUD", 10.0, 1), (2, "a", "Get Lucky", 10.0, 2), (3, "a", "Track 2", 10.0, 3)]);
        c.execute("UPDATE tracks SET missing = 1 WHERE id = 3", []).unwrap();
        let ids: Vec<i64> = generic_titles(&c).unwrap().iter().map(|t| t.id).collect();
        assert_eq!(ids, [1]);
    }

    #[test]
    fn applied_titles_can_be_undone() {
        let mut c = lib(&[(1, "Artiste inconnu", "AUD", 10.0, 1), (2, "Moi", "AUD", 10.0, 2), (3, "x", "Intact", 10.0, 3)]);
        let from_tags = Applied {
            id: 1,
            fix: Fix { title: "Get Lucky".into(), artist: "Daft Punk".into(), album: "RAM".into() },
            typed: false,
        };
        let typed =
            Applied { id: 2, fix: Fix { title: "Ma démo".into(), artist: "Moi".into(), album: "Album".into() }, typed: true };
        assert_eq!(apply_titles(&mut c, &[from_tags, typed]).unwrap(), 2);

        let one = titles(&c, 1);
        assert_eq!((one.0.as_str(), one.1.as_str(), one.2.as_str(), one.3), ("Get Lucky", "Daft Punk", "RAM", false));
        assert!(one.4.contains("get lucky daft punk ram"), "search follows: {}", one.4);
        // A title typed by the user is a correction: the scan must not put the file's back.
        let two = titles(&c, 2);
        assert_eq!((two.0.as_str(), two.3), ("Ma démo", true));
        assert_eq!(undoable(&c).unwrap(), 2);

        // Corrected a second time: what is kept is still how it was before any clean-up.
        let again =
            Applied { id: 1, fix: Fix { title: "Autre".into(), artist: "Daft Punk".into(), album: "RAM".into() }, typed: true };
        apply_titles(&mut c, &[again]).unwrap();

        assert_eq!(undo_titles(&mut c).unwrap(), 2);
        let one = titles(&c, 1);
        assert_eq!((one.0.as_str(), one.1.as_str(), one.2.as_str(), one.3), ("AUD", "Artiste inconnu", "Album", false));
        assert!(one.4.contains("aud artiste inconnu"), "{}", one.4);
        assert_eq!((titles(&c, 2).0.as_str(), titles(&c, 2).3), ("AUD", false));
        assert_eq!(titles(&c, 3).0, "Intact");
        assert_eq!(undoable(&c).unwrap(), 0);
        assert_eq!(undo_titles(&mut c).unwrap(), 0);
    }

    /// For each group, the ids of its files with the number of the identical set they belong to.
    fn shape(groups: &[DupGroup]) -> Vec<Vec<(i64, Option<u32>)>> {
        let mut out: Vec<Vec<(i64, Option<u32>)>> =
            groups.iter().map(|g| g.tracks.iter().map(|t| (t.track.id, t.copy)).collect()).collect();
        out.sort();
        out
    }

    #[test]
    fn only_files_of_the_same_size_are_read() {
        // 1 and 2: same artist and title, but two sizes cannot be the same bytes. 3 and 4: same size.
        let c = lib(&[
            (1, "Daft Punk", "Get Lucky", 248.0, 10),
            (2, "daft punk", "GET LUCKY", 249.0, 20),
            (3, "a", "AUD", 5.0, 77),
            (4, "b", "Autre", 90.0, 77),
            (5, "c", "Seul", 1.0, 5),
        ]);
        let items = load(&c).unwrap();
        let mut ids: Vec<i64> = candidates(&items).into_iter().map(|i| items[i].0.id).collect();
        ids.sort();
        assert_eq!(ids, [3, 4]);
    }

    #[test]
    fn identical_copies_are_told_apart_from_other_versions() {
        let c = lib(&[
            (1, "Daft Punk", "Get Lucky", 248.0, 10),
            (2, "Daft Punk", "Get Lucky", 248.0, 10),
            (3, "Daft Punk", "Get Lucky", 249.5, 30),
            (4, "Daft Punk", "Get Lucky", 369.0, 40), // the long version: another track, not a duplicate
            (5, "Artiste inconnu", "AUD", 248.0, 10), // same bytes as 1 under a title that says nothing
            (6, "x", "Hasard", 12.0, 30),             // same size as 3, different content
        ]);
        let prints: HashMap<i64, String> =
            [(1, "aa"), (2, "aa"), (3, "bb"), (5, "aa"), (6, "cc")].map(|(id, p)| (id, p.to_string())).into();
        let groups = group(load(&c).unwrap(), &prints);
        assert_eq!(shape(&groups), [[(1, Some(0)), (2, Some(0)), (3, None), (5, Some(0))]]);
    }

    #[test]
    fn a_file_that_could_not_be_read_is_never_called_identical() {
        let c = lib(&[(1, "a", "T", 10.0, 10), (2, "a", "T", 10.0, 10)]);
        let groups = group(load(&c).unwrap(), &HashMap::new());
        assert_eq!(shape(&groups), [[(1, None), (2, None)]]);
    }

    fn fixture(name: &str) -> PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("myvibes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_fingerprint_is_the_same_for_the_same_bytes_only() {
        let dir = temp("print");
        std::fs::copy(fixture("tone.flac"), dir.join("copie.flac")).unwrap();
        let a = fingerprint(&fixture("tone.flac")).unwrap();
        assert_eq!(a.len(), 64);
        assert_eq!(a, fingerprint(&dir.join("copie.flac")).unwrap());
        assert_ne!(a, fingerprint(&fixture("tone.mp3")).unwrap());
        assert!(fingerprint(&dir.join("absent.flac")).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn duplicates_are_found_on_disk_from_the_scanned_library() {
        let dir = temp("dupes");
        std::fs::copy(fixture("tone.flac"), dir.join("Artiste - Titre.flac")).unwrap();
        std::fs::copy(fixture("tone.flac"), dir.join("AUD.flac")).unwrap();
        std::fs::copy(fixture("tone.mp3"), dir.join("Artiste - Titre.mp3")).unwrap();
        std::fs::copy(fixture("tone.ogg"), dir.join("Autre - Chose.ogg")).unwrap();
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        c.execute("INSERT INTO folders(id, path, added_at) VALUES (1, ?1, 0)", [dir.display().to_string()]).unwrap();
        scan::scan(&mut c, &dir.join("covers"), &[(1, dir.clone())], &|_| {});

        let steps = std::cell::Cell::new(0);
        let groups = find(load(&c).unwrap(), &|done, total| {
            assert!(done <= total);
            steps.set(steps.get() + 1);
        });
        assert_eq!(steps.get(), 2, "only the two files of the same size are read");
        assert_eq!(groups.len(), 1);
        let mut names: Vec<(String, Option<u32>)> = groups[0]
            .tracks
            .iter()
            .map(|t| (std::path::Path::new(&t.track.path).file_name().unwrap().to_string_lossy().into_owned(), t.copy))
            .collect();
        names.sort();
        assert_eq!(
            names,
            [("AUD.flac".into(), Some(0)), ("Artiste - Titre.flac".into(), Some(0)), ("Artiste - Titre.mp3".into(), None)]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_trashed_file_stays_in_the_library_as_missing() {
        let dir = temp("trash");
        let (kept, gone, locked) = (dir.join("garde.flac"), dir.join("double.flac"), dir.join("pris.flac"));
        for f in [&kept, &gone, &locked] {
            std::fs::write(f, b"x").unwrap();
        }
        let c = lib(&[(1, "a", "T", 1.0, 1), (2, "a", "T", 1.0, 1), (3, "a", "T", 1.0, 1)]);
        for (id, f) in [(1, &kept), (2, &gone), (3, &locked)] {
            c.execute("UPDATE tracks SET path = ?2 WHERE id = ?1", rusqlite::params![id, f.display().to_string()]).unwrap();
        }
        c.execute("INSERT INTO favorites(track_id, added_at) VALUES (2, 0)", []).unwrap();
        let db = std::sync::Mutex::new(c);

        // Stands for the recycle bin: removes one file, fails on the other.
        let bin = |p: &std::path::Path| {
            if p == locked { Err("fichier utilisé".to_string()) } else { std::fs::remove_file(p).map_err(|e| e.to_string()) }
        };
        let report = trash(&db, &[2, 3, 99], &bin).unwrap();
        assert_eq!(report.trashed, 1);
        assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
        assert!(report.errors[0].contains("pris.flac") && report.errors[0].contains("fichier utilisé"), "{:?}", report.errors);

        let c = db.lock().unwrap();
        let missing = |id: i64| c.query_row("SELECT missing FROM tracks WHERE id = ?1", [id], |r| r.get::<_, bool>(0)).unwrap();
        assert_eq!((missing(1), missing(2), missing(3)), (false, true, false));
        assert!(kept.exists() && !gone.exists() && locked.exists());
        let fav: i64 = c.query_row("SELECT count(*) FROM favorites WHERE track_id = 2", [], |r| r.get(0)).unwrap();
        assert_eq!(fav, 1, "favorites, playlists and history wait for the file to come back");
        drop(c);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_is_only_recycled_from_a_drive_that_has_a_bin() {
        assert!(recycle(std::path::Path::new("\\\\serveur\\partage\\a.flac")).is_err(), "network path");
        assert!(recycle(std::path::Path::new("relatif\\a.flac")).is_err());
    }

    /// Sends a real (tiny) file to the Windows recycle bin: run on purpose with `--ignored`.
    #[test]
    #[ignore]
    fn a_recycled_file_leaves_its_folder() {
        let dir = temp("recycle");
        let f = dir.join("myvibes-test-corbeille.flac");
        std::fs::write(&f, b"x").unwrap();
        recycle(&f).unwrap();
        assert!(!f.exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
