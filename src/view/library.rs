use super::*;
use crate::library::{game, PAGE_SIZE};

impl View<'_> {
    pub(super) fn library_tile(&mut self, r: R) {
        let g = self.g;
        let s = r.w / 375.;
        let normal = self.m.page == P::None && self.m.moving.is_none();
        let count = self.m.prefs.favorites.len();
        let start = self.m.card_page * PAGE_SIZE;
        let end = (start + PAGE_SIZE).min(count);
        let empty = count == 0;
        let page = self.m.card_page;
        let color = if self.dark {
            rgb(0xb9c9ff)
        } else {
            rgb(0x364fae)
        };
        let title_y = r.y + 30. * s;
        self.hit(r, Show(P::Library));
        if !self.m.solid() {
            g.push(r.grow(-1.5), 24. * s, 1.);
            g.glow(
                r.x + r.w * 0.19,
                r.y,
                203. * s,
                163. * s,
                rgb(0x7667ff).a(if self.dark { 0.25 } else { 0.12 }),
            );
            g.glow(
                r.right() - 13. * s,
                r.bottom(),
                155. * s,
                163. * s,
                rgb(0x2adccc).a(0.13),
            );
            g.pop();
        }
        g.icon('\u{e7fc}', r.x + 31. * s, title_y, 23. * s, color);
        g.text(
            "Spiele & Apps",
            R::new(r.x + 52. * s, r.y + 10. * s, 167. * s, 40. * s),
            18. * s,
            660,
            self.fg,
            L,
        );
        let add = R::mid(r.right() - 32. * s, title_y, 34. * s, 34. * s);
        let v = self.warmth(add);
        let d = if self.m.still() { 0. } else { v * 1.35 };
        g.fill_v(
            add.grow(d),
            17. * s + d,
            color.a(0.28 + 0.18 * v),
            color.a(0.10 + 0.14 * v),
        );
        g.stroke_v(
            add.grow(d),
            17. * s + d,
            self.fg.a(0.43),
            self.fg.a(0.06),
            0.8,
        );
        g.icon('\u{e710}', add.cx(), add.cy(), 16. * s, self.fg);
        self.hit(add, Show(P::Library));

        if count > PAGE_SIZE {
            let last = (count - 1) / PAGE_SIZE;
            let x = r.right() - 112. * s;
            g.text(
                &format!("{} / {}", page + 1, last + 1),
                R::mid(x, title_y, 46. * s, 30. * s),
                13. * s,
                580,
                self.sub,
                M,
            );
            for (dx, icon, delta, enabled) in
                [(-36., '', -1, page > 0), (36., '', 1, page < last)]
            {
                let b = R::mid(x + dx * s, title_y, 30. * s, 30. * s);
                if enabled {
                    self.hit(b, CardPage(delta));
                    if self.hot(b) {
                        g.fill(b, b.h / 2., self.wash);
                    }
                } else {
                    self.hit(b, CardPage(0));
                }
                g.icon(
                    icon,
                    b.cx(),
                    b.cy(),
                    12. * s,
                    if enabled { self.fg } else { self.fg.a(0.27) },
                );
            }
        }
        let items: Vec<_> = if empty {
            self.m
                .items
                .iter()
                .take_while(|it| game(it))
                .take(4)
                .cloned()
                .collect()
        } else {
            self.m.prefs.favorites[start..end].to_vec()
        };
        if items.is_empty() {
            let q = R::mid(r.cx(), r.y + 126. * s, 230. * s, 92. * s);
            if !self.m.solid() {
                g.glow(q.cx(), q.cy(), 114. * s, 63. * s, color.a(0.23))
            }
            g.icon('\u{e7fc}', q.cx(), q.cy() - 10. * s, 82. * s, color);
            let b = R::mid(r.cx(), r.bottom() - 47. * s, 209. * s, 39. * s);
            let v = self.warmth(b);
            g.fill_v(
                b,
                20. * s,
                self.fg.a(0.22 + v * 0.10),
                self.fg.a(0.11 + v * 0.10),
            );
            g.stroke_v(b, 20. * s, self.fg.a(0.36), self.fg.a(0.04), 0.8);
            g.text("Spiel oder App hinzufügen", b, 14. * s, 600, self.fg, M);
            self.hit(b, Show(P::Library));
            return;
        }
        let two = items.len() > 4;
        let n = items.len().min(4);
        let cell_w = (r.w - 24. * s) / n as f32;
        let height = if two { 87. } else { 116. } * s;
        let top = r.y + if two { 54. } else { 70. } * s;
        let mut pointed = None;
        for (i, it) in items.iter().enumerate() {
            let q = R::new(
                r.x + 12. * s + cell_w * (i % 4) as f32,
                top + height * (i / 4) as f32,
                cell_w,
                height,
            );
            let level = self.warmth(q);
            let lift = if self.m.still() { 0. } else { level };
            if self.hot(q) && normal {
                pointed = Some(it)
            }
            self.hit(
                q,
                if empty {
                    Favorite(it.clone())
                } else {
                    Quick(it.clone())
                },
            );
            let tint = match (i + start) % 4 {
                0 => rgb(0x78baff),
                1 => rgb(0xbd91ff),
                2 => rgb(0x79f0ce),
                _ => rgb(0xffaf7b),
            };
            let size = if two {
                47.
            } else if n <= 2 {
                74.
            } else {
                60.
            };
            let cy = q.cy() - (12. + 2.5 * lift) * s;
            let d = (size + lift * 5.) * s;
            let icon = R::mid(q.cx(), cy, d, d);
            if !self.m.solid() {
                g.glow(q.cx(), cy, 0.82 * d, 0.75 * d, tint.a(0.19 + level * 0.22));
            }
            if level > 0. {
                let b = q.grow(-2. * s);
                g.fill_v(b, 17. * s, self.fg.a(0.14 * level), self.fg.a(0.03 * level));
                g.stroke_v(
                    b,
                    17. * s,
                    self.fg.a(0.32 * level),
                    self.fg.a(0.07 * level),
                    0.8,
                );
            }
            self.app_icon(&it.path, icon, '\u{e7fc}', color);
            if empty {
                let (x, y) = (icon.right() - s, icon.bottom() - s);
                g.circle(x, y, 11. * s, rgb(0x22283b));
                g.circle(x, y, 9.5 * s, rgb(0xaff4dc));
                g.icon('\u{e710}', x, y, 11. * s, INK);
            }
            let label = R::new(q.x + 3. * s, q.bottom() - 29. * s, q.w - 6. * s, 23. * s);
            let font = if g.text_w(&it.name, 13. * s, 600) > label.w {
                11.6
            } else {
                13.
            };
            g.text(&it.name, label, (font * s).max(10.), 600, self.fg, M);
        }
        if !two {
            let line = R::mid(r.cx(), r.bottom() - 27. * s, r.w - 34. * s, 25. * s);
            if let Some(it) = pointed {
                let label = if empty {
                    format!("{} hinzufügen", it.name)
                } else {
                    format!("{} starten", it.name)
                };
                g.text(&label, line, 13. * s, 570, color, M);
            } else {
                g.text(
                    if empty {
                        "Vorschläge · Zum Hinzufügen anklicken"
                    } else {
                        "Rechtsklick entfernt ein Symbol"
                    },
                    line,
                    12.7 * s,
                    480,
                    self.sub,
                    M,
                );
            }
        }
    }
}
