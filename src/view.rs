//! Alle Koordinaten in DIPs. Zeichnen und Trefferflächen stammen aus
//! demselben Layout, auch während der Dock-Animation.
use crate::{catalog::Kind, gfx::*, state::*, system::Net};

use crate::motion::smooth;
use Act::*;
use Al::{L, M};
use Page as P;
const W: C = C::WHITE;
const INK: C = C(0.035, 0.10, 0.225, 1.);
const BLUE: C = C(0.11, 0.36, 0.92, 1.);
const MINT: C = C(0.29, 0.98, 0.85, 1.);
const SUN: C = C(1., 0.58, 0.17, 1.);
const NIGHT: C = C(0.034, 0.053, 0.095, 1.);
fn rgb(hex: u32) -> C {
    C(
        ((hex >> 16) & 255) as f32 / 255.,
        ((hex >> 8) & 255) as f32 / 255.,
        (hex & 255) as f32 / 255.,
        1.,
    )
}
#[derive(Default)]
pub struct Frame {
    pub preview: Option<crate::thumbnail::Preview>,
    pub tiles: Vec<(usize, R)>,
    pub viewport: (f32, f32),
    pub hits: Vec<(R, Act)>,
    pub glass: Vec<(R, f32, f32)>,
    pub icons: Vec<String>,
    pub regions: Vec<(R, f32)>,
    pub animating: bool,
}
impl Frame {
    pub fn hit(&self, p: (f32, f32)) -> Option<Act> {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.has(p.0, p.1))
            .map(|(_, a)| a.clone())
    }
}
struct View<'a> {
    g: &'a Gfx,
    m: &'a mut Model,
    out: Frame,
    wall: &'a (Bmp, Bmp),
    fg: C,
    sub: C,
    accent: C,
    base: C,
    wash: C,
    dark: bool,
    dt: f32,
    buttons: usize,
}
pub fn draw(g: &Gfx, m: &mut Model, wall: &(Bmp, Bmp), dt: f32) -> Frame {
    draw_pass(g, m, wall, dt, false)
}

