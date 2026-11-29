//! Port of the legacy engine's decision logic (legacy/Immersion.ps1, sections 4-6).
//! Principle kept from the original: never announce a format that is not really in the stream.
//! Pre-download classes come from yt-dlp's stream metadata; the final label comes from ffprobe.
use crate::library::scan::fold;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Real spatial streams first, then declared 8D (optional), then lossless, then best stereo.
    Immersion,
    /// Lossless first (FLAC, ALAC, WAV). Never a fake conversion.
    Lossless,
    /// Best native stream, no re-encoding, stereo preferred.
    HauteQualite,
    /// The user picks among every version found.
    Manuel,
}

/// User preferences that shape the selection.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prefs {
    pub include_8d: bool,
    /// Minimum quality class (0 = none, 2 = standard lossy, 3 = lossless, 4 = hi-res lossless).
    /// Nothing below it is ever downloaded.
    pub floor: u8,
}

/// One audio stream as exposed by yt-dlp, classified honestly.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FormatClass {
    pub format_id: String,
    pub ext: String,
    pub codec: String,
    pub channels: u32,
    pub chan_known: bool,
    pub abr: f64,
    pub asr: f64,
    /// 9 E-AC-3/AC-4/TrueHD ≥ 6 ch (Atmos possible) · 8 MPEG-H · 7 DTS · 6 real multichannel · 0 stereo
    pub spatial: u8,
    /// 4 lossless > 48 kHz · 3 lossless · 2 lossy ≥ 96 kbps · 1 MP3 or < 96 kbps
    pub quality: u8,
    pub qscore: f64,
    pub lossless: bool,
    pub label: String,
    pub size: f64,
    pub original: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Declared {
    /// Atmos / 360RA / DTS:X mentions: must be confirmed by the stream.
    pub claims: Vec<String>,
    /// 8D / binaural / spatial: an effect declared on a stereo stream.
    pub declared: Vec<String>,
    /// live, cover, karaoke…: the kind of version.
    pub flags: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub artist: String,
    pub title: String,
    pub album: String,
    pub track_no: u32,
    pub year: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub url: String,
    pub title: String,
    pub uploader: String,
    pub duration: f64,
    pub source: String,
    pub idx: usize,
    pub rel: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub url: String,
    pub source: String,
    pub title: String,
    pub uploader: String,
    pub duration: f64,
    pub meta: Meta,
    pub formats: Vec<FormatClass>,
    pub claims: Vec<String>,
    pub declared: Vec<String>,
    pub flags: Vec<String>,
    pub license: String,
    pub rel: f64,
    /// Index into `formats` of the stream chosen for the current mode.
    pub fmt: Option<usize>,
    pub spatial: u8,
    pub altered: bool,
    pub eligible: bool,
    /// Why the version is not eligible (below the floor, 8D excluded…).
    pub excluded: Option<String>,
    pub score: f64,
    pub remark: String,
    /// Quality class of the copy already in the library, if any.
    pub in_library: Option<(u8, u8)>,
}

impl Version {
    pub fn chosen(&self) -> Option<&FormatClass> {
        self.fmt.and_then(|i| self.formats.get(i))
    }
}

// ------------------------------------------------------------------ text helpers

/// Lowercase, no accents, punctuation as spaces (relevance and keys).
pub fn plain_key(s: &str) -> String {
    let f = fold(s);
    let mapped: String = f.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    mapped.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Same as `plain_key`, without (…) and […] content (dedup keys).
pub fn norm_key(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0i32;
    for c in s.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => {
                depth = (depth - 1).max(0);
                out.push(' ');
            }
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    plain_key(&out)
}

fn has_word(padded: &str, w: &str) -> bool {
    padded.contains(&format!(" {w} "))
}

pub fn declared_tags(text: &str) -> Declared {
    let p = format!(" {} ", plain_key(text));
    let compact = p.replace(' ', "");
    let mut d = Declared::default();
    if has_word(&p, "atmos") {
        d.claims.push("Dolby Atmos".into());
    }
    if p.contains(" 360 reality audio ") || compact.contains("360realityaudio") || has_word(&p, "360 ra") || has_word(&p, "360ra")
    {
        d.claims.push("360 Reality Audio".into());
    }
    if has_word(&p, "dts x") || has_word(&p, "dtsx") {
        d.claims.push("DTS:X".into());
    }
    if p.contains("binaural") || ["8d", "9d", "16d"].iter().any(|w| has_word(&p, w)) {
        d.declared.push("8D/binaural".into());
    }
    if p.contains(" spatial audio ") || p.contains(" 3d audio ") || p.contains(" audio spatial ") {
        d.declared.push("audio 3D/spatial".into());
    }
    for f in [
        "live",
        "cover",
        "karaoke",
        "instrumental",
        "remix",
        "sped up",
        "slowed",
        "nightcore",
        "reverb",
        "mashup",
        "acapella",
        "loop",
        "reaction",
    ] {
        if has_word(&p, f) {
            d.flags.push(f.into());
        }
    }
    if p.contains("remaster") {
        d.flags.push("remaster".into());
    }
    d
}

/// Windows-safe file or folder name.
pub fn safe_name(s: &str, max: usize) -> String {
    let replaced: String = s
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || (c as u32) < 0x20 { '_' } else { c })
        .collect();
    let mut out = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    out = out.trim().trim_end_matches(['.', ' ']).to_string();
    let base = out.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit()
            && base.as_bytes()[3] != b'0');
    if reserved {
        out.insert(0, '_');
    }
    if out.chars().count() > max {
        out = out.chars().take(max).collect::<String>().trim_end_matches(['.', ' ']).to_string();
    }
    if out.is_empty() { "_".into() } else { out }
}

