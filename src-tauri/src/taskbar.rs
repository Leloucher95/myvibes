//! Previous / play-pause / next under the taskbar preview of the main window (`ITaskbarList3`).
//! A click goes straight to the audio engine, never through the WebView, and the middle button
//! shows what the engine is really doing. Everything COM runs on the window's own thread.

use crate::audio::{Cmd, Engine};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Shell::{
    DefSubclassProc, ITaskbarList3, RemoveWindowSubclass, SetWindowSubclass, TBPF_NOPROGRESS, TBPF_NORMAL, THB_FLAGS, THB_ICON,
    THB_TOOLTIP, THBF_ENABLED, THBN_CLICKED, THUMBBUTTON, TaskbarList,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, DestroyIcon, GetSystemMetrics, HICON, LR_DEFAULTCOLOR, PostMessageW, RegisterWindowMessageW,
    SM_CXSMICON, WM_APP, WM_COMMAND, WM_NCDESTROY, WM_SETTINGCHANGE,
};
use windows::core::{PCWSTR, w};

const SUBCLASS_ID: usize = 0x4D56;
/// Posted to the window when the engine starts or stops playing.
const WM_PLAYING: u32 = WM_APP + 0x56;
/// Posted once at installation: see `install`.
const WM_ADD: u32 = WM_APP + 0x57;
/// Posted when the Studio's recording progress changes.
const WM_PROGRESS: u32 = WM_APP + 0x58;
/// Studio recording progress in thousandths; `NO_PROGRESS` when nothing records.
static PROGRESS: AtomicU32 = AtomicU32::new(NO_PROGRESS);
const NO_PROGRESS: u32 = u32::MAX;
const ID_PREV: u32 = 1;
const ID_TOGGLE: u32 = 2;
const ID_NEXT: u32 = 3;

/// The main window (0 until the buttons are installed), and what the engine last reported.
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static PLAYING: AtomicBool = AtomicBool::new(false);

struct Bar {
    engine: Engine,
    /// "TaskbarButtonCreated": sent when the taskbar button exists, and again after Explorer restarts.
    created: u32,
    list: Option<ITaskbarList3>,
    /// Previous, play, pause, next.
    icons: Option<[HICON; 4]>,
    /// The Windows mode the glyphs were drawn for.
    light: bool,
}

thread_local! {
    static BAR: RefCell<Option<Bar>> = const { RefCell::new(None) };
}

/// Call once, on the thread that owns the window. The buttons are added when Windows says the
/// taskbar button exists ("TaskbarButtonCreated"). For the first one that message has already gone
/// by: Windows sends it while the window and its WebView are being created, before the application
/// can listen. So one attempt is also queued for when the message loop runs.
pub fn install(hwnd: isize, engine: Engine) {
    let created = unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) };
    BAR.with(|b| *b.borrow_mut() = Some(Bar { engine, created, list: None, icons: None, light: false }));
    if unsafe { SetWindowSubclass(HWND(hwnd as _), Some(wndproc), SUBCLASS_ID, 0) }.as_bool() {
        WINDOW.store(hwnd, Ordering::Relaxed);
        let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_ADD, WPARAM(0), LPARAM(0)) };
    } else {
        log::warn!("taskbar buttons unavailable: the window could not be subclassed");
    }
}

/// From any thread: the play/pause button follows the engine.
pub fn set_playing(playing: bool) {
    let hwnd = WINDOW.load(Ordering::Relaxed);
    if PLAYING.swap(playing, Ordering::Relaxed) != playing && hwnd != 0 {
        let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_PLAYING, WPARAM(0), LPARAM(0)) };
    }
}

/// From any thread: the Studio's progress on the taskbar button, outside the recorded window.
pub fn set_progress(done: Option<f64>) {
    let v = done.map_or(NO_PROGRESS, |d| (d.clamp(0.0, 1.0) * 1000.0) as u32);
    let hwnd = WINDOW.load(Ordering::Relaxed);
    if PROGRESS.swap(v, Ordering::Relaxed) != v && hwnd != 0 {
        let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_PROGRESS, WPARAM(0), LPARAM(0)) };
    }
}

impl Bar {
    fn progress(&self, hwnd: HWND) {
        let Some(list) = &self.list else { return };
        let v = PROGRESS.load(Ordering::Relaxed);
        let _ = unsafe {
            if v == NO_PROGRESS {
                list.SetProgressState(hwnd, TBPF_NOPROGRESS)
            } else {
                list.SetProgressState(hwnd, TBPF_NORMAL).and_then(|_| list.SetProgressValue(hwnd, v as u64, 1000))
            }
        };
    }

    fn buttons(&self, playing: bool) -> [THUMBBUTTON; 3] {
        let icons = self.icons.unwrap_or_default();
        let button = |id: u32, icon: HICON, tip: &str| {
            let mut b = THUMBBUTTON {
                dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
                iId: id,
                hIcon: icon,
                dwFlags: THBF_ENABLED,
                ..Default::default()
            };
            for (dst, src) in b.szTip.iter_mut().zip(tip.encode_utf16()) {
                *dst = src;
            }
            b
        };
        [
            button(ID_PREV, icons[0], "Précédent"),
            if playing { button(ID_TOGGLE, icons[2], "Pause") } else { button(ID_TOGGLE, icons[1], "Lecture") },
            button(ID_NEXT, icons[3], "Suivant"),
        ]
    }

