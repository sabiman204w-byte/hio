//! Unsichtbares Testfenster. Misst die Abstände der Zeichenstarts inklusive
//! Present, Nachrichtenschleife und Fensterregion. Kein Scanout-Messgerät.
use super::*;
pub fn run(h: HWND, g: &Gfx, wall: &(gfx::Bmp, gfx::Bmp)) -> Result<()> {
    use std::fmt::Write;
    let mut m = state::Model::new(system::initial());
    preview::fixtures(&mut m, g);
    m.replace = true;
    m.dashboard = true;
    m.motion.entry = 1.;
    m.timer.left = 125;
    let mut log = format!(
        "{} · {:.0} x {:.0} px, Skalierung {:.2}\n",
        env!("CARGO_PKG_VERSION"),
        g.w * g.scale,
        g.h * g.scale,
        g.scale
    );
    for mode in [
        "Dashboard + Dock",
        "Musikinsel + Timer",
        "Dock kompakt",
        "Menüwechsel",
        "Desktop + Dock gleichzeitig",
    ] {
        let mut desktop = ground::Desktop::default();
        let dual = mode == "Desktop + Dock gleichzeitig";
        m.home = !dual && mode != "Dock kompakt";
        m.show(Page::None);
        let mut clock = pacing::Clock::new();
        if mode == "Dashboard + Dock" {
            let _ = writeln!(log, "Ziel {:.2} Hz", clock.hz());
        }
        let mut samples = Vec::new();
        let mut region = vec![];
        let start = Instant::now();
        let mut prev = start;
        while start.elapsed() < Duration::from_millis(2700) {
            let mut msg = MSG::default();
            unsafe {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            let _ = native::events();
            if clock.due() {
                let t = start.elapsed().as_secs_f32();
                let now = Instant::now();
                let dt = clock.step();
                if t >= 0.7 {
                    samples.push((now - prev).as_secs_f64() * 1000.);
                }
                prev = now;
                m.mouse = if mode == "Menüwechsel" {
                    let page = [
                        Page::Launch,
                        Page::Claude,
                        Page::None,
                        Page::Center,
                        Page::None,
                    ][(t * 3.) as usize % 5];
                    if page != m.page {
                        m.show(page);
                        if page != Page::None {
                            m.motion.origin = Some(gfx::R::mid(
                                if page == Page::Launch {
                                    g.w * 0.28
                                } else {
                                    g.w * 0.74
                                },
                                g.h - 48.,
                                44.,
                                44.,
                            ));
                        }
                    }
                    (g.w / 2., g.h / 2.)
                } else if mode == "Musikinsel + Timer" {
                    (g.w / 2., 12.)
                } else {
                    (g.w / 2. + (t * 3.).sin() * g.w * 0.19, g.h - 40.)
                };
                if dual {
                    desktop.mouse = (g.w - 196. + (t * 4.).sin() * 125., g.h * 0.56);
                    desktop.paint(g, &mut m, wall, dt)?;
                }
                g.begin()?;
                let frame = view::draw(g, &mut m, wall, dt);
                g.end(&frame.glass)?;
                if m.page != Page::None && m.motion.snapshot.is_none() {
                    return Err(Error::new(E_FAIL, "Menütextur fehlt"));
                }
                if !m.home && frame.regions != region {
                    native::region(h, &frame.regions, g.scale);
                    region = frame.regions;
                }
            }
            clock.wait()
        }
        samples.sort_by(f64::total_cmp);
        let n = samples.len();
        if n > 0 {
            let q = |a: usize| samples[(n - 1) * a / 100];
            let _=writeln!(log,"{mode}: {:.1} Bilder/s · Median {:.2} ms · p95 {:.2} ms · p99 {:.2} ms · max {:.2} ms · >20 ms {}/{}",1000.*n as f64/samples.iter().sum::<f64>(),q(50),q(95),q(99),q(100),samples.iter().filter(|v|**v>20.).count(),n);
        }
    }
    // Identische Eingaben auf einem festen, rein synthetischen lokalen Katalog.
    // Einschließlich Übergabe der gefundenen Zeilen an das Modell.
    m.items = (0..5000)
        .map(|i| {
            catalog::Item::new(
                &format!("{} {i}", if i % 4 == 0 { "Spiel" } else { "Projekt" }),
                &format!(r"C:\Test\Apps\Anwendung-{i}.exe"),
                catalog::Kind::App,
                "App",
            )
        })
        .collect();
    m.show(Page::Search);
    for query in ["", "sp", "spiel 24"] {
        m.query = query.to_string();
        let mut us = vec![];
        for i in 0..220 {
            let at = Instant::now();
            std::hint::black_box(&mut m).refilter();
            std::hint::black_box(&m.results);
            if i >= 20 {
                us.push(at.elapsed().as_secs_f64() * 1e6);
            }
        }
        us.sort_by(f64::total_cmp);
        let _ = writeln!(
            log,
            "Suche {query:?} · {} von 5000 · Median {:.1} µs · p95 {:.1} µs",
            m.results.len(),
            us[99],
            us[189]
        );
    }
    m.items.clear();
    m.home = true;
    m.motion = Default::default();
    m.show(Page::Launch);
    m.motion.origin = Some(gfx::R::mid(g.w * 0.28, g.h - 48., 44., 44.));
    for n in 1..=100 {
        g.begin()?;
        let frame = view::draw(g, &mut m, wall, 0.01);
        g.end(&frame.glass)?;
        if m.motion.panel.value >= 0.9 {
            let _ = writeln!(
                log,
                "Menü ab Dock, 90 % Federweg im 100-Hz-Modell nach {} ms",
                n * 10
            );
            break;
        }
    }
    std::fs::write("luma-benchmark.log", log).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    Ok(())
}
