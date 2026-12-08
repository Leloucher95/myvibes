//! Synced lyrics: a `.lrc` file next to the track, then lyrics embedded in its tags, then
//! (only when the user allows it) LRCLIB, a free public lyrics database. Online answers are cached.

use crate::{AppState, CmdResult, err};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Manager};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    /// (seconds, line), sorted. Empty when only plain text is known.
    pub synced: Vec<(f64, String)>,
    pub plain: Option<String>,
    /// "fichier .lrc", "tags du fichier" or "LRCLIB".
    pub source: String,
    /// Match score of an online result (0..1); None for the file's own lyrics.
    #[serde(default)]
    pub confidence: Option<f32>,
    #[serde(default)]
    pub lrclib_id: Option<i64>,
}

/// Parses LRC text: `[mm:ss.xx]line`, several stamps per line allowed; metadata tags are skipped.
fn is_stamp(tag: &str) -> bool {
    tag.split_once(':').is_some_and(|(m, s)| m.trim().parse::<u32>().is_ok() && s.trim().parse::<f64>().is_ok())
}

/// Enhanced LRC carries word timings (`<00:09.08>`) and voice markers (`v1:`): lines are shown whole.
fn clean_line(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        match rest[open..].find('>') {
            Some(close) if is_stamp(&rest[open + 1..open + close]) => rest = &rest[open + close + 1..],
            _ => {
                out.push('<');
                rest = &rest[open + 1..];
            }
        }
    }
    out.push_str(rest);
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    match out.split_once(':') {
        Some((v, tail)) if v.len() > 1 && v.starts_with(['v', 'V']) && v[1..].bytes().all(|b| b.is_ascii_digit()) => {
            tail.trim_start().to_string()
        }
        _ => out,
    }
}

