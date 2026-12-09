//! Themes are data, never code: a JSON file with known token keys, typed values and
//! assets confined to the theme's own folder. Everything is validated here before the UI sees it.
use crate::{AppState, CmdResult, err};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

#[derive(Clone, Copy)]
enum Kind {
    Color,
    /// pixels, 0..=64
    Length,
    /// 0..=1
    Unit,
    /// 0..=3
    Speed,
    Font,
    Shadow,
}

/// Every token a theme may set, and its type. Anything else is rejected.
const TOKENS: &[(&str, Kind)] = &[
    ("c-bg", Kind::Color),
    ("c-surface", Kind::Color),
    ("c-surface-2", Kind::Color),
    ("c-border", Kind::Color),
    ("c-text", Kind::Color),
    ("c-text-dim", Kind::Color),
    ("c-accent", Kind::Color),
    ("c-accent-text", Kind::Color),
    ("c-danger", Kind::Color),
    ("c-success", Kind::Color),
    ("c-warning", Kind::Color),
    ("c-focus", Kind::Color),
    ("radius-s", Kind::Length),
    ("radius-m", Kind::Length),
    ("radius-l", Kind::Length),
    ("blur", Kind::Length),
    ("surface-opacity", Kind::Unit),
    ("glass", Kind::Unit),
    ("motion-speed", Kind::Speed),
    ("font-ui", Kind::Font),
    ("font-display", Kind::Font),
    ("font-size-base", Kind::Length),
    ("shadow", Kind::Shadow),
];

/// What a theme may choose for its universe, and among what. Anything else is rejected.
pub const LOOK: &[(&str, &[&str])] = &[
    ("material", &["flat", "glass-light", "glass", "glass-deep", "holo", "neon", "paper", "analog", "oled"]),
    ("player", &["bar", "floating", "pill", "deck"]),
    ("mini", &["clean", "glass", "holo", "modular", "analog", "dark"]),
    ("visualizer", &["bars", "wave", "circle", "spectrum", "vu", "particles", "holo", "minimal"]),
    ("layout", &["equilibre", "lecteur", "bibliotheque", "minimal"]),
    ("immersive", &["three", "player-lyrics", "player-only", "library-player"]),
    // The composition of the three zones and of the shell (`ui/src/lib/tokens/universes.css`).
    (
        "universe",
        &[
            "studio",
            "amoled",
            "anime",
            "cyberpunk",
            "orbital",
            "arena",
            "crystal",
            "cinema",
            "editorial",
            "organic",
            "analog",
            "liquid",
            "emerald",
            "sable",
        ],
    ),
    (
        "scene",
        &[
            "nature",
            "forets",
            "cascades",
            "oceans",
            "montagnes",
            "pluie",
            "ciels",
            "fantasy",
            "feerique",
            "cyberpunk",
            "futuriste",
            "gaming",
            "anime",
            "retro",
            "abstrait",
            "amoled",
            "villes",
        ],
    ),
];

