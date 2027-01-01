use super::editor::*;
use crate::gfx::{
    Al::{L, M},
    Bmp, Gfx, C, R,
};
use windows::core::Result;

const W: C = C::WHITE;
const DARK: C = C(0.026, 0.048, 0.089, 1.);
const MINT: C = C(0.34, 0.97, 0.82, 1.);
const SKY: C = C(0.23, 0.67, 1., 1.);
fn ink(g: &Gfx, mark: &Mark, origin: Pt) {
    let p = |v: &Pt| (v.0 - origin.0, v.1 - origin.1);
    let Some(a) = mark.points.first().map(p) else {
        return;
    };
    let b = p(mark.points.last().unwrap());
    let c = mark.color;
    let r = between(a, b);
    let line = |start: Pt, end: Pt| g.line(start.0, start.1, end.0, end.1, c, 3.);
    match mark.tool {
        Tool::Box => g.stroke(r, 3., c, 3.),
        Tool::Pen => {
            g.circle(a.0, a.1, 1.5, c);
            for seg in mark.points.windows(2) {
                line(p(&seg[0]), p(&seg[1]))
            }
        }
        Tool::Arrow => {
            line(a, b);
            let d = (b.1 - a.1).atan2(b.0 - a.0);
            let len = 17f32.min(r.w.hypot(r.h) * 0.45);
            for angle in [d - 0.51, d + 0.51] {
                line(b, (b.0 - len * angle.cos(), b.1 - len * angle.sin()))
            }
        }
        Tool::Redact => {
            // Round outward and overdraw by one pixel to keep antialiasing outside the mask.
            let k = g.scale;
            let x = (r.x * k).floor() - 1.;
            let y = (r.y * k).floor() - 1.;
            let w = (r.right() * k).ceil() + 1. - x;
            let h = (r.bottom() * k).ceil() + 1. - y;
            g.fill(R::new(x / k, y / k, w / k, h / k), 0., C(0., 0., 0., 1.))
        }
        Tool::Move => {}
    }
}

pub fn export(g: &Gfx, src: &Bmp, e: &Editor, c: Crop) -> Result<Vec<u8>> {
    let origin = (c.x as f32 / g.scale, c.y as f32 / g.scale);
    g.raster(c.w, c.h, || {
        g.linear_image(
            src,
            R {
                x: -origin.0,
                y: -origin.1,
                ..e.screen
            },
            1.,
        );
        for mark in &e.marks {
            ink(g, mark, origin)
        }
    })
}

use crate::gfx::{smooth, Spring};

#[derive(Default)]
pub struct Chrome {
    pub dt: f32,
    pub still: bool,
    pub active: bool,
    frost: Option<Bmp>,
    mode: Spring,
    tool: Spring,
    focus: Spring,
    reveal: Spring,
    pop: Spring,
    notice: Spring,
    pointer: [Spring; 2],
    warmth: [Spring; 24],
    pressure: [Spring; 24],
    target: Option<Action>,
    age: f32,
    ready: bool,
}

fn flag(b: bool) -> f32 {
    if b {
        1.
    } else {
        0.
    }
}
fn prepare(g: &Gfx, src: &Bmp, e: &mut Editor, notice: bool) {
    let chosen = e.chosen.is_some();
    let moving = e.dragging();
    let hot = e.over().filter(|a| *a != Action::Nothing);
    let ui = &mut e.ui;
    if ui.frost.is_none() {
        // Two small render targets per snapshot, independent of the number of frames.
        let small = R::new(0., 0., (g.w / 8.).ceil(), (g.h / 8.).ceil());
        if let Ok(photo) = g.layer(small, None, || g.image(src, small, 1.)) {
            ui.frost = g
                .layer(small, None, || {
                    if g.defocus(&photo, 0.44).is_err() {
                        g.linear_image(&photo, small, 1.)
                    }
                })
                .ok()
                .or(Some(photo));
        }
    }
    let dt = ui.dt;
    let still = ui.still || dt <= 0.;
    let snap = still || !ui.ready;
    ui.active = ui.mode.to(e.mode as usize as f32, dt, 27., snap);
    ui.active |= ui.tool.to(e.tool as usize as f32, dt, 31., snap);
    ui.active |= ui.focus.to(flag(chosen && !moving), dt, 26., snap);
    ui.active |= ui.reveal.to(flag(!moving && !e.minimal), dt, 30., snap);
    ui.active |= ui.pop.to(flag(e.palette), dt, 30., snap);
    ui.active |= ui.notice.to(flag(notice), dt, 25., snap);
    ui.active |= ui.pointer[0].to(e.cursor.0, dt, 40., snap || moving);
    ui.active |= ui.pointer[1].to(e.cursor.1, dt, 40., snap || moving);
    if hot != ui.target {
        ui.age = 0.;
        ui.target = hot
    }
    if hot.is_some() {
        ui.age += dt;
        ui.active |= ui.age < 0.44 && dt > 0.;
    }
    ui.ready = true;
}

