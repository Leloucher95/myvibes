//! Lyrics of a track, in this order: a file the user imported for it, a `.lrc` file next to it (same
//! name, or `Artist - Title.lrc`), lyrics embedded in its tags, then (only when the user allows it)
//! LRCLIB, a free public lyrics database. Every lookup returns a report that says what was checked
//! and why nothing is shown. Answers, choices, imported texts and search corrections live in
//! `<data_dir>/lyrics/`: never in, next to or over the audio file.

use crate::{AppState, CmdResult, err};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const SRC_IMPORTED: &str = "fichier importé";
const SRC_LRC: &str = "fichier .lrc";
const SRC_TAGS: &str = "tags du fichier";
const SRC_MARK: &str = "marqué par vous";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    /// (seconds, line), sorted. Empty when only plain text is known: timings are never invented.
    pub synced: Vec<(f64, String)>,
    pub plain: Option<String>,
    /// "fichier importé", "fichier .lrc", "tags du fichier", "marqué par vous" or the provider's name.
    pub source: String,
    /// Match score of an online result (0..1); None for the file's own lyrics.
    #[serde(default)]
    pub confidence: Option<f32>,
    #[serde(default)]
    pub lrclib_id: Option<i64>,
    /// The track has no words (the provider says so, or the user marked it).
    #[serde(default)]
    pub instrumental: bool,
}

impl Lyrics {
    fn empty(source: &str) -> Self {
        Lyrics { synced: vec![], plain: None, source: source.into(), confidence: None, lrclib_id: None, instrumental: false }
    }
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
        return Some(Lyrics { synced, ..Lyrics::empty(source) });
    }
    let plain = text.trim();
    (!plain.is_empty()).then(|| Lyrics { plain: Some(plain.into()), ..Lyrics::empty(source) })
}

/// Text of a lyrics file: UTF-8 with or without BOM, UTF-16 LE/BE with BOM, otherwise Windows-1252
/// (what Notepad and most Windows lyrics tools wrote before UTF-8).
fn decode_text(b: &[u8]) -> String {
    let utf16 = |b: &[u8], unit: fn([u8; 2]) -> u16| {
        String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|&c| unit(c)).collect::<Vec<_>>())
    };
    if let Some(r) = b.strip_prefix(b"\xEF\xBB\xBF") {
        return String::from_utf8_lossy(r).into_owned();
    }
    if let Some(r) = b.strip_prefix(b"\xFF\xFE") {
        return utf16(r, u16::from_le_bytes);
    }
    if let Some(r) = b.strip_prefix(b"\xFE\xFF") {
        return utf16(r, u16::from_be_bytes);
    }
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => b.iter().map(|&c| cp1252(c)).collect(),
    }
}

/// Windows-1252 is Latin-1 except 0x80..0x9F; its five unassigned bytes keep their C1 code point (as WHATWG does).
fn cp1252(b: u8) -> char {
    const HIGH: [u16; 32] = [
        0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x8D, 0x017D, 0x8F,
        0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E,
        0x0178,
    ];
    match b {
        0x80..=0x9F => char::from_u32(HIGH[(b - 0x80) as usize] as u32).unwrap_or('\u{FFFD}'),
        _ => b as char,
    }
}

/// `Artist - Title.lrc` in the track's folder, as a person would name it from the tags, without
/// the characters Windows forbids in a file name. Only that exact name is tried.
fn named_lrc(path: &Path, artist: &str, title: &str) -> Option<PathBuf> {
    if no_artist(artist) || title.trim().is_empty() {
        return None;
    }
    let name: String = format!("{} - {}", artist.trim(), title.trim())
        .chars()
        .filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') && !c.is_control())
        .collect();
    let p = path.with_file_name(format!("{}.lrc", name.trim_end_matches(['.', ' '])));
    (p != path.with_extension("lrc")).then_some(p)
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The track's own lyrics: `.lrc` of the same name, `Artist - Title.lrc`, then its tags.
fn local(t: &Track, report: &mut Report) -> Option<Lyrics> {
    let path = Path::new(t.path);
    path.file_name()?;
    let mut files = vec![(Source::Lrc, path.with_extension("lrc"))];
    files.extend(named_lrc(path, t.artist, t.title).map(|p| (Source::NamedLrc, p)));
    for (kind, file) in files {
        let found = std::fs::read(&file).ok().and_then(|b| from_text(&decode_text(&b), SRC_LRC));
        report.step(kind, file_name(&file), found.is_some() as usize);
        if found.is_some() {
            return found;
        }
    }
    use lofty::prelude::*;
    let text = lofty::read_from_path(path)
        .ok()
        .and_then(|tagged| tagged.tags().iter().find_map(|t| t.get_string(ItemKey::Lyrics).map(str::to_string)));
    let found = text.and_then(|t| from_text(&t, SRC_TAGS));
    report.step(Source::Tags, String::new(), found.is_some() as usize);
    found
}

/// A lyrics record as LRCLIB returns it (another provider would map its answers to this).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct Record {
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

// ---------------------------------------------------------------------------------------------
// Provider: the HTTP call is injected (`Fetch`), so that tests play the network.

/// One HTTP answer, as the lookup needs it.
struct Reply {
    status: u16,
    retry_after: Option<u64>,
    body: String,
}

trait Fetch {
    /// `Err` = no answer at all (network down, timeout, name not resolved).
    fn get(&self, url: &str, query: &[(&str, String)]) -> Result<Reply, String>;
}

/// Why a provider gave no usable answer. Never cached: the next lookup asks again.
#[derive(Debug, Clone, PartialEq)]
enum Failure {
    /// The provider asked to wait that many seconds.
    RateLimited(u64),
    /// No answer, a server error or an unreadable answer (the message says which).
    Network(String),
}

/// What the lookup asks a provider, one step at a time.
enum Query<'a> {
    /// One record or none: artist and title, plus album and duration when known.
    Exact {
        artist: &'a str,
        title: &'a str,
        album: &'a str,
        duration: f64,
    },
    ArtistTitle {
        artist: &'a str,
        title: &'a str,
    },
    Title(&'a str),
    /// Words searched in every field.
    Words(&'a str),
}

impl Query<'_> {
    /// Shown in the report: exactly what was sent.
    fn describe(&self) -> String {
        match *self {
            Query::Exact { artist, title, album, duration } => {
                let d = (duration > 0.0).then(|| format!("{} s", duration.round() as i64));
                [Some(artist), Some(title), (!album.is_empty()).then_some(album), d.as_deref()]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ")
            }
            Query::ArtistTitle { artist, title } => format!("{artist} · {title}"),
            Query::Title(t) | Query::Words(t) => t.to_string(),
        }
    }
}

/// A source of lyrics. Only LRCLIB is implemented: see docs/ARCHITECTURE.md › Paroles for why,
/// and for what a licensed provider would need before being added.
trait LyricsProvider {
    /// Stable identifier: part of the cache key.
    fn id(&self) -> &'static str;
    /// Shown to the user as the source of the lyrics.
    fn name(&self) -> &'static str;
    /// Whether its records can carry timestamps; if not, everything it gives is plain text.
    fn synced(&self) -> bool;
    /// Licence and what may be kept on this computer, shown in the report.
    fn storage_note(&self) -> &'static str;
    fn find(&self, q: &Query) -> Result<Vec<Record>, Failure>;
    fn by_id(&self, id: i64) -> Result<Option<Record>, Failure>;
}

const LRCLIB_API: &str = "https://lrclib.net/api";
/// When a 429 carries no usable `Retry-After` (it may be an HTTP date): wait a minute.
const DEFAULT_RETRY: u64 = 60;
/// A `Retry-After` beyond a day is treated as a day.
const MAX_RETRY: u64 = 24 * 3600;

struct Lrclib<'a> {
    http: &'a dyn Fetch,
}