const GENERATED: &[&str] = &["none", "aurora", "particles", "waves", "grid", "stars"];
pub(crate) const IMAGE_EXT: &[&str] = &["jpg", "jpeg", "png", "webp", "avif"];
pub(crate) const VIDEO_EXT: &[&str] = &["mp4", "webm"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Background {
    /// "generated" | "image" | "video"
    #[serde(rename = "type")]
    pub kind: String,
    /// Generated preset name, or a file name inside the theme folder.
    pub src: String,
    /// Image shown instead of a video when the PC is busy or the video cannot play.
    #[serde(default)]
    pub fallback: Option<String>,
    /// Accent color used by generated backgrounds.
    #[serde(default)]
    pub tint: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub version: u32,
    pub tokens: BTreeMap<String, String>,
    pub background: Background,
    /// The theme's universe: choices among what Myvibes provides (see `LOOK`). Words only, never code.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub look: BTreeMap<String, String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ThemeEntry {
    #[serde(flatten)]
    pub theme: Theme,
    pub builtin: bool,
    /// Absolute paths of the background assets (served through the asset protocol).
    pub background_path: Option<String>,
    pub fallback_path: Option<String>,
}

fn is_color(v: &str) -> bool {
    let h = v.strip_prefix('#').unwrap_or("");
    matches!(h.len(), 3 | 4 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit())
}

fn px(v: &str, max: f64) -> bool {
    v.strip_suffix("px").and_then(|n| n.parse::<f64>().ok()).is_some_and(|n| (0.0..=max).contains(&n))
}

fn in_range(v: &str, max: f64) -> bool {
    v.parse::<f64>().is_ok_and(|n| (0.0..=max).contains(&n))
}

/// Font families: letters, digits, spaces, commas, hyphens and quotes only (no url(), no ;).
fn is_font(v: &str) -> bool {
    !v.is_empty() && v.len() <= 200 && v.chars().all(|c| c.is_alphanumeric() || " ,-_\"'".contains(c))
}

/// `0 8px 24px rgb(0 0 0 / 0.35)`-like shadows, or `none`; no functions other than rgb().
fn is_shadow(v: &str) -> bool {
    if v == "none" {
        return true;
    }
    let cleaned = v.replace("rgb(", "").replace(')', "");
    v.len() <= 120
        && v.matches('(').count() <= 1
        && (v.matches('(').count() == 0 || v.contains("rgb("))
        && cleaned.chars().all(|c| c.is_ascii_alphanumeric() || " .#/-".contains(c))
}

fn safe_file(name: &str, exts: &[&str]) -> bool {
    let p = Path::new(name);
    p.components().count() == 1
        && !name.contains("..")
        && p.extension().and_then(|e| e.to_str()).is_some_and(|e| exts.contains(&e.to_ascii_lowercase().as_str()))
}

pub fn validate(t: &Theme) -> Result<(), String> {
    if t.id.is_empty() || t.id.len() > 48 || !t.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("Identifiant de thème invalide (lettres, chiffres et tirets).".into());
    }
    if t.name.trim().is_empty() || t.name.len() > 60 {
        return Err("Nom de thème invalide.".into());
    }
    for (k, v) in &t.look {
        let allowed = LOOK.iter().find(|(key, _)| key == k).map(|(_, values)| *values);
        if !allowed.is_some_and(|values| values.contains(&v.as_str())) {
            return Err(format!("Choix d'univers inconnu : {k} = {v}"));
        }
    }
    for (k, v) in &t.tokens {
        let kind = TOKENS.iter().find(|(n, _)| n == k).map(|(_, kind)| *kind).ok_or(format!("Jeton inconnu : {k}"))?;
        let ok = match kind {
            Kind::Color => is_color(v),
            Kind::Length => px(v, 64.0),
            Kind::Unit => in_range(v, 1.0),
            Kind::Speed => in_range(v, 3.0),
            Kind::Font => is_font(v),
            Kind::Shadow => is_shadow(v),
        };
        if !ok {
            return Err(format!("Valeur invalide pour {k} : {v}"));
        }
    }
    let b = &t.background;
    match b.kind.as_str() {
        "generated" if GENERATED.contains(&b.src.as_str()) => {}
        "image" if safe_file(&b.src, IMAGE_EXT) => {}
        "video" if safe_file(&b.src, VIDEO_EXT) => {}
        _ => return Err("Arrière-plan invalide.".into()),
    }
    if let Some(f) = &b.fallback
        && !safe_file(f, IMAGE_EXT)
    {
        return Err("Image de secours invalide.".into());
    }
    if let Some(c) = &b.tint
        && !is_color(c)
    {
        return Err("Teinte invalide.".into());
    }
    Ok(())
}

fn user_dir(app: &AppHandle) -> PathBuf {
    app.state::<AppState>().data_dir.join("themes")
}

fn builtin_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().resource_dir().ok().map(|d| d.join("themes")).filter(|d| d.is_dir()).or_else(|| {
        // dev: themes/ sits next to src-tauri
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../themes")).filter(|d| d.is_dir())
    })
}

