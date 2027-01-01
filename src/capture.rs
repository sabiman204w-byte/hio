//! Luma Capture. An explicit one-shot capture with a private, in-memory editor.
mod editor;
mod platform;
mod view;

use crate::{
    gfx::{smooth, Gfx, C, R},
    pacing::Clock,
};
use editor::*;
use platform::Desktop;
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{
            Com::*,
            LibraryLoader::GetModuleHandleW,
            Threading::{CreateMutexW, INFINITE},
        },
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const CLASS: PCWSTR = w!("Luma.Capture");
enum Event {
    Mouse(u32, i32, i32),
    Key(u16, bool, bool),
    Cancel,
    Quit,
    Paint,
    Blur,
}
thread_local! {
    static EVENTS: RefCell<Vec<Event>>=const{RefCell::new(Vec::new())};
    static POINTER: Cell<PCWSTR>=const{Cell::new(IDC_CROSS)};
    static DIALOG: Cell<bool>=const{Cell::new(false)};
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let event = match msg {
        WM_CLOSE | WM_DISPLAYCHANGE | WM_ENDSESSION => Event::Quit,
        WM_ACTIVATEAPP if w.0 == 0 && !DIALOG.get() => Event::Blur,
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let _ = ValidateRect(Some(h), None);
            Event::Paint
        }
        WM_SETCURSOR => {
            if let Ok(c) = LoadCursorW(None, POINTER.get()) {
                SetCursor(Some(c));
            }
            return LRESULT(1);
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP => {
            if msg == WM_LBUTTONDOWN {
                SetCapture(h);
            }
            Event::Mouse(msg, l.0 as i16 as i32, (l.0 >> 16) as i16 as i32)
        }
        WM_KEYDOWN if l.0 & (1 << 30) == 0 || (37..=40).contains(&w.0) => Event::Key(
            w.0 as u16,
            GetKeyState(VK_CONTROL.0 as i32) < 0,
            GetKeyState(VK_SHIFT.0 as i32) < 0,
        ),
        WM_CAPTURECHANGED | WM_CANCELMODE => Event::Cancel,
        _ => return DefWindowProcW(h, msg, w, l),
    };
    EVENTS.with_borrow_mut(|q| q.push(event));
    if msg == WM_LBUTTONUP {
        let _ = ReleaseCapture();
    }
    LRESULT(0)
}