impl Lrclib<'_> {
    fn call<T: DeserializeOwned>(&self, url: &str, query: &[(&str, String)]) -> Result<Option<T>, Failure> {
        let r = self.http.get(url, query).map_err(|e| Failure::Network(format!("LRCLIB : {e}")))?;
        match r.status {
            200 => {
                serde_json::from_str(&r.body).map(Some).map_err(|e| Failure::Network(format!("LRCLIB : réponse illisible ({e})")))
            }
            404 => Ok(None),
            429 => Err(Failure::RateLimited(r.retry_after.unwrap_or(DEFAULT_RETRY).clamp(1, MAX_RETRY))),
            s => Err(Failure::Network(format!("LRCLIB a répondu {s}"))),
        }
    }
}

impl LyricsProvider for Lrclib<'_> {
    fn id(&self) -> &'static str {
        "lrclib"
    }
    fn name(&self) -> &'static str {
        "LRCLIB"
    }
    fn synced(&self) -> bool {
        true
    }
    fn storage_note(&self) -> &'static str {
        "Base libre et gratuite, alimentée par ses utilisateurs, sans clé ni compte. Seuls l'artiste, le titre, l'album et la durée lui sont envoyés ; ses réponses sont gardées sur cet ordinateur."
    }

    fn find(&self, q: &Query) -> Result<Vec<Record>, Failure> {
        let search = format!("{LRCLIB_API}/search");
        let query = match *q {
            Query::Exact { artist, title, album, duration } => {
                let mut v = vec![("artist_name", artist.to_string()), ("track_name", title.to_string())];
                if !album.is_empty() {
                    v.push(("album_name", album.to_string()));
                }
                if duration > 0.0 {
                    v.push(("duration", format!("{}", duration.round() as i64)));
                }
                return Ok(self.call::<Record>(&format!("{LRCLIB_API}/get"), &v)?.into_iter().collect());
            }
            Query::ArtistTitle { artist, title } => vec![("artist_name", artist.to_string()), ("track_name", title.to_string())],
            Query::Title(t) => vec![("track_name", t.to_string())],
            Query::Words(w) => vec![("q", w.to_string())],
        };
        Ok(self.call(&search, &query)?.unwrap_or_default())
    }

    fn by_id(&self, id: i64) -> Result<Option<Record>, Failure> {
        self.call(&format!("{LRCLIB_API}/get/{id}"), &[])
    }
}

/// LRCLIB asks clients to identify themselves; nothing about the user is sent.
const UA: &str = concat!("Myvibes/", env!("CARGO_PKG_VERSION"), " (https://github.com/Leloucher95/myvibes)");
/// Pause between the successive requests of one lookup, to be polite.
const PAUSE: Duration = Duration::from_millis(250);

/// The real network, one per lookup.
struct Http {
    agent: ureq::Agent,
    last: Cell<Option<Instant>>,
}

impl Http {
    fn new() -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .http_status_as_error(false)
            .user_agent(UA)
            .build()
            .into();
        Http { agent, last: Cell::new(None) }
    }
}

impl Fetch for Http {
    fn get(&self, url: &str, query: &[(&str, String)]) -> Result<Reply, String> {
        if let Some(wait) = self.last.get().and_then(|t| PAUSE.checked_sub(t.elapsed())) {
            std::thread::sleep(wait);
        }
        let mut req = self.agent.get(url);
        for (k, v) in query {
            req = req.query(k, v);
        }
        let res = req.call();
        self.last.set(Some(Instant::now()));
        let mut resp = res.map_err(err)?;
        let status = resp.status().as_u16();
        let retry_after =
            resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok());
        // Only a 200 carries JSON; a 429 from the network edge may not even be text.
        let body = if status == 200 { resp.body_mut().read_to_string().map_err(err)? } else { String::new() };
        Ok(Reply { status, retry_after, body })
    }
}

// ---------------------------------------------------------------------------------------------
// Report: what was checked, with what, and why nothing is shown.

/// A place where lyrics were looked for.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Imported,
    Lrc,
    NamedLrc,
    Tags,
    Chosen,
    Exact,
    SearchArtistTitle,
    SearchTitle,
    SearchWords,
}

/// Why no lyrics are shown (or, for `Instrumental`, why there are none to show).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    NoTitle,
    UnknownArtist,
    NotFound,
    PoorMatch,
    DurationMismatch,
    VersionMismatch,
    Network,
    RateLimited,
    OnlineDisabled,
    Instrumental,
    Rejected,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub source: Source,
    /// The file name looked for, or the query sent.
    pub query: String,
    pub results: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub steps: Vec<Step>,
    /// Metadata the online lookup uses: cleaned, after the user's correction if any.
    pub artist: String,
    pub title: String,
    pub album: String,
    pub duration: f64,
    /// The user corrected the artist or title for the search.
    pub corrected: bool,
    pub provider: String,
    pub provider_note: String,
    pub reason: Option<Reason>,
    /// Seconds to wait, when the provider asked for it.
    pub retry_after: Option<u64>,
    pub error: Option<String>,
    /// Answer of an earlier lookup, kept on this computer.
    pub cached: bool,
}