    /// The taskbar button was (re)created: it has no toolbar yet.
    fn add(&mut self, hwnd: HWND) {
        let list: ITaskbarList3 = match unsafe { CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER) } {
            Ok(l) => l,
            Err(e) => return log::warn!("taskbar buttons unavailable: {e}"),
        };
        if let Err(e) = unsafe { list.HrInit() } {
            return log::warn!("taskbar buttons unavailable: {e}");
        }
        if self.icons.is_none() {
            self.light = light_taskbar();
            self.icons = Some(make_icons(self.light));
        }
        let playing = PLAYING.load(Ordering::Relaxed);
        // Adding twice to the same taskbar button is refused: then the buttons only need refreshing.
        match unsafe { list.ThumbBarAddButtons(hwnd, &self.buttons(playing)) } {
            Ok(()) => log::info!("taskbar buttons added"),
            Err(_) => {
                if let Err(e) = unsafe { list.ThumbBarUpdateButtons(hwnd, &self.buttons(playing)) } {
                    log::warn!("taskbar buttons refused: {e}");
                }
            }
        }
        self.list = Some(list);
        if PLAYING.load(Ordering::Relaxed) != playing {
            self.refresh(hwnd);
        }
    }

    fn refresh(&self, hwnd: HWND) {
        let Some(list) = &self.list else { return };
        // The call can let other messages in; a state change that arrives meanwhile is drawn too.
        loop {
            let playing = PLAYING.load(Ordering::Relaxed);
            let _ = unsafe { list.ThumbBarUpdateButtons(hwnd, &self.buttons(playing)) };
            if PLAYING.load(Ordering::Relaxed) == playing {
                break;
            }
        }
    }

    /// Windows switched between its light and dark modes: the glyphs change colour.
    fn retheme(&mut self, hwnd: HWND) {
        let light = light_taskbar();
        if self.list.is_none() || light == self.light {
            return;
        }
        self.light = light;
        let old = self.icons.replace(make_icons(light));
        self.refresh(hwnd);
        destroy(old);
    }
}

fn destroy(icons: Option<[HICON; 4]>) {
    for icon in icons.into_iter().flatten().filter(|i| !i.is_invalid()) {
        let _ = unsafe { DestroyIcon(icon) };
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    let handled = BAR.with(|b| {
        // A COM call below can re-enter this procedure: such a message is left to the window.
        let Ok(mut b) = b.try_borrow_mut() else { return false };
        let Some(bar) = b.as_mut() else { return false };
        match msg {
            WM_PLAYING => bar.refresh(hwnd),
            WM_PROGRESS => bar.progress(hwnd),
            WM_ADD => bar.add(hwnd),
            WM_COMMAND if (wparam.0 >> 16) as u32 & 0xffff == THBN_CLICKED => match (wparam.0 & 0xffff) as u32 {
                ID_PREV => bar.engine.send(Cmd::Prev),
                ID_TOGGLE => bar.engine.send(Cmd::Toggle),
                ID_NEXT => bar.engine.send(Cmd::Next),
                _ => return false,
            },
            m if m == bar.created => {
                bar.add(hwnd);
                return false;
            }
            // Sent for every kind of setting: only the colour mode matters here.
            WM_SETTINGCHANGE
                if lparam.0 != 0
                    && unsafe { PCWSTR(lparam.0 as *const u16).to_string() }.is_ok_and(|s| s == "ImmersiveColorSet") =>
            {
                bar.retheme(hwnd);
                return false;
            }
            WM_NCDESTROY => {
                WINDOW.store(0, Ordering::Relaxed);
                destroy(bar.icons.take());
                *b = None;
                let _ = unsafe { RemoveWindowSubclass(hwnd, Some(wndproc), SUBCLASS_ID) };
                return false;
            }
            _ => return false,
        }
        true
    });
    if handled { LRESULT(0) } else { unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) } }
}

/// The taskbar follows the "Windows mode" colour, not the apps one.
fn light_taskbar() -> bool {
    let (mut value, mut size) = (0u32, 4u32);
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    read.is_ok() && value == 1
}

