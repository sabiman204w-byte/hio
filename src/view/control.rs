use super::*;
use crate::controls::{Action, Connection, Switch as Radio};

impl View<'_> {
    pub(super) fn switches(&mut self, r: R) {
        let g = self.g;
        let s = &self.m.controls;
        let status = if s.busy {
            "Wird aktualisiert …"
        } else {
            s.message
        };
        g.text(
            status,
            R::new(r.x + 211., r.y + 17., r.w - 271., 32.),
            11.,
            540,
            self.sub,
            M,
        );
        for (i, (title, glyph, color, key, detail)) in [
            ("WLAN", '', rgb(0x1678f5), Some(Radio::Wifi), P::Wifi),
            (
                "Bluetooth",
                '',
                rgb(0x3663ec),
                Some(Radio::Bluetooth),
                P::Bluetooth,
            ),
            (
                "Nicht stören",
                '',
                rgb(0x8255df),
                Some(Radio::Quiet),
                P::Focus,
            ),
            ("Nachtmodus", '', rgb(0xdd7421), None, P::Settings),
        ]
        .into_iter()
        .enumerate()
        {
            let q = R::new(
                r.x + 21. + (i % 2) as f32 * 223.,
                r.y + 61. + (i / 2) as f32 * 68.,
                215.,
                60.,
            );
            let s = &self.m.controls;
            let on = key.map_or(Some(self.m.prefs.switches[0]), |k| s.enabled(k));
            let hint = match (key, on) {
                (_, None) if s.busy => "Laden …",
                (_, None) => "System öffnen",
                (Some(Radio::Wifi), Some(true)) if s.connected == Some(true) => "Verbunden",
                (Some(Radio::Wifi), Some(true)) => "Netze",
                (Some(Radio::Bluetooth), Some(true)) => "Geräte",
                (Some(Radio::Quiet), Some(true)) => "Manuell an",
                (Some(Radio::Quiet), Some(false)) => "Manuell aus",
                (None, Some(true)) => "Dunkel",
                (None, Some(false)) => "Hell",
                (_, Some(false)) => "Aus",
            };
            let still = self.m.still();
            let level = &mut self.m.motion.radio[i];
            self.out.animating |=
                level.to(if on == Some(true) { 1. } else { 0. }, self.dt, 30., still);
            let t = level.value.clamp(0., 1.);
            let hover = self.warmth(q);
            let wash = self
                .wash
                .mix(color.a(if self.dark { 0.25 } else { 0.13 }), t);
            g.fill_v(q, 22., wash.mix(W.a(0.26), hover * 0.36), wash);
            g.stroke_v(q, 22., W.a(0.33 + hover * 0.35), W.a(0.09), 0.9);
            let badge = R::mid(q.x + 27., q.cy(), 37., 37.);
            if t > 0.01 && !self.m.solid() {
                g.glow(badge.cx(), badge.cy(), 44., 29., color.a(t * 0.32))
            }
            let tint = self.fg.a(0.10).mix(color, t);
            g.fill_v(badge, 19., tint.mix(W.a(0.68), 0.21), tint);
            g.stroke_v(badge, 19., W.a(0.42), W.a(0.10), 0.8);
            g.icon(glyph, badge.cx(), badge.cy(), 17., self.fg.mix(W, t));
            g.text(
                title,
                R::new(q.x + 54., q.y + 9., 98., 23.),
                14.,
                650,
                self.fg,
                L,
            );
            g.text(
                hint,
                R::new(q.x + 54., q.y + 30., 90., 19.),
                11.5,
                500,
                self.sub,
                L,
            );
            g.icon('', q.x + 143., q.cy(), 10., self.sub);
            let action = if on.is_none() && key == Some(Radio::Quiet) {
                Open("ms-settings:notifications".into())
            } else {
                Show(detail)
            };
            self.hit(q, action);
            let rail = R::mid(q.right() - 32., q.cy(), 40., 23.);
            if on.is_none() && self.m.controls.busy {
                g.circle(rail.cx(), rail.cy(), 3., self.sub);
                self.hit(rail.grow(9.), Hover);
            } else if let Some(on) = on {
                let track = self.fg.a(0.20).mix(color, t);
                g.fill_v(rail, 12., track, track.mix(INK.a(0.38), 0.13));
                g.stroke_v(rail, 12., W.a(0.12), W.a(0.29), 0.9);
                let x = rail.x + 11.5 + t * 17.;
                let thumb = R::mid(x, rail.cy(), 18. + 4. * (t * (1. - t) * 4.), 18.);
                g.fill(thumb.grow(0.8), 10., INK.a(0.18));
                g.fill_v(thumb, 9., W, rgb(0xe4f0ff));
                self.hit(
                    rail.grow(9.),
                    key.map_or(Toggle(0), |k| Device(Action::Set(k, !on))),
                );
            } else {
                g.icon('', rail.cx(), rail.cy(), 14., self.sub);
                self.hit(
                    rail.grow(9.),
                    Open(
                        [
                            "ms-settings:network-wifi",
                            "ms-settings:bluetooth",
                            "ms-settings:notifications",
                            "ms-settings:display",
                        ][i]
                            .into(),
                    ),
                )
            }
        }
    }

    pub(super) fn devices(&mut self, r: R) {
        let g = self.g;
        let wifi = self.m.page == P::Wifi;
        let title = if wifi { "WLAN" } else { "Bluetooth" };
        let options = if wifi {
            "ms-settings:network-wifi"
        } else {
            "ms-settings:bluetooth"
        };
        self.control(R::mid(r.x + 36., r.y + 33., 33., 33.), '', Show(P::Center));
        g.text(
            title,
            R::new(r.x + 65., r.y + 13., 196., 39.),
            22.,
            680,
            self.fg,
            L,
        );
        let s = &self.m.controls;
        let loading = s.busy || s.source != self.m.page;
        let state = if wifi { s.wifi } else { s.bluetooth };
        let off = state == Some(false);
        let show = !loading && !off;
        let count = if show { s.rows.len() } else { 0 };
        let start = self.m.scroll.min(count.saturating_sub(ROWS));
        let message = if loading {
            "Wird aktualisiert …"
        } else if !s.message.is_empty() {
            s.message
        } else if off {
            "Funk ist ausgeschaltet"
        } else if wifi && s.limited {
            "Nur gespeicherte Profile · Standortzugriff fehlt"
        } else if wifi {
            "Netze in der Nähe"
        } else if s.nearby {
            "Zum Koppeln verfügbar"
        } else {
            "Meine Geräte"
        };
        g.text(
            message,
            R::new(r.x + 24., r.y + 55., 350., 28.),
            13.,
            590,
            self.sub,
            L,
        );
        if !loading {
            self.control(
                R::mid(r.right() - 76., r.y + 33., 33., 33.),
                '',
                Device(Action::Read),
            );
            if let Some(on) = state {
                self.pill(
                    R::mid(r.right() - 147., r.y + 33., 82., 33.),
                    if on { "Ein" } else { "Aus" },
                    Device(Action::Set(
                        if wifi { Radio::Wifi } else { Radio::Bluetooth },
                        !on,
                    )),
                    on,
                );
            }
        }
        if count > ROWS {
            g.text(
                &format!("{}–{} / {}", start + 1, start + ROWS, count),
                R::new(r.right() - 100., r.y + 54., 84., 28.),
                12.,
                550,
                self.sub,
                M,
            );
            for (i, d) in [-6, 6].into_iter().enumerate() {
                self.control(
                    R::mid(r.right() - 80. + i as f32 * 39., r.bottom() - 34., 32., 32.),
                    if i == 0 { '' } else { '' },
                    Scroll(d),
                )
            }
        }
        for i in start..(start + ROWS).min(count) {
            let q = R::new(
                r.x + 18.,
                r.y + 88. + (i - start) as f32 * 49.,
                r.w - 36.,
                45.,
            );
            let heat = self.warmth(q);
            let e = &self.m.controls.rows[i];
            let (label, action) = match &e.action {
                Connection::Manage => (
                    if wifi { "Einrichten" } else { "Verwalten" },
                    Open(options.into()),
                ),
                c => (
                    match c {
                        Connection::Network(..) => "Verbinden",
                        Connection::Pair(_) => "Koppeln",
                        _ => "Trennen",
                    },
                    Device(Action::Use(c.clone())),
                ),
            };
            let detail = if e.connected {
                "Verbunden"
            } else if wifi && matches!(e.action, Connection::Network(..)) {
                "Gespeichert"
            } else if wifi {
                "Neues Netz"
            } else if self.m.controls.nearby {
                "In der Nähe"
            } else {
                "Gekoppelt"
            };
            let detail = if let Some(strength) = e.signal {
                format!("{detail}  ·  {strength} %")
            } else {
                detail.into()
            };
            let accent = if e.connected { self.accent } else { self.sub };
            g.fill(
                q,
                16.,
                if e.connected { BLUE.a(0.19) } else { self.wash }.mix(W.a(0.26), heat * 0.5),
            );
            g.icon(if wifi { '' } else { '' }, q.x + 23., q.cy(), 17., accent);
            g.text(
                &e.name,
                R::new(q.x + 45., q.y + 3., q.w - 161., 21.),
                14.,
                620,
                self.fg,
                L,
            );
            g.text(
                &detail,
                R::new(q.x + 45., q.y + 23., q.w - 161., 18.),
                11.5,
                460,
                self.sub,
                L,
            );
            self.pill(
                R::mid(q.right() - 57., q.cy(), 101., 31.),
                label,
                action,
                false,
            );
        }
        if show && count == 0 {
            g.icon(
                if wifi { '' } else { '' },
                r.cx(),
                r.cy() - 18.,
                32.,
                self.sub,
            );
            g.text(
                if wifi {
                    "Keine Netze gefunden"
                } else {
                    "Keine Geräte gefunden"
                },
                R::mid(r.cx(), r.cy() + 23., 330., 28.),
                14.,
                560,
                self.sub,
                M,
            );
        }
        let y = r.bottom() - 34.;
        self.pill(
            R::mid(r.x + 83., y, 129., 34.),
            "Erweitert",
            Open(options.into()),
            false,
        );
        if !wifi && show {
            let near = self.m.controls.nearby;
            self.pill(
                R::mid(r.x + 246., y, 177., 34.),
                if near {
                    "Meine Geräte"
                } else {
                    "Gerät hinzufügen"
                },
                Device(if near { Action::Read } else { Action::Discover }),
                true,
            );
        } else if wifi && self.m.controls.limited {
            self.pill(
                R::mid(r.x + 246., y, 177., 34.),
                "Standortzugriff",
                Open("ms-settings:privacy-location".into()),
                false,
            )
        }
    }
}

