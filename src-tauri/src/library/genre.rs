//! Genres as the files write them: one tag may list several, spellings are merged.
use super::Group;
use super::scan::fold;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};

/// The genres a genre tag lists, trimmed, in tag order, each once whatever its case or accents.
/// `;`, `,` and the NUL between ID3v2.4 values separate them; `Hip-Hop/Rap` and `R&B` stay whole.
pub fn names(tag: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    tag.split([';', ',', '\0']).map(str::trim).filter(|n| !n.is_empty() && seen.insert(fold(n))).map(str::to_string).collect()
}

#[derive(Default)]
struct Genre {
    spellings: HashMap<String, i64>,
    tracks: i64,
    albums: HashSet<String>,
    cover: Option<String>,
}

/// The library's genres: a track whose tag lists several counts under each, and a genre
/// is named after its most common spelling (the first in order on a tie).
pub fn groups(c: &Connection) -> rusqlite::Result<Vec<Group>> {
    let mut st = c.prepare(
        "SELECT genre, album, count(*), max(cover) FROM tracks WHERE missing = 0 AND genre IS NOT NULL GROUP BY genre, album",
    )?;
    let rows = st.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<String>>(3)?))
    })?;
    let mut genres: HashMap<String, Genre> = HashMap::new();
    for row in rows {
        let (tag, album, count, cover) = row?;
        for name in names(&tag) {
            let g = genres.entry(fold(&name)).or_default();
            *g.spellings.entry(name).or_default() += count;
            g.tracks += count;
            g.albums.insert(album.clone());
            g.cover = g.cover.take().max(cover.clone());
        }
    }
    let mut out: Vec<(String, Group)> = genres
        .into_iter()
        .map(|(key, g)| {
            let name =
                g.spellings.into_iter().max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0))).map(|s| s.0).unwrap_or_default();
            (key, Group { name, tracks: g.tracks, albums: g.albums.len() as i64, cover: g.cover })
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out.into_iter().map(|(_, g)| g).collect())
}

/// The genre tags of the library that list `genre`, whatever its case or accents.
pub fn tags(c: &Connection, genre: &str) -> rusqlite::Result<Vec<String>> {
    let wanted = fold(genre.trim());
    let mut st = c.prepare("SELECT DISTINCT genre FROM tracks WHERE genre IS NOT NULL ORDER BY genre")?;
    let all = st.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(all.into_iter().filter(|t| names(t).iter().any(|n| fold(n) == wanted)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use rusqlite::Connection;

    #[test]
    fn a_tag_lists_its_genres_once_each_in_order() {
        assert_eq!(names("Jazz; Soul"), ["Jazz", "Soul"]);
        assert_eq!(names(" Jazz ,soul;JAZZ\0Blues "), ["Jazz", "soul", "Blues"]);
        assert!(names(" ; , ").is_empty());
    }

    #[test]
    fn slashes_and_ampersands_stay_inside_a_genre() {
        assert_eq!(names("Hip-Hop/Rap; R&B"), ["Hip-Hop/Rap", "R&B"]);
    }

    fn library(rows: &[(&str, &str, &str, bool)]) -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        for (i, (genre, album, cover, missing)) in rows.iter().enumerate() {
            c.execute(
                "INSERT INTO tracks(path, size, mtime, title, artist, album, genre, cover, missing, added_at)
                 VALUES (?1, 0, 0, 't', 'a', ?2, NULLIF(?3, ''), NULLIF(?4, ''), ?5, 0)",
                rusqlite::params![format!("C:/m/{i}.flac"), album, genre, cover, missing],
            )
            .unwrap();
        }
        c
    }

    #[test]
    fn genres_merge_spellings_and_count_a_listed_track_under_each() {
        let c = library(&[
            ("Jazz", "A", "", false),
            ("Jazz", "B", "b.jpg", false),
            ("jazz", "A", "", false),
            ("Jazz; Soul", "C", "", false),
            ("Électro", "D", "", false),
            ("Électro", "G", "", false),
            ("electro", "D", "", false),
            ("Soul", "E", "", true),
            ("", "F", "", false),
        ]);
        let found: Vec<(String, i64, i64, Option<String>)> =
            groups(&c).unwrap().into_iter().map(|g| (g.name, g.tracks, g.albums, g.cover)).collect();
        assert_eq!(
            found,
            [
                // Named after its most common spelling, ordered without case or accents.
                ("Électro".into(), 3, 2, None),
                ("Jazz".into(), 4, 3, Some("b.jpg".into())),
                // The missing file does not count.
                ("Soul".into(), 1, 1, None),
            ]
        );
    }

    #[test]
    fn a_genre_names_every_tag_that_lists_it() {
        let c = library(&[
            ("Jazz", "A", "", false),
            ("jazz", "A", "", false),
            ("Jazz; Soul", "C", "", false),
            ("Acid Jazz", "D", "", false),
        ]);
        assert_eq!(tags(&c, "JAZZ").unwrap(), ["Jazz", "Jazz; Soul", "jazz"]);
        assert!(tags(&c, "Rock").unwrap().is_empty());
    }
}
