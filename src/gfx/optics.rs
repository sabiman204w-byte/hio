//! Optische Karten für ein abgerundetes Glas mit konvexem Rand.
//! Rot und Grün verschieben die Hintergrundkoordinaten, die zweite
//! Textur blendet zwischen klarer Kante und satiniertem Kern.
use super::*;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Shape {
    w: u32,
    h: u32,
    k: u32,
}
impl Shape {
    fn new(r: R, k: f32) -> Self {
        // Gleiches Profil für das ganze Ausfahren des Docks.
        let bar = r.h < 96. && r.w > 3. * r.h;
        Self {
            w: if bar { 768 } else { r.w.ceil() as u32 },
            h: if bar {
                ((r.h / 8.).round() * 8.).max(16.) as u32
            } else {
                r.h.ceil() as u32
            },
            k: if bar {
                (k / 3.).round() as u32 * 3
            } else {
                k.round() as u32
            },
        }
    }
    fn texel(self, x: f32, y: f32) -> ([u8; 4], [u8; 4], [u8; 4]) {
        let k = self.k as f32;
        let (cx, cy) = (self.w as f32 * 0.5, self.h as f32 * 0.5);
        let (u, v) = (x - cx, y - cy);
        let (a, b) = (u.abs() - cx + k, v.abs() - cy + k);
        let ax = a.max(0.);
        let by = b.max(0.);
        let len = (ax * ax + by * by).sqrt();
        let d = (k - len - a.max(b).min(0.)).max(0.);
        let bevel = (k * 0.60).clamp(5., 17.);
        if d >= bevel {
            return ([0, 128, 128, 255], [0, 0, 0, 14], [0; 4]);
        }
        let (nx, ny) = if len > 0. {
            (-u.signum() * ax / len, -v.signum() * by / len)
        } else if a > b {
            (-u.signum(), 0.)
        } else {
            (0., -v.signum())
        };
        // Snellius, Luft -> Glas mit n=1,47. Aus dem Sinus des
        // Einfallswinkels folgt der seitliche Versatz des Lichtstrahls.
        let t = 1. - d / bevel;
        let sin_i = t * t;
        let cos_i = (1. - sin_i * sin_i).max(0.).sqrt();
        let sin_t = sin_i / 1.47;
        let cos_t = (1. - sin_t * sin_t).sqrt();
        let dx = (sin_i * cos_t - cos_i * sin_t) / (cos_i * cos_t + sin_i * sin_t).max(0.01);
        let channel = |n: f32| (127.5 + 116. * dx * n).round().clamp(0., 255.) as u8;
        let warp = [0, channel(ny), channel(nx), 255];
        let mix = crate::gfx::smooth((t - 0.09) / 0.82);
        let mask = [0, 0, 0, (14. + 241. * mix) as u8];
        let light = (nx * 0.62 + ny * 0.78).abs().powi(5);
        let edge = 1. / (1. + ((d - 0.95) * 1.62).powi(2));
        let focus = 1. / (1. + ((d - 3.85) * 0.92).powi(2));
        let alpha =
            ((0.26 + 0.74 * light) * (0.42 * edge + 0.24 * focus + 0.07 * t) * 255.).round() as u8;
        let gloss = [
            alpha,
            (alpha as f32 * 0.985) as u8,
            (alpha as f32 * 0.83) as u8,
            alpha,
        ];
        (warp, mask, gloss)
    }
}
struct Lens {
    shape: Shape,
    photo: ID2D1Effect,
    coords: ID2D1Effect,
    mask: ID2D1Effect,
    refract: ID2D1Effect,
    result: ID2D1Image,
    gloss: Bmp,
}
impl Lens {
    fn new(g: &Gfx, shape: Shape, wall: &Bmp) -> Result<Self> {
        let Shape { w, h, .. } = shape;
        let mut pixels = [vec![], vec![], vec![]];
        for v in &mut pixels {
            v.reserve((w * h * 4) as usize);
        }
        for y in 0..h {
            for x in 0..w {
                let (d, m, c) = shape.texel(x as f32 + 0.5, y as f32 + 0.5);
                pixels[0].extend_from_slice(&d);
                pixels[1].extend_from_slice(&m);
                pixels[2].extend_from_slice(&c);
            }
        }
        unsafe {
            let transform = |src: &Bmp| -> Result<ID2D1Effect> {
                let e = g.ctx.CreateEffect(&CLSID_D2D12DAffineTransform)?;
                e.SetInput(0, src, true);
                Ok(e)
            };
            let photo = transform(wall)?;
            let coords = transform(&g.bitmap(w, h, &pixels[0])?)?;
            let mask = transform(&g.bitmap(w, h, &pixels[1])?)?;
            let gloss = g.bitmap(w, h, &pixels[2])?;
            let refract = displacement(g)?;
            refract.SetInput(0, &photo.GetOutput()?, true);
            refract.SetInput(1, &coords.GetOutput()?, true);
            let blend = g.ctx.CreateEffect(&CLSID_D2D1AlphaMask)?;
            blend.SetInput(0, &refract.GetOutput()?, true);
            blend.SetInput(1, &mask.GetOutput()?, true);
            Ok(Self {
                shape,
                photo,
                coords,
                mask,
                refract,
                result: blend.GetOutput()?,
                gloss,
            })
        }
    }
    fn matrix(effect: &ID2D1Effect, sx: f32, sy: f32, x: f32, y: f32) -> Result<()> {
        let values = [sx, 0., 0., sy, x, y].map(f32::to_ne_bytes);
        unsafe {
            effect.SetValue(
                D2D1_2DAFFINETRANSFORM_PROP_TRANSFORM_MATRIX.0 as u32,
                D2D1_PROPERTY_TYPE_MATRIX_3X2,
                values.as_flattened(),
            )
        }
    }
    fn draw(&self, g: &Gfx, src: &Bmp, b: R, r: R, energy: f32) -> Result<()> {
        unsafe {
            // Direct2D interpretiert die Rohpixel in den Effekt-Eingängen
            // in Ziel-DPI. Die Translation bleibt in logischen DIPs.
            let sz = src.GetPixelSize();
            Self::matrix(
                &self.photo,
                b.w * g.scale / sz.width as f32,
                b.h * g.scale / sz.height as f32,
                b.x - r.x,
                b.y - r.y,
            )?;
            for e in [&self.coords, &self.mask] {
                Self::matrix(
                    e,
                    r.w * g.scale / self.shape.w as f32,
                    r.h * g.scale / self.shape.h as f32,
                    0.,
                    0.,
                )?;
            }
            let power = (33. + energy * 14.) * (self.shape.k as f32 / 20.).clamp(0.52, 1.35);
            self.refract.SetValue(
                D2D1_DISPLACEMENTMAP_PROP_SCALE.0 as u32,
                D2D1_PROPERTY_TYPE_FLOAT,
                &power.to_ne_bytes(),
            )?;
            g.ctx.DrawImage(
                &self.result,
                Some(&Vector2 { X: r.x, Y: r.y }),
                Some(&R::new(0., 0., r.w, r.h).d()),
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            Ok(())
        }
    }
}
fn displacement(g: &Gfx) -> Result<ID2D1Effect> {
    unsafe {
        let effect = g.ctx.CreateEffect(&CLSID_D2D1DisplacementMap)?;
        for (p, c) in [
            (
                D2D1_DISPLACEMENTMAP_PROP_X_CHANNEL_SELECT,
                D2D1_CHANNEL_SELECTOR_R,
            ),
            (
                D2D1_DISPLACEMENTMAP_PROP_Y_CHANNEL_SELECT,
                D2D1_CHANNEL_SELECTOR_G,
            ),
        ] {
            effect.SetValue(p.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &c.0.to_ne_bytes())?;
        }
        Ok(effect)
    }
}

/// Die Linsenbewegung hebt nur den oberen Teil des Docks an. Die Textur
/// enthält ein glattes Wellenprofil, die Symbole selbst bleiben unverzerrt.
pub(super) struct Crest {
    source: Option<Bmp>,
    size: (f32, f32, f32),
    shift: ID2D1Effect,
    effect: ID2D1Effect,
    image: ID2D1Image,
}
impl Crest {
    fn new(g: &Gfx) -> Result<Self> {
        let (w, h) = (1024, 64);
        let mut pixels = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            let taper = 1. - crate::gfx::smooth((y as f32 / 64. - 0.30) / 0.46);
            for x in 0..w {
                let t = (x as f32 + 0.5 - 512.) / 31.;
                let amount = (-t * t).exp() * taper;
                let red = (127.5 - 22. * t * amount).round() as u8;
                let green = (127.5 + 127. * amount).round() as u8;
                pixels.extend_from_slice(&[0, green, red, 255]);
            }
        }
        unsafe {
            let shift = g.ctx.CreateEffect(&CLSID_D2D12DAffineTransform)?;
            shift.SetInput(0, &g.bitmap(w as u32, h as u32, &pixels)?, true);
            let effect = displacement(g)?;
            effect.SetInput(1, &shift.GetOutput()?, true);
            let image = effect.GetOutput()?;
            Ok(Self {
                source: None,
                size: Default::default(),
                shift,
                effect,
                image,
            })
        }
    }
}
#[derive(Default)]
pub(super) struct Cache(VecDeque<Lens>);
impl Gfx {
    pub fn crest(&self, frame: R, center: f32, power: f32, paint: impl FnOnce()) -> Result<()> {
        let mut slot = self.crest.borrow_mut();
        if slot.is_none() {
            *slot = Some(Crest::new(self)?);
        }
        let crest = slot.as_mut().unwrap();
        let size = (frame.w, frame.h, self.scale);
        let reuse = crest.source.take().filter(|_| crest.size == size);
        let sx = 2.28_f32.max((frame.w + 8.) / 512.);
        Lens::matrix(
            &crest.shift,
            sx * self.scale,
            frame.h * self.scale / 64.,
            center - frame.x - 512. * sx,
            0.,
        )?;
        unsafe {
            crest.effect.SetValue(
                D2D1_DISPLACEMENTMAP_PROP_SCALE.0 as u32,
                D2D1_PROPERTY_TYPE_FLOAT,
                &power.to_ne_bytes(),
            )?;
            let src = self.layer(frame, reuse, paint)?;
            crest.effect.SetInput(0, &src, true);
            self.ctx.DrawImage(
                &crest.image,
                Some(&Vector2 {
                    X: frame.x,
                    Y: frame.y,
                }),
                Some(&R::new(0., 0., frame.w, frame.h).d()),
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            crest.source = Some(src);
            crest.size = size;
        }
        Ok(())
    }
    pub fn lens(&self, wall: &Bmp, b: R, r: R, k: f32, energy: f32, home: bool) -> Result<Bmp> {
        let shape = Shape::new(r, k);
        let mut cache = self.optics.borrow_mut();
        let q = &mut cache.0;
        if let Some(i) = q.iter().position(|l| l.shape == shape) {
            q.swap(0, i)
        } else {
            let lens = Lens::new(self, shape, wall)?;
            q.push_front(lens);
            q.truncate(12);
        }
        let lens = &q[0];
        if home {
            lens.draw(self, wall, b, r, energy)?;
        }
        Ok(lens.gloss.clone())
    }
    pub fn glint(&self, r: R, k: f32, x: f32, y: f32, energy: f32) {
        let Ok(stops) = self.stops(&[
            (0., C::WHITE.a(energy)),
            (0.4, C(0.79, 0.96, 1., 0.43 * energy)),
            (1., C::WHITE.a(0.)),
        ]) else {
            return;
        };
        let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center: Vector2 { X: x, Y: y },
            gradientOriginOffset: Default::default(),
            radiusX: (r.w * 0.54).clamp(95., 238.),
            radiusY: r.h.max(125.),
        };
        unsafe {
            if let Ok(brush) = self.ctx.CreateRadialGradientBrush(&props, None, &stops) {
                self.ctx.DrawRoundedRectangle(&r.rr(k), &brush, 1.65, None);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lens_bends_inwards_and_preserves_center() {
        let s = Shape {
            w: 200,
            h: 100,
            k: 25,
        };
        let at = |x| s.texel(x, 50.).0[2];
        assert!(at(0.5) > at(3.) && at(3.) > at(9.));
        assert_eq!(at(100.), 128);
        assert!(at(199.5) < at(197.) && at(197.) < 128);
        let corner = s.texel(8., 8.).0;
        assert!(corner[1] > 128 && corner[2] > 128);
    }
}
