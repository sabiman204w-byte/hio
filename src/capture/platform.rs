use super::editor::*;
use crate::gfx::{Gfx, R};
use std::path::PathBuf;
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{Com::*, DataExchange::*, Memory::*, SystemInformation::GetLocalTime},
        UI::{
            HiDpi::*,
            Shell::{Common::COMDLG_FILTERSPEC, *},
            WindowsAndMessaging::*,
        },
    },
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Desktop {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub dpi: f32,
}
impl Desktop {
    pub fn geometry() -> Result<Self> {
        unsafe {
            let mut cursor = POINT::default();
            GetCursorPos(&mut cursor)?;
            let mon = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
            let mut dx = 96;
            let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut 0);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let mut dpi = (dx as f32 / 96.).max(1.);
            if GetMonitorInfoW(mon, &mut info).as_bool() {
                let r = info.rcMonitor;
                dpi = dpi
                    .min((r.right - r.left) as f32 / 654.)
                    .min((r.bottom - r.top) as f32 / 350.);
            }
            if dpi <= 0. {
                return Err(Error::from(E_INVALIDARG));
            }
            let this = Self {
                x: GetSystemMetrics(SM_XVIRTUALSCREEN),
                y: GetSystemMetrics(SM_YVIRTUALSCREEN),
                w: GetSystemMetrics(SM_CXVIRTUALSCREEN),
                h: GetSystemMetrics(SM_CYVIRTUALSCREEN),
                dpi,
            };
            if this.w <= 0
                || this.h <= 0
                || this.w > 16384
                || this.h > 16384
                || i64::from(this.w) * i64::from(this.h) > 72_000_000
            {
                return Err(Error::new(
                    E_FAIL,
                    "Diese Bildschirmgröße wird nicht unterstützt.",
                ));
            }
            Ok(this)
        }
    }
    pub fn rect(self, r: RECT) -> R {
        R::new(
            (r.left - self.x) as f32 / self.dpi,
            (r.top - self.y) as f32 / self.dpi,
            (r.right - r.left) as f32 / self.dpi,
            (r.bottom - r.top) as f32 / self.dpi,
        )
    }
    pub fn editor(&self) -> Editor {
        let full = R::new(0., 0., self.w as f32 / self.dpi, self.h as f32 / self.dpi);
        let mut monitors: Vec<RECT> = vec![];
        let mut windows: Vec<RECT> = vec![];
        let mut cursor = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut cursor);
            let _ = EnumDisplayMonitors(
                None,
                None,
                Some(monitor),
                LPARAM(&mut monitors as *mut _ as isize),
            );
            let _ = EnumWindows(Some(top_window), LPARAM(&mut windows as *mut _ as isize));
        }
        let pt = (
            (cursor.x - self.x) as f32 / self.dpi,
            (cursor.y - self.y) as f32 / self.dpi,
        );
        let displays: Vec<_> = monitors.into_iter().map(|r| self.rect(r)).collect();
        let m = displays
            .iter()
            .copied()
            .find(|r| r.has(pt.0, pt.1))
            .unwrap_or(full);
        let mut editor = Editor::new(full, m, self.dpi);
        if !displays.is_empty() {
            editor.displays = displays
        }
        editor.windows = windows
            .into_iter()
            .filter_map(|r| intersection(full, self.rect(r)))
            .collect();
        editor.cursor = pt;
        editor
    }

    /// Take one snapshot of visible desktop pixels, before opening the editor.
    pub fn freeze(self) -> Result<Vec<u8>> {
        unsafe {
            let screen = GetDC(None);
            if screen.is_invalid() {
                return Err(Error::from_thread());
            }
            let result = self.read_pixels(screen);
            ReleaseDC(None, screen);
            result
        }
    }
    fn read_pixels(self, screen: HDC) -> Result<Vec<u8>> {
        unsafe {
            let mem = CreateCompatibleDC(Some(screen));
            if mem.is_invalid() {
                return Err(Error::from_thread());
            }
            let mut bits = std::ptr::null_mut();
            let info = BITMAPINFO {
                bmiHeader: header(self.w, -self.h),
                ..Default::default()
            };
            let result = (|| -> Result<Vec<u8>> {
                let bmp =
                    CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
                let prev = SelectObject(mem, bmp.into());
                if prev.is_invalid() {
                    let _ = DeleteObject(bmp.into());
                    return Err(Error::new(E_FAIL, "Bildspeicher nicht verfügbar"));
                }
                let copy = BitBlt(
                    mem,
                    0,
                    0,
                    self.w,
                    self.h,
                    Some(screen),
                    self.x,
                    self.y,
                    SRCCOPY | CAPTUREBLT,
                );
                let _ = GdiFlush();
                SelectObject(mem, prev);
                let result = if copy.is_ok() && !bits.is_null() {
                    let mut data = std::slice::from_raw_parts(
                        bits.cast::<u8>(),
                        self.w as usize * self.h as usize * 4,
                    )
                    .to_vec();
                    for c in data.as_chunks_mut::<4>().0 {
                        c[3] = 255;
                    }
                    Ok(data)
                } else {
                    Err(Error::new(
                        E_FAIL,
                        "Der Bildschirm konnte nicht aufgenommen werden.",
                    ))
                };
                let _ = DeleteObject(bmp.into());
                result
            })();
            let _ = DeleteDC(mem);
            result
        }
    }
}
unsafe extern "system" fn monitor(_: HMONITOR, _: HDC, r: *mut RECT, arg: LPARAM) -> BOOL {
    if !r.is_null() {
        (*(arg.0 as *mut Vec<RECT>)).push(*r)
    }
    BOOL(1)
}
unsafe extern "system" fn top_window(h: HWND, arg: LPARAM) -> BOOL {
    if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
        return BOOL(1);
    }
    let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
    if ex & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
        return BOOL(1);
    }
    let mut name = [0u16; 80];
    let len = GetClassNameW(h, &mut name);
    if matches!(
        String::from_utf16_lossy(&name[..len.max(0) as usize]).as_str(),
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Luma.Shell"
            | "Luma.Desktop.Surface"
    ) {
        return BOOL(1);
    }
    let mut hidden = 0u32;
    let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut hidden as *mut _ as _, 4);
    let mut r = RECT::default();
    if hidden == 0
        && DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut r as *mut _ as _,
            size_of::<RECT>() as u32,
        )
        .or_else(|_| GetWindowRect(h, &mut r))
        .is_ok()
        && r.right - r.left > 24
        && r.bottom - r.top > 24
    {
        (*(arg.0 as *mut Vec<RECT>)).push(r)
    }
    BOOL(1)
}