impl View<'_> {
    pub(super) fn mixer(&mut self, r: R) {
        use crate::controls::mixer::Adjustment;
        let g = self.g;
        self.control(R::mid(r.x + 36., r.y + 33., 33., 33.), '', Show(P::Center));
        self.control(
            R::mid(r.right() - 76., r.y + 33., 33., 33.),
            '',
            Device(Action::Read),
        );
        g.text(
            "Lautstärkemixer",
            R::new(r.x + 65., r.y + 13., 270., 39.),
            22.,
            680,
            self.fg,
            L,
        );
        let x = r.x + 19.;
        let w = r.w - 38.;
        self.volume(R::new(x, r.y + 59., w, 45.));
        let s = &self.m.controls;
        let ready = s.source == P::Mixer;
        let count = if ready { s.channels.len() } else { 0 };
        let start = self.m.scroll.min(count.saturating_sub(ROWS));
        let info = if !ready {
            "Wird geladen …"
        } else if !s.message.is_empty() {
            s.message
        } else if count == 0 {
            "Keine Audiositzungen"
        } else {
            &self.m.sys.device
        };
        g.text(
            info,
            R::new(x + 6., r.y + 106., w - 93., 26.),
            12.,
            540,
            self.sub,
            L,
        );
        if count > ROWS {
            g.text(
                &format!("{}–{} / {}", start + 1, start + ROWS, count),
                R::new(r.right() - 100., r.y + 106., 84., 26.),
                12.,
                550,
                self.sub,
                M,
            );
            for (i, d) in [-6, 6].into_iter().enumerate() {
                self.control(
                    R::mid(r.right() - 80. + i as f32 * 39., r.bottom() - 30., 32., 32.),
                    if i == 0 { '' } else { '' },
                    Scroll(d),
                )
            }
        }
        for i in start..(start + ROWS).min(count) {
            let ch = self.m.controls.channels[i].clone();
            let q = R::new(x, r.y + 137. + 41. * (i - start) as f32, w, 38.);
            g.fill(q, 16., if ch.active { BLUE.a(0.18) } else { self.wash });
            self.control(
                R::mid(x + 21., q.cy(), 30., 30.),
                if ch.muted { '' } else { '' },
                Device(Action::Mix(ch.id.clone(), Adjustment::Mute(!ch.muted))),
            );
            g.text(
                &ch.name,
                R::new(x + 45., q.y, 158., q.h),
                13.,
                600,
                if ch.muted { self.sub } else { self.fg },
                L,
            );
            let line = R::mid(x + 259., q.cy(), 96., 5.);
            g.fill(line, 3., self.fg.a(0.16));
            g.fill(
                R {
                    w: line.w * ch.percent as f32 / 100.,
                    ..line
                },
                3.,
                if ch.muted { self.sub } else { self.accent },
            );
            for (d, glyph, offset) in [(-5, '', 108.), (5, '', 22.)] {
                self.control(
                    R::mid(q.right() - offset, q.cy(), 30., 30.),
                    glyph,
                    Device(Action::Mix(ch.id.clone(), Adjustment::Volume(d))),
                );
            }
            g.text(
                &format!("{} %", ch.percent),
                R::mid(q.right() - 65., q.cy(), 52., 29.),
                12.,
                570,
                self.fg,
                M,
            );
        }
        self.pill(
            R::mid(r.x + 105., r.bottom() - 31., 174., 34.),
            "Audioausgabe wählen",
            Open("ms-settings:sound".into()),
            false,
        );
    }
}
