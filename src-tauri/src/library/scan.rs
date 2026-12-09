//! Incremental library scan. Runs on a background thread with its own DB connection.
use crate::audio::source::FileSource;
use crate::db;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::PictureType;
use lofty::tag::{Accessor, ItemKey};
use rodio::Source;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const AUDIO_EXT: &[&str] = &["mp3", "flac", "wav", "m4a", "aac", "ogg", "oga", "opus", "webm", "mka", "aif", "aiff", "caf"];

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Meta {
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
}

#[derive(Serialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub scanned: usize,
    pub added: usize,
    pub updated: usize,
    pub moved: usize,
    pub missing: usize,
    pub errors: Vec<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub done: usize,
    pub total: usize,
    pub current: String,
}

pub fn is_audio(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| AUDIO_EXT.contains(&e.to_ascii_lowercase().as_str()))
}

/// Lowercase, accents removed: what search matches against.
// shortcut: hand-written fold for Latin scripts; switch to unicode-normalization if non-Latin libraries need it.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => out.push('a'),
            'ç' => out.push('c'),
            'è' | 'é' | 'ê' | 'ë' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' => out.push('i'),
            'ñ' => out.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => out.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => out.push('u'),
            'ý' | 'ÿ' => out.push('y'),
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            _ => out.push(c),
        }
    }
    out
}

pub(crate) fn fnv1a(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Saves embedded artwork once per distinct image; returns the cached file path.
pub(crate) fn save_cover(covers: &Path, data: &[u8], mime: Option<&str>) -> Option<String> {
    let ext = match mime {
        Some(m) if m.contains("png") => "png",
        Some(m) if m.contains("webp") => "webp",
        _ => "jpg",
    };
    let file = covers.join(format!("{:016x}.{ext}", fnv1a(data)));
    if !file.exists() {
        std::fs::create_dir_all(covers).ok()?;
        std::fs::write(&file, data).ok()?;
    }
    Some(file.display().to_string())
}

/// cover.jpg / folder.jpg next to the files, when the tags carry no artwork.
fn folder_cover(dir: &Path) -> Option<String> {
    ["cover.jpg", "cover.png", "folder.jpg", "folder.png", "front.jpg", "album.jpg"]
        .iter()
        .map(|n| dir.join(n))
        .find(|p| p.is_file())
        .map(|p| p.display().to_string())
}

fn file_stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn read_meta(path: &Path, covers: &Path) -> Result<Meta, String> {
    match lofty::read_from_path(path) {
        Ok(tf) => {
            let props = tf.properties();
            let mut m = Meta {
                duration: props.duration().as_secs_f64(),
                sample_rate: props.sample_rate().map(i64::from),
                bit_depth: props.bit_depth().map(i64::from),
                channels: props.channels().map(i64::from),
                bitrate: props.audio_bitrate().map(i64::from),
                codec: Some(codec_name(tf.file_type(), props.bit_depth().is_some()).into()),
                ..Default::default()
            };
            if let Some(tag) = tf.primary_tag().or_else(|| tf.first_tag()) {
                m.title = tag.title().map(|s| s.trim().to_string()).unwrap_or_default();
                m.artist = tag.artist().map(|s| s.trim().to_string()).unwrap_or_default();
                m.album = tag.album().map(|s| s.trim().to_string()).unwrap_or_default();
                // Every value: ID3v2.4 and Vorbis comments may list several genres.
                let genres: Vec<&str> = tag.get_strings(ItemKey::Genre).map(str::trim).filter(|s| !s.is_empty()).collect();
                m.genre = (!genres.is_empty()).then(|| genres.join("; "));
                m.year = tag.date().map(|d| i64::from(d.year));
                m.track_no = tag.track().map(i64::from);
                m.disc_no = tag.disk().map(i64::from);
                m.album_artist = tag.get_string(ItemKey::AlbumArtist).map(str::to_string);
                let pics = tag.pictures();
                let pic = pics.iter().find(|p| p.pic_type() == PictureType::CoverFront).or(pics.first());
                if let Some(p) = pic {
                    m.cover = save_cover(covers, p.data(), p.mime_type().map(|t| t.as_str()));
                }
            }
            Ok(m)
        }
        // lofty does not read Matroska/WebM: fall back to the decoder for technical data.
        Err(lofty_err) => match FileSource::open(path) {
            Ok(src) => Ok(Meta {
                duration: src.total_duration().map_or(0.0, |d| d.as_secs_f64()),
                sample_rate: Some(i64::from(src.sample_rate().get())),
                channels: Some(i64::from(src.channels().get())),
                codec: path.extension().map(|e| e.to_string_lossy().to_uppercase()),
                ..Default::default()
            }),
            Err(e) => Err(format!("{lofty_err} / {e}")),
        },
    }
}

fn codec_name(ft: lofty::file::FileType, has_bit_depth: bool) -> &'static str {
    use lofty::file::FileType as F;
    match ft {
        F::Mpeg => "MP3",
        F::Flac => "FLAC",
        F::Wav => "PCM/WAV",
        F::Aiff => "PCM/AIFF",
        F::Opus => "Opus",
        F::Vorbis => "Vorbis",
        F::Speex => "Speex",
        F::Ape => "APE",
        F::WavPack => "WavPack",
        F::Aac => "AAC",
        // MP4 carries either AAC (lossy, no bit depth) or ALAC (lossless, has a bit depth).
        F::Mp4 if has_bit_depth => "ALAC",
        F::Mp4 => "AAC",
        _ => "?",
    }
}

