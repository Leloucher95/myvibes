//! The day's mixes: one per genre family the listener plays most, renewed each day.
use super::scan::{fnv1a, fold};
use super::{Track, genre, query_tracks};
use crate::{AppState, CmdResult, db, err};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use tauri::State;

/// Genre families: a genre belongs to the family whose name ends last in it ("dance pop" is Pop,
/// "pop rap" is Hip-hop), the longer name winning a tie. Names are folded words.
const FAMILIES: &[(&str, &str, &[&str])] = &[
    ("hiphop", "Hip-hop", &["hip hop", "hiphop", "rap", "trap", "drill", "grime", "boom bap", "gangsta"]),
    ("rnb", "R&B et soul", &["r and b", "rnb", "r n b", "rhythm and blues", "soul", "neo soul", "funk"]),
    ("pop", "Pop", &["pop", "synthpop", "synth pop", "electropop"]),
    ("kpop", "K-pop", &["k pop", "kpop"]),
    ("jpop", "J-pop", &["j pop", "jpop", "anime"]),
    ("rock", "Rock", &["rock", "grunge", "shoegaze", "post rock"]),
    ("metal", "Metal", &["metal", "metalcore", "deathcore", "thrash", "doom"]),
    ("punk", "Punk", &["punk", "hardcore", "emo"]),
    ("indie", "Indie", &["indie", "alternative"]),
    (
        "electronic",
        "Électro",
        &[
            "electronic",
            "electronica",
            "electro",
            "edm",
            "house",
            "techno",
            "trance",
            "dubstep",
            "drum and bass",
            "dnb",
            "jungle",
            "dance",
            "disco",
            "garage",
            "synthwave",
        ],
    ),
    (
        "chill",
        "Chill et lo-fi",
        &["lofi", "lo fi", "chillhop", "chill", "chillout", "ambient", "downtempo", "trip hop", "lounge", "new age"],
    ),
    ("jazz", "Jazz", &["jazz", "bebop", "swing", "bossa nova", "big band"]),
    ("blues", "Blues", &["blues"]),
    (
        "classical",
        "Classique",
        &["classical", "classique", "musique classique", "orchestral", "baroque", "opera", "symphony", "chamber music"],
    ),
    ("soundtrack", "Bandes originales", &["soundtrack", "score", "ost", "bande originale", "musique de film"]),
    ("country", "Country", &["country", "bluegrass", "americana"]),
    ("folk", "Folk", &["folk", "acoustic", "singer songwriter", "celtic"]),
    ("latin", "Latino", &["latin", "latino", "reggaeton", "salsa", "bachata", "cumbia", "merengue"]),
    ("reggae", "Reggae", &["reggae", "dancehall", "dub", "ska"]),
    (
        "afro",
        "Afro",
        &[
            "afro",
            "afrobeat",
            "afrobeats",
            "afropop",
            "amapiano",
            "highlife",
            "coupe decale",
            "ndombolo",
            "makossa",
            "soukous",
            "rumba congolaise",
        ],
    ),
    ("zouk", "Zouk et kompa", &["zouk", "kompa", "konpa", "kizomba"]),
    ("chanson", "Chanson française", &["chanson", "chanson francaise", "variete", "variete francaise"]),
    ("gospel", "Gospel", &["gospel", "worship", "christian", "louange", "praise"]),
];

/// Tags that say nothing about how a song sounds.
const IGNORED: &[&str] = &[
    "other", "others", "unknown", "misc", "music", "musique", "general", "various", "divers", "autre", "autres", "inconnu",
    "genre", "none", "default",
];

/// A library with fewer songs gets no mix.
pub const MIN_LIBRARY: usize = 30;
/// Songs a family needs to be considered for a mix.
const MIN_CORE: usize = 12;
/// A mix shorter than this is left out.
const MIN_SONGS: usize = 20;
/// The length a mix aims for.
const TARGET: usize = 40;
/// One artist takes at most a fifth of a full mix.
const ARTIST_CAP: usize = TARGET / 5;
const MAX_MIXES: usize = 5;

pub struct Song {
    pub id: i64,
    pub artist: String,
    pub genre: Option<String>,
    pub plays: i64,
}

#[derive(Debug, Clone)]
pub struct Mix {
    pub key: String,
    pub label: String,
    /// The two artists heard most in the mix.
    pub artists: Vec<String>,
    pub ids: Vec<i64>,
}