/// Reads `<dir>/<id>/theme.json`, validates it and resolves its assets inside that folder only.
/// `stored`: a theme already installed keeps working when another version of the app wrote
/// universe choices this one does not know (they are dropped); an import stays strict.
fn read_theme(folder: &Path, builtin: bool, stored: bool) -> Result<ThemeEntry, String> {
    let raw = std::fs::read_to_string(folder.join("theme.json")).map_err(err)?;
    let mut theme: Theme = serde_json::from_str(&raw).map_err(|e| format!("theme.json : {e}"))?;
    if stored {
        theme.look.retain(|k, v| LOOK.iter().any(|(key, values)| key == k && values.contains(&v.as_str())));
    }
    validate(&theme)?;
    let root = folder.canonicalize().map_err(err)?;
    let asset = |name: &str| -> Option<String> {
        let p = root.join(name).canonicalize().ok()?;
        p.starts_with(&root).then(|| p.display().to_string())
    };
    let background_path = (theme.background.kind != "generated").then(|| asset(&theme.background.src)).flatten();
    let fallback_path = theme.background.fallback.as_deref().and_then(asset);
    Ok(ThemeEntry { theme, builtin, background_path, fallback_path })
}

fn scan_dir(dir: &Path, builtin: bool, out: &mut Vec<ThemeEntry>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        if e.path().is_dir() {
            match read_theme(&e.path(), builtin, true) {
                Ok(t) if !out.iter().any(|x| x.theme.id == t.theme.id) => out.push(t),
                Ok(_) => {}
                Err(er) => log::warn!("theme {} ignored: {er}", e.path().display()),
            }
        }
    }
}

#[tauri::command]
pub async fn themes_list(app: AppHandle) -> CmdResult<Vec<ThemeEntry>> {
    let mut out = Vec::new();
    if let Some(d) = builtin_dir(&app) {
        scan_dir(&d, true, &mut out);
    }
    scan_dir(&user_dir(&app), false, &mut out);
    Ok(out)
}

/// Saves a user theme (created or edited in the theme editor). Built-in themes are read-only.
#[tauri::command]
pub async fn theme_save(theme: Theme, copy_assets_from: Option<String>, app: AppHandle) -> CmdResult<ThemeEntry> {
    validate(&theme)?;
    if builtin_dir(&app).is_some_and(|d| d.join(&theme.id).is_dir()) {
        return Err("Ce thème est intégré : dupliquez-le pour le modifier.".into());
    }
    let dir = user_dir(&app).join(&theme.id);
    std::fs::create_dir_all(&dir).map_err(err)?;
    // When duplicating, bring the source theme's background files along (only the declared ones).
    if let Some(src) = copy_assets_from.as_deref().and_then(|s| PathBuf::from(s).canonicalize().ok())
        && src.is_dir()
    {
        for name in [Some(theme.background.src.as_str()), theme.background.fallback.as_deref()].into_iter().flatten() {
            // Resolved like read_theme does: a link pointing outside the source folder is not followed.
            let Ok(from) = src.join(name).canonicalize() else {
                continue;
            };
            if from.starts_with(&src) && from.is_file() && safe_file(name, &[IMAGE_EXT, VIDEO_EXT].concat()) {
                std::fs::copy(&from, dir.join(name)).map_err(err)?;
            }
        }
    }
    std::fs::write(dir.join("theme.json"), serde_json::to_string_pretty(&theme).map_err(err)?).map_err(err)?;
    read_theme(&dir, false, false)
}