/// Fills title/artist/album when tags are missing, so nothing shows up blank.
/// What a track is filed under when its file does not say.
pub const UNKNOWN_ARTIST: &str = "Artiste inconnu";
pub const UNKNOWN_ALBUM: &str = "Album inconnu";

fn complete(mut m: Meta, path: &Path) -> Meta {
    if m.title.is_empty() {
        let stem = file_stem(path);
        // "Artist - Title" is the most common untagged naming scheme.
        match stem.split_once(" - ") {
            Some((a, t)) if m.artist.is_empty() => {
                m.artist = a.trim().to_string();
                m.title = t.trim().to_string();
            }
            _ => m.title = stem,
        }
    }
    if m.artist.is_empty() {
        m.artist = UNKNOWN_ARTIST.into();
    }
    if m.album.is_empty() {
        m.album = UNKNOWN_ALBUM.into();
    }
    if m.cover.is_none() {
        m.cover = path.parent().and_then(folder_cover);
    }
    m
}

/// Size and modification time (whole seconds) of a file: how the library tells that it changed.
pub(crate) fn stat(path: &Path) -> Option<(i64, i64)> {
    let md = std::fs::metadata(path).ok()?;
    let mtime = md.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    Some((md.len() as i64, mtime))
}

fn search_key(m: &Meta, path: &Path) -> String {
    fold(&format!(
        "{} {} {} {} {} {}",
        m.title,
        m.artist,
        m.album,
        m.album_artist.as_deref().unwrap_or(""),
        m.genre.as_deref().unwrap_or(""),
        file_stem(path)
    ))
}

const UPSERT_TECH: &str = "UPDATE tracks SET size=?2, mtime=?3, duration=?4, codec=?5, sample_rate=?6, bit_depth=?7,
     channels=?8, bitrate=?9, cover=COALESCE(?10, cover), missing=0 WHERE id=?1";

fn update_tech(c: &Connection, id: i64, size: i64, mtime: i64, m: &Meta) -> rusqlite::Result<()> {
    c.execute(
        UPSERT_TECH,
        params![id, size, mtime, m.duration, m.codec, m.sample_rate, m.bit_depth, m.channels, m.bitrate, m.cover],
    )?;
    Ok(())
}

