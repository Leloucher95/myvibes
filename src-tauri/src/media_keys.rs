//! Windows media transport controls: keyboard media keys, headset buttons and the
//! media flyout of Windows all go through SMTC.
use crate::audio::{Cmd, Engine, PlayerState, Status};
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig, SeekDirection};
use std::time::Duration;

pub struct MediaKeys {
    controls: MediaControls,
    last_path: Option<String>,
    last_status: Option<Status>,
}

impl MediaKeys {
    pub fn new(window: &tauri::WebviewWindow, engine: Engine) -> Option<Self> {
        let hwnd = window.hwnd().ok()?.0;
        let config = PlatformConfig { display_name: "Myvibes", dbus_name: "myvibes", hwnd: Some(hwnd) };
        let mut controls = MediaControls::new(config).map_err(|e| log::warn!("media keys unavailable: {e}")).ok()?;
        let attached = controls.attach(move |ev| match ev {
            MediaControlEvent::Play => engine.send(Cmd::Play),
            MediaControlEvent::Pause => engine.send(Cmd::Pause),
            MediaControlEvent::Toggle => engine.send(Cmd::Toggle),
            MediaControlEvent::Next => engine.send(Cmd::Next),
            MediaControlEvent::Previous => engine.send(Cmd::Prev),
            MediaControlEvent::Stop => engine.send(Cmd::Stop),
            MediaControlEvent::SetPosition(MediaPosition(d)) => engine.send(Cmd::Seek { secs: d.as_secs_f64() }),
            MediaControlEvent::SeekBy(dir, d) => engine.send(Cmd::SeekBy { secs: signed(dir, d) }),
            MediaControlEvent::Seek(dir) => engine.send(Cmd::SeekBy { secs: signed(dir, Duration::from_secs(10)) }),
            _ => {}
        });
        if let Err(e) = attached {
            log::warn!("media keys attach failed: {e}");
            return None;
        }
        Some(Self { controls, last_path: None, last_status: None })
    }

    pub fn update(&mut self, s: &PlayerState) {
        let path = s.current.as_ref().map(|c| c.path.clone());
        if path != self.last_path {
            if let Some(c) = &s.current {
                let cover = c.cover.as_ref().map(|p| format!("file://{p}"));
                let meta = MediaMetadata {
                    title: Some(&c.title),
                    artist: Some(&c.artist),
                    album: Some(&c.album),
                    cover_url: cover.as_deref(),
                    duration: Some(Duration::from_secs_f64(s.duration.max(0.0))),
                };
                if let Err(e) = self.controls.set_metadata(meta) {
                    log::debug!("media keys metadata: {e}");
                }
            }
            self.last_path = path;
        }
        if self.last_status != Some(s.status) {
            let progress = Some(MediaPosition(Duration::from_secs_f64(s.position.max(0.0))));
            let pb = match s.status {
                Status::Playing => MediaPlayback::Playing { progress },
                Status::Paused => MediaPlayback::Paused { progress },
                Status::Stopped => MediaPlayback::Stopped,
            };
            let _ = self.controls.set_playback(pb);
            self.last_status = Some(s.status);
        }
    }
}

fn signed(dir: SeekDirection, d: Duration) -> f64 {
    match dir {
        SeekDirection::Forward => d.as_secs_f64(),
        SeekDirection::Backward => -d.as_secs_f64(),
    }
}