// ------------------------------------------------------------------ stream classification

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0.0)
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

pub fn codec_name(acodec: &str, ext: &str) -> String {
    let mut a = acodec.to_ascii_lowercase();
    if a.is_empty() || a == "none" || a == "unknown" || a == "null" {
        a = ext.to_ascii_lowercase();
    }
    let starts = |p: &[&str]| p.iter().any(|x| a.starts_with(x));
    let c = if starts(&["opus"]) {
        "opus"
    } else if starts(&["mp4a.6b", "mp4a.69", "mp3", "mpga", "mp2"]) {
        "mp3"
    } else if starts(&["mp4a", "aac", "m4a"]) {
        "aac"
    } else if starts(&["vorbis", "ogg", "oga"]) {
        "vorbis"
    } else if starts(&["flac"]) {
        "flac"
    } else if starts(&["alac"]) {
        "alac"
    } else if starts(&["pcm", "wav", "aif", "wavpack", "ape"]) || a == "wv" {
        "pcm"
    } else if starts(&["ec-3", "eac3", "e-ac-3", "ec3"]) {
        "eac3"
    } else if starts(&["ac-3", "ac3"]) {
        "ac3"
    } else if starts(&["ac-4"]) {
        "ac4"
    } else if starts(&["truehd", "mlp", "thd"]) {
        "truehd"
    } else if starts(&["dts"]) {
        "dts"
    } else if starts(&["mhm", "mpegh"]) {
        "mpegh"
    } else {
        return a;
    };
    c.into()
}

fn channel_label(n: u32) -> String {
    match n {
        1 => "mono".into(),
        2 => "stéréo".into(),
        4 => "4 canaux".into(),
        6 => "5.1".into(),
        8 => "7.1".into(),
        _ => format!("{n} canaux"),
    }
}

fn codec_pretty(c: &str, ext: &str) -> String {
    match c {
        "opus" => "Opus",
        "aac" => "AAC",
        "vorbis" => "Vorbis",
        "mp3" => "MP3",
        "flac" => "FLAC",
        "alac" => "ALAC",
        "pcm" => "PCM/WAV",
        "eac3" => "E-AC-3",
        "ac3" => "AC-3",
        "ac4" => "AC-4",
        "truehd" => "TrueHD",
        "dts" => "DTS",
        "mpegh" => "MPEG-H 3D Audio",
        _ if !c.is_empty() => return c.to_uppercase(),
        _ => return ext.to_uppercase(),
    }
    .into()
}

pub fn format_class(f: &Value) -> FormatClass {
    let ext = text(f, "ext").to_ascii_lowercase();
    let codec = codec_name(text(f, "acodec"), &ext);
    let chan_known = f.get("audio_channels").is_some_and(|v| !v.is_null());
    let ch = if chan_known { num(f, "audio_channels") as u32 } else { 2 };
    let mut abr = num(f, "abr");
    if abr <= 0.0 {
        abr = num(f, "tbr");
    }
    let asr = num(f, "asr");
    let note = text(f, "format_note");
    let lossless = matches!(codec.as_str(), "flac" | "alac" | "pcm");

    let (spatial, hint) = if matches!(codec.as_str(), "eac3" | "ac4" | "truehd") && ch >= 6 {
        (9, "Atmos possible, à confirmer après téléchargement")
    } else if codec == "mpegh" {
        (8, "base de 360 Reality Audio, à confirmer")
    } else if codec == "dts" {
        (7, "DTS:X non confirmé")
    } else if ch > 2 {
        (6, "surround réel, sans étiquette Atmos/360/DTS:X")
    } else {
        (0, "")
    };

    let (quality, qscore) = if lossless {
        (if asr > 48_000.0 { 4 } else { 3 }, asr / 1000.0)
    } else if codec == "mp3" {
        (1, abr - 30.0)
    } else {
        let bonus = match codec.as_str() {
            "opus" => 10.0,
            "vorbis" => -5.0,
            _ => 0.0,
        };
        (if abr <= 0.0 || abr >= 96.0 { 2 } else { 1 }, abr + bonus)
    };

    let mut parts = vec![codec_pretty(&codec, &ext)];
    if chan_known {
        parts.push(channel_label(ch));
    }
    if lossless && asr > 0.0 {
        parts.push(format!("{} kHz", trim_num(asr / 1000.0)));
    }
    if !lossless && abr > 0.0 {
        parts.push(format!("{:.0} kbps", abr));
    }
    let original = note.contains("Original");
    let mut label = parts.join(" · ");
    if original {
        label.push_str(" · fichier original");
    }
    if !hint.is_empty() {
        label.push_str(" — ");
        label.push_str(hint);
    }
    let size = match num(f, "filesize") {
        s if s > 0.0 => s,
        _ => num(f, "filesize_approx"),
    };
    FormatClass {
        format_id: text(f, "format_id").into(),
        ext,
        codec,
        channels: ch,
        chan_known,
        abr,
        asr,
        spatial,
        quality,
        qscore,
        lossless,
        label,
        size,
        original,
    }
}

