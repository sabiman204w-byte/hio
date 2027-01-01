//! Analytische Federlösung für beliebige Zeitschritte. Auch bei einer
//! Richtungsänderung behält das Element seine momentane Geschwindigkeit.
pub use crate::gfx::{smooth, Spring};
use crate::{
    gfx::{Bmp, R},
    state::Page,
};
#[derive(Default)]
pub struct Hint {
    pub label: String,
    pub target: Option<crate::state::Act>,
    slot: usize,
    from: (f32, f32),
    pub anchor: (f32, f32),
    pub age: f32,
    pub fade: Spring,
}
impl Hint {
    pub fn hold(&mut self, slot: usize, p: (f32, f32), dt: f32) -> bool {
        let moving = (p.0 - self.from.0).hypot(p.1 - self.from.1) > 9.;
        if self.slot != slot || self.age == 0. || (self.age < 0.105 && moving) {
            self.from = p;
            self.age = 0.;
            self.slot = slot;
        }
        self.age += dt;
        self.age >= 0.105
    }
}
pub struct Snapshot {
    pub bmp: Bmp,
    pub rect: R,
    pub page: Page,
    pub home: bool,
    pub level: f32,
    pub origin: Option<R>,
}
#[derive(Default)]
pub struct Motion {
    pub origin: Option<R>,
    pub scene: Option<Bmp>,
    pub scene_buttons: Option<usize>,
    pub gauges: [Spring; 3],
    pub quotas: [Spring; 3],
    pub viewport: Option<(f32, f32, f32, bool, bool)>,
    pub entry: f32,
    pub buttons: Vec<(R, Spring)>,
    pub radio: [Spring; 4],
    pub toggles: [Spring; crate::state::OPTIONS.len()],
    pub lift: [Spring; crate::state::TILES],
    pub lens: Vec<Spring>,
    pub windows: std::collections::HashMap<isize, [Spring; 3]>,
    pub hint: Hint,
    pub notch: Spring,
    pub notice: Spring,
    pub caption: String,
    pub phase: f32,
    pub light: (f32, f32),
    pub panel: Spring,
    pub snapshot: Option<Snapshot>,
    pub leaving: Option<Snapshot>,
    pub exit: f32,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tooltip_waits_for_one_slot() {
        let mut h = Hint::default();
        for n in 0..15 {
            assert!(!h.hold(n, (100., 0.), 0.01));
        }
        for _ in 0..10 {
            assert!(!h.hold(15, (100., 0.), 0.01));
        }
        assert!(h.hold(15, (100., 0.), 0.01));
        assert!(!h.hold(16, (100., 0.), 0.01));
    }
    #[test]
    fn fast_sweep_suppresses_label_even_in_a_wide_slot() {
        let mut h = Hint::default();
        for n in 0..20 {
            assert!(!h.hold(1, (n as f32 * 4., 0.), 0.01));
        }
    }
    #[test]
    fn response_independent_of_refresh() {
        let run = |n: usize| {
            let mut s = Spring::default();
            for _ in 0..n {
                s.to(1., 0.110 / n as f32, 23., false);
            }
            s.value
        };
        for n in [3, 6, 9, 12, 16, 24] {
            assert!((run(n) - run(11)).abs() < 0.00001)
        }
    }
    #[test]
    fn reverses_and_settles_without_loops() {
        let mut s = Spring::default();
        for _ in 0..4 {
            s.to(1., 0.01, 25., false);
        }
        let before = s.value;
        assert!(s.to(0., 0.004, 25., false));
        assert!(s.value >= before);
        for _ in 0..60 {
            s.to(0., 0.01, 25., false);
        }
        assert_eq!(s.value, 0.);
        assert!(!s.to(1., 0.01, 25., true));
        assert_eq!(s.value, 1.);
    }
}
