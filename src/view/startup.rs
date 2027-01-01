use super::*;

// The launch worker runs independently. No progress estimate or wait for the game.
impl View<'_> {
    pub(super) fn startup(&mut self, seconds: f32) {
        let Some(start) = self.m.startup.as_ref() else {
            return;
        };
        let g = self.g;
        let t = seconds / Startup::DURATION;
        let open = 1. - (1. - (t / 0.25).min(1.)).powi(4);
        let close = smooth((t - 0.74) / 0.26);
        let phase = open * (1. - close);
        let alpha = smooth(t / 0.07) * (1. - smooth((t - 0.91) / 0.09));
        let content = smooth((t - 0.035) / 0.15) * (1. - smooth((t - 0.72) / 0.14));
        let cx = g.w * 0.5;
        let compact = g.h < 240.;
        let height = if compact { 71. } else { 104. };
        let w = 134. + (if compact { 235. } else { 300. }) * phase;
        let h = 8. + (height - 8.) * phase;
        let y = if compact {
            4.
        } else {
            24. * phase - 14. * (1. - phase)
        };
        let q = R::new(cx - w / 2., y, w, h);
        let k = (h * 0.5).min(31.);
        self.out.regions.push((q.grow(14.), k + 14.));
        self.out.animating = true;
        g.shadow(q, k, 0.65 * alpha);
        g.push(q, k, alpha);
        g.fill_v(q, k, rgb(0x12162b), rgb(0x050a13));
        if !self.m.solid() {
            g.glow(q.x + 58., q.cy(), 158., 102., rgb(0x5259ef).a(0.52));
            g.glow(
                q.right() - 16.,
                q.bottom(),
                150.,
                86.,
                rgb(0x17edc0).a(0.26),
            );
            for i in 0..34 {
                let u = (i as f32 * 0.618 + t * (0.68 + 0.07 * (i % 4) as f32)).fract();
                let x = q.right() - u * 153.;
                let v = ((i * 43) % 37) as f32 / 37.;
                let y = q.y + q.h * (0.08 + v * 0.84);
                g.line(
                    x,
                    y,
                    x + 2. + 7. * v,
                    y - 1.6 * v,
                    MINT.mix(W, v).a(u * (1. - u) * 1.65),
                    1.,
                );
            }
            let light = q.x + q.w * ((t - 0.09) * 1.63);
            g.glow(light, q.bottom(), 64., 9., MINT.a(0.69));
            g.glow(light, q.y, 78., 8., W.a(0.54));
        }
        let d = if compact { 48. } else { 67. };
        let size = d * content * (1. + 0.10 * (t * 15.).sin() * (1. - smooth(t * 2.)));
        let icon = R::mid(q.x + d * 0.5 + 17., q.cy(), size, size);
        if content > 0. {
            if let Some(Some(bmp)) = self.m.icons.get(&start.path) {
                g.image(bmp, icon, content);
            } else {
                if !start.path.is_empty() {
                    self.out.icons.push(start.path.clone());
                }
                g.icon(
                    '\u{e7fc}',
                    icon.cx(),
                    icon.cy(),
                    size * 0.75,
                    MINT.a(content),
                );
            }
            let x = q.x + d + 36. + 17. * (1. - content);
            let cy = q.cy();
            let text_w = q.right() - x - 61.;
            g.text(
                if start.path.is_empty() {
                    "VORSCHAU"
                } else {
                    "WIRD GESTARTET"
                },
                R::new(x, cy - 26., text_w, 20.),
                11.5,
                700,
                MINT.a(content),
                L,
            );
            g.text(
                &start.name,
                R::new(x, cy - 9., text_w, 35.),
                if compact { 20. } else { 24. },
                700,
                W.a(content),
                L,
            );
            for j in 0..3 {
                let x = q.right() - 44. + j as f32 * 7.;
                let a = 0.58 + 0.42 * (t * 19. - j as f32 * 1.1).sin();
                g.line(x, cy + 7., x + 6., cy - 7., W.a(a * content), 4.);
            }
        }
        g.pop();
        g.stroke_v(q.grow(-0.6), k, W.a(0.46 * alpha), MINT.a(0.21 * alpha), 1.);
    }
}
