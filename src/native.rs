//! Nachrichten, Hotkeys und Fenstergeometrie. Der Taskleistenwechsel liegt in taskbar.rs.
use crate::{
    apps,
    gfx::R,
    state::{Model, Page},
};
use std::cell::{Cell, RefCell};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Registry::*},
        UI::{
            Accessibility::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*,
            WindowsAndMessaging::*,
        },
    },
};

pub mod capture_keys;

const TRAY: u32 = WM_APP + 44;
pub const WAKE: u32 = WM_APP + 47;
pub const RESTORE: u32 = WM_APP + 48;
pub const DESKTOP: PCWSTR = w!("Luma.Desktop.Surface");
pub const CLASS: PCWSTR = w!("Luma.Shell");
pub const CAPTURE_KEY: PCWSTR = w!("Luma.Capture.Key");
pub enum Event {
    Paint,
    Display,
    Blur,
    Quit,
    Move(i32, i32),
    Down(i32, i32),
    Up(i32, i32),
    Leave,
    Right(i32, i32),
    Middle(i32, i32, bool),
    Wheel(i32),
    Key(u16, bool),
    Text(u16),
    Hot(usize),
    ToggleHome,
    Screenshot,
    Moving(bool),
    Explorer,
    Foreground,
    Workspace,
    LayerChanged,
}
thread_local! {
    static QUEUE:RefCell<Vec<(bool,Event)>>=const{RefCell::new(Vec::new())};
    static CREATED:Cell<u32>=const{Cell::new(0)};
    static BAR_INPUT:RefCell<Vec<R>>=const{RefCell::new(Vec::new())};
}
/// Das sichtbare Fenster enthält auch die Schatten. Außerhalb der Bedienelemente
/// sollen Mausereignisse weiterhin das darunterliegende Fenster erreichen.
pub fn input(frame: &crate::view::Frame, scale: f32, bar: bool) {
    BAR_INPUT.with_borrow_mut(|rects| {
        rects.clear();
        if bar {
            rects.extend(
                frame
                    .hits
                    .iter()
                    .map(|(r, _)| R::new(r.x * scale, r.y * scale, r.w * scale, r.h * scale)),
            );
        }
    })
}
pub fn events() -> Vec<(bool, Event)> {
    QUEUE.with(|q| q.take())
}
fn post(e: Event) {
    QUEUE.with_borrow_mut(|q| q.push((false, e)))
}
unsafe fn pointer(h: HWND, msg: u32, x: i32, y: i32, w: WPARAM, desktop: bool) {
    let event = match msg {
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                ..Default::default()
            };
            let _ = TrackMouseEvent(&mut t);
            Event::Move(x, y)
        }
        0x02a3 => Event::Leave,
        WM_LBUTTONDOWN => Event::Down(x, y),
        WM_LBUTTONUP => Event::Up(x, y),
        WM_RBUTTONUP => Event::Right(x, y),
        WM_MBUTTONDOWN | WM_MBUTTONUP => Event::Middle(x, y, msg == WM_MBUTTONDOWN),
        WM_MOUSEWHEEL => Event::Wheel(-((w.0 >> 16) as i16 as i32).signum()),
        WM_CAPTURECHANGED => Event::Up(-1, -1),
        _ => return,
    };
    QUEUE.with_borrow_mut(|q| q.push((desktop, event)));
}
// Eigenständiges Desktopfenster. Ein Klick darf es nicht vor die Anwendungen
// holen. Das Schließen der Ebene beendet die Steuerung des Docks nicht.
unsafe extern "system" fn desktop_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let _ = ValidateRect(Some(h), None);
        }
        WM_SYSCOMMAND if w.0 & 0xfff0 == SC_MINIMIZE as usize => {}
        WM_MOUSEMOVE | 0x02a3 | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONDOWN
        | WM_MBUTTONUP | WM_MOUSEWHEEL | WM_CAPTURECHANGED => pointer(
            h,
            msg,
            l.0 as i16 as i32,
            (l.0 >> 16) as i16 as i32,
            w,
            true,
        ),
        // Show Desktop and window manager operations can hide or reorder
        // this surface without changing the foreground application.
        WM_WINDOWPOSCHANGED | WM_SHOWWINDOW | WM_DESTROY => {
            post(Event::LayerChanged);
            return DefWindowProcW(h, msg, w, l);
        }
        // The non-activating background is not a second application exit.
        WM_CLOSE => {}
        _ => return DefWindowProcW(h, msg, w, l),
    }
    LRESULT(0)
}
pub fn desktop_window() -> Result<HWND> {
    unsafe {
        let inst = HINSTANCE(GetModuleHandleW(None)?.0);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(desktop_proc),
            hInstance: inst,
            lpszClassName: DESKTOP,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(Error::from_thread());
        }
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            DESKTOP,
            w!("Luma Hintergrund"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(inst),
            None,
        )?;
        use windows::Win32::Graphics::Dwm::*;
        let on = BOOL(1);
        let _ = DwmSetWindowAttribute(h, DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
        Ok(h)
    }
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (x, y) = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
    match msg {
        WM_MOUSEACTIVATE if BAR_INPUT.with_borrow(|r| !r.is_empty()) => {
            return LRESULT(MA_NOACTIVATE as isize)
        }
        WM_NCHITTEST => {
            let mut r = RECT::default();
            if GetWindowRect(h, &mut r).is_ok()
                && BAR_INPUT.with_borrow(|rs| {
                    !rs.is_empty()
                        && !rs
                            .iter()
                            .any(|q| q.has((x - r.left) as f32, (y - r.top) as f32))
                })
            {
                return LRESULT(HTTRANSPARENT as isize);
            }
            return DefWindowProcW(h, msg, w, l);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let _ = ValidateRect(Some(h), None);
            post(Event::Paint)
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_POWERBROADCAST => {
            post(Event::Display)
        }
        WM_CLOSE | WM_DESTROY => post(Event::Quit),
        WM_SYSCOMMAND if w.0 & 0xFFF0 == SC_MINIMIZE as usize => post(Event::Blur),
        WM_SIZE if w.0 == SIZE_MINIMIZED as usize => {
            post(Event::Blur);
            let _ = ShowWindowAsync(h, SW_SHOWNOACTIVATE);
        }
        WM_SHOWWINDOW if w.0 == 0 => {
            post(Event::LayerChanged);
            return DefWindowProcW(h, msg, w, l);
        }
        WM_ACTIVATEAPP if w.0 == 0 => post(Event::Blur),
        WM_MOUSEMOVE | 0x02a3 | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONDOWN
        | WM_MBUTTONUP | WM_MOUSEWHEEL | WM_CAPTURECHANGED => pointer(h, msg, x, y, w, false),
        WM_CHAR => post(Event::Text(w.0 as u16)),
        WM_KEYDOWN => post(Event::Key(w.0 as u16, GetKeyState(VK_CONTROL.0 as i32) < 0)),
        WM_HOTKEY if w.0 == 0 => post(Event::ToggleHome),
        WM_HOTKEY if w.0 == 6 => post(Event::Hot(4)),
        WM_HOTKEY if matches!(w.0, 5 | 7 | 8) => post(Event::Screenshot),
        WM_HOTKEY => post(Event::Hot(if w.0 == 4 { 5 } else { w.0 })),
        WAKE => post(Event::Hot(0)),
        RESTORE => post(Event::Hot(6)),
        TRAY => match l.0 as u32 {
            WM_LBUTTONUP => post(Event::Hot(0)),
            WM_RBUTTONUP => post(Event::Hot(4)),
            _ => {}
        },
        m if m != 0 && CREATED.with(|c| c.get() == m) => post(Event::Explorer),
        _ => return DefWindowProcW(h, msg, w, l),
    }
    LRESULT(0)
}
// Coalesce shell notifications in the UI loop. No application input is read.
pub struct ForegroundWatch(Vec<HWINEVENTHOOK>);
impl ForegroundWatch {
    pub fn new() -> Self {
        unsafe extern "system" fn changed(
            _: HWINEVENTHOOK,
            kind: u32,
            _: HWND,
            object: i32,
            _: i32,
            _: u32,
            _: u32,
        ) {
            if matches!(kind, EVENT_SYSTEM_MOVESIZESTART | EVENT_SYSTEM_MOVESIZEEND) {
                post(Event::Moving(kind == EVENT_SYSTEM_MOVESIZESTART));
            } else if kind == EVENT_SYSTEM_FOREGROUND {
                post(Event::Foreground);
            } else if object == 0 || kind == EVENT_SYSTEM_DESKTOPSWITCH {
                post(Event::Workspace);
            }
        }
        let hooks = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_DESKTOPSWITCH),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ]
        .into_iter()
        .map(|(from, to)| unsafe {
            SetWinEventHook(
                from,
                to,
                None,
                Some(changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        })
        .filter(|h| !h.is_invalid())
        .collect();
        Self(hooks)
    }
}
impl Drop for ForegroundWatch {
    fn drop(&mut self) {
        for h in self.0.drain(..) {
            unsafe {
                let _ = UnhookWinEvent(h);
            }
        }
    }
}
pub fn create() -> Result<HWND> {
    unsafe {
        let inst = HINSTANCE(GetModuleHandleW(None)?.0);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst,
            lpszClassName: CLASS,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: icon(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(Error::from_thread());
        }
        CREATED.with(|id| id.set(RegisterWindowMessageW(w!("TaskbarCreated"))));
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
            CLASS,
            w!("Luma Desktop"),
            WS_POPUP,
            0,
            0,
            10,
            10,
            None,
            None,
            Some(inst),
            None,
        )
    }
}
// MAKEINTRESOURCEW(1) ist eine Ressourcen-ID und wird nicht dereferenziert.
#[allow(clippy::manual_dangling_ptr)]
unsafe fn icon() -> HICON {
    LoadIconW(
        GetModuleHandleW(None).ok().map(|m| HINSTANCE(m.0)),
        PCWSTR(1usize as *const u16),
    )
    .or_else(|_| LoadIconW(None, IDI_APPLICATION))
    .unwrap_or_default()
}
pub fn tray(h: HWND, add: bool) {
    unsafe {
        let mut d = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: h,
            uID: 22,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: TRAY,
            hIcon: icon(),
            ..Default::default()
        };
        for (c, v) in d
            .szTip
            .iter_mut()
            .zip("Luma  ·  Startseite  /  Rechtsklick für Einstellungen".encode_utf16())
        {
            *c = v
        }
        let _ = Shell_NotifyIconW(if add { NIM_ADD } else { NIM_DELETE }, &d);
    }
}
pub fn register(h: HWND, registered: &mut [bool; 9]) -> capture_keys::CaptureKeys {
    let wa = MOD_WIN | MOD_ALT;
    let keys = [
        (wa, 72),
        (MOD_CONTROL | MOD_ALT, 32),
        (wa, 67),
        (wa, 87),
        (wa, 84),
        (wa, 83),
        (wa, 73),
    ];
    for (i, (mods, key)) in keys.into_iter().enumerate() {
        registered[i] =
            unsafe { RegisterHotKey(Some(h), i as i32, mods | MOD_NOREPEAT, key).is_ok() };
    }
    if registered[5] {
        unsafe {
            let _ = SetPropW(
                h,
                CAPTURE_KEY,
                Some(HANDLE(std::ptr::without_provenance_mut(1))),
            );
        }
    }
    capture_keys::CaptureKeys::install(h, registered)
}
pub fn access(m: &mut Model) {
    unsafe {
        let mut speed = BOOL(1);
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut speed as *mut _ as _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        m.reduce_motion = !speed.as_bool();
        let size = std::mem::size_of::<HIGHCONTRASTW>() as u32;
        let mut contrast = HIGHCONTRASTW {
            cbSize: size,
            ..Default::default()
        };
        let _ = SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            size,
            Some(&mut contrast as *mut _ as _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        m.high_contrast = contrast.dwFlags.contains(HCF_HIGHCONTRASTON);
        let mut trans = 1u32;
        let mut len = 4;
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut trans as *mut _ as _),
            Some(&mut len),
        );
        m.no_backdrop = trans == 0;
    }
}
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f32,
    pub home: bool,
}
pub fn bounds(m: &Model) -> Bounds {
    unsafe {
        let mut r = RECT {
            left: 0,
            top: 0,
            right: GetSystemMetrics(SM_CXSCREEN),
            bottom: GetSystemMetrics(SM_CYSCREEN),
        };
        if !m.home && !m.replace {
            let _ = SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(&mut r as *mut _ as _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
        }
        let (w, h) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
        let scale = (GetDpiForSystem() as f32 / 96.)
            .min(w as f32 / 755.)
            .min(h as f32 / 615.)
            .max(0.1);
        let (pw, ph) = if m.home || m.replace {
            (w, h)
        } else {
            (
                w.min((1160. * scale).ceil() as i32),
                h.min((if m.page == Page::None { 176. } else { 613. } * scale).ceil() as i32),
            )
        };
        Bounds {
            x: r.left + (w - pw) / 2,
            y: r.bottom - ph,
            w: pw,
            h: ph,
            scale,
            home: m.home,
        }
    }
}
pub fn place(h: HWND, b: Bounds) -> Result<()> {
    unsafe {
        if b.home {
            SetWindowRgn(h, None, false);
        }
        SetWindowPos(
            h,
            Some(HWND_TOPMOST),
            b.x,
            b.y,
            b.w,
            b.h,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER,
        )
    }
}
pub fn region(h: HWND, rs: &[(R, f32)], s: f32) {
    unsafe {
        let region = CreateRectRgn(0, 0, 0, 0);
        for (q, k) in rs {
            let d = (2. * k * s) as i32;
            let part = CreateRoundRectRgn(
                (q.x * s) as i32,
                (q.y * s) as i32,
                (q.right() * s).ceil() as i32 + 1,
                (q.bottom() * s).ceil() as i32 + 1,
                d,
                d,
            );
            CombineRgn(Some(region), Some(region), Some(part), RGN_OR);
            let _ = DeleteObject(part.into());
        }
        if SetWindowRgn(h, Some(region), false) == 0 {
            let _ = DeleteObject(region.into());
        }
    }
}
// Leave browser tabs, title bars and game input completely unobstructed.
// Geometry is in physical pixels, just like DWM frame bounds.
fn conflicts(r: RECT, width: i32, scale: f32) -> bool {
    let half = (255. * scale).ceil() as i32;
    r.left < width / 2 + half
        && r.right > width / 2 - half
        && r.top < (166. * scale).ceil() as i32
        && r.bottom > 0
}
fn covers_display(r: RECT, width: i32, height: i32, framed: bool) -> bool {
    !framed && r.left <= 0 && r.top <= 0 && r.right >= width && r.bottom >= height
}
pub(crate) fn frame(h: HWND) -> Option<RECT> {
    use windows::Win32::Graphics::Dwm::*;
    unsafe {
        if h.is_invalid() || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return None;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        if cloaked != 0 {
            return None;
        }
        let mut r = RECT::default();
        DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut _ as _,
            size_of::<RECT>() as u32,
        )
        .or_else(|_| GetWindowRect(h, &mut r))
        .ok()?;
        Some(r)
    }
}
pub fn coverage(h: HWND, m: &Model, scale: f32) -> (bool, bool, i32) {
    unsafe {
        let w = GetSystemMetrics(SM_CXSCREEN);
        let height = GetSystemMetrics(SM_CYSCREEN);
        let f = GetForegroundWindow();
        let f = if f == h { apps::hw(m.foreground) } else { f };
        let front = frame(f).filter(|_| {
            !matches!(
                apps::class(f).as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Luma.Shell" | "Luma.Desktop.Surface"
            )
        });
        let full = front.is_some_and(|r| {
            let style = GetWindowLongPtrW(f, GWL_STYLE) as u32;
            covers_display(
                r,
                w,
                height,
                style & WS_CAPTION.0 == WS_CAPTION.0
                    && style & WS_POPUP.0 == 0
                    && crate::taskbar::work_bottom() >= height,
            )
        });
        let covered = m.replace
            && (front.is_some_and(|r| conflicts(r, w, scale))
                || m.windows.iter().any(|(_, win)| {
                    frame(apps::hw(win.h)).is_some_and(|r| conflicts(r, w, scale))
                }));
        let bottom = if full {
            height
        } else {
            front
                .filter(|r| {
                    r.left <= 0
                        && r.right >= w
                        && r.top <= 0
                        && r.bottom >= height / 2
                        && IsZoomed(f).as_bool()
                })
                .map_or(0, |r| r.bottom.min(height))
        };
        (full, covered, bottom)
    }
}