fn header(w: i32, h: i32) -> BITMAPINFOHEADER {
    BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w,
        biHeight: h,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    }
}
fn dib(c: Crop, bytes: &[u8]) -> Result<Vec<u8>> {
    let stride = c.w as usize * 4;
    if stride == 0 || c.h == 0 || bytes.len() != stride * c.h as usize {
        return Err(Error::from(E_INVALIDARG));
    }
    let head = header(c.w as i32, c.h as i32);
    let mut out = Vec::with_capacity(size_of_val(&head) + bytes.len());
    unsafe {
        out.extend_from_slice(std::slice::from_raw_parts(
            (&head as *const BITMAPINFOHEADER).cast::<u8>(),
            size_of_val(&head),
        ))
    }
    for line in bytes.chunks_exact(stride).rev() {
        out.extend_from_slice(line)
    }
    Ok(out)
}

pub fn copy(h: HWND, c: Crop, bytes: &[u8]) -> Result<()> {
    let dib = dib(c, bytes)?;
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, dib.len())?;
        let p = GlobalLock(block);
        if p.is_null() {
            let _ = GlobalFree(Some(block));
            return Err(Error::from(E_OUTOFMEMORY));
        }
        std::ptr::copy_nonoverlapping(dib.as_ptr(), p.cast(), dib.len());
        let _ = GlobalUnlock(block);
        let mut opened = false;
        for _ in 0..6 {
            if OpenClipboard(Some(h)).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
        if !opened {
            let _ = GlobalFree(Some(block));
            return Err(Error::new(E_FAIL, "Zwischenablage ist belegt."));
        }
        let write = EmptyClipboard().and_then(|_| SetClipboardData(8, Some(HANDLE(block.0))));
        let _ = CloseClipboard();
        if write.is_err() {
            let _ = GlobalFree(Some(block));
        }
        write.map(|_| ())
    }
}
fn take(p: PWSTR) -> Result<PathBuf> {
    unsafe {
        if p.is_null() {
            return Err(Error::empty());
        }
        let s = p.to_string();
        CoTaskMemFree(Some(p.0.cast()));
        Ok(PathBuf::from(s?))
    }
}
pub fn folder() -> Result<PathBuf> {
    let p = take(unsafe { SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None)? })?
        .join("Luma");
    std::fs::create_dir_all(&p).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    Ok(p)
}
fn filename() -> String {
    let t = unsafe { GetLocalTime() };
    format!(
        "Luma {:04}-{:02}-{:02} {:02}.{:02}.{:02}.{:03}.png",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
    )
}
pub fn save(g: &Gfx, h: HWND, c: Crop, data: &[u8], choose: bool) -> Result<Option<PathBuf>> {
    let path = if choose {
        unsafe {
            let dialog: IFileSaveDialog =
                CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetTitle(w!("Luma Capture · Speichern unter"))?;
            dialog.SetOptions(
                dialog.GetOptions()?
                    | FOS_NOCHANGEDIR
                    | FOS_FORCEFILESYSTEM
                    | FOS_OVERWRITEPROMPT
                    | FOS_STRICTFILETYPES
                    | FOS_DONTADDTORECENT,
            )?;
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: w!("PNG-Bild"),
                pszSpec: w!("*.png"),
            }])?;
            dialog.SetDefaultExtension(w!("png"))?;
            dialog.SetFileName(&HSTRING::from(filename()))?;
            if let Err(e) = dialog.Show(Some(h)) {
                if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                    return Ok(None);
                }
                return Err(e);
            }
            take(dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?)?
        }
    } else {
        let p = folder()?.join(filename());
        std::fs::File::create_new(&p).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
        p
    };
    if let Err(e) = g.write_png(&path, c.w, c.h, data) {
        if !choose {
            let _ = std::fs::remove_file(&path);
        }
        return Err(e);
    }
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    // Real GDI path, pointed only at our own memory DC and synthetic pixels.
    #[test]
    fn memory_dc_pixels_stay_in_order() -> Result<()> {
        unsafe {
            let dc = CreateCompatibleDC(None);
            assert!(!dc.is_invalid());
            let mut bits = std::ptr::null_mut();
            let info = BITMAPINFO {
                bmiHeader: header(8, -6),
                ..Default::default()
            };
            let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let previous = SelectObject(dc, bmp.into());
            for (i, p) in std::slice::from_raw_parts_mut(bits.cast::<[u8; 4]>(), 48)
                .iter_mut()
                .enumerate()
            {
                *p = [i as u8, 95, 11, 0]
            }
            let d = Desktop {
                x: 2,
                y: 1,
                w: 3,
                h: 2,
                dpi: 1.,
            };
            let result = d.read_pixels(dc);
            SelectObject(dc, previous);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(dc);
            let data = result?;
            for (i, p) in data.as_chunks::<4>().0.iter().enumerate() {
                assert_eq!(*p, [10 + (i / 3 * 8 + i % 3) as u8, 95, 11, 255]);
            }
            assert_eq!(data.len(), 24);
        }
        Ok(())
    }
    #[test]
    fn clipboard_rows_bottom_up() {
        let bytes = [1, 2, 3, 255, 4, 5, 6, 255];
        let data = dib(
            Crop {
                x: 0,
                y: 0,
                w: 1,
                h: 2,
            },
            &bytes,
        )
        .unwrap();
        assert_eq!(&data[40..], &[4, 5, 6, 255, 1, 2, 3, 255]);
    }
    #[test]
    fn monitor_left_of_main() {
        let d = Desktop {
            x: -1920,
            y: -250,
            w: 4800,
            h: 2050,
            dpi: 2.,
        };
        let r = d.rect(RECT {
            left: 0,
            top: 0,
            right: 2880,
            bottom: 1800,
        });
        assert_eq!(r, R::new(960., 125., 1440., 900.));
    }
}
