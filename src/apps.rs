//! Offene Fenster, angeheftete Programme und deren Symbole.
use crate::gfx::C;
use std::collections::HashMap;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, PartialEq, Debug)]
pub struct Win {
    pub h: isize,
    pub pid: u32,
    pub maximized: bool,
    pub title: String,
    pub min: bool,
}

/// Woran ein Programm erkannt wird und wie man es startet.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Ident {
    pub key: String,
    pub name: String,
    pub launch: String,
    pub args: String,
    pub icon: String,
}

pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

pub fn hw(h: isize) -> HWND {
    HWND(h as *mut _)
}

fn wide(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
}
pub fn class(h: HWND) -> String {
    let mut b = [0u16; 128];
    unsafe { GetClassNameW(h, &mut b) };
    wide(&b)
}

unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> BOOL {
    (*(l.0 as *mut Vec<HWND>)).push(h);
    BOOL(1)
}

fn wanted(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            return false;
        }
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        let appw = ex & WS_EX_APPWINDOW.0 != 0;
        if ex & WS_EX_TOOLWINDOW.0 != 0 {
            return false;
        }
        if !appw
            && (ex & WS_EX_NOACTIVATE.0 != 0
                || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()))
        {
            return false;
        }
        let mut cl = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cl as *mut _ as _, 4);
        if cl != 0 || GetWindowTextLengthW(h) == 0 {
            return false;
        }
        !matches!(
            class(h).as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow" | "Luma.Shell"
        )
    }
}

#[derive(Default)]
pub struct Tracker {
    cache: HashMap<(isize, u32), Ident>,
}

impl Tracker {
    /// Alle Fenster in Z-Reihenfolge, das oberste zuerst.
    pub fn scan(&mut self) -> Vec<(Ident, Win)> {
        let mut all: Vec<HWND> = vec![];
        unsafe {
            let _ = EnumWindows(Some(collect), LPARAM(&mut all as *mut _ as isize));
        }
        let mut out = vec![];
        let desktop = crate::workspace::manager();
        for h in all.into_iter().filter(|h| wanted(*h)) {
            if !crate::workspace::active(desktop.as_ref(), h) {
                continue;
            }
            let pid = owner(h);
            let id = self
                .cache
                .entry((h.0 as isize, pid))
                .or_insert_with(|| identify(h))
                .clone();
            if id.key.is_empty() || id.key == "textinputhost.exe" {
                continue;
            }
            let mut b = [0u16; 256];
            unsafe {
                GetWindowTextW(h, &mut b);
                out.push((
                    id,
                    Win {
                        h: h.0 as isize,
                        pid,
                        maximized: IsZoomed(h).as_bool(),
                        title: wide(&b),
                        min: IsIconic(h).as_bool(),
                    },
                ));
            }
        }
        self.cache.retain(|&(h, pid), _| owner(hw(h)) == pid);
        out
    }
}

fn prop_aumid(h: HWND) -> Option<String> {
    unsafe {
        let s: IPropertyStore = SHGetPropertyStoreForWindow(h).ok()?;
        let v = s.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let t = v.to_string();
        (!t.is_empty()).then_some(t)
    }
}

pub fn identify(h: HWND) -> Ident {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return Ident::default();
        };
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n)
            .is_ok();
        let path = if ok {
            String::from_utf16_lossy(&b[..n as usize])
        } else {
            String::new()
        };
        let mut ab = [0u16; 256];
        let mut an = ab.len() as u32;
        let mut aumid = (GetApplicationUserModelId(p, &mut an, Some(PWSTR(ab.as_mut_ptr()))).0
            == 0)
            .then(|| wide(&ab));
        let _ = CloseHandle(p);
        if class(h) == "ApplicationFrameWindow" {
            aumid = prop_aumid(h);
        }
        if let Some(a) = aumid.filter(|a| a.contains('!')) {
            let l = format!("shell:AppsFolder\\{a}");
            let name = display(&l).unwrap_or_else(|| a.clone());
            return Ident {
                key: format!("aumid:{}", a.to_lowercase()),
                name,
                icon: l.clone(),
                launch: l,
                args: String::new(),
            };
        }
        from_exe(&path)
    }
}

pub fn file_name(p: &str) -> String {
    p.rsplit(['\\', '/']).next().unwrap_or("").to_string()
}

pub fn from_exe(path: &str) -> Ident {
    let f = file_name(path);
    let key = f.to_lowercase();
    let stem = f.rsplit_once('.').map(|x| x.0.to_string()).unwrap_or(f);
    let name = if key == "explorer.exe" {
        "Explorer".into()
    } else {
        description(path).filter(|d| d.len() < 40).unwrap_or(stem)
    };
    Ident {
        key,
        name,
        launch: path.into(),
        args: String::new(),
        icon: path.into(),
    }
}

pub fn item<T: Interface>(p: &str) -> Option<T> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(p), None).ok() }
}
pub unsafe fn take(p: PWSTR) -> Option<String> {
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as _));
    s.filter(|s| !s.trim().is_empty())
}
fn display(p: &str) -> Option<String> {
    unsafe {
        take(
            item::<IShellItem>(p)?
                .GetDisplayName(SIGDN_NORMALDISPLAY)
                .ok()?,
        )
    }
}
fn description(p: &str) -> Option<String> {
    unsafe {
        take(
            item::<IShellItem2>(p)?
                .GetString(&PKEY_FileDescription)
                .ok()?,
        )
    }
}