pub fn windows_build() -> &'static str {
    static BUILD: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    BUILD.get_or_init(|| {
        let read = |key: PCWSTR| {
            let mut buf = [0u16; 64];
            let mut len = size_of_val(&buf) as u32;
            unsafe {
                RegGetValueW(
                    HKEY_LOCAL_MACHINE,
                    w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
                    key,
                    RRF_RT_REG_SZ,
                    None,
                    Some(buf.as_mut_ptr().cast()),
                    Some(&mut len),
                )
                .ok()
                .ok()?;
            }
            Some(String::from_utf16_lossy(
                &buf[..buf.iter().position(|v| *v == 0)?],
            ))
        };
        let build = read(w!("CurrentBuildNumber")).unwrap_or_default();
        let edition = read(w!("DisplayVersion")).unwrap_or_default();
        if build.is_empty() {
            return "–".to_owned();
        }
        let major = if build.parse::<u32>().unwrap_or_default() >= 22000 {
            "11"
        } else {
            "10"
        };
        format!("{major} {edition}   ·   Build {build}")
    })
}

pub fn resolution() -> String {
    unsafe {
        format!(
            "{} × {} px",
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN)
        )
    }
}

#[cfg(test)]
mod coverage_tests {
    use super::*;
    #[test]
    fn titlebar_is_safe_even_at_double_dpi() {
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 1440,
            bottom: 1740,
        };
        assert!(conflicts(r, 2880, 2.));
        assert!(!covers_display(r, 2880, 1800, false));
        r.top = 350;
        assert!(!conflicts(r, 2880, 2.));
        r.top = 0;
        r.right = 2880;
        r.bottom = 1800;
        assert!(covers_display(r, 2880, 1800, false));
        assert!(!covers_display(r, 2880, 1800, true));
    }
}