fn make_icons(light: bool) -> [HICON; 4] {
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let rgb = if light { [0x1f; 3] } else { [0xff; 3] };
    [Glyph::Prev, Glyph::Play, Glyph::Pause, Glyph::Next].map(|g| {
        unsafe { CreateIconFromResourceEx(&icon_resource(g, size as usize, rgb), true, 0x0003_0000, size, size, LR_DEFAULTCOLOR) }
            .unwrap_or_else(|e| {
                log::warn!("taskbar icon {g:?} not created: {e}");
                HICON::default()
            })
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Glyph {
    Prev,
    Play,
    Pause,
    Next,
}

/// Whether the point (0..1, 0..1) is ink. Shapes keep an 18 % margin and are centred vertically.
fn inside(glyph: Glyph, x: f32, y: f32) -> bool {
    const HALF: f32 = 0.32;
    let dy = (y - 0.5).abs();
    let triangle = |base: f32, tip: f32| x >= base && x <= tip && dy <= HALF * (tip - x) / (tip - base);
    let bar = |from: f32, to: f32| x >= from && x <= to && dy <= HALF;
    match glyph {
        Glyph::Play => triangle(0.26, 0.82),
        Glyph::Pause => bar(0.24, 0.42) || bar(0.58, 0.76),
        Glyph::Next => triangle(0.18, 0.68) || bar(0.72, 0.82),
        Glyph::Prev => inside(Glyph::Next, 1.0 - x, y),
    }
}

/// Opacity of each pixel of a `size`×`size` glyph, row by row from the top (4×4 samples per pixel).
fn coverage(glyph: Glyph, size: usize) -> Vec<u8> {
    const SUB: usize = 4;
    let at = |pixel: usize, sub: usize| (pixel * SUB + sub) as f32 / (size * SUB) as f32 + 0.5 / (size * SUB) as f32;
    let mut out = Vec::with_capacity(size * size);
    for py in 0..size {
        for px in 0..size {
            let hits = (0..SUB * SUB).filter(|i| inside(glyph, at(px, i % SUB), at(py, i / SUB))).count();
            out.push((hits * 255 / (SUB * SUB)) as u8);
        }
    }
    out
}

/// The glyph as the image of an icon file (what `CreateIconFromResourceEx` reads): header, 32-bit
/// colour rows from the bottom up with their alpha, then an empty 1-bit mask.
fn icon_resource(glyph: Glyph, size: usize, rgb: [u8; 3]) -> Vec<u8> {
    let mask_row = size.div_ceil(32) * 4;
    let mut out = Vec::with_capacity(40 + size * size * 4 + mask_row * size);
    out.extend(40u32.to_le_bytes());
    out.extend((size as i32).to_le_bytes());
    out.extend((size as i32 * 2).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend([0u8; 24]);
    for row in coverage(glyph, size).chunks(size).rev() {
        for &alpha in row {
            out.extend([rgb[2], rgb[1], rgb[0], alpha]);
        }
    }
    out.resize(out.len() + mask_row * size, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Glyph; 4] = [Glyph::Prev, Glyph::Play, Glyph::Pause, Glyph::Next];

    #[test]
    fn glyphs_are_drawn_inside_the_square() {
        for size in [16, 20, 24, 32] {
            for g in ALL {
                let c = coverage(g, size);
                assert_eq!(c.len(), size * size, "{g:?} {size}");
                assert!(c.contains(&255), "{g:?} {size} has a solid part");
                // A clear margin all around: nothing touches the edge of the button.
                for i in 0..size {
                    assert_eq!([c[i], c[(size - 1) * size + i], c[i * size], c[i * size + size - 1]], [0; 4], "{g:?} {size}");
                }
            }
        }
    }

    #[test]
    fn play_is_a_triangle_and_pause_two_bars() {
        let (size, mid) = (32, 16);
        let play = coverage(Glyph::Play, size);
        assert_eq!(play[mid * size + mid], 255);
        assert_eq!(play[6 * size + 24], 0, "empty above the tip");
        let pause = coverage(Glyph::Pause, size);
        assert_eq!(pause[mid * size + mid], 0, "a gap between the bars");
        assert_eq!([pause[mid * size + 10], pause[mid * size + 21]], [255, 255]);
    }

    #[test]
    fn previous_mirrors_next() {
        for size in [16, 24, 32] {
            let (prev, next) = (coverage(Glyph::Prev, size), coverage(Glyph::Next, size));
            for y in 0..size {
                for x in 0..size {
                    assert_eq!(prev[y * size + x], next[y * size + size - 1 - x], "{size} {x},{y}");
                }
            }
        }
    }

    #[test]
    fn icon_resource_is_a_32_bit_icon_image() {
        let size = 20;
        let r = icon_resource(Glyph::Play, size, [0x12, 0x34, 0x56]);
        // BITMAPINFOHEADER, colour rows, then the 1-bit mask padded to 32 bits per row.
        assert_eq!(r.len(), 40 + size * size * 4 + 4 * size);
        assert_eq!(&r[0..12], &[40, 0, 0, 0, 20, 0, 0, 0, 40, 0, 0, 0], "header size, width, doubled height");
        assert_eq!(&r[12..16], &[1, 0, 32, 0], "one plane, 32 bits");
        // Rows are stored bottom-up, pixels as blue, green, red, alpha.
        let cov = coverage(Glyph::Play, size);
        let px = |x: usize, y: usize| &r[40 + ((size - 1 - y) * size + x) * 4..][..4];
        assert_eq!(px(10, 10), &[0x56, 0x34, 0x12, cov[10 * size + 10]]);
        assert_eq!(px(0, 0)[3], 0);
        assert!(r[40 + size * size * 4..].iter().all(|&b| b == 0), "mask empty: alpha decides");
    }
}
