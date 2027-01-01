use super::*;
impl View<'_> {
    pub(super) fn update_panel(&mut self, dt: f32) -> f32 {
        let still = self.m.still();
        let m = &mut self.m.motion;
        let page = self.m.page;
        if m.snapshot
            .as_ref()
            .is_some_and(|s| s.page != page || s.home != self.m.home)
        {
            m.leaving = m
                .snapshot
                .take()
                .filter(|s| s.home == self.m.home && (s.home || self.m.replace));
            m.exit = 0.;
            m.panel = Default::default();
        }
        let mut dim = 0.0_f32;
        if let Some(s) = m.leaving.as_ref() {
            m.exit = (m.exit + dt / if s.origin.is_some() { 0.158 } else { 0.124 }).min(1.);
            if still || m.exit == 1. {
                m.leaving = None;
            } else {
                self.out.animating = true;
                dim = s.level * (1. - smooth(m.exit));
            }
        }
        if page != P::None {
            self.out.animating |=
                m.panel
                    .to(1., dt, if m.origin.is_some() { 27. } else { 30. }, still);
            let a = m.panel.value.clamp(0., 1.);
            dim += a * (1. - dim)
        }
        dim
    }
    // Position, Skalierung und Eingabe verwenden dieselbe Abbildung.
    fn pose(rect: R, level: f32, origin: Option<R>) -> (R, f32) {
        let f = 1. - level;
        if let Some(start) = origin {
            let small = (start.w / rect.w).min(start.h / rect.h).clamp(0.13, 0.52);
            let scale = 1. - (1. - small) * f;
            let path = f * f.abs().powf(0.23);
            let cx = rect.cx() + (start.cx() - rect.cx()) * path;
            let cy = rect.cy() + (start.cy() - rect.cy()) * path;
            return (R::mid(cx, cy, rect.w * scale, rect.h * scale), scale);
        }
        let scale = 1. - 0.077 * f;
        (
            R::mid(
                rect.cx(),
                rect.cy() + 26. * f,
                rect.w * scale,
                rect.h * scale,
            ),
            scale,
        )
    }
    pub(super) fn panel(&mut self) {
        let g = self.g;
        if let Some(previous) = &self.m.motion.leaving {
            let fade = 1. - smooth(self.m.motion.exit);
            let amount = fade * previous.level;
            let (q, s) = Self::pose(previous.rect, amount, previous.origin);
            let alpha = if previous.origin.is_some() {
                smooth(amount * 1.50)
            } else {
                amount.clamp(0., 1.)
            };
            g.linear_image(&previous.bmp, q.grow(17. * s), alpha);
            if !self.m.home {
                self.out.regions.push((q.grow(18.), 33. * s));
                if !self.m.solid() && !self.m.no_backdrop {
                    self.out.glass.push((q, 33. * s, amount));
                }
            }
        }
        let (w, h, title) = match self.m.page {
            P::Search | P::Library => (614., 440., ""),
            P::Files => (614., 440., "Dateien"),
            P::Windows => (644., 440., "Fenster"),
            P::Settings => ((g.w - 36.).min(876.), (g.h - 168.).min(554.), ""),
            P::Calendar => (388., 399., "Kalender"),
            P::Player => (414., 408., "Wiedergabe"),
            P::Center => (480., 442., "Kontrollzentrum"),
            P::Wifi | P::Bluetooth | P::Mixer => (480., 442., ""),
            P::Stats => (462., 400., "System"),
            P::Claude => (514., 442., "Claude Code"),
            P::Launch => (578., 428., ""),
            P::Focus => (402., 421., "Fokus"),
            P::None => return,
        };
        let cy = if self.m.page == P::Launch {
            g.h - h / 2. - if self.m.home { 100. } else { 72. }
        } else if self.m.home {
            ((g.h - 65.) * 0.5).max(h * 0.5 + 64.)
        } else {
            g.h - h / 2. - if self.m.replace { 76. } else { 89. }
        };
        let cy = if self.m.home {
            cy
        } else {
            (cy - self.m.bar_inset).max(h * 0.5 + 16.)
        };
        let snap = |v: f32| ((v - 17.) * g.scale).round() / g.scale + 17.;
        let r = R::new(snap((g.w - w) * 0.5), snap(cy - h * 0.5), w, h);
        let level = self.m.motion.panel.value;
        let origin = self.m.motion.origin;
        let (q, s) = Self::pose(r, level, origin);
        let old = self
            .m
            .motion
            .snapshot
            .take()
            .filter(|prev| prev.rect == r)
            .map(|p| p.bmp);
        let first = self.out.hits.len();
        let backdrop = self.out.glass.len();
        let mouse = self.m.mouse;
        self.m.mouse = (r.x + (mouse.0 - q.x) / s, r.y + (mouse.1 - q.y) / s);
        let result = g.layer(r.grow(17.), old, || self.panel_body(r, title));
        self.m.mouse = mouse;
        if let Ok(bmp) = result {
            let alpha = if origin.is_some() {
                smooth(level * 1.68)
            } else {
                level.clamp(0., 1.)
            };
            g.linear_image(&bmp, q.grow(17. * s), alpha);
            self.m.motion.snapshot = Some(crate::motion::Snapshot {
                bmp,
                rect: r,
                page: self.m.page,
                home: self.m.home,
                level,
                origin,
            });
            let map = |a: R| {
                R::new(
                    q.x + (a.x - r.x) * s,
                    q.y + (a.y - r.y) * s,
                    a.w * s,
                    a.h * s,
                )
            };
            for (bound, act) in &mut self.out.hits[first..] {
                *bound = map(*bound);
                if let Volume(a) = act {
                    *a = map(*a);
                }
            }
            for (bound, k, op) in &mut self.out.glass[backdrop..] {
                *bound = map(*bound);
                *k *= s;
                *op *= alpha;
            }
            if origin.is_some() && alpha < 0.24 {
                self.out.hits.truncate(first)
            }
        } else {
            self.panel_body(r, title)
        }
        self.out.regions.push((q.grow(17.), 33. * s + 17.));
    }
    fn panel_body(&mut self, r: R, title: &str) {
        let g = self.g;
        self.glass(
            r,
            33.,
            self.base,
            if matches!(self.m.page, P::Center | P::Claude) {
                0.70
            } else {
                0.84
            },
        );
        if !title.is_empty() {
            g.text(
                title,
                R::new(r.x + 25., r.y + 15., r.w - 100., 36.),
                22.,
                680,
                self.fg,
                L,
            );
        }
        if self.m.page == P::Launch {
            self.launch(r);
            return;
        }
        self.control(
            R::new(r.right() - 51., r.y + 16., 33., 33.),
            '',
            Show(P::None),
        );
        match self.m.page {
            P::Search | P::Library | P::Files | P::Windows => self.list(r),
            P::Settings => self.settings(r),
            P::Calendar => self.calendar(r),
            P::Center => self.center(r),
            P::Wifi | P::Bluetooth => self.devices(r),
            P::Mixer => self.mixer(r),
            P::Focus => self.focus(r),
            P::Stats => self.stats(r),
            P::Claude => self.claude_panel(r),
            P::Player => self.player(r),
            _ => {}
        }
    }
    fn list(&mut self, r: R) {
        let g = self.g;
        let windows = self.m.page == P::Windows;
        let library = self.m.page == P::Library;
        match self.m.page {
            P::Search | P::Library => {
                g.icon('', r.x + 34., r.y + 33., 21., self.fg);
                let field = R::new(
                    r.x + 58.,
                    r.y + 8.,
                    r.w - if library { 248. } else { 131. },
                    48.,
                );
                if self.m.query.is_empty() {
                    g.text(
                        if library {
                            "Spiele und Apps suchen"
                        } else if self.m.tab == 5 {
                            "Im Web suchen"
                        } else {
                            "Apps, Dateien und Einstellungen"
                        },
                        field,
                        21.,
                        450,
                        self.sub,
                        L,
                    )
                } else {
                    let mut query = self.m.query.as_str();
                    while g.text_w(query, 22., 550) > field.w - 6. {
                        query = &query[query.chars().next().unwrap().len_utf8()..]
                    }
                    g.text(query, field, 22., 550, self.fg, L);
                    let x = field.x + g.text_w(query, 22., 550) + 2.;
                    g.line(x, field.y + 13., x, field.bottom() - 11., self.accent, 1.8);
                }
                let mut x = r.x + 21.;
                let tabs: &[&str] = if library {
                    &["Alle Apps", "Spiele", "Im Widget"]
                } else {
                    &[
                        "Alle",
                        "Apps",
                        "Dateien",
                        "Einstellungen",
                        "Aktionen",
                        "Web",
                    ]
                };
                for (i, s) in tabs.iter().enumerate() {
                    let w = g.text_w(s, 13., 600).ceil() + 29.;
                    self.pill(R::new(x, r.y + 62., w, 31.), s, Tab(i), i == self.m.tab);
                    x += w + 7.;
                }
                if library {
                    self.pill(
                        R::new(r.right() - 176., r.y + 16., 116., 33.),
                        "Durchsuchen",
                        Pick,
                        false,
                    );
                    let count = self.m.prefs.favorites.len();
                    g.text(
                        &format!("{count} von {} im Widget", crate::library::CAPACITY),
                        R::new(r.right() - 261., r.y + 62., 200., 30.),
                        13.,
                        540,
                        self.sub,
                        Al::R,
                    );
                }
                self.control(R::new(r.right() - 51., r.y + 61., 32., 32.), '', Refresh);
            }
            P::Files => {
                self.control(R::new(r.x + 20., r.y + 58., 33., 33.), '', Up);
                let label = if self.m.folder.is_empty() {
                    "Schnellzugriff"
                } else {
                    &self.m.folder
                };
                g.text(
                    label,
                    R::new(r.x + 64., r.y + 58., r.w - 144., 33.),
                    14.,
                    550,
                    self.sub,
                    L,
                );
                self.control(R::new(r.right() - 51., r.y + 58., 32., 32.), '', Refresh);
                let path = if self.m.folder.is_empty() {
                    "shell:MyComputerFolder"
                } else {
                    &self.m.folder
                };
                self.pill(
                    R::new(r.right() - 229., r.y + 16., 168., 33.),
                    "Im Explorer öffnen",
                    Open(path.into()),
                    false,
                );
            }
            _ => {
                g.text(
                    "Wechseln",
                    R::new(r.x + 25., r.y + 59., 180., 30.),
                    14.,
                    600,
                    self.sub,
                    L,
                );
                for (i, label) in ["Links", "Rechts", "Klein", "Größe", "Zu"]
                    .iter()
                    .enumerate()
                {
                    g.text(
                        label,
                        R::mid(r.right() - 226. + i as f32 * 46., r.y + 74., 45., 29.),
                        11.5,
                        540,
                        self.sub,
                        M,
                    );
                }
            }
        }
        let count = self.m.count();
        if count == 0 {
            let msg = if windows {
                "Keine weiteren Fenster"
            } else if !self.m.issue.is_empty() {
                &self.m.issue
            } else if self.m.loading {
                "Wird geladen …"
            } else if library && self.m.query.is_empty() && self.m.tab == 2 {
                "Noch keine Spiele oder Apps im Widget"
            } else if library {
                "Keine Treffer. Wähle eine Datei über „Durchsuchen“."
            } else if self.m.page == P::Files {
                "Ordner ist leer"
            } else {
                "Keine Treffer"
            };
            g.text(msg, r.grow(-32.), 17., 550, self.sub, M)
        }
        for j in 0..ROWS {
            let i = j + self.m.scroll;
            if i >= count {
                break;
            }
            let q = R::new(r.x + 15., r.y + 105. + j as f32 * 49., r.w - 30., 47.);
            let sel = i == self.m.selected;
            if self.hot(q) || sel {
                g.fill(
                    q,
                    14.,
                    if self.hot(q) {
                        self.wash
                    } else {
                        BLUE.a(if self.dark { 0.37 } else { 0.12 })
                    },
                )
            }
            let ic = R::mid(q.x + 26., q.cy(), 30., 30.);
            let (name, sub, path, glyph) = if windows {
                let (id, win) = self.m.windows[i].clone();
                let info = if win.min {
                    format!("{}  ·  Minimiert", id.name)
                } else {
                    id.name.clone()
                };
                self.hit(q, Switch(win.h));
                (win.title.clone(), info, id.icon.clone(), '')
            } else {
                let item = self.m.results[i].clone();
                self.hit(
                    q,
                    if library {
                        Favorite(item.clone())
                    } else {
                        Row(i)
                    },
                );
                let glyph = match item.kind {
                    Kind::Setting => '',
                    Kind::Capture => '',
                    Kind::Panel(_) | Kind::Shortcut => '',
                    Kind::Folder => '',
                    Kind::File => '',
                    Kind::App => '',
                    Kind::Web => '',
                };
                let path = if matches!(item.kind, Kind::App) {
                    item.path.clone()
                } else {
                    String::new()
                };
                if library {
                    let added = self.m.prefs.favorite(&item).is_some();
                    let b = R::mid(q.right() - 70., q.cy(), 114., 31.);
                    let remove = added && self.hot(q);
                    let (label, c) = if remove {
                        ("Entfernen", rgb(0xff796f))
                    } else if added {
                        ("Im Widget", self.accent)
                    } else {
                        ("Hinzufügen", self.fg)
                    };
                    g.fill(b, 15.5, c.a(if added { 0.16 } else { 0.105 }));
                    g.icon(
                        if remove {
                            ''
                        } else if added {
                            ''
                        } else {
                            ''
                        },
                        b.x + 18.,
                        b.cy(),
                        12.,
                        c,
                    );
                    g.text(label, R::new(b.x + 27., b.y, 80., b.h), 13., 600, c, M);
                } else if item.kind == Kind::App {
                    let in_widget = self.m.prefs.favorite(&item).is_some();
                    let b = R::mid(q.right() - 70., q.cy(), 32., 32.);
                    self.hit(b, Favorite(item.clone()));
                    if in_widget || self.hot(b) {
                        g.fill(
                            b,
                            16.,
                            if in_widget {
                                self.accent.a(0.20)
                            } else {
                                self.wash
                            },
                        );
                    }
                    g.icon(
                        '',
                        b.cx(),
                        b.cy(),
                        18.,
                        if in_widget { self.accent } else { self.sub },
                    );
                    let pinned = self.m.prefs.pins.iter().any(|p| p.path == item.path);
                    let p = R::mid(q.right() - 31., q.cy(), 32., 32.);
                    self.hit(p, Pin(i));
                    if pinned || self.hot(p) {
                        g.fill(p, 16., if pinned { BLUE } else { self.wash })
                    }
                    g.icon('', p.cx(), p.cy(), 14., if pinned { W } else { self.sub });
                } else {
                    g.icon(
                        if item.kind == Kind::Folder {
                            ''
                        } else {
                            ''
                        },
                        q.right() - 30.,
                        q.cy(),
                        14.,
                        self.sub,
                    )
                }
                (item.name.clone(), item.detail.clone(), path, glyph)
            };
            self.app_icon(&path, ic, glyph, self.accent);
            let line = R::new(
                q.x + 53.,
                q.y + 3.,
                q.w - if windows {
                    296.
                } else if library {
                    190.
                } else {
                    150.
                },
                22.,
            );
            g.text(&name, line, 14.5, 600, self.fg, L);
            g.text(
                &sub,
                R {
                    y: line.y + 20.,
                    h: 18.,
                    ..line
                },
                12.,
                450,
                self.sub,
                L,
            );
            if windows {
                let win = self.m.windows[i].1.clone();
                self.window_actions(&win, q.right() - 211., q.cy(), 46.);
            }
        }
        let end = (self.m.scroll + ROWS).min(count);
        let hint = if count > 0 {
            format!("{}–{} von {}", self.m.scroll + 1, end, count)
        } else {
            String::new()
        };
        g.text(
            &hint,
            R::new(r.x + 26., r.bottom() - 38., 183., 27.),
            12.,
            500,
            self.sub,
            L,
        );
        if count > ROWS {
            let pos = (self.m.scroll as f32 / (count - ROWS) as f32) * 247.;
            g.fill(
                R::new(r.right() - 10., r.y + 106. + pos, 3., 43.),
                1.5,
                self.fg.a(0.34),
            );
            for (i, d) in [-6, 6].into_iter().enumerate() {
                self.control(
                    R::new(r.right() - 85. + i as f32 * 35., r.bottom() - 39., 26., 26.),
                    if i == 0 { '' } else { '' },
                    Scroll(d),
                )
            }
        }
        if library {
            self.pill(
                R::mid(r.right() - 151., r.bottom() - 25., 87., 31.),
                "Fertig",
                Home,
                true,
            );
        }
        let hint = if library {
            "↵   Auswahl ändern"
        } else if self.m.page == P::Search
            && self
                .m
                .results
                .get(self.m.selected)
                .is_some_and(|it| it.kind == Kind::App)
        {
            "Strg + G   Widget        ↵   Öffnen"
        } else {
            "↑ ↓   Auswählen        ↵   Öffnen"
        };
        g.text(
            hint,
            R::mid(r.cx(), r.bottom() - 24., 220., 26.),
            12.,
            500,
            self.sub,
            M,
        );
    }
    fn center(&mut self, r: R) {
        let g = self.g;
        let x = r.x + 21.;
        let y = r.y + 67.;
        self.switches(r);
        let media = R::new(x, y + 133., r.w - 42., 82.);
        g.fill(media, 24., NIGHT.a(0.85));
        if !self.m.solid() {
            let color = self
                .m
                .sys
                .media
                .as_ref()
                .and_then(|v| v.color)
                .unwrap_or(rgb(0x7364e4));
            g.push(media, 24., 1.);
            g.glow(media.x + 42., media.cy(), 188., 98., color.a(0.38));
            g.pop();
        }
        self.hit(media, Show(P::Player));
        self.art(R::mid(x + 42., media.cy(), 54., 54.));
        let item = self.m.sys.media.as_ref();
        let line = R::new(
            x + 83.,
            media.y + 18.,
            if item.is_some() { 178. } else { 278. },
            23.,
        );
        g.text(
            item.map(|s| s.title.as_str()).unwrap_or("Musik"),
            line,
            15.,
            650,
            W,
            L,
        );
        g.text(
            item.map(|s| s.artist.as_str())
                .unwrap_or("Keine Wiedergabe"),
            R {
                y: line.y + 23.,
                ..line
            },
            13.,
            450,
            W.a(0.8),
            L,
        );
        if item.is_some() {
            self.playbuttons(media.right() - 76., media.cy(), 128., W)
        } else {
            g.icon('', media.right() - 25., media.cy(), 14., W)
        }
        self.volume(R::new(x, y + 226., r.w - 42., 50.));
        let device = if self.m.sys.device.is_empty() {
            "Audio"
        } else {
            &self.m.sys.device
        };
        let row = R::new(x + 12., y + 277., r.w - 66., 30.);
        g.text(
            &format!("Mixer  ·  {device}  ›"),
            row,
            12.,
            550,
            self.sub,
            M,
        );
        self.hit(row, Show(P::Mixer));
        let cols = [
            ("Screenshot", Capture),
            ("Fokus", Show(P::Focus)),
            ("System", Show(P::Stats)),
            ("Luma", Show(P::Settings)),
        ];
        for (i, (s, a)) in cols.into_iter().enumerate() {
            self.pill(
                R::new(x + 111. * i as f32, r.bottom() - 61., 105., 39.),
                s,
                a,
                false,
            )
        }
    }
    pub(super) fn volume(&mut self, r: R) {
        let g = self.g;
        g.fill(r, r.h / 2., self.wash);
        self.control(
            R::mid(r.x + 25., r.cy(), 36., 36.),
            if self.m.sys.muted { '' } else { '' },
            Media(3),
        );
        let bar = R::new(r.x + 58., r.y, r.w - 122., r.h);
        let x = bar.x + bar.w * self.m.sys.vol;
        g.line(bar.x, r.cy(), bar.right(), r.cy(), self.fg.a(0.14), 7.);
        g.line(
            bar.x,
            r.cy(),
            x,
            r.cy(),
            if self.m.sys.muted { self.sub } else { BLUE },
            7.,
        );
        g.circle(x, r.cy() + 1., 10., INK.a(0.21));
        g.circle(x, r.cy(), 9., W);
        g.text(
            &format!("{:.0} %", self.m.sys.vol * 100.),
            R::new(bar.right() + 9., r.y, 53., r.h),
            12.,
            600,
            self.fg,
            M,
        );
        self.hit(bar.grow(6.), Volume(bar))
    }
    fn player(&mut self, r: R) {
        let g = self.g;
        let cx = r.cx();
        let media = self.m.sys.media.as_ref();
        if self.m.art.is_some() {
            self.art(R::mid(cx, r.y + 125., 117., 117.))
        } else {
            self.record(cx, r.y + 125., 57.)
        }
        let line = R::new(r.x + 22., r.y + 195., r.w - 44., 26.);
        g.text(
            media
                .map(|s| s.title.as_str())
                .unwrap_or("Keine Wiedergabe"),
            line,
            18.,
            650,
            self.fg,
            M,
        );
        g.text(
            media
                .map(|s| s.artist.as_str())
                .unwrap_or("Spiele Musik in einer Windows-App ab."),
            R {
                y: line.y + 24.,
                ..line
            },
            13.,
            500,
            self.sub,
            M,
        );
        if let Some(m) = media {
            if m.dur > 0. {
                let sec = m.pos
                    + if m.playing {
                        m.at.elapsed().as_secs_f64()
                    } else {
                        0.
                    };
                let p = (sec / m.dur).clamp(0., 1.) as f32;
                g.line(
                    r.x + 42.,
                    r.y + 267.,
                    r.right() - 42.,
                    r.y + 267.,
                    self.fg.a(0.2),
                    4.,
                );
                g.line(
                    r.x + 42.,
                    r.y + 267.,
                    r.x + 42. + p * (r.w - 84.),
                    r.y + 267.,
                    self.accent,
                    4.,
                );
            }
            self.playbuttons(cx, r.y + 304., 191., self.fg)
        } else {
            self.pill(
                R::mid(cx, r.y + 291., 190., 39.),
                "Musikordner öffnen",
                Open("shell:My Music".into()),
                true,
            )
        }
        self.volume(R::new(r.x + 22., r.bottom() - 69., r.w - 44., 47.));
    }
    fn focus(&mut self, r: R) {
        let g = self.g;
        let cx = r.cx();
        let cy = r.y + 160.;
        let t = &self.m.timer;
        let active = t.left > 0;
        let p = if active {
            t.left as f32 / t.duration.max(1) as f32
        } else {
            1.
        };
        let s = if active {
            t.label()
        } else {
            format!("{:02}:00", self.m.focus_minutes)
        };
        let running = t.until.is_some();
        g.arc(cx, cy, 85., 1., self.fg.a(0.09), 8.);
        g.arc(cx, cy, 85., p, self.accent, 8.);
        g.icon('', cx, cy - 33., 21., self.accent);
        g.text(&s, R::mid(cx, cy + 9., 160., 57.), 40., 600, self.fg, M);
        g.text(
            if running {
                "Noch"
            } else if active {
                "Pausiert"
            } else {
                "Minuten"
            },
            R::mid(cx, cy + 44., 120., 20.),
            12.,
            550,
            self.sub,
            M,
        );
        if active {
            self.pill(
                R::mid(cx - 77., r.y + 295., 145., 41.),
                if running { "Pause" } else { "Fortsetzen" },
                Pause,
                true,
            );
            self.pill(
                R::mid(cx + 77., r.y + 295., 145., 41.),
                "Zurücksetzen",
                Timer(0),
                false,
            )
        } else {
            self.pill(
                R::mid(cx, r.y + 272., 208., 35.),
                &format!("{} Min. starten", self.m.focus_minutes),
                Timer(self.m.focus_minutes * 60),
                true,
            );
            for (i, n) in [5, 25, 50].into_iter().enumerate() {
                self.pill(
                    R::mid(cx + (i as f32 - 1.) * 114., r.y + 318., 106., 33.),
                    &format!("{n} Min."),
                    Timer(n * 60),
                    false,
                )
            }
        }
        self.pill(
            R::mid(cx, r.y + 365., 300., 37.),
            "Nicht stören · Kontrollzentrum",
            Show(P::Center),
            false,
        )
    }
    fn calendar(&mut self, r: R) {
        let g = self.g;
        let dt = self.m.now.shift(self.m.month);
        let head = format!("{} {}", MONTHS[dt.m as usize - 1], dt.y);
        g.text(
            &head,
            R::new(r.x + 25., r.y + 63., 230., 34.),
            19.,
            600,
            self.fg,
            L,
        );
        self.control(R::mid(r.right() - 74., r.y + 80., 31., 31.), '', Month(-1));
        self.control(R::mid(r.right() - 35., r.y + 80., 31., 31.), '', Month(1));
        let dx = (r.w - 40.) / 7.;
        for (j, day) in DAYS.iter().enumerate() {
            g.text(
                &day[..2],
                R::mid(r.x + 20. + dx * (0.5 + j as f32), r.y + 121., dx, 29.),
                12.,
                600,
                self.sub,
                M,
            )
        }
        for d in 1..=dt.days() {
            let index = d - 1 + dt.weekday();
            let q = R::mid(
                r.x + 20. + dx * ((index % 7) as f32 + 0.5),
                r.y + 155. + (index / 7) as f32 * 33.,
                31.,
                31.,
            );
            let today = self.m.month == 0 && d == self.m.now.d;
            if today {
                g.fill(q, 16., BLUE)
            }
            g.text(
                &d.to_string(),
                q,
                15.,
                550,
                if today { W } else { self.fg },
                M,
            )
        }
        self.pill(
            R::mid(r.cx() - 83., r.bottom() - 34., 120., 34.),
            "Heute",
            Month(0),
            false,
        );
        self.pill(
            R::mid(r.cx() + 65., r.bottom() - 34., 162., 34.),
            "Datum und Uhrzeit",
            Open("ms-settings:dateandtime".into()),
            false,
        )
    }
    fn stats(&mut self, r: R) {
        let g = self.g;
        let sys = &self.m.sys;
        for (i, (label, data, value)) in [
            ("Prozessor", &self.m.cpu, sys.cpu),
            ("Arbeitsspeicher", &self.m.ram, sys.ram),
        ]
        .into_iter()
        .enumerate()
        {
            let q = R::new(r.x + 20., r.y + 66. + i as f32 * 107., r.w - 40., 98.);
            g.fill(q, 22., self.wash);
            g.text(
                label,
                R::new(q.x + 17., q.y + 8., 205., 25.),
                14.,
                600,
                self.fg,
                L,
            );
            g.text(
                &format!("{:.0} %", value * 100.),
                R::new(q.right() - 97., q.y + 6., 80., 25.),
                17.,
                650,
                self.fg,
                Al::R,
            );
            let pts: Vec<_> = (0..36)
                .map(|j| {
                    let v = data
                        .get(j + data.len().saturating_sub(36))
                        .unwrap_or_else(|| data.last().unwrap_or(&value));
                    (
                        q.x + 18. + j as f32 * (q.w - 36.) / 35.,
                        q.bottom() - 14. - v * 46.,
                    )
                })
                .collect();
            g.wave(
                &pts,
                q.bottom() - 12.,
                self.accent.a(0.26),
                self.accent.a(0.01),
                Some((self.accent, 2.1)),
            )
        }
        let text = format!(
            "↓  {:.1} Mbit/s          ↑  {:.1} Mbit/s",
            sys.down / 125000.,
            sys.up / 125000.
        )
        .replace('.', ",");
        g.text(
            &text,
            R::mid(r.cx(), r.bottom() - 95., r.w - 36., 35.),
            15.,
            600,
            self.fg,
            M,
        );
        self.pill(
            R::mid(r.cx(), r.bottom() - 44., 190., 39.),
            "Task-Manager öffnen",
            Open("taskmgr.exe".into()),
            true,
        )
    }
}
