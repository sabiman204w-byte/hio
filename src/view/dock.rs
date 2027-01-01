use super::*;

impl View<'_> {
    pub(super) fn dock(&mut self, dt: f32) {
        let g = self.g;
        if self.m.collapsed && !self.m.replace && !self.m.home {
            if self.m.live_island() {
                let focus = self.m.timer.left > 0;
                let q = R::mid(g.w / 2., g.h - 24., if focus { 178. } else { 262. }, 38.);
                let title = if focus {
                    format!("Fokus  {}", self.m.timer.label())
                } else {
                    self.m
                        .sys
                        .media
                        .as_ref()
                        .map(|m| m.title.clone())
                        .unwrap_or_default()
                };
                g.fill(q, 19., NIGHT.a(0.97));
                g.stroke(q, 19., W.a(0.53), 1.);
                if focus {
                    g.icon('', q.x + 21., q.cy(), 16., MINT)
                } else {
                    self.art(R::mid(q.x + 21., q.cy(), 23., 23.))
                }
                g.text(
                    &title,
                    R::new(q.x + 43., q.y, q.w - 88., q.h),
                    13.,
                    600,
                    W,
                    L,
                );
                self.hit(q, Show(if focus { P::Focus } else { P::Player }));
                self.out.regions.push((q.grow(2.), 20.));
                let up = R::mid(q.right() - 21., q.cy(), 29., 29.);
                if self.hot(up) {
                    g.fill(up, 14.5, W.a(0.18))
                }
                g.icon('', up.cx(), up.cy(), 13., W);
                self.hit(up, Show(P::None));
                return;
            }
            let r = R::mid(g.w / 2., g.h - 11., 89., 12.);
            self.glass(r, 6., self.base, 0.8);
            g.fill(R::mid(r.cx(), r.cy(), 59., 3.), 1.5, self.fg.a(0.7));
            self.hit(r, Home);
            self.out.regions.push((r.grow(3.), 8.));
            return;
        }
        self.taskbar(dt);
    }
    pub(super) fn app_icon(&mut self, path: &str, r: R, fallback: char, color: C) {
        if let Some(Some(b)) = self.m.icons.get(path) {
            self.g.image(b, r, 1.)
        } else {
            self.g.icon(fallback, r.cx(), r.cy(), r.h * 0.79, color);
            if !path.is_empty() && !self.m.icons.contains_key(path) {
                self.out.icons.push(path.into())
            }
        }
    }
    pub(super) fn badge(&self, i: usize, r: R) {
        let g = self.g;
        let (x, y, d) = (r.cx(), r.cy(), r.w);
        let box_at =
            |a: f32, b: f32, w: f32, h: f32| R::new(r.x + d * a, r.y + d * b, d * w, d * h);
        let (top, bot) = [
            (0x54d6ff, 0x1450ed),
            (0xffffff, 0xe8edff),
            (0xffe075, 0xffa520),
            (0x7ad9ff, 0x1742ce),
            (0xffffff, 0xe5edff),
            (0xb68bff, 0x5c36dc),
            (0xff739b, 0xf52754),
            (0x61718a, 0x182439),
            (0x78ffda, 0x069fbb),
        ][i];
        let k = d * 0.25;
        g.fill(R { y: r.y + 2., ..r }, k, INK.a(0.20));
        g.fill_v(r, k, rgb(top), rgb(bot));
        match i {
            8 => {
                g.fill(box_at(0.13, 0.26, 0.74, 0.51), d * 0.115, rgb(0x11283c));
                g.fill(box_at(0.34, 0.19, 0.32, 0.16), d * 0.065, rgb(0x11283c));
                g.circle(x, y + d * 0.015, d * 0.209, W);
                g.circle(x, y + d * 0.015, d * 0.168, rgb(0x122844));
                g.circle(x, y + d * 0.015, d * 0.111, rgb(0x2373ae));
                g.circle(x + d * 0.032, y - d * 0.028, d * 0.048, rgb(0xb1fff4));
                g.circle(x + d * 0.26, y - d * 0.145, d * 0.035, W);
            }
            0 => {
                for j in 0..3 {
                    let u = j as f32;
                    g.line(
                        x + (-0.26 + u * 0.19) * d,
                        y + 0.197 * d,
                        x + (-0.11 + u * 0.19) * d,
                        y - 0.197 * d,
                        W.a(1. - 0.18 * u),
                        d * 0.153,
                    );
                }
            }
            1 => {
                for j in 0..9 {
                    let c = [
                        0xff5d47, 0xffb335, 0x389bfd, 0x70de87, 0x9463f6, 0xff68ae, 0x3784ee,
                        0x35cdcf, 0xff7c46,
                    ][j];
                    g.fill(
                        box_at(
                            0.163 + (j % 3) as f32 * 0.237,
                            0.163 + (j / 3) as f32 * 0.237,
                            0.191,
                            0.191,
                        ),
                        0.051 * d,
                        rgb(c),
                    );
                }
            }
            2 => {
                g.fill(box_at(0.08, 0.17, 0.38, 0.47), 0.072 * d, rgb(0xe98b0e));
                g.fill(box_at(0.08, 0.26, 0.84, 0.5), 0.06 * d, rgb(0xed9609));
                g.fill(box_at(0.145, 0.30, 0.71, 0.43), 0.06 * d, W);
                g.fill_v(
                    box_at(0.07, 0.38, 0.86, 0.46),
                    0.07 * d,
                    rgb(0xffed96),
                    rgb(0xffb331),
                );
            }
            3 => {
                g.arc(x, y, d * 0.35, 1., W.a(0.88), d * 0.025);
                for j in 0..32 {
                    let a = j as f32 * std::f32::consts::TAU / 32.;
                    let (u, v) = a.sin_cos();
                    let f = if j % 4 == 0 { 0.25 } else { 0.29 };
                    g.line(
                        x + f * d * u,
                        y + f * d * v,
                        x + 0.325 * d * u,
                        y + 0.325 * d * v,
                        W.a(0.93),
                        0.015 * d,
                    )
                }
                g.line(x - 0.19 * d, y + 0.21 * d, x, y, W, d * 0.09);
                g.line(x, y, x + 0.19 * d, y - 0.21 * d, rgb(0xff4c5d), d * 0.09);
                g.circle(x, y, d * 0.037, INK);
            }
            4 => {
                for j in 0..64 {
                    let t = (j as f32 - 31.5) / 32.;
                    let a = t.abs();
                    let v = 1. - (1. - (1. - a) * (1. - a)).sqrt();
                    g.line(
                        x + 0.37 * t * d,
                        y - 0.365 * v * d,
                        x + 0.37 * t * d,
                        y + 0.365 * v * d,
                        rgb(0xbe58ce).mix(rgb(0x19a6f6), (1. + t) * 0.57),
                        d * 0.018,
                    )
                }
            }
            5 => {
                g.stroke(
                    box_at(0.16, 0.21, 0.53, 0.42),
                    d * 0.058,
                    W.a(0.74),
                    d * 0.042,
                );
                g.fill_v(box_at(0.33, 0.385, 0.53, 0.42), d * 0.06, W, rgb(0xcabaff));
            }
            6 => g.icon('', x, y, d * 0.565, W),
            _ => {
                for j in 0..2 {
                    let b = box_at(0.19, 0.2 + 0.34 * j as f32, 0.62, 0.25);
                    g.fill(b, b.h / 2., if j == 0 { rgb(0x4ab4ff) } else { W.a(0.42) });
                    g.circle(
                        b.cx() + d * if j == 0 { 0.172 } else { -0.172 },
                        b.cy(),
                        0.098 * d,
                        W,
                    )
                }
            }
        }
        g.stroke_v(r, k, W.a(0.58), W.a(0.07), 0.75);
    }
}
