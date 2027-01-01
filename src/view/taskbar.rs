use super::*;

#[derive(Clone)]
enum Image {
    Badge(usize),
    Rocket,
    Claude,
    Bin,
    App(String),
}
fn fit(width: f32, count: usize, base: f32) -> f32 {
    ((width - 100.) / (count as f32 + 1.3)).min(base)
}
impl View<'_> {
    fn glyph(&mut self, img: &Image, r: R) {
        let g = self.g;
        let (x, y, d) = (r.cx(), r.cy(), r.w);
        match img {
            Image::App(path) => self.app_icon(path, r, '', self.fg),
            Image::Badge(b) => self.badge(*b, r),
            Image::Rocket => {
                g.fill_v(r, d * 0.25, rgb(0xe0e9ec), rgb(0x89969f));
                let c = rgb(0x273440);
                // Startsymbol mit Fenster, zwei Flossen und Flamme.
                for j in -20..=24 {
                    let a = j as f32 / 64.;
                    let size =
                        (0.16 * (1. - ((a - 0.01) / 0.38).powi(2)).max(0.).sqrt()).max(0.025);
                    let u = x + a * d * 0.72;
                    let v = y - a * d * 0.72;
                    g.line(
                        u - d * size * 0.7,
                        v - d * size * 0.7,
                        u + d * size * 0.7,
                        v + d * size * 0.7,
                        c,
                        d * 0.031,
                    );
                }
                g.circle(x + 0.086 * d, y - 0.086 * d, d * 0.064, rgb(0xc9d2d7));
                for j in 0..10 {
                    let t = j as f32 / 10.;
                    g.line(
                        x - d * (0.12 + t * 0.2),
                        y - d * 0.02,
                        x - d * 0.05,
                        y - 0.11 * d,
                        c,
                        d * 0.037,
                    );
                    g.line(
                        x + 0.02 * d,
                        y + d * (0.12 + t * 0.2),
                        x + 0.11 * d,
                        y + 0.05 * d,
                        c,
                        d * 0.037,
                    );
                }
                g.line(
                    x - 0.235 * d,
                    y + 0.235 * d,
                    x - 0.33 * d,
                    y + 0.33 * d,
                    c.a(0.74),
                    d * 0.085,
                )
            }
            Image::Claude => {
                g.fill_v(r, d * 0.245, rgb(0xfffaf3), rgb(0xf4eee2));
                for i in 0..12 {
                    let a = i as f32 * std::f32::consts::TAU / 12. + 0.16;
                    let (sn, cs) = a.sin_cos();
                    let len = if i % 3 == 0 { 0.29 } else { 0.35 };
                    g.line(
                        x + cs * d * 0.01,
                        y + sn * d * 0.01,
                        x + cs * d * len,
                        y + sn * d * len,
                        rgb(0xd5724b),
                        d * 0.071,
                    )
                }
                let s = match self.m.services.ok {
                    Some(true) => rgb(0x39d18c),
                    Some(false) => rgb(0xf25f4c),
                    None => rgb(0xe2b055),
                };
                g.circle(
                    r.right() - d * 0.08,
                    r.y + d * 0.08,
                    d * 0.123,
                    rgb(0xfaf6ee),
                );
                g.circle(r.right() - d * 0.08, r.y + d * 0.08, d * 0.087, s);
            }
            Image::Bin => {
                let k = d * 0.065;
                let b = R::mid(x, y + d * 0.035, d * 0.61, d * 0.80);
                g.fill_v(b, k, rgb(0xfafaff), rgb(0xb0bec7));
                for i in 0..6 {
                    let x = b.x + (i as f32 + 0.7) * b.w / 6.4;
                    g.line(
                        x,
                        b.y + 0.13 * d,
                        x,
                        b.bottom() - 0.055 * d,
                        INK.a(0.19),
                        0.7,
                    );
                }
                g.fill(R::mid(x, b.y, d * 0.73, d * 0.105), k, rgb(0xe3ebf2));
                g.fill(R::mid(x, b.y, d * 0.61, d * 0.059), k, rgb(0x919ca5))
            }
        }
    }

    pub(super) fn window_actions(&mut self, win: &crate::apps::Win, x: f32, y: f32, step: f32) {
        let h = win.h;
        for (i, (glyph, action)) in [
            ('', Snap(h, false)),
            ('', Snap(h, true)),
            ('', Min(h)),
            (if win.maximized { '' } else { '' }, Zoom(h)),
            ('', Close(h, win.pid)),
        ]
        .into_iter()
        .enumerate()
        {
            let q = R::mid(x + i as f32 * step, y, 33., 33.);
            if i == 4 {
                self.hit(q, action);
                let heat = self.warmth(q);
                let red = rgb(0xee504c);
                self.g
                    .fill_v(q, 17., red.a(0.26 + heat * 0.74), red.a(0.13 + heat * 0.85));
                self.g.stroke_v(q, 17., W.a(0.25), W.a(0.05), 0.8);
                self.g.icon(
                    glyph,
                    q.cx(),
                    y,
                    14.,
                    if self.dark {
                        rgb(0xffadaa)
                    } else {
                        rgb(0xb62426)
                    }
                    .mix(W, heat),
                );
            } else {
                self.control(q, glyph, action)
            }
        }
    }

    pub(super) fn taskbar(&mut self, dt: f32) {
        let g = self.g;
        let home = self.m.home;
        let mut items = vec![("Start".to_string(), Show(P::Launch), Image::Rocket)];
        if !home {
            items.push(("Luma öffnen".into(), Home, Image::Badge(0)))
        }
        items.extend([
            ("Dateien".into(), Show(P::Files), Image::Badge(2)),
            ("Websuche".into(), Tab(5), Image::Badge(3)),
            ("Musik".into(), Show(P::Player), Image::Badge(6)),
            (
                "Gemini".into(),
                Open("https://gemini.google.com/".into()),
                Image::Badge(4),
            ),
            ("Fenster".into(), Show(P::Windows), Image::Badge(5)),
        ]);
        if !home {
            items.push(("Kontrollzentrum".into(), Show(P::Center), Image::Badge(7)))
        }
        for (i, p) in self.m.prefs.pins.iter().enumerate() {
            items.push((p.name.clone(), Pinned(i), Image::App(p.path.clone())))
        }
        let first_window = items.len();
        let limit = (((g.w - 130.) / 42.) as usize)
            .saturating_sub(items.len() + 2)
            .min(if home { 5 } else { 12 });
        for (app, win) in self.m.windows.iter().take(limit) {
            items.push((
                app.name.clone(),
                Switch(win.h),
                Image::App(app.icon.clone()),
            ))
        }
        let status = items.len();
        items.push(("Claude".into(), Show(P::Claude), Image::Claude));
        items.push((
            "Papierkorb".into(),
            Open("shell:RecycleBinFolder".into()),
            Image::Bin,
        ));
        let n = items.len();
        let small = self.m.prefs.switches[5];
        let step = fit(
            g.w,
            n,
            if small {
                47.
            } else if home {
                62.
            } else {
                53.
            },
        );
        let d = if home {
            step * 0.73
        } else {
            (step * 0.69).min(32.)
        };
        let h = if home { d + 25. } else { d + 12. };
        let y = g.h
            - if home {
                h / 2. + 11.
            } else {
                h / 2. + 3. + self.m.bar_inset
            };
        let div = step * 0.33;
        let width = n as f32 * step + 2. * div + 12.;
        let base = R::mid(g.w / 2., y, width, h);
        let (mx, my) = self.m.mouse;
        let still = self.m.still();
        let hot = self.m.moving.is_none()
            && (base.grow(8.).has(mx, my)
                || self.m.motion.lens.iter().any(|v| v.value > 0.04) && base.grow(38.).has(mx, my));
        let mut sizes = Vec::with_capacity(n);
        self.m.motion.lens.resize(n, Default::default());
        let mut strength = 0.0_f32;
        let mut light_x = 0.0;
        let mut weight = 0.0;
        let click = self
            .m
            .ripple
            .map(|(at, time)| (at, time.elapsed().as_secs_f32()));
        for i in 0..n {
            let x = base.x
                + 6.
                + step * (i as f32 + 0.5)
                + if i == 0 {
                    0.
                } else if i == n - 1 {
                    div * 2.
                } else {
                    div
                };
            let t = if hot && !still {
                let dist = ((x - mx) / (step * 1.87)).abs().min(1.);
                (1. + (dist * std::f32::consts::PI).cos()) / 2.
            } else {
                0.
            };
            let v = &mut self.m.motion.lens[i];
            self.out.animating |= v.to(t, dt, if t > v.value { 42. } else { 34. }, still);
            let mag = v.value.max(0.);
            strength = strength.max(mag);
            light_x += mag * x;
            weight += mag;
            sizes.push(step * (1. + mag * 0.39))
        }
        let bar = R::mid(
            g.w / 2.,
            y - strength,
            sizes.iter().sum::<f32>() + 12. + 2. * div,
            h + 2. * strength,
        );
        let k = bar.h * 0.43;
        let center = if weight > 0. {
            light_x / weight
        } else {
            bar.cx()
        };
        let mut surface = || {
            let foot = R {
                y: bar.y + 3.,
                ..bar
            };
            g.shadow(foot, k, 1.5);
            if !self.m.solid() {
                g.glow(
                    foot.cx(),
                    foot.bottom() - 3.,
                    foot.w * 0.59,
                    14.,
                    NIGHT.a(0.37),
                );
            }
            g.stroke_v(foot, k, NIGHT.a(0.), NIGHT.a(0.26), 2.1);
            self.material(
                bar,
                k,
                if self.dark {
                    rgb(0x172b3b)
                } else {
                    rgb(0xf1f3f5)
                },
                if home { 0.46 } else { 0.64 },
                strength,
            );
            if !self.m.solid() {
                g.push(bar, k, 1.);
                g.glow(
                    bar.x + bar.w * 0.27,
                    bar.y,
                    bar.w * 0.4,
                    bar.h * 0.70,
                    rgb(0xb2e9ff).a(0.095),
                );
                g.glow(
                    bar.right() - bar.w * 0.16,
                    bar.bottom(),
                    bar.w * 0.29,
                    bar.h * 0.8,
                    rgb(0xb59aff).a(0.13),
                );
                g.pop();
            }
            self.highlight(bar, k, center, strength);
        };
        let frame = R::new(base.x - 64., base.y - 34., base.w + 128., base.h + 56.);
        let wave = (weight / 1.53).min(1.) * if home { 23. } else { 16. };
        if wave < 0.01 || g.crest(frame, center, wave, &mut surface).is_err() {
            surface();
        }
        let stable = self.m.replace && !home && self.m.page == P::None;
        if stable {
            // Der Win32-Fensterausschnitt bleibt bei Bewegung konstant.
            // WM_NCHITTEST lässt Eingaben neben den exakten Symbolflächen durch.
            let extra = if hot || strength > 0. || self.m.motion.hint.fade.value > 0. {
                153.
            } else {
                15.
            };
            self.out.regions.push((
                R::new(
                    base.x - extra,
                    base.y - extra,
                    width + 2. * extra,
                    h + extra + 17.,
                ),
                18.,
            ));
        } else {
            self.out.regions.push((bar.grow(14. + wave * 0.5), k + 14.));
        }
        let mut x = bar.x + 6.;
        let mut tip = None;
        self.m.motion.windows.retain(|id, _| {
            self.m
                .windows
                .iter()
                .take(limit)
                .any(|(_, win)| win.h == *id)
        });
        for (i, (name, act, img)) in items.into_iter().enumerate() {
            if i == 1 || i == n - 1 {
                g.line(
                    x + div / 2.,
                    y - h * 0.31,
                    x + div / 2.,
                    y + h * 0.31,
                    self.fg.a(0.32),
                    1.,
                );
                x += div;
            }
            let slot = R::new(x, bar.y, sizes[i], bar.h + 1.);
            let mag = self.m.motion.lens[i].value.max(0.);
            let mut size = d * (1. + mag * 0.55);
            let mut cy = y - 1. - mag * d * 0.40;
            if let Some(((px, py), age)) = click {
                if !still && age < 0.24 && slot.grow(1.).has(px, py) {
                    let down = (age * std::f32::consts::PI / 0.13).sin() * (-age * 10.).exp();
                    size *= 1. - 0.16 * down;
                    cy += down * 4.;
                }
            }
            let lit = matches!(act,Show(p) if p==self.m.page)
                || matches!(act,Switch(id) if id==self.m.foreground);
            let mut active = if lit { 1. } else { 0. };
            if let Switch(id) = act {
                let [entrance, focus, minimized] = self.m.motion.windows.entry(id).or_default();
                let min = self.m.windows[i - first_window].1.min;
                self.out.animating |= entrance.to(1., dt, 21., still);
                self.out.animating |= focus.to(active, dt, 27., still);
                self.out.animating |= minimized.to(if min { 1. } else { 0. }, dt, 23., still);
                active = focus.value.clamp(0., 1.);
                let progress = entrance.value.clamp(0., 1.);
                cy += 7. * (1. - progress) + minimized.value * 1.6 - active * 1.3;
                size *= (0.61 + progress * 0.39) * (1. - minimized.value * 0.12);
            }
            let q = R::mid(slot.cx(), cy, size, size);
            self.hit(slot, act.clone());
            self.hit(q, act.clone());
            if active > 0.001 {
                let halo = R::mid(q.cx(), bar.cy(), (size + 11.).min(slot.w - 3.), bar.h - 6.);
                g.fill_v(
                    halo,
                    halo.h * 0.35,
                    W.a(active * 0.20),
                    BLUE.a(active * 0.22),
                );
                g.stroke_v(
                    halo,
                    halo.h * 0.35,
                    W.a(active * 0.40),
                    W.a(active * 0.05),
                    0.85,
                );
                g.glow(
                    q.cx(),
                    bar.bottom() - 6.,
                    slot.w * 0.64,
                    13.,
                    rgb(0x60deff).a(active * 0.36),
                );
            }
            if mag > 0.02 && !stable {
                self.out.regions.push((q.grow(2.), size * 0.22))
            }
            g.glow(
                q.cx(),
                q.bottom() + 1. + 3. * mag,
                q.w * 0.62,
                6. + 4. * mag,
                NIGHT.a(0.44 - 0.09 * mag),
            );
            self.glyph(&img, q);
            if lit || (first_window..status).contains(&i) {
                g.fill(
                    R::mid(q.cx(), bar.bottom() - 4.5, 3.5 + active * 14., 3.),
                    1.5,
                    self.fg
                        .a(0.76)
                        .mix(if self.dark { rgb(0x86edff) } else { BLUE }, active),
                )
            }
            if self.hot(slot) || self.hot(q) {
                tip = Some((i, q, name, act))
            }
            x += sizes[i]
        }
        let hint = &mut self.m.motion.hint;
        let mut show = 0.;
        let locked = matches!(hint.target,Some(Switch(id)) if self.m.windows.iter().any(|(_,win)|win.h==id))
            && self.m.page == P::None
            && hint.fade.value > 0.18
            && !matches!(tip,Some((_,_,_,Switch(other))) if hint.target!=Some(Switch(other)))
            && Self::bridge(hint.anchor, g.w).has(mx, my);
        if locked {
            show = 1.;
        } else if let Some((id, q, label, act)) = tip {
            // Beim schnellen Überstreichen der Leiste keine flackernden Beschriftungen.
            if still || hint.hold(id, (mx, my), dt) {
                hint.label = label;
                hint.target = Some(act);
                hint.anchor = (q.cx(), q.y);
                show = 1.;
            } else {
                self.out.animating = true;
            }
        } else {
            hint.age = 0.;
        }
        self.out.animating |= hint
            .fade
            .to(show, dt, if show > 0. { 33. } else { 58. }, still);
        let alpha = hint.fade.value.clamp(0., 1.);
        if alpha > 0. {
            let at = hint.anchor;
            let name = hint.label.clone();
            let target = hint.target.clone();
            let detail = matches!(target, Some(Show(P::Player | P::Claude) | Switch(_)))
                && self.m.page == P::None
                && (home || self.m.replace);
            if detail {
                self.peek(target.as_ref().unwrap(), &name, at, alpha);
            } else if self.m.page == P::None || self.m.page == P::Windows {
                let w = (g.text_w(&name, 12.5, 550) + 24.).clamp(54., 334.);
                let tx = at.0.clamp(w / 2. + 4., g.w - w / 2. - 4.);
                let t = R::mid(tx, at.1 - 22. + 5. * (1. - alpha), w, 27.);
                g.fill(t, 11., rgb(0x0b1216).a(0.92 * alpha));
                g.stroke_v(t, 11., W.a(0.35 * alpha), W.a(0.14 * alpha), 1.);
                g.text(&name, t.grow(-4.), 12.5, 550, W.a(alpha), M);
                if !stable {
                    self.out.regions.push((t.grow(1.), 12.))
                }
            }
        }
    }

    // Keep the preview in place while crossing the gap above its icon.
    fn bridge(at: (f32, f32), screen: f32) -> R {
        let x = at.0.clamp(173., screen - 173.);
        R::new(x - 159., at.1 - 263., 318., 267.)
    }
    fn peek(&mut self, act: &Act, name: &str, at: (f32, f32), alpha: f32) {
        let g = self.g;
        let (w, h) = match act {
            Show(P::Claude) => (322., 148.),
            Show(P::Player) => (288., 88.),
            Switch(_) => (318., 249.),
            _ => return,
        };
        let x = at.0.clamp(0.5 * w + 14., g.w - 0.5 * w - 14.);
        let y = at.1 - 14. - h * 0.5 + 10. * (1. - alpha);
        let r = R::mid(x, y, w, h);
        let before = self.out.glass.len();
        if alpha < 1. {
            g.push(r.grow(18.), 28., alpha)
        }
        self.material(
            r,
            21.,
            self.base,
            if self.dark { 0.78 } else { 0.86 },
            0.25 * alpha,
        );
        for (_, _, op) in &mut self.out.glass[before..] {
            *op *= alpha;
        }
        match act {
            Show(P::Claude) => self.quota(r),
            Show(P::Player) => {
                self.cover(R::mid(r.x + 44., r.cy(), 60., 60.));
                let media = self.m.sys.media.as_ref();
                let title = media.map(|m| m.title.as_str()).unwrap_or("Musik");
                let artist = media
                    .map(|m| m.artist.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Keine Wiedergabe");
                let line = |top| R::new(r.x + 87., r.y + top, r.w - 103., 20.);
                g.text(title, line(13.), 14., 670, self.fg, L);
                g.text(artist, line(34.), 12.4, 490, self.sub, L);
                self.media_track(R::new(r.x + 87., r.y + 64., r.w - 104., 3.), self.fg);
            }
            Switch(id) => {
                if let Some((app, win)) =
                    self.m.windows.iter().find(|(_, win)| win.h == *id).cloned()
                {
                    if alpha > 0.18 {
                        self.hit(Self::bridge(at, g.w), Hover);
                        self.hit(R::new(r.x, r.y, r.w, 197.), Switch(*id));
                    }
                    self.app_icon(
                        &app.icon,
                        R::mid(r.x + 36., r.y + 34., 40., 40.),
                        '',
                        self.fg,
                    );
                    let status = if *id == self.m.foreground {
                        "Aktiv"
                    } else if win.min {
                        "Minimiert"
                    } else {
                        "Offen"
                    };
                    let color = if *id == self.m.foreground {
                        self.accent
                    } else {
                        self.sub
                    };
                    g.text(
                        name,
                        R::new(r.x + 67., r.y + 13., r.w - 150., 21.),
                        14.,
                        650,
                        self.fg,
                        L,
                    );
                    g.text(
                        status,
                        R::new(r.right() - 92., r.y + 13., 76., 21.),
                        11.5,
                        570,
                        color,
                        Al::R,
                    );
                    g.text(
                        &win.title,
                        R::new(r.x + 67., r.y + 36., r.w - 82., 21.),
                        12.,
                        490,
                        self.sub,
                        L,
                    );
                    let area = R::new(r.x + 13., r.y + 64., r.w - 26., 129.);
                    g.fill_v(area, 12., NIGHT.a(0.65), NIGHT.a(0.48));
                    g.stroke_v(area, 12., NIGHT.a(0.44), W.a(0.19), 0.9);
                    self.app_icon(
                        &app.icon,
                        R::mid(area.cx(), area.cy(), 54., 54.),
                        '',
                        self.sub,
                    );
                    self.out.preview = Some(crate::thumbnail::Preview {
                        id: *id,
                        pid: win.pid,
                        area: area.grow(-3.),
                        alpha: smooth(alpha),
                    });
                    let first = self.out.hits.len();
                    self.window_actions(&win, r.x + 39., r.bottom() - 28., 60.);
                    if alpha < 0.5 {
                        self.out.hits.truncate(first)
                    }
                }
            }
            _ => {}
        }
        if alpha < 1. {
            g.pop()
        }
        if !self.m.home {
            // Während des Einblendens bleibt der native Ausschnitt konstant.
            self.out.regions.push((
                R::new(
                    x - w * 0.5 - 16.,
                    g.h - 410. - self.m.bar_inset,
                    w + 32.,
                    410.,
                ),
                20.,
            ));
        }
    }
    pub(super) fn launch(&mut self, r: R) {
        let g = self.g;
        let x = r.x + 19.;
        let w = r.w - 38.;
        let search = R::new(x, r.y + 17., w, 42.);
        self.hit(search, Show(P::Search));
        g.fill(search, 13., self.wash);
        g.stroke(search, 13., self.fg.a(0.14), 1.);
        g.icon('', x + 21., search.cy(), 15., self.fg);
        g.text(
            "Apps und Dateien suchen",
            R::new(x + 40., search.y, w - 55., 42.),
            14.,
            490,
            self.sub,
            L,
        );
        let a = R::new(x, r.y + 72., w, 58.);
        self.hit(a, Home);
        g.fill_v(a, 15., rgb(0x617690).a(0.38), rgb(0x829392).a(0.2));
        self.badge(0, R::mid(x + 29., a.cy(), 36., 36.));
        g.text(
            "Luma öffnen",
            R::new(x + 59., a.y + 6., w - 96., 23.),
            14.,
            680,
            self.fg,
            L,
        );
        g.text(
            "Widgets, Musik und Claude",
            R::new(x + 59., a.y + 27., w - 96., 20.),
            12.5,
            470,
            self.sub,
            L,
        );
        g.icon('', a.right() - 23., a.cy(), 14., self.sub);
        g.text(
            "Schnellzugriff",
            R::new(x + 5., r.y + 135., 221., 40.),
            13.,
            650,
            self.fg,
            L,
        );
        self.pill(
            R::new(x + w - 103., r.y + 141., 103., 29.),
            "Alle Apps",
            Tab(1),
            false,
        );
        let mut choices = vec![
            ("Capture".to_owned(), Capture, Image::Badge(8)),
            ("Dateien".to_owned(), Show(P::Files), Image::Badge(2)),
            ("Browser".into(), Tab(5), Image::Badge(3)),
            ("Claude".into(), Show(P::Claude), Image::Claude),
            ("Musik".into(), Show(P::Player), Image::Badge(6)),
            (
                "Gemini".into(),
                Open("https://gemini.google.com/".into()),
                Image::Badge(4),
            ),
            ("Fenster".into(), Show(P::Windows), Image::Badge(5)),
        ];
        for (i, p) in self.m.prefs.pins.iter().enumerate() {
            choices.push((p.name.clone(), Pinned(i), Image::App(p.path.clone())))
        }
        for part in [
            "visual studio code",
            "discord",
            "spotify",
            "google chrome",
            "chatgpt",
            "terminal",
            "rechner",
            "editor",
            "task-manager",
            "einstellungen",
        ] {
            if choices.len() >= 12 {
                break;
            }
            if let Some(p) = self
                .m
                .items
                .iter()
                .find(|p| p.kind == Kind::App && p.name.eq_ignore_ascii_case(part))
            {
                if !choices
                    .iter()
                    .any(|(s, _, _)| s.eq_ignore_ascii_case(&p.name))
                {
                    choices.push((
                        p.name.clone(),
                        Open(p.path.clone()),
                        Image::App(p.path.clone()),
                    ));
                }
            }
        }
        for (name, page, b) in [
            ("Steuerung", P::Center, 7),
            ("Apps", P::Search, 1),
            ("Luma", P::Settings, 0),
        ] {
            if choices.len() < 12 {
                choices.push((name.into(), Show(page), Image::Badge(b)))
            }
        }
        for (i, (name, act, img)) in choices.into_iter().take(12).enumerate() {
            let q = R::new(
                x + (i % 6) as f32 * w / 6.,
                r.y + 181. + (i / 6) as f32 * 83.,
                w / 6.,
                78.,
            );
            self.hit(q, act);
            let level = self.warmth(q);
            if level > 0. {
                g.fill_v(
                    q.grow(-1.),
                    16.,
                    self.wash.a(1.42 * level),
                    self.wash.a(0.64 * level),
                );
                g.stroke_v(q.grow(-1.), 16., W.a(0.34 * level), W.a(0.06 * level), 0.85);
            }
            let v = if self.m.still() { 0. } else { level };
            let d = 39. + 5. * v;
            self.glyph(&img, R::mid(q.cx(), q.y + 27. - 2.5 * v, d, d));
            g.text(
                &name,
                R::new(q.x + 3., q.y + 49., q.w - 6., 23.),
                11.6,
                530,
                self.fg,
                M,
            );
        }
        let y = r.bottom() - 39.;
        g.line(x, y - 34., x + w, y - 34., self.fg.a(0.14), 1.);
        self.pill(
            R::new(x, y - 17., 144., 34.),
            "Einstellungen",
            Show(P::Settings),
            false,
        );
        self.pill(
            R::new(x + 158., y - 17., 112., 34.),
            "Fokuszeit",
            Show(P::Focus),
            false,
        );
        self.pill(
            R::new(x + w - 185., y - 17., 185., 34.),
            if self.m.tray_until.is_some() {
                "Windows-Leiste schließen"
            } else if self.m.replace {
                "Windows-Leiste · 15 s"
            } else {
                "Luma-Desktop aktivieren"
            },
            Tray,
            false,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dock_mit_vergroesserung_bleibt_im_bild() {
        for width in [755., 1024., 1440., 1920.] {
            for n in 7..=28 {
                let step = fit(width, n, 62.);
                assert!(step * (n as f32 + 1.9) + 14. < width)
            }
        }
    }
}
