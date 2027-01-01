//! Borrow the compositor's live view only for the lifetime of a dock preview.
//! No capture, pixel readback, files, injection or source window style changes.
use crate::{apps, gfx::R};
use windows::{
    core::*,
    Win32::{Foundation::*, Graphics::Dwm::*},
};

#[derive(Clone, Copy)]
pub struct Preview {
    pub id: isize,
    pub pid: u32,
    pub area: R,
    pub alpha: f32,
}
struct Link {
    id: isize,
    pid: u32,
    handle: isize,
}
impl Drop for Link {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.handle);
        }
    }
}
#[derive(Default)]
pub struct Thumbnail(Option<Link>);

fn fit(q: R, size: SIZE, scale: f32) -> RECT {
    let ratio = (q.w / size.cx.max(1) as f32).min(q.h / size.cy.max(1) as f32);
    let r = R::mid(
        q.cx(),
        q.cy(),
        size.cx as f32 * ratio,
        size.cy as f32 * ratio,
    );
    let pixel = |v: f32| (v * scale).round() as i32;
    RECT {
        left: pixel(r.x),
        right: pixel(r.right()),
        top: pixel(r.y),
        bottom: pixel(r.bottom()),
    }
}
impl Thumbnail {
    pub fn update(&mut self, host: HWND, next: Option<Preview>, scale: f32) {
        if let Some(p) = next {
            if self.draw(host, p, scale).is_ok() {
                return;
            }
        }
        self.0 = None;
    }
    fn draw(&mut self, host: HWND, p: Preview, scale: f32) -> Result<()> {
        let src = apps::hw(p.id);
        if p.pid == 0 || apps::owner(src) != p.pid || host == src {
            return Err(Error::empty());
        }
        unsafe {
            if !self
                .0
                .as_ref()
                .is_some_and(|l| l.id == p.id && l.pid == p.pid)
            {
                self.0 = None;
                self.0 = Some(Link {
                    id: p.id,
                    pid: p.pid,
                    handle: DwmRegisterThumbnail(host, src)?,
                });
            }
            let handle = self.0.as_ref().unwrap().handle;
            let size = DwmQueryThumbnailSourceSize(handle)?;
            if size.cx < 1 || size.cy < 1 {
                return Err(Error::empty());
            }
            let props = DWM_THUMBNAIL_PROPERTIES {
                dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                rcDestination: fit(p.area, size, scale),
                opacity: (255. * p.alpha.clamp(0., 1.)) as u8,
                fVisible: BOOL(1),
                ..Default::default()
            };
            DwmUpdateThumbnailProperties(handle, &props)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fit_keeps_aspect_ratio_and_physical_position() {
        let r = fit(R::new(100., 50., 200., 100.), SIZE { cx: 100, cy: 100 }, 2.);
        assert_eq!((r.left, r.top, r.right, r.bottom), (300, 100, 500, 300));
    }
    #[test]
    fn live_preview_uses_only_two_local_test_windows() {
        use windows::Win32::UI::WindowsAndMessaging::*;
        unsafe {
            let create = || {
                CreateWindowExW(
                    WS_EX_NOACTIVATE,
                    w!("STATIC"),
                    w!("Luma DWM Test"),
                    WS_POPUP,
                    -30000,
                    -30000,
                    336,
                    246,
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap()
            };
            let src = create();
            let host = create();
            let p = Preview {
                id: src.0 as isize,
                pid: std::process::id(),
                area: R::new(12., 60., 300., 120.),
                alpha: 1.,
            };
            let mut preview = Thumbnail::default();
            preview.draw(host, p, 1.).unwrap();
            preview.update(host, None, 1.);
            assert!(preview.0.is_none());
            DestroyWindow(src).unwrap();
            DestroyWindow(host).unwrap();
        }
    }
}
