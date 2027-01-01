use super::*;
use crate::claude::pct;

pub(super) fn quota_values(v: &crate::claude::Reading) -> [(&'static str, Option<f64>); 3] {
    let second = if v.five.is_none() && v.spend.is_some() {
        ("Budget", &v.spend)
    } else {
        ("5 Stunden", &v.five)
    };
    [
        ("Kontext", v.context),
        (second.0, second.1.as_ref().map(|n| n.left)),
        ("7 Tage", v.week.as_ref().map(|n| n.left)),
    ]
}
fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    1. - (1. - t).powi(4)
}
fn layout(w: f32, h: f32) -> [R; TILES] {
    let cell = ((h - 175.) / 3.).min(w * 0.144).clamp(128., 178.);
    let gap = (cell * 0.105).round();
    let x = (w * 0.017).clamp(16., 32.);
    let y = (h * 0.061).clamp(43., 62.);
    let size = cell * 2. + gap;
    let right = w - x - size;
    [
        R::new(x, y, cell, cell),
        R::new(x + cell + gap, y, cell, cell),
        R::new(x, y + cell + gap, size, cell),
        R::new(x, y + (cell + gap) * 2., size, cell),
        R::new(right, y, size, cell),
        R::new(right, y + cell + gap, size, cell * 0.65),
        R::new(right, y + 1.65 * cell + 2. * gap, size, cell * 1.35),
    ]
}
impl View<'_> {
    pub(super) fn dashboard(&mut self, dt: f32) {
        let g = self.g;
        let still = self.m.still();
        let t = if still {
            1.
        } else {
            (self.m.motion.entry + dt).min(1.)
        };
        self.m.motion.entry = t;
        let mut tiles = layout(g.w, g.h);
        for (i, q) in tiles.iter_mut().enumerate() {
            if let Some((x, y)) = self.m.prefs.positions[i] {
                q.x = 10. + x * (g.w - q.w - 20.);
                q.y = 40. + y * (g.h - q.h - 141.);
            }
        }
        let mut order = std::array::from_fn::<_, TILES, _>(|i| i);
        if let Some(i) = self.m.moving {
            order[i..].rotate_left(1)
        }
        for id in order {
            let mut r = tiles[id];
            let age = (t - [0., 0.012, 0.028, 0.052, 0.008, 0.035, 0.055][id]).max(0.);
            let u = ease(age / 0.335);
            let alpha = smooth(age / 0.15);
            if u < 1. {
                self.out.animating = true
            }
            let hot = self.hot(r) && self.m.page == P::None && !self.m.still();
            let level = &mut self.m.motion.lift[id];
            let target = if hot && self.m.moving.is_none() {
                1.
            } else {
                0.
            };
            self.out.animating |= level.to(target, dt, 32., still);
            let hover = level.value.max(0.);
            r.y += (1. - u) * 16. - hover * 3.4;
            if alpha < 1. {
                g.push(r.grow(18.), 18., alpha)
            }
            self.out.tiles.push((id, r));
            let moving = self.m.moving == Some(id);
            if moving {
                g.shadow(r, 26., 1.4)
            }
            let k = (r.h * 0.16).clamp(18., 26.);
            let tint = if self.dark {
                [
                    0x171731, 0x201c24, 0x0d1d21, 0x171623, 0x081b20, 0x0b1c22, 0x14162d,
                ][id]
            } else {
                0xf6fafb
            };
            self.material(
                r,
                k,
                rgb(tint),
                if self.dark {
                    [0.75, 0.60, 0.51, 0.58, 0.62, 0.59, 0.69][id]
                } else {
                    0.69
                },
                if moving && !still { 1. } else { hover },
            );
            self.highlight(r, k, self.m.motion.light.0, hover);
            if moving || hover > 0.02 {
                g.stroke(r, k, W.a(if moving { 0.96 } else { 0.42 * hover }), 1.4)
            }
            match id {
                0 => self.timer_tile(r),
                1 => self.date_tile(r),
                2 => self.time_tile(r),
                3 => self.music_tile(r),
                4 => self.claude_tile(r),
                5 => self.stats_tile(r),
                _ => self.library_tile(r),
            }
            if alpha < 1. {
                g.pop()
            }
        }
        let (x, y) = self.m.guide;
        if let Some(x) = x {
            g.line(x, 38., x, g.h - 92., MINT.a(0.85), 1.)
        }
        if let Some(y) = y {
            g.line(8., y, g.w - 8., y, MINT.a(0.85), 1.)
        }
    }
    fn timer_tile(&mut self, q: R) {
        let g = self.g;
        let s = q.h / 170.;
        self.hit(q, Show(P::Focus));
        let active = self.m.timer.left > 0;
        let running = self.m.timer.until.is_some();
        let text = if active {
            self.m.timer.label()
        } else {
            format!("{:02}:00", self.m.focus_minutes)
        };
        let frac = if active {
            self.m.timer.left as f32 / self.m.timer.duration.max(1) as f32
        } else {
            1.
        };
        let cx = q.cx();
        let cy = q.y + 66. * s;
        let col = if self.dark {
            rgb(0xd0c2ff)
        } else {
            rgb(0x5841be)
        };
        let hover = self.m.motion.lift[0].value;
        let radius = 49. * s;
        if !self.m.solid() {
            g.glow(
                cx,
                cy,
                radius * 1.52,
                radius * 1.45,
                col.a(0.13 + hover * 0.10),
            );
        }
        let progress = frac * ease(self.m.motion.entry / 0.38);
        for i in 0..60 {
            let a = i as f32 * std::f32::consts::TAU / 60.;
            let (dx, dy) = (a.sin(), -a.cos());
            let major = i % 5 == 0;
            let len = if major { 6.5 } else { 3. };
            let u = radius + 3. * s;
            let v = u + len * s;
            let alpha = if (i as f32 / 60.) < progress {
                if major {
                    0.95
                } else {
                    0.62
                }
            } else {
                0.18
            };
            g.line(
                cx + u * dx,
                cy + u * dy,
                cx + v * dx,
                cy + v * dy,
                col.a(alpha),
                if major { 1.6 * s } else { s },
            );
        }
        g.arc(cx, cy, radius - 0.8 * s, 1., self.fg.a(0.12), 3.2 * s);
        g.arc(cx, cy, radius - 0.8 * s, progress, col, 3.2 * s);
        if active {
            let (sn, cs) = (progress * std::f32::consts::TAU).sin_cos();
            let (x, y) = (cx + sn * (radius - 0.8 * s), cy - cs * (radius - 0.8 * s));
            g.glow(x, y, 10. * s, 10. * s, col.a(0.66));
            g.circle(x, y, 3.4 * s, self.fg);
        }
        g.text(
            "Fokus",
            R::mid(cx, cy - 16. * s, 86. * s, 18. * s),
            12.2 * s,
            590,
            col,
            M,
        );
        g.text(
            &text,
            R::mid(cx, cy + 6. * s, 94. * s, 36. * s),
            if text.len() > 5 { 24. * s } else { 28. * s },
            540,
            self.fg,
            M,
        );
        if !active && self.hot(q) && self.m.page == P::None {
            let a = if self.m.still() { 1. } else { hover };
            g.icon('', cx, cy - 30. * s, 8. * s, col.a(a));
            g.icon('', cx, cy + 29. * s, 8. * s, col.a(a));
        }
        let b = R::mid(cx, q.y + 144. * s, 116. * s, 29. * s);
        self.hit(
            b,
            if active {
                Pause
            } else {
                Timer(self.m.focus_minutes * 60)
            },
        );
        let level = self.warmth(b);
        let btn = b.grow(if self.m.still() { 0. } else { level * 1.3 });
        let color = if self.dark { W } else { rgb(0x6650bf) };
        g.fill_v(
            btn,
            btn.h / 2.,
            color.a(0.23 + level * 0.10),
            color.a(0.10 + level * 0.10),
        );
        g.stroke_v(btn, btn.h / 2., W.a(0.38), W.a(0.04), 0.8);
        let caption = if running {
            "Pause"
        } else if active {
            "Fortsetzen"
        } else {
            "Starten"
        };
        let labelw = g.text_w(caption, 12.6 * s, 610);
        g.icon(
            if running { '' } else { '' },
            cx - labelw / 2. - 5. * s,
            b.cy(),
            10. * s,
            self.fg,
        );
        g.text(
            caption,
            R::mid(cx + 9. * s, b.cy(), 94. * s, b.h),
            12.6 * s,
            610,
            self.fg,
            M,
        );
    }
    fn date_tile(&mut self, q: R) {
        let g = self.g;
        self.hit(q, Show(P::Calendar));
        let s = q.h / 170.;
        let d = self.m.now;
        let line = |y: f32, h: f32| R::new(q.x + 15. * s, q.y + y * s, q.w - 30. * s, h * s);
        let coral = if self.dark {
            rgb(0xff867b)
        } else {
            rgb(0xc4372d)
        };
        g.text(
            &DAYS[d.weekday() as usize].to_uppercase(),
            line(10., 21.),
            12. * s,
            700,
            coral,
            L,
        );
        let month = MONTHS[d.m as usize - 1];
        g.text(&d.d.to_string(), line(24., 63.), 55. * s, 400, self.fg, L);
        let right = q.right() - 16. * s;
        g.text(
            month,
            R::new(q.x + 78. * s, q.y + 36. * s, right - q.x - 78. * s, 22. * s),
            13.3 * s,
            620,
            self.fg,
            Al::R,
        );
        g.text(
            &d.y.to_string(),
            R::new(q.x + 78. * s, q.y + 55. * s, right - q.x - 78. * s, 20. * s),
            12.3 * s,
            520,
            self.sub,
            Al::R,
        );
        g.line(
            q.x + 15. * s,
            q.y + 92. * s,
            right,
            q.y + 92. * s,
            self.fg.a(0.14),
            0.9,
        );
        for i in 0..7 {
            let cx = q.x + (19. + 22. * i as f32) * s;
            let col = if i == d.weekday() { coral } else { self.sub };
            g.text(
                ["M", "D", "M", "D", "F", "S", "S"][i as usize],
                R::mid(cx, q.y + 111. * s, 19. * s, 22. * s),
                10. * s,
                600,
                col,
                M,
            );
            let dst = d.d - d.weekday() + i;
            let n = if dst <= 0 {
                d.shift(-1).days() + dst
            } else if dst > d.days() {
                dst - d.days()
            } else {
                dst
            };
            if i == d.weekday() {
                g.circle(cx, q.y + 138. * s, 10.6 * s, coral)
            }
            g.text(
                &n.to_string(),
                R::mid(cx, q.y + 138. * s, 21. * s, 22. * s),
                11. * s,
                600,
                if i == d.weekday() {
                    if self.dark {
                        NIGHT
                    } else {
                        W
                    }
                } else {
                    self.fg
                },
                M,
            );
        }
    }
    fn time_tile(&mut self, q: R) {
        let g = self.g;
        self.hit(q, Show(P::Calendar));
        let d = self.m.now;
        g.text(
            &d.label(),
            R::mid(q.cx(), q.y + q.h * 0.17, q.w - 26., 24.),
            q.h * 0.089,
            580,
            self.fg.a(0.89),
            M,
        );
        let label = d.time();
        let size = q.h * 0.58;
        let r = R::mid(q.cx(), q.cy(), q.w - 8., q.h * 0.78);
        if self.m.solid() {
            g.text(&label, r, size, 610, self.fg, M)
        } else {
            let lamp = self.m.motion.light.0;
            let glint = if self.m.still() {
                -1.
            } else if self.m.motion.lift[2].value > 0.025 {
                ((lamp - r.x) / r.w).clamp(0., 1.)
            } else if self.m.motion.entry < 0.38 {
                self.m.motion.entry * 4.0 - 0.25
            } else {
                -1.
            };
            g.clock_face(&label, r, size, glint, self.dark)
        }
        let span = q.w * 0.59;
        let left = q.cx() - span * 0.5;
        let y = q.bottom() - q.h * 0.146;
        let fraction = (60 * d.hh + d.mm) as f32 / 1440.;
        let c = if self.dark {
            rgb(0xffdfac)
        } else {
            rgb(0x975413)
        };
        let x = left + fraction * span;
        for i in 0..=48 {
            let xx = left + span * (i as f32 / 48.);
            let height = if i % 12 == 0 {
                4.1
            } else if i % 2 == 0 {
                2.6
            } else {
                1.4
            };
            g.line(
                xx,
                y - height,
                xx,
                y + height,
                if xx <= x { c.a(0.87) } else { self.fg.a(0.31) },
                1.35,
            );
        }
        g.glow(x, y, 11., 10., c.a(0.57));
        g.circle(x, y, 3.45, c);
        g.circle(x - 0.6, y - 0.8, 1.5, W.a(0.78));
    }
    fn music_tile(&mut self, q: R) {
        let g = self.g;
        let s = q.h / 170.;
        let lift = self.m.motion.lift[3].value;
        let d = 114. * s;
        let left = q.x + 14. * s;
        let x = q.x + 185. * s;
        self.hit(q, Show(P::Player));
        let record = R::mid(left + d * 0.5 + (30. + 16. * lift) * s, q.cy(), d, d);
        g.glow(
            record.cx(),
            record.bottom() - 3. * s,
            69. * s,
            14. * s,
            NIGHT.a(0.45),
        );
        g.vinyl(record);
        let b = R::mid(left + d * 0.5 - 2. * lift * s, q.cy() - lift * 2. * s, d, d);
        let k = if self.m.art.is_some() {
            d * 0.22
        } else {
            d * 0.115
        };
        g.shadow(b, k, 1.14);
        self.cover(b);
        if !self.m.solid() && lift > 0.001 {
            g.glint(
                b,
                k,
                self.m.motion.light.0.clamp(b.x, b.right()),
                q.cy(),
                lift,
            );
        }
        let w = q.right() - x - q.h * 0.085;
        let line = |y: f32| R::new(x, q.y + q.h * y, w, q.h * 0.15);
        let song = self.m.sys.media.as_ref();
        g.text(
            song.map(|m| m.title.as_str()).unwrap_or("Musik"),
            line(0.15),
            q.h * 0.094,
            630,
            self.fg,
            L,
        );
        g.text(
            song.map(|m| m.artist.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Keine Wiedergabe"),
            line(0.29),
            q.h * 0.081,
            470,
            self.sub,
            L,
        );
        self.media_track(R::new(x, q.y + q.h * 0.53, w, 4.), self.fg);
        if song.is_some() {
            self.playbuttons(x + w * 0.5, q.y + q.h * 0.765, w, self.fg)
        } else {
            let b = R::mid(x + w / 2., q.y + q.h * 0.78, w, 32.);
            self.hit(b, Open("shell:My Music".into()));
            self.button_glass(b, false);
            g.icon('', x + 18., b.cy(), 14., self.fg);
            g.text(
                "Musik öffnen",
                R {
                    x: x + 30.,
                    w: w - 33.,
                    ..b
                },
                q.h * 0.074,
                580,
                self.fg,
                M,
            );
        }
    }
    fn claude_tile(&mut self, r: R) {
        self.hit(r, Show(P::Claude));
        self.quota(r);
    }
    pub(super) fn quota(&self, r: R) {
        let g = self.g;
        let s = r.h / 170.;
        let pad = r.w * 0.047;
        let v = &self.m.usage.read;
        let accent = if self.dark {
            rgb(0xffad81)
        } else {
            rgb(0xab421d)
        };
        let top = r.y + 23. * s;
        for i in 0..12 {
            let (sn, cs) = (std::f32::consts::TAU * i as f32 / 12. + 0.18).sin_cos();
            let x = r.x + pad + 9. * s;
            let radius = if i % 3 == 0 { 7.2 } else { 9.5 };
            g.line(
                x,
                top,
                x + radius * s * cs,
                top + radius * s * sn,
                accent,
                2.4 * s,
            );
        }
        let title = R::new(r.x + pad + 27. * s, top - 12. * s, r.w * 0.45, 24. * s);
        g.text("Claude", title, 16. * s, 680, self.fg, L);
        let status = &self.m.services;
        let state = if status.at == 0 {
            "Verbinde …"
        } else if status.ok == Some(true) {
            "Verbunden"
        } else if status.gateway.is_empty() {
            "Unbekannt"
        } else {
            &status.gateway
        };
        let sw = (g.text_w(state, 11.8 * s, 560) + 5. * s).min(r.w * 0.43);
        let right = r.right() - pad;
        let dot = match status.ok {
            Some(true) => rgb(0x43e2a2),
            Some(false) => rgb(0xff8167),
            None => rgb(0xf6c574),
        };
        let led = right - sw - 5. * s;
        g.glow(led, top, 9. * s, 9. * s, dot.a(0.35));
        g.circle(led, top, 3.2 * s, dot);
        g.text(
            state,
            R::new(right - sw, top - 10. * s, sw, 20. * s),
            11.8 * s,
            560,
            self.sub,
            Al::R,
        );
        let data = quota_values(v);
        let colors = if self.dark {
            [rgb(0x80f2d5), accent, rgb(0xb3c6ff)]
        } else {
            [rgb(0x08745d), accent, rgb(0x354cab)]
        };
        let one = data[1].1.is_none() && data[2].1.is_none();
        let approx = self.m.usage.approx;
        for (i, (name, n)) in data.into_iter().enumerate() {
            let col = colors[i];
            let shown = if n.is_some() {
                format!("{}{}", if i == 0 && approx { "≈" } else { "" }, pct(n))
            } else {
                "—".to_owned()
            };
            if one && i > 0 {
                let xx = r.x + r.w * 0.39;
                let yy = r.y + (58. + i as f32 * 32.) * s;
                g.text(
                    name,
                    R::new(xx, yy - 12. * s, r.w * 0.32, 24. * s),
                    13. * s,
                    540,
                    self.sub,
                    L,
                );
                g.text(
                    &shown,
                    R::new(right - 50. * s, yy - 12. * s, 50. * s, 24. * s),
                    14. * s,
                    610,
                    self.sub,
                    Al::R,
                );
                if i == 1 {
                    g.line(xx, yy + 15. * s, right, yy + 15. * s, self.fg.a(0.11), 0.8);
                }
                continue;
            }
            let cx = if one {
                r.x + r.w * 0.198
            } else {
                r.cx() + (i as f32 - 1.) * r.w * 0.304
            };
            let cy = r.y + if one { 92. } else { 88. } * s;
            let radius = (if one { 40. } else { 34.5 }) * s;
            let w = 5.8 * s;
            let has = n.is_some();
            let progress = self.m.motion.gauges[i].value.clamp(0., 1.);
            if has && !self.m.solid() {
                g.glow(cx, cy, radius * 1.35, radius * 1.35, col.a(0.115));
            }
            g.arc(cx, cy, radius, 1., self.fg.a(0.125), w);
            if has && progress > 0.001 {
                g.arc(cx, cy, radius, progress, col.a(0.23), w + 2.6 * s);
                g.arc(cx, cy, radius, progress, col, w);
                if !self.m.solid() {
                    let (sn, cs) = (progress * std::f32::consts::TAU).sin_cos();
                    let (x, y) = (cx + sn * radius, cy - cs * radius);
                    g.glow(x, y, 10. * s, 10. * s, col.a(0.5));
                    g.circle(x, y, 2.1 * s, W.a(0.92));
                }
            }
            let fs = if shown.chars().count() > 5 {
                13.2
            } else if one {
                18.
            } else {
                15.8
            };
            g.text(
                &shown,
                R::mid(
                    cx,
                    cy - if has { 5. } else { 0. } * s,
                    2. * radius - 4.,
                    23. * s,
                ),
                fs * s,
                660,
                self.fg,
                M,
            );
            if has {
                g.text(
                    "frei",
                    R::mid(cx, cy + 11. * s, radius * 1.6, 14. * s),
                    10.5 * s,
                    510,
                    self.sub,
                    M,
                );
            }
            g.text(
                name,
                R::mid(
                    cx,
                    r.y + (if one { 148. } else { 143. }) * s,
                    r.w * 0.30,
                    21. * s,
                ),
                12.8 * s,
                570,
                self.fg,
                M,
            );
        }
        if one {
            let xx = r.x + r.w * 0.39;
            g.text(
                "Kontingente",
                R::new(xx, r.y + 50. * s, r.w * 0.56, 22. * s),
                13.5 * s,
                660,
                self.fg,
                L,
            );
        }
    }
    fn stats_tile(&mut self, r: R) {
        self.hit(r, Show(P::Stats));
        let g = self.g;
        for (i, (name, val, data, col)) in [
            (
                "CPU",
                self.m.sys.cpu,
                &self.m.cpu,
                if self.dark {
                    rgb(0x5cedaa)
                } else {
                    rgb(0x0d8263)
                },
            ),
            (
                "RAM",
                self.m.sys.ram,
                &self.m.ram,
                if self.dark {
                    rgb(0x85d7fc)
                } else {
                    rgb(0x265bad)
                },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = r.y + r.h * (0.285 + i as f32 * 0.43);
            g.text(
                name,
                R::new(r.x + 16., y - 15., 62., 30.),
                14.,
                630,
                self.fg,
                L,
            );
            let plot = R::mid(r.cx() - 5., y, (r.w * 0.445).min(r.w - 153.), r.h * 0.3);
            let mut shown = val;
            let mut selected = false;
            if data.len() > 1 {
                let p: Vec<_> = data
                    .iter()
                    .enumerate()
                    .map(|(i, f)| {
                        (
                            plot.x + plot.w * i as f32 / (data.len() - 1) as f32,
                            plot.bottom() - f.clamp(0., 1.) * plot.h,
                        )
                    })
                    .collect();
                g.wave(
                    &p,
                    plot.bottom() + 1.,
                    col.a(0.35),
                    col.a(0.01),
                    Some((col, 1.5)),
                );
                let zone = R::new(plot.x, r.y, plot.w, r.h);
                selected = self.hot(zone) && self.m.moving.is_none() && self.m.page == P::None;
                let index = if selected {
                    let t = ((self.m.mouse.0 - plot.x) / plot.w).clamp(0., 1.);
                    (t * (p.len() - 1) as f32).round() as usize
                } else {
                    p.len() - 1
                };
                let (x, v) = p[index];
                if selected {
                    shown = data[index];
                    g.line(x, plot.y - 2., x, plot.bottom() + 2., col.a(0.65), 1.);
                }
                g.glow(x, v, 9., 9., col.a(if selected { 0.65 } else { 0.28 }));
                g.circle(x, v, if selected { 3.4 } else { 2.25 }, col);
                if selected {
                    g.circle(x, v, 1.45, W);
                }
            } else {
                g.line(plot.x, y, plot.right(), y, col.a(0.36), 1.)
            }
            let pill = R::mid(r.right() - 45., y, 58., 24.);
            g.fill_v(
                pill,
                12.,
                col.a(if selected { 0.36 } else { 0.20 }),
                col.a(0.08),
            );
            g.stroke_v(
                pill,
                12.,
                col.a(if selected { 0.65 } else { 0.22 }),
                col.a(0.05),
                0.8,
            );
            g.text(&format!("{:.0} %", shown * 100.), pill, 13., 660, col, M);
        }
        g.line(
            r.x + 16.,
            r.cy(),
            r.right() - 16.,
            r.cy(),
            self.fg.a(0.13),
            1.,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn freie_mitte_und_platz_fuers_dock() {
        for (w, h) in [(755., 615.), (1024., 640.), (1440., 900.), (1920., 1080.)] {
            for r in layout(w, h) {
                assert!(
                    r.bottom() < h - 96. && r.y > 35. && (r.right() < w * 0.5 || r.x > w * 0.5)
                );
            }
        }
        assert_eq!(ease(1.3), 1.);
    }
}
