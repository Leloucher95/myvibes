use rusqlite::{Connection, Result};
use std::path::Path;

/// Versioned migrations: index + 1 = schema version stored in `PRAGMA user_version`.
/// Never edit a shipped migration; append a new one.
const MIGRATIONS: &[&str] = &[
    // 1 - library, playlists, favorites, history, settings
    r#"
    CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
    CREATE TABLE folders (id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, added_at INTEGER NOT NULL);
    CREATE TABLE tracks (
        id INTEGER PRIMARY KEY,
        path TEXT NOT NULL UNIQUE,
        folder_id INTEGER REFERENCES folders(id) ON DELETE CASCADE,
        size INTEGER NOT NULL,
        mtime INTEGER NOT NULL,
        title TEXT NOT NULL,
        artist TEXT NOT NULL,
        album TEXT NOT NULL,
        album_artist TEXT,
        genre TEXT,
        year INTEGER,
        track_no INTEGER,
        disc_no INTEGER,
        duration REAL NOT NULL DEFAULT 0,
        codec TEXT,
        sample_rate INTEGER,
        bit_depth INTEGER,
        channels INTEGER,
        bitrate INTEGER,
        cover TEXT,
        missing INTEGER NOT NULL DEFAULT 0,
        edited INTEGER NOT NULL DEFAULT 0,
        added_at INTEGER NOT NULL
    );
    CREATE INDEX tracks_artist ON tracks(artist COLLATE NOCASE);
    CREATE INDEX tracks_album ON tracks(album COLLATE NOCASE);
    CREATE INDEX tracks_folder ON tracks(folder_id);
    CREATE TABLE playlists (id INTEGER PRIMARY KEY, name TEXT NOT NULL, rules TEXT, created_at INTEGER NOT NULL);
    CREATE TABLE playlist_tracks (
        playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
        track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
        pos INTEGER NOT NULL
    );
    CREATE INDEX playlist_tracks_pl ON playlist_tracks(playlist_id, pos);
    CREATE TABLE favorites (track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE, added_at INTEGER NOT NULL);
    CREATE TABLE plays (
        id INTEGER PRIMARY KEY,
        track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
        played_at INTEGER NOT NULL,
        listened REAL NOT NULL
    );
    CREATE INDEX plays_track ON plays(track_id);
    CREATE INDEX plays_time ON plays(played_at);
    "#,
    // 2 - accent/case-folded text used by search
    "ALTER TABLE tracks ADD COLUMN search TEXT NOT NULL DEFAULT '';",
    // 3 - download center (queue + history)
    r#"
    CREATE TABLE downloads (
        id INTEGER PRIMARY KEY,
        input TEXT NOT NULL,
        mode TEXT NOT NULL,
        status TEXT NOT NULL,
        priority INTEGER NOT NULL DEFAULT 0,
        version TEXT,
        title TEXT,
        artist TEXT,
        source TEXT,
        format TEXT,
        path TEXT,
        error TEXT,
        note TEXT,
        size REAL,
        created_at INTEGER NOT NULL,
        finished_at INTEGER
    );
    "#,
    // 4 - loudness measured for volume normalisation (LUFS, highest sample, and the file's mtime
    //     when it was measured); what online completion found (MusicBrainz id) and filled in
    //     (comma-separated field names; '' = looked up, nothing filled; NULL = not looked up)
    r#"
    ALTER TABLE tracks ADD COLUMN loudness REAL;
    ALTER TABLE tracks ADD COLUMN peak REAL;
    ALTER TABLE tracks ADD COLUMN loudness_mtime INTEGER;
    ALTER TABLE tracks ADD COLUMN mbid TEXT;
    ALTER TABLE tracks ADD COLUMN enriched TEXT;
    "#,
    // 5 - what a track said before the clean-up corrected its title, kept to undo it
    r#"
    CREATE TABLE title_fixes (
        track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        title TEXT NOT NULL,
        artist TEXT NOT NULL,
        album TEXT NOT NULL,
        edited INTEGER NOT NULL,
        fixed_at INTEGER NOT NULL
    );
    "#,
    // 6 - how a track's tags were read (`scan::TAGS_REV`): 0 = before every genre value was read
    "ALTER TABLE tracks ADD COLUMN tags_rev INTEGER NOT NULL DEFAULT 0;",
];

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
    Ok(conn)
}

pub fn migrate(conn: &mut Connection) -> Result<u32> {
    migrate_to(conn, MIGRATIONS.len())?;
    Ok(MIGRATIONS.len() as u32)
}

