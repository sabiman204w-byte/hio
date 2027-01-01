use super::*;
use crate::claude::{self, pct, Limit};

fn period(seconds: u64) -> String {
    let min = seconds.div_ceil(60);
    if min < 60 {
        format!("{min} Min.")
    } else if min < 1440 {
        format!("{} Std. {} Min.", min / 60, min % 60)
    } else {
        format!("{} T. {} Std.", min / 1440, (min / 60) % 24)
    }
}
fn age(t: u64) -> String {
    if t == 0 {
        return "Noch keine Messung".into();
    }
    let sec = claude::now().saturating_sub(t);
    if sec < 60 {
        "gerade eben".into()
    } else {
        format!("vor {}", period(sec))
    }
}
fn reset(limit: &Option<Limit>) -> String {
    match limit {
        Some(q) => format!("Reset in {}", period(q.reset.saturating_sub(claude::now()))),
        None => "Kein Wert gemeldet".into(),
    }
}
fn grouped(n: u64) -> String {
    if n < 1000 {
        return n.to_string();
    }
    format!("{}.{:03}", grouped(n / 1000), n % 1000)
}
impl View<'_> {
    fn status_color(&self, ok: Option<bool>) -> C {
        match (ok, self.dark) {
            (Some(true), true) => MINT,
            (Some(true), false) => rgb(0x008455),
            (Some(false), true) => rgb(0xff9889),
            (Some(false), false) => rgb(0xc03726),
            (None, _) => self.sub,
        }
    }
    pub(super) fn claude_panel(&mut self, r: R) {
        let g = self.g;
        let still = self.m.still() || self.dt > 0.3;
        let u = &self.m.usage;
        let v = &u.read;
        let net = &self.m.services;
        let x = r.x + 21.;
        let w = r.w - 42.;
        let row = |y: f32, h: f32| R::new(x, r.y + y, w, h);
        let status = |y: f32, label: &str, value: &str, ok| {
            let c = self.status_color(ok);
            g.circle(x + 16., r.y + y + 12., 7.5, c.a(0.13));
            g.circle(x + 16., r.y + y + 12., 3.7, c);
            g.circle(x + 15.2, r.y + y + 10.7, 1., W.a(0.53));
            g.text(
                label,
                R::new(x + 33., r.y + y, w - 228., 24.),
                13.,
                580,
                self.fg,
                L,
            );
            g.text(
                value,
                R::new(x + w - 199., r.y + y, 186., 24.),
                12.5,
                600,
                self.status_color(ok),
                Al::R,
            );
        };
        g.text(
            if self.m.checking || net.at == 0 {
                "Prüfe Verbindung …".to_owned()
            } else {
                format!("Geprüft {}", age(net.at))
            }
            .as_str(),
            R::new(x + 162., r.y + 17., w - 213., 33.),
            12.,
            520,
            self.sub,
            Al::R,
        );
        let panel = row(60., 92.);
        g.fill_v(panel, 22., self.wash, self.wash.a(0.47));
        g.push(panel, 22., 1.);
        g.glow(panel.x + 48., panel.y, 147., 84., self.accent.a(0.11));
        g.glow(
            panel.right(),
            panel.bottom(),
            155.,
            94.,
            self.status_color(net.ok).a(0.11),
        );
        g.pop();
        g.stroke_v(panel, 22., W.a(0.37), W.a(0.115), 0.94);
        g.glint(panel, 22., self.m.mouse.0, self.m.mouse.1, 0.5);
        status(
            68.,
            if net.host.is_empty() {
                "Claude-Server"
            } else {
                &net.host
            },
            if net.at == 0 {
                "Wird geprüft"
            } else {
                &net.gateway
            },
            net.ok,
        );
        for (y, key, value) in [
            (94., "Claude Code", net.code.as_str()),
            (120., "Claude API", net.api.as_str()),
        ] {
            let ok = match value {
                "Betriebsbereit" => Some(true),
                "Nicht abrufbar" | "Unbekannt" | "" => None,
                _ => Some(false),
            };
            status(
                y,
                key,
                if value.is_empty() {
                    "Wird geprüft"
                } else {
                    value
                },
                ok,
            );
        }
        g.text("Noch verfügbar", row(160., 24.), 15., 670, self.fg, L);
        let source = if v.at == 0 {
            "Warte auf Claude Code".to_owned()
        } else {
            format!(
                "{} · {}",
                if u.approx {
                    "Letzte Sitzung · Schätzung"
                } else {
                    "Claude Code"
                },
                age(v.at)
            )
        };
        g.text(
            &source,
            R::new(x + 130., r.y + 161., w - 130., 23.),
            12.,
            510,
            self.sub,
            Al::R,
        );
        let ctx = match (v.used, v.capacity) {
            (Some(used), Some(cap)) => format!(
                "{} / {} Token frei",
                grouped(cap.saturating_sub(used)),
                grouped(cap)
            ),
            (Some(used), None) => format!("{} Token belegt", grouped(used)),
            (None, Some(cap)) => format!("{} Token gesamt", grouped(cap)),
            _ => "Noch keine Sitzung".into(),
        };
        let budget = v.spend.is_some() && v.five.is_none();
        let first = if budget { &v.spend } else { &v.five };
        for (i, (label, value, info, color)) in [
            ("Kontext", v.context, ctx, self.accent),
            (
                if budget { "Budget" } else { "5 Stunden" },
                first.as_ref().map(|n| n.left),
                reset(first),
                if self.dark {
                    rgb(0xffb492)
                } else {
                    rgb(0xd76934)
                },
            ),
            (
                "7 Tage",
                v.week.as_ref().map(|n| n.left),
                reset(&v.week),
                if self.dark {
                    rgb(0xcbafff)
                } else {
                    rgb(0x814ade)
                },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = r.y + 188. + i as f32 * 47.;
            g.text(label, R::new(x, y, 92., 24.), 13.5, 620, self.fg, L);
            let approx = if i == 0 && u.approx && value.is_some() {
                "≈"
            } else {
                ""
            };
            g.text(
                &format!("{approx}{}", pct(value)),
                R::new(x + 96., y, 83., 24.),
                14.,
                700,
                if value.is_some() { color } else { self.sub },
                L,
            );
            g.text(
                &info,
                R::new(x + 161., y, w - 161., 24.),
                12.,
                500,
                self.sub,
                Al::R,
            );
            let track = R::new(x, y + 27., w, 7.);
            g.fill(track, 3.5, self.fg.a(0.105));
            g.stroke_v(track, 3.5, self.fg.a(0.05), self.fg.a(0.17), 0.7);
            let fill = &mut self.m.motion.quotas[i];
            self.out.animating |= fill.to(
                value.map_or(0., |n| n as f32 / 100.),
                self.dt,
                15. + i as f32 * 2.,
                still,
            );
            let width = w * fill.value.clamp(0., 1.);
            if value.is_some() && width > 0.5 {
                let b = R::new(x, track.y, width, track.h);
                g.fill_v(b, 3.5, color.mix(W, 0.28), color);
                g.stroke_v(b, 3.5, W.a(0.59), color.a(0.11), 0.64);
                if width > 8. {
                    g.glow(b.right() - 4., b.cy(), 16., 9., color.a(0.4));
                    g.circle(b.right() - 4., b.cy(), 2., W.a(0.75));
                }
            }
        }
        let info = if first.is_some() || v.week.is_some() {
            format!("Kontingente aus Claude Code · {}", age(u.limits_at))
        } else if u.linked {
            "Statuszeile aktiv · Kontingent erst nach einer unterstützten Antwort.".into()
        } else {
            "Keine Kontingente empfangen. Claude-Code-Statuszeile verbinden.".into()
        };
        g.text(&info, row(326., 23.), 12.3, 510, self.sub, L);
        g.text(
            "Der Servercheck prüft HTTPS ohne Anmeldung.",
            row(348., 22.),
            12.,
            470,
            self.sub,
            L,
        );
        for (i, (label, action)) in [
            (
                "Kontingent öffnen",
                Open("https://claude.ai/settings/usage".into()),
            ),
            ("Dienststatus", Open("https://status.claude.com/".into())),
            (
                if self.m.checking {
                    "Prüfe …"
                } else {
                    "Erneut prüfen"
                },
                Refresh,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let q = R::new(
                x + i as f32 * 152.,
                r.y + 382.,
                if i < 2 { 143. } else { w - 304. },
                39.,
            );
            self.hit(q, action);
            let hover = self.warmth(q);
            let b = q.grow(if still { 0. } else { 1.15 * hover });
            if i == 2 {
                g.fill_v(b, 20., rgb(0xd3fff6).mix(W, hover), MINT);
            } else {
                g.fill_v(
                    b,
                    20.,
                    self.wash.mix(W.a(0.34), hover * 0.68),
                    self.wash.a(0.6),
                );
            }
            g.stroke_v(b, 20., W.a(0.5), W.a(0.15), 0.9);
            g.glint(b, 20., self.m.mouse.0, self.m.mouse.1, 0.46);
            g.text(label, b, 13., 625, if i == 2 { NIGHT } else { self.fg }, M)
        }
    }
}
