use super::*;
use crate::settings::{GROUPS, TABS, WINDOWS};

const VERSION: &str = env!("CARGO_PKG_VERSION");
impl View<'_> {
    pub(super) fn settings(&mut self, r: R) {
        let g = self.g;
        let side = if r.w < 800. { 190. } else { 216. };
        let split = r.x + side;
        let tab = self.m.tab;
        let pad = if side < 200. { 14. } else { 20. };
        let x = r.x + pad;
        let sw = side - 2. * pad;
        g.line(
            split,
            r.y + 21.,
            split,
            r.bottom() - 21.,
            self.fg.a(0.13),
            1.,
        );
        let brand = R::new(x + 6., r.y + 23., 36., 36.);
        g.fill_v(brand, 12., rgb(0x84f5dc), rgb(0x35b9bb));
        for i in 0..3 {
            let l = brand.x + 9. + i as f32 * 6.;
            g.line(l, brand.cy() + 7., l + 6., brand.cy() - 7., INK, 4.);
        }
        g.text(
            "Luma",
            R::new(x + 53., r.y + 18., sw - 53., 27.),
            20.,
            720,
            self.fg,
            L,
        );
        g.text(
            "Einstellungen",
            R::new(x + 53., r.y + 42., sw - 53., 20.),
            12.5,
            540,
            self.sub,
            L,
        );
        for (i, (label, glyph)) in TABS.iter().enumerate() {
            let q = R::new(x, r.y + 86. + i as f32 * 46., sw, 41.);
            let active = i == tab;
            self.hit(q, Tab(i));
            let hover = self.warmth(q);
            let col = if active { self.accent } else { self.fg };
            g.fill(
                q,
                14.,
                if active {
                    self.accent.a(0.16)
                } else {
                    self.wash.a(hover)
                },
            );
            if active {
                g.fill(R::mid(q.x + 2., q.cy(), 3., 17.), 1.5, col);
            }
            if i == WINDOWS {
                for j in 0..4 {
                    g.fill(
                        R::mid(
                            x + 19. + (j % 2) as f32 * 8.,
                            q.cy() - 4. + (j / 2) as f32 * 8.,
                            6.5,
                            6.5,
                        ),
                        0.7,
                        col,
                    );
                }
            } else {
                g.icon(*glyph, x + 23., q.cy(), 16., col);
            }
            g.text(
                label,
                R::new(x + 42., q.y, sw - 43., q.h),
                14.,
                if active { 660 } else { 510 },
                col,
                L,
            );
        }
        let bottom = r.bottom() - 22.;
        for (i, (glyph, name, a)) in [
            (
                '\u{e7f4}',
                if self.m.replace {
                    if self.m.tray_until.is_some() {
                        "Leiste schließen"
                    } else {
                        "Windows · 15 s"
                    }
                } else {
                    "Luma aktivieren"
                },
                Tray,
            ),
            ('\u{e7e8}', "Luma beenden", Quit),
        ]
        .into_iter()
        .enumerate()
        {
            let q = R::new(x, bottom - 80. + 41. * i as f32, sw, 38.);
            self.hit(q, a);
            let t = self.warmth(q);
            g.fill(q, 13., self.wash.a(0.55 + t));
            g.icon(glyph, q.x + 22., q.cy(), 14., self.sub);
            g.text(
                name,
                R::new(q.x + 41., q.y, q.w - 44., q.h),
                13.,
                560,
                self.fg,
                L,
            );
        }
        let content = R::new(split + 23., r.y + 65., r.right() - split - 46., r.h - 87.);
        let title = if tab == WINDOWS && !self.m.query.trim().is_empty() {
            "Suchergebnisse"
        } else if tab == WINDOWS {
            self.m.category.map_or("Windows", |i| GROUPS[i].0)
        } else {
            TABS[tab].0
        };
        let back = tab == WINDOWS && (self.m.category.is_some() || !self.m.query.is_empty());
        if back {
            self.control(
                R::new(content.x, r.y + 17., 32., 32.),
                '\u{e72b}',
                Category(None),
            );
        }
        let offset = if back { 43. } else { 0. };
        g.text(
            title,
            R::new(content.x + offset, r.y + 10., content.w - 45. - offset, 46.),
            23.,
            700,
            self.fg,
            L,
        );
        match tab {
            0 | 1 => self.preferences(content, tab == 1),
            WINDOWS => self.windows_settings(content),
            3 => self.shortcuts(content),
            _ => self.about(content),
        }
    }

    fn banner(&self, q: R, title: &str, sub: &str, gaming: bool) {
        let g = self.g;
        g.push(q, 20., 1.);
        let photo = R::mid(q.cx(), q.cy() - q.h * 0.19, q.w, q.w * 0.5625);
        g.image(&self.wall.0, photo, 1.);
        g.fill_v(q, 0., rgb(0x061124).a(0.26), rgb(0x041623).a(0.66));
        g.glow(q.x + 55., q.cy(), q.w * 0.61, q.h * 1.9, NIGHT.a(0.86));
        if gaming {
            g.glow(q.right() - 90., q.cy(), 280., 155., rgb(0x663ade).a(0.74));
            for i in 0..22 {
                let t = i as f32 / 22.;
                let pts: Vec<_> = (0..=64)
                    .map(|j| {
                        let u = j as f32 / 64.;
                        (
                            q.x + q.w * (0.39 + u * 0.64),
                            q.y + q.h
                                * (0.81 - 0.44 * u + 0.29 * (u * 6. + t * 2.7).sin() + 0.22 * t),
                        )
                    })
                    .collect();
                g.wave(
                    &pts,
                    q.bottom(),
                    MINT.a(0.),
                    W.a(0.),
                    Some((MINT.mix(rgb(0xd9a0ff), t).a(0.49), 1.)),
                );
            }
        }
        g.text(
            title,
            R::new(q.x + 21., q.cy() - 32., q.w - 162., 37.),
            if q.h > 114. { 30. } else { 24. },
            730,
            W,
            L,
        );
        g.text(
            sub,
            R::new(q.x + 22., q.cy() + 4., q.w - 116., 25.),
            13.5,
            540,
            W.a(0.9),
            L,
        );
        if !gaming {
            let d = q.h.min(120.) * 0.34;
            for i in 0..3 {
                let x = q.right() - d * 2.85 + d * 0.60 * i as f32;
                g.line(
                    x,
                    q.cy() + d * 0.57,
                    x + d * 0.52,
                    q.cy() - d * 0.57,
                    W.a(0.95),
                    d * 0.39,
                );
            }
        }
        g.pop();
        g.stroke_v(q, 20., W.a(0.32), W.a(0.09), 1.);
    }

    fn preferences(&mut self, c: R, games: bool) {
        let g = self.g;
        let banner = R {
            h: (c.h * 0.25).min(122.),
            ..c
        };
        let rows: &[(usize, char, &str)] = if games {
            self.banner(
                banner,
                "Spiele & Apps",
                "Fenster, Notch und Spielstart",
                true,
            );
            &[
                (
                    6,
                    '\u{e8a7}',
                    "Fenster abrunden und Abstand beim Teilen lassen",
                ),
                (7, '\u{e73f}', "Schmaler Streifen, der Klicks durchlässt"),
                (
                    8,
                    '\u{e740}',
                    "Auch über randlosen Spielen auf dem Hauptmonitor",
                ),
                (
                    9,
                    '\u{e768}',
                    "Für Spiele und Apps, die du über Luma öffnest",
                ),
            ]
        } else {
            self.banner(
                banner,
                "Luma Desktop",
                if self.m.replace {
                    "Eigener Desktop mit Luma-Leiste"
                } else {
                    "Kleines Dock über Windows"
                },
                false,
            );
            &[
                (0, '\u{e708}', "Dunkle Menüs und Widgets"),
                (1, '\u{e91b}', "Deckende Menüs und Widgets"),
                (2, '\u{e768}', "Animationen und Übergänge ausschalten"),
                (3, '\u{e80f}', "Informationen neben der großen Uhr anzeigen"),
                (5, '\u{e8a9}', "Mehr Platz in der Leiste"),
            ]
        };
        let row_h = (c.h - banner.h - 60.) / rows.len() as f32;
        let area = R::new(c.x, banner.bottom() + 12., c.w, row_h * rows.len() as f32);
        g.fill(area, 18., self.wash.a(0.56));
        for (j, &(i, glyph, sub)) in rows.iter().enumerate() {
            let q = R::new(c.x, area.y + j as f32 * row_h, c.w, row_h);
            if j > 0 {
                g.line(q.x + 53., q.y, q.right() - 19., q.y, self.fg.a(0.09), 0.8);
            }
            self.hit(q, Toggle(i));
            let hover = self.warmth(q);
            g.fill(q.grow(-2.), 15., self.wash.a(hover));
            g.icon(glyph, q.x + 27., q.cy(), 18., self.accent);
            let text_x = q.x + 52.;
            g.text(
                OPTIONS[i],
                R::new(text_x, q.cy() - 21., q.w - 130., 24.),
                15.,
                610,
                self.fg,
                L,
            );
            g.text(
                sub,
                R::new(text_x, q.cy() + 1., q.w - 130., 19.),
                12.5,
                455,
                self.sub,
                L,
            );
            let b = R::mid(q.right() - 39., q.cy(), 43., 24.);
            let still = self.m.still();
            let toggle = &mut self.m.motion.toggles[i];
            self.out.animating |= toggle.to(
                if self.m.prefs.switches[i] { 1. } else { 0. },
                self.dt,
                28.,
                still,
            );
            let t = toggle.value.clamp(0., 1.);
            let color = self.fg.a(0.18).mix(
                if self.dark {
                    rgb(0x1bae96)
                } else {
                    rgb(0x13796c)
                },
                t,
            );
            g.fill_v(b, 12., color.mix(W, 0.12), color);
            g.stroke_v(b, 12., W.a(0.33), W.a(0.07), 0.9);
            let thumb = R::mid(
                b.cx() + 19. * (t - 0.5),
                b.cy(),
                19. + 16. * t * (1. - t) + hover,
                19.,
            );
            g.fill_v(thumb, 9.5, W, rgb(0xdfece9));
        }
        let y = c.bottom() - 36.;
        if games {
            self.pill(
                R::new(c.x, y, 151., 36.),
                "Spiele verwalten",
                Show(P::Library),
                false,
            );
            self.pill(
                R::new(c.x + 159., y, 126., 36.),
                "Spielmodus",
                Open("ms-settings:gaming-gamemode".into()),
                false,
            );
            if !self.m.still() {
                self.pill(
                    R::new(c.right() - 160., y, 160., 36.),
                    "Start ausprobieren",
                    Demo,
                    true,
                );
            }
        } else {
            self.pill(
                R::new(c.x, y, 184., 36.),
                if self.m.replace {
                    "Zu Windows wechseln"
                } else {
                    "Luma-Desktop aktivieren"
                },
                Taskbar,
                false,
            );
            if self.m.replace {
                self.pill(
                    R::new(c.right() - 175., y, 175., 36.),
                    "Widgets zurücksetzen",
                    Arrange,
                    false,
                );
            } else {
                self.pill(
                    R::new(c.right() - 208., y, 208., 36.),
                    OPTIONS[4],
                    Toggle(4),
                    self.m.prefs.switches[4],
                );
            }
        }
    }

    fn windows_settings(&mut self, c: R) {
        let g = self.g;
        let search = R { h: 41., ..c };
        g.fill(search, 14., self.wash);
        g.stroke(search, 14., self.accent.a(0.33), 1.);
        g.icon('\u{e721}', c.x + 23., search.cy(), 16., self.accent);
        let field = R::new(c.x + 44., c.y, c.w - 90., 41.);
        if self.m.query.is_empty() {
            g.text("Windows durchsuchen", field, 14., 510, self.sub, L);
        } else {
            let mut query = self.m.query.as_str();
            while g.text_w(query, 14., 510) > field.w - 6. {
                query = &query[query.chars().next().unwrap().len_utf8()..];
            }
            g.text(query, field, 14., 510, self.fg, L);
            let caret = field.x + g.text_w(query, 14., 510) + 2.;
            g.line(caret, c.y + 11., caret, c.y + 30., self.accent, 1.5);
            self.control(
                R::new(c.right() - 36., c.y + 5., 31., 31.),
                '\u{e711}',
                Category(self.m.category),
            );
        }
        let body = R::new(c.x, c.y + 52., c.w, c.h - 99.);
        let y = c.bottom() - 35.;
        self.pill(
            R::new(c.x, y, 177., 35.),
            "Alle Einstellungen",
            Open("ms-settings:".into()),
            false,
        );
        if self.m.category.is_none() && self.m.query.trim().is_empty() {
            let w = (c.w - 9.) * 0.5;
            let h = (body.h - 5. * 7.) / 6.;
            for (i, group) in GROUPS.iter().enumerate() {
                let q = R::new(
                    c.x + (w + 9.) * (i % 2) as f32,
                    body.y + (h + 7.) * (i / 2) as f32,
                    w,
                    h,
                );
                self.hit(q, Category(Some(i)));
                let t = self.warmth(q);
                g.fill(q, 13., self.wash.a(0.75 + t));
                g.icon(group.1, q.x + 23., q.cy(), 17., self.accent);
                g.text(
                    group.0,
                    R::new(q.x + 44., q.y, w - 65., h),
                    14.,
                    570,
                    self.fg,
                    L,
                );
                g.icon('\u{e76c}', q.right() - 16., q.cy(), 10., self.sub);
            }
            g.text(
                &format!("{} Direktlinks", crate::settings::PAGES.len()),
                R::new(c.right() - 170., y, 167., 35.),
                13.,
                520,
                self.sub,
                Al::R,
            );
        } else {
            let count = self.m.results.len();
            if count == 0 {
                g.text("Keine Treffer", body, 16., 560, self.sub, M);
            }
            let h = body.h / ROWS as f32;
            for j in 0..ROWS {
                let i = self.m.scroll + j;
                let Some(it) = self.m.results.get(i).cloned() else {
                    break;
                };
                let q = R::new(c.x, body.y + j as f32 * h, c.w, h - 3.);
                self.hit(q, Row(i));
                let t = self.warmth(q);
                g.fill(
                    q,
                    13.,
                    if i == self.m.selected {
                        self.accent.a(0.16)
                    } else {
                        self.wash.a(0.35 + t)
                    },
                );
                let icon = GROUPS
                    .iter()
                    .find(|group| group.0 == it.detail)
                    .map_or('\u{e713}', |g| g.1);
                g.icon(icon, q.x + 23., q.cy(), 17., self.accent);
                g.text(
                    &it.name,
                    R::new(q.x + 46., q.y, q.w - 85., q.h),
                    14.5,
                    580,
                    self.fg,
                    L,
                );
                g.icon('\u{e8a7}', q.right() - 23., q.cy(), 13., self.sub);
            }
            if count > 0 {
                g.text(
                    &format!(
                        "{} – {} von {}",
                        self.m.scroll + 1,
                        (self.m.scroll + ROWS).min(count),
                        count
                    ),
                    R::new(c.right() - 270., y, 176., 35.),
                    13.,
                    530,
                    self.sub,
                    Al::R,
                );
                if self.m.scroll > 0 {
                    self.control(R::new(c.right() - 76., y, 35., 35.), '\u{e70e}', Scroll(-6));
                }
                if self.m.scroll + ROWS < count {
                    self.control(R::new(c.right() - 35., y, 35., 35.), '\u{e70d}', Scroll(6));
                }
            }
        }
    }

    fn shortcuts(&mut self, c: R) {
        let g = self.g;
        let h = (c.h - 46.) / self.m.hooks.len() as f32;
        for (i, (id, title, key)) in [
            (0, "Dashboard", "Win + Alt + H"),
            (1, "Suche", "Strg + Alt + Leertaste"),
            (2, "Kontrollzentrum", "Win + Alt + C"),
            (3, "Fensterübersicht", "Win + Alt + W"),
            (4, "Taskleiste wechseln", "Win + Alt + T"),
            (6, "Luma-Einstellungen", "Win + Alt + I"),
            (7, "Luma Capture", "Win + Umschalt + S"),
            (8, "Luma Capture", "Druck"),
            (5, "Luma Capture", "Win + Alt + S"),
        ]
        .into_iter()
        .enumerate()
        {
            let q = R::new(c.x, c.y + i as f32 * h, c.w, h - 6.);
            g.fill(q, 15., self.wash.a(0.68));
            g.circle(
                q.x + 20.,
                q.cy(),
                4.,
                if self.m.hooks[id] { self.accent } else { SUN },
            );
            g.text(
                title,
                R::new(q.x + 38., q.y, q.w - 244., q.h),
                15.,
                560,
                self.fg,
                L,
            );
            let k = R::mid(q.right() - 110., q.cy(), 193., (q.h - 4.).min(31.));
            g.fill(k, 9., self.wash);
            g.text(key, k, 14., 600, self.fg, M);
        }
        g.text(
            "Orange markierte Kürzel sind auf diesem PC nicht verfügbar.",
            R::new(c.x, c.bottom() - 36., c.w, 36.),
            13.,
            500,
            self.sub,
            M,
        );
    }

    fn about(&mut self, c: R) {
        let g = self.g;
        let banner = R { h: c.h * 0.36, ..c };
        self.banner(
            banner,
            "Luma Desktop",
            &format!(
                "Version {VERSION}    ·    {}",
                if cfg!(target_arch = "x86_64") {
                    "x64"
                } else {
                    std::env::consts::ARCH
                }
            ),
            false,
        );
        let h = (c.h - banner.h - 68.) / 4.;
        for (i, (label, value)) in [
            ("Windows", crate::native::windows_build().to_owned()),
            ("Anzeige", crate::native::resolution()),
            (
                "Arbeitsspeicher",
                if self.m.sys.ram_gb.1 > 0. {
                    format!("{:.1} GB", self.m.sys.ram_gb.1)
                } else {
                    "–".into()
                },
            ),
            (
                "Oberfläche",
                if self.m.replace {
                    "Luma-Desktop"
                } else {
                    "Kleines Dock"
                }
                .into(),
            ),
        ]
        .iter()
        .enumerate()
        {
            let q = R::new(c.x, banner.bottom() + 11. + i as f32 * h, c.w, h);
            g.text(label, R::new(q.x + 5., q.y, 173., h), 14., 530, self.sub, L);
            g.text(
                value,
                R::new(q.x + 180., q.y, q.w - 186., h),
                14.,
                610,
                self.fg,
                Al::R,
            );
            g.line(
                q.x + 5.,
                q.bottom(),
                q.right() - 5.,
                q.bottom(),
                self.fg.a(0.12),
                0.8,
            );
        }
        self.pill(
            R::new(c.x, c.bottom() - 36., 180., 36.),
            "Systeminformationen",
            Open("ms-settings:about".into()),
            false,
        );
        self.pill(
            R::new(c.right() - 158., c.bottom() - 36., 158., 36.),
            "Windows Update",
            Open("ms-settings:windowsupdate".into()),
            false,
        );
    }
}