impl Report {
    fn step(&mut self, source: Source, query: impl Into<String>, results: usize) {
        self.steps.push(Step { source, query: query.into(), results: results as u32 });
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResult {
    pub lyrics: Option<Lyrics>,
    /// A probable match, never shown until the user confirms it (`lyrics_choose`).
    pub probable: Option<Candidate>,
    pub report: Report,
}

// ---------------------------------------------------------------------------------------------
// Storage in `<data_dir>/lyrics/`.

/// Identifies a track for the user's choices, imports and corrections (as the library knows it).
fn track_key(artist: &str, title: &str, duration: f64) -> String {
    format!("{}\u{1f}{}\u{1f}{}", artist.to_lowercase(), title.to_lowercase(), duration.round())
}

fn lyrics_dir(app: &AppHandle) -> PathBuf {
    app.state::<AppState>().data_dir.join("lyrics")
}

fn hex(key: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(key.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect()
}

/// "v5": answers cached before (v4 kept "nothing found" forever, without the album) are asked again.
fn cache_file(dir: &Path, provider: &str, artist: &str, title: &str, album: &str, duration: f64) -> PathBuf {
    let key = format!("v5\u{1f}{provider}\u{1f}{}\u{1f}{}", album.to_lowercase(), track_key(artist, title, duration));
    dir.join(format!("{}.json", hex(&key)))
}

/// "Nothing found" is asked again after a week: the database grows.
const NEGATIVE_TTL: i64 = 7 * 24 * 3600;

#[derive(Serialize, Deserialize)]
struct Entry {
    result: LyricsResult,
    /// None: kept until a forced re-search.
    until: Option<i64>,
}

fn read_cache(file: &Path, now: i64) -> Option<LyricsResult> {
    let e: Entry = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    e.until.is_none_or(|u| now < u).then_some(e.result)
}

fn write_cache(file: &Path, result: &LyricsResult, now: i64) {
    let until = result.lyrics.is_none().then_some(now + NEGATIVE_TTL);
    if let (Some(dir), Ok(text)) = (file.parent(), serde_json::to_string(&Entry { result: result.clone(), until })) {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(file, text);
    }
}

/// The provider asked to wait: every lookup honours it until then, whatever the track.
fn blocked(dir: &Path, now: i64) -> Option<u64> {
    let until: i64 = std::fs::read_to_string(dir.join("rate-limit")).ok()?.trim().parse().ok()?;
    (until > now).then(|| (until - now) as u64)
}

fn block(dir: &Path, until: i64) {
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(dir.join("rate-limit"), until.to_string());
}

fn rate_text(secs: u64) -> String {
    format!("LRCLIB demande d'attendre {secs} s avant une nouvelle recherche.")
}

/// A failure as an error message, remembering a rate limit.
fn failure_text(dir: &Path, f: Failure, now: i64) -> String {
    match f {
        Failure::RateLimited(s) => {
            block(dir, now + s as i64);
            rate_text(s)
        }
        Failure::Network(e) => e,
    }
}

/// What the user decided for a track.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", content = "id")]
enum Choice {
    /// This record of the provider.
    Lrclib(i64),
    /// None of the provider's records is right.
    Rejected,
    /// The track has no words.
    Instrumental,
    /// The file the user imported (`imported/<hash>.lrc`).
    Imported,
}

/// The artist and title the online search uses instead of the library's (which stays untouched).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Fix {
    pub artist: String,
    pub title: String,
}

fn read_map<T: DeserializeOwned>(dir: &Path, name: &str) -> BTreeMap<String, T> {
    std::fs::read_to_string(dir.join(name)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// `None` forgets the entry.
fn save_in<T: Serialize + DeserializeOwned>(dir: &Path, name: &str, key: &str, value: Option<T>) -> Result<(), String> {
    let mut all = read_map::<T>(dir, name);
    match value {
        Some(v) => all.insert(key.to_string(), v),
        None => all.remove(key),
    };
    std::fs::create_dir_all(dir).map_err(err)?;
    std::fs::write(dir.join(name), serde_json::to_string_pretty(&all).map_err(err)?).map_err(err)
}

fn load_choice_in(dir: &Path, key: &str) -> Option<Choice> {
    read_map(dir, "choices.json").remove(key)
}

fn save_choice_in(dir: &Path, key: &str, c: Option<Choice>) -> Result<(), String> {
    save_in(dir, "choices.json", key, c)
}

fn load_fix(dir: &Path, key: &str) -> Option<Fix> {
    read_map(dir, "corrections.json").remove(key)
}

fn imported_file(dir: &Path, key: &str) -> PathBuf {
    dir.join("imported").join(format!("{}.lrc", hex(key)))
}

/// A record the user chose is kept on disk: it plays offline and is not asked again.
fn cached_by_id<E>(dir: &Path, id: i64, fetch: impl FnOnce() -> Result<Option<Record>, E>) -> Result<Option<Record>, E> {
    let file = dir.join(format!("id-{id}.json"));
    if let Some(r) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Record>(&t).ok()) {
        return Ok(Some(r));
    }
    let r = fetch()?;
    if let Some(text) = r.as_ref().and_then(|r| serde_json::to_string(r).ok()) {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(&file, text);
    }
    Ok(r)
}

/// By id, unless the provider asked to wait.
fn fetch_by_id(dir: &Path, p: &dyn LyricsProvider, id: i64, now: i64) -> Result<Option<Record>, Failure> {
    cached_by_id(dir, id, || match blocked(dir, now) {
        Some(w) => Err(Failure::RateLimited(w)),
        None => p.by_id(id),
    })
}

fn to_lyrics(p: &dyn LyricsProvider, r: &Record, confidence: f32) -> Option<Lyrics> {
    let mut l = if r.instrumental {
        Lyrics { instrumental: true, ..Lyrics::empty(p.name()) }
    } else {
        r.synced_lyrics
            .as_deref()
            .filter(|_| p.synced())
            .and_then(|s| from_text(s, p.name()))
            .or_else(|| r.plain_lyrics.as_deref().and_then(|t| from_text(t, p.name())))?
    };
    l.confidence = Some(confidence);
    l.lrclib_id = Some(r.id);
    Some(l)
}

// ---------------------------------------------------------------------------------------------
// Lookup.

struct Track<'a> {
    path: &'a str,
    artist: &'a str,
    title: &'a str,
    album: &'a str,
    duration: f64,
}

/// Lyrics of a track, with the report of the lookup. Blocking (file reads, network): call it from
/// a background thread (`spawn_blocking`). `force` asks the provider again, ignoring its cached answer.
#[allow(clippy::too_many_arguments)]
pub fn lookup(
    app: &AppHandle,
    path: &str,
    artist: &str,
    title: &str,
    album: &str,
    duration: f64,
    online_ok: bool,
    force: bool,
) -> Result<LyricsResult, String> {
    let http = Http::new();
    let t = Track { path, artist, title, album, duration };
    Ok(lookup_in(&lyrics_dir(app), &Lrclib { http: &http }, &t, online_ok, force, crate::db::now()))
}

fn lookup_in(dir: &Path, p: &dyn LyricsProvider, t: &Track, online_ok: bool, force: bool, now: i64) -> LyricsResult {
    let key = track_key(t.artist, t.title, t.duration);
    let fix = load_fix(dir, &key);
    let (artist, title) = fix.as_ref().map_or((t.artist, t.title), |f| (f.artist.as_str(), f.title.as_str()));
    let album = if t.album == crate::library::scan::UNKNOWN_ALBUM { "" } else { t.album.trim() };
    let report = Report {
        artist: if no_artist(artist) { String::new() } else { clean_artist(artist) },
        title: clean_title(title),
        album: album.to_string(),
        duration: t.duration,
        corrected: fix.is_some(),
        provider: p.name().into(),
        provider_note: p.storage_note().into(),
        ..Default::default()
    };
    let mut out = LyricsResult { lyrics: None, probable: None, report };
    let done = |mut out: LyricsResult, reason: Reason| {
        out.report.reason = Some(reason);
        out
    };

    let choice = load_choice_in(dir, &key);
    match choice {
        Some(Choice::Imported) => {
            let found = std::fs::read(imported_file(dir, &key)).ok().and_then(|b| from_text(&decode_text(&b), SRC_IMPORTED));
            out.report.step(Source::Imported, "", found.is_some() as usize);
            if found.is_some() {
                out.lyrics = found;
                return out;
            }
        }
        Some(Choice::Instrumental) => {
            out.lyrics = Some(Lyrics { instrumental: true, ..Lyrics::empty(SRC_MARK) });
            return done(out, Reason::Instrumental);
        }
        // The record the user picked comes before the file's own lyrics: picking is how wrong ones are
        // replaced. Offline, only a copy already on disk is used.
        Some(Choice::Lrclib(id)) => {
            let r = if online_ok { fetch_by_id(dir, p, id, now) } else { cached_by_id::<Failure>(dir, id, || Ok(None)) };
            match r {
                Ok(r) => {
                    out.report.step(Source::Chosen, id.to_string(), r.is_some() as usize);
                    if let Some(l) = r.and_then(|r| to_lyrics(p, &r, 1.0)) {
                        out.report.reason = l.instrumental.then_some(Reason::Instrumental);
                        out.lyrics = Some(l);
                        return out;
                    }
                }
                Err(f) => {
                    fail(&mut out, dir, f, now);
                    return out;
                }
            }
        }
        _ => {}
    }
    if let Some(l) = local(t, &mut out.report) {
        out.lyrics = Some(l);
        return out;
    }
    if keywords(title).is_empty() {
        return done(out, Reason::NoTitle);
    }
    if !online_ok {
        return done(out, Reason::OnlineDisabled);
    }
    if choice == Some(Choice::Rejected) {
        return done(out, Reason::Rejected);
    }
    // An answer already on this computer is served even while the provider asks to wait.
    let cache = cache_file(dir, p.id(), artist, title, album, t.duration);
    if !force && let Some(mut hit) = read_cache(&cache, now) {
        hit.report.cached = true;
        return hit;
    }
    if let Some(wait) = blocked(dir, now) {
        out.report.retry_after = Some(wait);
        return done(out, Reason::RateLimited);
    }
    match gather(p, artist, title, album, t.duration, true, &mut out.report) {
        Err(f) => {
            fail(&mut out, dir, f, now);
            return out; // never cached: the next lookup asks again
        }
        Ok(list) => {
            let pick = pick(list, title, artist, t.duration);
            out.lyrics = pick.high.and_then(|(r, c)| to_lyrics(p, &r, c));
            match &out.lyrics {
                Some(l) if l.instrumental => out.report.reason = Some(Reason::Instrumental),
                Some(_) => {}
                None => {
                    out.probable = pick.medium;
                    out.report.reason = Some(pick.reason);
                }
            }
        }
    }
    write_cache(&cache, &out, now);
    out
}

fn fail(out: &mut LyricsResult, dir: &Path, f: Failure, now: i64) {
    match f {
        Failure::RateLimited(s) => {
            block(dir, now + s as i64);
            out.report.reason = Some(Reason::RateLimited);
            out.report.retry_after = Some(s);
        }
        Failure::Network(e) => {
            out.report.reason = Some(Reason::Network);
            out.report.error = Some(e);
        }
    }
}

/// The provider's steps, in order: exact record (needs an artist), artist + title, title alone, then
/// the words of both. Without an artist, the title's words are all there is. (LRCLIB cannot search
/// lyrics text.) With `stop`, stops at the first step that brings a match shown without asking.
fn gather(
    p: &dyn LyricsProvider,
    artist: &str,
    title: &str,
    album: &str,
    duration: f64,
    stop: bool,
    report: &mut Report,
) -> Result<Vec<Record>, Failure> {
    // Looked up by the song's own title and main artist, not the video's packaging.
    let (ca, ct) = (clean_artist(artist), clean_title(title));
    let (words_title, words_both) = (keywords(title), keywords(&format!("{ca} {ct}")));
    let steps = if no_artist(artist) {
        vec![(Source::SearchWords, Query::Words(&words_title))]
    } else {
        vec![
            (Source::Exact, Query::Exact { artist: &ca, title: &ct, album, duration }),
            (Source::SearchArtistTitle, Query::ArtistTitle { artist: &ca, title: &ct }),
            (Source::SearchTitle, Query::Title(&ct)),
            (Source::SearchWords, Query::Words(&words_both)),
        ]
    };
    let mut all: Vec<Record> = Vec::new();
    for (source, q) in steps {
        let found = p.find(&q)?;
        report.step(source, q.describe(), found.len());
        for r in found {
            if !all.iter().any(|a| a.id == r.id) {
                all.push(r);
            }
        }
        if stop && pick(all.clone(), title, artist, duration).high.is_some() {
            break;
        }
    }
    Ok(all)
}

// ---------------------------------------------------------------------------------------------
// Cleaning and matching.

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

/// Folded words (accents and case ignored). Scripts without spaces (Japanese) give one word per run.
fn words(s: &str) -> HashSet<String> {
    crate::library::scan::fold(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// Dice coefficient on folded word sets, 0..1.
fn similarity(a: &str, b: &str) -> f32 {
    let (x, y) = (words(a), words(b));
    if x.is_empty() || y.is_empty() {
        return 0.0;
    }
    2.0 * x.intersection(&y).count() as f32 / (x.len() + y.len()) as f32
}

/// Share of `part`'s words found in `whole`, 0..1.
fn containment(part: &str, whole: &str) -> f32 {
    let (x, y) = (words(part), words(whole));
    if x.is_empty() {
        return 0.0;
    }
    x.intersection(&y).count() as f32 / x.len() as f32
}

/// Like `similarity`, but "DaftPunk" (a VEVO channel's name) is "Daft Punk".
fn artist_similarity(a: &str, b: &str) -> f32 {
    let joined = |s: &str| crate::library::scan::fold(s).chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let (x, y) = (joined(a), joined(b));
    if !x.is_empty() && x == y { 1.0 } else { similarity(a, b) }
}

/// The song's name without its version: "Song (Live at Wembley)" and "Song - Live Version" are "Song".
fn core_title(t: &str) -> &str {
    cut_at(t, &["(", "[", " - "]).trim()
}

/// Versions that must not be confused with the studio recording.
const VARIANTS: &[&str] =
    &["live", "remix", "acoustic", "acoustique", "instrumental", "karaoke", "cover", "sped", "slowed", "nightcore", "version"];

/// How sure a match is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Level {
    /// Shown without asking.
    High,
    /// Offered as "Paroles probables trouvées : vérifier"; shown only once the user confirms.
    Medium,
    /// Not offered (still listed in the picker, with its score).
    Low,
}

// High: the same song by the same artist, same version, length within 5 s. All conditions hold
// together: a high total never makes up for a poor title or a poor artist.
const HIGH_SCORE: f32 = 0.80;
const HIGH_TITLE: f32 = 0.80;
const HIGH_ARTIST: f32 = 0.60;
const HIGH_GAP: f64 = 5.0;
// Medium: title and artist at least half alike, length within 20 s; another version (live, remix…)
// can be medium, never high: the user sees it in the candidate's title before confirming.
const MEDIUM_SCORE: f32 = 0.55;
const MEDIUM_TITLE: f32 = 0.50;
const MEDIUM_ARTIST: f32 = 0.50;
const MEDIUM_GAP: f64 = 20.0;

struct Fit {
    score: f32,
    level: Level,
    /// Title likeness without the version part: tells "another version" from "another song".
    core: f32,
    artist: f32,
    /// Duration difference in seconds, when both are known.
    gap: Option<f64>,
    other_version: bool,
}

fn fit(cand_title: &str, cand_artist: &str, cand_duration: f64, synced: bool, title: &str, artist: &str, duration: f64) -> Fit {
    let (ct, t) = (clean_title(cand_title), clean_title(title));
    let gap = (cand_duration > 0.0 && duration > 0.0).then(|| (cand_duration - duration).abs());
    let dur = gap.map_or(0.5, |d| if d <= 2.0 { 1.0 } else { (1.0 - (d - 2.0) / 8.0).max(0.0) as f32 });
    let (title_sim, core, artist_sim, base) = if no_artist(artist) {
        // No artist to compare: the title's words must be the candidate's artist and title together.
        let kw = keywords(title);
        let both = similarity(&format!("{} {ct}", clean_artist(cand_artist)), &kw);
        (containment(&ct, &kw), containment(core_title(&ct), &kw), both, 0.8 * both + 0.2 * dur)
    } else {
        let (ts, a) = (similarity(&ct, &t), artist_similarity(&clean_artist(cand_artist), &clean_artist(artist)));
        (ts, similarity(core_title(&ct), core_title(&t)), a, 0.4 * ts + 0.4 * a + 0.2 * dur)
    };
    // Synced lyrics break ties without lifting a poor match.
    let mut score = base * 0.95 + if synced { 0.05 } else { 0.0 };
    let other_version = has_word(&ct, VARIANTS) != has_word(&t, VARIANTS);
    if other_version {
        // A remix keeps the song's words: below the original, above another artist's song.
        score *= 0.7;
    }
    let score = score.min(1.0);
    let within = |max: f64| gap.is_none_or(|d| d <= max);
    let level =
        if score >= HIGH_SCORE && title_sim >= HIGH_TITLE && artist_sim >= HIGH_ARTIST && within(HIGH_GAP) && !other_version {
            Level::High
        } else if score >= MEDIUM_SCORE && title_sim >= MEDIUM_TITLE && artist_sim >= MEDIUM_ARTIST && within(MEDIUM_GAP) {
            Level::Medium
        } else {
            Level::Low
        };
    Fit { score, level, core, artist: artist_sim, gap, other_version }
}

/// How well a record matches the track, 0..1 (shown to the user as "correspondance").
pub fn score(
    cand_title: &str,
    cand_artist: &str,
    cand_duration: f64,
    synced: bool,
    title: &str,
    artist: &str,
    duration: f64,
) -> f32 {
    fit(cand_title, cand_artist, cand_duration, synced, title, artist, duration).score
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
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

fn candidate(r: &Record, score: f32) -> Candidate {
    Candidate {
        id: r.id,
        track_name: r.track_name.clone(),
        artist_name: r.artist_name.clone(),
        album_name: r.album_name.clone(),
        duration: r.duration,
        synced: r.synced_lyrics.is_some(),
        score,
    }
}

fn has_lyrics(r: &Record) -> bool {
    r.instrumental || r.synced_lyrics.is_some() || r.plain_lyrics.is_some()
}

const MAX_CANDIDATES: usize = 15;

fn rank(list: Vec<Record>, title: &str, artist: &str, duration: f64) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = list
        .iter()
        .filter(|r| has_lyrics(r))
        .map(|r| {
            candidate(r, score(&r.track_name, &r.artist_name, r.duration, r.synced_lyrics.is_some(), title, artist, duration))
        })
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out.truncate(MAX_CANDIDATES);
    out
}

struct Pick {
    high: Option<(Record, f32)>,
    medium: Option<Candidate>,
    /// Why nothing is shown, when `high` is None.
    reason: Reason,
}

/// The best record shown without asking, else the best one to offer, and why nothing better was found.
fn pick(list: Vec<Record>, title: &str, artist: &str, duration: f64) -> Pick {
    let mut fits: Vec<(Record, Fit)> = list
        .into_iter()
        .filter(has_lyrics)
        .map(|r| {
            let f = fit(&r.track_name, &r.artist_name, r.duration, r.synced_lyrics.is_some(), title, artist, duration);
            (r, f)
        })
        .collect();
    fits.sort_by(|a, b| b.1.score.total_cmp(&a.1.score));
    let unknown = no_artist(artist);
    // The reason is read on the record closest by title and artist, whatever its length or version.
    let closest = fits.iter().map(|(_, f)| f).max_by(|a, b| (a.core + a.artist).total_cmp(&(b.core + b.artist)));
    let reason = match closest {
        None if unknown => Reason::UnknownArtist,
        None => Reason::NotFound,
        Some(f) if f.core >= HIGH_TITLE && f.artist >= HIGH_ARTIST && f.other_version => Reason::VersionMismatch,
        Some(f) if f.core >= HIGH_TITLE && f.artist >= HIGH_ARTIST && f.gap.is_some_and(|d| d > HIGH_GAP) => {
            Reason::DurationMismatch
        }
        Some(_) if unknown => Reason::UnknownArtist,
        Some(_) => Reason::PoorMatch,
    };
    let medium = fits.iter().find(|(_, f)| f.level == Level::Medium).map(|(r, f)| candidate(r, f.score));
    let high = fits.into_iter().find(|(_, f)| f.level == Level::High).map(|(r, f)| (r, f.score));
    Pick { high, medium, reason }
}

// ---------------------------------------------------------------------------------------------
// Commands.

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn lyrics_get(
    path: String,
    artist: String,
    title: String,
    album: String,
    duration: f64,
    online_ok: bool,
    force: Option<bool>,
    app: AppHandle,
) -> CmdResult<LyricsResult> {
    tauri::async_runtime::spawn_blocking(move || {
        lookup(&app, &path, &artist, &title, &album, duration, online_ok, force.unwrap_or(false))
    })
    .await
    .map_err(err)?
}

/// Every record the provider has for this track (all steps), best first, for the user to choose.
#[tauri::command]
pub async fn lyrics_candidates(artist: String, title: String, duration: f64, app: AppHandle) -> CmdResult<Vec<Candidate>> {
    tauri::async_runtime::spawn_blocking(move || {
        let http = Http::new();
        candidates_in(&lyrics_dir(&app), &Lrclib { http: &http }, &artist, &title, duration, crate::db::now())
    })
    .await
    .map_err(err)?
}

fn candidates_in(
    dir: &Path,
    p: &dyn LyricsProvider,
    artist: &str,
    title: &str,
    duration: f64,
    now: i64,
) -> Result<Vec<Candidate>, String> {
    if let Some(w) = blocked(dir, now) {
        return Err(rate_text(w));
    }
    let fix = load_fix(dir, &track_key(artist, title, duration));
    let (a, t) = fix.as_ref().map_or((artist, title), |f| (f.artist.as_str(), f.title.as_str()));
    match gather(p, a, t, "", duration, false, &mut Report::default()) {
        Ok(list) => Ok(rank(list, t, a, duration)),
        Err(f) => Err(failure_text(dir, f, now)),
    }
}

/// The user's pick for this track: a record (`Some(id)`) or "none is right" (`None`).
#[tauri::command]
pub async fn lyrics_choose(
    artist: String,
    title: String,
    duration: f64,
    id: Option<i64>,
    app: AppHandle,
) -> CmdResult<Option<Lyrics>> {
    tauri::async_runtime::spawn_blocking(move || {
        let (dir, key, now) = (lyrics_dir(&app), track_key(&artist, &title, duration), crate::db::now());
        let Some(id) = id else {
            return save_choice_in(&dir, &key, Some(Choice::Rejected)).map(|_| None);
        };
        save_choice_in(&dir, &key, Some(Choice::Lrclib(id)))?;
        let http = Http::new();
        let p = Lrclib { http: &http };
        let r = fetch_by_id(&dir, &p, id, now).map_err(|f| failure_text(&dir, f, now))?;
        Ok(r.and_then(|r| to_lyrics(&p, &r, 1.0)))
    })
    .await
    .map_err(err)?
}

/// Copies a lyrics file the user picked into Myvibes' own store for this track; it comes first from then on.
#[tauri::command]
pub async fn lyrics_import(file: String, artist: String, title: String, duration: f64, app: AppHandle) -> CmdResult<Lyrics> {
    tauri::async_runtime::spawn_blocking(move || {
        import_in(&lyrics_dir(&app), Path::new(&file), &track_key(&artist, &title, duration))
    })
    .await
    .map_err(err)?
}

const MAX_IMPORT: u64 = 1024 * 1024;

fn import_in(dir: &Path, file: &Path, key: &str) -> Result<Lyrics, String> {
    let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext != "lrc" && ext != "txt" {
        return Err("Choisissez un fichier .lrc ou .txt.".into());
    }
    if std::fs::metadata(file).map_err(err)?.len() > MAX_IMPORT {
        return Err("Ce fichier est trop gros pour des paroles (1 Mo au plus).".into());
    }
    let text = decode_text(&std::fs::read(file).map_err(err)?);
    let l = from_text(&text, SRC_IMPORTED).ok_or("Ce fichier ne contient pas de paroles.")?;
    let target = imported_file(dir, key);
    std::fs::create_dir_all(target.parent().unwrap_or(dir)).map_err(err)?;
    std::fs::write(&target, text).map_err(err)?; // stored as UTF-8 whatever the original encoding
    save_choice_in(dir, key, Some(Choice::Imported))?;
    Ok(l)
}

/// Marks the track as instrumental (`on`), or forgets that mark.
#[tauri::command]
pub async fn lyrics_instrumental(artist: String, title: String, duration: f64, on: bool, app: AppHandle) -> CmdResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let (dir, key) = (lyrics_dir(&app), track_key(&artist, &title, duration));
        if on {
            save_choice_in(&dir, &key, Some(Choice::Instrumental))
        } else if load_choice_in(&dir, &key) == Some(Choice::Instrumental) {
            save_choice_in(&dir, &key, None)
        } else {
            Ok(())
        }
    })
    .await
    .map_err(err)?
}