/// Recomputes the search text of a track from what the database holds now.
pub fn refresh_search(c: &Connection, id: i64) -> rusqlite::Result<()> {
    let key: String = c.query_row(
        "SELECT title, artist, album, COALESCE(album_artist, ''), COALESCE(genre, ''), path FROM tracks WHERE id = ?1",
        [id],
        |r| {
            let text = (0..5).map(|i| r.get::<_, String>(i)).collect::<rusqlite::Result<Vec<_>>>()?.join(" ");
            Ok(fold(&format!("{text} {}", file_stem(Path::new(&r.get::<_, String>(5)?)))))
        },
    )?;
    c.execute("UPDATE tracks SET search = ?2 WHERE id = ?1", params![id, key])?;
    Ok(())
}

/// The file changed: what online completion had filled in is dropped, the file is read afresh
/// (and looked up again if it is still incomplete).
fn forget_completion(c: &Connection, id: i64) -> rusqlite::Result<()> {
    c.execute(
        "UPDATE tracks SET cover = CASE WHEN instr(',' || enriched || ',', ',cover,') > 0 THEN NULL ELSE cover END,
         enriched = NULL, mbid = NULL WHERE id = ?1 AND enriched IS NOT NULL",
        [id],
    )?;
    Ok(())
}

/// How tags are read: a track read by an older version (`tracks.tags_rev` below this) gets its
/// genres read again by the next scan. 1 = every genre value, not just the first.
pub const TAGS_REV: i64 = 1;

fn update_tags(c: &Connection, id: i64, m: &Meta, path: &Path) -> rusqlite::Result<()> {
    c.execute(
        "UPDATE tracks SET title=?2, artist=?3, album=?4, album_artist=?5, genre=?6, year=?7, track_no=?8, disc_no=?9, search=?10,
            tags_rev=?11 WHERE id=?1",
        params![id, m.title, m.artist, m.album, m.album_artist, m.genre, m.year, m.track_no, m.disc_no, search_key(m, path), TAGS_REV],
    )?;
    Ok(())
}

fn insert(c: &Connection, path: &Path, folder: Option<i64>, size: i64, mtime: i64, m: &Meta) -> rusqlite::Result<i64> {
    c.execute(
        "INSERT INTO tracks(path, folder_id, size, mtime, title, artist, album, album_artist, genre, year, track_no, disc_no,
            duration, codec, sample_rate, bit_depth, channels, bitrate, cover, search, added_at, tags_rev)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22)",
        params![
            path.display().to_string(),
            folder,
            size,
            mtime,
            m.title,
            m.artist,
            m.album,
            m.album_artist,
            m.genre,
            m.year,
            m.track_no,
            m.disc_no,
            m.duration,
            m.codec,
            m.sample_rate,
            m.bit_depth,
            m.channels,
            m.bitrate,
            m.cover,
            search_key(m, path),
            db::now(),
            TAGS_REV
        ],
    )?;
    Ok(c.last_insert_rowid())
}

/// A file that disappeared and a new file with the same size, title, artist and duration
/// are the same track that was moved or renamed: keep its id (playlists, favorites, history).
fn find_moved(c: &Connection, size: i64, m: &Meta) -> rusqlite::Result<Option<i64>> {
    c.query_row(
        "SELECT id FROM tracks WHERE missing=1 AND size=?1 AND title=?2 AND artist=?3 AND abs(duration-?4) < 1.0 LIMIT 1",
        params![size, m.title, m.artist, m.duration],
        |r| r.get(0),
    )
    .optional()
}

struct Known {
    id: i64,
    size: i64,
    mtime: i64,
    edited: bool,
    missing: bool,
    tags_rev: i64,
}

