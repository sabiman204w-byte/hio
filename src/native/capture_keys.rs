//! Session-scoped replacements for the two Windows screenshot shortcuts.
//! Windows may reserve Win+Shift+S. For Print Screen, RegisterHotKey
//! alone can lose priority when another application is in the foreground.
use std::{cell::Cell, sync::mpsc, thread};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const STATE: PCWSTR = w!("Luma.Capture.Shortcuts");
const SNIP: u8 = 1;
const PRINT: u8 = 2;
const BOTH: u8 = SNIP | PRINT;
const SNIP_ID: i32 = 7;
const PRINT_ID: i32 = 8;

#[derive(Clone, Copy, Default)]
struct Router {
    fallback: u8,
    held: u8,
}
#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Pass,
    Trigger,
    Consume,
}
impl Router {
    fn route(&mut self, vk: u32, up: bool, down: impl Fn(VIRTUAL_KEY) -> bool) -> Decision {
        let bit = match vk {
            k if k == u32::from(VK_S.0) => SNIP,
            k if k == u32::from(VK_SNAPSHOT.0) => PRINT,
            _ => return Decision::Pass,
        };
        if self.fallback & bit == 0 {
            return Decision::Pass;
        }
        if self.held & bit != 0 {
            if up {
                self.held &= !bit;
            }
            return Decision::Consume;
        }
        if up {
            return Decision::Pass;
        }
        // Read only the previously pressed modifiers, not the current key.
        let win = down(VK_LWIN) || down(VK_RWIN);
        if win != (bit == SNIP)
            || down(VK_SHIFT) != (bit == SNIP)
            || down(VK_CONTROL)
            || down(VK_MENU)
        {
            return Decision::Pass;
        }
        self.held |= bit;
        Decision::Trigger
    }
}
thread_local! {
    static TARGET: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static ROUTE: Cell<Router> = const { Cell::new(Router { fallback: 0, held: 0 }) };
}

fn forward(key: u32, up: bool, down: impl Fn(VIRTUAL_KEY) -> bool) -> bool {
    if key != u32::from(VK_S.0) && key != u32::from(VK_SNAPSHOT.0) {
        return false;
    }
    let mut router = ROUTE.get();
    match router.route(key, up, down) {
        Decision::Pass => return false,
        Decision::Consume => (),
        Decision::Trigger => {
            let id = if key == u32::from(VK_S.0) {
                SNIP_ID
            } else {
                PRINT_ID
            };
            // Leave the shortcut to Windows if we cannot deliver it to Luma.
            if unsafe {
                PostMessageW(
                    Some(TARGET.get()),
                    WM_HOTKEY,
                    WPARAM(id as usize),
                    LPARAM(0),
                )
            }
            .is_err()
            {
                return false;
            }
        }
    }
    ROUTE.set(router);
    true
}

// This callback runs on its own message thread. No allocation, I/O, text
// conversion, key history, or screenshot work runs in the keyboard path.
unsafe extern "system" fn shortcut(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    let msg = w.0 as u32;
    if code == HC_ACTION as i32
        && l.0 != 0
        && matches!(msg, WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP)
    {
        let key = (*(l.0 as *const KBDLLHOOKSTRUCT)).vkCode;
        if forward(key, matches!(msg, WM_KEYUP | WM_SYSKEYUP), |modifier| {
            GetAsyncKeyState(i32::from(modifier.0)) < 0
        }) {
            return LRESULT(1);
        }
    }
    CallNextHookEx(None, code, w, l)
}

struct Listener {
    tid: u32,
    worker: thread::JoinHandle<()>,
}
impl Listener {
    fn start(target: HWND, fallback: u8) -> Option<Self> {
        let id = target.0 as isize;
        let (ready, rx) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("Luma Capture shortcuts".into())
            .spawn(move || unsafe {
                let mut msg = MSG::default();
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                TARGET.set(HWND(id as *mut _));
                ROUTE.set(Router { fallback, held: 0 });
                let Ok(module) = GetModuleHandleW(None) else {
                    return;
                };
                let Ok(hook) =
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(shortcut), Some(HINSTANCE(module.0)), 0)
                else {
                    return;
                };
                if ready.send(GetCurrentThreadId()).is_ok() {
                    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                        DispatchMessageW(&msg);
                    }
                }
                let _ = UnhookWindowsHookEx(hook);
            })
            .ok()?;
        let tid = rx.recv().ok()?;
        Some(Self { tid, worker })
    }
    fn stop(self) {
        if self.worker.is_finished()
            || unsafe { PostThreadMessageW(self.tid, WM_QUIT, WPARAM(0), LPARAM(0)).is_ok() }
        {
            let _ = self.worker.join();
        }
    }
}

