//! Opt-in window cosmetics and actions for top-level windows listed in Luma.
//! Keep the application's hit testing, window region and native drag loop intact.
use crate::{
    apps::{self, Ident, Win},
    native, workspace,
};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};

fn monitor(h: HWND) -> Option<MONITORINFO> {
    let mut m = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m)
            .as_bool()
            .then_some(m)
    }
}
fn eligible(h: HWND) -> bool {
    unsafe {
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        if ex & (WS_EX_LAYERED.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0 | WS_EX_TRANSPARENT.0)
            != 0
            || IsZoomed(h).as_bool()
            || GetWindowLongW(h, GWL_STYLE) as u32 & WS_CHILD.0 != 0
        {
            return false;
        }
        let (Some(b), Some(m)) = (native::frame(h), monitor(h)) else {
            return false;
        };
        let r = m.rcMonitor;
        b.right - b.left >= 96
            && b.bottom - b.top >= 64
            && !(b.left <= r.left && b.top <= r.top && b.right >= r.right && b.bottom >= r.bottom)
    }
}
fn preference(h: HWND) -> Option<DWM_WINDOW_CORNER_PREFERENCE> {
    let mut p = DWMWCP_DEFAULT;
    unsafe {
        DwmGetWindowAttribute(
            h,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &mut p as *mut _ as _,
            size_of_val(&p) as u32,
        )
        .ok()?
    }
    Some(p)
}
fn apply(h: HWND, p: DWM_WINDOW_CORNER_PREFERENCE) -> bool {
    unsafe {
        DwmSetWindowAttribute(
            h,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &p as *const _ as _,
            size_of_val(&p) as u32,
        )
        .is_ok()
    }
}

#[derive(Default)]
pub struct Corners {
    original: HashMap<(isize, u32), DWM_WINDOW_CORNER_PREFERENCE>,
    retry: HashMap<(isize, u32), Instant>,
    checked: Option<Instant>,
}
impl Corners {
    pub fn sync(&mut self, windows: &[(Ident, Win)], enabled: bool, busy: bool) {
        if !enabled {
            self.restore();
            return;
        }
        if busy
            || self
                .checked
                .is_some_and(|t| t.elapsed() < Duration::from_millis(650))
        {
            return;
        }
        let now = Instant::now();
        self.checked = Some(now);
        self.original
            .retain(|&(id, pid), _| apps::owner(apps::hw(id)) == pid);
        self.retry.retain(|_, deadline| *deadline > now);
        for (_, w) in windows {
            let key = (w.h, w.pid);
            let h = apps::hw(w.h);
            if w.min
                || w.maximized
                || w.pid == 0
                || self.retry.contains_key(&key)
                || apps::owner(h) != w.pid
                || !eligible(h)
            {
                continue;
            }
            if let Some(old) = preference(h) {
                if old == DWMWCP_ROUND {
                    continue;
                }
                if apply(h, DWMWCP_ROUND) {
                    // If the app itself changed styles in the interim, restore its latest choice.
                    self.original.insert(key, old);
                    self.retry.insert(key, now + Duration::from_secs(3));
                    continue;
                }
            }
            self.retry.insert(key, now + Duration::from_secs(30));
        }
    }
    fn restore(&mut self) {
        for ((id, pid), old) in self.original.drain() {
            let h = apps::hw(id);
            if apps::owner(h) == pid && preference(h) == Some(DWMWCP_ROUND) {
                apply(h, old);
            }
        }
        self.retry.clear();
        self.checked = None;
    }
}
impl Drop for Corners {
    fn drop(&mut self) {
        self.restore()
    }
}

