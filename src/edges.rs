//! Small, click-through layered windows for the parts of the display where
//! Windows disables DWM rounding. No hooks in the game or foreign window regions.
use windows::{
    core::{w, Result},
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
};

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    width: i32,
    bottom: i32,
    radius: i32,
    notch: i32,
    live: bool,
}

impl Layout {
    pub fn from_state(
        m: &crate::state::Model,
        b: crate::native::Bounds,
        edge: i32,
        full: bool,
        busy: bool,
    ) -> Self {
        let flags = m.prefs.switches;
        if !m.replace
            || m.home
            || m.page != crate::state::Page::None
            || busy
            || (full && !flags[8])
            || m.high_contrast
        {
            return Self::default();
        }
        let radius = if flags[6] && edge > 0 {
            (16. * b.scale).round() as i32
        } else {
            0
        };
        let notch = if flags[7] && (m.covered || full) && m.startup.is_none() {
            (10. * b.scale).round() as i32
        } else {
            0
        };
        Self {
            width: b.w,
            bottom: edge,
            radius,
            notch,
            live: m.live_island(),
        }
    }
    fn patches(self) -> impl Iterator<Item = Patch> {
        let r = self.radius;
        let n = self.notch;
        let x = self.width - r;
        let y = self.bottom - r;
        [
            Patch(0, 0, r, r, Shape::Corner(false, false)),
            Patch(x, 0, r, r, Shape::Corner(true, false)),
            Patch(0, y, r, r, Shape::Corner(false, true)),
            Patch(x, y, r, r, Shape::Corner(true, true)),
            Patch(
                self.width / 2 - 6 * n,
                0,
                12 * n,
                n,
                Shape::Notch(self.live),
            ),
        ]
        .into_iter()
        .filter(|p| p.2 > 0 && p.3 > 0)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Corner(bool, bool),
    Notch(bool),
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Patch(i32, i32, i32, i32, Shape);

impl Patch {
    fn pixel(self, x: i32, y: i32) -> u32 {
        let (w, h) = (self.2 as f32, self.3 as f32);
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let dist = match self.4 {
            Shape::Corner(right, bottom) => {
                let x = if right { x } else { w - x };
                let y = if bottom { y } else { h - y };
                x.hypot(y) - h
            }
            Shape::Notch(live) => {
                let dx = (x - w * 0.5).abs();
                if dx < h * 1.1 && (y - h * 0.47).abs() < (h * 0.10).max(0.65) {
                    return if live { 0xff65e3cf } else { 0xff6a7881 };
                }
                h - (dx - w * 0.5 + h).max(0.).hypot(y)
            }
        };
        let a = ((dist + 0.5).clamp(0., 1.) * 255.).round() as u32;
        a << 24
    }
    fn create(self) -> Result<Surface> {
        unsafe {
            let Self(x, y, width, height, _) = self;
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
                w!("STATIC"),
                None,
                WS_POPUP,
                x,
                y,
                width,
                height,
                None,
                None,
                None,
                None,
            )?;
            let surface = Surface(hwnd);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut raw = std::ptr::null_mut();
            let bmp = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut raw, None, 0)?;
            // Width and height are bounded by the system DPI and screen size.
            for j in 0..height {
                for i in 0..width {
                    raw.cast::<u32>()
                        .add((j * width + i) as usize)
                        .write(self.pixel(i, j));
                }
            }
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, bmp.into());
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let result = UpdateLayeredWindow(
                hwnd,
                None,
                Some(&POINT { x, y }),
                Some(&SIZE {
                    cx: width,
                    cy: height,
                }),
                Some(dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            SelectObject(dc, old);
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bmp.into());
            result?;
            Ok(surface)
        }
    }
}
struct Surface(HWND);
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

#[derive(Default)]
pub struct Edges {
    layout: Layout,
    windows: Vec<Surface>,
}
impl Edges {
    pub fn sync(&mut self, next: Layout, raise: bool) {
        if self.layout != next {
            self.windows.clear();
            self.windows
                .extend(next.patches().filter_map(|p| p.create().ok()));
            self.layout = next;
        } else if !raise {
            return;
        }
        for window in &self.windows {
            unsafe {
                let _ = SetWindowPos(
                    window.0,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_patch_the_edges() {
        let mut m = crate::state::Model::new(crate::system::initial());
        m.home = false;
        m.replace = true;
        m.covered = true;
        let b = crate::native::Bounds {
            w: 1920,
            h: 1080,
            scale: 1.5,
            ..Default::default()
        };
        let layout = Layout::from_state(&m, b, 1080, true, false);
        let patches: Vec<_> = layout.patches().collect();
        assert_eq!(patches.len(), 5);
        for p in &patches {
            assert!(p.0 >= 0 && p.1 >= 0 && p.0 + p.2 <= b.w && p.1 + p.3 <= b.h);
        }
        assert_eq!(patches[0].pixel(0, 0), 0xff000000);
        assert_eq!(patches[0].pixel(23, 23), 0);
        assert_eq!(patches[3].pixel(23, 23), 0xff000000);
        assert_eq!(patches[4].pixel(0, 14), 0);
        m.prefs.switches[8] = false;
        assert_eq!(
            Layout::from_state(&m, b, 1080, true, false)
                .patches()
                .count(),
            0
        );
        m.prefs.switches[7] = false;
        assert_eq!(
            Layout::from_state(&m, b, 1008, false, false)
                .patches()
                .count(),
            4
        );
        m.prefs.switches[6] = false;
        assert_eq!(
            Layout::from_state(&m, b, 1008, false, false)
                .patches()
                .count(),
            0
        );
    }
    #[test]
    fn hidden_patches_have_no_input_or_activation() -> Result<()> {
        let layout = Layout {
            width: 1280,
            bottom: 720,
            radius: 16,
            notch: 10,
            live: true,
        };
        for p in layout.patches() {
            let surface = p.create()?;
            unsafe {
                assert!(!IsWindowVisible(surface.0).as_bool());
                let ex = GetWindowLongW(surface.0, GWL_EXSTYLE) as u32;
                for style in [
                    WS_EX_LAYERED,
                    WS_EX_TRANSPARENT,
                    WS_EX_NOACTIVATE,
                    WS_EX_TOOLWINDOW,
                ] {
                    assert_ne!(ex & style.0, 0)
                }
            }
        }
        Ok(())
    }
}