pub fn parse_lrc(text: &str) -> Vec<(f64, String)> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while let Some(end) = rest.strip_prefix('[').and_then(|r| r.find(']')) {
            let tag = &rest[1..=end];
            let Some((m, s)) = tag.split_once(':') else { break };
            match (m.trim().parse::<u32>(), s.trim().parse::<f64>()) {
                (Ok(m), Ok(s)) => stamps.push(m as f64 * 60.0 + s),
                _ => break, // [ar:...], [ti:...]: metadata, not a timestamp
            }
            rest = rest[end + 2..].trim_start();
        }
        if !stamps.is_empty() {
            let line = clean_line(rest);
            out.extend(stamps.into_iter().map(|t| (t, line.clone())));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

fn from_text(text: &str, source: &str) -> Option<Lyrics> {
    let synced = parse_lrc(text);
    if !synced.is_empty() {
        return Some(Lyrics { synced, plain: None, source: source.into(), confidence: None, lrclib_id: None });
    }
    let plain = text.trim();
    (!plain.is_empty()).then(|| Lyrics {
        synced: vec![],
        plain: Some(plain.into()),
        source: source.into(),
        confidence: None,
        lrclib_id: None,
    })
}

fn local(path: &Path) -> Option<Lyrics> {
    if let Some(l) = std::fs::read_to_string(path.with_extension("lrc")).ok().and_then(|t| from_text(&t, "fichier .lrc")) {
        return Some(l);
    }
    use lofty::prelude::*;
    let tagged = lofty::read_from_path(path).ok()?;
    let text = tagged.tags().iter().find_map(|t| t.get_string(ItemKey::Lyrics).map(str::to_string))?;
    from_text(&text, "tags du fichier")
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct LrcLib {
    #[serde(default)]
    id: i64,
    #[serde(default)]
    track_name: String,
    #[serde(default)]
    artist_name: String,
    #[serde(default)]
    album_name: String,
    #[serde(default)]
    duration: f64,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
    #[serde(default)]
    instrumental: bool,
}

/// Identifies a track for the lyrics cache and the user's choices.
fn track_key(artist: &str, title: &str, duration: f64) -> String {
    format!("{}\u{1f}{}\u{1f}{}", artist.to_lowercase(), title.to_lowercase(), duration.round())
}

fn lyrics_dir(app: &AppHandle) -> PathBuf {
    app.state::<AppState>().data_dir.join("lyrics")
}

fn cache_file(app: &AppHandle, artist: &str, title: &str, duration: f64) -> PathBuf {
    use sha2::{Digest, Sha256};
    // "v4": "nothing found" answers cached before file names were searched by their words are asked again.
    let key = format!("v4\u{1f}{}", track_key(artist, title, duration));
    let hex: String = Sha256::digest(key.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect();
    lyrics_dir(app).join(format!("{hex}.json"))
}

// Generic client name: no user or app identity is sent, only the track being looked up.
const UA: &str = "lrclib-client/1.0";

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).http_status_as_error(false).build().into()
}

fn get_json<T: serde::de::DeserializeOwned>(
    req: ureq::RequestBuilder<ureq::typestate::WithoutBody>,
) -> Result<Option<T>, String> {
    let mut resp = req.header("User-Agent", UA).call().map_err(|e| format!("LRCLIB : {e}"))?;
    match resp.status().as_u16() {
        200 => Ok(Some(serde_json::from_str(&resp.body_mut().read_to_string().map_err(err)?).map_err(err)?)),
        404 => Ok(None),
        s => Err(format!("LRCLIB a répondu {s}")),
    }
}

/// Search by cleaned artist + title; if nothing, by title alone, then by their words in any field.
/// Without an artist, the title's words are all there is. (LRCLIB cannot search lyrics text.)
fn search(artist: &str, title: &str) -> Result<Vec<LrcLib>, String> {
    let a = agent();
    let any = |q: String| get_json(a.get("https://lrclib.net/api/search").query("q", &q)).map(Option::unwrap_or_default);
    if no_artist(artist) {
        return any(keywords(title));
    }
    let (artist, title) = (clean_artist(artist), clean_title(title));
    let list: Vec<LrcLib> =
        get_json(a.get("https://lrclib.net/api/search").query("artist_name", &artist).query("track_name", &title))?
            .unwrap_or_default();
    if !list.is_empty() {
        return Ok(list);
    }
    let list: Vec<LrcLib> = get_json(a.get("https://lrclib.net/api/search").query("track_name", &title))?.unwrap_or_default();
    if !list.is_empty() {
        return Ok(list);
    }
    any(keywords(&format!("{artist} {title}")))
}

/// A record the user chose is kept on disk: it plays offline and is not asked again.
fn cached_by_id(dir: &Path, id: i64, fetch: impl FnOnce() -> Result<Option<LrcLib>, String>) -> Result<Option<LrcLib>, String> {
    let file = dir.join(format!("id-{id}.json"));
    if let Some(r) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<LrcLib>(&t).ok()) {
        return Ok(Some(r));
    }
    let r = fetch()?;
    if let Some(r) = &r {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(&file, serde_json::to_string(r).map_err(err)?);
    }
    Ok(r)
}

fn by_id(id: i64) -> Result<Option<LrcLib>, String> {
    get_json(agent().get(format!("https://lrclib.net/api/get/{id}")))
}

fn to_lyrics(r: &LrcLib, confidence: f32) -> Option<Lyrics> {
    let mut l = if r.instrumental {
        Lyrics {
            synced: vec![],
            plain: Some("(instrumental)".into()),
            source: "LRCLIB".into(),
            confidence: None,
            lrclib_id: None,
        }
    } else {
        r.synced_lyrics
            .as_deref()
            .and_then(|s| from_text(s, "LRCLIB"))
            .or_else(|| r.plain_lyrics.as_deref().and_then(|p| from_text(p, "LRCLIB")))?
    };
    l.confidence = Some(confidence);
    l.lrclib_id = Some(r.id);
    Some(l)
}

