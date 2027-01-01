//! Windows may still report visible HWNDs during a virtual desktop transition.
//! Keep identity local. Never switch desktops or move a third-party window.
use crate::apps;
use std::time::{Duration, Instant};
use windows::{
    core::{w, GUID},
    Win32::{
        Foundation::*,
        Graphics::Dwm::*,
        System::{Com::*, Registry::*},
        UI::{
            Shell::{IVirtualDesktopManager, VirtualDesktopManager},
            WindowsAndMessaging::*,
        },
    },
};

pub type Id = Option<GUID>;

// The shell's read-only hint covers empty desktops, where there is no application
// to ask for a GUID. Actual eligibility comes from the desktop manager and DWM.
pub fn current() -> Id {
    let mut id = GUID::zeroed();
    let mut len = size_of::<GUID>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops"),
            w!("CurrentVirtualDesktop"),
            RRF_RT_REG_BINARY,
            None,
            Some(&mut id as *mut _ as _),
            Some(&mut len),
        )
    };
    (status == ERROR_SUCCESS && len as usize == size_of::<GUID>() && id != GUID::zeroed())
        .then_some(id)
}

pub fn manager() -> Option<IVirtualDesktopManager> {
    unsafe { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL).ok() }
}

pub fn active(api: Option<&IVirtualDesktopManager>, h: HWND) -> bool {
    let mut flags = 0u32;
    unsafe {
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut flags as *mut _ as _, 4);
        flags == 0
            && api
                .and_then(|m| m.IsWindowOnCurrentVirtualDesktop(h).ok())
                .is_none_or(|b| b.as_bool())
    }
}

// If the shell assigned an actual virtual desktop to a Luma window, rejoin
// the active desktop. Unassigned tool windows normally span all workspaces.
pub fn follow(h: HWND, desktop: Id) {
    if h.is_invalid() || apps::owner(h) != std::process::id() {
        return;
    }
    let Some(target) = desktop else { return };
    let Some(api) = manager() else { return };
    unsafe {
        if api
            .IsWindowOnCurrentVirtualDesktop(h)
            .is_ok_and(|b| !b.as_bool())
            && api.GetWindowDesktopId(h).is_ok_and(|id| id != target)
            && current() == Some(target)
        {
            let _ = api.MoveWindowToDesktop(h, &target);
        }
    }
}

pub struct Monitor {
    pub id: Id,
    checked: Instant,
    settle: Option<Instant>,
}
impl Default for Monitor {
    fn default() -> Self {
        Self {
            id: current(),
            checked: Instant::now(),
            settle: None,
        }
    }
}
impl Monitor {
    pub fn poll(&mut self, force: bool) -> bool {
        if !force && self.checked.elapsed() < Duration::from_millis(125) {
            return false;
        }
        self.checked = Instant::now();
        self.observe(current())
    }
    fn observe(&mut self, id: Id) -> bool {
        let Some(id) = id else { return false };
        let changed = self.id.is_some_and(|last| last != id);
        self.id = Some(id);
        if changed {
            self.settle = Some(Instant::now() + Duration::from_millis(340))
        }
        changed
    }
    pub fn settled(&mut self) -> bool {
        if self.settle.is_some_and(|t| Instant::now() >= t) {
            self.settle = None;
            true
        } else {
            false
        }
    }
    pub fn accepts(&self, other: Id) -> bool {
        self.id.is_none() || other.is_none() || self.id == other
    }
}