fn trim_num(x: f64) -> String {
    let s = format!("{x:.1}");
    s.strip_suffix(".0").map(str::to_string).unwrap_or(s).replace('.', ",")
}

// ------------------------------------------------------------------ metadata

pub fn meta_from(info: &Value, cand: Option<&Candidate>) -> Meta {
    let title_raw = text(info, "title");
    let title_raw = if title_raw.is_empty() { cand.map_or("", |c| c.title.as_str()) } else { title_raw };
    let mut upl = text(info, "uploader").to_string();
    if upl.is_empty() {
        upl = text(info, "channel").to_string();
    }
    if upl.is_empty() {
        upl = cand.map_or(String::new(), |c| c.uploader.clone());
    }
    let mut artist =
        info.get("artists").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_str).unwrap_or("").to_string();
    if artist.is_empty() {
        artist = text(info, "artist").to_string();
    }
    if artist.is_empty() {
        artist = text(info, "creator").to_string();
    }
    let track = text(info, "track");
    if artist.is_empty()
        && let Some(a) = upl.strip_suffix(" - Topic")
    {
        artist = a.to_string();
    }
    let mut title = title_raw.to_string();
    if !track.is_empty() {
        title = track.to_string();
    } else if let Some((left, right)) = split_dash(title_raw) {
        if artist.is_empty() {
            artist = left.to_string();
            title = right.to_string();
        } else if plain_key(left) == plain_key(&artist) {
            title = right.to_string();
        }
    }
    if artist.is_empty() {
        artist = upl;
    }
    if artist.is_empty() {
        artist = "Artiste inconnu".into();
    }
    let mut title = strip_video_noise(&title).trim().to_string();
    if title.is_empty() {
        title = "Sans titre".into();
    }
    let album = match text(info, "album") {
        "" => "Singles".to_string(),
        a => a.to_string(),
    };
    let track_no = num(info, "track_number") as u32;
    let year = info.get("release_year").and_then(Value::as_i64).map(|y| y.to_string()).unwrap_or_default();
    Meta { artist, title, album, track_no, year }
}

fn split_dash(s: &str) -> Option<(&str, &str)> {
    ["–", "—", "-"].iter().filter_map(|d| s.find(&format!(" {d} ")).map(|i| (i, d.len()))).min().map(|(i, n)| {
        let (l, r) = (s[..i].trim(), s[i + n + 2..].trim());
        (l, r)
    })
}

