//! Zeichnen: Direct2D auf einer GPU-Swapchain, dahinter echtes Glas über Windows.UI.Composition.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::mem::ManuallyDrop;
use windows::core::*;
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::WinRT::Composition::*;
use windows::Win32::System::WinRT::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::{Matrix3x2, Vector2, Vector3};
mod album;
mod optics;
#[derive(Clone, Copy, Default)]
pub struct Spring {
    pub value: f32,
    speed: f32,
}
impl Spring {
    pub fn to(&mut self, goal: f32, dt: f32, rate: f32, still: bool) -> bool {
        if !still && (self.value != goal || self.speed != 0.) {
            let x = self.value - goal;
            let v = self.speed;
            let decay = (-rate * dt).exp();
            // Schwach unterkritisch gedämpft, < 1 % Überschwingen.
            let w = rate * 0.62;
            let (s, c) = (w * dt).sin_cos();
            self.value = goal + decay * (x * c + (v + rate * x) * s / w);
            self.speed = decay * (v * c - (rate * v + (rate * rate + w * w) * x) * s / w);
            if (self.value - goal).abs() > 0.0007 || self.speed.abs() > 0.028 {
                return true;
            }
        }
        self.value = goal;
        self.speed = 0.;
        false
    }
}
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C(pub f32, pub f32, pub f32, pub f32);
impl C {
    pub const WHITE: C = C(1.0, 1.0, 1.0, 1.0);
    pub fn a(self, a: f32) -> C {
        C(self.0, self.1, self.2, self.3 * a)
    }
    pub fn mix(self, o: C, t: f32) -> C {
        let l = |a: f32, b: f32| a + (b - a) * t;
        C(
            l(self.0, o.0),
            l(self.1, o.1),
            l(self.2, o.2),
            l(self.3, o.3),
        )
    }
    fn d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: self.0,
            g: self.1,
            b: self.2,
            a: self.3,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl R {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> R {
        R { x, y, w, h }
    }
    pub fn mid(cx: f32, cy: f32, w: f32, h: f32) -> R {
        R::new(cx - w / 2.0, cy - h / 2.0, w, h)
    }
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
    pub fn grow(&self, d: f32) -> R {
        R::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    fn d(&self) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.x,
            top: self.y,
            right: self.x + self.w,
            bottom: self.y + self.h,
        }
    }
    fn rr(&self, r: f32) -> D2D1_ROUNDED_RECT {
        D2D1_ROUNDED_RECT {
            rect: self.d(),
            radiusX: r,
            radiusY: r,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Al {
    L,
    M,
    R,
}

pub type Bmp = ID2D1Bitmap1;

struct GlassVis {
    sprite: SpriteVisual,
    geo: CompositionRoundedRectangleGeometry,
}

struct Comp {
    swap: IDXGISwapChain1,
    surface: RefCell<Option<Bmp>>,
    glass_state: RefCell<Vec<(R, f32, f32)>>,
    glass: Vec<GlassVis>,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    content: SpriteVisual,
    _comp: Compositor,
}

// Eigene Präsentationsfläche für den Desktop, mit demselben D3D-Gerät,
// Textcache und denselben Bitmaps wie das Dock.
pub struct DesktopSurface(Comp);
impl Drop for DesktopSurface {
    fn drop(&mut self) {
        let _ = self.0._target.SetRoot(None);
        let _ = self.0._target.Close();
    }
}

pub struct Gfx {
    pub ctx: ID2D1DeviceContext,
    fac: ID2D1Factory1,
    dw: IDWriteFactory,
    wic: IWICImagingFactory,
    brush: ID2D1SolidColorBrush,
    round: ID2D1StrokeStyle,
    fmts: RefCell<HashMap<(u32, i32, bool), IDWriteTextFormat>>,
    /// Fertig gesetzte Texte und Farbverläufe; beides jedes Bild neu zu bauen kostet am meisten.
    texts: RefCell<HashMap<u64, (IDWriteTextLayout, u32)>>,
    grads: RefCell<HashMap<u64, (ID2D1GradientStopCollection, u32)>>,
    frame: Cell<u32>,
    comp: Option<Comp>,
    optics: RefCell<optics::Cache>,
    crest: RefCell<Option<optics::Crest>>,
    sleeve: std::cell::OnceCell<Option<Bmp>>,
    vinyl: std::cell::OnceCell<Option<Bmp>>,
    offscreen: Option<Bmp>,
    pub scale: f32,
    pub w: f32,
    pub h: f32,
}

/// „Stärke“ für Schrift mit fester Breite.
pub const MONO: i32 = 401;
const FMT: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;
fn pf() -> D2D1_PIXEL_FORMAT {
    D2D1_PIXEL_FORMAT {
        format: FMT,
        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
    }
}

impl Gfx {
    /// `hwnd: None` zeichnet in ein Bild statt auf den Bildschirm (für den Bild-Test).
    pub fn new(hwnd: Option<HWND>, pw: u32, ph: u32, scale: f32) -> Result<Gfx> {
        unsafe {
            let mut dev: Option<ID3D11Device> = None;
            let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
            let mk = |t, dev: &mut Option<ID3D11Device>| {
                D3D11CreateDevice(
                    None,
                    t,
                    HMODULE::default(),
                    flags,
                    None,
                    D3D11_SDK_VERSION,
                    Some(dev),
                    None,
                    None,
                )
            };
            if mk(D3D_DRIVER_TYPE_HARDWARE, &mut dev).is_err() {
                mk(D3D_DRIVER_TYPE_WARP, &mut dev)?;
            }
            let dev = dev.unwrap();
            let dxdev: IDXGIDevice1 = dev.cast()?;
            dxdev.SetMaximumFrameLatency(1)?;
            let fac: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2dev = fac.CreateDevice(&dxdev)?;
            let ctx = d2dev.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            ctx.SetDpi(96.0 * scale, 96.0 * scale);
            ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let brush = ctx.CreateSolidColorBrush(&C::WHITE.d(), None)?;
            let base: ID2D1Factory = fac.cast()?;
            let round = base.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 1.0,
                    dashStyle: D2D1_DASH_STYLE_SOLID,
                    dashOffset: 0.0,
                },
                None,
            )?;
            let mut g = Gfx {
                ctx,
                fac,
                dw,
                wic,
                brush,
                round,
                fmts: Default::default(),
                texts: Default::default(),
                grads: Default::default(),
                frame: Default::default(),
                comp: None,
                optics: Default::default(),
                crest: Default::default(),
                sleeve: Default::default(),
                vinyl: Default::default(),
                offscreen: None,
                scale,
                w: pw as f32 / scale,
                h: ph as f32 / scale,
            };
            match hwnd {
                Some(h) => g.comp = Some(Self::compose(h, &dev, pw, ph, true)?),
                None => {
                    let p = D2D1_BITMAP_PROPERTIES1 {
                        pixelFormat: pf(),
                        dpiX: 96.0 * scale,
                        dpiY: 96.0 * scale,
                        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
                        ..Default::default()
                    };
                    g.offscreen = Some(g.ctx.CreateBitmap(
                        D2D_SIZE_U {
                            width: pw,
                            height: ph,
                        },
                        None,
                        0,
                        &p,
                    )?);
                }
            }
            Ok(g)
        }
    }

    unsafe fn compose(
        hwnd: HWND,
        dev: &ID3D11Device,
        pw: u32,
        ph: u32,
        overlay: bool,
    ) -> Result<Comp> {
        let fac: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
        let swap = fac.CreateSwapChainForComposition(
            dev,
            &DXGI_SWAP_CHAIN_DESC1 {
                Width: pw,
                Height: ph,
                Format: FMT,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            },
            None,
        )?;
        // Pro Thread darf es nur eine Warteschlange geben, auch wenn die Grafik neu aufgebaut wird.
        thread_local! { static QUEUE: RefCell<Option<DispatcherQueueController>> = const { RefCell::new(None) }; }
        if QUEUE.with(|q| q.borrow().is_none()) {
            let dq = CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            })?;
            QUEUE.with(|q| *q.borrow_mut() = Some(dq));
        }
        let on = BOOL(1);
        if overlay {
            let _ =
                DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
        }
        let comp = Compositor::new()?;
        let target = comp
            .cast::<ICompositorDesktopInterop>()?
            .CreateDesktopWindowTarget(hwnd, true)?;
        let root = comp.CreateContainerVisual()?;
        root.SetSize(Vector2 {
            X: pw as f32,
            Y: ph as f32,
        })?;
        target.SetRoot(&root)?;
        // Ohne Host-Backdrop bleibt die farbige Grundfläche erhalten.
        let back = if overlay {
            comp.CreateHostBackdropBrush().ok()
        } else {
            None
        };
        let kids = root.Children()?;
        let mut glass = vec![];
        for _ in 0..if overlay { 5 } else { 0 } {
            let sprite = comp.CreateSpriteVisual()?;
            if let Some(b) = &back {
                sprite.SetBrush(b)?;
            }
            let geo = comp.CreateRoundedRectangleGeometry()?;
            sprite.SetClip(&comp.CreateGeometricClipWithGeometry(&geo)?)?;
            sprite.SetIsVisible(false)?;
            kids.InsertAtTop(&sprite)?;
            glass.push(GlassVis { sprite, geo });
        }
        let content = comp.CreateSpriteVisual()?;
        content.SetSize(Vector2 {
            X: pw as f32,
            Y: ph as f32,
        })?;
        let surf = comp
            .cast::<ICompositorInterop>()?
            .CreateCompositionSurfaceForSwapChain(&swap)?;
        let sb = comp.CreateSurfaceBrushWithSurface(&surf)?;
        sb.SetStretch(CompositionStretch::None)?;
        content.SetBrush(&sb)?;
        kids.InsertAtTop(&content)?;
        Ok(Comp {
            surface: Default::default(),
            glass_state: Default::default(),
            swap,
            glass,
            _target: target,
            root,
            content,
            _comp: comp,
        })
    }

    /// Clear cached effect inputs when a timed capture replaces the source bitmap.
    pub(crate) fn reset_optics(&self) {
        *self.optics.borrow_mut() = Default::default();
    }
    /// Löst die Grafik vom Fenster, damit eine neue daran angehängt werden kann.
    pub fn release(&mut self) {
        if let Some(c) = self.comp.take() {
            let _ = c._target.SetRoot(None);
            let _ = c._target.Close();
        }
    }

    /// Neue Fenstergröße in Bildpunkten.
    pub fn resize(&mut self, pw: u32, ph: u32, scale: f32) -> Result<()> {
        if self.scale == scale
            && (self.w * scale).round() as u32 == pw
            && (self.h * scale).round() as u32 == ph
        {
            return Ok(());
        }
        unsafe {
            if let Some(c) = &self.comp {
                self.ctx.SetTarget(None);
                c.surface.take();
                c.glass_state.borrow_mut().clear();
                for pane in &c.glass {
                    pane.sprite.SetIsVisible(false)?;
                }
                c.swap.ResizeBuffers(
                    0,
                    pw.max(1),
                    ph.max(1),
                    DXGI_FORMAT_UNKNOWN,
                    DXGI_SWAP_CHAIN_FLAG(0),
                )?;
                let s = Vector2 {
                    X: pw as f32,
                    Y: ph as f32,
                };
                c.root.SetSize(s)?;
                c.content.SetSize(s)?;
            }
            self.ctx.SetDpi(96.0 * scale, 96.0 * scale);
        }
        (self.scale, self.w, self.h) = (scale, pw as f32 / scale, ph as f32 / scale);
        Ok(())
    }

    /// Lange nicht mehr Gebrauchtes vergessen.
    fn tidy(&self) {
        let f = self.frame.get().wrapping_add(1);
        self.frame.set(f);
        let mut t = self.texts.borrow_mut();
        if t.len() > 900 {
            t.retain(|_, x| f.wrapping_sub(x.1) < 60)
        }
        let mut g = self.grads.borrow_mut();
        if g.len() > 200 {
            g.retain(|_, x| f.wrapping_sub(x.1) < 60)
        }
    }

    pub fn desktop_surface(&self, h: HWND) -> Result<DesktopSurface> {
        let c = self.comp.as_ref().ok_or_else(Error::empty)?;
        unsafe {
            let dev: ID3D11Device = c.swap.GetDevice()?;
            let d = c.swap.GetDesc1()?;
            Ok(DesktopSurface(Self::compose(
                h, &dev, d.Width, d.Height, false,
            )?))
        }
    }
    pub fn draw_desktop<T>(&self, s: &DesktopSurface, paint: impl FnOnce() -> T) -> Result<T> {
        self.begin_target(Some(&s.0))?;
        let out = paint();
        unsafe {
            let result = self.ctx.EndDraw(None, None);
            self.ctx.SetTarget(None);
            result?;
            // Das Dock taktet die Bildfolge. Kein zweites Warten auf VSync.
            s.0.swap.Present(0, DXGI_PRESENT(0)).ok()?;
        }
        Ok(out)
    }
    pub fn begin(&self) -> Result<()> {
        self.tidy();
        self.begin_target(self.comp.as_ref())
    }
    fn begin_target(&self, target: Option<&Comp>) -> Result<()> {
        unsafe {
            if let Some(c) = target {
                let mut surface = c.surface.borrow_mut();
                if surface.is_none() {
                    let s: IDXGISurface = c.swap.GetBuffer(0)?;
                    let p = D2D1_BITMAP_PROPERTIES1 {
                        pixelFormat: pf(),
                        dpiX: 96.0 * self.scale,
                        dpiY: 96.0 * self.scale,
                        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                        ..Default::default()
                    };
                    *surface = Some(self.ctx.CreateBitmapFromDxgiSurface(&s, Some(&p))?);
                }
                self.ctx.SetTarget(surface.as_ref().unwrap());
            } else {
                self.ctx.SetTarget(self.offscreen.as_ref().unwrap());
            }
            self.ctx.BeginDraw();
            self.ctx.Clear(Some(&C(0.0, 0.0, 0.0, 0.0).d()));
            Ok(())
        }
    }

    pub fn end(&self, glass: &[(R, f32, f32)]) -> Result<()> {
        unsafe {
            self.ctx.EndDraw(None, None)?;
            self.ctx.SetTarget(None);
            if let Some(c) = &self.comp {
                let mut last = c.glass_state.borrow_mut();
                for (i, g) in c.glass.iter().enumerate() {
                    if last.get(i) == glass.get(i) {
                        continue;
                    }
                    if let Some((r, rad, op)) = glass.get(i) {
                        let s = self.scale;
                        let size = Vector2 {
                            X: (r.w * s).max(0.0),
                            Y: (r.h * s).max(0.0),
                        };
                        g.sprite.SetOffset(Vector3 {
                            X: r.x * s,
                            Y: r.y * s,
                            Z: 0.0,
                        })?;
                        g.sprite.SetSize(size)?;
                        g.geo.SetSize(size)?;
                        g.geo.SetCornerRadius(Vector2 {
                            X: rad * s,
                            Y: rad * s,
                        })?;
                        g.sprite.SetOpacity(op.clamp(0.0, 1.0))?;
                        g.sprite.SetIsVisible(*op > 0.01)?;
                    } else {
                        g.sprite.SetIsVisible(false)?;
                    }
                }
                last.clear();
                last.extend_from_slice(glass);
                c.swap.Present(1, DXGI_PRESENT(0)).ok()?;
            }
            Ok(())
        }
    }

    /// Render exactly the selected pixels, without overlay controls or handles.
    pub(crate) fn raster(&self, width: u32, height: u32, draw: impl FnOnce()) -> Result<Vec<u8>> {
        unsafe {
            let size = D2D_SIZE_U { width, height };
            let mut props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: pf(),
                dpiX: 96. * self.scale,
                dpiY: 96. * self.scale,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
                ..Default::default()
            };
            let target = self.ctx.CreateBitmap(size, None, 0, &props)?;
            self.ctx.SetTarget(&target);
            self.ctx.BeginDraw();
            self.ctx.Clear(Some(&C(0., 0., 0., 1.).d()));
            draw();
            let done = self.ctx.EndDraw(None, None);
            self.ctx.SetTarget(None);
            done?;
            props.bitmapOptions = D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW;
            let cpu = self.ctx.CreateBitmap(size, None, 0, &props)?;
            cpu.CopyFromBitmap(None, &target, None)?;
            let map = cpu.Map(D2D1_MAP_OPTIONS_READ)?;
            let mut bytes = Vec::with_capacity(width as usize * height as usize * 4);
            for row in 0..height as usize {
                bytes.extend_from_slice(std::slice::from_raw_parts(
                    map.bits.add(row * map.pitch as usize),
                    width as usize * 4,
                ));
            }
            cpu.Unmap()?;
            Ok(bytes)
        }
    }

    pub(crate) fn write_png(
        &self,
        path: &std::path::Path,
        w: u32,
        h: u32,
        bytes: &[u8],
    ) -> Result<()> {
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) * 4 != bytes.len() as u64 {
            return Err(Error::from(E_INVALIDARG));
        }
        unsafe {
            let stream = self.wic.CreateStream()?;
            stream.InitializeFromFilename(&HSTRING::from(path.as_os_str()), GENERIC_WRITE.0)?;
            let encoder = self
                .wic
                .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.ok_or_else(Error::empty)?;
            frame.Initialize(None)?;
            frame.SetSize(w, h)?;
            let mut format = GUID_WICPixelFormat32bppBGRA;
            frame.SetPixelFormat(&mut format)?;
            if format != GUID_WICPixelFormat32bppBGRA {
                return Err(Error::from(E_FAIL));
            }
            frame.WritePixels(h, w * 4, bytes)?;
            frame.Commit()?;
            encoder.Commit()
        }
    }
    /// Speichert das Offscreen-Bild als PNG.
    pub fn save_png(&self, path: &str) -> Result<()> {
        unsafe {
            let src = self.offscreen.as_ref().unwrap();
            let sz = src.GetPixelSize();
            let p = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: pf(),
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let cpu = self.ctx.CreateBitmap(sz, None, 0, &p)?;
            cpu.CopyFromBitmap(None, src, None)?;
            let m = cpu.Map(D2D1_MAP_OPTIONS_READ)?;
            let data = std::slice::from_raw_parts(m.bits, (m.pitch * sz.height) as usize);
            let st = self.wic.CreateStream()?;
            st.InitializeFromFilename(&HSTRING::from(path), GENERIC_WRITE.0)?;
            let enc = self
                .wic
                .CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            enc.Initialize(&st, WICBitmapEncoderNoCache)?;
            let mut fr = None;
            enc.CreateNewFrame(&mut fr, std::ptr::null_mut())?;
            let fr = fr.unwrap();
            fr.Initialize(None)?;
            fr.SetSize(sz.width, sz.height)?;
            let mut f = GUID_WICPixelFormat32bppBGRA;
            fr.SetPixelFormat(&mut f)?;
            fr.WritePixels(sz.height, m.pitch, data)?;
            fr.Commit()?;
            enc.Commit()?;
            cpu.Unmap()
        }
    }

    pub fn bitmap(&self, w: u32, h: u32, bgra: &[u8]) -> Result<Bmp> {
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > bgra.len() as u64 / 4 {
            return Err(Error::from(E_INVALIDARG));
        }
        let p = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: pf(),
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        unsafe {
            self.ctx.CreateBitmap(
                D2D_SIZE_U {
                    width: w,
                    height: h,
                },
                Some(bgra.as_ptr() as _),
                w * 4,
                &p,
            )
        }
    }

    fn b(&self, c: C) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&c.d()) };
        &self.brush
    }

    pub fn wallpaper(&self) -> Result<(Bmp, Bmp)> {
        unsafe {
            let stream = windows::Win32::UI::Shell::SHCreateMemStream(Some(include_bytes!(
                "../assets/Brandung.png"
            )))
            .ok_or_else(Error::empty)?;
            let fr = self
                .wic
                .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?
                .GetFrame(0)?;
            let cv = self.wic.CreateFormatConverter()?;
            cv.Initialize(
                &fr,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let clear = self.ctx.CreateBitmapFromWicBitmap(&cv, None)?;
            let sc = self.wic.CreateBitmapScaler()?;
            sc.Initialize(&cv, 47, 26, WICBitmapInterpolationModeFant)?;
            let frost = self.ctx.CreateBitmapFromWicBitmap(&sc, None)?;
            Ok((clear, frost))
        }
    }

    pub fn glass_text(&self, label: &str, r: R, size: f32, dark: bool) {
        let s = size / 150.;
        let Some(l) = self.layout(label, r.w, r.h, size, 650, 1) else {
            return;
        };
        let navy = C(0.06, 0.17, 0.43, 1.);
        let point = |x: f32, y: f32| Vector2 {
            X: r.x + x * s,
            Y: r.y + y * s,
        };
        let draw = |x, y, c| unsafe {
            self.ctx
                .DrawTextLayout(point(x, y), &l, self.b(c), D2D1_DRAW_TEXT_OPTIONS_NONE)
        };
        for i in 0..15 {
            let a = i as f32 * std::f32::consts::TAU / 15.;
            draw(5. * a.cos(), 6. + 5. * a.sin(), navy.a(0.022));
        }
        draw(0., 2.8, navy.a(0.38));
        draw(0., 1.4, C::WHITE.a(0.9));
        draw(0., -1.6, C::WHITE);
        draw(-1., 0., C::WHITE.a(0.7));
        let b = if dark {
            C(0.31, 0.57, 0.93, 1.)
        } else {
            C(0.56, 0.74, 0.97, 1.)
        };
        if let Ok(brush) = self.linear(
            (r.cx() - size * 0.1, r.cy() - size * 0.32),
            (r.cx() + size * 0.05, r.cy() + size * 0.36),
            &[
                (0., C::WHITE),
                (0.37, b.mix(C::WHITE, 0.50)),
                (0.66, b),
                (1., C::WHITE),
            ],
        ) {
            unsafe {
                self.ctx
                    .DrawTextLayout(point(0., 0.), &l, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE)
            }
        }
    }

    /// Eine wandernde Glanzkante auf den Ziffern, ohne eigene Fontdatei.
    pub fn clock_face(&self, text: &str, r: R, size: f32, light: f32, dark: bool) {
        let Some(layout) = self.layout(text, r.w, r.h, size, 610, 1) else {
            return;
        };
        let white = C::WHITE;
        let deep = C(0.022, 0.07, 0.09, 1.);
        let ice = C(0.67, 0.85, 0.88, 1.);
        let pearl = C(1., 0.92, 0.79, 1.);
        let (top, low, glint) = if dark {
            (white, ice, pearl)
        } else {
            (deep, C(0.075, 0.19, 0.24, 1.), C(0.16, 0.28, 0.32, 1.))
        };
        let stops = [
            (0., top),
            (0.37, top.mix(low, 0.15)),
            (0.62, low),
            (0.83, top),
            (1., glint),
        ];
        let base = self.linear(
            (r.cx() - size * 0.04, r.cy() - size * 0.36),
            (r.cx() + size * 0.07, r.cy() + size * 0.37),
            &stops,
        );
        unsafe {
            let draw = |dy: f32, brush: &ID2D1Brush| {
                self.ctx.DrawTextLayout(
                    Vector2 {
                        X: r.x,
                        Y: r.y + dy,
                    },
                    &layout,
                    brush,
                    D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
                )
            };
            draw(size * 0.033, self.b(deep.a(0.21)));
            draw(size * 0.014, self.b(deep.a(0.28)));
            draw(-0.75, self.b(white.a(0.78)));
            if let Ok(b) = base {
                draw(0., &b)
            } else {
                draw(0., self.b(top))
            }
            if light >= 0. {
                let center = r.x + light * r.w;
                let band = [
                    (0., white.a(0.)),
                    (0.42, glint.a(0.12)),
                    (0.50, white.a(if dark { 0.65 } else { 0.23 })),
                    (0.57, glint.a(0.12)),
                    (1., white.a(0.)),
                ];
                if let Ok(b) = self.linear(
                    (center - 62., r.cy() - 24.),
                    (center + 62., r.cy() + 24.),
                    &band,
                ) {
                    draw(0., &b);
                }
            }
        }
    }

    pub fn defocus(&self, scene: &Bmp, amount: f32) -> Result<()> {
        unsafe {
            let effect = self.ctx.CreateEffect(&CLSID_D2D1GaussianBlur)?;
            effect.SetInput(0, scene, true);
            effect.SetValue(
                D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
                D2D1_PROPERTY_TYPE_FLOAT,
                &(amount * 3.8).to_ne_bytes(),
            )?;
            effect.SetValue(
                D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
                D2D1_PROPERTY_TYPE_ENUM,
                &D2D1_BORDER_MODE_HARD.0.to_ne_bytes(),
            )?;
            effect.SetValue(
                D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION.0 as u32,
                D2D1_PROPERTY_TYPE_ENUM,
                &D2D1_GAUSSIANBLUR_OPTIMIZATION_SPEED.0.to_ne_bytes(),
            )?;
            self.ctx.DrawImage(
                &effect.GetOutput()?,
                None,
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            Ok(())
        }
    }

    pub fn fill(&self, r: R, rad: f32, c: C) {
        if r.w > 0.0 && r.h > 0.0 {
            unsafe {
                self.ctx
                    .FillRoundedRectangle(&r.rr(rad.min(r.w / 2.0).min(r.h / 2.0)), self.b(c))
            }
        }
    }
    pub fn stroke(&self, r: R, rad: f32, c: C, w: f32) {
        unsafe {
            self.ctx
                .DrawRoundedRectangle(&r.rr(rad), self.b(c), w, None)
        }
    }
    pub fn circle(&self, x: f32, y: f32, r: f32, c: C) {
        unsafe {
            self.ctx.FillEllipse(
                &D2D1_ELLIPSE {
                    point: Vector2 { X: x, Y: y },
                    radiusX: r,
                    radiusY: r,
                },
                self.b(c),
            )
        }
    }
    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, c: C, w: f32) {
        unsafe {
            self.ctx.DrawLine(
                Vector2 { X: x0, Y: y0 },
                Vector2 { X: x1, Y: y1 },
                self.b(c),
                w,
                &self.round,
            )
        }
    }
    /// Zeichnet das Menü in eine wiederverwendbare Textur im Grafikspeicher.
    /// Beim Schließen kann die Bedienlogik unmittelbar freigegeben werden.
    pub fn layer(&self, r: R, reuse: Option<Bmp>, paint: impl FnOnce()) -> Result<Bmp> {
        unsafe {
            let prev = self.ctx.GetTarget()?;
            let b = if let Some(b) = reuse {
                b
            } else {
                let p = D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: pf(),
                    dpiX: 96. * self.scale,
                    dpiY: 96. * self.scale,
                    bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
                    ..Default::default()
                };
                let size = D2D_SIZE_U {
                    width: (r.w * self.scale).ceil() as u32,
                    height: (r.h * self.scale).ceil() as u32,
                };
                self.ctx.CreateBitmap(size, None, 0, &p)?
            };
            self.ctx.SetTarget(&b);
            self.ctx.Clear(Some(&C(0., 0., 0., 0.).d()));
            self.ctx.SetTransform(&Matrix3x2::translation(-r.x, -r.y));
            paint();
            self.ctx.SetTransform(&Matrix3x2::identity());
            self.ctx.SetTarget(&prev);
            Ok(b)
        }
    }

    pub fn linear_image(&self, b: &Bmp, r: R, op: f32) {
        unsafe {
            self.ctx.DrawBitmap(
                b,
                Some(&r.d()),
                op,
                D2D1_INTERPOLATION_MODE_LINEAR,
                None,
                None,
            )
        }
    }
    pub fn image(&self, b: &Bmp, r: R, op: f32) {
        unsafe {
            self.ctx.DrawBitmap(
                b,
                Some(&r.d()),
                op,
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                None,
                None,
            )
        }
    }

    fn stops(&self, st: &[(f32, C)]) -> Result<ID2D1GradientStopCollection> {
        let mut h = DefaultHasher::new();
        for (p, c) in st {
            for x in [*p, c.0, c.1, c.2, c.3] {
                h.write_u32(x.to_bits())
            }
        }
        let (k, now) = (h.finish(), self.frame.get());
        if let Some(x) = self.grads.borrow_mut().get_mut(&k) {
            x.1 = now;
            return Ok(x.0.clone());
        }
        let v: Vec<_> = st
            .iter()
            .map(|(p, c)| D2D1_GRADIENT_STOP {
                position: *p,
                color: c.d(),
            })
            .collect();
        let rt: ID2D1RenderTarget = self.ctx.cast()?;
        let c =
            unsafe { rt.CreateGradientStopCollection(&v, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)? };
        self.grads.borrow_mut().insert(k, (c.clone(), now));
        Ok(c)
    }
    fn linear(
        &self,
        a: (f32, f32),
        b: (f32, f32),
        st: &[(f32, C)],
    ) -> Result<ID2D1LinearGradientBrush> {
        let p = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2 { X: a.0, Y: a.1 },
            endPoint: Vector2 { X: b.0, Y: b.1 },
        };
        unsafe {
            self.ctx
                .CreateLinearGradientBrush(&p, None, &self.stops(st)?)
        }
    }
    pub fn fill_v(&self, r: R, rad: f32, top: C, bot: C) {
        if let Ok(b) = self.linear((0.0, r.y), (0.0, r.bottom()), &[(0.0, top), (1.0, bot)]) {
            unsafe { self.ctx.FillRoundedRectangle(&r.rr(rad), &b) }
        }
    }
    pub fn stroke_v(&self, r: R, rad: f32, top: C, bot: C, w: f32) {
        if let Ok(b) = self.linear((0.0, r.y), (0.0, r.bottom()), &[(0.0, top), (1.0, bot)]) {
            unsafe { self.ctx.DrawRoundedRectangle(&r.rr(rad), &b, w, None) }
        }
    }
    /// Zwei spiegelnde Lichtkanten und der zurückgesetzte innere Schliff.
    pub fn rim(&self, r: R, k: f32) {
        let w = C::WHITE;
        let ice = C(0.69, 0.93, 1., 1.);
        let a = (r.x, r.y);
        let b = (r.right(), r.bottom());
        let edge = [
            (0., w.a(0.92)),
            (0.12, w.a(0.40)),
            (0.28, ice.a(0.16)),
            (0.52, w.a(0.29)),
            (0.75, w.a(0.10)),
            (0.91, ice.a(0.37)),
            (1., w.a(0.72)),
        ];
        if let Ok(brush) = self.linear(a, b, &edge) {
            unsafe { self.ctx.DrawRoundedRectangle(&r.rr(k), &brush, 1.05, None) }
        }
        let inner = [
            (0., w.a(0.25)),
            (0.24, w.a(0.03)),
            (0.80, ice.a(0.025)),
            (1., ice.a(0.21)),
        ];
        if let Ok(brush) = self.linear(a, b, &inner) {
            unsafe {
                self.ctx
                    .DrawRoundedRectangle(&r.grow(-1.45).rr(k - 1.45), &brush, 1.75, None)
            }
        }
        self.stroke_v(
            r.grow(-2.6),
            k - 2.6,
            C(0., 0.04, 0.1, 0.12),
            w.a(0.07),
            0.8,
        );
    }
    /// Weicher Lichtfleck.
    pub fn glow(&self, x: f32, y: f32, rx: f32, ry: f32, c: C) {
        let Ok(s) = self.stops(&[(0.0, c), (0.45, c.a(0.38)), (1.0, c.a(0.0))]) else {
            return;
        };
        let p = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: Vector2 { X: x, Y: y },
            gradientOriginOffset: Vector2::default(),
            radiusX: rx,
            radiusY: ry,
        };
        unsafe {
            if let Ok(b) = self.ctx.CreateRadialGradientBrush(&p, None, &s) {
                self.ctx.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: Vector2 { X: x, Y: y },
                        radiusX: rx,
                        radiusY: ry,
                    },
                    &b,
                )
            }
        }
    }
    /// Weicher Schatten nur außerhalb der Fläche, damit das Glas klar bleibt.
    pub fn shadow(&self, r: R, rad: f32, op: f32) {
        for i in 0..14 {
            let t = i as f32 / 14.0;
            let mut q = r.grow(i as f32 + 0.5);
            q.y += 1.5 * t;
            self.stroke(
                q,
                rad + i as f32 + 0.5,
                C(0.0, 0.0, 0.0, 0.17 * op * (1.0 - t) * (1.0 - t)),
                1.3,
            );
        }
    }

    pub fn arc(&self, cx: f32, cy: f32, rad: f32, frac: f32, c: C, w: f32) {
        let frac = frac.clamp(0.0, 0.9999);
        if frac < 0.004 {
            return;
        }
        let end = -std::f32::consts::FRAC_PI_2 + frac * std::f32::consts::TAU;
        self.path(
            &[(cx, cy - rad)],
            |s| unsafe {
                s.AddArc(&D2D1_ARC_SEGMENT {
                    point: Vector2 {
                        X: cx + rad * end.cos(),
                        Y: cy + rad * end.sin(),
                    },
                    size: D2D_SIZE_F {
                        width: rad,
                        height: rad,
                    },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: if frac > 0.5 {
                        D2D1_ARC_SIZE_LARGE
                    } else {
                        D2D1_ARC_SIZE_SMALL
                    },
                })
            },
            false,
            |g| unsafe { self.ctx.DrawGeometry(g, self.b(c), w, &self.round) },
        );
    }

    fn path(
        &self,
        start: &[(f32, f32)],
        body: impl Fn(&ID2D1GeometrySink),
        closed: bool,
        draw: impl Fn(&ID2D1PathGeometry),
    ) {
        unsafe {
            let Ok(base) = self.fac.cast::<ID2D1Factory>() else {
                return;
            };
            let Ok(g) = base.CreatePathGeometry() else {
                return;
            };
            let Ok(s) = g.Open() else { return };
            s.BeginFigure(
                Vector2 {
                    X: start[0].0,
                    Y: start[0].1,
                },
                if closed {
                    D2D1_FIGURE_BEGIN_FILLED
                } else {
                    D2D1_FIGURE_BEGIN_HOLLOW
                },
            );
            body(&s);
            s.EndFigure(if closed {
                D2D1_FIGURE_END_CLOSED
            } else {
                D2D1_FIGURE_END_OPEN
            });
            if s.Close().is_ok() {
                draw(&g)
            }
        }
    }

    /// Weiche Kurve durch Punkte; gefüllt bis `base` und optional mit Linie.
    pub fn wave(&self, pts: &[(f32, f32)], base: f32, top: C, bot: C, line: Option<(C, f32)>) {
        if pts.len() < 2 {
            return;
        }
        let curve = |s: &ID2D1GeometrySink| {
            // Durchgehende Tangenten in den Wellen, keine waagerechten
            // Absätze. An einem lokalen Maximum bleibt die Tangente flach.
            let tangent = |i: usize| {
                let prev = pts[i.saturating_sub(1)].1;
                let next = pts[(i + 1).min(pts.len() - 1)].1;
                let cur = pts[i].1;
                if (cur - prev) * (next - cur) <= 0. {
                    0.
                } else {
                    (next - prev) / 6.
                }
            };
            for (i, p) in pts.windows(2).enumerate() {
                let dx = (p[1].0 - p[0].0) / 3.;
                unsafe {
                    s.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: Vector2 {
                            X: p[0].0 + dx,
                            Y: p[0].1 + tangent(i),
                        },
                        point2: Vector2 {
                            X: p[1].0 - dx,
                            Y: p[1].1 - tangent(i + 1),
                        },
                        point3: Vector2 {
                            X: p[1].0,
                            Y: p[1].1,
                        },
                    })
                }
            }
        };
        let hi = pts.iter().fold(base, |m, p| m.min(p.1));
        if let Ok(b) = self.linear((0.0, hi), (0.0, base), &[(0.0, top), (1.0, bot)]) {
            let last = pts[pts.len() - 1];
            self.path(
                &[pts[0]],
                |s| {
                    curve(s);
                    unsafe {
                        s.AddLine(Vector2 { X: last.0, Y: base });
                        s.AddLine(Vector2 {
                            X: pts[0].0,
                            Y: base,
                        });
                    }
                },
                true,
                |g| unsafe { self.ctx.FillGeometry(g, &b, None) },
            );
        }
        if let Some((c, w)) = line {
            self.path(&[pts[0]], curve, false, |g| unsafe {
                self.ctx.DrawGeometry(g, self.b(c), w, &self.round)
            });
        }
    }

    /// Alles bis `pop` wird auf das Rechteck zugeschnitten und mit `op` überblendet.
    pub fn push(&self, r: R, rad: f32, op: f32) {
        unsafe {
            let Ok(base) = self.fac.cast::<ID2D1Factory>() else {
                return;
            };
            let g: Option<ID2D1Geometry> = base
                .CreateRoundedRectangleGeometry(&r.rr(rad))
                .ok()
                .and_then(|g| g.cast().ok());
            let mut p = D2D1_LAYER_PARAMETERS1 {
                contentBounds: r.d(),
                geometricMask: ManuallyDrop::new(g),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: op,
                opacityBrush: ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            };
            self.ctx.PushLayer(&p, None);
            ManuallyDrop::drop(&mut p.geometricMask);
        }
    }
    pub fn pop(&self) {
        unsafe { self.ctx.PopLayer() }
    }

    fn fmt(&self, size: f32, weight: i32, icon: bool) -> IDWriteTextFormat {
        let key = ((size * 16.0) as u32, weight, icon);
        self.fmts
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| unsafe {
                let fam = if weight == MONO {
                    w!("Consolas")
                } else if icon {
                    w!("Segoe Fluent Icons")
                } else if size >= 17.0 {
                    w!("Segoe UI Variable Display")
                } else {
                    w!("Segoe UI Variable Text")
                };
                let f = self
                    .dw
                    .CreateTextFormat(
                        fam,
                        None,
                        DWRITE_FONT_WEIGHT(if weight == MONO { 400 } else { weight }),
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        size,
                        w!("de-DE"),
                    )
                    .unwrap();
                let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                if let Ok(sign) = self.dw.CreateEllipsisTrimmingSign(&f) {
                    if !icon {
                        let _ = f.SetTrimming(
                            &DWRITE_TRIMMING {
                                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                                delimiter: 0,
                                delimiterCount: 0,
                            },
                            &sign,
                        );
                    }
                }
                f
            })
            .clone()
    }

    /// Gesetzter Text aus dem Vorrat, sonst neu. `kind`: 0 links, 1 mittig, 2 rechts, 3 zweizeilig, 4 Symbol, 5 zweizeilig links.
    fn layout(
        &self,
        s: &str,
        w: f32,
        h: f32,
        size: f32,
        weight: i32,
        kind: u8,
    ) -> Option<IDWriteTextLayout> {
        let mut k = DefaultHasher::new();
        s.hash(&mut k);
        for x in [w, h, size] {
            k.write_u32(x.to_bits())
        }
        k.write_i32(weight);
        k.write_u8(kind);
        let (k, now) = (k.finish(), self.frame.get());
        if let Some(x) = self.texts.borrow_mut().get_mut(&k) {
            x.1 = now;
            return Some(x.0.clone());
        }
        let u: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let l = self
                .dw
                .CreateTextLayout(&u, &self.fmt(size, weight, kind == 4), w, h)
                .ok()?;
            let _ = l.SetTextAlignment(match kind {
                0 | 5 => DWRITE_TEXT_ALIGNMENT_LEADING,
                2 => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_CENTER,
            });
            if kind == 3 || kind == 5 {
                let _ = l.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK);
                let _ = l.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
            }
            self.texts.borrow_mut().insert(k, (l.clone(), now));
            Some(l)
        }
    }
    fn put(&self, l: Option<IDWriteTextLayout>, r: R, c: C, o: D2D1_DRAW_TEXT_OPTIONS) {
        if let Some(l) = l {
            unsafe {
                self.ctx.DrawTextLayout(
                    Vector2 { X: r.x, Y: r.y },
                    &l,
                    self.b(c),
                    o | D2D1_DRAW_TEXT_OPTIONS_NO_SNAP,
                )
            }
        }
    }
    /// Einzeiliger Text, senkrecht mittig im Rechteck, mit Auslassungspunkten.
    pub fn text(&self, s: &str, r: R, size: f32, weight: i32, c: C, al: Al) {
        if r.w < 2.0 {
            return;
        }
        let kind = match al {
            Al::L => 0,
            Al::M => 1,
            Al::R => 2,
        };
        self.put(
            self.layout(s, r.w, r.h, size, weight, kind),
            r,
            c,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
        );
    }
    pub fn text_block(&self, s: &str, r: R, size: f32, weight: i32, c: C) {
        self.put(
            self.layout(s, r.w, r.h, size, weight, 5),
            r,
            c,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
        );
    }
    pub fn text_w(&self, s: &str, size: f32, weight: i32) -> f32 {
        let mut m = DWRITE_TEXT_METRICS::default();
        if let Some(l) = self.layout(s, 4000.0, 100.0, size, weight, 0) {
            unsafe {
                let _ = l.GetMetrics(&mut m);
            }
        }
        m.widthIncludingTrailingWhitespace
    }
    pub fn icon(&self, g: char, cx: f32, cy: f32, size: f32, c: C) {
        let r = R::mid(cx, cy, size * 2.0, size * 2.0);
        self.put(
            self.layout(g.encode_utf8(&mut [0; 4]), r.w, r.h, size, 400, 4),
            r,
            c,
            D2D1_DRAW_TEXT_OPTIONS_NONE,
        );
    }
}