/// Copies an image or video chosen by the user into a user theme folder; returns the file name.
#[tauri::command]
pub async fn theme_add_asset(id: String, path: String, app: AppHandle) -> CmdResult<String> {
    let src = PathBuf::from(&path);
    let name = src.file_name().and_then(|n| n.to_str()).ok_or("Fichier invalide")?.replace(' ', "_");
    if !safe_file(&name, &[IMAGE_EXT, VIDEO_EXT].concat()) {
        return Err("Formats acceptés : JPG, PNG, WebP, AVIF, MP4, WebM.".into());
    }
    let meta = std::fs::metadata(&src).map_err(err)?;
    if meta.len() > 300 * 1024 * 1024 {
        return Err("Fichier trop volumineux (300 Mo maximum).".into());
    }
    if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("Identifiant invalide".into());
    }
    let dir = user_dir(&app).join(&id);
    std::fs::create_dir_all(&dir).map_err(err)?;
    std::fs::copy(&src, dir.join(&name)).map_err(err)?;
    Ok(name)
}

#[tauri::command]
pub async fn theme_delete(id: String, app: AppHandle) -> CmdResult<()> {
    if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') || id.is_empty() {
        return Err("Identifiant invalide".into());
    }
    let dir = user_dir(&app).join(&id);
    if dir.is_dir() {
        // Only a user theme folder created by Myvibes, never anything else.
        std::fs::remove_dir_all(dir).map_err(err)?;
    }
    Ok(())
}

/// Imports a theme folder (theme.json + assets): validated first, then copied as a user theme.
#[tauri::command]
pub async fn theme_import(folder: String, app: AppHandle) -> CmdResult<ThemeEntry> {
    let src = PathBuf::from(folder);
    let entry = read_theme(&src, false, false)?;
    let mut theme = entry.theme;
    let existing = themes_list(app.clone()).await?;
    while existing.iter().any(|t| t.theme.id == theme.id) {
        theme.id = format!("{}-copie", theme.id);
    }
    theme_save(theme, Some(src.display().to_string()), app).await
}

