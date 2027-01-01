//! Eigenes Cover für Sitzungen ohne Albumgrafik und eine Platte mit
//! konzentrischen Rillen. Beide Texturen entstehen einmal pro Grafikgerät.
use super::*;

const RES: u32 = 320;
fn texture(g: &Gfx, sample: impl Fn(f32, f32) -> C) -> Option<Bmp> {
    let mut px = Vec::with_capacity((RES * RES * 4) as usize);
    for j in 0..RES {
        for i in 0..RES {
            let C(r, g, b, a) =
                sample((i as f32 + 0.5) / RES as f32, (j as f32 + 0.5) / RES as f32);
            px.extend([b * a, g * a, r * a, a].map(|v| (v * 255.).round().clamp(0., 255.) as u8));
        }
    }
    g.bitmap(RES, RES, &px).ok()
}
fn sunset(x: f32, y: f32) -> C {
    let (u, v) = (x - 0.545, y - 0.43);
    let radius = (u * u + v * v).sqrt();
    let dusk = C(0.13, 0.07, 0.245, 1.);
    let apricot = C(1., 0.46, 0.19, 1.);
    let rose = C(0.79, 0.165, 0.25, 1.);
    let light = C(1., 0.98, 0.78, 1.);
    let mut c = dusk.mix(rose, (1.8 * y).clamp(0., 1.));
    c = c.mix(apricot, (-radius * radius * 4.2).exp());
    c = c.mix(light, (-radius * radius * 10.).exp() * 0.45);
    let glare = (1. - (radius - 0.226) * 320.).clamp(0., 1.);
    c = c.mix(light.mix(apricot, 0.12 + v * 0.84), glare);
    let seed = ((708.2 * x + 155.3 * y).sin() * 4301.15).fract();
    if y < 0.24 && seed > 0.996 {
        c = light;
    }
    for j in 0..6 {
        let n = j as f32;
        let ridge = 0.56
            + n * 0.079
            + (x * 5.4 + n * 1.63).sin() * 0.087
            + (x * 14.3 + n * 5.7).cos() * 0.016
            + (x * 33. + 1.2 * n).sin() * 0.008
            + (x * 96. + 2. * n).cos() * 0.0026;
        let distance = y - ridge;
        let peak = rose.mix(C(0.039, 0.035, 0.105, 1.), (n * 0.21 + 0.06).min(1.));
        let haze = ((-distance * 20.).exp()).min(1.) * (1. - n * 0.16) * 0.43;
        if distance >= 0. {
            c = peak.mix(apricot, haze);
        }
    }
    let noise = seed * 0.026;
    C(c.0 + noise, c.1 + noise, c.2 + noise, 1.)
}
fn grooves(x: f32, y: f32) -> C {
    let (u, v) = (2. * x - 1., 2. * y - 1.);
    let r = (u * u + v * v).sqrt();
    let angle = v.atan2(u);
    let stripe = (angle + 0.58).cos().abs();
    let gleam =
        0.32 * stripe.powi(24) + 0.085 * stripe.powi(5) + 0.09 * (angle - 0.69).cos().powi(66);
    let grooves = (r * 332. + angle).sin() * 0.029 + (r * 118.).cos() * 0.014;
    let b = (0.066 + grooves + gleam) * (if r > 0.974 { 0.72 } else { 1. });
    let alpha = ((1. - r) * RES as f32 * 0.5).clamp(0., 1.);
    if r < 0.033 {
        return C(0.01, 0.02, 0.028, 1.);
    }
    if r < 0.335 {
        return sunset(0.5 + u * 1.42, 0.5 + v * 1.42);
    }
    if (r - 0.96).abs() < 0.004 {
        return C(0.38, 0.39, 0.41, alpha);
    }
    C(b * 0.94, b, b * 1.125 + 0.02, alpha)
}
impl Gfx {
    pub fn sleeve(&self, r: R) {
        if let Some(b) = self.sleeve.get_or_init(|| texture(self, sunset)) {
            self.image(b, r, 1.);
        }
    }
    pub fn vinyl(&self, r: R) {
        if let Some(b) = self.vinyl.get_or_init(|| texture(self, grooves)) {
            self.image(b, r, 1.);
        }
    }
}