pub struct CaptureKeys {
    host: HWND,
    registered: u8,
    listener: Option<Listener>,
}
impl CaptureKeys {
    pub fn install(host: HWND, keys: &mut [bool; 9]) -> Self {
        let mut registered = 0;
        unsafe {
            if RegisterHotKey(
                Some(host),
                SNIP_ID,
                MOD_WIN | MOD_SHIFT | MOD_NOREPEAT,
                u32::from(VK_S.0),
            )
            .is_ok()
            {
                registered |= SNIP
            }
            if RegisterHotKey(Some(host), PRINT_ID, MOD_NOREPEAT, u32::from(VK_SNAPSHOT.0)).is_ok()
            {
                registered |= PRINT
            }
        }
        // Keep the normal registration as a fallback. The listener consumes
        // a matching key only when the notification reached our message queue.
        let listener = Listener::start(host, PRINT | (SNIP & !registered));
        let active = if listener.is_some() { BOTH } else { registered };
        keys[SNIP_ID as usize] = active & SNIP != 0;
        keys[PRINT_ID as usize] = active & PRINT != 0;
        if active != 0 {
            unsafe {
                let _ = SetPropW(
                    host,
                    STATE,
                    Some(HANDLE(std::ptr::without_provenance_mut(active as usize))),
                );
            }
        }
        Self {
            host,
            registered,
            listener,
        }
    }
}
impl Drop for CaptureKeys {
    fn drop(&mut self) {
        if let Some(worker) = self.listener.take() {
            worker.stop();
        }
        unsafe {
            if self.registered & SNIP != 0 {
                let _ = UnregisterHotKey(Some(self.host), SNIP_ID);
            }
            if self.registered & PRINT != 0 {
                let _ = UnregisterHotKey(Some(self.host), PRINT_ID);
            }
            let _ = RemovePropW(self.host, STATE);
        }
    }
}
pub fn status(host: HWND) -> (bool, bool) {
    if host.is_invalid() {
        return (false, false);
    }
    let bits = unsafe { GetPropW(host, STATE) }.0 as usize as u8;
    (bits & SNIP != 0, bits & PRINT != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn route(r: &mut Router, k: VIRTUAL_KEY, up: bool, mods: &[VIRTUAL_KEY]) -> Decision {
        r.route(u32::from(k.0), up, |v| mods.contains(&v))
    }
    #[test]
    fn exact_shortcuts_only() {
        for mask in 0..32 {
            let all = [VK_LWIN, VK_RWIN, VK_SHIFT, VK_CONTROL, VK_MENU];
            let mods = all
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, m)| *m)
                .collect::<Vec<_>>();
            for k in [VK_S, VK_SNAPSHOT, VK_R, VK_A] {
                let mut r = Router {
                    fallback: BOTH,
                    held: 0,
                };
                let expected =
                    (k == VK_S && matches!(mask, 5..=7)) || (k == VK_SNAPSHOT && mask == 0);
                assert_eq!(
                    route(&mut r, k, false, &mods) == Decision::Trigger,
                    expected
                );
                assert_eq!(route(&mut r, k, true, &mods) == Decision::Consume, expected);
            }
        }
    }
    #[test]
    fn forwards_one_native_notification_per_press() {
        // With a null target, PostMessageW addresses only this test thread.
        // No real keyboard input or desktop capture is needed.
        let mut msg = MSG::default();
        let receive = |m: &mut MSG| unsafe {
            PeekMessageW(m, None, WM_HOTKEY, WM_HOTKEY, PM_REMOVE).as_bool()
        };
        assert!(!receive(&mut msg));
        ROUTE.set(Router {
            fallback: BOTH,
            held: 0,
        });
        for (vk, id) in [(VK_S, SNIP_ID), (VK_SNAPSHOT, PRINT_ID)] {
            let down = |v| vk == VK_S && matches!(v, VK_LWIN | VK_SHIFT);
            for up in [false, false, true] {
                assert!(forward(u32::from(vk.0), up, down));
            }
            assert!(receive(&mut msg));
            assert_eq!(msg.wParam.0, id as usize);
            assert!(!receive(&mut msg));
        }
        ROUTE.set(Router::default());
    }
    #[test]
    fn repeats_and_modifier_release_do_not_trigger_twice() {
        let mut r = Router {
            fallback: SNIP,
            held: 0,
        };
        let mods = [VK_RWIN, VK_SHIFT];
        assert_eq!(route(&mut r, VK_SNAPSHOT, false, &[]), Decision::Pass);
        assert_eq!(route(&mut r, VK_S, false, &mods), Decision::Trigger);
        assert_eq!(route(&mut r, VK_S, false, &mods), Decision::Consume);
        assert_eq!(route(&mut r, VK_S, false, &[]), Decision::Consume);
        assert_eq!(route(&mut r, VK_S, true, &[]), Decision::Consume);
        assert_eq!(route(&mut r, VK_S, false, &[]), Decision::Pass);
        assert_eq!(route(&mut r, VK_S, false, &mods), Decision::Trigger);
    }
}