/// The artist and title used for the online search of this track (`None` or an empty title: the
/// library's again). The library and the file are not touched.
#[tauri::command]
pub async fn lyrics_correct(artist: String, title: String, duration: f64, fix: Option<Fix>, app: AppHandle) -> CmdResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let fix =
            fix.map(|f| Fix { artist: f.artist.trim().into(), title: f.title.trim().into() }).filter(|f| !f.title.is_empty());
        save_in(&lyrics_dir(&app), "corrections.json", &track_key(&artist, &title, duration), fix)
    })
    .await
    .map_err(err)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn rec(id: i64, title: &str, artist: &str, d: f64, synced: bool) -> Record {
        Record {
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

    /// The network, played: `/get` answers `exact` (404 without), `/search` answers `search`.
    #[derive(Default)]
    struct Fake {
        exact: Option<Record>,
        search: Vec<Record>,
        /// Every request answers this status instead (with `retry`).
        status: Option<u16>,
        retry: Option<u64>,
        down: bool,
        calls: RefCell<Vec<String>>,
    }

    impl Fetch for Fake {
        fn get(&self, url: &str, query: &[(&str, String)]) -> Result<Reply, String> {
            self.calls.borrow_mut().push(format!("{url} {query:?}"));
            if self.down {
                return Err("délai dépassé".into());
            }
            let reply = |status, body| Ok(Reply { status, retry_after: self.retry, body });
            if let Some(s) = self.status {
                return reply(s, String::new());
            }
            if url.ends_with("/search") {
                return reply(200, serde_json::to_string(&self.search).unwrap());
            }
            match &self.exact {
                Some(r) => reply(200, serde_json::to_string(r).unwrap()),
                None => reply(404, String::new()),
            }
        }
    }

    impl Fake {
        fn calls(&self) -> usize {
            self.calls.borrow().len()
        }
    }

    const NOW: i64 = 1_800_000_000;

    fn track<'a>(artist: &'a str, title: &'a str, duration: f64) -> Track<'a> {
        Track { path: "", artist, title, album: "", duration }
    }

    fn run(dir: &Path, f: &Fake, t: &Track, force: bool, now: i64) -> LyricsResult {
        lookup_in(dir, &Lrclib { http: f }, t, true, force, now)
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
        let many: Vec<Record> = (0..30).map(|i| rec(i, "X", "Y", 1.0, false)).collect();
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
        let first = cached_by_id(&dir, 7, || -> Result<_, String> {
            calls += 1;
            Ok(Some(rec(7, "S", "A", 100.0, true)))
        })
        .unwrap();
        assert_eq!(first.map(|r| r.id), Some(7));
        let again =
            cached_by_id(&dir, 7, || -> Result<Option<Record>, String> { panic!("network used although cached") }).unwrap();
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
    fn picks_a_close_synced_match_only() {
        let list = vec![
            rec(1, "S", "A", 200.0, true),
            rec(2, "S", "A", 181.0, false),
            rec(3, "S", "A", 183.0, true),
            rec(4, "S", "A", 240.0, true),
        ];
        let (best, conf) = pick(list, "S", "A", 180.0).high.unwrap();
        assert_eq!(best.id, 3);
        assert!(conf >= HIGH_SCORE);
        let p = pick(vec![rec(1, "Other song", "Someone", 180.0, true)], "S", "A", 180.0);
        assert!(p.high.is_none() && p.medium.is_none(), "a poor match is neither taken nor offered");
        assert_eq!(p.reason, Reason::PoorMatch);
    }

    #[test]
    fn another_duration_is_offered_not_taken() {
        let p = pick(vec![rec(1, "S", "A", 200.0, true)], "S", "A", 180.0);
        assert!(p.high.is_none(), "another version (20 s longer) is not taken");
        assert_eq!(p.medium.map(|c| c.id), Some(1), "but offered to check");
        assert_eq!(p.reason, Reason::DurationMismatch);
        let p = pick(vec![rec(1, "S", "A", 240.0, true)], "S", "A", 180.0);
        assert!(p.high.is_none() && p.medium.is_none(), "a minute longer: not even offered");
        assert_eq!(p.reason, Reason::DurationMismatch);
    }

    #[test]
    fn another_version_is_never_taken() {
        for v in [
            "Song (Live)",
            "Song (Remix)",
            "Song (Acoustic)",
            "Song (Sped Up)",
            "Song (Slowed)",
            "Song (Nightcore)",
            "Song (Karaoke)",
            "Song (Cover)",
        ] {
            let p = pick(vec![rec(1, v, "Artist", 200.0, true)], "Song", "Artist", 200.0);
            assert!(p.high.is_none(), "{v} taken for the studio version");
            assert_eq!(p.reason, Reason::VersionMismatch, "{v}");
        }
        let p = pick(vec![rec(1, "Song", "Artist", 200.0, true)], "Song (Live)", "Artist", 200.0);
        assert!(p.high.is_none(), "the studio version is not taken for a live one");
        let both = pick(
            vec![rec(1, "Song", "Artist", 200.0, true), rec(2, "Song (Live)", "Artist", 200.0, true)],
            "Song (Live)",
            "Artist",
            200.0,
        );
        assert_eq!(both.high.map(|(r, _)| r.id), Some(2));
    }

    #[test]
    fn a_high_total_never_hides_a_poor_artist_or_title() {
        // Same title and length, another artist: never shown.
        let p = pick(vec![rec(1, "Hello", "Lionel Richie", 248.0, true)], "Hello", "Adele", 248.0);
        assert!(p.high.is_none() && p.medium.is_none());
        // Same artist and length, another song.
        let p = pick(vec![rec(1, "Rolling in the Deep", "Adele", 248.0, true)], "Hello", "Adele", 248.0);
        assert!(p.high.is_none() && p.medium.is_none());
        // A total above the bar with a title only partly alike: offered, not shown.
        let f = fit("Hello, Goodbye", "Adele", 248.0, true, "Hello", "Adele", 248.0);
        assert!(f.score >= HIGH_SCORE && f.level == Level::Medium, "score {}", f.score);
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
        let (best, conf) = pick(list, raw, crate::library::scan::UNKNOWN_ARTIST, 247.0).high.unwrap();
        assert_eq!(best.id, 2);
        assert!(conf >= 0.9, "conf {conf}");
        let p = pick(vec![rec(3, "Disfruto", "Otra", 247.0, true)], raw, "", 247.0);
        assert!(p.high.is_none() && p.medium.is_none(), "same title by someone the file name does not mention");
        assert_eq!(p.reason, Reason::UnknownArtist);
    }

    #[test]
    fn unknown_artist_searches_words_only() {
        let dir = temp_dir("unknown");
        let f = Fake::default();
        let r = run(&dir, &f, &track(crate::library::scan::UNKNOWN_ARTIST, "hello_adele_lyrics_mp3", 295.0), false, NOW);
        assert!(r.lyrics.is_none());
        assert_eq!(r.report.reason, Some(Reason::UnknownArtist));
        assert_eq!(r.report.artist, "");
        let online: Vec<_> = r.report.steps.iter().filter(|s| s.source != Source::Lrc && s.source != Source::Tags).collect();
        assert_eq!(online.len(), 1, "no exact lookup without an artist: {online:?}");
        assert_eq!((online[0].source, online[0].query.as_str()), (Source::SearchWords, "hello adele"));
        assert_eq!(f.calls(), 1);
    }

    #[test]
    fn vevo_and_topic_channels_are_the_artist() {
        assert_eq!(artist_similarity(&clean_artist("DaftPunkVEVO"), "Daft Punk"), 1.0);
        for channel in ["DaftPunkVEVO", "Daft Punk - Topic", "Daft Punk feat. Pharrell Williams"] {
            let dir = temp_dir("vevo");
            let f = Fake { search: vec![rec(5, "Get Lucky", "Daft Punk", 248.0, true)], ..Default::default() };
            let r = run(&dir, &f, &track(channel, "Get Lucky (Official Video) ft. Pharrell Williams", 249.0), false, NOW);
            assert_eq!(r.lyrics.as_ref().and_then(|l| l.lrclib_id), Some(5), "{channel}");
            assert_eq!(r.report.title, "Get Lucky");
            assert_eq!(f.calls(), 2, "exact (404) then artist + title, then stop");
        }
    }

    #[test]
    fn exact_record_is_shown_in_one_request() {
        let dir = temp_dir("exact");
        let f = Fake { exact: Some(rec(9, "Get Lucky", "Daft Punk", 248.0, true)), ..Default::default() };
        let t = Track { path: "", artist: "Daft Punk", title: "Get Lucky", album: "Random Access Memories", duration: 248.0 };
        let r = run(&dir, &f, &t, false, NOW);
        let l = r.lyrics.unwrap();
        assert_eq!((l.source.as_str(), l.lrclib_id, l.synced.len()), ("LRCLIB", Some(9), 1));
        assert_eq!(r.report.reason, None);
        assert_eq!(f.calls(), 1);
        assert!(f.calls.borrow()[0].contains("Random Access Memories") && f.calls.borrow()[0].contains("\"248\""));
        let exact = r.report.steps.iter().find(|s| s.source == Source::Exact).unwrap();
        assert_eq!((exact.query.as_str(), exact.results), ("Daft Punk · Get Lucky · Random Access Memories · 248 s", 1));
    }

    #[test]
    fn unicode_titles_are_not_broken() {
        for (title, artist) in [
            ("東京の夜", "宇多田ヒカル"),
            ("봄날", "방탄소년단"),
            ("تملي معاك", "عمرو دياب"),
            ("Ça plane pour moi", "Plastic Bertrand"),
        ] {
            let packaged = format!("{title} (Official Video)");
            assert_eq!(clean_title(&packaged), title);
            assert_eq!(clean_artist(&format!("{artist} - Topic")), artist);
            assert!(!keywords(&packaged).is_empty(), "{title}");
            let (best, _) =
                pick(vec![rec(1, title, artist, 200.0, true), rec(2, "Other", artist, 200.0, true)], &packaged, artist, 200.0)
                    .high
                    .unwrap_or_else(|| panic!("{title} not matched"));
            assert_eq!(best.id, 1);
        }
        assert_eq!(keywords("東京の夜_official_video"), "東京の夜");
        assert_eq!(similarity("Ça plane", "ca plane"), 1.0);
    }

    #[test]
    fn plain_only_lyrics_stay_unsynced() {
        let dir = temp_dir("plain");
        let mut r = rec(3, "S", "A", 200.0, false);
        r.plain_lyrics = Some("Line one\nLine two".into());
        let f = Fake { exact: Some(r), ..Default::default() };
        let l = run(&dir, &f, &track("A", "S", 200.0), false, NOW).lyrics.unwrap();
        assert!(l.synced.is_empty(), "no invented timing");
        assert_eq!(l.plain.as_deref(), Some("Line one\nLine two"));
    }

    #[test]
    fn plain_text_is_kept_when_not_synced() {
        let l = from_text("Just words\nno stamps", "tags du fichier").unwrap();
        assert!(l.synced.is_empty());
        assert_eq!(l.plain.as_deref(), Some("Just words\nno stamps"));
        assert!(from_text("  \n", "x").is_none());
    }

    #[test]
    fn instrumental_is_a_flag() {
        let dir = temp_dir("instrumental");
        let mut r = rec(4, "S", "A", 200.0, false);
        (r.instrumental, r.plain_lyrics, r.synced_lyrics) = (true, None, None);
        let f = Fake { exact: Some(r), ..Default::default() };
        let out = run(&dir, &f, &track("A", "S", 200.0), false, NOW);
        let l = out.lyrics.unwrap();
        assert!(l.instrumental && l.plain.is_none() && l.synced.is_empty());
        assert_eq!(out.report.reason, Some(Reason::Instrumental));

        // Marked by the user: no lookup at all, even online.
        let dir = temp_dir("instrumental-mark");
        save_choice_in(&dir, &track_key("B", "T", 100.0), Some(Choice::Instrumental)).unwrap();
        let f = Fake { down: true, ..Default::default() };
        let out = run(&dir, &f, &track("B", "T", 100.0), false, NOW);
        assert!(out.lyrics.is_some_and(|l| l.instrumental && l.source == SRC_MARK));
        assert_eq!(f.calls(), 0);
    }

    #[test]
    fn found_lyrics_are_cached() {
        let dir = temp_dir("positive");
        let t = track("Daft Punk", "Get Lucky", 248.0);
        let f = Fake { exact: Some(rec(9, "Get Lucky", "Daft Punk", 248.0, true)), ..Default::default() };
        assert!(run(&dir, &f, &t, false, NOW).lyrics.is_some());
        let offline = Fake { down: true, ..Default::default() };
        let again = run(&dir, &offline, &t, false, NOW + 365 * 24 * 3600);
        assert_eq!(again.lyrics.and_then(|l| l.lrclib_id), Some(9), "kept, even a year later");
        assert!(again.report.cached);
        assert_eq!(offline.calls(), 0);
    }

    #[test]
    fn nothing_found_is_asked_again_after_a_week() {
        let dir = temp_dir("negative");
        let t = track("Nobody", "Unknown Song", 200.0);
        let f = Fake::default();
        let first = run(&dir, &f, &t, false, NOW);
        assert_eq!(first.report.reason, Some(Reason::NotFound));
        assert_eq!(f.calls(), 4, "exact, artist + title, title, words");
        let quiet = Fake { down: true, ..Default::default() };
        let later = run(&dir, &quiet, &t, false, NOW + NEGATIVE_TTL - 1);
        assert!(later.report.cached && later.report.reason == Some(Reason::NotFound));
        assert_eq!(quiet.calls(), 0);
        let f = Fake { search: vec![rec(2, "Unknown Song", "Nobody", 200.0, true)], ..Default::default() };
        let after = run(&dir, &f, &t, false, NOW + NEGATIVE_TTL + 1);
        assert!(!after.report.cached);
        assert_eq!(after.lyrics.and_then(|l| l.lrclib_id), Some(2));
    }

    #[test]
    fn forced_search_skips_the_cache() {
        let dir = temp_dir("force");
        let t = track("A", "S", 200.0);
        run(&dir, &Fake { exact: Some(rec(1, "S", "A", 200.0, true)), ..Default::default() }, &t, false, NOW);
        let f = Fake { exact: Some(rec(2, "S", "A", 200.0, true)), ..Default::default() };
        let r = run(&dir, &f, &t, true, NOW + 10);
        assert_eq!(r.lyrics.and_then(|l| l.lrclib_id), Some(2));
        assert_eq!(f.calls(), 1);
        // And the new answer replaces the old one.
        let r = run(&dir, &Fake { down: true, ..Default::default() }, &t, false, NOW + 20);
        assert_eq!(r.lyrics.and_then(|l| l.lrclib_id), Some(2));
    }

    #[test]
    fn rate_limit_is_honoured_and_not_cached() {
        let dir = temp_dir("429");
        let t = track("A", "S", 200.0);
        let f = Fake { status: Some(429), retry: Some(120), ..Default::default() };
        let r = run(&dir, &f, &t, false, NOW);
        assert_eq!((r.report.reason, r.report.retry_after), (Some(Reason::RateLimited), Some(120)));
        assert_eq!(f.calls(), 1, "no retry inside the lookup");
        // Another track, 20 s later: nothing is asked, the wait goes on.
        let f = Fake::default();
        let r = run(&dir, &f, &track("B", "T", 100.0), true, NOW + 20);
        assert_eq!((r.report.reason, r.report.retry_after), (Some(Reason::RateLimited), Some(100)));
        assert_eq!(f.calls(), 0);
        assert_eq!(candidates_in(&dir, &Lrclib { http: &f }, "A", "S", 200.0, NOW + 20), Err(rate_text(100)));
        // Lyrics found before the 429 are still shown during the wait.
        let known = track("C", "U", 180.0);
        let later = temp_dir("429-known");
        run(&later, &Fake { exact: Some(rec(3, "U", "C", 180.0, true)), ..Default::default() }, &known, false, NOW);
        run(&later, &Fake { status: Some(429), retry: Some(600), ..Default::default() }, &t, false, NOW + 1);
        let r = run(&later, &Fake { down: true, ..Default::default() }, &known, false, NOW + 2);
        assert_eq!(r.lyrics.and_then(|l| l.lrclib_id), Some(3));
        // Once the wait is over, the track is asked again (the 429 was not cached).
        let f = Fake { exact: Some(rec(1, "S", "A", 200.0, true)), ..Default::default() };
        assert!(run(&dir, &f, &t, false, NOW + 121).lyrics.is_some());
        // Without Retry-After: a minute.
        let dir = temp_dir("429-bare");
        let r = run(&dir, &Fake { status: Some(429), ..Default::default() }, &t, false, NOW);
        assert_eq!(r.report.retry_after, Some(DEFAULT_RETRY));
    }

    #[test]
    fn server_and_network_errors_are_reported_not_cached() {
        let t = track("A", "S", 200.0);
        for (f, text) in [
            (Fake { status: Some(500), ..Default::default() }, "LRCLIB a répondu 500"),
            (Fake { status: Some(503), ..Default::default() }, "LRCLIB a répondu 503"),
            (Fake { down: true, ..Default::default() }, "LRCLIB : délai dépassé"),
        ] {
            let dir = temp_dir("5xx");
            let r = run(&dir, &f, &t, false, NOW);
            assert!(r.lyrics.is_none());
            assert_eq!(r.report.reason, Some(Reason::Network));
            assert_eq!(r.report.error.as_deref(), Some(text));
            let ok = Fake { exact: Some(rec(1, "S", "A", 200.0, true)), ..Default::default() };
            assert!(run(&dir, &ok, &t, false, NOW + 1).lyrics.is_some(), "asked again at once");
        }
    }

    #[test]
    fn not_found_404_goes_on_with_the_search() {
        let dir = temp_dir("404");
        let f = Fake { search: vec![rec(8, "S", "A", 200.0, true)], ..Default::default() };
        let r = run(&dir, &f, &track("A", "S", 200.0), false, NOW);
        assert_eq!(r.lyrics.and_then(|l| l.lrclib_id), Some(8));
        let exact = r.report.steps.iter().find(|s| s.source == Source::Exact).unwrap();
        assert_eq!(exact.results, 0);
    }

    #[test]
    fn probable_match_waits_for_the_user() {
        let dir = temp_dir("probable");
        let f = Fake { search: vec![rec(6, "S (Live)", "A", 200.0, true)], ..Default::default() };
        let r = run(&dir, &f, &track("A", "S", 200.0), false, NOW);
        assert!(r.lyrics.is_none(), "never shown without confirmation");
        assert_eq!(r.probable.map(|c| c.id), Some(6));
        assert_eq!(r.report.reason, Some(Reason::VersionMismatch));
    }

    #[test]
    fn user_choice_is_kept() {
        let dir = temp_dir("chosen");
        let t = track("A", "S", 200.0);
        save_choice_in(&dir, &track_key("A", "S", 200.0), Some(Choice::Lrclib(7))).unwrap();
        let f = Fake { exact: Some(rec(7, "Whatever", "Else", 1.0, true)), ..Default::default() };
        let r = run(&dir, &f, &t, true, NOW);
        let l = r.lyrics.unwrap();
        assert_eq!((l.lrclib_id, l.confidence), (Some(7), Some(1.0)));
        assert_eq!(f.calls(), 1, "only the chosen record");
        // Kept on disk: shown offline, even with online lookup turned off.
        let offline = Fake { down: true, ..Default::default() };
        assert!(run(&dir, &offline, &t, false, NOW).lyrics.is_some());
        assert!(
            lookup_in(&dir, &Lrclib { http: &offline }, &t, false, false, NOW).lyrics.is_some_and(|l| l.lrclib_id == Some(7))
        );
        assert_eq!(offline.calls(), 0);
    }

    #[test]
    fn rejected_lyrics_are_not_shown_again() {
        let dir = temp_dir("rejected-lookup");
        save_choice_in(&dir, &track_key("A", "S", 200.0), Some(Choice::Rejected)).unwrap();
        let f = Fake { exact: Some(rec(1, "S", "A", 200.0, true)), ..Default::default() };
        let r = run(&dir, &f, &track("A", "S", 200.0), true, NOW);
        assert!(r.lyrics.is_none());
        assert_eq!(r.report.reason, Some(Reason::Rejected));
        assert_eq!(f.calls(), 0);
    }

    #[test]
    fn online_disabled_and_no_title_ask_nothing() {
        let dir = temp_dir("offline");
        let f = Fake::default();
        let r = lookup_in(&dir, &Lrclib { http: &f }, &track("A", "S", 200.0), false, false, NOW);
        assert_eq!(r.report.reason, Some(Reason::OnlineDisabled));
        let r = run(&dir, &f, &track("A", "(Official Video)", 200.0), false, NOW);
        assert_eq!(r.report.reason, Some(Reason::NoTitle));
        assert_eq!(f.calls(), 0);
    }

    #[test]
    fn correction_is_used_for_the_search_only() {
        let dir = temp_dir("fix");
        let key = track_key("Unknown", "Track 01", 200.0);
        save_in(&dir, "corrections.json", &key, Some(Fix { artist: "A".into(), title: "S".into() })).unwrap();
        let f = Fake { exact: Some(rec(1, "S", "A", 200.0, true)), ..Default::default() };
        let r = run(&dir, &f, &track("Unknown", "Track 01", 200.0), false, NOW);
        assert!(r.report.corrected && r.report.title == "S" && r.report.artist == "A");
        assert!(r.lyrics.is_some());
        assert!(f.calls.borrow()[0].contains("\"S\""));
    }

    #[test]
    fn imported_file_comes_first() {
        let dir = temp_dir("import");
        let src = dir.join("src");
        std::fs::create_dir_all(&src).unwrap();
        let file = src.join("song.lrc");
        std::fs::write(&file, b"\xEF\xBB\xBF[00:01.00]Hello\n[00:02.00]World").unwrap();
        let key = track_key("A", "S", 200.0);
        assert!(import_in(&dir, &src.join("song.mp3"), &key).is_err(), "only .lrc or .txt");
        let l = import_in(&dir, &file, &key).unwrap();
        assert_eq!((l.source.as_str(), l.synced.len()), (SRC_IMPORTED, 2));
        let f = Fake { down: true, ..Default::default() };
        let r = run(&dir, &f, &track("A", "S", 200.0), false, NOW);
        assert_eq!(r.lyrics.unwrap().synced[0], (1.0, "Hello".into()));
        assert_eq!(f.calls(), 0);
    }

    #[test]
    fn artist_title_lrc_is_found_next_to_the_track() {
        let dir = temp_dir("named");
        std::fs::create_dir_all(&dir).unwrap();
        let audio = dir.join("01 track.flac");
        std::fs::write(dir.join("AC DC - Back in Black.lrc"), "[00:03.00]Back in black").unwrap();
        assert_eq!(named_lrc(&audio, "AC/DC", "Back in Black"), Some(dir.join("ACDC - Back in Black.lrc")));
        let mut report = Report::default();
        let t = Track { path: audio.to_str().unwrap(), artist: "AC DC", title: "Back in Black", album: "", duration: 255.0 };
        let l = local(&t, &mut report).unwrap();
        assert_eq!(l.synced[0].1, "Back in black");
        assert_eq!(
            report.steps.iter().map(|s| (s.source, s.results)).collect::<Vec<_>>(),
            vec![(Source::Lrc, 0), (Source::NamedLrc, 1)]
        );
        assert_eq!(named_lrc(&audio, "Who?", "What: *now*."), Some(dir.join("Who - What now.lrc")));
        assert_eq!(named_lrc(&audio, crate::library::scan::UNKNOWN_ARTIST, "X"), None);
    }

    #[test]
    fn decodes_lrc_files() {
        assert_eq!(decode_text(b"\xEF\xBB\xBF[00:01.00]Caf\xC3\xA9"), "[00:01.00]Café");
        assert_eq!(decode_text("déjà vu".as_bytes()), "déjà vu");
        let le: Vec<u8> = [0xFF, 0xFE].into_iter().chain("Été 東京".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(decode_text(&le), "Été 東京");
        let be: Vec<u8> = [0xFE, 0xFF].into_iter().chain("Été 東京".encode_utf16().flat_map(u16::to_be_bytes)).collect();
        assert_eq!(decode_text(&be), "Été 東京");
        assert_eq!(decode_text(b"Caf\xE9 \x93ici\x94 \x80 l\x92\xE9t\xE9"), "Café \u{201C}ici\u{201D} € l\u{2019}été");
    }
}
