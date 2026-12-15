//! External tools (yt-dlp, ffmpeg, ffprobe, optional deno): locate, install, run.
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const YTDLP_URL: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
const YTDLP_SUMS: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS";
const FFMPEG_ZIP: &str = "ffmpeg-master-latest-win64-gpl.zip";
const FFMPEG_BASE: &str = "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tools {
    pub ytdlp: Option<PathBuf>,
    pub ffmpeg: Option<PathBuf>,
    pub ffprobe: Option<PathBuf>,
    pub deno: bool,
    pub ytdlp_version: Option<String>,
}

impl Tools {
    pub fn ready(&self) -> bool {
        self.ytdlp.is_some() && self.ffmpeg.is_some() && self.ffprobe.is_some()
    }
}

fn on_path(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|d| d.join(name)).find(|p| p.is_file()))
}

/// Myvibes' own copy first (data/bin), then the system PATH.
pub fn find(bin: &Path, name: &str) -> Option<PathBuf> {
    Some(bin.join(name)).filter(|p| p.is_file()).or_else(|| on_path(name))
}

pub fn locate(bin: &Path) -> Tools {
    let find = |n: &str| find(bin, n);
    let ytdlp = find("yt-dlp.exe");
    let ytdlp_version = ytdlp.as_ref().and_then(|p| {
        run(p, &["--version"], Duration::from_secs(20), None).ok().filter(|o| o.code == 0).map(|o| o.out.trim().to_string())
    });
    Tools { ffmpeg: find("ffmpeg.exe"), ffprobe: find("ffprobe.exe"), deno: on_path("deno.exe").is_some(), ytdlp, ytdlp_version }
}

pub struct Output {
    pub code: i32,
    pub out: String,
    pub err: String,
    pub timed_out: bool,
}

/// A child process the job manager can kill (pause / cancel).
pub type Handle = Arc<Mutex<Option<Child>>>;

pub fn command(exe: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(exe);
    c.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

/// Runs a tool with a timeout, collecting stdout/stderr. `handle` lets another thread kill it.
pub fn run(exe: &Path, args: &[&str], timeout: Duration, handle: Option<&Handle>) -> std::io::Result<Output> {
    let mut child = command(exe, args).spawn()?;
    let mut so = child.stdout.take().expect("piped");
    let mut se = child.stderr.take().expect("piped");
    let t_out = std::thread::spawn(move || {
        let mut s = Vec::new();
        let _ = so.read_to_end(&mut s);
        String::from_utf8_lossy(&s).into_owned()
    });
    let t_err = std::thread::spawn(move || {
        let mut s = Vec::new();
        let _ = se.read_to_end(&mut s);
        String::from_utf8_lossy(&s).into_owned()
    });
    let shared: Handle = handle.cloned().unwrap_or_default();
    *shared.lock().unwrap() = Some(child);
    let start = Instant::now();
    let mut timed_out = false;
    let code = loop {
        let mut g = shared.lock().unwrap();
        let Some(c) = g.as_mut() else { break -1 };
        if let Some(st) = c.try_wait()? {
            g.take();
            break st.code().unwrap_or(-1);
        }
        if start.elapsed() > timeout {
            let _ = c.kill();
            let _ = c.wait();
            g.take();
            timed_out = true;
            break -1;
        }
        drop(g);
        std::thread::sleep(Duration::from_millis(50));
    };
    Ok(Output { code, out: t_out.join().unwrap_or_default(), err: t_err.join().unwrap_or_default(), timed_out })
}

/// Runs a tool and hands every stdout line to `on_line` (download progress).
pub fn run_streaming(exe: &Path, args: &[String], handle: &Handle, mut on_line: impl FnMut(&str)) -> std::io::Result<Output> {
    let mut child = command(exe, &args.iter().map(String::as_str).collect::<Vec<_>>()).spawn()?;
    let so = child.stdout.take().expect("piped");
    let mut se = child.stderr.take().expect("piped");
    let t_err = std::thread::spawn(move || {
        let mut s = Vec::new();
        let _ = se.read_to_end(&mut s);
        String::from_utf8_lossy(&s).into_owned()
    });
    *handle.lock().unwrap() = Some(child);
    for line in BufReader::new(so).lines() {
        match line {
            Ok(l) => on_line(&l),
            Err(_) => break,
        }
    }
    // stdout closed: the process ended or was killed by pause/cancel.
    let code = loop {
        let mut g = handle.lock().unwrap();
        match g.as_mut() {
            None => break -1,
            Some(c) => {
                if let Some(st) = c.try_wait()? {
                    g.take();
                    break st.code().unwrap_or(-1);
                }
            }
        }
        drop(g);
        std::thread::sleep(Duration::from_millis(30));
    };
    Ok(Output { code, out: String::new(), err: t_err.join().unwrap_or_default(), timed_out: false })
}

pub fn kill(handle: &Handle) {
    if let Some(c) = handle.lock().unwrap().as_mut() {
        let _ = c.kill();
    }
}

// ---------------------------------------------------------------- installation

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(900))).build().into()
}