/// LRCLIB lookup, honouring the user's choice for this track. `Ok(None)` = nothing (cached too).
fn online(app: &AppHandle, artist: &str, title: &str, album: &str, duration: f64) -> Result<Option<Lyrics>, String> {
    match load_choice_in(&lyrics_dir(app), &track_key(artist, title, duration)) {
        Some(Choice::Rejected) => return Ok(None),
        Some(Choice::Lrclib(id)) => return Ok(cached_by_id(&lyrics_dir(app), id, || by_id(id))?.and_then(|r| to_lyrics(&r, 1.0))),
        None => {}
    }
    let cache = cache_file(app, artist, title, duration);
    if let Ok(t) = std::fs::read_to_string(&cache) {
        return Ok(serde_json::from_str::<Option<Lyrics>>(&t).ok().flatten());
    }
    // Looked up by the song's own title and main artist, not the video's packaging.
    let (ca, ct) = (clean_artist(artist), clean_title(title));
    let mut req = agent().get("https://lrclib.net/api/get").query("artist_name", &ca).query("track_name", &ct);
    if !album.is_empty() {
        req = req.query("album_name", album);
    }
    if duration > 0.0 {
        req = req.query("duration", format!("{}", duration.round() as i64));
    }
    // The exact lookup needs an artist.
    let exact: Option<LrcLib> = if no_artist(artist) { None } else { get_json(req)? };
    // The exact lookup also needs the album to match, which a downloaded file's album often won't.
    let picked = match exact {
        Some(r) => {
            let c = score(&r.track_name, &r.artist_name, r.duration, r.synced_lyrics.is_some(), title, artist, duration);
            Some((r, c))
        }
        None => auto_pick(search(artist, title)?, title, artist, duration),
    };
    let found = picked.and_then(|(r, c)| to_lyrics(&r, c));
    if let Some(dir) = cache.parent() {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(&cache, serde_json::to_string(&found).map_err(err)?);
    }
    Ok(found)
}

#[tauri::command]
pub async fn lyrics_get(
    path: String,
    artist: String,
    title: String,
    album: String,
    duration: f64,
    online_ok: bool,
    app: AppHandle,
) -> CmdResult<Option<Lyrics>> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(l) = local(Path::new(&path)) {
            return Ok(Some(l));
        }
        if online_ok && !title.trim().is_empty() {
            return online(&app, &artist, &title, &album, duration);
        }
        Ok(None)
    })
    .await
    .map_err(err)?
}

/// Words that mark a bracketed or trailing part of a title as packaging, not as the song.
const NOISE: &[&str] = &[
    "official",
    "officiel",
    "officielle",
    "video",
    "vidéo",
    "audio",
    "lyrics",
    "lyric",
    "paroles",
    "letra",
    "letras",
    "clip",
    "visualizer",
    "visualiser",
    "hd",
    "hq",
    "4k",
    "explicit",
    "remaster",
    "remastered",
    "feat",
    "ft",
];

fn has_word(text: &str, words: &[&str]) -> bool {
    let t = text.to_lowercase();
    t.split(|c: char| !c.is_alphanumeric()).any(|w| words.contains(&w))
}

/// Cuts `s` at the first of `markers` (ASCII-lowercase search keeps byte offsets valid).
fn cut_at<'a>(s: &'a str, markers: &[&str]) -> &'a str {
    let lower = s.to_ascii_lowercase();
    markers.iter().filter_map(|m| lower.find(m)).min().map_or(s, |i| &s[..i])
}

fn tidy(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches([' ', '-']).trim().to_string()
}

/// Title as a video platform writes it, reduced to the song's title (versions such as live or remix are kept).
pub fn clean_title(s: &str) -> String {
    // 1. Bracketed packaging: "(Official Video)", "[Lyrics]", "(feat. X)"…
    let mut out = String::new();
    let mut rest = s;
    while let Some(open) = rest.find(['(', '[']) {
        let close_char = if rest[open..].starts_with('(') { ')' } else { ']' };
        let Some(len) = rest[open..].find(close_char) else { break };
        let inner = &rest[open + 1..open + len];
        out.push_str(&rest[..open]);
        if has_word(inner, VARIANTS) {
            // "(Official Live Video)" -> "(Live)": the version matters, the packaging does not.
            let kept: Vec<&str> = inner.split_whitespace().filter(|w| !has_word(w, NOISE)).collect();
            let (o, c) = if close_char == ')' { ('(', ')') } else { ('[', ']') };
            out.push_str(&format!("{o}{}{c}", kept.join(" ")));
        } else if !has_word(inner, NOISE) {
            out.push_str(&rest[open..=open + len]);
        }
        rest = &rest[open + len + 1..];
    }
    out.push_str(rest);
    // 2. Featured artists outside brackets.
    let t = cut_at(&out, &[" feat. ", " feat ", " ft. ", " ft ", " featuring "]).to_string();
    // 3. A trailing " - Remastered 2011" / " - Official Video".
    let t = match t.rfind(" - ") {
        Some(i) if has_word(&t[i..], &["remaster", "remastered", "official", "officiel"]) => t[..i].to_string(),
        _ => t,
    };
    tidy(&t)
}

