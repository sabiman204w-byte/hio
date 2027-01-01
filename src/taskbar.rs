//! Windows-Taskleiste nur für die Lebensdauer von Luma ausblenden.
//! Weder Explorer noch dessen persistenter Auto-Hide-Zustand werden verändert.
//! Der zweite Prozess wartet auf das Ende des UI-Prozesses und auf Lebenszeichen.
use std::{
    os::windows::process::CommandExt,
    process::{Child, Command},
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::Threading::*,
        UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
    },
};

fn tray() -> Option<HWND> {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None).ok() }
}
fn visible(h: HWND) -> bool {
    unsafe { IsWindowVisible(h).as_bool() }
}
pub fn restore() {
    if let Some(h) = tray().filter(|h| !visible(*h)) {
        unsafe {
            let _ = ShowWindowAsync(h, SW_SHOWNOACTIVATE);
        }
    }
}
fn bar_data(h: HWND) -> APPBARDATA {
    APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: h,
        ..Default::default()
    }
}
pub fn work_bottom() -> i32 {
    let mut r = RECT::default();
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut r as *mut _ as _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    r.bottom
}
pub fn report() -> String {
    let h = tray().unwrap_or_default();
    unsafe {
        let mut data = bar_data(h);
        let state = SHAppBarMessage(ABM_GETSTATE, &mut data);
        let mut r = RECT::default();
        let _ = GetWindowRect(h, &mut r);
        let front = FindWindowW(crate::native::CLASS, None).unwrap_or_default();
        let mut rect = RECT::default();
        let _ = GetWindowRect(front, &mut rect);
        let current = !front.is_invalid()
            && crate::workspace::active(crate::workspace::manager().as_ref(), front);
        let capture_key =
            !front.is_invalid() && !GetPropW(front, crate::native::CAPTURE_KEY).is_invalid();
        let (snip, print) = crate::native::capture_keys::status(front);
        format!("Explorer visible={} state={} tray={:?} screen={}x{} dpi={} work={} Luma visible={} rect={:?} dock_current={current} capture_hotkey={capture_key} snip_hotkey={snip} print_screen={print} {}",visible(h),state,r,GetSystemMetrics(SM_CXSCREEN),GetSystemMetrics(SM_CYSCREEN),GetDpiForSystem(),work_bottom(),visible(front),rect,crate::ground::report())
    }
}
struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
struct Signals {
    ready: Handle,
    pulse: Handle,
    stop: Handle,
}
impl Signals {
    fn connect(id: &str, create: bool) -> Result<Self> {
        let signal = |name: &str| unsafe {
            let tag = HSTRING::from(format!("Local\\Luma.Taskbar.{id}.{name}"));
            if create {
                CreateEventW(None, false, false, &tag)
            } else {
                OpenEventW(
                    EVENT_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE,
                    false,
                    &tag,
                )
            }
            .map(Handle)
        };
        Ok(Self {
            ready: signal("ready")?,
            pulse: signal("alive")?,
            stop: signal("stop")?,
        })
    }
}
pub fn guard(id: &str) -> Result<()> {
    let pid = id
        .split('-')
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .ok_or_else(Error::empty)?;
    let signals = Signals::connect(id, false)?;
    let owner = Handle(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid)? });
    let waits = [owner.0, signals.stop.0, signals.pulse.0];
    // Erst nach dem ersten Lebenszeichen darf die Leiste verändert werden.
    unsafe { SetEvent(signals.ready.0)? }
    let mut missed = 0u32;
    if unsafe { WaitForMultipleObjects(&waits, false, 4000) }.0 != 2 {
        return Ok(());
    }
    loop {
        if let Some(h) = tray().filter(|h| visible(*h)) {
            unsafe {
                let _ = ShowWindowAsync(h, SW_HIDE);
            }
        }
        match unsafe { WaitForMultipleObjects(&waits, false, 350) } {
            // Windows 11 lässt diese Wartezeit im Ruhezustand stehen. Die
            // Aufwachzeit zählt daher nicht als ausbleibendes Lebenszeichen.
            WAIT_TIMEOUT if missed < 22 => missed += 1,
            WAIT_EVENT(2) => missed = 0,
            _ => break,
        }
    }
    restore();
    Ok(())
}