fn glass(g: &Gfx, src: &Bmp, e: &Editor, r: R) {
    let rad = r.h * 0.5;
    let cursor = (e.ui.pointer[0].value, e.ui.pointer[1].value);
    let light = (1. - (cursor.1 - r.cy()).abs() / 150.).clamp(0., 1.);
    g.shadow(r, rad, 1.);
    g.push(r, rad, 1.);
    let bg = R::new(-g.w * 0.009, -g.h * 0.009, g.w * 1.018, g.h * 1.018);
    g.linear_image(e.ui.frost.as_ref().unwrap_or(src), bg, 1.);
    g.fill_v(r, rad, C(0.105, 0.186, 0.25, 0.68), DARK.a(0.78));
    let shine = g.lens(src, e.screen, r, rad, 0.4 + 0.38 * light, true);
    g.fill_v(r, rad, W.a(0.085), SKY.a(0.025));
    g.glow(r.x + r.w * 0.23, r.y, r.w * 0.42, r.h * 0.75, SKY.a(0.14));
    g.glow(r.right() - 28., r.bottom(), 124., 54., MINT.a(0.09));
    if light > 0.01 {
        g.glow(cursor.0, cursor.1, 94., 70., W.a(light * 0.112))
    }
    if let Ok(shine) = shine {
        g.linear_image(&shine, r, 0.91)
    }
    g.pop();
    g.rim(r, rad);
    g.stroke_v(r, rad, W.a(0.4), W.a(0.15), 0.84);
    if light > 0.01 {
        g.glint(r, rad, cursor.0, cursor.1, light * 0.58)
    }
}