/// Adds or refreshes one file (used by the scanner and after a download).
pub fn index_file(
    c: &Connection,
    covers: &Path,
    path: &Path,
    folder: Option<i64>,
    report: &mut ScanReport,
) -> Result<Option<i64>, String> {
    let (size, mtime) = stat(path).ok_or("fichier inaccessible")?;
    let known: Option<Known> = c
        .query_row(
            "SELECT id, size, mtime, edited, missing, tags_rev FROM tracks WHERE path=?1",
            [path.display().to_string()],
            |r| {
                Ok(Known {
                    id: r.get(0)?,
                    size: r.get(1)?,
                    mtime: r.get(2)?,
                    edited: r.get(3)?,
                    missing: r.get(4)?,
                    tags_rev: r.get(5)?,
                })
            },
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(k) = &known
        && k.size == size
        && k.mtime == mtime
    {
        if k.missing {
            c.execute("UPDATE tracks SET missing=0 WHERE id=?1", [k.id]).map_err(|e| e.to_string())?;
        }
        // Read by an older version: its genres are read again, once (a correction by the user wins).
        if !k.edited && k.tags_rev < TAGS_REV {
            let m = read_meta(path, covers)?;
            c.execute("UPDATE tracks SET genre=?2, tags_rev=?3 WHERE id=?1", params![k.id, m.genre, TAGS_REV])
                .map_err(|e| e.to_string())?;
            refresh_search(c, k.id).map_err(|e| e.to_string())?;
        }
        return Ok(Some(k.id));
    }
    let m = complete(read_meta(path, covers)?, path);
    let r = (|| -> rusqlite::Result<i64> {
        if let Some(k) = known {
            // Metadata corrected by the user wins over the file's tags.
            if !k.edited {
                forget_completion(c, k.id)?;
            }
            update_tech(c, k.id, size, mtime, &m)?;
            if !k.edited {
                update_tags(c, k.id, &m, path)?;
            }
            report.updated += 1;
            Ok(k.id)
        } else if let Some(id) = find_moved(c, size, &m)? {
            c.execute("UPDATE tracks SET path=?2, folder_id=?3 WHERE id=?1", params![id, path.display().to_string(), folder])?;
            update_tech(c, id, size, mtime, &m)?;
            report.moved += 1;
            Ok(id)
        } else {
            let id = insert(c, path, folder, size, mtime, &m)?;
            report.added += 1;
            Ok(id)
        }
    })();
    r.map(Some).map_err(|e| e.to_string())
}

pub fn scan(c: &mut Connection, covers: &Path, folders: &[(i64, PathBuf)], progress: &dyn Fn(ScanProgress)) -> ScanReport {
    let mut report = ScanReport::default();
    let mut files: Vec<(PathBuf, i64)> = Vec::new();
    let mut walked: Vec<i64> = Vec::new();
    for (id, root) in folders {
        if !root.is_dir() {
            // Unplugged drive or deleted folder: report it and leave its tracks untouched.
            report.errors.push(format!("Dossier introuvable : {}", root.display()));
            continue;
        }
        walked.push(*id);
        for e in walkdir::WalkDir::new(root).follow_links(true).into_iter().filter_map(Result::ok) {
            if e.file_type().is_file() && is_audio(e.path()) {
                files.push((e.into_path(), *id));
            }
        }
    }
    let seen: HashSet<String> = files.iter().map(|(p, _)| p.display().to_string()).collect();

    // Flag vanished files first, so a file found elsewhere in this same scan is recognised as moved.
    // Flagged, never deleted: playlists, favorites and history keep pointing at them.
    let mut gone: Vec<i64> = Vec::new();
    if let Ok(mut st) = c.prepare("SELECT path, id, folder_id FROM tracks WHERE missing=0")
        && let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, Option<i64>>(2)?)))
    {
        for (p, id, f) in rows.flatten() {
            if f.is_some_and(|f| walked.contains(&f)) && !seen.contains(&p) && !Path::new(&p).exists() {
                gone.push(id);
            }
        }
    }
    for id in &gone {
        let _ = c.execute("UPDATE tracks SET missing=1 WHERE id=?1", [id]);
    }

    let total = files.len();
    for chunk in files.chunks(200) {
        let Ok(tx) = c.transaction() else { break };
        for (path, folder) in chunk {
            report.scanned += 1;
            if let Err(e) = index_file(&tx, covers, path, Some(*folder), &mut report) {
                report.errors.push(format!("{} : {e}", path.display()));
            }
            if report.scanned % 25 == 0 || report.scanned == total {
                progress(ScanProgress { done: report.scanned, total, current: file_stem(path) });
            }
        }
        if let Err(e) = tx.commit() {
            report.errors.push(e.to_string());
        }
    }
    report.missing = gone.len().saturating_sub(report.moved);
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_file_is_read_afresh_and_forgets_what_was_completed_online() {
        let root = std::env::temp_dir().join(format!("myvibes-forget-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("tone.flac");
        std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.flac"), &file).unwrap();
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        let mut report = ScanReport::default();
        let id = index_file(&c, &root.join("covers"), &file, None, &mut report).unwrap().unwrap();
        let album: String = c.query_row("SELECT album FROM tracks WHERE id = ?1", [id], |r| r.get(0)).unwrap();

        // Completed online, then the file is replaced (seen here as another mtime).
        c.execute(
            "UPDATE tracks SET album = 'Trouvé en ligne', cover = 'found.jpg', enriched = 'album,cover', mbid = 'x', mtime = 0 WHERE id = ?1",
            [id],
        )
        .unwrap();
        index_file(&c, &root.join("covers"), &file, None, &mut report).unwrap();
        let now: (String, Option<String>, Option<String>, Option<String>) = c
            .query_row("SELECT album, cover, enriched, mbid FROM tracks WHERE id = ?1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .unwrap();
        assert_eq!(now.0, album, "the album is the file's again");
        assert_ne!(now.1.as_deref(), Some("found.jpg"), "the cover found online is dropped");
        assert_eq!((now.2, now.3), (None, None), "and the track may be looked up again");
        let key: String = c.query_row("SELECT search FROM tracks WHERE id = ?1", [id], |r| r.get(0)).unwrap();
        refresh_search(&c, id).unwrap();
        let again: String = c.query_row("SELECT search FROM tracks WHERE id = ?1", [id], |r| r.get(0)).unwrap();
        assert_eq!(key, again, "the search text is rebuilt the way the scan builds it");
        let _ = std::fs::remove_dir_all(root);
    }

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
    }

    /// A copy of the FLAC fixture whose tags list `genres`, one GENRE field each.
    fn flac_with_genres(dir: &Path, genres: &[&str]) -> PathBuf {
        use lofty::config::WriteOptions;
        use lofty::tag::{ItemValue, Tag, TagExt, TagItem, TagType};
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();
        let file = dir.join("genres.flac");
        std::fs::copy(fixtures().join("tone.flac"), &file).unwrap();
        let mut tag = Tag::new(TagType::VorbisComments);
        tag.set_title("Titre".into());
        for g in genres {
            tag.push(TagItem::new(ItemKey::Genre, ItemValue::Text((*g).into())));
        }
        tag.save_to_path(&file, WriteOptions::default()).unwrap();
        file
    }

    #[test]
    fn every_genre_the_file_lists_is_read() {
        let dir = std::env::temp_dir().join(format!("myvibes-genres-{}", std::process::id()));
        let file = flac_with_genres(&dir, &["Jazz", " Soul ", ""]);
        let m = read_meta(&file, &dir.join("covers")).unwrap();
        assert_eq!(m.genre.as_deref(), Some("Jazz; Soul"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn genres_of_files_scanned_before_are_read_again_once_unless_corrected() {
        let dir = std::env::temp_dir().join(format!("myvibes-reread-{}", std::process::id()));
        let file = flac_with_genres(&dir, &["Jazz", "Soul"]);
        let covers = dir.join("covers");
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        let mut report = ScanReport::default();
        let id = index_file(&c, &covers, &file, None, &mut report).unwrap().unwrap();
        let genre = |c: &Connection| -> (String, String) {
            c.query_row("SELECT genre, search FROM tracks WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
        };

        // As an older version left it, the file unchanged: the first genre only.
        c.execute("UPDATE tracks SET genre = 'Jazz', search = '', tags_rev = 0 WHERE id = ?1", [id]).unwrap();
        index_file(&c, &covers, &file, None, &mut report).unwrap();
        let (g, search) = genre(&c);
        assert_eq!(g, "Jazz; Soul");
        assert!(search.contains("soul"), "the search text follows: {search}");

        // Read again once only.
        c.execute("UPDATE tracks SET genre = 'Pop' WHERE id = ?1", [id]).unwrap();
        index_file(&c, &covers, &file, None, &mut report).unwrap();
        assert_eq!(genre(&c).0, "Pop");

        // A genre the user corrected stays theirs.
        c.execute("UPDATE tracks SET genre = 'Rock', edited = 1, tags_rev = 0 WHERE id = ?1", [id]).unwrap();
        index_file(&c, &covers, &file, None, &mut report).unwrap();
        assert_eq!(genre(&c).0, "Rock");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn fold_removes_case_and_accents() {
        assert_eq!(fold("Éléonore CŒUR à Noël"), "eleonore coeur a noel");
    }

    #[test]
    fn reads_technical_data_of_every_fixture() {
        let tmp = std::env::temp_dir().join("myvibes-test-covers");
        for f in ["tone.flac", "tone.mp3", "tone.opus", "tone.m4a", "tone_alac.m4a", "tone.ogg", "tone.wav"] {
            let m = read_meta(&fixtures().join(f), &tmp).unwrap_or_else(|e| panic!("{f}: {e}"));
            assert!((m.duration - 2.0).abs() < 0.1, "{f}: duration {}", m.duration);
        }
        let alac = read_meta(&fixtures().join("tone_alac.m4a"), &tmp).unwrap();
        assert_eq!(alac.codec.as_deref(), Some("ALAC"));
        let aac = read_meta(&fixtures().join("tone.m4a"), &tmp).unwrap();
        assert_eq!(aac.codec.as_deref(), Some("AAC"));
    }

    #[test]
    fn scan_is_incremental_and_detects_moves() {
        let root = std::env::temp_dir().join(format!("myvibes-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::copy(fixtures().join("tone.flac"), root.join("a/Artiste - Titre.flac")).unwrap();
        std::fs::copy(fixtures().join("tone.mp3"), root.join("a/autre.mp3")).unwrap();

        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        c.execute("INSERT INTO folders(id, path, added_at) VALUES (1, ?1, 0)", [root.display().to_string()]).unwrap();
        let folders = vec![(1, root.clone())];
        let covers = root.join("covers");

        let r = scan(&mut c, &covers, &folders, &|_| {});
        assert_eq!((r.added, r.updated, r.missing), (2, 0, 0), "{r:?}");
        let (title, artist): (String, String) = c
            .query_row("SELECT title, artist FROM tracks WHERE path LIKE '%Titre.flac'", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!((title.as_str(), artist.as_str()), ("Titre", "Artiste"));
        let id: i64 = c.query_row("SELECT id FROM tracks WHERE path LIKE '%Titre.flac'", [], |r| r.get(0)).unwrap();

        // Unchanged files are skipped.
        let r = scan(&mut c, &covers, &folders, &|_| {});
        assert_eq!((r.added, r.updated), (0, 0));

        // Moving a file keeps its id.
        std::fs::create_dir_all(root.join("b")).unwrap();
        std::fs::rename(root.join("a/Artiste - Titre.flac"), root.join("b/Artiste - Titre.flac")).unwrap();
        let r = scan(&mut c, &covers, &folders, &|_| {});
        assert_eq!((r.moved, r.added, r.missing), (1, 0, 0), "{r:?}");
        let new_id: i64 = c.query_row("SELECT id FROM tracks WHERE path LIKE '%b%Titre.flac'", [], |r| r.get(0)).unwrap();
        assert_eq!(new_id, id, "{r:?}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