/// Downloads `url` to `dest`, returning the SHA-256 of what was written.
fn fetch(url: &str, dest: &Path, progress: &dyn Fn(u64, u64)) -> Result<String, String> {
    fetch_with(&agent(), url, dest, None, progress).map_err(|e| match e {
        FetchError::Status(s) => format!("{url} : réponse {s} du serveur"),
        FetchError::TooBig => "Fichier trop volumineux.".into(),
        FetchError::Other(e) => format!("{url} : {e}"),
    })
}

/// Why a download failed, so that each caller words it for its own screen.
#[derive(Debug)]
pub(crate) enum FetchError {
    /// The server answered, but not with the file (HTTP status).
    Status(u16),
    TooBig,
    /// Network or disk error, as reported.
    Other(String),
}

/// Same, with the caller's agent and an optional size limit (announced or received: the download stops).
pub(crate) fn fetch_with(
    agent: &ureq::Agent,
    url: &str,
    dest: &Path,
    max_bytes: Option<u64>,
    progress: &dyn Fn(u64, u64),
) -> Result<String, FetchError> {
    let other = |e: &dyn std::fmt::Display| FetchError::Other(e.to_string());
    let too_big = |n: u64| max_bytes.is_some_and(|m| n > m);
    let mut resp = agent.get(url).call().map_err(|e| other(&e))?;
    if resp.status() != 200 {
        return Err(FetchError::Status(resp.status().as_u16()));
    }
    let total = resp.body().content_length().unwrap_or(0);
    if too_big(total) {
        return Err(FetchError::TooBig);
    }
    let mut reader = resp.body_mut().as_reader();
    let tmp = dest.with_extension("part");
    let mut file = std::fs::File::create(&tmp).map_err(|e| other(&e))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| other(&e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| other(&e))?;
        done += n as u64;
        if too_big(done) {
            drop(file);
            let _ = std::fs::remove_file(&tmp);
            return Err(FetchError::TooBig);
        }
        progress(done, total);
    }
    drop(file);
    std::fs::rename(&tmp, dest).map_err(|e| other(&e))?;
    Ok(hex(&hasher.finalize()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn text(url: &str) -> Result<String, String> {
    agent().get(url).call().map_err(|e| format!("{url} : {e}"))?.body_mut().read_to_string().map_err(|e| e.to_string())
}

/// Finds `name`'s hash in a `sha256sum`-style list ("<hash>  <name>").
pub fn expected_hash(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        let (h, n) = (it.next()?, it.next()?);
        (n.trim_start_matches('*') == name).then(|| h.to_ascii_lowercase())
    })
}