/// What a raw file name adds around the song: "carla_morrison_disfruto_letra_mp3_2932".
const FILE_NOISE: &[&str] = &["mp3", "m4a", "mp4", "128k", "256k", "320k", "kbps"];

fn no_artist(artist: &str) -> bool {
    let a = clean_artist(artist);
    a.is_empty() || a == crate::library::scan::UNKNOWN_ARTIST
}

/// The words of a title that name the song: separators, packaging and a trailing serial number dropped.
fn keywords(title: &str) -> String {
    let cleaned = clean_title(&title.replace('_', " ")).to_lowercase();
    let mut words: Vec<&str> = cleaned
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !NOISE.contains(w) && !FILE_NOISE.contains(w))
        .collect();
    while words.len() > 1 && words.last().is_some_and(|w| w.bytes().all(|b| b.is_ascii_digit())) {
        words.pop();
    }
    words.join(" ")
}

/// Main artist only: no " - Topic" channel suffix, no VEVO, no featured artists.
/// "&" and " x " are kept: they are part of many duo and band names.
pub fn clean_artist(s: &str) -> String {
    let mut a = cut_at(s, &[" feat. ", " feat ", " ft. ", " ft ", " featuring ", ", "]).trim().to_string();
    if a.to_ascii_lowercase().ends_with(" - topic") {
        a.truncate(a.len() - " - topic".len());
    }
    if a.len() > 4 && a.to_ascii_lowercase().ends_with("vevo") {
        a.truncate(a.len() - 4);
    }
    tidy(&a)
}

/// Dice coefficient on folded word sets (accents and case ignored), 0..1.
fn similarity(a: &str, b: &str) -> f32 {
    use std::collections::HashSet;
    let words = |s: &str| -> HashSet<String> {
        crate::library::scan::fold(s)
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
    };
    let (x, y) = (words(a), words(b));
    if x.is_empty() || y.is_empty() {
        return 0.0;
    }
    2.0 * x.intersection(&y).count() as f32 / (x.len() + y.len()) as f32
}

/// Versions that must not be confused with the studio recording.
const VARIANTS: &[&str] =
    &["live", "remix", "acoustic", "acoustique", "instrumental", "karaoke", "cover", "sped", "slowed", "nightcore", "version"];

/// How well an LRCLIB record matches the track, 0..1 (shown to the user as "correspondance").
pub fn score(
    cand_title: &str,
    cand_artist: &str,
    cand_duration: f64,
    synced: bool,
    title: &str,
    artist: &str,
    duration: f64,
) -> f32 {
    let (ct, t) = (clean_title(cand_title), clean_title(title));
    let dur = if cand_duration <= 0.0 || duration <= 0.0 {
        0.5
    } else {
        let d = (cand_duration - duration).abs();
        if d <= 2.0 { 1.0 } else { (1.0 - (d - 2.0) / 8.0).max(0.0) as f32 }
    };
    let base = if no_artist(artist) {
        // No artist to compare: the title's words must be the candidate's artist and title together.
        0.8 * similarity(&format!("{} {ct}", clean_artist(cand_artist)), &keywords(title)) + 0.2 * dur
    } else {
        0.4 * similarity(&ct, &t) + 0.4 * similarity(&clean_artist(cand_artist), &clean_artist(artist)) + 0.2 * dur
    };
    // Synced lyrics break ties without lifting a poor match.
    let mut s = base * 0.95 + if synced { 0.05 } else { 0.0 };
    if has_word(&ct, VARIANTS) != has_word(&t, VARIANTS) {
        // A remix keeps the song's words: below the original, above another artist's song.
        s *= 0.7;
    }
    s.min(1.0)
}

