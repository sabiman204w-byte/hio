//! Reproduzierbare Bildprüfung ohne fremde Fenster oder private Daten.
use crate::{
    catalog::{Item, Kind},
    gfx::Gfx,
    state::*,
    system, view,
};
use windows::core::Result;
pub(crate) fn fixtures(m: &mut Model, g: &Gfx) {
    let t = crate::claude::now();
    m.usage = crate::claude::Usage {
        read: crate::claude::Reading {
            at: t,
            context: Some(62.),
            used: Some(76000),
            capacity: Some(200000),
            five: Some(crate::claude::Limit {
                left: 73.,
                reset: t + 7380,
            }),
            week: Some(crate::claude::Limit {
                left: 46.,
                reset: t + 192000,
            }),
            spend: None,
        },
        approx: false,
        linked: true,
        limits_at: t,
    };
    m.services = crate::services::Services {
        host: "Claude-Server".into(),
        gateway: "Erreichbar · 82 ms".into(),
        ok: Some(true),
        api: "Betriebsbereit".into(),
        code: "Betriebsbereit".into(),
        at: t,
    };
    m.cpu = vec![
        0.05, 0.02, 0.11, 0.13, 0.43, 0.37, 0.11, 0.32, 0.27, 0.65, 0.39, 0.27, 0.21, 0.16, 0.28,
        0.50, 0.36, 0.12, 0.31, 0.19, 0.12, 0.14, 0.18,
    ];
    m.ram = (0..23)
        .map(|i| 0.44 + (i as f32 * 0.58).sin() * 0.06 - 0.1 * (1. - i as f32 / 22.))
        .collect();
    m.sys.cpu = 0.18;
    m.sys.down = 2_914_321.;
    m.sys.up = 215_000.;
    m.windows.clear();
    m.icons.clear();
    for (i, (name, title, exe)) in [
        ("Explorer", "Dokumente", r"explorer.exe"),
        ("Editor", "Ideen für Januar.txt", r"System32\notepad.exe"),
        ("Task-Manager", "Leistung", r"System32\Taskmgr.exe"),
        (
            "Einstellungen",
            "Personalisierung",
            r"ImmersiveControlPanel\SystemSettings.exe",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let p =
            std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(exe);
        let key = p.to_string_lossy().to_string();
        let bmp = crate::apps::shell_image(&key, 144, false)
            .and_then(|b| g.bitmap(b.w, b.h, &b.data).ok());
        m.icons.insert(key.clone(), bmp);
        if let Some(item) = m
            .items
            .iter_mut()
            .find(|it| it.name == name && it.kind == Kind::App)
        {
            *item = Item::new(name, &key, Kind::App, "App")
        }
        m.windows.push((
            crate::apps::Ident {
                name: name.into(),
                icon: key,
                ..Default::default()
            },
            crate::apps::Win {
                title: title.into(),
                h: i as isize + 1,
                min: i == 2,
                pid: 0,
                maximized: i == 1,
            },
        ));
    }
    m.prefs.favorites.clear();
    m.items.retain(|v| !crate::library::game(v));
    for (i, (title, store)) in [("Drift", "Steam"), ("Orbit", "Epic Games")]
        .into_iter()
        .enumerate()
        .rev()
    {
        let path = format!(r"C:\Demo\{title}.url");
        let icon = crate::gfx::R::new(0., 0., 96., 96.);
        if g.begin().is_ok() {
            let image = g
                .layer(icon, None, || {
                    use crate::gfx::{C, R};
                    g.push(icon, 22., 1.);
                    if i == 0 {
                        g.fill_v(icon, 22., C(0.52, 0.12, 0.44, 1.), C(1., 0.46, 0.2, 1.));
                        g.circle(62., 34., 22., C(1., 0.87, 0.57, 1.));
                        for j in 0..3 {
                            let t = j as f32;
                            let pts = (0..=96)
                                .map(|k| {
                                    let x = k as f32;
                                    (x, 51. + t * 13. + 10. * (x * 0.058 + 2.25 * t).cos())
                                })
                                .collect::<Vec<_>>();
                            g.wave(
                                &pts,
                                97.,
                                C(0.66 - t * 0.26, 0.20 - t * 0.07, 0.32, 1.),
                                C(0.23, 0.04, 0.25, 1.),
                                None,
                            );
                        }
                    } else {
                        g.fill_v(icon, 22., C(0.12, 0.21, 0.67, 1.), C(0.04, 0.03, 0.21, 1.));
                        for (x, y) in [
                            (16., 44.),
                            (72., 17.),
                            (61., 78.),
                            (22., 20.),
                            (83., 63.),
                            (33., 71.),
                        ] {
                            g.circle(x, y, 1.6, C::WHITE)
                        }
                        g.fill_v(
                            R::mid(48., 46., 50., 50.),
                            25.,
                            C(0.2, 0.98, 1., 1.),
                            C(0.16, 0.26, 0.85, 1.),
                        );
                        for j in 0..82 {
                            let u = std::f32::consts::PI * j as f32 / 81.;
                            let (x, y) = (u.cos() * 38., u.sin() * 9.);
                            g.circle(
                                48. + x * 0.93 + y * 0.36,
                                48. - x * 0.36 + y * 0.93,
                                2.1,
                                C::WHITE,
                            );
                        }
                    }
                    g.pop();
                })
                .ok();
            let _ = g.end(&[]);
            m.icons.insert(path.clone(), image);
        }
        m.items.insert(0, Item::new(title, &path, Kind::App, store));
    }
    for it in m.items.iter().filter(|v| v.kind == Kind::App).take(4) {
        m.prefs.add_favorite(it.clone());
    }
    m.foreground = 1;
    m.graph_at = std::time::Instant::now() - std::time::Duration::from_secs(2);
}
pub fn run() -> Result<()> {
    let mut m = Model::new(system::initial());
    m.sys.ram = 0.44;
    m.sys.ram_gb = (14.1, 32.);
    m.sys.vol = 0.62;
    m.sys.net = system::Net::Wifi;
    m.sys.device = "Kopfhörer".into();
    m.now = Date {
        y: 2027,
        m: 1,
        d: 1,
        hh: 12,
        mm: 20,
    };
    m.items = vec![
        Item::new("Editor", "", Kind::App, "App"),
        Item::new("Explorer", "", Kind::App, "App"),
        Item::new("Task-Manager", "", Kind::App, "App"),
        Item::new("Einstellungen", "", Kind::App, "App"),
        Item::new(
            "Energie und Akku",
            "",
            Kind::Setting,
            "Windows-Einstellungen",
        ),
        Item::new("Entwürfe", "", Kind::Folder, "Dokumente"),
        Item::new("Einladung.pdf", "", Kind::File, "Downloads"),
    ];
    if std::env::args().any(|s| s == "--motion") {
        return motion(m);
    }
    let path = std::env::current_dir().unwrap().join("preview");
    let _ = std::fs::create_dir_all(&path);
    for (w, h, dpi) in [
        (1440, 900, 1.),
        (1024, 640, 1.),
        (1920, 1080, 1.5),
        (2880, 1800, 2.),
        (755, 615, 1.),
    ] {
        let g = Gfx::new(None, w, h, dpi)?;
        let wall = g.wallpaper()?;
        fixtures(&mut m, &g);
        for (page, name) in [
            (Page::None, "Dashboard"),
            (Page::Library, "Spiele"),
            (Page::None, "Vorschlaege"),
            (Page::None, "Mehrere-Seiten"),
            (Page::None, "Hintergrund"),
            (Page::None, "Taskleiste"),
            (Page::None, "Fenstervorschau"),
            (Page::None, "Dock-Claude"),
            (Page::None, "Nur-Kontext"),
            (Page::Claude, "Claude"),
            (Page::Launch, "Start"),
            (Page::None, "Desktop"),
            (Page::Center, "Control"),
            (Page::Wifi, "WLAN"),
            (Page::Bluetooth, "Bluetooth"),
            (Page::Mixer, "Mixer"),
            (Page::Search, "Suche"),
            (Page::Settings, "Optionen"),
            (Page::Settings, "Gaming"),
            (Page::Settings, "Windows"),
            (Page::Settings, "Suche-Windows"),
            (Page::Settings, "Kurzbefehle"),
            (Page::Settings, "Version"),
            (Page::None, "Spielstart"),
            (Page::Calendar, "Kalender"),
            (Page::Focus, "Fokus"),
            (Page::Stats, "System"),
            (Page::Player, "Musik"),
            (Page::Windows, "Fenster"),
            (Page::Files, "Dateien"),
        ] {
            let favorites = m.prefs.favorites.clone();
            if name == "Vorschlaege" {
                m.prefs.favorites.clear();
            }
            if name == "Mehrere-Seiten" {
                for it in m.items.iter().filter(|v| v.kind == Kind::App) {
                    m.prefs.add_favorite(it.clone());
                }
                for n in 1..=4 {
                    let path = format!(r"C:\Demo\Spiel{n}.exe");
                    m.prefs.add_favorite(Item::new(
                        &format!("Spiel {n}"),
                        &path,
                        Kind::App,
                        "Demo",
                    ));
                }
            }
            m.show(page);
            m.startup = None;
            if page == Page::Settings {
                m.tab = match name {
                    "Gaming" => 1,
                    "Windows" | "Suche-Windows" => 2,
                    "Kurzbefehle" => 3,
                    "Version" => 4,
                    _ => 0,
                };
                if name == "Suche-Windows" {
                    m.query = "Spiel".into();
                    m.refilter();
                }
            }
            if name == "Spielstart" {
                m.startup = Some(Startup::new("Drift".into(), r"C:\Demo\Drift.url".into()));
            }
            m.controls = crate::controls::Snapshot::sample(page);
            m.home = !matches!(
                name,
                "Hintergrund" | "Taskleiste" | "Claude" | "Dock-Claude"
            );
            let backup = m.usage.clone();
            if name == "Nur-Kontext" {
                m.usage.read.five = None;
                m.usage.read.week = None;
                m.usage.approx = true;
            }
            m.covered = name == "Fenstervorschau";
            if m.covered {
                m.home = false
            }
            m.no_backdrop = !m.home;
            m.replace = true;
            m.dashboard = name != "Desktop";
            m.motion = Default::default();
            m.prefs.switches[0] = w != 1920;
            m.mouse = if name == "Dock-Claude" {
                (g.w / 2. + 276., g.h - 24.)
            } else if w == 1920 || w == 2880 {
                (g.w / 2. + 28., g.h - 65.)
            } else {
                (-100., -100.)
            };
            if page == Page::Search {
                m.query = "e".into();
                m.refilter()
            }
            if m.covered {
                // Check the whole route, from the dock through the gap to the close button.
                m.mouse = (-100., -100.);
                for (i, target) in [Act::Switch(1), Act::Close(1, 0)].into_iter().enumerate() {
                    g.begin()?;
                    let f = view::draw(&g, &mut m, &wall, 1.);
                    g.end(&f.glass)?;
                    assert!(!f.hits.iter().any(|(q, _)| q.has(g.w / 2., 2.)));
                    let q = f
                        .hits
                        .iter()
                        .find(|(_, a)| *a == target)
                        .unwrap_or_else(|| panic!("Dock {i} {w}"))
                        .0;
                    m.mouse = (q.cx(), q.cy());
                }
            }
            g.begin()?;
            if name == "Hintergrund" {
                m.home = true;
                let base = view::background(&g, &mut m, &wall, 1.);
                assert_eq!(base.tiles.len(), TILES);
                m.home = false;
                m.motion = Default::default();
            } else if !m.home {
                g.image(&wall.0, crate::gfx::R::new(0., 0., g.w, g.h), 1.)
            }
            if let Some(start) = m.startup.as_mut() {
                start.since = std::time::Instant::now() - std::time::Duration::from_millis(650);
            }
            let frame = view::draw(&g, &mut m, &wall, 1.);
            g.end(&frame.glass)?;
            if m.covered {
                assert!(matches!(frame.hit(m.mouse), Some(Act::Close(1, 0))));
                assert!(frame.preview.is_some_and(|p| p.id == 1));
            }
            if matches!(page, Page::Center | Page::Launch | Page::Settings) {
                let action = if page == Page::Settings {
                    match name {
                        "Gaming" => Act::Toggle(6),
                        "Optionen" => Act::Toggle(0),
                        "Windows" => Act::Category(Some(0)),
                        "Suche-Windows" => Act::Row(0),
                        _ => Act::Tab(0),
                    }
                } else {
                    Act::Capture
                };
                let q = frame
                    .hits
                    .iter()
                    .rev()
                    .find(|(_, a)| *a == action)
                    .unwrap()
                    .0;
                assert_eq!(frame.hit((q.cx(), q.cy())), Some(action))
            }
            if page == Page::Center {
                for k in [
                    crate::controls::Switch::Wifi,
                    crate::controls::Switch::Bluetooth,
                    crate::controls::Switch::Quiet,
                ] {
                    let action = Act::Device(crate::controls::Action::Set(k, false));
                    let q = frame.hits.iter().find(|(_, a)| *a == action).unwrap().0;
                    assert_eq!(frame.hit((q.cx(), q.cy())), Some(action))
                }
            }
            if name == "Mehrere-Seiten" {
                assert_eq!(
                    frame
                        .hits
                        .iter()
                        .filter(|(_, a)| matches!(a, Act::Quick(_)))
                        .count(),
                    8
                );
                assert!(frame
                    .hits
                    .iter()
                    .any(|(_, a)| matches!(a, Act::CardPage(1))));
            }
            m.usage = backup;
            m.prefs.favorites = favorites;
            assert!(!frame.hits.is_empty());
            for (r, _) in frame.hits {
                assert!(
                    r.x >= -1. && r.y >= -1. && r.right() <= g.w + 1. && r.bottom() <= g.h + 1.,
                    "{page:?} {w} {r:?}"
                )
            }
            if (w == 755 && page == Page::Settings)
                || (w == 1440
                    && matches!(
                        page,
                        Page::None
                            | Page::Center
                            | Page::Wifi
                            | Page::Bluetooth
                            | Page::Mixer
                            | Page::Windows
                            | Page::Search
                            | Page::Library
                            | Page::Settings
                            | Page::Claude
                            | Page::Launch
                    ))
                || (w == 2880 && name == "Dashboard")
                || (w != 1440
                    && w != 2880
                    && page == Page::None
                    && (name == "Dashboard" || name == "Desktop" && w != 755))
            {
                g.save_png(&path.join(format!("{name}-{w}.png")).to_string_lossy())?;
            }
        }
    }
    Ok(())
}

/// Rendert die echte Ansicht für den Bewegungstest mit deterministischen Eingaben.
fn motion(mut m: Model) -> Result<()> {
    let startup = std::env::args().any(|s| s == "--startup");
    let frames = std::env::current_dir()
        .unwrap()
        .join("target")
        .join(if startup { "startup-motion" } else { "motion" });
    std::fs::create_dir_all(&frames).map_err(|e| {
        windows::core::Error::new(windows::Win32::Foundation::E_FAIL, e.to_string())
    })?;
    let g = Gfx::new(None, 1440, 900, 1.)?;
    let wall = g.wallpaper()?;
    fixtures(&mut m, &g);
    m.replace = true;
    m.home = true;
    if startup {
        for i in 0..150 {
            m.mouse = if i < 32 {
                (1096., 510.)
            } else {
                (-100., -100.)
            };
            if i == 32 {
                m.startup = Some(Startup::new("Drift".into(), r"C:\Demo\Drift.url".into()));
            }
            if let Some(start) = m.startup.as_mut() {
                start.since = std::time::Instant::now()
                    - std::time::Duration::from_secs_f32((i - 32) as f32 / 60.);
            }
            g.begin()?;
            let frame = view::draw(&g, &mut m, &wall, 1. / 60.);
            g.end(&frame.glass)?;
            g.save_png(&frames.join(format!("{i:03}.png")).to_string_lossy())?;
        }
        assert!(m.startup.is_none());
        return Ok(());
    }
    let mut origin = None;
    for i in 0..600 {
        let t = i as f32 / 60.;
        match i {
            90 | 182 | 269 | 374 | 492 | 582 => m.show(Page::None),
            47 | 103 | 202 | 290 | 405 | 510 => {
                let page = match i {
                    47 => Page::Center,
                    103 => Page::Wifi,
                    202 => Page::Mixer,
                    290 => Page::Windows,
                    405 => Page::Library,
                    _ => Page::Claude,
                };
                m.show(page);
                m.controls = crate::controls::Snapshot::sample(page);
                m.motion.origin = origin;
            }
            68 => m.controls.quiet = Some(false),
            152 => m.controls.rows[0].signal = Some(96),
            _ => {}
        }
        let x = 370. + 665. * crate::motion::smooth((t - 4.9) / 1.7);
        m.mouse = match i {
            19..=48 => (1248., 16.),
            60..=80 => (684., 356.),
            94..=104 => (1217., 16.),
            118..=166 => (884., 358.),
            188..=203 => (1248., 16.),
            216..=253 => (899., 357.),
            278..=291 => (202., 15.),
            313..=340 => (950., 325.),
            379..=405 => (x, 852.),
            435..=477 => (936., 522.),
            499..=511 => (1004., 854.),
            _ => (-100., -100.),
        };
        g.begin()?;
        let frame = view::draw(&g, &mut m, &wall, 1. / 60.);
        origin = frame
            .hits
            .iter()
            .rev()
            .find(|(q, _)| q.has(m.mouse.0, m.mouse.1))
            .map(|(q, _)| *q);
        g.end(&frame.glass)?;
        g.save_png(&frames.join(format!("{i:03}.png")).to_string_lossy())?;
    }
    Ok(())
}