fn shortcut(key: u16, ctrl: bool, shift: bool) -> Action {
    match (ctrl, key) {
        (_, 27) => Action::Quit,
        (true, 90) if !shift => Action::Undo,
        (true, 89 | 90) => Action::Redo,
        (true, 67) | (_, 13) => Action::Copy,
        (true, 83) if shift => Action::SaveAs,
        (true, 83) => Action::Save,
        (false, 49) => Action::Mode(Mode::Area),
        (false, 50) => Action::Mode(Mode::Window),
        (false, 51) => Action::Mode(Mode::Display),
        (false, 86) => Action::Tool(Tool::Move),
        (false, 80) => Action::Tool(Tool::Pen),
        (false, 65) => Action::Tool(Tool::Arrow),
        (false, 82) => Action::Tool(Tool::Box),
        (false, 66) => Action::Tool(Tool::Redact),
        (false, 70) => Action::Color,
        (false, 46) => Action::Reset,
        _ => Action::Nothing,
    }
}
fn pointer(e: &Editor) -> PCWSTR {
    if let Some(a) = e.over() {
        return if a == Action::Nothing {
            IDC_ARROW
        } else {
            IDC_HAND
        };
    }
    match e.edges() {
        (0, 0)
            if e.tool == Tool::Move && e.chosen.is_some_and(|r| r.has(e.cursor.0, e.cursor.1)) =>
        {
            IDC_SIZEALL
        }
        (0, 0) => IDC_CROSS,
        (_, 0) => IDC_SIZEWE,
        (0, _) => IDC_SIZENS,
        (a, b) if a == b => IDC_SIZENWSE,
        _ => IDC_SIZENESW,
    }
}
fn output(
    h: HWND,
    g: &Gfx,
    src: &crate::gfx::Bmp,
    e: &Editor,
    a: Action,
) -> Result<Option<&'static str>> {
    let Some(r) = e.selection() else {
        return Ok(None);
    };
    let crop = e.crop(r);
    let bytes = view::export(g, src, e, crop)?;
    if a == Action::Copy {
        platform::copy(h, crop, &bytes)?;
        return Ok(Some("In die Zwischenablage kopiert"));
    }
    let choose = a == Action::SaveAs;
    DIALOG.set(true);
    let saved = platform::save(g, h, crop, &bytes, choose);
    DIALOG.set(false);
    Ok(saved?.map(|_| {
        if choose {
            "PNG gespeichert"
        } else {
            "Gespeichert in Bilder  ·  Luma"
        }
    }))
}
fn render(
    g: &Gfx,
    src: &crate::gfx::Bmp,
    e: &mut Editor,
    notice: Option<&str>,
    intro: f32,
) -> Result<()> {
    g.begin()?;
    view::draw(g, src, e, notice, intro);
    g.end(&[])
}
fn show(h: HWND, d: Desktop) -> Result<()> {
    unsafe {
        SetWindowPos(h, Some(HWND_TOPMOST), d.x, d.y, d.w, d.h, SWP_SHOWWINDOW)?;
        let _ = SetForegroundWindow(h);
    }
    Ok(())
}
fn session(h: HWND, g: &Gfx, d: Desktop) -> Result<()> {
    let mut e = d.editor();
    let mut src = g.bitmap(d.w as u32, d.h as u32, &d.freeze()?)?;
    let mut clock = Clock::new();
    let mut motion = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut motion as *mut _ as _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    let start_level = if !motion.as_bool() || std::env::args().any(|a| a == "--still") {
        1f32
    } else {
        0f32
    };
    let mut intro = start_level;
    e.ui.still = start_level == 1.;
    render(g, &src, &mut e, None, intro)?;
    show(h, d)?;
    let mut dirty = true;
    let mut expiry = None;
    let mut notice = None;
    let mut timer = None;
    let mut finishing = false;
    loop {
        let mut msg = MSG::default();
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let batch = EVENTS.with_borrow_mut(std::mem::take);
        for event in batch {
            if matches!(event, Event::Quit | Event::Key(27, ..))
                || (matches!(event, Event::Blur) && timer.is_none())
            {
                return Ok(());
            }
            if timer.is_some() || finishing {
                continue;
            }
            dirty = true;
            let a = match event {
                Event::Mouse(msg, x, y) => {
                    e.motion((x as f32 / d.dpi, y as f32 / d.dpi));
                    match msg {
                        WM_LBUTTONDOWN => {
                            e.down();
                            None
                        }
                        WM_LBUTTONUP => e.up(),
                        WM_RBUTTONUP => Some(if e.chosen.is_some() {
                            Action::Reset
                        } else {
                            Action::Quit
                        }),
                        _ => None,
                    }
                }
                Event::Key(9, ..) if !e.dragging() => {
                    e.minimal = !e.minimal;
                    e.palette = false;
                    None
                }
                Event::Key(k @ 37..=40, false, shift) if !e.dragging() => {
                    let (x, y) = [(-1, 0), (0, -1), (1, 0), (0, 1)][k as usize - 37];
                    e.nudge(x, y, shift);
                    None
                }
                Event::Key(65, true, _) if !e.dragging() => {
                    e.mode = Mode::Area;
                    e.chosen = Some(e.screen);
                    None
                }
                Event::Key(key, c, s) if !e.dragging() => Some(shortcut(key, c, s)),
                Event::Cancel => {
                    e.cancel_drag();
                    None
                }
                _ => None,
            };
            let Some(a) = a else { continue };
            if matches!(
                a,
                Action::Save | Action::SaveAs | Action::Copy | Action::Timer
            ) {
                e.palette = false;
            }
            match a {
                Action::Quit => return Ok(()),
                Action::Timer => {
                    timer = Some(Instant::now() + Duration::from_secs(3));
                    unsafe {
                        let _ = ShowWindow(h, SW_HIDE);
                    }
                }
                Action::Copy | Action::Save | Action::SaveAs => {
                    match output(h, g, &src, &e, a) {
                        Ok(Some(text)) => {
                            notice = Some(text);
                            finishing = true;
                        }
                        Ok(None) if e.selection().is_none() => {
                            notice = Some("Zuerst einen Bereich auswählen")
                        }
                        Ok(None) => continue,
                        Err(_) => {
                            notice = Some(if a == Action::Copy {
                                "Kopieren fehlgeschlagen · Erneut versuchen"
                            } else {
                                "Speichern fehlgeschlagen · Anderen Ordner wählen"
                            })
                        }
                    }
                    expiry = Some(
                        Instant::now() + Duration::from_millis(if finishing { 590 } else { 2100 }),
                    )
                }
                _ => e.edit(a),
            }
        }
        if let Some(deadline) = timer {
            if unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) } < 0 {
                return Ok(());
            }
            if Instant::now() < deadline {
                unsafe {
                    MsgWaitForMultipleObjectsEx(None, 34, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                }
                continue;
            }
            let now = Desktop::geometry()?;
            if (now.x, now.y, now.w, now.h) != (d.x, d.y, d.w, d.h) {
                return Ok(());
            }
            unsafe {
                let _ = DwmFlush();
            }
            let mode = e.mode;
            e = d.editor();
            e.mode = mode;
            e.ui.still = start_level == 1.;
            g.reset_optics();
            src = g.bitmap(d.w as u32, d.h as u32, &d.freeze()?)?;
            intro = start_level;
            notice = None;
            expiry = None;
            render(g, &src, &mut e, None, intro)?;
            show(h, d)?;
            timer = None;
            dirty = true;
        }
        if expiry.is_some_and(|t| Instant::now() >= t) {
            if finishing {
                return Ok(());
            }
            expiry = None;
            notice = None;
            dirty = true
        }
        if dirty || intro < 1. || e.ui.active {
            if !clock.due() {
                clock.wait();
                continue;
            }
            e.ui.dt = clock.step();
            intro = (intro + e.ui.dt / 0.235).min(1.);
            render(g, &src, &mut e, notice, smooth(intro))?;
            POINTER.set(pointer(&e));
            unsafe {
                if let Ok(c) = LoadCursorW(None, POINTER.get()) {
                    SetCursor(Some(c));
                }
            }
            dirty = false;
        } else {
            let ms = expiry
                .map(|t| t.saturating_duration_since(Instant::now()).as_millis() as u32 + 1)
                .unwrap_or(INFINITE);
            unsafe {
                MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
    }
}

fn run(preview: bool) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        if preview {
            return demo();
        }
        let _singleton = CreateMutexW(None, false, w!("Local\\Luma.Capture.Singleton.1"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(h) = FindWindowW(CLASS, None) {
                let _ = SetForegroundWindow(h);
            }
            return Ok(());
        }
        if std::env::args().any(|a| a == "--from-luma") {
            std::thread::sleep(Duration::from_millis(210));
            let _ = DwmFlush();
        }
        let d = Desktop::geometry()?;
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(Error::from_thread());
        }
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
            CLASS,
            w!("Luma Capture"),
            WS_POPUP,
            d.x,
            d.y,
            d.w,
            d.h,
            None,
            None,
            Some(instance),
            None,
        )?;
        let mut g = Gfx::new(Some(h), d.w as u32, d.h as u32, d.dpi)?;
        let result = session(h, &g, d);
        g.release();
        let _ = DestroyWindow(h);
        result
    }
}
pub fn start() {
    let preview = std::env::args().any(|a| a == "--capture-preview");
    if let Err(error) = run(preview) {
        if preview {
            let _ = std::fs::write("luma-capture-test.log", format!("{error}"));
        } else {
            unsafe {
                MessageBoxW(
                    None,
                    &HSTRING::from(format!("Aufnahme fehlgeschlagen.\n{error}")),
                    w!("Luma Capture"),
                    MB_OK | MB_ICONERROR,
                );
            }
        }
        std::process::exit(1)
    }
}
fn demo() -> Result<()> {
    std::fs::create_dir_all("preview").map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    let g = Gfx::new(None, 1440, 900, 1.)?;
    let src = g.wallpaper()?.0;
    let s = R::new(0., 0., g.w, g.h);
    let mut e = Editor::new(s, s, 1.);
    if std::env::args().any(|a| a == "--motion") {
        return demo_motion(&g, &src, &mut e);
    }
    let r = R::new(308., 168., 824., 564.);
    e.chosen = Some(r);
    e.tool = Tool::Arrow;
    e.color = 1;
    e.cursor = (905., 608.);
    e.marks.push(Mark {
        tool: e.tool,
        color: COLORS[e.color],
        points: vec![(628., 317.), (463., 483.)],
    });
    render(&g, &src, &mut e, None, 1.)?;
    g.save_png("preview/Capture-1440.png")?;
    e.edit(Action::Palette);
    render(&g, &src, &mut e, None, 1.)?;
    g.save_png("preview/Capture-Farben.png")?;
    let c = e.crop(r);
    let data = view::export(&g, &src, &e, c)?;
    g.write_png(
        std::path::Path::new("preview/Capture-Auswahl.png"),
        c.w,
        c.h,
        &data,
    )
}
/// Feed the same hit test and animation path as the real editor, using only
/// the bundled wallpaper. No clipboard operations or desktop calls.
fn demo_motion(g: &Gfx, src: &crate::gfx::Bmp, e: &mut Editor) -> Result<()> {
    std::fs::create_dir_all("target/capture-motion")
        .map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    let route = [
        (0, (670., 300.)),
        (28, (784., 63.)),
        (49, (595., 63.)),
        (69, (308., 168.)),
        (79, (308., 168.)),
        (122, (1132., 732.)),
        (133, (1132., 732.)),
        (161, (483., 836.)),
        (173, (483., 836.)),
        (191, (627., 836.)),
        (203, (627., 836.)),
        (221, (587., 760.)),
        (231, (587., 760.)),
        (257, (628., 317.)),
        (264, (628., 317.)),
        (291, (463., 483.)),
        (302, (463., 483.)),
        (336, (1012., 837.)),
        (360, (1012., 837.)),
    ];
    e.ui.dt = 1. / 60.;
    e.windows.push(R::new(230., 153., 894., 616.));
    for frame in 0..360 {
        let seg = route.windows(2).find(|s| s[1].0 >= frame).unwrap();
        let [(t, (x, y)), (u, (a, b))] = [seg[0], seg[1]];
        let k = smooth((frame - t) as f32 / (u - t) as f32);
        e.motion((x + (a - x) * k, y + (b - y) * k));
        match frame {
            28 | 49 | 79 | 163 | 194 | 222 | 264 => e.down(),
            32 | 53 | 122 | 167 | 198 | 226 | 291 => {
                if let Some(action) = e.up() {
                    e.edit(action)
                }
            }
            _ => {}
        }
        let (x, y) = e.cursor;
        g.begin()?;
        view::draw(g, src, e, None, smooth(frame as f32 / 14.));
        if !e.dragging() {
            g.circle(x, y, 7., C::WHITE.a(0.23));
            g.circle(x, y, 3.8, C::WHITE);
            g.stroke(R::mid(x, y, 9., 9.), 4.5, C(0., 0.04, 0.07, 0.7), 1.);
        }
        g.end(&[])?;
        g.save_png(&format!("target/capture-motion/{frame:03}.png"))?;
    }
    if e.marks.len() != 1 || e.marks[0].tool != Tool::Arrow || e.color != 1 {
        return Err(Error::new(E_FAIL, "Vorschau der Werkzeugwechsel"));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fast_tool_changes_and_palette_at_200_percent() -> Result<()> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
        let g = Gfx::new(None, 1400, 842, 2.)?;
        let src = g.bitmap(1400, 842, &[215, 232, 247, 255].repeat(1400 * 842))?;
        let s = R::new(0., 0., g.w, g.h);
        let mut e = Editor::new(s, s, 2.);
        e.ui.dt = 0.01;
        e.chosen = Some(s);
        for i in 0..96 {
            if i < 20 {
                e.tool = [Tool::Move, Tool::Redact, Tool::Box, Tool::Arrow][i % 4]
            }
            if i == 22 {
                e.edit(Action::Palette)
            }
            render(&g, &src, &mut e, None, 1.)?;
        }
        assert!(!e.ui.active);
        for &(r, action) in &e.buttons {
            assert!(r.x >= 0. && r.right() <= g.w && r.y >= 0. && r.bottom() <= g.h);
            if action != Action::Nothing {
                e.cursor = (r.cx(), r.cy());
                assert_eq!(e.over(), Some(action))
            }
        }
        e.down();
        let action = e.up().unwrap();
        e.edit(action);
        assert!(matches!(action, Action::Swatch(4)) && !e.palette);
        e.ui.still = true;
        e.cursor = (270., 180.);
        render(&g, &src, &mut e, None, 1.)?;
        assert!(!e.ui.active);
        Ok(())
    }
    #[test]
    fn native_editor_and_toolbar_on_hidden_window() -> Result<()> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: instance,
                lpszClassName: CLASS,
                ..Default::default()
            };
            assert_ne!(RegisterClassW(&wc), 0);
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
                CLASS,
                w!("Capture Test"),
                WS_POPUP,
                0,
                0,
                1600,
                1000,
                None,
                None,
                Some(instance),
                None,
            )?;
            let mut g = Gfx::new(Some(h), 1600, 1000, 2.)?;
            let src = g.bitmap(1600, 1000, &[44, 34, 11, 255].repeat(1600 * 1000))?;
            let s = R::new(0., 0., 800., 500.);
            let mut e = Editor::new(s, s, 2.);
            render(&g, &src, &mut e, None, 1.)?;
            e.motion((48., 100.));
            e.down();
            e.motion((748., 395.));
            render(&g, &src, &mut e, None, 1.)?;
            assert!(e.buttons.is_empty());
            e.up();
            render(&g, &src, &mut e, None, 1.)?;
            for a in [
                Action::Tool(Tool::Pen),
                Action::Tool(Tool::Redact),
                Action::Copy,
                Action::Save,
                Action::SaveAs,
                Action::Timer,
                Action::Quit,
            ] {
                let b = e.buttons.iter().find(|(_, id)| *id == a).unwrap().0;
                e.motion((b.cx(), b.cy()));
                e.down();
                assert_eq!(e.up(), Some(a));
            }
            assert_eq!(shortcut(83, true, true), Action::SaveAs);
            assert_eq!(shortcut(13, false, false), Action::Copy);
            assert!(!IsWindowVisible(h).as_bool());
            let c = e.crop(e.chosen.unwrap());
            let out = view::export(&g, &src, &e, c)?;
            assert_eq!(out.len(), 1400 * 590 * 4);
            assert!(out
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| *p == [44, 34, 11, 255]));
            g.release();
            DestroyWindow(h)?;
            UnregisterClassW(CLASS, Some(instance))?;
        }
        Ok(())
    }
    #[test]
    fn cropped_pixels_and_opaque_redaction() -> Result<()> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
        let g = Gfx::new(None, 64, 48, 2.)?;
        let mut data = Vec::new();
        for y in 0..48 {
            for x in 0..64 {
                data.extend_from_slice(&[x, y, 210, 255])
            }
        }
        let src = g.bitmap(64, 48, &data)?;
        let s = R::new(0., 0., 32., 24.);
        let mut e = Editor::new(s, s, 2.);
        let c = e.crop(R::new(4.5, 2., 18., 16.));
        let out = view::export(&g, &src, &e, c)?;
        assert_eq!(out.len(), 36 * 32 * 4);
        for (i, p) in out.as_chunks::<4>().0.iter().enumerate() {
            assert_eq!(*p, [9 + (i % 36) as u8, 4 + (i / 36) as u8, 210, 255]);
        }
        e.marks.push(Mark {
            tool: Tool::Redact,
            color: COLORS[2],
            points: vec![(8., 5.), (13., 12.)],
        });
        let out = view::export(&g, &src, &e, c)?;
        for y in 6..20 {
            for x in 7..17 {
                let i = (36 * y + x) * 4;
                assert_eq!(&out[i..i + 4], [0, 0, 0, 255]);
            }
        }
        assert_eq!(&out[..4], [9, 4, 210, 255]);
        Ok(())
    }
}