/// Applies the migrations that are missing, up to schema version `target`.
fn migrate_to(conn: &mut Connection, target: usize) -> Result<()> {
    let current: u32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().take(target).skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as u32)?;
        tx.commit()?;
        log::info!("database migrated to v{}", i + 1);
    }
    Ok(())
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn get_setting(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).ok()
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [key, value],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_apply_once_and_are_idempotent() {
        let mut c = Connection::open_in_memory().unwrap();
        assert_eq!(migrate(&mut c).unwrap(), MIGRATIONS.len() as u32);
        assert_eq!(migrate(&mut c).unwrap(), MIGRATIONS.len() as u32);
        let v: u32 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, MIGRATIONS.len() as u32);
        set_setting(&c, "k", "1").unwrap();
        set_setting(&c, "k", "2").unwrap();
        assert_eq!(get_setting(&c, "k").as_deref(), Some("2"));
    }

    #[test]
    fn version_4_keeps_what_a_version_3_library_holds() {
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        migrate_to(&mut c, 3).unwrap();
        c.execute_batch(
            "INSERT INTO folders(id, path, added_at) VALUES (1, 'C:/Music', 0);
             INSERT INTO tracks(id, path, folder_id, size, mtime, title, artist, album, year, cover, edited, added_at)
               VALUES (7, 'C:/Music/a.flac', 1, 10, 20, 'Titre', 'Artiste', 'Album', 2013, 'c.jpg', 1, 5);
             INSERT INTO playlists(id, name, created_at) VALUES (1, 'P', 0);
             INSERT INTO playlist_tracks(playlist_id, track_id, pos) VALUES (1, 7, 0);
             INSERT INTO favorites(track_id, added_at) VALUES (7, 0);
             INSERT INTO plays(track_id, played_at, listened) VALUES (7, 1, 30.0);",
        )
        .unwrap();
        assert_eq!(migrate(&mut c).unwrap(), MIGRATIONS.len() as u32);
        let kept: (String, String, i64, String, bool) = c
            .query_row("SELECT title, album, year, cover, edited FROM tracks WHERE id = 7", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .unwrap();
        assert_eq!(kept, ("Titre".into(), "Album".into(), 2013, "c.jpg".into(), true));
        for table in ["playlist_tracks", "favorites", "plays"] {
            let n: i64 = c.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0)).unwrap();
            assert_eq!(n, 1, "{table}");
        }
        // Nothing is measured or looked up yet: every new column starts empty.
        let fresh: i64 = c
            .query_row(
                "SELECT count(*) FROM tracks WHERE id = 7 AND loudness IS NULL AND peak IS NULL AND loudness_mtime IS NULL
                 AND mbid IS NULL AND enriched IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(fresh, 1);
    }

    #[test]
    fn version_5_keeps_what_a_version_4_library_holds_and_has_nothing_to_undo() {
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        migrate_to(&mut c, 4).unwrap();
        c.execute_batch(
            "INSERT INTO tracks(id, path, size, mtime, title, artist, album, edited, loudness, added_at)
               VALUES (7, 'C:/Music/a.flac', 10, 20, 'AUD', 'Artiste', 'Album', 1, -14.5, 5);
             INSERT INTO favorites(track_id, added_at) VALUES (7, 0);",
        )
        .unwrap();
        migrate_to(&mut c, 5).unwrap();
        let kept: (String, bool, f64) = c
            .query_row("SELECT title, edited, loudness FROM tracks WHERE id = 7", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap();
        assert_eq!(kept, ("AUD".into(), true, -14.5));
        let n: i64 = c.query_row("SELECT count(*) FROM favorites", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
        let fixes: i64 = c.query_row("SELECT count(*) FROM title_fixes", [], |r| r.get(0)).unwrap();
        assert_eq!(fixes, 0);
        // What is kept to undo a correction leaves with its track.
        c.execute(
            "INSERT INTO title_fixes(track_id, title, artist, album, edited, fixed_at) VALUES (7, 'AUD', 'a', 'b', 0, 0)",
            [],
        )
        .unwrap();
        c.execute("DELETE FROM tracks WHERE id = 7", []).unwrap();
        let fixes: i64 = c.query_row("SELECT count(*) FROM title_fixes", [], |r| r.get(0)).unwrap();
        assert_eq!(fixes, 0);
    }

    #[test]
    fn version_6_keeps_what_a_version_5_library_holds_and_reads_its_genres_again() {
        let mut c = Connection::open_in_memory().unwrap();
        c.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        migrate_to(&mut c, 5).unwrap();
        c.execute_batch(
            "INSERT INTO tracks(id, path, size, mtime, title, artist, album, genre, edited, added_at)
               VALUES (7, 'C:/Music/a.flac', 10, 20, 'Titre', 'Artiste', 'Album', 'Jazz', 1, 5);
             INSERT INTO favorites(track_id, added_at) VALUES (7, 0);",
        )
        .unwrap();
        migrate_to(&mut c, 6).unwrap();
        let kept: (String, String, bool, i64) = c
            .query_row("SELECT title, genre, edited, tags_rev FROM tracks WHERE id = 7", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .unwrap();
        // Revision 0: the next scan reads the file's genres again (unless the user corrected them).
        assert_eq!(kept, ("Titre".into(), "Jazz".into(), true, 0));
        let n: i64 = c.query_row("SELECT count(*) FROM favorites", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
    }
}