// Die hintere Fläche zeigt das Dashboard ohne eine zweite Kopie von Dock,
// Insel und Menüs. Beide Ebenen arbeiten mit demselben Modell.
pub fn background(g: &Gfx, m: &mut Model, wall: &(Bmp, Bmp), dt: f32) -> Frame {
    draw_pass(g, m, wall, dt, true)
}
fn draw_pass(g: &Gfx, m: &mut Model, wall: &(Bmp, Bmp), dt: f32, background: bool) -> Frame {
    let viewport = (g.w, g.h, g.scale, m.home, m.replace);
    if m.motion.viewport.is_some_and(|p| p != viewport) {
        m.motion = Default::default();
    }
    m.motion.viewport = Some(viewport);
    let dark = m.dark();
    let fg = if dark { W } else { INK };
    let mut v = View {
        g,
        m,
        wall,
        out: Frame::default(),
        fg,
        sub: fg.a(if dark { 0.78 } else { 0.72 }),
        accent: if dark { rgb(0x91e2d5) } else { rgb(0x144ec3) },
        base: if dark { rgb(0x121d22) } else { rgb(0xe6eeee) },
        wash: if dark { W.a(0.10) } else { W.a(0.47) },
        dark,
        dt,
        buttons: 0,
    };
    v.out.viewport = (g.w, g.h);
    let still = v.m.still();
    let visible_metrics = v.m.home && v.m.dashboard;
    for (i, (_, value)) in dashboard::quota_values(&v.m.usage.read)
        .into_iter()
        .enumerate()
    {
        let value = value.map(|p| (p as f32 / 100.).clamp(0., 1.));
        if v.m.motion.gauges[i].to(
            value.unwrap_or_default(),
            dt,
            13. + i as f32 * 1.3,
            still || !visible_metrics || value.is_none(),
        ) {
            v.out.animating = true;
            v.m.motion.scene_buttons = None;
        }
    }
    let dim = if background { 0. } else { v.update_panel(dt) };
    if v.m.mouse.0 >= 0. {
        let lamp = &mut v.m.motion.light;
        let f = if lamp.0 <= 0. || v.m.reduce_motion || v.m.prefs.switches[2] {
            1.
        } else {
            1. - (-dt * 32.).exp()
        };
        lamp.0 += (v.m.mouse.0 - lamp.0) * f;
        lamp.1 += (v.m.mouse.1 - lamp.1) * f;
    }
    if v.m.home {
        let screen = v.screen();
        // Unveränderte Widgets hinter einem Menü nur einmal zeichnen.
        // Tasten im Menü behalten ihre Animationsplätze. Beim Schließen
        // sofort die interaktiven Trefferflächen der Szene neu berechnen.
        let reuse = v.m.motion.scene.take();
        let hidden = v.m.page != P::None;
        let ready = v.m.motion.scene_buttons.take().filter(|_| hidden);
        let cursor = v.m.mouse;
        if hidden {
            v.m.mouse = (-500., -500.);
        }
        if dim > 0.001 && !v.m.solid() && !v.m.still() {
            let layer = match (ready, reuse) {
                (Some(count), Some(scene)) => {
                    v.buttons = count;
                    v.m.motion.scene_buttons = Some(count);
                    Ok(scene)
                }
                (_, reuse) => {
                    let animating = std::mem::take(&mut v.out.animating);
                    let result = g.layer(screen, reuse, || v.scene(dt));
                    if result.is_ok() && hidden && !v.out.animating {
                        v.m.motion.scene_buttons = Some(v.buttons);
                    }
                    v.out.animating |= animating;
                    result
                }
            };
            if let Ok(scene) = layer {
                if g.defocus(&scene, dim).is_err() {
                    g.linear_image(&scene, screen, 1.)
                }
                v.m.motion.scene = Some(scene);
            } else {
                v.scene(dt)
            }
        } else {
            v.scene(dt)
        }
        v.m.mouse = cursor;
        if hidden {
            v.out.hits.clear();
            v.out.tiles.clear();
        }
        if dim > 0. {
            g.fill(v.screen(), 0., NIGHT.a(0.30 * dim));
        }
        v.top(background);
    }
    if background {
        v.m.motion.buttons.truncate(v.buttons);
        return v.out;
    }
    let elapsed =
        v.m.startup
            .as_ref()
            .map(|s| s.since.elapsed().as_secs_f32());
    if elapsed.is_some_and(|t| t >= Startup::DURATION || v.m.still()) {
        v.m.startup = None;
    }
    if v.m.startup.is_some() {
        v.m.island = 0.;
        v.m.motion.notch = Default::default();
        v.startup(elapsed.unwrap_or_default());
    } else if v.m.home || (v.m.replace && !v.m.covered) {
        v.island(dt)
    } else {
        v.m.motion.notch = Default::default();
        v.m.motion.notice = Default::default();
        v.m.island = 0.;
    }
    v.panel();
    v.dock(dt);
    if let Some(((x, y), at)) = v.m.ripple {
        let t = at.elapsed().as_secs_f32() / 0.37;
        if t < 1. && !v.m.still() && !v.m.solid() {
            let u = 1. - t;
            let rad = 3. + 28. * (1. - u * u);
            g.glow(x, y, rad * 1.25, rad, W.a(0.28 * u * u));
            g.stroke(
                R::mid(x, y, rad * 2., rad * 2.),
                rad,
                W.a(0.43 * u * u),
                0.9,
            );
            v.out.animating = true
        } else {
            v.m.ripple = None
        }
    }
    if let Some((msg, _)) =
        v.m.toast
            .as_ref()
            .filter(|_| !v.m.home && (!v.m.replace || v.m.covered && v.m.page == P::None))
    {
        let w = (g.text_w(msg, 14., 600) + 44.).min(g.w - 12.);
        let y = g.h - 118.;
        let r = R::mid(g.w / 2., y, w, 37.);
        g.fill(r, 19., NIGHT.a(0.94));
        g.text(msg, r.grow(-6.), 14., 600, W, M);
        v.out.regions.push((r, 19.));
    }
    v.m.motion.buttons.truncate(v.buttons);
    v.out
}
impl View<'_> {
    fn scene(&mut self, dt: f32) {
        self.wallpaper();
        if self.m.dashboard {
            self.dashboard(dt)
        } else {
            self.desktop()
        }
    }
    fn hot(&self, r: R) -> bool {
        r.has(self.m.mouse.0, self.m.mouse.1)
    }
    fn hit(&mut self, r: R, a: Act) {
        self.out.hits.push((r, a))
    }
    fn screen(&self) -> R {
        R::new(0., 0., self.g.w, self.g.h)
    }
    fn crop(&self) -> R {
        let (w, h) = (self.g.w, self.g.h);
        let f = (w / 16.).max(h / 9.);
        R::mid(8. * f, h / 2., 16. * f, 9. * f)
    }
    fn wallpaper(&self) {
        let g = self.g;
        g.image(&self.wall.0, self.crop(), 1.);
        g.fill_v(
            self.screen(),
            0.,
            rgb(0x020d14).a(0.15),
            rgb(0x021626).a(0.08),
        );
        g.fill_v(
            R::new(0., 0., g.w, 72.),
            0.,
            rgb(0x020c12).a(0.35),
            NIGHT.a(0.),
        );
    }
    // Der Rand bricht das Wallpaper stärker als die matte Mitte. Die
    // verkleinerte Textur wird nur beim Start oder Gerätewechsel erzeugt.
    fn glass(&mut self, r: R, k: f32, c: C, opacity: f32) {
        self.material(r, k, c, opacity, 0.)
    }
    fn material(&mut self, r: R, k: f32, c: C, opacity: f32, energy: f32) {
        let g = self.g;
        g.shadow(r, k, 0.5 + energy * 0.25);
        if !self.m.solid() {
            let b = self.crop();
            let zoom = 1.032 + energy * 0.046;
            let x = (self.m.motion.light.0 - r.cx()).clamp(-r.w * 0.5, r.w * 0.5);
            let y = (self.m.motion.light.1 - r.cy()).clamp(-r.h * 0.5, r.h * 0.5);
            let sample = R::new(
                r.cx() + (b.x - r.cx()) * zoom + energy * x * 0.042,
                r.cy() + (b.y - r.cy()) * zoom + energy * y * 0.052,
                b.w * zoom,
                b.h * zoom,
            );
            // Ohne Windows-Transparenz spiegelt das kompakte Dock die
            // Luma-Szene. Die Compositor-Einstellung des PCs bleibt erhalten.
            let own_scene = self.m.home || self.m.no_backdrop;
            if own_scene {
                let reflection = if self.m.home {
                    1.
                } else if r.h < 96. {
                    0.50
                } else {
                    0.78
                };
                g.push(r, k, reflection);
                g.image(&self.wall.1, sample, 1.);
            } else {
                self.out.glass.push((r, k, 1.))
            }
            let shine = g.lens(&self.wall.0, sample, r, k, energy, own_scene);
            if own_scene {
                g.pop();
            }
            let tint = opacity * 0.63;
            g.fill(r, k, c.a(tint));
            g.fill(r.grow(-3.), k - 3., c.a((opacity - tint) / (1. - tint)));
            g.fill_v(r, k, W.a(if self.dark { 0.09 } else { 0.20 }), W.a(0.005));
            if let Ok(shine) = shine {
                g.push(r, k, 1.);
                g.linear_image(&shine, r, 1.);
                g.pop();
            }
            g.rim(r, k);
        } else {
            g.fill(r, k, c);
            g.stroke_v(r, k, W.a(0.54), W.a(0.22), 0.94);
        }
    }
    fn highlight(&self, r: R, k: f32, x: f32, level: f32) {
        if self.m.solid() || self.m.still() || level < 0.003 {
            return;
        }
        let g = self.g;
        let x = x.clamp(r.x + k * 0.55, r.right() - k * 0.55);
        let y = if r.h < 95. {
            r.y
        } else {
            self.m.motion.light.1.clamp(r.y, r.bottom())
        };
        g.glint(r, k, x, y, level);
        let width = (r.w * 0.45).clamp(60., 147.);
        g.push(r, k, 1.);
        g.glow(x, r.y, width, 48., rgb(0xd8faff).a(0.24 * level));
        g.glow(x, r.y, width * 0.68, 2.4, W.a(0.85 * level));
        g.glow(
            r.cx() + (r.cx() - x) * 0.46,
            r.bottom(),
            width,
            13.,
            rgb(0x83eee4).a(0.14 * level),
        );
        g.pop();
    }
    fn warmth(&mut self, r: R) -> f32 {
        let target = if self.hot(r) { 1. } else { 0. };
        let still = self.m.still();
        let idx = self.buttons;
        self.buttons += 1;
        let states = &mut self.m.motion.buttons;
        if states.len() == idx {
            states.push((r, Default::default()))
        }
        if states[idx].0 != r {
            states[idx] = (r, Default::default())
        }
        let ease = &mut states[idx].1;
        self.out.animating |= ease.to(target, self.dt, 42., still);
        ease.value.clamp(0., 1.)
    }
    fn button_glass(&mut self, r: R, on: bool) -> R {
        let v = self.warmth(r);
        let b = r.grow(if self.m.still() { 0. } else { v * 1.1 });
        let c = if on {
            BLUE.mix(rgb(0x5298fa), v * 0.7)
        } else {
            self.wash
                .mix(if self.dark { W.a(0.21) } else { W.a(0.76) }, v)
        };
        self.g.fill(b, b.h / 2., c);
        if v > 0. {
            self.g
                .stroke_v(b, b.h / 2., W.a(v * 0.51), W.a(v * 0.11), 0.9)
        }
        b
    }
    fn control(&mut self, r: R, glyph: char, a: Act) {
        self.hit(r, a);
        self.button_glass(r, false);
        self.g.icon(glyph, r.cx(), r.cy(), 15., self.fg)
    }
    fn pill(&mut self, r: R, label: &str, a: Act, on: bool) {
        self.hit(r, a);
        self.button_glass(r, on);
        self.g.text(
            label,
            r.grow(-3.),
            13.,
            600,
            if on { W } else { self.fg },
            M,
        )
    }
    fn desktop(&mut self) {
        let g = self.g;

        let (cx, h) = (g.w / 2., g.h);
        let widgets = self.m.prefs.switches[3] && h >= 625.;
        let sz = (h * 0.195).clamp(85., 205.);
        let cy = if widgets { h * 0.291 } else { h * 0.39 };
        let date = R::mid(cx, cy - sz * 0.49, 324., 32.);
        g.text(&self.m.now.label(), date, 19., 600, self.fg, M);
        let face = R::mid(cx, cy, sz * 3.6, sz * 1.35);
        if self.m.high_contrast {
            g.text(&self.m.now.time(), face, sz, 650, self.fg, M)
        } else {
            g.glass_text(&self.m.now.time(), face, sz, self.dark)
        }
        self.hit(face, Show(P::Calendar));
        let bar = R::mid(cx, cy + sz * 0.54 + 31., 248., 44.);
        self.glass(bar, 22., self.base, if self.hot(bar) { 0.69 } else { 0.49 });
        self.hit(bar, Show(P::Search));
        g.icon('', bar.x + 24., bar.cy(), 17., self.fg);
        g.text(
            "Suchen",
            R::new(bar.x + 43., bar.y, 82., 44.),
            15.,
            550,
            self.fg,
            L,
        );
        if self.m.hooks[1] {
            g.text(
                "Strg  Alt  Leertaste",
                R::new(bar.right() - 126., bar.y, 109., 44.),
                11.5,
                550,
                self.sub,
                Al::R,
            )
        }
        if !widgets {
            return;
        }
        let ww = (g.w - 58.).min(796.);
        let y = h - (h * 0.29).clamp(202., 286.);
        let height = (h * 0.158).clamp(112., 144.);
        let small = (ww - 30.) * 0.273;
        let wide = ww - 30. - small * 2.;
        let start = cx - ww / 2.;
        let a = R::new(start, y - height / 2., wide, height);
        let b = R::new(a.right() + 15., a.y, small, height);
        let c = R::new(b.right() + 15., a.y, small, height);
        self.glass(a, 28., rgb(0x0d2147), 0.64);
        self.hit(a, Show(P::Player));
        let album = (height - 30.).min(wide * 0.35);
        self.record(a.x + album * 0.5 + 14., a.cy(), album * 0.48);
        let x = a.x + album + 27.;
        let line = R::new(x, a.cy() - 38., a.right() - x - 14., 23.);
        let media = self.m.sys.media.as_ref();
        g.text(
            media.map(|m| m.title.as_str()).unwrap_or("Musik"),
            line,
            17.,
            650,
            W,
            L,
        );
        g.text(
            media
                .map(|m| m.artist.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Keine Wiedergabe"),
            R {
                y: line.y + 23.,
                ..line
            },
            13.,
            450,
            W.a(0.82),
            L,
        );
        if media.is_some() {
            self.playbuttons(x + line.w.min(140.) / 2., a.cy() + 29., line.w.min(140.), W)
        } else {
            self.hit(
                R::new(x, a.cy() + 13., line.w, 34.),
                Open("shell:My Music".into()),
            );
            g.icon('', x + 8., a.cy() + 30., 15., W);
            g.text(
                "Öffnen",
                R::new(x + 24., a.cy() + 13., line.w - 24., 34.),
                13.,
                600,
                W,
                L,
            );
        }
        self.glass(b, 28., self.base, 0.72);
        self.hit(b, Show(P::Focus));
        let x = b.x + 20.;
        let ring = b.right() - 32.;
        g.circle(ring, b.y + 30., 15., BLUE.a(0.12));
        g.icon('', ring, b.y + 30., 15., self.accent);
        let active = self.m.timer.left > 0;
        g.text(
            "Fokus",
            R::new(x, b.y + 17., b.w - 65., 24.),
            15.,
            600,
            self.fg,
            L,
        );
        let time = self.m.timer.label();
        let idle = format!("{:02}:00", self.m.focus_minutes);
        g.text(
            if active { &time } else { &idle },
            R::new(x, b.cy() - 19., b.w - 24., 44.),
            35.,
            600,
            self.fg,
            L,
        );
        let caption = if self.m.timer.until.is_some() {
            "Pause"
        } else if active {
            "Fortsetzen"
        } else {
            "Starten"
        };
        let row = R::new(x, b.bottom() - 38., b.w - 30., 29.);
        g.icon(
            if self.m.timer.until.is_some() {
                ''
            } else {
                ''
            },
            x + 7.,
            row.cy(),
            12.,
            self.accent,
        );
        g.text(caption, R { x: x + 19., ..row }, 13., 600, self.accent, L);
        self.hit(
            row,
            if active {
                Pause
            } else {
                Timer(self.m.focus_minutes * 60)
            },
        );
        self.glass(c, 28., rgb(0x103471), 0.68);
        self.hit(c, Show(P::Stats));
        let x = c.x + 19.;
        let (used, total) = self.m.sys.ram_gb;
        g.push(c.grow(-2.), 26., 1.);
        let level = (self.m.sys.ram * 0.52 + 0.08) * height;
        let points: Vec<_> = (0..=10)
            .map(|i| {
                let f = i as f32 / 10.;
                (c.x + f * c.w, c.bottom() - level + (7.5 * f).sin() * 7.)
            })
            .collect();
        g.wave(
            &points,
            c.bottom(),
            rgb(0x64d2ff).a(0.53),
            BLUE.a(0.35),
            Some((W.a(0.46), 1.)),
        );
        g.pop();
        g.text(
            "Speicher",
            R::new(x, c.y + 17., c.w - 24., 24.),
            15.,
            600,
            W,
            L,
        );
        g.text(
            &format!("{:.0} %", self.m.sys.ram * 100.),
            R::new(x, c.cy() - 19., c.w - 24., 44.),
            35.,
            600,
            W,
            L,
        );
        g.text(
            &format!("{used:.1} von {total:.0} GB").replace('.', ","),
            R::new(x, c.bottom() - 38., c.w - 24., 29.),
            13.,
            500,
            W,
            L,
        );
    }
    fn record(&self, x: f32, y: f32, r: f32) {
        let g = self.g;
        g.circle(x, y + 3., r + 1., NIGHT.a(0.39));
        g.circle(x, y, r + 1., W.a(0.45));
        g.fill_v(
            R::mid(x, y, r * 2., r * 2.),
            r,
            rgb(0x282e3a),
            rgb(0x070914),
        );
        for n in 0..11 {
            g.arc(x, y, r * (0.47 + 0.048 * n as f32), 1., W.a(0.10), 0.6)
        }
        for j in [0., std::f32::consts::PI] {
            for i in 0..23 {
                let angle = j + 0.72 + i as f32 * 0.029;
                let (s, c) = angle.sin_cos();
                g.line(
                    x + c * r * 0.46,
                    y + s * r * 0.46,
                    x + c * r * 0.97,
                    y + s * r * 0.97,
                    W.a(0.105 * (1. - ((i as f32 - 11.) / 12.).abs())),
                    1.6,
                );
            }
        }
        let a = R::mid(x, y, r * 0.81, r * 0.81);
        g.push(a, a.w / 2., 1.);
        self.art(a);
        g.pop();
        g.circle(x, y, 2.4, NIGHT);
        g.circle(x, y, 1., W);
        let (x1, y1) = (x + r * 0.95, y - r * 0.8);
        g.circle(x1, y1, 6., INK);
        g.circle(x1, y1, 4.8, W);
        g.line(x1, y1, x + r * 0.81, y + r * 0.17, W.a(0.9), 2.3);
        g.line(
            x + r * 0.81,
            y + r * 0.17,
            x + r * 0.66,
            y + r * 0.39,
            SUN,
            3.,
        );
    }
    fn art(&self, r: R) {
        let g = self.g;
        if let Some(b) = &self.m.art {
            g.push(r, r.w * 0.22, 1.);
            g.image(b, r, 1.);
            g.pop()
        } else {
            g.fill_v(r, r.w * 0.22, rgb(0x7645ed), rgb(0xff5d42));
            g.push(r, r.w * 0.22, 1.);
            g.glow(
                r.x + r.w * 0.24,
                r.bottom(),
                r.w * 0.94,
                r.w * 0.99,
                rgb(0xffdb63),
            );
            g.pop();
            g.icon('', r.cx(), r.cy(), r.w * 0.52, W)
        }
    }
    fn playbuttons(&mut self, x: f32, y: f32, w: f32, col: C) {
        for (i, c) in [
            '',
            if self.m.sys.media.as_ref().is_some_and(|m| m.playing) {
                ''
            } else {
                ''
            },
            '',
        ]
        .into_iter()
        .enumerate()
        {
            let q = R::mid(x + (i as f32 - 1.) * w / 3., y, (w / 3.).min(38.), 34.);
            self.hit(q, Media(i as u8));
            if self.hot(q) {
                self.g.fill(q, 17., col.a(0.12))
            }
            self.g
                .icon(c, q.cx(), y, if i == 1 { 21. } else { 15. }, col)
        }
    }
}
mod connection;
mod control;
mod dashboard;
mod dock;
mod island;
mod library;
mod panels;
mod settings;
mod startup;
mod taskbar;