// Save the exact app before Luma takes focus. Windows may reuse handles.
// A passive dock must not send keyboard focus to a minimized or hidden app.
#[derive(Clone, Copy)]
pub struct ReturnTarget {
    id: isize,
    pid: u32,
    desktop: Id,
}
impl ReturnTarget {
    pub fn capture(host: HWND, desktop: Id) -> Option<Self> {
        let h = unsafe { GetForegroundWindow() };
        let pid = apps::owner(h);
        if h.is_invalid() || h == host || pid == 0 || pid == std::process::id() {
            return None;
        }
        Some(Self {
            id: h.0 as isize,
            pid,
            desktop,
        })
    }
    pub fn restore(self, host: HWND) {
        let h = apps::hw(self.id);
        unsafe {
            if GetForegroundWindow() != host
                || !IsWindowVisible(h).as_bool()
                || IsIconic(h).as_bool()
                || apps::owner(h) != self.pid
                || current() != self.desktop
                || !active(manager().as_ref(), h)
                || GetForegroundWindow() != host
            {
                return;
            }
            let _ = SetForegroundWindow(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rapid_switch_ignores_stale_scans_and_missing_samples() {
        let a = Some(GUID::from_u128(1));
        let b = Some(GUID::from_u128(2));
        let mut m = Monitor {
            id: a,
            ..Default::default()
        };
        assert!(!m.observe(None));
        assert!(m.observe(b));
        assert!(!m.accepts(a));
        assert!(m.accepts(b));
        assert!(!m.observe(b));
        assert!(!m.observe(None));
        assert!(m.observe(a));
        assert!(!m.accepts(b));
        assert!(m.accepts(a));
        m.settle = Some(Instant::now());
        assert!(m.settled());
        assert!(!m.settled());
    }
    #[test]
    fn no_registry_dependency_for_window_filter() {
        let mut m = Monitor {
            id: None,
            ..Default::default()
        };
        assert!(m.accepts(None));
        assert!(!m.observe(Some(GUID::from_u128(1))));
    }
}

// Explicit opt-in integration test. Only move our own disposable test window.
// Neither switch the active workspace nor manipulate any existing window.
#[cfg(test)]
mod integration {
    use super::*;
    struct Probe(HWND);
    impl Drop for Probe {
        fn drop(&mut self) {
            unsafe {
                let _ = DestroyWindow(self.0);
            }
        }
    }
    fn wait_for(mut condition: impl FnMut() -> bool) -> bool {
        let start = Instant::now();
        loop {
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
            }
            if condition() {
                return true;
            }
            if start.elapsed() > Duration::from_secs(2) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    #[test]
    #[ignore = "requires two virtual desktops"]
    fn own_window_across_two_desktops() {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            let api = manager().expect("Windows desktop manager");
            let here = current().expect("Current desktop");
            let mut ids = [GUID::zeroed(); 256];
            let mut len = size_of_val(&ids) as u32;
            let status = RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops"),
                w!("VirtualDesktopIDs"),
                RRF_RT_REG_BINARY,
                None,
                Some(ids.as_mut_ptr().cast()),
                Some(&mut len),
            );
            assert_eq!(status, ERROR_SUCCESS);
            let there = ids
                .iter()
                .copied()
                .find(|g| *g != here && *g != GUID::zeroed())
                .expect("Second desktop");
            let probe = Probe(
                CreateWindowExW(
                    WS_EX_APPWINDOW | WS_EX_NOACTIVATE,
                    w!("STATIC"),
                    w!("Luma Workspace Probe"),
                    WS_POPUP | WS_VISIBLE,
                    -30000,
                    -30000,
                    2,
                    2,
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap(),
            );
            let h = probe.0;
            assert_eq!(apps::owner(h), std::process::id());
            assert!(wait_for(|| api.GetWindowDesktopId(h).ok() == Some(here)));
            let win = apps::Win {
                h: h.0 as isize,
                pid: std::process::id(),
                title: "test".into(),
                maximized: false,
                min: false,
            };
            assert!(apps::available(&win));
            for _ in 0..3 {
                assert_eq!(current(), Some(here));
                api.MoveWindowToDesktop(h, &there).unwrap();
                assert!(wait_for(
                    || api.GetWindowDesktopId(h).ok() == Some(there) && !active(Some(&api), h)
                ));
                assert!(!apps::available(&win));
                assert_eq!(current(), Some(here));
                follow(h, Some(here));
                assert!(wait_for(
                    || api.GetWindowDesktopId(h).ok() == Some(here) && active(Some(&api), h)
                ));
                assert!(apps::available(&win));
            }
            assert_eq!(current(), Some(here));
            drop(probe);
            drop(api);
            CoUninitialize();
        }
    }
}