/// Folded words of a genre name, "&" read as "and".
fn words(name: &str) -> String {
    fold(name).replace('&', " and ").split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// The family a genre name belongs to, if any.
pub fn family(name: &str) -> Option<&'static str> {
    let padded = format!(" {} ", words(name));
    let mut best: Option<(&'static str, usize, usize)> = None;
    for (key, _, names) in FAMILIES {
        for n in *names {
            if let Some(at) = padded.rfind(&format!(" {n} ")) {
                let end = at + n.len();
                if best.is_none_or(|(_, e, l)| end > e || (end == e && n.len() > l)) {
                    best = Some((key, end, n.len()));
                }
            }
        }
    }
    best.map(|b| b.0)
}

/// The families a genre tag names; a genre outside them is a family of its own (`tag:` + its words).
fn families_of(tag: &str, labels: &mut HashMap<String, String>) -> Vec<String> {
    let mut out = Vec::new();
    for name in genre::names(tag) {
        let w = words(&name);
        if w.is_empty() || IGNORED.contains(&w.as_str()) || w.chars().all(|c| c.is_ascii_digit() || c == ' ') {
            continue;
        }
        let key = family(&name).map_or_else(|| format!("tag:{w}"), str::to_string);
        labels
            .entry(key.clone())
            .or_insert_with(|| FAMILIES.iter().find(|f| f.0 == key).map_or(name.clone(), |f| f.1.to_string()));
        if !out.contains(&key) {
            out.push(key);
        }
    }
    out
}

/// The day's mixes of `songs`: the families played most first. The same `day` gives the same mixes.
pub fn build(songs: &[Song], day: i64) -> Vec<Mix> {
    if songs.len() < MIN_LIBRARY {
        return Vec::new();
    }
    let mut labels = HashMap::new();
    let mut fams: Vec<Vec<String>> =
        songs.iter().map(|s| s.genre.as_deref().map_or_else(Vec::new, |g| families_of(g, &mut labels))).collect();
    // An untagged song takes its artist's most tagged family.
    let mut per_artist: HashMap<String, HashMap<String, usize>> = HashMap::new();
    for (s, f) in songs.iter().zip(&fams) {
        for k in f {
            *per_artist.entry(fold(&s.artist)).or_default().entry(k.clone()).or_default() += 1;
        }
    }
    for (s, f) in songs.iter().zip(fams.iter_mut()) {
        if f.is_empty()
            && let Some(counts) = per_artist.get(&fold(&s.artist))
            && let Some((top, _)) = counts.iter().max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
        {
            f.push(top.clone());
        }
    }
    let mut members: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut plays: HashMap<&str, f64> = HashMap::new();
    for (i, f) in fams.iter().enumerate() {
        for k in f {
            members.entry(k).or_default().push(i);
            *plays.entry(k).or_default() += songs[i].plays as f64 / f.len() as f64;
        }
    }
    // Plays first; among unplayed families the larger one leads.
    let rank = |k: &str| plays[k] + 0.01 * members[k].len() as f64;
    let mut ranked: Vec<&str> = members.iter().filter(|(_, m)| m.len() >= MIN_CORE).map(|(k, _)| *k).collect();
    ranked.sort_by(|a, b| rank(b).total_cmp(&rank(a)).then_with(|| a.cmp(b)));
    ranked.into_iter().filter_map(|k| mix(songs, &members[k], k, &labels[k], day)).take(MAX_MIXES).collect()
}

fn mix(songs: &[Song], core: &[usize], key: &str, label: &str, day: i64) -> Option<Mix> {
    let shuffled = |mut v: Vec<usize>| {
        v.sort_by_key(|i| fnv1a(format!("{day}|{key}|{}", songs[*i].id).as_bytes()));
        v
    };
    let mut pool = shuffled(core.to_vec());
    if pool.len() < MIN_SONGS {
        // A small family adds its own artists' other songs, never whole neighbouring families.
        let artists: HashSet<String> = core.iter().map(|i| fold(&songs[*i].artist)).collect();
        let extra = (0..songs.len()).filter(|i| !core.contains(i) && artists.contains(&fold(&songs[*i].artist))).collect();
        pool.extend(shuffled(extra));
    }
    if pool.len() < MIN_SONGS {
        return None;
    }
    let (mut picked, mut skipped, mut count) = (Vec::new(), Vec::new(), HashMap::<String, usize>::new());
    for i in pool {
        if picked.len() == TARGET {
            break;
        }
        let n = count.entry(fold(&songs[i].artist)).or_default();
        if *n < ARTIST_CAP {
            *n += 1;
            picked.push(i);
        } else {
            skipped.push(i);
        }
    }
    picked.extend(skipped.into_iter().take(MIN_SONGS.saturating_sub(picked.len())));
    let mut heard: HashMap<&str, usize> = HashMap::new();
    for i in &picked {
        *heard.entry(&songs[*i].artist).or_default() += 1;
    }
    let mut artists: Vec<(&str, usize)> = heard.into_iter().collect();
    artists.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    Some(Mix {
        key: key.to_string(),
        label: format!("Mix {label}"),
        artists: artists.into_iter().take(2).map(|a| a.0.to_string()).collect(),
        ids: picked.into_iter().map(|i| songs[i].id).collect(),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MixView {
    key: String,
    label: String,
    artists: Vec<String>,
    tracks: Vec<Track>,
}

/// The day's mixes, with their tracks in play order.
#[tauri::command]
pub async fn library_mixes(state: State<'_, AppState>) -> CmdResult<Vec<MixView>> {
    let c = state.db.lock().map_err(err)?;
    let mut st = c
        .prepare("SELECT t.id, t.artist, t.genre, (SELECT count(*) FROM plays p WHERE p.track_id = t.id) FROM tracks t WHERE t.missing = 0")
        .map_err(err)?;
    let songs = st
        .query_map([], |r| Ok(Song { id: r.get(0)?, artist: r.get(1)?, genre: r.get(2)?, plays: r.get(3)? }))
        .map_err(err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(err)?;
    let mut out = Vec::new();
    for m in build(&songs, db::now() / 86_400) {
        // Ids come from the database: numbers only, safe to list in the query.
        let ids = m.ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        let mut tracks = query_tracks(&c, &format!("WHERE t.id IN ({ids})"), &[]).map_err(err)?;
        tracks.sort_by_key(|t| m.ids.iter().position(|id| *id == t.id));
        out.push(MixView { key: m.key, label: m.label, artists: m.artists, tracks });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_genre_belongs_to_the_family_its_last_words_name() {
        assert_eq!(family("Smooth Jazz"), Some("jazz"));
        assert_eq!(family("dance pop"), Some("pop"));
        assert_eq!(family("pop rap"), Some("hiphop"));
        assert_eq!(family("Hip-Hop/Rap"), Some("hiphop"));
        assert_eq!(family("R&B"), Some("rnb"));
        assert_eq!(family("Drum & Bass"), Some("electronic"));
        assert_eq!(family("Coupé-Décalé"), Some("afro"));
        assert_eq!(family("Variété française"), Some("chanson"));
        assert_eq!(family("Polka"), None);
    }

    fn song(id: i64, artist: &str, genre: Option<&str>, plays: i64) -> Song {
        Song { id, artist: artist.into(), genre: genre.map(Into::into), plays }
    }

    /// 25 jazz songs by 5 artists, 15 rock songs by 3 artists played more, 6 untagged songs.
    fn library() -> Vec<Song> {
        let mut s = Vec::new();
        for i in 0..25 {
            s.push(song(i, &format!("Jazz {}", i % 5), Some(if i % 2 == 0 { "Jazz" } else { "Smooth Jazz; Soul" }), 0));
        }
        for i in 25..40 {
            s.push(song(i, &format!("Rock {}", i % 3), Some("Rock"), 3));
        }
        for i in 40..46 {
            s.push(song(i, "Jazz 0", None, 0));
        }
        s
    }

    #[test]
    fn a_family_with_enough_songs_makes_a_mix_that_spreads_its_artists() {
        let mixes = build(&library(), 100);
        let jazz = mixes.iter().find(|m| m.key == "jazz").expect("a jazz mix");
        assert_eq!(jazz.label, "Mix Jazz");
        assert!(jazz.ids.iter().all(|id| *id < 25 || *id >= 40), "only jazz songs: {:?}", jazz.ids);
        // "Jazz 0" has 11 songs (6 untagged, taking its family): it keeps a fifth of a full mix.
        let by_artist = |a: &str| jazz.ids.iter().filter(|id| library()[**id as usize].artist == a).count();
        assert_eq!(by_artist("Jazz 0"), 8);
        assert!(jazz.ids.iter().any(|id| *id >= 40), "untagged songs join their artist's family");
        assert_eq!(jazz.ids.len(), 28);
        assert_eq!(jazz.artists.len(), 2);
    }

    #[test]
    fn a_family_too_small_for_a_mix_makes_none() {
        // 15 rock songs: enough to count, too few for a 20-song mix.
        assert!(build(&library(), 100).iter().all(|m| m.key != "rock"));
    }

    #[test]
    fn the_families_played_most_come_first() {
        let mut lib = library();
        for i in 25..40 {
            lib.push(song(i + 100, &format!("Rock {}", i % 3), Some("Hard Rock"), 3));
        }
        let keys: Vec<String> = build(&lib, 100).into_iter().map(|m| m.key).collect();
        assert_eq!(keys[0], "rock");
        assert!(keys.contains(&"jazz".to_string()));
    }

    #[test]
    fn the_same_day_gives_the_same_mixes_and_another_day_another_order() {
        let a = build(&library(), 100);
        assert_eq!(a[0].ids, build(&library(), 100)[0].ids);
        assert_ne!(a[0].ids, build(&library(), 101)[0].ids);
    }

    #[test]
    fn a_small_library_gets_no_mix() {
        assert!(build(&library()[..29], 100).is_empty());
    }
}