/// Removes "(Official Video)", "[Lyrics]", "(HD)"… from a title.
fn strip_video_noise(title: &str) -> String {
    const NOISE: &[&str] = &[
        "official video",
        "official music video",
        "official audio",
        "official music audio",
        "official lyric video",
        "official music lyric video",
        "official visualizer",
        "official visualiser",
        "official music visualizer",
        "lyrics",
        "lyric",
        "lyrics video",
        "lyric video",
        "audio",
        "audio only",
        "video clip",
        "hd",
        "hq",
        "4k",
        "visualizer",
        "visualiser",
    ];
    let mut out = String::new();
    let mut rest = title;
    while let Some(open) = rest.find(['(', '[']) {
        let close_ch = if rest.as_bytes()[open] == b'(' { ')' } else { ']' };
        match rest[open..].find(close_ch) {
            Some(rel) => {
                let inner = &rest[open + 1..open + rel];
                out.push_str(&rest[..open]);
                if !NOISE.contains(&plain_key(inner).as_str()) {
                    out.push_str(&rest[open..open + rel + 1]);
                }
                rest = &rest[open + rel + 1..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn source_name(key: &str) -> String {
    let k = key.to_ascii_lowercase();
    if k.contains("youtube") {
        "YouTube".into()
    } else if k.contains("soundcloud") {
        "SoundCloud".into()
    } else if k.contains("bandcamp") {
        "Bandcamp".into()
    } else if k.starts_with("http://") || k.starts_with("https://") {
        "Lien direct".into()
    } else if k.is_empty() {
        "?".into()
    } else {
        key.chars().take(12).collect()
    }
}

// ------------------------------------------------------------------ candidates and versions

/// Relevance, exclusion of unwanted versions (live, cover, karaoke…) and exact duplicates.
pub fn select_candidates(cands: Vec<Candidate>, query: &str, max: usize) -> Vec<Candidate> {
    let q_tokens: Vec<String> = plain_key(query).split(' ').filter(|t| t.chars().count() >= 2).map(str::to_string).collect();
    let q_flags = declared_tags(query).flags;
    let mut kept: Vec<Candidate> = Vec::new();
    let all = cands.clone();
    for mut c in cands {
        let hay = plain_key(&format!("{} {}", c.title, c.uploader));
        let hits = q_tokens.iter().filter(|t| hay.contains(t.as_str())).count();
        let mut rel = if q_tokens.is_empty() { 1.0 } else { hits as f64 / q_tokens.len() as f64 };
        if c.uploader.ends_with(" - Topic") {
            rel += 0.15;
        }
        if plain_key(&c.title).contains("official audio") {
            rel += 0.05;
        }
        c.rel = rel;
        let bad = declared_tags(&c.title).flags.iter().any(|f| f != "remaster" && !q_flags.contains(f));
        let ql = query.to_lowercase();
        let long_ok = ql.contains("mix") || ql.contains("album") || ql.contains("full");
        let bad_len = c.duration > 0.0 && (c.duration < 20.0 || (c.duration > 900.0 && !long_ok));
        if rel < 0.6 || bad || bad_len {
            continue;
        }
        kept.push(c);
    }
    if kept.is_empty() {
        kept = all.into_iter().take(3).collect();
    }
    kept.sort_by(|a, b| b.rel.total_cmp(&a.rel).then(a.idx.cmp(&b.idx)));
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for c in kept {
        let tg = declared_tags(&c.title);
        let key =
            format!("{}|{}|{}", norm_key(&c.title), [tg.claims, tg.declared].concat().join(","), (c.duration / 2.0).round());
        if seen.insert(key) {
            out.push(c);
            if out.len() >= max {
                break;
            }
        }
    }
    out
}

/// Builds a version from yt-dlp's JSON: every real audio stream, declarations and metadata.
pub fn new_version(info: &Value, cand: Option<&Candidate>) -> Option<Version> {
    let formats = info.get("formats").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut cls = Vec::new();
    for pass in [1, 2] {
        for f in &formats {
            let ac = text(f, "acodec");
            let vc = text(f, "vcodec");
            let ext = text(f, "ext");
            let audio_only_ext = matches!(ext, "wav" | "flac" | "mp3" | "m4a" | "opus" | "ogg" | "aif" | "aiff" | "aac" | "alac");
            let has_audio = !(ac.is_empty() || ac == "none") || ((vc.is_empty() || vc == "none") && audio_only_ext);
            let has_video = !(vc.is_empty() || vc == "none");
            if !has_audio || (pass == 1 && has_video) || (pass == 2 && !cls.is_empty()) {
                continue;
            }
            if text(f, "format_id").ends_with("-drc") || text(f, "format_note").contains("DRC") {
                continue;
            }
            cls.push(format_class(f));
        }
    }
    // A single direct file (no `formats` list): classify the info object itself.
    if cls.is_empty() && formats.is_empty() && info.get("acodec").is_some() {
        cls.push(format_class(info));
    }
    if cls.is_empty() {
        return None;
    }
    let title = match text(info, "title") {
        "" => cand.map_or(String::new(), |c| c.title.clone()),
        t => t.to_string(),
    };
    let desc: String = text(info, "description").chars().take(400).collect();
    let tags = declared_tags(&format!("{title} {desc}"));
    let url = match text(info, "webpage_url") {
        "" => cand.map_or(String::new(), |c| c.url.clone()),
        u => u.to_string(),
    };
    let source = source_name(match text(info, "extractor_key") {
        "" => cand.map_or("", |c| c.source.as_str()),
        k => k,
    });
    Some(Version {
        url,
        source,
        uploader: match text(info, "uploader") {
            "" => cand.map_or(String::new(), |c| c.uploader.clone()),
            u => u.to_string(),
        },
        duration: num(info, "duration"),
        meta: meta_from(info, cand),
        formats: cls,
        claims: tags.claims,
        declared: tags.declared,
        flags: tags.flags,
        license: text(info, "license").to_string(),
        rel: cand.map_or(1.0, |c| c.rel),
        title,
        fmt: None,
        spatial: 0,
        altered: false,
        eligible: true,
        excluded: None,
        score: 0.0,
        remark: String::new(),
        in_library: None,
    })
}

fn remark(v: &Version) -> String {
    let Some(f) = v.chosen() else { return String::new() };
    let mut r: Vec<String> = Vec::new();
    if f.spatial >= 6 {
        r.push("flux multicanal réel".into());
    }
    if v.altered {
        r.push(format!("{} déclaré : stéréo traité, non vérifiable", v.declared.join("/")));
    }
    for c in &v.claims {
        let confirmed = match c.as_str() {
            "Dolby Atmos" => f.spatial == 9,
            "360 Reality Audio" => f.spatial == 8,
            "DTS:X" => f.spatial == 7,
            _ => true,
        };
        if !confirmed {
            r.push(format!("mention « {c} » NON confirmée par le flux"));
        }
    }
    if v.flags.iter().any(|f| f == "remaster") {
        r.push("remaster".into());
    }
    if f.original {
        r.push("fichier original fourni par l'artiste".into());
    }
    if !v.license.is_empty() {
        r.push(format!("licence : {}", v.license.chars().take(30).collect::<String>()));
    }
    if v.in_library.is_some() {
        r.push("déjà dans la bibliothèque".into());
    }
    r.join(" · ")
}

/// Picks the best stream of a version for the mode and scores it.
pub fn resolve(v: &mut Version, mode: Mode, prefs: &Prefs) {
    if v.formats.is_empty() {
        v.fmt = None;
        v.eligible = false;
        v.score = -1.0;
        return;
    }
    let mut idx: Vec<usize> = (0..v.formats.len()).collect();
    let f = &v.formats;
    if mode == Mode::Immersion {
        idx.sort_by(|&a, &b| {
            f[b].spatial.cmp(&f[a].spatial).then(f[b].quality.cmp(&f[a].quality)).then(f[b].qscore.total_cmp(&f[a].qscore))
        });
    } else {
        let stereo: Vec<usize> = idx.iter().copied().filter(|&i| f[i].channels <= 2).collect();
        if !stereo.is_empty() {
            idx = stereo;
        }
        idx.sort_by(|&a, &b| f[b].quality.cmp(&f[a].quality).then(f[b].qscore.total_cmp(&f[a].qscore)));
    }
    let chosen = idx[0];
    v.fmt = Some(chosen);
    let fmt = &v.formats[chosen];
    v.altered = !v.declared.is_empty() && fmt.spatial < 6;
    let decl = if v.altered && prefs.include_8d { 5 } else { 0 };
    v.eligible = true;
    v.excluded = None;
    if mode != Mode::Manuel && v.altered && (!prefs.include_8d || matches!(mode, Mode::Lossless | Mode::HauteQualite)) {
        v.eligible = false;
        v.excluded = Some("version 8D/spatiale déclarée (stéréo traité) exclue dans ce mode".into());
    }
    if fmt.quality < prefs.floor {
        v.eligible = false;
        v.excluded = Some(format!("qualité sous votre seuil minimal ({})", floor_label(prefs.floor)));
    }
    if mode == Mode::Immersion {
        v.spatial = fmt.spatial.max(decl);
        v.score = v.spatial as f64 * 1e6 + fmt.quality as f64 * 1e4 + fmt.qscore * 10.0 + v.rel;
    } else {
        v.spatial = 0;
        v.score = fmt.quality as f64 * 1e4 + fmt.qscore * 10.0 + v.rel;
    }
    v.remark = remark(v);
}

pub fn floor_label(floor: u8) -> &'static str {
    match floor {
        0 | 1 => "aucun",
        2 => "qualité standard",
        3 => "sans perte",
        _ => "Hi-Res sans perte",
    }
}

/// Resolves every version and returns them best first, identical versions merged.
/// Unlike the legacy script there is NO fallback below the floor: ineligible versions stay
/// in the list (so the UI can explain why) but are never auto-downloaded.
pub fn rank(mut vers: Vec<Version>, mode: Mode, prefs: &Prefs) -> Vec<Version> {
    for v in vers.iter_mut() {
        resolve(v, mode, prefs);
    }
    vers.retain(|v| v.fmt.is_some());
    vers.sort_by(|a, b| b.eligible.cmp(&a.eligible).then(b.score.total_cmp(&a.score)));
    let mut seen = std::collections::HashSet::new();
    vers.into_iter()
        .filter(|v| seen.insert(format!("{}|{}|{}", norm_key(&v.title), v.declared.join(","), (v.duration / 2.0).round())))
        .collect()
}

pub fn reason(best: &Version, total: usize, mode: Mode) -> String {
    let Some(f) = best.chosen() else { return String::new() };
    let n = format!("parmi {total} version(s) analysée(s)");
    match mode {
        Mode::Immersion => {
            if f.spatial >= 6 {
                format!(
                    "Flux spatial/multicanal réel détecté ({}), prioritaire en mode Immersion. Confirmation définitive par FFprobe après téléchargement.",
                    f.label
                )
            } else if best.altered {
                format!(
                    "Aucun flux spatial natif (Atmos, 360RA, DTS:X, multicanal) {n}. Retenu : version « {} » déclarée par l'uploader, stéréo traité et non vérifiable.",
                    best.declared.join("/")
                )
            } else if f.quality >= 3 {
                format!("Aucune version spatiale réelle {n}. Meilleure version disponible : flux sans perte ({}).", f.label)
            } else {
                format!(
                    "Aucune version spatiale ni sans perte réelle {n}. Meilleure version disponible : {}, conservé tel quel (sans réencodage).",
                    f.label
                )
            }
        }
        Mode::Lossless => {
            if f.quality >= 3 {
                format!("Flux sans perte réel {n} : {}.", f.label)
            } else {
                format!(
                    "Aucun flux sans perte réel {n}. Meilleure version disponible : {}. Aucune conversion factice en FLAC n'est faite.",
                    f.label
                )
            }
        }
        _ => format!("Meilleur flux natif {n} : {}, sans réencodage.", f.label),
    }
}

// ------------------------------------------------------------------ after download

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    pub codec: String,
    pub profile: String,
    pub channels: u32,
    pub rate: u32,
    pub bits: u32,
    pub bit_rate: f64,
    pub duration: f64,
    pub size: f64,
    pub has_cover: bool,
}

/// Parses `ffprobe -show_format -show_streams -of json`.
pub fn parse_probe(json: &Value) -> Option<Probe> {
    let streams = json.get("streams")?.as_array()?;
    let audio = streams.iter().find(|s| text(s, "codec_type") == "audio")?;
    let format = json.get("format").cloned().unwrap_or(Value::Null);
    let has_cover = streams.iter().any(|s| s.get("disposition").map(|d| num(d, "attached_pic")) == Some(1.0))
        || streams.iter().chain(std::iter::once(&format)).any(|s| {
            s.get("tags")
                .and_then(Value::as_object)
                .is_some_and(|t| t.keys().any(|k| k.eq_ignore_ascii_case("metadata_block_picture")))
        });
    let mut duration = num(audio, "duration");
    if duration <= 0.0 {
        duration = num(&format, "duration");
    }
    let size = num(&format, "size");
    let mut br = num(audio, "bit_rate");
    if br <= 0.0 {
        br = num(&format, "bit_rate");
    }
    if br <= 0.0 && duration > 0.0 && size > 0.0 {
        br = size * 8.0 / duration;
    }
    let mut bits = num(audio, "bits_per_raw_sample");
    if bits <= 0.0 {
        bits = num(audio, "bits_per_sample");
    }
    Some(Probe {
        codec: text(audio, "codec_name").into(),
        profile: text(audio, "profile").into(),
        channels: num(audio, "channels") as u32,
        rate: num(audio, "sample_rate") as u32,
        bits: bits as u32,
        bit_rate: br,
        duration,
        size,
        has_cover,
    })
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TrueFormat {
    pub label: String,
    pub spatial: u8,
    pub quality: u8,
    pub atmos: bool,
}

/// The REAL format according to ffprobe (never according to the title).
pub fn true_format(p: &Probe) -> TrueFormat {
    let codec = p.codec.to_ascii_lowercase();
    let chl = channel_label(p.channels);
    let khz = trim_num(p.rate as f64 / 1000.0);
    let kbps = (p.bit_rate / 1000.0).round() as u32;
    let multi = if p.channels > 2 { 6 } else { 0 };
    let (label, spatial, quality, atmos) = if matches!(codec.as_str(), "eac3" | "truehd") && p.profile.contains("Atmos") {
        let kind = if codec == "truehd" { "TrueHD" } else { "E-AC-3 JOC" };
        (format!("Dolby Atmos ({kind}) · {chl}"), 9, 3, true)
    } else if codec == "dts" && p.profile.contains("DTS:X") {
        (format!("DTS:X · {chl}"), 7, 3, false)
    } else if codec.starts_with("mpegh") {
        (format!("MPEG-H 3D Audio (format de 360 Reality Audio) · {chl}"), 8, 3, false)
    } else if matches!(codec.as_str(), "eac3" | "ac3" | "ac4") {
        let plus = if codec == "eac3" { "Plus " } else { "" };
        (format!("Dolby Digital {plus}· {chl} · pas d'Atmos détecté"), multi, 2, false)
    } else if codec == "truehd" {
        (format!("Dolby TrueHD · {chl} · pas d'Atmos détecté"), multi, 3, false)
    } else if codec == "dts" {
        (format!("DTS ({}) · {chl} · pas de DTS:X détecté", p.profile), multi, 2, false)
    } else if matches!(codec.as_str(), "flac" | "alac" | "wavpack" | "ape") || codec.starts_with("pcm") {
        let hi = p.rate > 48_000 || p.bits > 16;
        let name = match codec.as_str() {
            "flac" => "FLAC".to_string(),
            "alac" => "ALAC".to_string(),
            c if c.starts_with("pcm") => "PCM/WAV".to_string(),
            c => c.to_uppercase(),
        };
        let bits = if p.bits > 0 { format!("{} bits / ", p.bits) } else { String::new() };
        (format!("{name}{} · {bits}{khz} kHz · {chl}", if hi { " Hi-Res" } else { "" }), multi, if hi { 4 } else { 3 }, false)
    } else {
        let quality = if codec == "mp3" || (kbps > 0 && kbps < 96) { 1 } else { 2 };
        let mut label = format!("{} · {chl}", codec_pretty(&codec, ""));
        if kbps > 0 {
            label.push_str(&format!(" · ~{kbps} kbps"));
        }
        if p.rate > 0 {
            label.push_str(&format!(" · {khz} kHz"));
        }
        (label, multi, quality, false)
    };
    TrueFormat { label, spatial, quality, atmos }
}

/// Turns yt-dlp's stderr into one sentence a user understands.
pub fn friendly_error(err: &str) -> String {
    let e = err.to_lowercase();
    let has = |p: &[&str]| p.iter().any(|x| e.contains(x));
    if has(&["sign in to confirm you", "not a bot"]) {
        "YouTube demande une vérification anti-robot. Mettez yt-dlp à jour (Réglages) puis réessayez plus tard.".into()
    } else if has(&["confirm your age", "age-restricted", "age restricted"]) {
        "Contenu soumis à une restriction d'âge (connexion requise) : non téléchargeable, aucun contournement n'est tenté.".into()
    } else if has(&["private video", "members-only", "join this channel", "requires login", "require login", "account"]) {
        "Contenu privé ou réservé aux abonnés : non téléchargeable, aucun contournement n'est tenté.".into()
    } else if has(&["not available in your country", "geo restrict", "geo-restrict", "blocked it in your country"]) {
        "Contenu indisponible dans votre pays.".into()
    } else if has(&["video unavailable", "has been removed", "is not available", "unavailable"]) {
        "Contenu indisponible ou supprimé.".into()
    } else if has(&["http error 429", "too many requests"]) {
        "Trop de requêtes : patientez quelques minutes.".into()
    } else if has(&["http error 403", "forbidden"]) {
        "Accès refusé par le serveur (403). Mettez yt-dlp à jour puis réessayez.".into()
    } else if has(&["requested format is not available"]) {
        "Le format choisi n'est plus proposé par la source.".into()
    } else if has(&["ffmpeg", "ffprobe"]) {
        "FFmpeg/FFprobe introuvable ou en erreur.".into()
    } else if has(&["getaddrinfo", "timed out", "connection", "temporary failure", "network"]) {
        "Problème réseau : vérifiez votre connexion.".into()
    } else if let Some(line) = err.lines().rev().find(|l| l.starts_with("ERROR")) {
        line.trim_start_matches("ERROR:").trim().chars().take(160).collect()
    } else {
        "Échec du téléchargement (voir le journal).".into()
    }
}

#[cfg(test)]
mod tests {
    //! Ported from legacy/Immersion.ps1 `Invoke-SelfTest` (same inputs, same expectations).
    use super::*;
    use serde_json::json;

    fn prefs() -> Prefs {
        Prefs { include_8d: true, floor: 0 }
    }

    #[test]
    fn classifies_streams() {
        let opus = format_class(
            &json!({"format_id":"251","acodec":"opus","vcodec":"none","abr":130,"asr":48000,"audio_channels":2,"ext":"webm"}),
        );
        let m4a = format_class(
            &json!({"format_id":"140","acodec":"mp4a.40.2","vcodec":"none","abr":129,"asr":44100,"audio_channels":2,"ext":"m4a"}),
        );
        let flac =
            format_class(&json!({"format_id":"x","acodec":"flac","vcodec":"none","asr":96000,"audio_channels":2,"ext":"flac"}));
        let flac44 = format_class(&json!({"format_id":"x","acodec":"flac","asr":44100,"audio_channels":2,"ext":"flac"}));
        let sc = format_class(&json!({"format_id":"download","ext":"wav","vcodec":"none","format_note":"Original"}));
        let ec3 = format_class(&json!({"format_id":"y","acodec":"ec-3","abr":640,"asr":48000,"audio_channels":6,"ext":"m4a"}));
        let s51 =
            format_class(&json!({"format_id":"258","acodec":"mp4a.40.2","abr":384,"asr":48000,"audio_channels":6,"ext":"m4a"}));
        let mp3 = format_class(&json!({"format_id":"m","acodec":"mp3","abr":320,"asr":44100,"audio_channels":2,"ext":"mp3"}));
        assert!(opus.quality == 2 && opus.spatial == 0 && opus.codec == "opus");
        assert!(m4a.quality == 2 && m4a.codec == "aac");
        assert_eq!(flac.quality, 4);
        assert_eq!(flac44.quality, 3);
        assert!(sc.quality == 3 && sc.original);
        assert!(ec3.spatial == 9 && ec3.label.contains("à confirmer"));
        assert!(s51.spatial == 6 && s51.label.contains("5.1"));
        assert_eq!(mp3.quality, 1);
    }

    #[test]
    fn reads_declarations() {
        assert!(declared_tags("Artiste - Titre (8D Audio) use headphones").declared.contains(&"8D/binaural".to_string()));
        let atmos = declared_tags("Artiste - Titre [Dolby Atmos]");
        assert!(atmos.claims.contains(&"Dolby Atmos".to_string()) && atmos.declared.is_empty());
        assert!(declared_tags("Artiste - Titre (Live at Wembley)").flags.contains(&"live".to_string()));
    }

    fn version(title: &str, formats: Value, rel: f64) -> Version {
        let info = json!({"title": title, "uploader": "Artiste", "duration": 200, "formats": formats,
            "webpage_url": format!("https://exemple/{}", plain_key(title).replace(' ', "-")), "extractor_key": "Youtube"});
        let cand = Candidate {
            url: "u".into(),
            title: title.into(),
            uploader: "Artiste".into(),
            duration: 200.0,
            source: "YouTube".into(),
            idx: 0,
            rel,
        };
        new_version(&info, Some(&cand)).unwrap()
    }

    fn sets() -> (Value, Value, Value) {
        let opus = json!([
            {"format_id":"251","acodec":"opus","vcodec":"none","abr":130,"asr":48000,"audio_channels":2,"ext":"webm"},
            {"format_id":"251-drc","acodec":"opus","vcodec":"none","abr":130,"asr":48000,"audio_channels":2,"ext":"webm","format_note":"medium, DRC"}
        ]);
        let flac = json!([{"format_id":"download","ext":"flac","vcodec":"none","acodec":"flac","asr":96000,"audio_channels":2,"format_note":"Original"}]);
        let s51 = json!([
            {"format_id":"258","acodec":"mp4a.40.2","vcodec":"none","abr":384,"asr":48000,"audio_channels":6,"ext":"m4a"},
            {"format_id":"251","acodec":"opus","vcodec":"none","abr":130,"asr":48000,"audio_channels":2,"ext":"webm"}
        ]);
        (opus, flac, s51)
    }

    #[test]
    fn selects_by_mode() {
        let (f_opus, f_flac, f51) = sets();
        let v_off = version("Artiste - Titre (Official Audio)", f_opus.clone(), 1.2);
        assert_eq!(v_off.formats.len(), 1, "-drc stream dropped");
        let v8d = version("Artiste - Titre (8D Audio)", f_opus.clone(), 1.0);
        let v_atm = version("Artiste - Titre (Dolby Atmos)", f_opus.clone(), 1.0);
        let v_fl = version("Artiste - Titre", f_flac, 1.0);
        let v51 = version("Artiste - Titre (Surround)", f51, 1.0);
        let all = vec![v_off.clone(), v8d.clone(), v_atm.clone(), v_fl.clone(), v51];

        let r = rank(all.clone(), Mode::Immersion, &prefs());
        assert!(r[0].title.contains("Surround"), "real 5.1 first");
        let four = vec![v_off.clone(), v8d.clone(), v_atm.clone(), v_fl.clone()];
        let r2 = rank(four.clone(), Mode::Immersion, &prefs());
        assert!(r2[0].title.contains("8D"), "declared 8D before lossless when allowed");
        assert!(r2[0].remark.contains("non vérifiable"));
        let r3 = rank(four, Mode::Immersion, &Prefs { include_8d: false, floor: 0 });
        assert_eq!(r3[0].chosen().unwrap().quality, 4, "without 8D the FLAC wins");

        let mut atm = v_atm.clone();
        resolve(&mut atm, Mode::Immersion, &prefs());
        assert!(atm.spatial == 0 && atm.remark.contains("NON confirmée"), "an Atmos mention on stereo gets no bonus");

        let r4 = rank(all, Mode::Lossless, &prefs());
        assert_eq!(r4[0].chosen().unwrap().quality, 4);
        let r5 = rank(vec![v_off, v8d, v_atm], Mode::HauteQualite, &prefs());
        assert!(r5.iter().filter(|v| v.eligible).all(|v| !v.title.contains("8D")), "altered 8D excluded");
        assert!(reason(&r5[0], 3, Mode::Immersion).contains("Aucune version spatiale"));
    }

    #[test]
    fn floor_blocks_everything_below_it() {
        let (f_opus, f_flac, _) = sets();
        let floor = Prefs { include_8d: true, floor: 3 };
        let r = rank(vec![version("A - T", f_opus.clone(), 1.0)], Mode::HauteQualite, &floor);
        assert!(r.iter().all(|v| !v.eligible), "no lossless stream: nothing eligible");
        assert!(r[0].excluded.as_deref().unwrap().contains("seuil"));
        let r = rank(vec![version("A - T", f_opus, 1.0), version("A - T (FLAC)", f_flac, 1.0)], Mode::HauteQualite, &floor);
        assert!(r[0].eligible && r[0].chosen().unwrap().lossless);
    }

    #[test]
    fn filters_candidates() {
        let mk = |t: &str, u: &str, d: f64, i: usize| Candidate {
            url: format!("https://exemple/{i}"),
            title: t.into(),
            uploader: u.into(),
            duration: d,
            source: "YouTube".into(),
            idx: i,
            rel: 1.0,
        };
        let cl = vec![
            mk("Daft Punk - Get Lucky (Official Audio)", "Daft Punk - Topic", 248.0, 0),
            mk("Daft Punk - Get Lucky (Live at Coachella)", "FestivalTV", 305.0, 1),
            mk("Get Lucky - Daft Punk (cover by Marie)", "Marie", 250.0, 2),
            mk("Daft Punk - Get Lucky (Official Audio)", "AutreChaine", 248.0, 3),
            mk("Une chanson sans rapport du tout", "Inconnu", 200.0, 4),
            mk("Daft Punk - Get Lucky (8D Audio)", "Audio8D", 248.0, 5),
            mk("Daft Punk - Get Lucky (1 hour loop)", "Boucle", 3600.0, 6),
        ];
        let sel = select_candidates(cl.clone(), "Daft Punk - Get Lucky", 8);
        assert!(!sel.iter().any(|c| ["Live", "cover", "loop", "sans rapport"].iter().any(|w| c.title.contains(w))));
        assert_eq!(sel.iter().filter(|c| c.title == "Daft Punk - Get Lucky (Official Audio)").count(), 1);
        assert_eq!(sel.iter().filter(|c| c.title.contains("8D")).count(), 1);
        assert!(sel[0].uploader.contains("Topic"));
        let live = select_candidates(cl, "Daft Punk - Get Lucky live", 8);
        assert_eq!(live.iter().filter(|c| c.title.contains("Live")).count(), 1);
    }

    #[test]
    fn names_keys_and_meta() {
        assert_eq!(safe_name("CON", 80), "_CON");
        assert_eq!(safe_name("AC/DC: Back?", 80), "AC_DC_ Back_");
        assert_eq!(safe_name("Titre [Remix]", 80), "Titre [Remix]");
        assert_eq!(norm_key("Beyoncé - Halo (Official Video)"), "beyonce halo");
        let m = meta_from(&json!({"title":"Daft Punk - Get Lucky (Official Audio)","uploader":"Daft Punk"}), None);
        assert_eq!((m.artist.as_str(), m.title.as_str()), ("Daft Punk", "Get Lucky"));
        let m2 = meta_from(&json!({"title":"X","uploader":"Bob - Topic","track":"Piste","album":"Alb","track_number":3}), None);
        assert!(m2.artist == "Bob" && m2.album == "Alb" && m2.track_no == 3);
        assert!(friendly_error("ERROR: [youtube] x: Sign in to confirm you're not a bot").contains("anti-robot"));
    }

    #[test]
    fn true_format_from_probe() {
        let flac = true_format(&Probe { codec: "flac".into(), channels: 2, rate: 96_000, bits: 24, ..Default::default() });
        assert!(flac.label.contains("FLAC Hi-Res") && flac.quality == 4 && !flac.atmos);
        let opus =
            true_format(&Probe { codec: "opus".into(), channels: 2, rate: 48_000, bit_rate: 130_000.0, ..Default::default() });
        assert!(opus.label.starts_with("Opus") && opus.quality == 2);
        let mp3 =
            true_format(&Probe { codec: "mp3".into(), channels: 2, rate: 44_100, bit_rate: 320_000.0, ..Default::default() });
        assert_eq!(mp3.quality, 1);
        let atmos = true_format(&Probe {
            codec: "eac3".into(),
            profile: "Dolby Digital Plus + Dolby Atmos".into(),
            channels: 6,
            ..Default::default()
        });
        assert!(atmos.atmos && atmos.spatial == 9);
        let dd = true_format(&Probe { codec: "eac3".into(), profile: "".into(), channels: 6, ..Default::default() });
        assert!(!dd.atmos && dd.label.contains("pas d'Atmos"));
    }
}
