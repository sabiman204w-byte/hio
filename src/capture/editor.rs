use crate::gfx::{C, R};

pub type Pt = (f32, f32);
pub const COLORS: [C; 5] = [
    C(1., 0.32, 0.27, 1.),
    C(1., 0.79, 0.15, 1.),
    C(0.20, 0.96, 0.77, 1.),
    C(0.30, 0.67, 1., 1.),
    C::WHITE,
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Area,
    Window,
    Display,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Move,
    Pen,
    Arrow,
    Box,
    Redact,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Mode(Mode),
    Tool(Tool),
    Color,
    Palette,
    Swatch(usize),
    Reset,
    Undo,
    Redo,
    Copy,
    Save,
    SaveAs,
    Timer,
    Quit,
    Nothing,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crop {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}
pub fn between(a: Pt, b: Pt) -> R {
    R::new(
        a.0.min(b.0),
        a.1.min(b.1),
        (a.0 - b.0).abs(),
        (a.1 - b.1).abs(),
    )
}
pub fn intersection(a: R, b: R) -> Option<R> {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let w = a.right().min(b.right()) - x;
    let h = a.bottom().min(b.bottom()) - y;
    (w > 0. && h > 0.).then(|| R::new(x, y, w, h))
}
#[derive(Clone)]
pub struct Mark {
    pub tool: Tool,
    pub points: Vec<Pt>,
    pub color: C,
}
#[derive(Clone, Copy)]
enum Drag {
    New(Pt),
    Slide(Pt, R),
    Handle(R, i8, i8),
    Draw,
    Button(Action),
    Pick(R),
}
pub struct Editor {
    pub screen: R,
    pub monitor: R,
    pub windows: Vec<R>,
    pub displays: Vec<R>,
    pub mode: Mode,
    pub minimal: bool,
    pub palette: bool,
    pub ui: super::view::Chrome,
    pub tool: Tool,
    pub color: usize,
    pub chosen: Option<R>,
    pub cursor: Pt,
    pub marks: Vec<Mark>,
    pub redo: Vec<Mark>,
    pub pen: Option<Mark>,
    pub buttons: Vec<(R, Action)>,
    pub scale: f32,
    drag: Option<Drag>,
}
impl Editor {
    pub fn new(screen: R, monitor: R, scale: f32) -> Self {
        Self {
            screen,
            monitor,
            scale,
            minimal: false,
            palette: false,
            ui: Default::default(),
            windows: Vec::new(),
            displays: vec![monitor],
            mode: Mode::Area,
            tool: Tool::Move,
            color: 0,
            chosen: None,
            cursor: (screen.cx(), screen.cy()),
            marks: vec![],
            redo: vec![],
            pen: None,
            buttons: vec![],
            drag: None,
        }
    }
    pub fn crop(&self, r: R) -> Crop {
        let px = |p: f32| (p * self.scale).round().max(0.) as u32;
        let x = px(r.x);
        let y = px(r.y);
        Crop {
            x,
            y,
            w: px(r.right().min(self.screen.w)).saturating_sub(x),
            h: px(r.bottom().min(self.screen.h)).saturating_sub(y),
        }
    }
    pub fn selection(&self) -> Option<R> {
        self.chosen.or_else(|| self.pick())
    }
    fn pick(&self) -> Option<R> {
        let items = match self.mode {
            Mode::Area => return None,
            Mode::Window => &self.windows,
            Mode::Display => &self.displays,
        };
        items
            .iter()
            .copied()
            .find(|r| r.has(self.cursor.0, self.cursor.1))
    }
    pub fn reset(&mut self, mode: Mode) {
        self.chosen = None;
        self.drag = None;
        self.mode = mode;
        self.minimal = false;
        self.palette = false;
        self.tool = Tool::Move;
        self.marks.clear();
        self.redo.clear();
        self.pen = None;
    }
    pub fn edit(&mut self, action: Action) {
        if action != Action::Palette {
            self.palette = false;
        }
        match action {
            Action::Mode(mode) => self.reset(mode),
            Action::Tool(tool) if self.chosen.is_some() => self.tool = tool,
            Action::Palette => self.palette = !self.palette,
            Action::Swatch(i) if i < COLORS.len() => self.color = i,
            Action::Color => self.color = (self.color + 1) % COLORS.len(),
            Action::Reset => self.reset(Mode::Area),
            Action::Undo => {
                if let Some(m) = self.marks.pop() {
                    self.redo.push(m)
                }
            }
            Action::Redo => {
                if let Some(m) = self.redo.pop() {
                    self.marks.push(m)
                }
            }
            _ => {}
        }
    }
    pub fn over(&self) -> Option<Action> {
        self.buttons
            .iter()
            .rev()
            .find(|(r, _)| r.has(self.cursor.0, self.cursor.1))
            .map(|(_, a)| *a)
    }
    pub fn dragging(&self) -> bool {
        matches!(
            self.drag,
            Some(Drag::New(_) | Drag::Slide(..) | Drag::Handle(..) | Drag::Draw)
        )
    }
    pub fn sizing(&self) -> bool {
        matches!(self.drag, Some(Drag::New(_) | Drag::Handle(..)))
    }
    pub fn edges(&self) -> (i8, i8) {
        if let Some(Drag::Handle(_, x, y)) = self.drag {
            return (x, y);
        }
        if self.tool != Tool::Move {
            return (0, 0);
        }
        let Some(r) = self
            .chosen
            .filter(|r| r.grow(6.).has(self.cursor.0, self.cursor.1))
        else {
            return (0, 0);
        };
        let side = |v: f32, p: f32, q: f32| {
            if (v - p).abs() <= 6. {
                -1
            } else if (v - q).abs() <= 6. {
                1
            } else {
                0
            }
        };
        (
            side(self.cursor.0, r.x, r.right()),
            side(self.cursor.1, r.y, r.bottom()),
        )
    }
    /// One physical pixel per key press, independent of display scaling.
    pub fn nudge(&mut self, dx: i32, dy: i32, resize: bool) {
        let Some(r) = self.chosen else { return };
        let mut c = self.crop(r);
        let full = self.crop(self.screen);
        if resize {
            c.w = c.w.saturating_add_signed(dx).clamp(1, full.w - c.x);
            c.h = c.h.saturating_add_signed(dy).clamp(1, full.h - c.y);
        } else {
            c.x = c.x.saturating_add_signed(dx).min(full.w - c.w);
            c.y = c.y.saturating_add_signed(dy).min(full.h - c.h);
        }
        let d = self.scale;
        self.chosen = Some(R::new(
            c.x as f32 / d,
            c.y as f32 / d,
            c.w as f32 / d,
            c.h as f32 / d,
        ));
    }
    pub fn pressed(&self) -> Option<Action> {
        if let Some(Drag::Button(a)) = self.drag {
            Some(a)
        } else {
            None
        }
    }
    pub fn down(&mut self) {
        if self.palette && self.over().is_none() {
            self.palette = false;
            return;
        }
        if let Some(a) = self.over() {
            self.drag = Some(Drag::Button(a));
            return;
        }
        let p = self.cursor;
        if let Some(r) = self.chosen {
            let (x, y) = self.edges();
            if x != 0 || y != 0 {
                self.drag = Some(Drag::Handle(r, x, y));
                return;
            }
            if r.has(p.0, p.1) {
                if self.tool == Tool::Move {
                    self.drag = Some(Drag::Slide(p, r))
                } else {
                    self.pen = Some(Mark {
                        tool: self.tool,
                        points: vec![p],
                        color: COLORS[self.color],
                    });
                    self.drag = Some(Drag::Draw)
                }
                return;
            }
            // A missed stroke must not discard redactions or start another crop.
            if self.tool != Tool::Move || !self.marks.is_empty() {
                return;
            }
        }
        if self.mode != Mode::Area {
            self.drag = self.pick().map(Drag::Pick);
        } else {
            self.reset(Mode::Area);
            self.chosen = Some(between(p, p));
            self.drag = Some(Drag::New(p))
        }
    }
    pub fn motion(&mut self, p: Pt) {
        let s = self.screen;
        let p = (p.0.clamp(0., s.w), p.1.clamp(0., s.h));
        self.cursor = p;
        match self.drag {
            Some(Drag::New(from)) => self.chosen = Some(between(from, p)),
            Some(Drag::Slide(from, r)) => {
                self.chosen = Some(R {
                    x: (r.x + p.0 - from.0).clamp(0., (s.w - r.w).max(0.)),
                    y: (r.y + p.1 - from.1).clamp(0., (s.h - r.h).max(0.)),
                    ..r
                })
            }
            Some(Drag::Handle(r, x, y)) => {
                let a = (if x < 0 { p.0 } else { r.x }, if y < 0 { p.1 } else { r.y });
                let b = (
                    if x > 0 { p.0 } else { r.right() },
                    if y > 0 { p.1 } else { r.bottom() },
                );
                self.chosen = Some(between(a, b))
            }
            Some(Drag::Draw) => {
                if let (Some(m), Some(r)) = (&mut self.pen, self.chosen) {
                    let p = (p.0.clamp(r.x, r.right()), p.1.clamp(r.y, r.bottom()));
                    if m.tool != Tool::Pen {
                        m.points.truncate(1)
                    }
                    if m.points
                        .last()
                        .is_none_or(|q| (p.0 - q.0).hypot(p.1 - q.1) >= 0.65)
                    {
                        m.points.push(p)
                    }
                }
            }
            _ => {}
        }
    }
    pub fn cancel_drag(&mut self) {
        if let Some(Drag::Handle(r, ..) | Drag::Slide(_, r)) = self.drag {
            self.chosen = Some(r)
        }
        if matches!(self.drag, Some(Drag::New(_))) {
            self.chosen = None
        }
        self.drag = None;
        self.pen = None;
    }
    pub fn up(&mut self) -> Option<Action> {
        match self.drag.take() {
            Some(Drag::Button(a)) => return (self.over() == Some(a)).then_some(a),
            Some(Drag::Pick(r)) => {
                self.chosen = Some(r);
                self.marks.clear();
                self.redo.clear();
                self.tool = Tool::Move;
            }
            Some(Drag::Draw) => {
                if let Some(m) = self
                    .pen
                    .take()
                    .filter(|m| m.points.len() >= 2 || m.tool == Tool::Pen)
                {
                    self.marks.push(m);
                    self.redo.clear()
                }
            }
            _ => {}
        }
        if let Some(r) = self.chosen {
            let c = self.crop(r);
            let d = self.scale;
            self.chosen = (c.w > 0 && c.h > 0).then(|| {
                R::new(
                    c.x as f32 / d,
                    c.y as f32 / d,
                    c.w as f32 / d,
                    c.h as f32 / d,
                )
            })
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Editor {
        let s = R::new(0., 0., 1440., 900.);
        Editor::new(s, s, 2.)
    }
    fn drag(e: &mut Editor, from: Pt, to: Pt) {
        e.motion(from);
        e.down();
        e.motion(to);
        e.up();
    }
    #[test]
    fn keyboard_in_physical_pixels_and_missed_stroke() {
        let mut e = sample();
        drag(&mut e, (100., 120.), (260., 210.));
        e.nudge(1, -1, false);
        e.nudge(-1, 1, true);
        let c = Crop {
            x: 201,
            y: 239,
            w: 319,
            h: 181,
        };
        assert_eq!(e.crop(e.chosen.unwrap()), c);
        e.edit(Action::Tool(Tool::Redact));
        drag(&mut e, (140., 145.), (160., 165.));
        drag(&mut e, (750., 280.), (960., 380.));
        assert_eq!(e.crop(e.chosen.unwrap()), c);
        assert_eq!(e.marks.len(), 1);
    }
    #[test]
    fn reverse_crop_resize_and_clamp() {
        let mut e = sample();
        drag(&mut e, (800., 600.), (100.5, 50.));
        assert_eq!(
            e.crop(e.chosen.unwrap()),
            Crop {
                x: 201,
                y: 100,
                w: 1399,
                h: 1100
            }
        );
        drag(&mut e, (100.5, 50.), (-80., -5.));
        assert_eq!(
            e.crop(e.chosen.unwrap()),
            Crop {
                x: 0,
                y: 0,
                w: 1600,
                h: 1200
            }
        );
        drag(&mut e, (140., 270.), (1400., 880.));
        assert_eq!(e.chosen.unwrap().bottom(), 900.);
        assert_eq!(e.chosen.unwrap().right(), 1440.);
    }
    #[test]
    fn top_window_annotations_and_redo() {
        let mut e = sample();
        e.windows = vec![R::new(30., 40., 200., 200.), e.screen];
        e.mode = Mode::Window;
        drag(&mut e, (50., 60.), (50., 60.));
        assert_eq!(e.chosen, Some(e.windows[0]));
        e.edit(Action::Tool(Tool::Redact));
        drag(&mut e, (50., 60.), (511., 777.));
        assert_eq!(e.marks[0].points[1], (230., 240.));
        e.edit(Action::Undo);
        assert!(e.marks.is_empty());
        e.edit(Action::Redo);
        assert_eq!(e.marks.len(), 1);
        e.reset(Mode::Display);
        assert_eq!(e.selection(), Some(e.screen));
    }
}