// Explorer behält seinen Arbeitsbereich im normalen Modus. Nur wenn dieser
// fehlt (z.B. automatisches Ausblenden), reservieren wir einen eigenen Streifen.
struct Reservation(HWND);
impl Reservation {
    fn new() -> Result<Self> {
        unsafe {
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("STATIC"),
                None,
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )?;
            let mut d = bar_data(h);
            d.uCallbackMessage = WM_APP + 130;
            if SHAppBarMessage(ABM_NEW, &mut d) == 0 {
                let _ = DestroyWindow(h);
                return Err(Error::new(E_FAIL, "AppBar"));
            }
            let me = Self(h);
            let bottom = GetSystemMetrics(SM_CYSCREEN);
            let height = (GetDpiForSystem() / 2) as i32;
            d.rc = RECT {
                left: 0,
                top: bottom - height,
                right: GetSystemMetrics(SM_CXSCREEN),
                bottom,
            };
            d.uEdge = ABE_BOTTOM;
            SHAppBarMessage(ABM_QUERYPOS, &mut d);
            d.rc.top = d.rc.bottom - height;
            if SHAppBarMessage(ABM_SETPOS, &mut d) == 0 {
                return Err(Error::new(E_FAIL, "AppBar-Position"));
            }
            let q = d.rc;
            SetWindowPos(
                h,
                None,
                q.left,
                q.top,
                q.right - q.left,
                q.bottom - q.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )?;
            Ok(me)
        }
    }
}
impl Drop for Reservation {
    fn drop(&mut self) {
        unsafe {
            SHAppBarMessage(ABM_REMOVE, &mut bar_data(self.0));
            let _ = DestroyWindow(self.0);
        }
    }
}
pub struct Replacement {
    child: Child,
    signals: Signals,
    last: Instant,
    space: Option<Reservation>,
    screen: (i32, i32, u32),
    armed: bool,
    started: Instant,
}
impl Replacement {
    pub fn start() -> Result<Self> {
        let Some(_h) = tray().filter(|h| visible(*h)) else {
            return Err(Error::new(E_FAIL, "Windows-Leiste ausgeblendet"));
        };
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let id = format!("{}-{unique}", std::process::id());
        let signals = Signals::connect(&id, true)?;
        let child = Command::new(std::env::current_exe().map_err(|_| Error::empty())?)
            .args(["--taskbar-guard", &id])
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()
            .map_err(|_| Error::empty())?;
        let me = Self {
            child,
            signals,
            last: Instant::now(),
            space: None,
            screen: (0, 0, 0),
            armed: false,
            started: Instant::now(),
        };
        Ok(me)
    }
    fn reserve(&mut self) -> Result<()> {
        let now = unsafe {
            (
                GetSystemMetrics(SM_CXSCREEN),
                GetSystemMetrics(SM_CYSCREEN),
                GetDpiForSystem(),
            )
        };
        if self.screen != now {
            self.space = None;
            self.screen = now;
        }
        let bottom = work_bottom();
        if bottom > 0 && now.1 - bottom < (now.2 as i32 * 36 / 96) {
            self.space = None;
            self.space = Some(Reservation::new()?);
        }
        Ok(())
    }
    fn update(&mut self) -> bool {
        if !self.armed {
            if !matches!(self.child.try_wait(), Ok(None)) {
                return false;
            }
            // Nie den Fenster-Thread auf den Start des Wächters warten lassen.
            match unsafe { WaitForSingleObject(self.signals.ready.0, 0) } {
                WAIT_OBJECT_0 => self.armed = true,
                WAIT_TIMEOUT => return self.last.elapsed() < Duration::from_secs(4),
                _ => return false,
            }
        } else if self.last.elapsed() < Duration::from_millis(850) {
            return true;
        }
        self.last = Instant::now();
        if !matches!(self.child.try_wait(), Ok(None))
            || unsafe { SetEvent(self.signals.pulse.0) }.is_err()
        {
            return false;
        }
        // Explorer kann beim Neuaufbau für mehrere Sekunden fehlen. Der
        // Wächter sucht die Leiste selbst und hält seine Sicherung aktiv.
        if tray().is_none() {
            self.space = None;
            return true;
        }
        self.reserve().is_ok()
    }
}
impl Drop for Replacement {
    fn drop(&mut self) {
        self.space = None;
        unsafe {
            let _ = SetEvent(self.signals.stop.0);
        }
        let start = Instant::now();
        while matches!(self.child.try_wait(), Ok(None))
            && start.elapsed() < Duration::from_millis(700)
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        restore()
    }
}

// Die Lebensdauer des Taskleistenwächters ist unabhängig von der Desktopfläche.
// Ein Ausfall gibt die Systemleiste frei, lässt die Widgets aber bestehen.
#[derive(Default)]
pub struct Supervisor {
    guard: Option<Replacement>,
    retry: Option<Instant>,
    failures: u8,
}
impl Supervisor {
    pub fn update(&mut self, requested: bool, ready: bool) -> bool {
        if !requested {
            *self = Self::default();
            return false;
        }
        let now = Instant::now();
        if let Some(guard) = &mut self.guard {
            if guard.update() {
                if guard.armed && guard.started.elapsed() >= Duration::from_secs(8) {
                    self.failures = 0;
                }
                return guard.armed;
            }
            self.guard = None;
            self.failed(now);
        }
        if ready && self.retry.is_none_or(|t| now >= t) {
            match Replacement::start() {
                Ok(next) => {
                    self.guard = Some(next);
                    self.retry = None;
                }
                Err(_) => self.failed(now),
            }
        }
        false
    }
    fn failed(&mut self, now: Instant) {
        self.failures = self.failures.saturating_add(1);
        self.retry = Some(now + retry_delay(self.failures));
    }
}
fn retry_delay(failures: u8) -> Duration {
    Duration::from_millis(500u64 << failures.saturating_sub(1).min(4))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recovery_is_bounded_and_cancelable() {
        let mut s = Supervisor::default();
        for n in 1..=64 {
            s.failed(Instant::now());
            assert!(s.retry.is_some());
            assert_eq!(
                retry_delay(n).as_millis(),
                [500, 1000, 2000, 4000, 8000][(n as usize - 1).min(4)]
            );
        }
        assert!(!s.update(false, true));
        assert!(s.retry.is_none());
        assert_eq!(s.failures, 0);
        assert!(!s.update(true, false));
        assert!(s.guard.is_none());
    }
}
