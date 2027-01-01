//! Luma Desktop, ein portables Windows-11-Dock mit eigener Startseite.
#![windows_subsystem = "windows"]
mod apps;
mod benchmark;
mod catalog;
mod claude;
mod controller;
mod controls;
mod edges;
use luma_desktop::{gfx, pacing};
mod ground;
mod library;
mod motion;
mod native;
mod paste;
mod preview;
mod services;
mod settings;
mod state;
mod system;
mod taskbar;
mod thumbnail;
mod view;
mod widget_test;
mod windowing;
mod workspace;

use controller::Controller;
use gfx::Gfx;
use native::Bounds;
use state::{Act, Page};
use std::time::{Duration, Instant};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::{Com::*, Threading::CreateMutexW},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

fn main() {
    let mut args = std::env::args().skip(1);
    let first = args.next();
    match first.as_deref() {
        Some("--capture") => return luma_desktop::capture::start(),
        Some("--claude-line") => {
            if claude::status_input().is_none() {
                std::process::exit(1)
            }
            return;
        }
        Some("--link-claude" | "--unlink-claude") => {
            if claude::link(first.as_deref() == Some("--link-claude")).is_none() {
                std::process::exit(1)
            }
            return;
        }
        Some("--check-claude") => {
            let mut monitor = claude::Monitor::default();
            let mut report = services::probe();
            report.host.clear();
            let status = format!("{report:?}\n{:?}", monitor.read(true));
            if std::fs::write("luma-claude.log", status).is_err() {
                std::process::exit(1)
            }
            return;
        }
        _ => {}
    }
    if first.as_deref() == Some("--taskbar-guard") {
        if let Some(id) = args.next() {
            let _ = taskbar::guard(&id);
        }
        return;
    }
    let test = std::env::args()
        .any(|s| s == "--test" || s == "--benchmark" || s == "--preview" || s == "--motion");
    if let Err(e) = run() {
        if !test {
            unsafe {
                MessageBoxW(
                    None,
                    &HSTRING::from(format!("Luma konnte nicht gestartet werden.\n{e}")),
                    w!("Luma"),
                    MB_OK | MB_ICONERROR,
                );
            }
        } else {
            let _ = std::fs::write("luma-test.log", format!("Fehler {e}"));
        }
        std::process::exit(1)
    }
}
fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let args: Vec<_> = std::env::args().collect();
    if args.iter().any(|s| s == "--status") {
        let _ = std::fs::write("luma-status.log", taskbar::report());
        return Ok(());
    }
    if args.iter().any(|s| s == "--restore" || s == "--quit") {
        unsafe {
            if let Ok(h) = FindWindowW(native::CLASS, None) {
                PostMessageW(
                    Some(h),
                    if args.iter().any(|s| s == "--quit") {
                        WM_CLOSE
                    } else {
                        native::RESTORE
                    },
                    WPARAM(0),
                    LPARAM(0),
                )?;
            } else if args.iter().any(|s| s == "--restore") {
                taskbar::restore()
            }
        }
        return Ok(());
    }
    if args.iter().any(|s| s == "--preview" || s == "--motion") {
        return preview::run();
    }
    let test = args.iter().any(|s| s == "--test" || s == "--benchmark");
    let _lock = if !test {
        unsafe {
            let mutex = CreateMutexW(None, false, w!("Local\\Luma.Desktop.Singleton.1"))?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                if let Ok(h) = FindWindowW(native::CLASS, None) {
                    let _ = PostMessageW(Some(h), native::WAKE, WPARAM(0), LPARAM(0));
                }
                let _ = CloseHandle(mutex);
                return Ok(());
            }
            Some(mutex)
        }
    } else {
        None
    };
    let h = native::create()?;
    let result = desktop(h, test, args.iter().any(|s| s == "--dock"));
    if !test {
        native::tray(h, false);
        unsafe {
            let _ = RemovePropW(h, native::CAPTURE_KEY);
        }
    }
    unsafe {
        let _ = DestroyWindow(h);
    }
    result
}
fn process_events(app: &mut Controller, scale: f32) {
    let mut msg = MSG::default();
    unsafe {
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.message == WM_QUIT {
                app.quit = true;
                return;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let events = native::events();
    let force = events.iter().any(|(_, e)| {
        matches!(
            e,
            native::Event::Foreground
                | native::Event::Workspace
                | native::Event::Explorer
                | native::Event::Display
                | native::Event::ToggleHome
                | native::Event::Screenshot
                | native::Event::Hot(_)
        )
    });
    app.sync_workspace(force);
    for (background, e) in events {
        if background {
            app.desktop_event(e, scale)
        } else {
            app.event(e, scale)
        }
    }
}
fn desktop(h: HWND, test: bool, dock: bool) -> Result<()> {
    let mut app = Controller::new(h, test);
    if dock {
        app.act(Act::Hide);
        app.m.collapsed = false
    }
    if !test {
        app.m.replace = !std::env::args().any(|s| s == "--beside");
    }
    let mut b = native::bounds(&app.m);
    native::place(h, b)?;
    let mut g = Gfx::new(Some(h), b.w as u32, b.h as u32, b.scale)?;
    let mut wall = g.wallpaper()?;
    if std::env::args().any(|a| a == "--benchmark") {
        return benchmark::run(h, &g, &wall);
    }
    if test {
        return smoke(app, &mut g, &wall, b);
    }
    let mut replacement = taskbar::Supervisor::default();
    app.refresh_bounds = true;
    native::tray(h, true);
    let _capture_keys = native::register(h, &mut app.m.hooks);
    let _foreground = native::ForegroundWatch::new();
    let mut corners = windowing::Corners::default();
    let mut edges = edges::Edges::default();
    let mut screen_edge = 0;
    let mut visible = false;
    let mut clock = pacing::Clock::new();
    let mut last_region = vec![];
    let mut retries = 0;
    let mut thumbnail = thumbnail::Thumbnail::default();
    let mut return_target: Option<workspace::ReturnTarget> = None;
    let mut fullscreen_check = Instant::now();
    let mut last_position = (b.home, app.m.page != Page::None);
    let profile = std::env::args().any(|a| a == "--profile");
    let mut sweep =
        (profile && dock && std::env::args().any(|a| a == "--sweep")).then(Instant::now);
    let mut stamp = Instant::now();
    let mut cpu = process_ms().unwrap_or_default();
    let mut counts = [0u64; 7];
    loop {
        counts[0] += 1;
        if app.frame.animating {
            counts[1] += 1;
        }
        let prior = app.dirty;
        process_events(&mut app, b.scale);
        if std::mem::take(&mut app.workspace_changed) {
            return_target = None;
            thumbnail.update(h, None, b.scale);
            last_region.clear();
        }
        if !prior && app.dirty {
            counts[2] += 1;
        }
        if app.quit {
            break;
        }
        let prior = app.dirty;
        app.tick(&g);
        if !prior && app.dirty {
            counts[3] += 1;
        }
        if profile && stamp.elapsed().as_secs() >= 2 {
            use std::io::Write;
            let total = process_ms().unwrap_or_default();
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open("luma-profile.log")
            {
                let _=writeln!(f,"{:?} home={} page={:?} island={:.1} cpu={}ms / {}ms, loop anim input tick render draw_ms region = {:?}",app.m.replace,app.m.home,app.m.page,app.m.island,total.saturating_sub(cpu),stamp.elapsed().as_millis(),counts);
            }
            cpu = total;
            stamp = Instant::now();
            counts = [0; 7];
        }
        let wants_bar = app.m.wants_guard(Instant::now());
        let running = replacement.update(wants_bar, visible);
        let inset = if app.m.replace && !running { 48. } else { 0. };
        if app.m.bar_inset != inset {
            app.m.bar_inset = inset;
            app.m.motion.hint = Default::default();
            app.dirty = true;
        }
        // Only a deliberate change of desktop mode releases the background.
        if !app.m.replace && app.desktop.handle().is_some() {
            app.desktop = Default::default();
        }
        let foreground_changed = std::mem::take(&mut app.check_fullscreen);
        let check_order = foreground_changed || app.refresh_bounds || last_position.0 != app.m.home;
        let mode = (app.m.home, app.m.page != Page::None);
        if app.refresh_bounds || mode != last_position {
            if app.refresh_bounds {
                clock.refresh();
            }
            app.refresh_bounds = false;
            last_position = mode;
            let next = native::bounds(&app.m);
            if next != b {
                b = next;
                app.m.ripple = None;
                app.m.mouse = (-500., -500.);
                native::place(h, b)?;
                last_region.clear();
                if g.resize(b.w as u32, b.h as u32, b.scale).is_err() {
                    app.desktop.release();
                    g.release();
                    g = Gfx::new(Some(h), b.w as u32, b.h as u32, b.scale)?;
                    wall = g.wallpaper()?;
                    app.m.icons.clear();
                    app.m.motion = Default::default();
                    app.m.art = None;
                }
                app.dirty = true
            }
        }
        if app.m.replace {
            app.desktop.maintain(b, check_order)?;
        }
        if app.m.home {
            app.suppressed = false;
            screen_edge = 0;
            app.m.covered = false;
        } else if check_order
            || foreground_changed
            || fullscreen_check.elapsed() > Duration::from_millis(200)
        {
            let (full, covered, bottom) = native::coverage(h, &app.m, b.scale);
            screen_edge = bottom;
            app.suppressed = full && app.m.page == Page::None;
            if app.suppressed {
                app.m.startup = None;
            }
            let covered = covered || app.moving_window.is_some() || app.slide.is_some();
            if app.m.covered != covered {
                app.m.covered = covered;
                app.dirty = true;
            }
            fullscreen_check = Instant::now();
        }
        if visible
            && !app.suppressed
            && app.m.replace
            && unsafe { !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() }
        {
            if unsafe { IsIconic(h).as_bool() } {
                unsafe {
                    let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                }
            }
            visible = false;
            app.dirty = true;
        }
        if app.suppressed && visible {
            thumbnail.update(h, None, b.scale);
            unsafe {
                let _ = ShowWindow(h, SW_HIDE);
            }
            visible = false
        }
        // Keep the frame pump running for a snap without redrawing an unchanged dock.
        if app
            .moving_window
            .is_some_and(|start| start.elapsed() > Duration::from_secs(12))
        {
            app.moving_window = None;
        }
        let busy = app.moving_window.is_some() || app.slide.is_some();
        edges.sync(
            edges::Layout::from_state(&app.m, b, screen_edge, app.suppressed, busy),
            foreground_changed,
        );
        corners.sync(
            &app.m.windows,
            app.m.replace && app.m.prefs.switches[6],
            busy,
        );
        let draw_desktop = app.desktop.needed(&app.m) && (!busy || !app.desktop.ready());
        let draw_ui =
            !app.suppressed && (!visible || app.dirty || app.frame.animating || draw_desktop);
        let moving_step = app.slide.is_some() && clock.due();
        if moving_step {
            if app.slide.as_mut().is_some_and(|slide| !slide.advance()) {
                app.slide = None;
                app.dirty = true;
                app.check_fullscreen = true;
                let _ = app.workers.windows.try_send(());
            }
            if !draw_ui {
                clock.step();
            }
        }
        if draw_ui && (!visible || clock.due()) {
            let dt = clock.step();
            let prev = Instant::now();
            // Diagnose über die Darstellung selbst, ohne Maus- oder Tastatureingaben.
            // Niemals die Mausposition der Eingabesteuerung ersetzen.
            let cursor = app.m.mouse;
            if let Some(start) = sweep {
                let s = start.elapsed().as_secs_f32();
                if s < 6.5
                    && cursor.0 < 0.
                    && app.m.page == Page::None
                    && !app.m.home
                    && !app.m.still()
                {
                    app.m.mouse = (g.w * (0.5 + 0.17 * (s * 2.7).sin()), g.h - 24.);
                } else {
                    sweep = None;
                }
            }
            let result = if draw_desktop {
                app.desktop.render(&g, &mut app.m, &wall, dt)
            } else {
                Ok(())
            };
            let rendered = result.and_then(|_| g.begin()).and_then(|_| {
                app.frame = view::draw(&g, &mut app.m, &wall, dt);
                g.end(&app.frame.glass)
            });
            app.m.mouse = cursor;
            counts[4] += 1;
            counts[5] += prev.elapsed().as_millis() as u64;
            if let Err(err) = rendered {
                if retries >= 2 {
                    return Err(err);
                }
                retries += 1;
                app.desktop.release();
                g.release();
                app.m.icons.clear();
                app.m.motion = Default::default();
                app.m.art = None;
                std::thread::sleep(Duration::from_millis(100));
                g = Gfx::new(Some(h), b.w as u32, b.h as u32, b.scale)?;
                wall = g.wallpaper()?;
                app.dirty = true;
                continue;
            }
            retries = 0;
            if app.m.icons.len() > 240 {
                // Beim Scrollen durch viele Apps die Favoriten, das Dock
                // und die sichtbaren Treffer ohne erneuten Shell-Zugriff behalten.
                let m = &mut app.m;
                let visible = m
                    .prefs
                    .favorites
                    .iter()
                    .chain(&m.prefs.pins)
                    .chain(m.results.iter().skip(m.scroll).take(state::ROWS))
                    .map(|it| it.path.as_str())
                    .chain(m.windows.iter().take(32).map(|(id, _)| id.icon.as_str()))
                    .collect::<std::collections::HashSet<_>>();
                m.icons.retain(|path, _| visible.contains(path.as_str()));
            }
            for path in app
                .frame
                .icons
                .drain(..)
                .chain(app.desktop.frame.icons.drain(..))
            {
                if !app.m.icons.contains_key(&path) {
                    app.m.icons.insert(path.clone(), None);
                    let _ = app.workers.icons.send(path);
                }
            }
            native::input(
                &app.frame,
                b.scale,
                app.m.replace && !app.m.home && app.m.page == Page::None,
            );
            if !app.m.home && app.frame.regions != last_region {
                counts[6] += 1;
                native::region(h, &app.frame.regions, b.scale);
                last_region.clone_from(&app.frame.regions)
            }
            thumbnail.update(h, app.frame.preview, b.scale);
            if !visible {
                unsafe {
                    SetWindowPos(
                        h,
                        Some(HWND_TOPMOST),
                        0,
                        0,
                        0,
                        0,
                        SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                    )?;
                }
                visible = unsafe { IsWindowVisible(h).as_bool() };
            }
            if app.focus {
                if let Some(target) = workspace::ReturnTarget::capture(h, app.workspace.id) {
                    return_target = Some(target);
                }
                unsafe {
                    let _ = SetForegroundWindow(h);
                }
                app.focus = false
            }
            app.dirty = false
        }
        if !app.m.home && app.m.page == Page::None {
            if let Some(target) = return_target.take() {
                target.restore(h)
            }
        }
        if app.slide.is_some()
            || ((app.dirty || app.frame.animating || (app.desktop.needed(&app.m) && !busy))
                && !app.suppressed)
        {
            clock.wait()
        } else {
            let wait = if app.moving_window.is_some() {
                55
            } else if app.m.loading || app.m.page != Page::None {
                70
            } else {
                240
            };
            unsafe {
                MsgWaitForMultipleObjectsEx(None, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
    }
    app.desktop = Default::default();
    g.release();
    Ok(())
}

// Lokaler Funktionstest mit unsichtbarem echten HWND und derselben Swapchain.
// Keine globalen Hotkeys und keine Aufrufe, die Apps starten oder Einstellungen ändern.
fn smoke(
    mut app: Controller,
    g: &mut Gfx,
    wall: &(gfx::Bmp, gfx::Bmp),
    mut b: Bounds,
) -> Result<()> {
    let start = Instant::now();
    while (app.m.loading || app.m.sys.tick == 0) && start.elapsed() < Duration::from_secs(14) {
        process_events(&mut app, b.scale);
        app.tick(g);
        std::thread::sleep(Duration::from_millis(20));
    }
    let apps = app
        .m
        .items
        .iter()
        .filter(|a| a.kind == catalog::Kind::App)
        .count();
    let dirs = app
        .m
        .items
        .iter()
        .filter(|a| a.detail == "Schnellzugriff")
        .count();
    let mut report = format!(
        "Apps {apps}, bekannte Ordner {dirs}, Systemmessungen {}\n",
        app.m.sys.tick
    );
    if apps == 0 || dirs == 0 || app.m.sys.tick == 0 {
        return Err(Error::new(E_FAIL, report));
    }
    let paths: Vec<_> = app
        .m
        .items
        .iter()
        .filter(|v| v.kind == catalog::Kind::App && v.path.starts_with("shell:"))
        .collect();
    let samples: Vec<_> = paths
        .iter()
        .step_by((paths.len() / 8).max(1))
        .take(8)
        .collect();
    let ok = samples
        .iter()
        .filter(|v| apps::item::<windows::Win32::UI::Shell::IShellItem>(&v.path).is_some())
        .count();
    report.push_str(&format!(
        "AppsFolder-Einträge {}, aufgelöste Stichprobe {ok}/{}\n",
        paths.len(),
        samples.len()
    ));
    if !samples.is_empty() && ok == 0 {
        return Err(Error::new(E_FAIL, report));
    }
    for query in [
        "luma capture",
        "screenshot",
        "bildschirmfoto",
        "snipping tool",
    ] {
        app.act(Act::Show(Page::Search));
        app.m.query = query.into();
        app.m.refilter();
        let index = app
            .m
            .results
            .iter()
            .position(|it| it.name == "Luma Capture")
            .ok_or_else(Error::empty)?;
        app.act(Act::Row(index));
        if app.m.page != Page::None {
            return Err(Error::new(E_FAIL, "Capture-Aktion"));
        }
    }
    for id in [5, 7, 8] {
        app.act(Act::Show(Page::Center));
        unsafe {
            PostMessageW(Some(app.h), WM_HOTKEY, WPARAM(id), LPARAM(0))?;
        }
        process_events(&mut app, b.scale);
        if app.m.page != Page::None {
            return Err(Error::new(E_FAIL, "Capture-Taste"));
        }
    }
    report.push_str(
        "Luma Capture über Suche, Win + Alt + S, Win + Umschalt + S und Druck im Testmodus ohne Bildschirmzugriff OK\n",
    );
    widget_test::exercise(&mut app, g, wall, &mut report)?;
    ground::exercise(&mut app, g, wall)?;
    report.push_str("Desktop und Dock mit zwei Swapchains, Widget-Klick, 32 Wechsel, Verdeckung und Rückkehr OK\n24 simulierte Desktopwechsel mit Menü, Klick und Widgetbewegung und 24 Dashboard-Wechsel OK\n16 Wechsel der Systemleiste im Testmodell bei unveränderter Desktopfläche OK\n");
    app.act(Act::Home);
    let mut frames = 0;
    for (home, replace) in [(true, true), (false, false), (false, true)] {
        app.m.home = home;
        app.m.replace = replace;
        for page in [
            Page::None,
            Page::Search,
            Page::Files,
            Page::Windows,
            Page::Center,
            Page::Wifi,
            Page::Bluetooth,
            Page::Mixer,
            Page::Player,
            Page::Calendar,
            Page::Focus,
            Page::Stats,
            Page::Claude,
            Page::Launch,
            Page::Library,
            Page::Settings,
        ] {
            app.m.show(page);
            let next = native::bounds(&app.m);
            if b != next {
                b = next;
                native::place(app.h, b)?;
                g.resize(b.w as u32, b.h as u32, b.scale)?;
            }
            g.begin()?;
            app.frame = view::draw(g, &mut app.m, wall, 0.016);
            g.end(&app.frame.glass)?;
            if !home {
                native::region(app.h, &app.frame.regions, b.scale);
                use windows::Win32::Graphics::Gdi::*;
                unsafe {
                    let shape = CreateRectRgn(0, 0, 0, 0);
                    let _ = GetWindowRgn(app.h, shape);
                    let outside = PtInRegion(shape, 1, 1).as_bool()
                        || (replace
                            && page == Page::None
                            && PtInRegion(shape, b.w / 2, b.h / 2).as_bool());
                    let inside = PtInRegion(
                        shape,
                        b.w / 2,
                        b.h - ((if replace { 24. } else { 50. }) * b.scale) as i32,
                    )
                    .as_bool();
                    let island = PtInRegion(shape, b.w / 2, 2).as_bool();
                    let _ = DeleteObject(shape.into());
                    if outside || !inside || (replace && page == Page::None && !island) {
                        return Err(Error::new(E_FAIL, format!("Fensterregion {page:?} {b:?} replace={replace} outside={outside} inside={inside} island={island}")));
                    }
                }
            }
            if page == Page::None {
                if home || replace {
                    let chip = app
                        .frame
                        .hits
                        .iter()
                        .find(|(_, a)| *a == Act::Show(Page::Claude))
                        .ok_or_else(Error::empty)?
                        .0;
                    let (x, y) = ((chip.cx() * b.scale) as i32, (chip.cy() * b.scale) as i32);
                    app.event(native::Event::Down(x, y), b.scale);
                    app.event(native::Event::Up(x, y), b.scale);
                    if app.m.page != Page::Claude || app.m.motion.origin.is_none() {
                        return Err(Error::new(E_FAIL, "Claude-Fläche"));
                    }
                    app.event(native::Event::Key(27, false), b.scale);
                }
                let q = app
                    .frame
                    .hits
                    .iter()
                    .find(|(_, a)| *a == Act::Show(Page::Launch))
                    .ok_or_else(Error::empty)?
                    .0;
                let (x, y) = ((q.cx() * b.scale) as i32, (q.cy() * b.scale) as i32);
                app.event(native::Event::Down(x, y), b.scale);
                app.event(native::Event::Up(x, y), b.scale);
                if app.m.page != Page::Launch
                    || ((home || replace) && app.m.motion.origin.is_none())
                {
                    return Err(Error::new(E_FAIL, "Dock-Trefferfläche"));
                }
                app.event(native::Event::Key(27, false), b.scale);
                if app.m.page != Page::None {
                    return Err(Error::new(E_FAIL, "Esc"));
                }
            }
            if page == Page::Search {
                app.event(native::Event::Text('a' as u16), b.scale);
                app.event(native::Event::Key(9, false), b.scale);
                if app.m.query != "a" || app.m.tab != 1 {
                    return Err(Error::new(E_FAIL, "Tastaturtest"));
                }
            }
            frames += 1;
        }
    }
    report.push_str(&format!(
        "{frames} Ansichten mit Windows Composition, Fensterregionen und Eingabetest OK, Dauer {:.2}s\n",
        start.elapsed().as_secs_f32()
    ));
    app.act(Act::Hide);
    app.m.collapsed = false;
    // Schnelles Öffnen, Umschalten, Schließen und Umkehren mit echtem
    // Grafikgerät. Beim Ausblenden sind alte Aktionen sofort inaktiv.
    app.m.replace = true;
    app.m.motion = Default::default();
    app.m.ripple = None;
    app.m.reduce_motion = false;
    app.m.prefs.switches[2] = false;
    app.m.mouse = (-100., -100.);
    for i in 0..106 {
        match i {
            0 => app.m.show(Page::Launch),
            14 => app.m.show(Page::Claude),
            25 | 43 => app.m.show(Page::None),
            32 => app.m.show(Page::Center),
            _ => {}
        }
        if matches!(i, 0 | 14 | 32) {
            app.m.motion.origin = Some(gfx::R::mid(g.w * 0.32, g.h - 38., 46., 46.));
        }
        if i == 47 {
            app.m.notify("Fokuszeit gestartet");
        }
        if i == 65 {
            app.m.toast = None;
        }
        g.begin()?;
        let frame = view::draw(g, &mut app.m, wall, 0.01);
        g.end(&frame.glass)?;
        if app.m.page == Page::None
            && frame
                .hits
                .iter()
                .any(|(_, a)| matches!(a, Act::Volume(_) | Act::Refresh))
        {
            return Err(Error::new(E_FAIL, "Veraltete Menüaktion"));
        }
        if i == 105
            && (frame.animating
                || app.m.motion.leaving.is_some()
                || app.m.motion.snapshot.is_some()
                || app.m.motion.notice.value != 0.)
        {
            return Err(Error::new(E_FAIL, "Animation nicht zur Ruhe gekommen"));
        }
    }
    report.push_str("Menüwechsel und vorzeitiges Schließen über 106 Animationsbilder OK\n");
    app.m.motion = Default::default();
    app.m.island = 0.;
    app.m.ripple = None;
    b = native::bounds(&app.m);
    native::place(app.h, b)?;
    g.resize(b.w as u32, b.h as u32, b.scale)?;
    g.begin()?;
    app.frame = view::draw(g, &mut app.m, wall, 0.016);
    g.end(&app.frame.glass)?;
    native::region(app.h, &app.frame.regions, b.scale);
    process_events(&mut app, b.scale);
    app.tick(g);
    app.dirty = false;
    let cpu = process_ms()?;
    let idle = Instant::now();
    let mut redraws = 0;
    while idle.elapsed() < Duration::from_secs(8) {
        unsafe {
            MsgWaitForMultipleObjectsEx(None, 240, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
        process_events(&mut app, b.scale);
        app.tick(g);
        if app.dirty || app.frame.animating {
            g.begin()?;
            app.frame = view::draw(g, &mut app.m, wall, 0.016);
            g.end(&app.frame.glass)?;
            redraws += 1;
            app.dirty = false;
        }
    }
    report.push_str(&format!("Luma-Leiste, Testfenster unsichtbar, {:.2}s, {redraws} Neuzeichnungen, {} ms Prozess-CPU-Zeit",idle.elapsed().as_secs_f32(),process_ms()?.saturating_sub(cpu)));
    std::fs::write("luma-test.log", report).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    g.release();
    Ok(())
}

fn process_ms() -> Result<u64> {
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let [mut start, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
    unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut start,
            &mut end,
            &mut kernel,
            &mut user,
        )?
    }
    let ticks = |x: FILETIME| ((x.dwHighDateTime as u64) << 32) + x.dwLowDateTime as u64;
    Ok((ticks(user) + ticks(kernel)) / 10_000)
}