/// Symbol oder, mit `thumb`, das Vorschaubild einer Datei.
pub fn shell_image(path: &str, size: i32, thumb: bool) -> Option<Pixels> {
    pixels(
        item(path)?,
        size,
        if thumb {
            SIIGBF_THUMBNAILONLY
        } else {
            SIIGBF_ICONONLY
        },
    )
}

fn pixels(f: IShellItemImageFactory, size: i32, how: SIIGBF) -> Option<Pixels> {
    unsafe {
        let bmp = f.GetImage(SIZE { cx: size, cy: size }, how).ok()?;
        let mut bm = BITMAP::default();
        GetObjectW(
            bmp.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bm as *mut _ as _),
        );
        let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
        let mut data = vec![0u8; (w * h * 4) as usize];
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: 40,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = GetDC(None);
        let n = GetDIBits(
            dc,
            bmp,
            0,
            h as u32,
            Some(data.as_mut_ptr() as _),
            &mut bi,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        let _ = DeleteObject(bmp.into());
        if n == 0 {
            return None;
        }
        if data.chunks(4).all(|p| p[3] == 0) {
            data.chunks_mut(4).for_each(|p| p[3] = 255);
        }
        if data.chunks(4).any(|p| p[0].max(p[1]).max(p[2]) > p[3]) {
            for p in data.chunks_mut(4) {
                for i in 0..3 {
                    p[i] = (p[i] as u32 * p[3] as u32 / 255) as u8;
                }
            }
        }
        Some(Pixels {
            w: w as u32,
            h: h as u32,
            data,
        })
    }
}

/// Leitfarbe eines Bildes: kräftige Pixel zählen mehr, Graues kaum.
pub fn main_color(data: &[u8]) -> C {
    let (mut r, mut g, mut b, mut t) = (0f32, 0f32, 0f32, 0f32);
    for p in data.chunks(4).step_by(3) {
        if p[3] < 128 {
            continue;
        }
        let (pb, pg, pr) = (
            p[0] as f32 / 255.0,
            p[1] as f32 / 255.0,
            p[2] as f32 / 255.0,
        );
        let (hi, lo) = (pr.max(pg).max(pb), pr.min(pg).min(pb));
        let k = (hi - lo) * (hi - lo) * hi;
        r += pr * k;
        g += pg * k;
        b += pb * k;
        t += k;
    }
    if t < 6.0 {
        return C(0.78, 0.83, 0.90, 1.0);
    }
    let (r, g, b) = (r / t, g / t, b / t);
    let m = r.max(g).max(b).max(0.01);
    let k = 0.95 / m;
    C((r * k).max(0.18), (g * k).max(0.18), (b * k).max(0.18), 1.0)
}

pub fn available(win: &Win) -> bool {
    let h = hw(win.h);
    win.pid != 0
        && owner(h) == win.pid
        && wanted(h)
        && crate::workspace::active(crate::workspace::manager().as_ref(), h)
}

pub fn activate(h: isize) {
    unsafe {
        let h = hw(h);
        if IsIconic(h).as_bool() {
            let _ = ShowWindowAsync(h, SW_RESTORE);
        }
        if !SetForegroundWindow(h).as_bool() {
            SwitchToThisWindow(h, true);
        }
    }
}
pub fn minimize(h: isize) {
    unsafe {
        let _ = ShowWindowAsync(hw(h), SW_MINIMIZE);
    }
}

pub fn owner(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
    }
    pid
}

/// A recycled HWND must never direct a close request to another application.
pub fn close(id: isize, pid: u32) -> bool {
    let h = hw(id);
    pid != 0
        && wanted(h)
        && owner(h) == pid
        && unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok() }
}

pub fn zoom(win: &Win) {
    let h = hw(win.h);
    if owner(h) == win.pid && wanted(h) {
        unsafe {
            let _ = ShowWindowAsync(
                h,
                if IsZoomed(h).as_bool() {
                    SW_RESTORE
                } else {
                    SW_MAXIMIZE
                },
            );
            let _ = SetForegroundWindow(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn close_only_sends_wm_close_to_expected_window() {
        unsafe {
            let h = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_APPWINDOW,
                w!("STATIC"),
                w!("Luma window test"),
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
            .unwrap();
            let id = h.0 as isize;
            let pid = std::process::id();
            assert!(!close(id, pid + 1));
            let mut msg = MSG::default();
            assert!(!PeekMessageW(&mut msg, Some(h), WM_CLOSE, WM_CLOSE, PM_REMOVE).as_bool());
            assert!(close(id, pid));
            assert!(PeekMessageW(&mut msg, Some(h), WM_CLOSE, WM_CLOSE, PM_REMOVE).as_bool());
            assert!(IsWindow(Some(h)).as_bool());
            DestroyWindow(h).unwrap();
            assert!(!close(id, pid));
        }
    }
}
