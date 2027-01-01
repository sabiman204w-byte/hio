//! Dauerhafte Ebene über der Windows-Desktopfläche. Eine eigene, nicht
//! aktivierbare Oberfläche bleibt auch unter halb offenen Fenstern sichtbar.
//! Kein Einhängen in Explorer, kein Ändern von Wallpaper oder Desktopsymbolen.
use crate::{
    gfx::{Bmp, DesktopSurface, Gfx},
    motion::Motion,
    native::{self, Bounds},
    state::{Model, Page},
    view::{self, Frame},
};
use std::time::{Duration, Instant};
use windows::{
    core::*,
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
};

struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

fn shell() -> Option<HWND> {
    unsafe {
        let root = GetShellWindow();
        let has_icons = |h| FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok();
        if !root.is_invalid() && has_icons(root) {
            return Some(root);
        }
        // Je nach Explorer-Konfiguration liegen die Icons in einem WorkerW.
        let mut after = None;
        while let Ok(h) = FindWindowExW(None, after, w!("WorkerW"), None) {
            if IsWindowVisible(h).as_bool() && has_icons(h) {
                return Some(h);
            }
            after = Some(h)
        }
        (!root.is_invalid()).then_some(root)
    }
}
fn previous(h: HWND) -> Option<HWND> {
    unsafe { GetWindow(h, GW_HWNDPREV).ok().filter(|w| !w.is_invalid()) }
}
fn topmost(h: HWND) -> bool {
    unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
}
// In die Lücke unmittelbar vor dem Desktop einordnen. Kein fremdes Fenster
// bewegen oder aktivieren. Während eines Explorer-Neustarts unten bleiben.
fn place(h: HWND, b: Bounds, force: bool) -> Result<()> {
    unsafe {
        let root = shell();
        let prev = root.and_then(previous);
        let visible = IsWindowVisible(h).as_bool();
        let minimized = IsIconic(h).as_bool();
        let mut current = RECT::default();
        let correct = GetWindowRect(h, &mut current).is_ok()
            && (current.left, current.top, current.right, current.bottom)
                == (b.x, b.y, b.x + b.w, b.y + b.h);
        if !force
            && correct
            && visible
            && !minimized
            && !topmost(h)
            && (prev == Some(h) || root.is_none())
        {
            return Ok(());
        }
        if minimized {
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        }
        let mut flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW;
        let insert = match prev {
            Some(p) if p == h && !topmost(h) => {
                flags |= SWP_NOZORDER;
                None
            }
            Some(p) if p != h && !topmost(p) => Some(p),
            _ if root.is_some() => Some(HWND_TOP),
            _ => Some(HWND_BOTTOM),
        };
        if SetWindowPos(h, insert, b.x, b.y, b.w, b.h, flags).is_err() {
            // Zwischen Abfrage und Platzierung kann eine App bereits schließen.
            SetWindowPos(h, Some(HWND_BOTTOM), b.x, b.y, b.w, b.h, flags)?;
        }
        if topmost(h) {
            SetWindowPos(
                h,
                Some(HWND_BOTTOM),
                b.x,
                b.y,
                b.w,
                b.h,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            )?;
        }
        Ok(())
    }
}
fn covered(b: Bounds) -> bool {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() || !IsZoomed(h).as_bool() || IsIconic(h).as_bool() {
            return false;
        }
        let mut rect = RECT::default();
        GetWindowRect(h, &mut rect).is_ok()
            && rect.left <= b.x
            && rect.top <= b.y
            && rect.right >= b.x + b.w
            && rect.bottom >= b.y + b.h - (60. * b.scale) as i32
    }
}