/// Exports a theme folder to `dest/<id>/` so it can be shared.
#[tauri::command]
pub async fn theme_export(id: String, dest: String, app: AppHandle) -> CmdResult<String> {
    let list = themes_list(app.clone()).await?;
    let t = list.into_iter().find(|t| t.theme.id == id).ok_or("Thème introuvable")?;
    let out = PathBuf::from(dest).join(&t.theme.id);
    std::fs::create_dir_all(&out).map_err(err)?;
    std::fs::write(out.join("theme.json"), serde_json::to_string_pretty(&t.theme).map_err(err)?).map_err(err)?;
    for p in [t.background_path, t.fallback_path].into_iter().flatten() {
        let p = PathBuf::from(p);
        if let Some(n) = p.file_name() {
            std::fs::copy(&p, out.join(n)).map_err(err)?;
        }
    }
    Ok(out.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme(tokens: &[(&str, &str)], bg: (&str, &str)) -> Theme {
        Theme {
            id: "t".into(),
            name: "T".into(),
            version: 1,
            tokens: tokens.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            background: Background { kind: bg.0.into(), src: bg.1.into(), fallback: None, tint: None },
            look: BTreeMap::new(),
        }
    }

    #[test]
    fn accepts_the_depths_of_glass_and_the_pill_player() {
        let mut t = theme(&[], ("generated", "none"));
        for material in ["glass-light", "glass", "glass-deep"] {
            t.look = BTreeMap::from([("material".to_string(), material.to_string()), ("player".to_string(), "pill".to_string())]);
            assert!(validate(&t).is_ok(), "{material}");
        }
    }

    #[test]
    fn stored_theme_survives_an_unknown_look() {
        // Saved by another version of the app: its unknown choices are dropped, not the whole theme.
        let dir = std::env::temp_dir().join(format!("myvibes-theme-look-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let json = r##"{"id":"t","name":"T","version":1,"tokens":{},"background":{"type":"generated","src":"none"},"look":{"material":"lava","player":"deck","gadget":"x"}}"##;
        std::fs::write(dir.join("theme.json"), json).unwrap();
        let stored = read_theme(&dir, false, true).unwrap();
        assert_eq!(stored.theme.look, BTreeMap::from([("player".to_string(), "deck".to_string())]));
        assert!(read_theme(&dir, false, false).is_err(), "an import stays strict");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn accepts_typed_tokens() {
        let t = theme(
            &[
                ("c-bg", "#0b0614"),
                ("blur", "12px"),
                ("surface-opacity", "0.7"),
                ("glass", "0.8"),
                ("motion-speed", "1.5"),
                ("font-ui", "\"Segoe UI\", sans-serif"),
                ("shadow", "0 8px 24px rgb(0 0 0 / 0.35)"),
            ],
            ("generated", "aurora"),
        );
        validate(&t).unwrap();
    }

    fn with_look(pairs: &[(&str, &str)]) -> Theme {
        let mut t = theme(&[], ("generated", "none"));
        t.look = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        t
    }

    #[test]
    fn accepts_a_whitelisted_look() {
        validate(&with_look(&[
            ("material", "holo"),
            ("player", "floating"),
            ("mini", "holo"),
            ("visualizer", "vu"),
            ("layout", "lecteur"),
            ("immersive", "player-lyrics"),
            ("scene", "cyberpunk"),
        ]))
        .unwrap();
        validate(&with_look(&[])).unwrap();
    }

    #[test]
    fn rejects_unknown_look_keys_and_values() {
        for (k, v) in [
            ("material", "lava"),
            ("script", "x"),
            ("player", "bar; }"),
            ("visualizer", ""),
            ("scene", "../x"),
            ("Material", "holo"),
        ] {
            assert!(validate(&with_look(&[(k, v)])).is_err(), "{k}={v} accepted");
        }
    }

    #[test]
    fn bundled_themes_define_a_universe() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes");
        let mut ids = Vec::new();
        let mut universes = std::collections::BTreeSet::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let t: Theme = serde_json::from_str(&std::fs::read_to_string(e.path().join("theme.json")).unwrap()).unwrap();
            for (key, _) in LOOK {
                assert!(t.look.contains_key(*key), "{} has no `{key}`", t.id);
            }
            universes.insert(t.look["universe"].clone());
            ids.push(t.id);
        }
        assert!(ids.iter().any(|i| i == "vert"), "the « Vert (style Apple) » theme is missing");
        assert!(ids.len() >= 12);
        // Each bundled theme has a composition of its own; "studio" is left to the built-in default.
        assert_eq!(universes.len(), ids.len());
        assert!(!universes.contains("studio"));
    }

    #[test]
    fn rejects_css_injection_and_escapes() {
        for (k, v) in [
            ("c-bg", "red; background: url(http://x)"),
            ("c-bg", "url(http://evil)"),
            ("font-ui", "x; } body { display:none"),
            ("font-ui", "url(x)"),
            ("shadow", "0 0 0 url(http://x)"),
            ("blur", "999px"),
            ("glass", "1.5"),
            ("unknown-token", "#fff"),
        ] {
            assert!(validate(&theme(&[(k, v)], ("generated", "none"))).is_err(), "{k}={v} accepted");
        }
        assert!(validate(&theme(&[], ("image", "../../secret.jpg"))).is_err());
        assert!(validate(&theme(&[], ("image", "C:\\Windows\\x.jpg"))).is_err());
        assert!(validate(&theme(&[], ("video", "clip.exe"))).is_err());
        assert!(validate(&theme(&[], ("generated", "<script>"))).is_err());
    }

    #[test]
    fn bundled_themes_are_valid() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes");
        let mut out = Vec::new();
        scan_dir(&dir, true, &mut out);
        assert_eq!(out.len(), 13, "the 13 bundled themes must all load");
    }

    #[test]
    fn sable_is_the_matte_default_look() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes/sable");
        let t = read_theme(&dir, true, false).unwrap().theme;
        for (k, v) in [("universe", "sable"), ("material", "flat"), ("visualizer", "wave"), ("immersive", "player-lyrics")] {
            assert_eq!(t.look.get(k).map(String::as_str), Some(v), "{k}");
        }
        assert_eq!(t.tokens["c-accent"], "#D4B48C");
    }
}