// rcWork reserves the dock. Account for invisible resize grips so the *visible*
// frame lines up with its neighbour, including monitors left of the primary.
fn target(work: RECT, outer: RECT, visible: RECT, right: bool, gap: i32) -> RECT {
    let mid = work.left + (work.right - work.left) / 2;
    let left = if right {
        mid + gap - gap / 2
    } else {
        work.left + gap
    };
    let edge = if right {
        work.right - gap
    } else {
        mid - gap / 2
    };
    RECT {
        left: left + (outer.left - visible.left),
        top: work.top + gap + (outer.top - visible.top),
        right: edge + (outer.right - visible.right),
        bottom: work.bottom - gap + (outer.bottom - visible.bottom),
    }
}
fn tween(from: RECT, to: RECT, t: f32) -> RECT {
    let f = crate::gfx::smooth(t.clamp(0., 1.));
    let mix = |a: i32, b: i32| a + ((b - a) as f32 * f).round() as i32;
    RECT {
        left: mix(from.left, to.left),
        right: mix(from.right, to.right),
        top: mix(from.top, to.top),
        bottom: mix(from.bottom, to.bottom),
    }
}
fn place(h: HWND, pos: RECT) -> bool {
    unsafe {
        SetWindowPos(
            h,
            None,
            pos.left,
            pos.top,
            pos.right - pos.left,
            pos.bottom - pos.top,
            SWP_ASYNCWINDOWPOS | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOACTIVATE,
        )
        .is_ok()
    }
}
struct Path {
    start: Instant,
    from: RECT,
    to: RECT,
    observed: RECT,
    pending: bool,
}
pub struct Slide {
    id: isize,
    pid: u32,
    right: bool,
    spaced: bool,
    animate: bool,
    requested: Instant,
    restore: bool,
    path: Option<Path>,
    desktop: workspace::Id,
}
impl Slide {
    pub fn begin(w: &Win, right: bool, spaced: bool, animate: bool) -> Self {
        let h = apps::hw(w.h);
        let restore = unsafe { IsZoomed(h).as_bool() || IsIconic(h).as_bool() };
        if restore {
            unsafe {
                let _ = ShowWindowAsync(h, SW_RESTORE);
            }
        }
        apps::activate(w.h);
        Self {
            id: w.h,
            pid: w.pid,
            right,
            spaced,
            animate,
            requested: Instant::now(),
            restore,
            path: None,
            desktop: workspace::current(),
        }
    }
    /// At most one unacknowledged intermediate resize. An unresponsive app
    /// should never accumulate a queue of animation frames.
    pub fn advance(&mut self) -> bool {
        let h = apps::hw(self.id);
        if apps::owner(h) != self.pid || self.desktop != workspace::current() {
            return false;
        }
        unsafe {
            if !IsWindowVisible(h).as_bool() {
                return false;
            }
            if IsIconic(h).as_bool() || IsZoomed(h).as_bool() {
                return self.restore && self.requested.elapsed() < Duration::from_millis(650);
            }
            let mut r = RECT::default();
            if GetWindowRect(h, &mut r).is_err() {
                return false;
            }
            let Some(frame) = native::frame(h) else {
                return false;
            };
            if self.path.is_none() {
                let Some(m) = monitor(h) else { return false };
                let gap = if self.spaced {
                    (GetDpiForWindow(h).max(96) as f32 / 12.).round() as i32
                } else {
                    0
                };
                let to = target(m.rcWork, r, frame, self.right, gap);
                if r == to || to.left >= to.right || to.top >= to.bottom {
                    return false;
                }
                self.path = Some(Path {
                    start: Instant::now(),
                    from: r,
                    to,
                    observed: r,
                    pending: false,
                });
                self.restore = false;
            }
            let path = self.path.as_mut().unwrap();
            let t = if self.animate {
                path.start.elapsed().as_secs_f32() / 0.185
            } else {
                1.
            };
            if t < 1. && path.pending && r == path.observed {
                return true;
            }
            let pos = tween(path.from, path.to, t);
            if r == pos {
                return t < 1.;
            }
            path.observed = r;
            path.pending = true;
            place(h, pos) && t < 1.
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hidden_window_style_is_reversible() -> windows::core::Result<()> {
        use windows::core::w;
        unsafe {
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("STATIC"),
                w!("Luma style test"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                620,
                450,
                None,
                None,
                None,
                None,
            )?;
            let key = (h.0 as isize, apps::owner(h));
            let old = preference(h).unwrap();
            let mut styles = Corners::default();
            styles.original.insert(key, old);
            assert!(apply(h, DWMWCP_ROUND));
            assert_eq!(preference(h), Some(DWMWCP_ROUND));
            styles.sync(&[], false, false);
            assert_eq!(preference(h), Some(old));
            styles.original.insert(key, old);
            assert!(apply(h, DWMWCP_ROUNDSMALL));
            drop(styles);
            assert_eq!(preference(h), Some(DWMWCP_ROUNDSMALL));
            let mut r = RECT::default();
            GetWindowRect(h, &mut r)?;
            let dest = RECT {
                left: 210,
                top: 60,
                right: 1040,
                bottom: 730,
            };
            for i in 1..=20 {
                assert!(place(h, tween(r, dest, i as f32 / 20.)));
            }
            GetWindowRect(h, &mut r)?;
            assert_eq!(r, dest);
            assert!(!IsWindowVisible(h).as_bool());
            DestroyWindow(h)?;
        }
        Ok(())
    }
    #[test]
    fn visible_halves_fit_an_odd_secondary_monitor() {
        let work = RECT {
            left: -1921,
            top: -45,
            right: 0,
            bottom: 1007,
        };
        let outer = RECT {
            left: 42,
            top: 21,
            right: 882,
            bottom: 605,
        };
        let frame = RECT {
            left: 50,
            top: 21,
            right: 874,
            bottom: 597,
        };
        let a = target(work, outer, frame, false, 16);
        let b = target(work, outer, frame, true, 16);
        assert_eq!(a.left + 8, work.left + 16);
        assert_eq!(b.right - 8, work.right - 16);
        assert_eq!((b.left + 8) - (a.right - 8), 16);
        assert_eq!(b.bottom - 8, work.bottom - 16);
        assert_eq!(a.top, work.top + 16);
        assert_eq!(
            target(work, outer, outer, false, 0).right,
            target(work, outer, outer, true, 0).left
        );
    }
    #[test]
    fn no_overshoot_and_exact_destination() {
        let a = RECT {
            left: -1350,
            top: 133,
            right: 175,
            bottom: 890,
        };
        let b = RECT {
            left: 8,
            top: 8,
            right: 708,
            bottom: 1016,
        };
        assert_eq!(tween(a, b, 0.), a);
        for i in 0..100 {
            let t = i as f32 * 0.01;
            let (x, y) = (tween(a, b, t), tween(a, b, t + 0.01));
            assert!(x.left <= y.left && y.left <= b.left && y.bottom >= x.bottom && y.top <= x.top);
        }
        assert_eq!(tween(a, b, 1.3), b);
    }
}