/// What the user decided for a track: a given LRCLIB record, or "none of them is right".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", content = "id")]
enum Choice {
    Lrclib(i64),
    Rejected,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    id: i64,
    track_name: String,
    artist_name: String,
    album_name: String,
    duration: f64,
    synced: bool,
    score: f32,
}

type Choices = std::collections::BTreeMap<String, Choice>;

fn read_choices(dir: &Path) -> Choices {
    std::fs::read_to_string(dir.join("choices.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn load_choice_in(dir: &Path, key: &str) -> Option<Choice> {
    read_choices(dir).remove(key)
}

/// `None` forgets the choice (automatic matching again).
fn save_choice_in(dir: &Path, key: &str, c: Option<Choice>) -> Result<(), String> {
    let mut all = read_choices(dir);
    match c {
        Some(c) => all.insert(key.to_string(), c),
        None => all.remove(key),
    };
    std::fs::create_dir_all(dir).map_err(err)?;
    std::fs::write(dir.join("choices.json"), serde_json::to_string_pretty(&all).map_err(err)?).map_err(err)
}

const MAX_CANDIDATES: usize = 15;

fn rank(list: Vec<LrcLib>, title: &str, artist: &str, duration: f64) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = list
        .into_iter()
        .filter(|r| r.instrumental || r.synced_lyrics.is_some() || r.plain_lyrics.is_some())
        .map(|r| Candidate {
            score: score(&r.track_name, &r.artist_name, r.duration, r.synced_lyrics.is_some(), title, artist, duration),
            synced: r.synced_lyrics.is_some(),
            id: r.id,
            track_name: r.track_name,
            artist_name: r.artist_name,
            album_name: r.album_name,
            duration: r.duration,
        })
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out.truncate(MAX_CANDIDATES);
    out
}

/// Taken without asking only when it clearly matches: score 0.70 or more and, when both are
/// known, a duration within 5 s (otherwise it is probably another version).
fn auto_pick(list: Vec<LrcLib>, title: &str, artist: &str, duration: f64) -> Option<(LrcLib, f32)> {
    let best = rank(list.clone(), title, artist, duration)
        .into_iter()
        .find(|c| c.score >= 0.70 && (duration <= 0.0 || c.duration <= 0.0 || (c.duration - duration).abs() <= 5.0))?;
    list.into_iter().find(|r| r.id == best.id).map(|r| (r, best.score))
}

#[tauri::command]
pub async fn lyrics_candidates(artist: String, title: String, duration: f64) -> CmdResult<Vec<Candidate>> {
    tauri::async_runtime::spawn_blocking(move || Ok(rank(search(&artist, &title)?, &title, &artist, duration)))
        .await
        .map_err(err)?
}

/// The user's pick for this track: an LRCLIB record (`Some(id)`) or "none is right" (`None`).
#[tauri::command]
pub async fn lyrics_choose(
    artist: String,
    title: String,
    duration: f64,
    id: Option<i64>,
    app: AppHandle,
) -> CmdResult<Option<Lyrics>> {
    tauri::async_runtime::spawn_blocking(move || {
        let key = track_key(&artist, &title, duration);
        let dir = lyrics_dir(&app);
        match id {
            Some(id) => {
                save_choice_in(&dir, &key, Some(Choice::Lrclib(id)))?;
                Ok(cached_by_id(&dir, id, || by_id(id))?.and_then(|r| to_lyrics(&r, 1.0)))
            }
            None => {
                save_choice_in(&dir, &key, Some(Choice::Rejected))?;
                Ok(None)
            }
        }
    })
    .await
    .map_err(err)?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: i64, title: &str, artist: &str, d: f64, synced: bool) -> LrcLib {
        LrcLib {
            id,
            track_name: title.into(),
            artist_name: artist.into(),
            album_name: String::new(),
            duration: d,
            synced_lyrics: synced.then(|| "[00:01.00]x".into()),
            plain_lyrics: Some("x".into()),
            instrumental: false,
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("myvibes-lyrics-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn choices_round_trip() {
        let dir = temp_dir("choices");
        save_choice_in(&dir, "a|b|200", Some(Choice::Lrclib(42))).unwrap();
        assert_eq!(load_choice_in(&dir, "a|b|200"), Some(Choice::Lrclib(42)));
        save_choice_in(&dir, "a|b|200", None).unwrap();
        assert_eq!(load_choice_in(&dir, "a|b|200"), None);
        assert_eq!(load_choice_in(&temp_dir("missing"), "x"), None);
    }

    #[test]
    fn rejected_choice_is_kept() {
        let dir = temp_dir("rejected");
        save_choice_in(&dir, "k", Some(Choice::Rejected)).unwrap();
        save_choice_in(&dir, "other", Some(Choice::Lrclib(1))).unwrap();
        assert_eq!(load_choice_in(&dir, "k"), Some(Choice::Rejected));
    }

    #[test]
    fn candidates_are_ranked() {
        let list = vec![
            rec(1, "Get Lucky (Remix)", "Daft Punk", 248.0, true),
            rec(2, "Get Lucky", "Daft Punk", 248.0, true),
            rec(3, "Get Lucky", "Someone", 248.0, false),
        ];
        let r = rank(list, "Get Lucky", "Daft Punk", 248.0);
        assert_eq!(r.iter().map(|c| c.id).collect::<Vec<_>>(), vec![2, 1, 3]);
        assert!(r[0].score > r[1].score && r[0].synced);
        let many: Vec<LrcLib> = (0..30).map(|i| rec(i, "X", "Y", 1.0, false)).collect();
        assert_eq!(rank(many, "X", "Y", 1.0).len(), 15);
    }

    #[test]
    fn scores_candidates() {
        let exact = score("Get Lucky", "Daft Punk", 248.0, true, "Get Lucky", "Daft Punk", 248.0);
        assert!(exact >= 0.95, "exact {exact}");
        assert!(score("Get Lucky", "Someone Else", 248.0, true, "Get Lucky", "Daft Punk", 248.0) < 0.65);
        let remix = score("Get Lucky (Remix)", "Daft Punk", 248.0, true, "Get Lucky", "Daft Punk", 248.0);
        assert!(exact - remix >= 0.3, "remix {remix}");
        let far = score("Get Lucky", "Daft Punk", 278.0, true, "Get Lucky", "Daft Punk", 248.0);
        assert!(exact - far >= 0.15, "far {far}");
        assert_eq!(similarity("Café", "cafe"), 1.0);
    }

    #[test]
    fn cleans_titles() {
        assert_eq!(clean_title("Get Lucky (Official Audio) ft. Pharrell Williams"), "Get Lucky");
        assert_eq!(clean_title("Bohemian Rhapsody - Remastered 2011"), "Bohemian Rhapsody");
        assert_eq!(clean_title("Song [Lyrics]"), "Song");
        assert_eq!(clean_title("Title (feat. X) [Official Video]"), "Title");
        assert_eq!(clean_title("Hello (Clip officiel)"), "Hello");
        assert_eq!(clean_title("Song (Live at Wembley)"), "Song (Live at Wembley)");
        assert_eq!(clean_title("Song (Remix)"), "Song (Remix)");
    }

    #[test]
    fn keeps_live_and_acoustic_tags_from_video_titles() {
        assert_eq!(clean_title("Song (Official Live Video)"), "Song (Live)");
        assert_eq!(clean_title("Song (Acoustic Audio)"), "Song (Acoustic)");
        assert_eq!(clean_title("Song - Live Version"), "Song - Live Version");
        let studio = score("Song", "A", 0.0, true, "Song (Official Live Video)", "A", 0.0);
        let live = score("Song (Live)", "A", 0.0, true, "Song (Official Live Video)", "A", 0.0);
        assert!(live > studio, "live {live} studio {studio}");
    }

    #[test]
    fn chosen_record_is_served_from_cache() {
        let dir = temp_dir("byid");
        let mut calls = 0;
        let first = cached_by_id(&dir, 7, || {
            calls += 1;
            Ok(Some(rec(7, "S", "A", 100.0, true)))
        })
        .unwrap();
        assert_eq!(first.map(|r| r.id), Some(7));
        let again =
            cached_by_id(&dir, 7, || -> Result<Option<LrcLib>, String> { panic!("network used although cached") }).unwrap();
        assert_eq!(again.map(|r| r.id), Some(7));
        assert_eq!(calls, 1);
    }

    #[test]
    fn cleans_artists() {
        assert_eq!(clean_artist("Daft Punk - Topic"), "Daft Punk");
        assert_eq!(clean_artist("Daft Punk feat. Pharrell"), "Daft Punk");
        assert_eq!(clean_artist("AdeleVEVO"), "Adele");
    }

    #[test]
    fn strips_word_timings_and_voice_markers() {
        let l = parse_lrc(
            "[00:08.88]v1:<00:08.88>I <00:09.08> <00:09.08>know <00:09.288> <00:09.288>nothing <00:09.816>
[00:12.77]v2: <00:12.775>The <00:13.072>table's
[00:20.00]Ratio 3:1 <3
[00:25.00]<00:25.00>",
        );
        assert_eq!(l[0], (8.88, "I know nothing".to_string()));
        assert_eq!(l[1], (12.77, "The table's".to_string()));
        assert_eq!(l[2], (20.0, "Ratio 3:1 <3".to_string()));
        assert_eq!(l[3], (25.0, String::new()));
    }

    #[test]
    fn parses_lrc_with_metadata_and_repeated_stamps() {
        let l = parse_lrc("[ar:Someone]\n[ti:Song]\n[00:12.50]First\n[01:02.00][00:05]Chorus\nnot a line\n[00:20.25] Last ");
        assert_eq!(l, vec![(5.0, "Chorus".into()), (12.5, "First".into()), (20.25, "Last".into()), (62.0, "Chorus".into())]);
    }

    #[test]
    fn auto_pick_takes_a_close_synced_match_only() {
        let list = vec![
            rec(1, "S", "A", 200.0, true),
            rec(2, "S", "A", 181.0, false),
            rec(3, "S", "A", 183.0, true),
            rec(4, "S", "A", 240.0, true),
        ];
        let (best, conf) = auto_pick(list, "S", "A", 180.0).unwrap();
        assert_eq!(best.id, 3);
        assert!(conf >= 0.7);
        assert!(
            auto_pick(vec![rec(1, "S", "A", 200.0, true)], "S", "A", 180.0).is_none(),
            "another version (20 s longer) is not taken"
        );
        assert!(
            auto_pick(vec![rec(1, "Other song", "Someone", 180.0, true)], "S", "A", 180.0).is_none(),
            "a poor match is not taken"
        );
    }

    #[test]
    fn raw_file_name_without_artist_is_matched_by_its_words() {
        let raw = "carla_morrison_disfruto_letra_mp3_2932";
        assert_eq!(keywords(raw), "carla morrison disfruto");
        assert_eq!(keywords("1979"), "1979", "a number alone is a title");
        assert_eq!(clean_title("Carla Morrison - Disfruto (letra)"), "Carla Morrison - Disfruto");
        let list = vec![
            rec(1, "Disfruto (Amice Remix)", "Carla Morrison", 264.0, true),
            rec(2, "Carla Morrison - Disfruto (letra)", "Carla Morrison", 247.0, true),
            rec(3, "Disfruto", "Otra", 247.0, true),
        ];
        let (best, conf) = auto_pick(list, raw, crate::library::scan::UNKNOWN_ARTIST, 247.0).unwrap();
        assert_eq!(best.id, 2);
        assert!(conf >= 0.9, "conf {conf}");
        assert!(
            auto_pick(vec![rec(3, "Disfruto", "Otra", 247.0, true)], raw, "", 247.0).is_none(),
            "same title by someone the file name does not mention is not taken"
        );
    }

    #[test]
    fn plain_text_is_kept_when_not_synced() {
        let l = from_text("Just words\nno stamps", "tags du fichier").unwrap();
        assert!(l.synced.is_empty());
        assert_eq!(l.plain.as_deref(), Some("Just words\nno stamps"));
        assert!(from_text("  \n", "x").is_none());
    }
}
