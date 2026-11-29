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
];

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")?;
    Ok(conn)
}

pub fn migrate(conn: &mut Connection) -> Result<u32> {
    let current: u32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as u32)?;
        tx.commit()?;
        log::info!("database migrated to v{}", i + 1);
    }
    Ok(MIGRATIONS.len() as u32)
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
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
}