/// Installs yt-dlp and FFmpeg from their official releases, verifying SHA-256 checksums.
/// Files that fail verification are deleted and never run.
pub fn install(bin: &Path, progress: &dyn Fn(&str, u64, u64)) -> Result<(), String> {
    std::fs::create_dir_all(bin).map_err(|e| e.to_string())?;

    let sums = text(YTDLP_SUMS)?;
    let want = expected_hash(&sums, "yt-dlp.exe").ok_or("empreinte de yt-dlp.exe introuvable")?;
    let exe = bin.join("yt-dlp.exe.new");
    let got = fetch(YTDLP_URL, &exe, &|d, t| progress("yt-dlp", d, t))?;
    if got != want {
        let _ = std::fs::remove_file(&exe);
        return Err("yt-dlp : empreinte SHA-256 incorrecte, fichier supprimé".into());
    }
    std::fs::rename(&exe, bin.join("yt-dlp.exe")).map_err(|e| e.to_string())?;

    let sums = text(&format!("{FFMPEG_BASE}checksums.sha256"))?;
    let want = expected_hash(&sums, FFMPEG_ZIP).ok_or("empreinte de FFmpeg introuvable")?;
    let zip_path = bin.join(FFMPEG_ZIP);
    let got = fetch(&format!("{FFMPEG_BASE}{FFMPEG_ZIP}"), &zip_path, &|d, t| progress("FFmpeg", d, t))?;
    if got != want {
        let _ = std::fs::remove_file(&zip_path);
        return Err("FFmpeg : empreinte SHA-256 incorrecte, archive supprimée".into());
    }
    let file = std::fs::File::open(&zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    for name in ["ffmpeg.exe", "ffprobe.exe"] {
        let idx = (0..archive.len())
            .find(|&i| archive.by_index(i).is_ok_and(|f| f.name().is_ok_and(|n| n.ends_with(&format!("/bin/{name}")))))
            .ok_or(format!("{name} absent de l'archive"))?;
        let mut entry = archive.by_index(idx).map_err(|e| e.to_string())?;
        let mut out = std::fs::File::create(bin.join(name)).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_file(&zip_path);
    Ok(())
}

/// `yt-dlp -U`: yt-dlp updates itself and verifies its own release signature.
pub fn update_ytdlp(ytdlp: &Path) -> Result<String, String> {
    let o = run(ytdlp, &["-U"], Duration::from_secs(300), None).map_err(|e| e.to_string())?;
    if o.code == 0 {
        Ok(o.out.lines().last().unwrap_or("").to_string())
    } else {
        Err(o.err.lines().last().unwrap_or("échec de la mise à jour").to_string())
    }
}

// ---------------------------------------------------------------- verification

pub fn probe(ffprobe: &Path, file: &Path) -> Option<super::classify::Probe> {
    let path = file.to_string_lossy();
    let o = run(ffprobe, &["-v", "error", "-show_format", "-show_streams", "-of", "json", &path], Duration::from_secs(60), None)
        .ok()?;
    if o.code != 0 {
        return None;
    }
    let json: serde_json::Value = serde_json::from_str(&o.out).ok()?;
    super::classify::parse_probe(&json)
}

pub enum Integrity {
    Ok,
    /// FFmpeg cannot decode this codec: only the container was checked.
    ContainerOnly,
    /// The full decode took too long (slow PC, very long file): not proven corrupt.
    Unverified,
    Corrupt(String),
}

/// Decodes the whole file. `-err_detect crccheck` is required, without it FFmpeg lets corrupt FLAC through.
pub fn check_integrity(ffmpeg: &Path, file: &Path, duration: f64) -> Integrity {
    let path = file.to_string_lossy();
    let timeout = Duration::from_secs_f64((duration * 1.5 + 60.0).clamp(60.0, 1800.0));
    let args = [
        "-v",
        "error",
        "-xerror",
        "-nostdin",
        "-err_detect",
        "+crccheck+bitstream+buffer",
        "-i",
        &path,
        "-vn",
        "-f",
        "null",
        "-",
    ];
    match run(ffmpeg, &args, timeout, None) {
        Err(e) => Integrity::Corrupt(e.to_string()),
        Ok(o) if o.timed_out => Integrity::Unverified,
        Ok(o) => {
            let err = o.err.trim();
            if o.code == 0 && err.is_empty() {
                Integrity::Ok
            } else if ["Decoder", "Unknown decoder", "No decoder", "Unsupported codec", "not supported"]
                .iter()
                .any(|p| err.contains(p))
            {
                Integrity::ContainerOnly
            } else {
                Integrity::Corrupt(err.lines().last().unwrap_or("").chars().take(120).collect())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sha256_lists() {
        let sums = "abc123  yt-dlp\nDEF456  yt-dlp.exe\n789  *ffmpeg-master-latest-win64-gpl.zip\n";
        assert_eq!(expected_hash(sums, "yt-dlp.exe").as_deref(), Some("def456"));
        assert_eq!(expected_hash(sums, FFMPEG_ZIP).as_deref(), Some("789"));
        assert_eq!(expected_hash(sums, "absent"), None);
    }

    /// Needs ffmpeg/ffprobe on PATH; mirrors the legacy self-test's FFmpeg section.
    #[test]
    #[ignore = "needs ffmpeg and ffprobe on PATH"]
    fn probes_and_detects_corruption() {
        let t = locate(Path::new("does-not-exist"));
        let (ffmpeg, ffprobe) = (t.ffmpeg.unwrap(), t.ffprobe.unwrap());
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let p = probe(&ffprobe, &fixtures.join("tone.flac")).unwrap();
        let tf = super::super::classify::true_format(&p);
        assert!(tf.label.starts_with("FLAC") && !tf.atmos && tf.quality >= 3);
        assert!(matches!(check_integrity(&ffmpeg, &fixtures.join("tone.flac"), p.duration), Integrity::Ok));
        assert!(matches!(check_integrity(&ffmpeg, &fixtures.join("tone.opus"), 2.0), Integrity::Ok));
        let tmp = std::env::temp_dir().join(format!("myvibes-corrupt-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        for f in ["tone.flac", "tone.opus"] {
            let mut bytes = std::fs::read(fixtures.join(f)).unwrap();
            let mid = bytes.len() / 2;
            for b in &mut bytes[mid..mid + 300] {
                *b ^= 0xFF;
            }
            let bad = tmp.join(f);
            std::fs::write(&bad, bytes).unwrap();
            assert!(matches!(check_integrity(&ffmpeg, &bad, 2.0), Integrity::Corrupt(_)), "{f} corruption not detected");
        }
        let _ = std::fs::remove_dir_all(tmp);
    }
}