pub struct Desktop {
    // Vor dem HWND die Composition-Verbindung lösen.
    surface: Option<DesktopSurface>,
    window: Option<Window>,
    bounds: Option<Bounds>,
    last_check: Option<Instant>,
    covered: bool,
    pub dirty: bool,
    pub mouse: (f32, f32),
    pub frame: Frame,
    motion: Motion,
}
impl Default for Desktop {
    fn default() -> Self {
        Self {
            surface: None,
            window: None,
            bounds: None,
            last_check: None,
            covered: false,
            dirty: true,
            mouse: (-500., -500.),
            frame: Frame::default(),
            motion: Motion::default(),
        }
    }
}
impl Desktop {
    pub fn handle(&self) -> Option<HWND> {
        self.window.as_ref().map(|w| w.0)
    }
    pub fn reset_input(&mut self) {
        self.mouse = (-500., -500.);
        self.frame = Frame::default();
        self.motion = Motion::default();
        self.covered = false;
        self.last_check = None;
        self.dirty = true;
    }
    pub fn release(&mut self) {
        self.surface = None;
        self.motion = Motion::default();
        self.frame = Frame::default();
        self.dirty = true;
    }
    pub fn maintain(&mut self, b: Bounds, force: bool) -> Result<()> {
        let b = Bounds { home: false, ..b };
        if self.bounds != Some(b) {
            self.bounds = Some(b);
            self.release();
        }
        if force
            || self
                .last_check
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(220))
        {
            self.last_check = Some(Instant::now());
            if let Some(h) = self.handle() {
                if unsafe { !IsWindow(Some(h)).as_bool() } {
                    self.release();
                    self.window = None;
                } else if self.surface.is_some() {
                    place(h, b, false)?;
                }
            }
            let hidden = covered(b);
            if self.covered && !hidden {
                self.dirty = true;
            }
            self.covered = hidden;
        }
        Ok(())
    }
    pub fn ready(&self) -> bool {
        self.surface.is_some()
    }
    pub fn needed(&self, m: &Model) -> bool {
        m.replace
            && (self.surface.is_none()
                || (!m.home && !self.covered && (self.dirty || self.frame.animating)))
    }
    pub fn render(&mut self, g: &Gfx, m: &mut Model, wall: &(Bmp, Bmp), dt: f32) -> Result<()> {
        let first = self.surface.is_none();
        self.paint(g, m, wall, dt)?;
        if first {
            place(
                self.handle().ok_or_else(Error::empty)?,
                self.bounds.ok_or_else(Error::empty)?,
                true,
            )?;
        }
        Ok(())
    }
    pub(crate) fn paint(
        &mut self,
        g: &Gfx,
        m: &mut Model,
        wall: &(Bmp, Bmp),
        dt: f32,
    ) -> Result<()> {
        let h = match self.handle() {
            Some(h) => h,
            None => {
                let h = native::desktop_window()?;
                self.window = Some(Window(h));
                h
            }
        };
        let first = self.surface.is_none();
        if first {
            self.surface = Some(g.desktop_surface(h)?);
        }
        let surface = self.surface.as_ref().unwrap();
        let (home, page, mouse, moving, guide) = (m.home, m.page, m.mouse, m.moving, m.guide);
        // Für die erste Darstellung kein Einblenden aus dem leeren Zustand.
        self.motion.entry = 1.;
        let reduced = m.reduce_motion;
        if first {
            m.reduce_motion = true;
        }
        m.home = true;
        m.page = Page::None;
        m.mouse = if home || page != Page::None {
            (-500., -500.)
        } else {
            self.mouse
        };
        if home {
            m.moving = None;
            m.guide = (None, None);
        }
        std::mem::swap(&mut self.motion, &mut m.motion);
        let rendered = g.draw_desktop(surface, || view::background(g, m, wall, dt));
        std::mem::swap(&mut self.motion, &mut m.motion);
        (m.home, m.page, m.mouse, m.moving, m.guide, m.reduce_motion) =
            (home, page, mouse, moving, guide, reduced);
        self.frame = rendered?;
        self.dirty = false;

        Ok(())
    }
}
// Echte zweite Swapchain im unsichtbaren Fenster. Alle Eingaben bleiben
// im Testmodell, ohne den Fokus oder die Reihenfolge offener Apps zu ändern.
pub fn exercise(app: &mut crate::Controller, g: &Gfx, wall: &(Bmp, Bmp)) -> Result<()> {
    use crate::{
        native::Event,
        state::{Act, TILES},
    };
    app.m.replace = true;
    app.act(Act::Hide);
    app.desktop.maintain(native::bounds(&app.m), true)?;
    app.desktop.paint(g, &mut app.m, wall, 0.01)?;
    let h = app.desktop.handle().ok_or_else(Error::empty)?;
    let frame = &app.desktop.frame;
    if frame.tiles.len() != TILES
        || !frame.regions.is_empty()
        || app.m.home
        || app.m.page != Page::None
        || topmost(h)
        || unsafe {
            IsWindowVisible(h).as_bool()
                || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 == 0
        }
    {
        return Err(Error::new(
            E_FAIL,
            "Desktop-Ebene oder Eingaberegion fehlerhaft",
        ));
    }
    let add = frame
        .hits
        .iter()
        .rev()
        .find(|(_, a)| *a == Act::Show(Page::Library))
        .ok_or_else(Error::empty)?
        .0;
    let (x, y) = ((add.cx() * g.scale) as i32, (add.cy() * g.scale) as i32);
    app.desktop_event(Event::Down(x, y), g.scale);
    app.desktop_event(Event::Up(x, y), g.scale);
    if app.m.page != Page::Library || app.m.home || app.m.motion.origin.is_none() {
        return Err(Error::new(
            E_FAIL,
            "Desktop-Klick öffnet das falsche Fenster",
        ));
    }
    for i in 0..32 {
        if i % 4 == 0 {
            app.act(Act::Home)
        }
        if i % 4 == 1 {
            app.event(Event::Blur, g.scale)
        }
        if i % 4 == 2 {
            app.act(Act::Show(Page::Center))
        }
        if i % 4 == 3 {
            app.act(Act::Hide)
        }
        let state = (app.m.home, app.m.page, app.m.mouse);
        app.desktop.paint(g, &mut app.m, wall, 0.01)?;
        g.begin()?;
        app.frame = view::draw(g, &mut app.m, wall, 0.01);
        g.end(&app.frame.glass)?;
        if state != (app.m.home, app.m.page, app.m.mouse)
            || app.desktop.handle() != Some(h)
            || app.desktop.frame.tiles.len() != TILES
            || !app.m.home && !app.frame.tiles.is_empty()
        {
            return Err(Error::new(E_FAIL, "Desktop beim Fensterwechsel verloren"));
        }
    }
    // A real frame from the previous desktop may still be animating while
    // a mouse button is down. Its eventual release must do nothing.
    for i in 0..24 {
        app.act(Act::Home);
        if i % 2 == 0 {
            app.act(Act::Show(Page::Windows));
        }
        g.begin()?;
        app.frame = view::draw(g, &mut app.m, wall, 0.01);
        g.end(&app.frame.glass)?;
        app.pressed = Some(Act::Quit);
        app.m.motion.hint.target = Some(Act::Switch(1));
        app.m.moving = Some(0);
        app.m.mouse = (222., 111.);
        app.desktop.mouse = (221., 131.);
        app.reset_workspace();
        app.event(Event::Up(222, 111), g.scale);
        app.event(Event::Text('a' as u16), g.scale);
        if app.m.home
            || app.m.page != Page::None
            || app.focus
            || app.quit
            || app.pressed.is_some()
            || app.m.moving.is_some()
            || app.m.motion.hint.target.is_some()
            || !app.frame.hits.is_empty()
            || !app.desktop.frame.hits.is_empty()
            || app.desktop.handle() != Some(h)
            || !app.m.replace
        {
            return Err(Error::new(E_FAIL, "Alte Eingaben nach Desktopwechsel"));
        }
        app.desktop.paint(g, &mut app.m, wall, 0.01)?;
        if app.desktop.frame.tiles.len() != TILES {
            return Err(Error::new(E_FAIL, "Widgets nach Desktopwechsel"));
        }
    }
    for _ in 0..24 {
        app.event(Event::ToggleHome, g.scale);
        if !app.m.home || !app.focus {
            return Err(Error::new(E_FAIL, "Dashboard bekommt keinen Fokus"));
        }
        app.event(Event::ToggleHome, g.scale);
        if app.m.home || app.focus || !app.m.replace || app.desktop.handle() != Some(h) {
            return Err(Error::new(
                E_FAIL,
                "Wechsel aus dem Dashboard fehlgeschlagen",
            ));
        }
    }
    app.workspace_changed = false;
    // The tray affordance must never release the wallpaper, even when
    // Explorer is asked to show its notification area again and again.
    app.act(Act::Hide);
    let bounds = native::bounds(&app.m);
    for _ in 0..16 {
        app.act(Act::Tray);
        if app.m.wants_guard(Instant::now())
            || !app.m.replace
            || app.desktop.handle() != Some(h)
            || native::bounds(&app.m) != bounds
        {
            return Err(Error::new(
                E_FAIL,
                "Windows-Leiste hat den Desktop freigegeben",
            ));
        }
        app.act(Act::Tray);
        if !app.m.wants_guard(Instant::now()) || app.desktop.handle() != Some(h) {
            return Err(Error::new(
                E_FAIL,
                "Rückkehr zur Luma-Leiste fehlgeschlagen",
            ));
        }
    }
    app.m.toast = None;
    app.desktop.covered = true;
    app.desktop.dirty = true;
    if app.desktop.needed(&app.m) {
        return Err(Error::new(E_FAIL, "Verdeckter Desktop zeichnet weiter"));
    }
    app.desktop = Desktop::default();
    if unsafe { IsWindow(Some(h)).as_bool() } {
        return Err(Error::new(E_FAIL, "Desktop blieb beim Beenden bestehen"));
    }
    app.m.motion = Default::default();
    app.m.ripple = None;
    Ok(())
}
pub fn report() -> String {
    unsafe {
        let Ok(h) = FindWindowW(native::DESKTOP, None) else {
            return "Desktop active=false".into();
        };
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        let anchored = shell().is_some_and(|s| previous(s) == Some(h));
        let current = crate::workspace::active(crate::workspace::manager().as_ref(), h);
        let fg = GetForegroundWindow();
        let mut above = false;
        let mut cur = previous(h);
        for _ in 0..4096 {
            let Some(w) = cur else { break };
            if w == fg {
                above = true;
                break;
            }
            cur = previous(w);
        }
        format!(
            "Desktop active={} anchored={} topmost={} foreground_above={} size={}x{} desktop_current={current}",
            current && IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool(),
            anchored,
            topmost(h),
            above,
            r.right - r.left,
            r.bottom - r.top
        )
    }
}
