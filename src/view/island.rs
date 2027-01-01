use super::*;
impl View<'_> {
    pub(super) fn top(&mut self, background: bool) {
        let g = self.g;
        let y = 16.;
        let small = g.w < 1010.;
        let left = R::new(9., 1., 88., 31.);
        self.hit(left, Show(P::Settings));
        if self.hot(left) {
            g.fill(left, 8., W.a(0.18))
        }
        for j in 0..3 {
            let x = left.x + 8. + 5. * j as f32;
            g.line(x, y + 5., x + 4.4, y - 5., W, 3.8);
        }
        g.text("Luma", R::new(left.x + 33., 1., 53., 30.), 14., 690, W, L);
        let mode = if self.m.dashboard { Dial } else { Home };
        for (i, (s, a, w)) in [
            (if self.m.dashboard { "Uhr" } else { "Widgets" }, mode, 65.),
            ("Fenster", Show(P::Windows), 75.),
            ("Anordnen", Arrange, 87.),
        ]
        .into_iter()
        .enumerate()
        {
            if i == 2 && !self.m.dashboard {
                break;
            }
            if small && i == 1 {
                continue;
            }
            let x = if small && i == 2 {
                162.
            } else {
                [98., 163., 238.][i]
            };
            let q = R::new(x, 1., w, 30.);
            self.hit(q, a);
            if self.hot(q) {
                g.fill(q, 9., W.a(0.2))
            }
            g.text(s, q, 13.4, 540, W, M);
        }
        let d = self.m.now;
        let day = &DAYS[d.weekday() as usize][..2];
        let stamp = if small {
            d.time()
        } else {
            format!("{day}., {}. {}.   {}", d.d, d.m, d.time())
        };
        let w = g.text_w(&stamp, 13.3, 630) + 18.;
        let q = R::new(g.w - w - 8., 1., w, 30.);
        self.hit(q, Show(P::Calendar));
        g.text(&stamp, q, 13.3, 630, W, M);
        let wifi = match self.m.sys.net {
            Net::Wifi => '',
            Net::Lan => '',
            Net::Off => '',
        };
        for (i, (icon, act)) in [
            if background {
                ('', Home)
            } else {
                ('', Hide)
            },
            ('', Show(P::Search)),
            (if self.m.sys.muted { '' } else { '' }, Show(P::Center)),
            (wifi, Show(P::Wifi)),
            ('', Show(P::Settings)),
            (
                if self.m.tray_until.is_some() {
                    ''
                } else {
                    ''
                },
                Tray,
            ),
            ('', Capture),
        ]
        .into_iter()
        .enumerate()
        {
            if i == 6 && g.w < 1100. {
                break;
            }
            let q = R::mid(q.x - 17. - i as f32 * 32., y, 31., 29.);
            self.hit(q, act);
            if self.hot(q) {
                g.fill(q, 8., W.a(0.18))
            }
            g.icon(icon, q.cx(), y, if i == 5 { 11. } else { 14.5 }, W)
        }
    }

    pub(super) fn cover(&self, r: R) {
        if self.m.art.is_some() {
            self.art(r);
            return;
        }
        let g = self.g;
        let d = r.w;
        let k = d * 0.115;
        g.push(r, k, 1.);
        g.sleeve(r);
        g.pop();
        g.stroke_v(r, k, W.a(0.34), W.a(0.05), 0.7);
    }
    pub(super) fn media_track(&self, q: R, col: C) {
        let g = self.g;
        g.fill(q, 2., col.a(0.26));
        if let Some(m) = self.m.sys.media.as_ref().filter(|s| s.dur > 0.) {
            let at = m.pos
                + if m.playing {
                    m.at.elapsed().as_secs_f64()
                } else {
                    0.
                };
            g.fill(
                R {
                    w: q.w * (at / m.dur).clamp(0., 1.) as f32,
                    ..q
                },
                2.,
                col.a(0.93),
            )
        }
    }
    pub(super) fn island(&mut self, dt: f32) {
        let g = self.g;
        let cx = g.w / 2.;
        let active = self.m.live_island();
        let base = if self.m.home || active {
            (g.w * 0.18).clamp(183., 247.)
        } else {
            136.
        };
        let height = if self.m.home || active { 35. } else { 9. };
        let open = self.m.island;
        let zone = R::new(
            cx - (base + (372. - base) * open) / 2. - 5.,
            0.,
            base + (372. - base) * open + 10.,
            height + (151. - height) * open + 4.,
        );
        let aim = if self.hot(zone) && self.m.moving.is_none() && self.m.page == P::None {
            1.
        } else {
            0.
        };
        let still = self.m.still();
        if let Some((msg, _)) = &self.m.toast {
            self.m.motion.caption.clone_from(msg);
        }
        let notify = self.m.toast.is_some() && aim == 0.;
        self.out.animating |= self
            .m
            .motion
            .notice
            .to(if notify { 1. } else { 0. }, dt, 23., still);
        let notice = self.m.motion.notice.value.clamp(0., 1.);
        self.out.animating |=
            self.m
                .motion
                .notch
                .to(aim, dt, if aim > 0. { 25. } else { 30. }, still);
        let t = self.m.motion.notch.value.max(0.);
        self.m.island = t;
        if active && t > 0. && !still {
            self.m.motion.phase = (self.m.motion.phase + dt * 9.) % std::f32::consts::TAU;
            self.out.animating = true;
        }
        let caption = &self.m.motion.caption;
        let room = if self.m.home {
            (g.w - 520.).max(base)
        } else {
            g.w - 32.
        };
        let width = if notice > 0. {
            (g.text_w(caption, 13.2, 600) + 55.).clamp(base, room.min(472.).max(base))
        } else {
            base
        };
        let w = base + (372. - base) * t + (width - base) * notice * (1. - t);
        let h = height + (151. - height) * t + (44. - height) * notice * (1. - t);
        let q = R::new(cx - w / 2., -25., w, 25. + h);
        let rad = height * 0.45 * (1. - t) + t * 25.;
        let focus = self.m.timer.left > 0;
        self.hit(
            R::new(q.x, 0., q.w, h + 1.),
            Show(if focus { P::Focus } else { P::Player }),
        );
        if self.m.replace && !self.m.home && self.m.page == P::None && (t > 0. || notice > 0.) {
            self.out
                .regions
                .push((R::new(cx - 255., -25., 510., 198.), 28.));
        } else {
            self.out.regions.push((q.grow(12.), rad + 12.));
        }
        g.shadow(q, rad, 0.70);
        g.fill(q, rad, rgb(0x020304));
        let opacity = smooth(notice) * (1. - smooth(t));
        if opacity > 0. {
            let caption = &self.m.motion.caption;
            let length = (g.text_w(caption, 13.2, 600) + 4.).min(w - 46.);
            let x = cx - length * 0.5 + 8.;
            let y = h * 0.5 - 3. * (1. - opacity);
            g.push(q, rad, opacity);
            g.glow(x - 13., y, 12., 12., MINT.a(0.34));
            g.circle(x - 13., y, 3.8, MINT);
            g.text(caption, R::new(x, y - 11., length, 22.), 13.2, 600, W, L);
            g.pop();
        }
        let vis = smooth((h - 20.) / 15.) * (1. - opacity);
        if vis == 0. {
            return;
        }
        g.push(q, rad, vis);
        if t > 0. && !self.m.solid() {
            g.glow(
                q.x + 22.,
                27.,
                148.,
                125.,
                if focus {
                    MINT.a(0.13 * t)
                } else {
                    rgb(0xff754f).a(0.16 * t)
                },
            );
            g.glow(q.right(), h, 134., 85., rgb(0x293d54).a(0.22 * t));
            g.stroke_v(q.grow(-0.65), rad, W.a(0.06 * t), W.a(0.26 * t), 1.);
        }
        let b = R::mid(
            q.x + 18. + 26. * t,
            17. + 24. * t,
            21. + 34. * t,
            21. + 34. * t,
        );
        let color = if focus { MINT } else { rgb(0xff615b) };
        if focus {
            g.arc(
                b.cx(),
                b.cy(),
                b.h * 0.4,
                self.m.timer.left as f32 / self.m.timer.duration.max(1) as f32,
                color,
                2.4,
            );
            g.icon('', b.cx(), b.cy(), b.w * 0.39, color)
        } else {
            self.cover(b)
        }
        let name = if focus {
            format!("Fokus   {}", self.m.timer.label())
        } else {
            self.m
                .sys
                .media
                .as_ref()
                .map(|m| m.title.clone())
                .unwrap_or("Musik".into())
        };
        let y = b.cy();
        if t > 0.12 || focus {
            let line = R::new(
                b.right() + 11.,
                y - 12. - 9. * t,
                q.right() - b.right() - 80.,
                24.,
            );
            g.text(
                &name,
                line,
                14.4,
                650,
                W.a(if focus { 1. } else { smooth((t - 0.12) / 0.49) }),
                L,
            );
            if t > 0.32 {
                let desc = if focus {
                    "Fokuszeit"
                } else {
                    self.m
                        .sys
                        .media
                        .as_ref()
                        .map(|m| m.artist.as_str())
                        .unwrap_or("Keine Wiedergabe")
                };
                g.text(
                    desc,
                    R {
                        y: line.y + 20.,
                        ..line
                    },
                    12.5,
                    500,
                    W.a(0.67 * smooth((t - 0.32) / 0.44)),
                    L,
                );
            }
        }
        for (i, v) in [10., 4., 14., 8., 18.].into_iter().enumerate() {
            let phase = self.m.motion.phase + i as f32;
            let h = if active && !still {
                v * (1. + smooth(t) * (-0.22 + 0.36 * phase.sin()))
            } else {
                v
            };
            g.fill(
                R::mid(q.right() - 14. - t * 9. - i as f32 * 4.8, y, 2.8, h),
                1.4,
                color,
            )
        }
        g.pop();
        let show = smooth((t - 0.76) / 0.23);
        if show <= 0. {
            return;
        }
        let first = self.out.hits.len();
        if show < 1. {
            g.push(q, rad, show);
        }
        let track = R::new(q.x + 18., h - 69., w - 36., 4.);
        if focus {
            g.fill(track, 2., W.a(0.2));
            g.fill(
                R {
                    w: track.w * self.m.timer.left as f32 / self.m.timer.duration.max(1) as f32,
                    ..track
                },
                2.,
                MINT,
            );
            self.pill(
                R::mid(cx, h - 34., 152., 31.),
                if self.m.timer.until.is_some() {
                    "Pause"
                } else {
                    "Fortsetzen"
                },
                Pause,
                true,
            )
        } else {
            self.media_track(track, W);
            if self.m.sys.media.is_some() {
                self.playbuttons(cx, h - 34., 201., W)
            } else {
                let q = R::mid(cx, h - 34., 156., 33.);
                g.fill(q, 16., W.a(0.14));
                g.text("Musik öffnen", q, 13., 600, W, M);
                self.hit(q, Open("shell:My Music".into()))
            }
        }
        for (x, c, a) in [
            (q.x + 34., '', Show(P::Center)),
            (q.right() - 34., '', Show(P::Focus)),
        ] {
            let b = R::mid(x, h - 34., 34., 34.);
            self.hit(b, a);
            g.icon(c, x, b.cy(), 16., W)
        }
        if show < 1. {
            g.pop();
        }
        if show < 0.6 {
            self.out.hits.truncate(first);
        }
    }
}