// The selected segment stretches along the direction of travel.
fn bead(g: &Gfx, r: R, travel: f32) {
    let q = R::mid(
        r.cx(),
        r.cy(),
        r.w + travel.abs().min(1.35) * 13.,
        r.h - travel.abs().min(1.35) * 3.2,
    );
    let k = q.h / 2.;
    g.glow(q.cx(), q.cy(), q.w * 0.72, q.h * 0.94, MINT.a(0.16));
    g.fill_v(q, k, C(0.68, 1., 0.96, 0.37), C(0.1, 0.83, 0.81, 0.16));
    g.stroke_v(q, k, W.a(0.68), MINT.a(0.45), 0.95);
    g.stroke_v(q.grow(-1.6), k - 1.6, W.a(0.16), W.a(0.07), 1.25);
    g.glint(q, k, q.cx() - q.w * 0.24, q.y, 0.21);
}
struct Bar<'a> {
    g: &'a Gfx,
    e: &'a mut Editor,
    tip: Option<(R, &'static str)>,
    slot: usize,
}
impl Bar<'_> {
    fn button(
        &mut self,
        r: R,
        a: Action,
        glyph: char,
        text: &str,
        tip: &'static str,
        selected: bool,
    ) {
        let g = self.g;
        let disabled = (a == Action::Undo && self.e.marks.is_empty())
            || (a == Action::Redo && self.e.redo.is_empty());
        let hot = r.has(self.e.cursor.0, self.e.cursor.1) && !disabled;
        let pressed = self.e.pressed() == Some(a);
        self.e
            .buttons
            .push((r, if disabled { Action::Nothing } else { a }));
        let idx = self.slot;
        self.slot += 1;
        let ui = &mut self.e.ui;
        let still = ui.still || ui.dt <= 0.;
        let hover = &mut ui.warmth[idx];
        ui.active |= hover.to(flag(hot), ui.dt, 31., still);
        let press = &mut ui.pressure[idx];
        ui.active |= press.to(flag(pressed && hot), ui.dt, 48., still);
        let h = hover.value.clamp(0., 1.);
        let p = press.value.clamp(0., 1.);
        let lift = h * 1.8 - 2.8 * p;
        let r = R::mid(
            r.cx(),
            r.cy() - lift,
            r.w + 2. * h - 4. * p,
            r.h + 2. * h - 4. * p,
        );
        let k = r.h * 0.5;
        let primary = a == Action::Copy;
        let fg = if disabled {
            W.a(0.38)
        } else if primary {
            DARK
        } else if selected {
            C(0.83, 1., 0.97, 1.)
        } else {
            W
        };
        if primary {
            g.fill_v(
                r,
                k,
                C(0.83, 1., 0.98, 1.).mix(W, h),
                C(0.37, 0.94, 0.81, 1.),
            );
            g.stroke_v(r, k, W.a(0.96), W.a(0.34), 1.);
            g.glint(r, k, r.cx() + h * 25., r.y, 0.35);
        } else if h > 0.01 {
            g.fill(r, k, W.a(h * 0.14));
            g.stroke_v(r, k, W.a(h * 0.40), W.a(h * 0.095), 0.9);
        }
        if hot && !tip.is_empty() && ui.age > 0.30 {
            self.tip = Some((r, tip))
        }
        let (x, y) = (if text.is_empty() { r.cx() } else { r.x + 21. }, r.cy());
        match a {
            Action::Palette | Action::Swatch(_) => {
                let swatch = if let Action::Swatch(i) = a {
                    i
                } else {
                    self.e.color
                };
                let radius = if a == Action::Palette { 10.5 } else { 9.25 } + 0.7 * h;
                g.circle(x, y, radius, COLORS[swatch]);
                g.glow(x - 2., y - 4., radius * 0.84, radius * 0.55, W.a(0.44));
                if selected || a == Action::Palette {
                    g.stroke(
                        R::mid(x, y, radius * 2. + 5., radius * 2. + 5.),
                        radius + 2.5,
                        W.a(0.92),
                        1.35,
                    );
                }
            }
            Action::Tool(Tool::Arrow) => {
                g.line(x - 6., y + 6., x + 6., y - 6., fg, 2.);
                g.line(x - 2., y - 6., x + 6., y - 6., fg, 2.);
                g.line(x + 6., y + 2., x + 6., y - 6., fg, 2.)
            }
            Action::Tool(Tool::Redact) => {
                g.fill(R::mid(x, y, 19., 12.5), 3., fg);
                for i in 0..3 {
                    g.line(
                        x - 5. + i as f32 * 4.,
                        y + 3.,
                        x - 3. + i as f32 * 4.,
                        y - 3.,
                        DARK.a(0.8),
                        1.3,
                    )
                }
            }
            Action::Mode(Mode::Area) => {
                for i in [-1., 1.] {
                    for j in [-1., 1.] {
                        g.line(x + 7. * i, y + 6. * j, x + 3.4 * i, y + 6. * j, fg, 1.65);
                        g.line(x + 7. * i, y + 6. * j, x + 7. * i, y + 2.6 * j, fg, 1.65);
                    }
                }
                g.circle(x, y, 1.5, fg)
            }
            Action::Mode(Mode::Window) => {
                g.stroke(R::mid(x, y, 15., 13.), 3., fg, 1.5);
                g.line(x - 6.5, y - 2.5, x + 6.5, y - 2.5, fg, 1.45)
            }
            Action::Mode(Mode::Display) => {
                g.stroke(R::mid(x, y - 1.5, 16., 11.), 2.3, fg, 1.5);
                g.line(x, y + 4.5, x, y + 7., fg, 1.45);
                g.line(x - 4., y + 7., x + 4., y + 7., fg, 1.5)
            }
            _ => g.icon(
                glyph,
                x,
                y,
                if text.is_empty() { 17.8 + h } else { 16. },
                fg,
            ),
        }
        if !text.is_empty() {
            g.text(text, R::new(x + 15., r.y, r.w - 38., r.h), 14., 610, fg, L)
        }
    }
    fn divider(&self, x: f32, y: f32) {
        self.g.line(x, y - 10., x, y + 10., W.a(0.25), 0.9)
    }
    fn plate(&mut self, src: &Bmp, r: R) {
        glass(self.g, src, self.e, r);
        self.e.buttons.push((r, Action::Nothing));
    }
}
pub fn draw(g: &Gfx, src: &Bmp, e: &mut Editor, notice: Option<&str>, intro: f32) {
    prepare(g, src, e, notice.is_some());
    let area = e.screen;
    let m = e.monitor;
    e.buttons.clear();
    g.linear_image(src, area, 1.);
    let chosen = e.selection();
    let shade = DARK.a((if chosen.is_some() { 0.52 } else { 0.35 }) * intro);
    if let Some(q) = chosen {
        for block in [
            R::new(0., 0., area.w, q.y),
            R::new(0., q.bottom(), area.w, area.h - q.bottom()),
            R::new(0., q.y, q.x, q.h),
            R::new(q.right(), q.y, area.w - q.right(), q.h),
        ] {
            if block.w > 0. && block.h > 0. {
                g.fill(block, 0., shade)
            }
        }
        if q.w > 0. && q.h > 0. {
            g.push(q, 0., 1.);
            for mark in e.marks.iter().chain(e.pen.iter()) {
                ink(g, mark, (0., 0.))
            }
            g.pop();
            g.stroke(q.grow(1.), 1.8, DARK.a(0.75), 3.);
            g.stroke(q, 1., W.a(0.89), 1.1);
            let arm = (q.w.min(q.h) * 0.3).min(21.);
            for (x, i) in [(q.x, 1.), (q.right(), -1.)] {
                for (y, j) in [(q.y, 1.), (q.bottom(), -1.)] {
                    g.line(x, y, x + i * arm, y, MINT, 3.);
                    g.line(x, y, x, y + j * arm, MINT, 3.);
                }
            }
            if e.tool == Tool::Move && q.w > 16. && q.h > 16. {
                for x in [q.x, q.cx(), q.right()] {
                    for y in [q.y, q.cy(), q.bottom()] {
                        if x == q.cx() && y == q.cy() {
                            continue;
                        }
                        g.circle(x, y + 0.7, 5.3, DARK.a(0.72));
                        g.circle(x, y, 4.4, W);
                        g.circle(x, y, 2.4, C(0.06, 0.66, 0.55, 1.))
                    }
                }
            }
            let c = e.crop(q);
            let size = format!("{} × {} px", c.w, c.h);
            let w = g.text_w(&size, 12., 620) + 27.;
            let tag = R::mid(
                (q.x + w * 0.5).clamp(w * 0.5 + 5., g.w - w * 0.5 - 5.),
                if q.y >= 41. { q.y - 22. } else { q.y + 22. },
                w,
                27.,
            );
            g.fill_v(tag, 13.5, C(0.12, 0.22, 0.28, 0.97), DARK.a(0.93));
            g.stroke_v(tag, 13.5, W.a(0.36), W.a(0.12), 0.85);
            g.text(&size, tag, 12., 620, W, M);
        }
    } else {
        g.fill(area, 0., shade)
    }
    if e.sizing() {
        let (x, y) = e.cursor;
        let cx = if x + 149. < g.w { x + 85. } else { x - 85. };
        let cy = (y - 73.).clamp(62., g.h - 62.);
        let loupe = R::mid(cx, cy, 104., 104.);
        g.shadow(loupe, 52., 0.86);
        g.push(loupe, 52., 1.);
        g.linear_image(
            src,
            R::new(cx - x * 4., cy - y * 4., area.w * 4., area.h * 4.),
            1.,
        );
        g.pop();
        g.stroke(loupe, 52., W.a(0.88), 2.);
        g.line(cx - 11., cy, cx + 11., cy, DARK, 2.3);
        g.line(cx, cy - 11., cx, cy + 11., DARK, 2.3);
        g.line(cx - 11., cy, cx + 11., cy, MINT, 1.);
        g.line(cx, cy - 11., cx, cy + 11., MINT, 1.);
    }
    if e.dragging() || (e.minimal && notice.is_none()) {
        return;
    }
    let mut bar = Bar {
        g,
        e,
        tip: None,
        slot: 0,
    };
    let compact = m.w < 820.;
    let visible = bar.e.ui.reveal.value.clamp(0., 1.);
    let y = m.y + 63. - (1. - intro) * 86. - (1. - visible) * 19.;
    let step = if compact { 103. } else { 118. };
    let mode = bar.e.ui.mode.value;
    let modes = R::mid(
        m.cx() - if compact { 22. } else { 0. },
        y,
        step * 3. + 18.,
        65.,
    );
    let brand = R::new(
        modes.x - if compact { 91. } else { 182. },
        y - 32.5,
        if compact { 81. } else { 170. },
        65.,
    );
    bar.plate(src, brand);
    let at = if compact {
        brand.cx() - 12.
    } else {
        brand.x + 24.
    };
    for j in 0..3 {
        let u = at + j as f32 * 7.7;
        g.line(u, y + 8., u + 6., y - 8., MINT.mix(W, j as f32 * 0.34), 4.8)
    }
    if !compact {
        g.text(
            "Capture",
            R::new(brand.x + 61., brand.y, 105., brand.h),
            20.,
            665,
            W,
            L,
        );
    }
    bar.plate(src, modes);
    bead(
        g,
        R::mid(modes.cx() + (mode - 1.) * step, y, step - 1., 47.),
        bar.e.mode as usize as f32 - mode,
    );
    for (i, (choice, label)) in [
        (Mode::Area, "Bereich"),
        (Mode::Window, "Fenster"),
        (Mode::Display, "Monitor"),
    ]
    .into_iter()
    .enumerate()
    {
        bar.button(
            R::mid(modes.cx() + (i as f32 - 1.) * step, y, step - 2., 45.),
            Action::Mode(choice),
            ' ',
            label,
            [
                "Bereich auswählen   ·   1",
                "Sichtbarer Fensterbereich   ·   2",
                "Monitor auswählen   ·   3",
            ][i],
            bar.e.mode == choice,
        )
    }
    let utility = R::new(modes.right() + 12., y - 32.5, 170., 65.);
    bar.plate(src, utility);
    bar.button(
        R::mid(utility.x + 55., y, 94., 45.),
        Action::Timer,
        '',
        "3 Sek.",
        "Neue Aufnahme in 3 Sekunden",
        false,
    );
    bar.divider(utility.x + 108., y);
    bar.button(
        R::mid(utility.right() - 32., y, 45., 45.),
        Action::Quit,
        '',
        "",
        "Schließen   ·   Esc",
        false,
    );
    let focus = bar.e.ui.focus.value.clamp(0., 1.);
    let bottom = m.bottom() - 64. + (1. - intro) * 99. + (1. - visible) * 19.;
    if bar.e.chosen.is_some() {
        let y = bottom + 16. * (1. - focus);
        let unit = if compact { 40. } else { 47. };
        let edit_width = 8. * unit + 38.;
        let action_width = if compact { 275. } else { 304. };
        let left = m.cx() - (edit_width + action_width + 12.) * 0.5;
        let tools = R::new(left, y - 35., edit_width, 70.);
        bar.plate(src, tools);
        let x = left + 10. + unit / 2.;
        let pos = bar.e.ui.tool.value;
        let d = unit.min(44.);
        bead(
            g,
            R::mid(x + pos * unit, y, d, d),
            bar.e.tool as usize as f32 - pos,
        );
        for (i, (t, icon, tip)) in [
            (Tool::Move, '', "Verschieben   ·   V"),
            (Tool::Pen, '', "Stift   ·   P"),
            (Tool::Arrow, '', "Pfeil   ·   A"),
            (Tool::Box, '', "Rahmen   ·   R"),
            (Tool::Redact, '', "Schwärzen   ·   B"),
        ]
        .into_iter()
        .enumerate()
        {
            bar.button(
                R::mid(x + unit * i as f32, y, d - 1., d - 1.),
                Action::Tool(t),
                icon,
                "",
                tip,
                bar.e.tool == t,
            );
        }
        let color_x = x + 5. * unit + 3.;
        bar.button(
            R::mid(color_x, y, d, d),
            Action::Palette,
            ' ',
            "",
            "Farbe auswählen   ·   F",
            bar.e.palette,
        );
        bar.divider(x + unit * 5.5 + 10., y);
        bar.button(
            R::mid(x + unit * 6. + 18., y, d, d),
            Action::Undo,
            '',
            "",
            "Rückgängig   ·   Strg + Z",
            false,
        );
        bar.button(
            R::mid(x + unit * 7. + 18., y, d, d),
            Action::Redo,
            '',
            "",
            "Wiederholen   ·   Strg + Y",
            false,
        );
        let export = R::new(
            tools.right() + 12.,
            y - 35. + 8. * (1. - focus),
            action_width,
            70.,
        );
        bar.plate(src, export);
        let y = export.cy();
        let x = export.x;
        bar.button(
            R::mid(x + 69., y, 121., 46.),
            Action::Save,
            '',
            "Speichern",
            "PNG speichern   ·   Strg + S",
            false,
        );
        bar.button(
            R::mid(x + if compact { 143. } else { 148. }, y, 29., 42.),
            Action::SaveAs,
            '',
            "",
            "Speichern unter   ·   Strg + Umschalt + S",
            false,
        );
        let width = if compact { 108. } else { 121. };
        bar.button(
            R::mid(export.right() - 11. - width / 2., y, width, 48.),
            Action::Copy,
            '',
            "Kopieren",
            "Kopieren   ·   Enter",
            false,
        );
        let pop = bar.e.ui.pop.value.clamp(0., 1.);
        if pop > 0.015 {
            bar.tip = None;
            let q = R::mid(color_x, y - 70. - 6. * pop, 218., 55.);
            if pop < 1. {
                g.push(q.grow(18.), 20., pop);
            }
            bar.plate(src, q);
            for i in 0..COLORS.len() {
                bar.button(
                    R::mid(q.x + 29. + i as f32 * 40., q.cy(), 37., 37.),
                    Action::Swatch(i),
                    ' ',
                    "",
                    "",
                    bar.e.color == i,
                )
            }
            if pop < 1. {
                g.pop()
            }
        }
    } else {
        let text = match bar.e.mode {
            Mode::Area => "Bereich aufziehen",
            Mode::Window => "Fenster anklicken",
            Mode::Display => "Monitor anklicken",
        };
        let row = R::mid(m.cx(), bottom + 3., 344., 55.);
        glass(g, src, bar.e, row);
        g.icon('', row.x + 28., row.cy(), 17., MINT);
        g.text(
            text,
            R::new(row.x + 49., row.y, 155., row.h),
            14.,
            605,
            W,
            L,
        );
        let key = R::mid(row.x + 220., row.cy(), 37., 23.);
        g.fill_v(key, 7., W.a(0.17), W.a(0.07));
        g.stroke_v(key, 7., W.a(0.36), W.a(0.13), 0.9);
        g.text("Esc", key, 11.8, 620, W, M);
        g.text(
            "Abbrechen",
            R::new(row.x + 247., row.y, 88., row.h),
            12.8,
            480,
            W.a(0.88),
            L,
        );
    }
    if let Some((q, tip)) = bar.tip {
        let t = if bar.e.ui.still {
            1.
        } else {
            smooth((bar.e.ui.age - 0.30) / 0.12)
        };
        let w = g.text_w(tip, 12.5, 570) + 30.;
        let r = R::mid(
            q.cx().clamp(m.x + w / 2. + 8., m.right() - w / 2. - 8.),
            q.cy()
                + if q.cy() < m.cy() {
                    55. + 9. * t
                } else {
                    -56. - 9. * t
                },
            w,
            33.,
        );
        g.fill(r, 16.5, DARK.a(0.92 * t));
        g.stroke_v(r, 16.5, W.a(0.43 * t), W.a(0.13 * t), 0.85);
        g.text(tip, r, 12.5, 570, W.a(t), M)
    }
    if let Some(text) = notice {
        let t = bar.e.ui.notice.value.clamp(0., 1.);
        let r = R::mid(
            m.cx(),
            m.cy() + 18. * (1. - t),
            (g.text_w(text, 15., 625) + 72.).min(m.w - 40.),
            58.,
        );
        glass(g, src, bar.e, r);
        let success = text.starts_with("In die")
            || text.starts_with("Gespeichert")
            || text.starts_with("PNG");
        g.icon(
            if success { '' } else { '' },
            r.x + 26.,
            r.cy(),
            17.,
            MINT,
        );
        g.text(text, R::new(r.x + 46., r.y, r.w - 53., r.h), 15., 625, W, L)
    }
}
