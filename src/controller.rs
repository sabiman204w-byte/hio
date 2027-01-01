use crate::{
    apps,
    catalog::{self, Kind, Request, Update, Workers},
    gfx::{Gfx, R},
    native::{self, Event},
    state::*,
    system::{self, Cmd},
    view::Frame,
};
use std::{
    sync::{mpsc::Sender, Arc},
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};

pub struct Controller {
    pub workspace: crate::workspace::Monitor,
    pub workspace_changed: bool,
    pub slide: Option<crate::windowing::Slide>,
    pub moving_window: Option<Instant>,
    controls: crate::controls::Manager,
    tile: Option<(usize, (f32, f32), R)>,
    usage: Option<std::sync::mpsc::Receiver<crate::claude::Usage>>,
    services: Option<crate::services::Watch>,
    pub m: Model,
    pub workers: Workers,
    pub frame: Frame,
    pub desktop: crate::ground::Desktop,
    middle: Option<(isize, u32)>,
    capture: HWND,
    pub dirty: bool,
    pub quit: bool,
    pub focus: bool,
    pub h: HWND,
    pub sys: Arc<system::Shared>,
    pub audio: Sender<Cmd>,
    pub away: Instant,
    pub last_scan: Instant,
    pub last_check: Instant,
    pub suppressed: bool,
    pub check_fullscreen: bool,
    picking: bool,
    test: bool,
    pub refresh_bounds: bool,
    pub drag: Option<R>,
    pub pressed: Option<Act>,
    pub high: u16,
}
impl Controller {
    pub fn new(h: HWND, test: bool) -> Self {
        let (sys, audio) = system::start();
        let mut m = Model::new(system::initial());
        m.prefs = Prefs::read();
        native::access(&mut m);
        let mut controls = crate::controls::Manager::default();
        controls.wake = h.0 as isize;
        let workers = catalog::start(h);
        let _ = workers.windows.try_send(());
        Self {
            workspace: Default::default(),
            workspace_changed: false,
            slide: None,
            moving_window: None,
            controls,
            tile: None,
            usage: (!test).then(crate::claude::watch),
            services: (!test).then(crate::services::watch),
            m,
            workers,
            frame: Frame::default(),
            desktop: Default::default(),
            middle: None,
            capture: h,
            dirty: true,
            quit: false,
            focus: true,
            h,
            sys,
            audio,
            away: Instant::now(),
            last_scan: Instant::now(),
            last_check: Instant::now(),
            suppressed: false,
            check_fullscreen: false,
            picking: false,
            test,
            refresh_bounds: true,
            drag: None,
            pressed: None,
            high: 0,
        }
    }
    pub fn sync_workspace(&mut self, force: bool) {
        if self.test {
            return;
        }
        let changed = self.workspace.poll(force);
        let settled = self.workspace.settled();
        if changed {
            self.reset_workspace()
        }
        if changed || settled {
            crate::workspace::follow(self.h, self.workspace.id);
            if let Some(h) = self.desktop.handle() {
                crate::workspace::follow(h, self.workspace.id);
            }
            self.check_fullscreen = true;
            self.desktop.dirty = true;
            self.dirty = true;
            self.update_foreground();
            let _ = self.workers.windows.try_send(());
            self.last_scan = Instant::now();
        }
    }
    pub fn reset_workspace(&mut self) {
        self.workspace_changed = true;
        self.slide = None;
        self.moving_window = None;
        self.hide();
        self.m.windows.clear();
        self.m.foreground = 0;
        self.m.startup = None;
        self.m.island = 0.;
        self.m.ripple = None;
        self.m.motion = Default::default();
        self.frame = Default::default();
        self.desktop.reset_input();
        self.middle = None;
        self.high = 0;
        self.focus = false;
        self.refresh_bounds = true;
    }
    fn save(&mut self) {
        self.desktop.dirty = true;
        self.m.motion.scene_buttons = None;
        if !self.test && self.m.prefs.store().is_err() {
            self.m
                .notify("Einstellungen konnten nicht gespeichert werden.")
        }
    }
    fn page(&mut self, p: Page) {
        self.desktop.dirty = true;
        self.m.show(p);
        self.check_fullscreen = true;
        if !self.test && crate::controls::panel(p) {
            self.controls
                .request(p, crate::controls::Action::Read, &mut self.m.controls)
        }
        self.away = Instant::now();
        self.dirty = true;
        self.focus = p != Page::None || self.m.home;
        if p == Page::Windows {
            let _ = self.workers.windows.try_send(());
        }
    }
    fn hide(&mut self) {
        self.tile = None;
        self.m.moving = None;
        self.m.guide = (None, None);
        unsafe {
            let _ = ReleaseCapture();
        }
        self.m.home = false;
        self.middle = None;
        self.high = 0;
        self.page(Page::None);
        self.m.collapsed = !self.m.replace && self.m.prefs.switches[4];
        self.m.mouse = (-500., -500.);
        self.drag = None;
        self.pressed = None;
    }
    fn open(&mut self, path: String) {
        self.launch(path, false)
    }
    fn launch(&mut self, path: String, widget: bool) {
        if catalog::windows_snip(&path)
            || catalog::capture_path()
                .is_some_and(|p| p.to_string_lossy().eq_ignore_ascii_case(&path))
        {
            return self.act(Act::Capture);
        }
        let item = self
            .m
            .items
            .iter()
            .chain(&self.m.prefs.favorites)
            .chain(&self.m.prefs.pins)
            .find(|it| it.path == path && it.kind == Kind::App);
        let game = item.is_some_and(crate::library::game);
        self.m.startup = item
            .filter(|_| self.m.prefs.switches[9] && !self.m.still())
            .map(|it| Startup::new(it.name.clone(), it.path.clone()));
        self.hide();
        if self.workers.open.send((path, widget || game)).is_err() {
            self.m.startup = None;
            self.m.notify("App konnte nicht geöffnet werden.")
        }
    }
    fn folder(&mut self, path: String) {
        self.page(Page::Files);
        if path.is_empty() {
            return;
        }
        self.m.folder = path.clone();
        self.m.results.clear();
        self.m.loading = true;
        let _ = self.workers.req.send(Request::Folder(path));
    }
    fn change_favorite(&mut self, it: catalog::Item) {
        if let Some(i) = self.m.prefs.favorite(&it) {
            self.m.prefs.favorites.remove(i);
            self.m.card_scroll(0);
            self.m.notify("Aus dem Widget entfernt");
        } else if self.m.prefs.add_favorite(it) {
            self.m.card_scroll(i32::MAX);
            self.m.notify("Zum Widget hinzugefügt");
        } else {
            self.m.notify("Im Widget ist Platz für 32 Einträge.");
            return;
        }
        if self.m.page == Page::Library && self.m.tab == 2 {
            let at = self.m.selected;
            self.m.refilter();
            self.m.select(at as i32)
        }
        self.save()
    }
    fn picked(&mut self, selection: std::result::Result<crate::library::Selection, bool>) {
        self.picking = false;
        self.dirty = true;
        match selection {
            Err(true) => {}
            Err(false) => self.m.notify("Dateiauswahl nicht verfügbar"),
            Ok(selection) => {
                let mut skipped = selection.skipped;
                let mut added = 0;
                for it in selection.items {
                    if self.m.prefs.add_favorite(it) {
                        added += 1;
                    } else {
                        skipped += 1;
                    }
                }
                if skipped > 0 {
                    self.m
                        .notify(&format!("{added} hinzugefügt  ·  {skipped} übersprungen"))
                } else {
                    self.m.notify("Zum Widget hinzugefügt")
                }
                if added > 0 {
                    self.m.card_scroll(i32::MAX);
                    self.save();
                    self.act(Act::Home);
                }
            }
        }
    }
    fn tab(&mut self, i: usize) {
        if self.m.page != Page::Search {
            self.page(Page::Search)
        }
        self.m.tab = i;
        self.m.refilter()
    }
    fn pin(&mut self, i: usize) {
        let Some(p) = self
            .m
            .results
            .get(i)
            .cloned()
            .filter(|i| i.kind == Kind::App)
        else {
            return;
        };
        if let Some(j) = self.m.prefs.pins.iter().position(|v| v.path == p.path) {
            self.m.prefs.pins.remove(j);
            self.m.notify("Vom Dock gelöst")
        } else if self.m.prefs.pins.len() < 6 {
            self.m.prefs.pins.push(p);
            self.m.notify("Am Dock angeheftet")
        } else {
            self.m
                .notify("Sechs Apps angeheftet. Rechtsklick löst eine App.");
            return;
        }
        self.save()
    }
    pub fn act(&mut self, a: Act) {
        self.desktop.dirty = true;
        self.dirty = true;
        // A retired frame must never activate, resize or close a window on another desktop.
        if let Act::Switch(id)
        | Act::Min(id)
        | Act::Snap(id, _)
        | Act::Zoom(id)
        | Act::Close(id, _) = &a
        {
            if self.test
                || !self
                    .m
                    .windows
                    .iter()
                    .any(|(_, win)| win.h == *id && apps::available(win))
            {
                let _ = self.workers.windows.try_send(());
                self.m.motion.hint = Default::default();
                return;
            }
        }
        match a {
            Act::Arrange => {
                self.m.prefs.positions = [None; TILES];
                self.save();
                self.m.notify("Widgets neu angeordnet");
            }
            Act::Device(action) => {
                if !self.test {
                    if self.m.page != Page::Mixer {
                        self.m.scroll = 0;
                    }
                    self.controls
                        .request(self.m.page, action, &mut self.m.controls);
                }
            }
            Act::Show(p) => self.page(if p == self.m.page { Page::None } else { p }),
            Act::Home => {
                if !self.m.home || !self.m.dashboard {
                    self.m.motion.entry = 0.;
                }
                self.m.home = true;
                self.m.dashboard = true;
                self.page(Page::None)
            }
            Act::Dial => {
                self.m.home = true;
                self.m.dashboard = false;
                self.page(Page::None)
            }
            Act::Tray if self.m.replace => {
                self.m.tray_until = if self.m.tray_until.is_some() {
                    None
                } else {
                    Some(Instant::now() + Duration::from_secs(15))
                };
                self.hide();
                if self.m.tray_until.is_some() {
                    self.m.notify("Windows-Leiste für 15 Sekunden eingeblendet")
                }
            }
            Act::Taskbar | Act::Tray => {
                self.m.replace = !self.m.replace;
                self.m.tray_until = None;
                self.refresh_bounds = true;
                self.hide();
                self.m.notify(if self.m.replace {
                    "Luma-Taskleiste aktiv"
                } else if self.m.hooks[4] {
                    "Windows-Taskleiste aktiv   ·   Win + Alt + T für Luma"
                } else {
                    "Windows-Taskleiste aktiv"
                });
            }
            Act::Capture => {
                self.m.startup = None;
                let close_panel = self.m.page != Page::None
                    || self.m.motion.hint.target.is_some()
                    || self.frame.preview.is_some();
                self.slide = None;
                self.m.motion.hint = Default::default();
                self.m.ripple = None;
                if self.m.home {
                    self.page(Page::None);
                } else {
                    self.hide();
                }
                if !self.test {
                    let result = std::env::current_exe().and_then(|exe| {
                        let mut cmd = std::process::Command::new(exe);
                        cmd.arg("--capture");
                        if close_panel {
                            cmd.arg("--from-luma");
                        }
                        if self.m.still() {
                            cmd.arg("--still");
                        }
                        cmd.spawn()
                    });
                    match result {
                        Ok(child) => unsafe {
                            let _ =
                                windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(
                                    child.id(),
                                );
                        },
                        Err(_) => self.m.notify("Luma Capture konnte nicht gestartet werden"),
                    }
                }
            }
            Act::Hide => self.hide(),
            Act::Quit => self.quit = true,
            Act::Demo => {
                if !self.m.still() {
                    self.hide();
                    self.m.startup = Some(Startup::new("Luma".into(), String::new()));
                }
            }
            Act::Tab(i) if self.m.page == Page::Settings && i < crate::settings::TABS.len() => {
                self.m.tab = i;
                self.act(Act::Category(None));
            }
            Act::Category(group) => {
                self.m.category = group;
                self.m.query.clear();
                self.m.refilter()
            }
            Act::Tab(i) if self.m.page == Page::Library && i < 3 => {
                self.m.tab = i;
                self.m.refilter()
            }
            Act::Tab(i) => self.tab(i),
            Act::Pick => {
                if !self.picking && !self.test {
                    self.picking = self.workers.pick();
                    if !self.picking {
                        self.m.notify("Dateiauswahl nicht verfügbar")
                    }
                }
            }
            Act::Favorite(it) => self.change_favorite(it),
            Act::Quick(it) => {
                if self.m.prefs.favorite(&it).is_some() {
                    self.launch(it.path.clone(), true)
                }
            }
            Act::CardPage(d) => self.m.card_scroll(d),
            Act::Row(i) => {
                if self.m.page == Page::Windows {
                    if let Some((_, w)) = self.m.windows.get(i) {
                        self.act(Act::Switch(w.h))
                    }
                } else if let Some(it) = self.m.results.get(i).cloned() {
                    if self.m.page == Page::Library {
                        self.change_favorite(it);
                        return;
                    }
                    match it.kind {
                        Kind::Folder => self.folder(it.path.clone()),
                        Kind::Panel(p) => self.page(p),
                        Kind::Capture => self.act(Act::Capture),
                        _ => self.open(it.path.clone()),
                    }
                }
            }
            Act::Open(p) => self.open(p),
            Act::Up => self.folder(catalog::parent(&self.m.folder)),
            Act::Refresh if crate::controls::panel(self.m.page) => {
                self.act(Act::Device(crate::controls::Action::Read))
            }
            Act::Refresh if self.m.page == Page::Claude => {
                if !self.m.checking
                    && self
                        .services
                        .as_ref()
                        .is_some_and(|s| s.refresh.try_send(()).is_ok())
                {
                    self.m.checking = true;
                }
            }
            Act::Refresh => {
                if !self.m.folder.is_empty() {
                    self.folder(self.m.folder.clone())
                } else {
                    self.m.loading = true;
                    let _ = self.workers.req.send(Request::Refresh);
                }
            }
            Act::Pin(i) => self.pin(i),
            Act::Pinned(i) => {
                if let Some(it) = self.m.prefs.pins.get(i) {
                    self.open(it.path.clone())
                }
            }
            Act::Hover => {}
            Act::Close(id, pid) => {
                if !self.test
                    && self
                        .m
                        .windows
                        .iter()
                        .any(|(_, w)| w.h == id && w.pid == pid)
                {
                    self.hide();
                    self.m.motion.hint = Default::default();
                    if !apps::close(id, pid) {
                        self.m.notify("Fenster konnte nicht geschlossen werden")
                    }
                    let _ = self.workers.windows.try_send(());
                    self.last_scan = Instant::now() - Duration::from_secs(1);
                }
            }
            Act::Zoom(id) => {
                if let Some((_, w)) = self.m.windows.iter().find(|(_, w)| w.h == id).cloned() {
                    self.hide();
                    apps::zoom(&w)
                }
            }
            Act::Switch(id) => {
                let minimize = self.m.replace
                    && !self.m.home
                    && self.m.page == Page::None
                    && self.m.foreground == id;
                self.hide();
                self.m.foreground = 0;
                if minimize {
                    apps::minimize(id)
                } else {
                    apps::activate(id)
                }
            }
            Act::Min(id) => {
                apps::minimize(id);
                let _ = self.workers.windows.try_send(());
            }
            Act::Snap(id, right) => {
                self.hide();
                if let Some((_, w)) = self.m.windows.iter().find(|(_, w)| w.h == id) {
                    self.slide = Some(crate::windowing::Slide::begin(
                        w,
                        right,
                        self.m.replace && self.m.prefs.switches[6],
                        !self.m.still(),
                    ));
                }
            }
            Act::Media(n) => {
                let _ = self.audio.send(self.m.media_action(n));
            }
            Act::Volume(q) => {
                let amount = ((self.m.mouse.0 - q.x) / q.w).clamp(0., 1.);
                self.m.sys.vol = amount;
                let _ = self.audio.send(Cmd::Volume(amount));
            }
            Act::Toggle(i) => {
                self.m.prefs.switches[i] = !self.m.prefs.switches[i];
                if i == 4 {
                    self.away = Instant::now()
                }
                self.save()
            }
            Act::Month(i) => {
                self.m.month = if i == 0 {
                    0
                } else {
                    (self.m.month + i).clamp(-1200, 1200)
                }
            }
            Act::Pause => {
                self.m.motion.scene_buttons = None;
                self.m.timer.pause()
            }
            Act::Timer(s) => {
                self.m.motion.scene_buttons = None;
                self.m.timer.set(s);
                if s > 0 {
                    self.m.focus_minutes = s / 60;
                    self.m.notify("Fokuszeit gestartet")
                }
            }
            Act::Scroll(d) => self.m.scroll(d),
        }
    }
    fn text(&mut self, s: &str) {
        if self.m.page == Page::Settings {
            self.m.tab = crate::settings::WINDOWS;
        } else if !matches!(self.m.page, Page::Search | Page::Library) {
            self.page(Page::Search)
        }
        let space = 128usize.saturating_sub(self.m.query.chars().count());
        self.m
            .query
            .extend(s.chars().filter(|c| !c.is_control()).take(space));
        self.m.refilter()
    }
    fn key(&mut self, k: u16, ctrl: bool) {
        let m = &mut self.m;
        let selected = m.selected;
        let tab = m.tab;
        match VIRTUAL_KEY(k) {
            VK_ESCAPE
                if m.page == Page::Settings && (!m.query.is_empty() || m.category.is_some()) =>
            {
                self.act(Act::Category(None))
            }
            VK_BACK if m.page == Page::Settings && m.query.is_empty() => {
                self.act(Act::Category(None))
            }
            VK_TAB if m.page == Page::Settings => {
                self.act(Act::Tab((tab + 1) % crate::settings::TABS.len()))
            }
            VK_F if ctrl && m.page == Page::Settings => {
                self.act(Act::Tab(crate::settings::WINDOWS))
            }
            VK_ESCAPE if m.page != Page::None => self.page(Page::None),
            VK_ESCAPE => self.hide(),
            VK_UP => m.select(-1),
            VK_DOWN => m.select(1),
            VK_PRIOR => m.select(-6),
            VK_NEXT => m.select(6),
            VK_RETURN => self.act(Act::Row(selected)),
            VK_BACK if matches!(m.page, Page::Wifi | Page::Bluetooth | Page::Mixer) => {
                self.page(Page::Center)
            }
            VK_BACK if m.page == Page::Files => self.act(Act::Up),
            VK_BACK => {
                if ctrl {
                    m.query.clear()
                } else {
                    m.query.pop();
                }
                m.refilter()
            }
            VK_LEFT if m.page == Page::Calendar => self.act(Act::Month(-1)),
            VK_RIGHT if m.page == Page::Calendar => self.act(Act::Month(1)),
            VK_TAB if m.page == Page::Library => self.act(Act::Tab((tab + 1) % 3)),
            VK_TAB if m.page == Page::Search => self.tab((tab + 1) % 6),
            VK_F5 => self.act(Act::Refresh),
            VK_V if ctrl => self.text(&crate::paste::paste()),
            VK_F if ctrl => self.page(Page::Search),
            VK_G if ctrl && m.page == Page::Search => {
                if let Some(it) = m
                    .results
                    .get(selected)
                    .filter(|it| it.kind == Kind::App)
                    .cloned()
                {
                    self.change_favorite(it)
                }
            }
            VK_P if ctrl => self.pin(selected),
            _ => {}
        }
    }
    pub fn desktop_event(&mut self, e: Event, scale: f32) {
        let Some(h) = self.desktop.handle() else {
            return;
        };
        if !self.m.replace || self.m.home || self.picking {
            return;
        }
        if self.m.page != Page::None {
            if matches!(e, Event::Down(..) | Event::Right(..)) {
                self.pressed = None;
                self.page(Page::None);
            }
            self.desktop.mouse = (-500., -500.);
            return;
        }
        // Eingabe auf derselben Geometrie auswerten, die tatsächlich hinter
        // den Apps sichtbar ist. Die vordere Leiste behält ihre eigene Region.
        let prior = std::mem::take(&mut self.dirty);
        self.capture = h;
        std::mem::swap(&mut self.frame, &mut self.desktop.frame);
        std::mem::swap(&mut self.m.mouse, &mut self.desktop.mouse);
        let ripple = self.m.ripple.take();
        self.event(e, scale);
        self.m.ripple = ripple;
        std::mem::swap(&mut self.m.mouse, &mut self.desktop.mouse);
        std::mem::swap(&mut self.frame, &mut self.desktop.frame);
        self.capture = self.h;
        self.desktop.dirty |= self.dirty;
        self.dirty |= prior;
    }
    pub fn event(&mut self, e: Event, scale: f32) {
        if matches!(e, Event::Workspace) {
            self.check_fullscreen = true;
            if self.last_scan.elapsed() > Duration::from_millis(90) {
                let _ = self.workers.windows.try_send(());
                self.last_scan = Instant::now();
            }
            return;
        }
        if matches!(e, Event::Foreground) {
            if self.m.replace && !self.m.home {
                let _ = self.workers.windows.try_send(());
                self.last_scan = Instant::now();
                self.update_foreground();
            }
            self.check_fullscreen = true;
            return;
        }
        if self.picking
            && !matches!(
                e,
                Event::Display
                    | Event::Quit
                    | Event::Explorer
                    | Event::Paint
                    | Event::LayerChanged
                    | Event::Screenshot
            )
        {
            return;
        }
        let pt = |x: i32, y: i32| (x as f32 / scale, y as f32 / scale);
        if let Event::Move(x, y) = e {
            let next = pt(x, y);
            if self.drag.is_none() && self.tile.is_none() && !self.m.collapsed {
                if self.m.mouse == next {
                    return;
                }
                if self.frame.hit(next).is_none()
                    && self.frame.hit(self.m.mouse).is_none()
                    && !self.frame.regions.iter().any(|(q, _)| {
                        q.has(next.0, next.1) || q.has(self.m.mouse.0, self.m.mouse.1)
                    })
                {
                    self.m.mouse = next;
                    return;
                }
            }
        }
        self.dirty = true;
        match e {
            Event::Quit => self.quit = true,
            Event::Paint | Event::Foreground | Event::Workspace => {}
            Event::LayerChanged => self.check_fullscreen = true,
            Event::Explorer => native::tray(self.h, true),
            Event::Moving(start) => {
                self.moving_window = start.then(Instant::now);
                self.slide = None;
                self.m.motion.hint = Default::default();
                self.check_fullscreen = true;
                if !start {
                    let _ = self.workers.windows.try_send(());
                    self.last_scan = Instant::now();
                    self.desktop.dirty = true;
                }
            }
            Event::Display => {
                self.slide = None;
                self.refresh_bounds = true;
                self.desktop.dirty = true;
                native::access(&mut self.m)
            }
            Event::Blur => self.hide(),
            Event::ToggleHome if self.m.home && self.m.dashboard && self.m.page == Page::None => {
                self.hide()
            }
            Event::ToggleHome => self.act(Act::Home),
            Event::Screenshot => self.act(Act::Capture),
            Event::Hot(i) => match i {
                0 => self.act(Act::Home),
                1 => self.page(Page::Search),
                2 => self.page(Page::Center),
                3 => self.page(Page::Windows),
                5 => self.act(Act::Taskbar),
                6 => {
                    if self.m.replace {
                        self.act(Act::Taskbar)
                    } else {
                        self.hide()
                    }
                }
                _ => self.page(Page::Settings),
            },
            Event::Key(..) | Event::Text(_) if !self.m.home && self.m.page == Page::None => {}
            Event::Key(k, ctrl) => self.key(k, ctrl),
            Event::Text(ch) => {
                if (0xd800..=0xdbff).contains(&ch) {
                    self.high = ch;
                    return;
                }
                let c = if self.high != 0 {
                    let a = std::mem::take(&mut self.high);
                    char::decode_utf16([a, ch]).next().and_then(|r| r.ok())
                } else {
                    char::from_u32(ch as u32)
                };
                if let Some(c) = c.filter(|c| !c.is_control()) {
                    self.text(c.encode_utf8(&mut [0; 4]))
                }
            }
            Event::Move(x, y) => {
                self.away = Instant::now();
                self.m.mouse = pt(x, y);
                if let Some((id, (sx, sy), r)) = self.tile {
                    let (mx, my) = self.m.mouse;
                    if self.m.moving.is_some() || (mx - sx).hypot(my - sy) > 5. {
                        self.m.moving = Some(id);
                        self.pressed = None;
                        let (w, h) = self.frame.viewport;
                        let (mut x, mut y) = (r.x + mx - sx, r.y + my - sy);
                        let mut guide = (None, None);
                        for &(other, rect) in &self.frame.tiles {
                            if other == id {
                                continue;
                            }
                            for (pos, g) in [
                                (rect.x, rect.x),
                                (rect.right() - r.w, rect.right()),
                                (rect.cx() - r.w / 2., rect.cx()),
                            ] {
                                if (x - pos).abs() < 6. {
                                    x = pos;
                                    guide.0 = Some(g);
                                    break;
                                }
                            }
                            for (pos, g) in [
                                (rect.y, rect.y),
                                (rect.bottom() - r.h, rect.bottom()),
                                (rect.cy() - r.h / 2., rect.cy()),
                            ] {
                                if (y - pos).abs() < 6. {
                                    y = pos;
                                    guide.1 = Some(g);
                                    break;
                                }
                            }
                        }
                        self.m.guide = guide;
                        self.m.prefs.positions[id] = Some((
                            ((x - 10.) / (w - r.w - 20.)).clamp(0., 1.),
                            ((y - 40.) / (h - r.h - 141.)).clamp(0., 1.),
                        ));
                    }
                    return;
                }
                if !self.m.live_island() {
                    self.m.collapsed = false
                }
                if let Some(q) = self.drag {
                    self.act(Act::Volume(q))
                }
            }
            Event::Down(x, y) => {
                self.m.mouse = pt(x, y);
                if self.m.island < 0.1 {
                    if let Some(&(id, r)) = self
                        .frame
                        .tiles
                        .iter()
                        .rev()
                        .find(|(_, q)| q.has(self.m.mouse.0, self.m.mouse.1))
                    {
                        self.tile = Some((id, self.m.mouse, r));
                        unsafe {
                            SetCapture(self.capture);
                        }
                    }
                }
                self.m.ripple = Some((self.m.mouse, Instant::now()));
                let a = self.frame.hit(self.m.mouse);
                self.pressed = a.clone();
                if let Some(Act::Volume(q)) = a {
                    self.drag = Some(q);
                    unsafe { SetCapture(self.capture) };
                    self.act(Act::Volume(q))
                }
            }
            Event::Up(x, y) => {
                if self.tile.take().is_some() {
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    if self.m.moving.take().is_some() {
                        self.m.guide = (None, None);
                        self.pressed = None;
                        self.save();
                        return;
                    }
                }
                if self.drag.take().is_some() {
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    self.pressed = None;
                    return;
                }
                if x < 0 || y < 0 {
                    return;
                }
                self.m.mouse = pt(x, y);
                let now = self.frame.hit(self.m.mouse);
                if self.pressed.take() == now {
                    if let Some(a) = now {
                        let before = self.m.page;
                        let origin = self
                            .frame
                            .hits
                            .iter()
                            .rev()
                            .find(|(q, hit)| *hit == a && q.has(self.m.mouse.0, self.m.mouse.1))
                            .map(|(q, _)| *q);
                        self.act(a);
                        if self.m.page != before
                            && self.m.page != Page::None
                            && (self.m.home || self.m.replace)
                        {
                            self.m.motion.origin = origin;
                        }
                    } else if self.m.page != Page::None
                        && !self
                            .frame
                            .regions
                            .iter()
                            .any(|(q, _)| q.has(self.m.mouse.0, self.m.mouse.1))
                    {
                        self.page(Page::None)
                    }
                }
            }
            Event::Leave if self.tile.is_some() => {}
            Event::Leave => {
                self.middle = None;
                self.away = Instant::now();
                self.m.mouse = (-500., -500.);
                self.pressed = None;
            }
            Event::Middle(x, y, down) => {
                let hit = match self.frame.hit(pt(x, y)) {
                    Some(Act::Switch(id)) => self
                        .m
                        .windows
                        .iter()
                        .find(|(_, w)| w.h == id)
                        .map(|(_, w)| (id, w.pid)),
                    _ => None,
                };
                if down {
                    self.middle = hit
                } else if self.middle.take() == hit {
                    if let Some((id, pid)) = hit {
                        self.act(Act::Close(id, pid))
                    }
                }
            }
            Event::Right(x, y) => match self.frame.hit(pt(x, y)) {
                Some(Act::Quick(it)) => self.change_favorite(it),
                Some(Act::Favorite(_)) => {}
                Some(Act::Pinned(i)) => {
                    if i < self.m.prefs.pins.len() {
                        self.m.prefs.pins.remove(i);
                        self.save()
                    }
                }
                Some(Act::Row(i)) => self.pin(i),
                Some(Act::Switch(id)) => {
                    let origin = self
                        .frame
                        .hits
                        .iter()
                        .rev()
                        .find(|(_, a)| *a == Act::Switch(id))
                        .map(|(r, _)| *r);
                    self.page(Page::Windows);
                    self.m.motion.origin = origin;
                    if let Some(i) = self.m.windows.iter().position(|(_, w)| w.h == id) {
                        self.m.select(i as i32)
                    }
                }
                _ => self.page(Page::Settings),
            },
            Event::Wheel(d) => {
                if self.m.page == Page::None
                    && self.m.moving.is_none()
                    && self
                        .frame
                        .tiles
                        .iter()
                        .rev()
                        .find(|(_, r)| r.has(self.m.mouse.0, self.m.mouse.1))
                        .is_some_and(|(id, _)| *id == 6)
                {
                    self.m.card_scroll(d)
                } else if self.m.timer.left == 0
                    && self.m.moving.is_none()
                    && (self.m.page == Page::Focus
                        || (self.m.page == Page::None
                            && self
                                .frame
                                .tiles
                                .iter()
                                .any(|(i, r)| *i == 0 && r.has(self.m.mouse.0, self.m.mouse.1))))
                {
                    self.m.motion.scene_buttons = None;
                    self.m.choose_focus(d);
                } else if self.m.page == Page::Calendar {
                    self.act(Act::Month(d))
                } else if matches!(self.frame.hit(self.m.mouse), Some(Act::Volume(_))) {
                    let v = (self.m.sys.vol - 0.03 * d as f32).clamp(0., 1.);
                    self.m.sys.vol = v;
                    let _ = self.audio.send(Cmd::Volume(v));
                } else {
                    self.m.scroll(d * 2)
                }
            }
        }
    }
}
impl Controller {
    fn update_foreground(&mut self) {
        let front = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
        if front != self.h && self.m.foreground != front.0 as isize {
            self.m.foreground = front.0 as isize;
            self.dirty = true;
        }
    }
    pub fn tick(&mut self, g: &Gfx) {
        if !self.test {
            self.dirty |= self.controls.tick(self.m.page, &mut self.m.controls);
        }
        if let Some(u) = self.usage.as_ref().and_then(|r| r.try_iter().last()) {
            self.m.motion.scene_buttons = None;
            self.desktop.dirty = true;
            self.m.usage = u;
            self.dirty = true
        }
        if let Some(s) = self
            .services
            .as_ref()
            .and_then(|w| w.reports.try_iter().last())
        {
            self.m.motion.scene_buttons = None;
            self.desktop.dirty = true;
            self.m.services = s;
            self.m.checking = false;
            self.dirty = true
        }
        while let Ok(update) = self.workers.rx.try_recv() {
            match update {
                Update::Picked(s) => self.picked(s),
                Update::Icon(id, px) => {
                    if let Some(px) = px {
                        if self.m.prefs.favorites.iter().any(|it| it.path == id)
                            || self.m.prefs.favorites.is_empty()
                        {
                            self.m.motion.scene_buttons = None;
                        }
                        self.desktop.dirty = true;
                        self.m.icons.insert(id, g.bitmap(px.w, px.h, &px.data).ok());
                        self.dirty = true
                    }
                }
                Update::Items(items) => {
                    self.m.motion.scene_buttons = None;
                    self.desktop.dirty = true;
                    self.m.items = items;
                    if self.m.folder.is_empty() {
                        self.m.loading = false;
                        self.m.refilter();
                        self.dirty = true
                    }
                }
                Update::Folder(p, res) if p == self.m.folder => {
                    self.m.loading = false;
                    self.m.results = res.unwrap_or_else(|_| {
                        self.m.issue = "Ordner nicht verfügbar".into();
                        vec![]
                    });
                    self.dirty = true
                }
                Update::Folder(_, _) => {}
                Update::Windows(id, mut w) => {
                    if !self.workspace.accepts(id) {
                        let _ = self.workers.windows.try_send(());
                        continue;
                    }
                    if self.m.replace {
                        // Springende Symbole vermeiden, wenn Windows die Z-Reihenfolge ändert.
                        w.sort_by_key(|(_, win)| {
                            self.m
                                .windows
                                .iter()
                                .position(|(_, old)| old.h == win.h)
                                .unwrap_or(usize::MAX)
                        });
                    }
                    if self.m.windows != w {
                        if let Some(Act::Switch(id)) = self.m.motion.hint.target {
                            if !w.iter().any(|(_, win)| win.h == id) {
                                self.m.motion.hint = Default::default();
                            }
                        }
                        self.m.windows = w;
                        if self.m.page == Page::Windows {
                            self.m.select(0)
                        }
                        if !self.m.collapsed {
                            self.dirty = true
                        }
                    }
                }
                Update::Error(e) => {
                    self.m.startup = None;
                    self.m.notify(&e);
                    self.dirty = true
                }
            }
        }
        if self
            .m
            .toast
            .as_ref()
            .is_some_and(|(_, t)| Instant::now() > *t)
        {
            self.m.toast = None;
            self.dirty = true
        }
        if self.last_check.elapsed() < Duration::from_millis(210) {
            return;
        }
        self.last_check = Instant::now();
        if self.m.replace && !self.m.home {
            self.update_foreground();
        }
        let m = &mut self.m;
        if self.moving_window.is_none()
            && self.last_scan.elapsed()
                > Duration::from_millis(if m.collapsed { 3400 } else { 1050 })
        {
            let _ = self.workers.windows.try_send(());
            self.last_scan = Instant::now()
        }
        if !m.home
            && !m.replace
            && m.page == Page::None
            && m.prefs.switches[4]
            && !m.collapsed
            && m.mouse.0 < 0.
            && self.away.elapsed() > Duration::from_millis(850)
        {
            m.collapsed = true;
            self.dirty = true
        }
        if m.update_clock(Date::now()) {
            self.desktop.dirty = true;
            self.dirty = true;
            m.motion.scene_buttons = None;
        }
        let left = m.timer.left;
        if m.timer.tick() {
            m.notify("Fokuszeit beendet");

            self.dirty = true;
        }
        if left != m.timer.left {
            self.desktop.dirty = true;
            m.motion.scene_buttons = None;
        }
        self.dirty |=
            left != m.timer.left && (m.home || m.collapsed || m.replace || m.page == Page::Focus);
        let Ok(sys) = self.sys.sys.try_lock() else {
            return;
        };
        if sys.rev == m.sys.rev && sys.device == m.sys.device {
            return;
        }
        m.motion.scene_buttons = None;
        let mut next = sys.clone();
        drop(sys);
        if next.tick != m.sys.tick {
            self.desktop.dirty = true;
            m.graph_at = Instant::now();
            for (v, x) in [(&mut m.cpu, next.cpu), (&mut m.ram, next.ram)] {
                v.push(x);
                if v.len() > 36 {
                    v.remove(0);
                }
            }
            self.dirty |= m.page == Page::Stats
                || (m.home && m.dashboard)
                || (m.island > 0.1 && m.live_island())
                || (m.home
                    && m.page == Page::None
                    && m.prefs.switches[3]
                    && (next.ram != m.sys.ram
                        || (next.ram_gb.0 * 10.) as i32 != (m.sys.ram_gb.0 * 10.) as i32));
        }
        if !next.device.is_empty() && !m.sys.device.is_empty() && m.sys.device != next.device {
            m.notify(&format!("Audio   ·   {}", next.device));
            self.dirty = true;
        }
        let art = |s: &system::Sys| {
            s.media
                .as_ref()
                .and_then(|v| v.art.as_ref())
                .map(Arc::as_ptr)
        };
        if art(&next) != art(&m.sys) || m.art.is_none() {
            m.art = next
                .media
                .as_ref()
                .and_then(|v| v.art.as_ref())
                .and_then(|p| g.bitmap(p.w, p.h, &p.data).ok())
        }
        let media = |s: &system::Sys| {
            s.media.as_ref().map(|m| {
                (
                    m.title.clone(),
                    m.artist.clone(),
                    m.playing,
                    m.art.is_some(),
                )
            })
        };
        if self.drag.is_some() {
            next.vol = m.sys.vol
        }
        self.dirty |= matches!(m.page, Page::Center | Page::Mixer | Page::Player)
            || ((m.home || m.collapsed || m.replace) && media(&next) != media(&m.sys))
            || ((m.home || m.replace) && (next.net != m.sys.net || next.muted != m.sys.muted))
            || (m.home && m.dashboard && (next.vol - m.sys.vol).abs() > 0.001);
        m.sys = next
    }
}
