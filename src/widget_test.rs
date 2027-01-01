//! Nur für --test. Die einzige Testverknüpfung zeigt auf die laufende
//! Luma-EXE mit --status. Weder fremde Programme noch Spiele starten.
use super::*;
use native::Event;
use std::{fs, path::PathBuf};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

struct Probe(PathBuf);
impl Drop for Probe {
    fn drop(&mut self) {
        for file in ["Luma Test.lnk", "luma-status.log"] {
            let _ = fs::remove_file(self.0.join(file));
        }
        let _ = fs::remove_dir(&self.0);
    }
}
fn target() -> Result<(Probe, catalog::Item)> {
    let dir = std::env::temp_dir().join(format!("Luma-{}", GUID::new()?.to_u128()));
    fs::create_dir(&dir).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    let probe = Probe(dir);
    let path = probe.0.join("Luma Test.lnk");
    let exe = std::env::current_exe().map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe.as_os_str()))?;
        link.SetArguments(w!("--status"))?;
        link.SetWorkingDirectory(&HSTRING::from(probe.0.as_os_str()))?;
        let file: IPersistFile = link.cast()?;
        file.Save(&HSTRING::from(path.as_os_str()), true)?;
    }
    let item = library::local(&path, "Test").ok_or_else(Error::empty)?;
    Ok((probe, item))
}
pub(super) fn exercise(
    app: &mut Controller,
    g: &Gfx,
    wall: &(gfx::Bmp, gfx::Bmp),
    log: &mut String,
) -> Result<()> {
    let games = app
        .m
        .items
        .iter()
        .filter(|v| library::game(v))
        .take(20)
        .collect::<Vec<_>>();
    let links = games
        .iter()
        .filter(|v| library::game_link(std::path::Path::new(&v.path)).is_some())
        .count();
    let icons = games
        .iter()
        .filter(|v| apps::shell_image(&v.path, 96, false).is_some())
        .count();
    log.push_str(&format!(
        "Spielverknüpfungen, Stichprobe {links} aufgelöst, {icons} Symbole\n"
    ));
    let (probe, it) = target()?;
    let dialog = library::picker()?;
    let options = unsafe { dialog.GetOptions()? };
    use windows::Win32::UI::Shell::{FOS_ALLOWMULTISELECT, FOS_NODEREFERENCELINKS};
    if !options.contains(FOS_ALLOWMULTISELECT | FOS_NODEREFERENCELINKS) {
        return Err(Error::new(E_FAIL, "Optionen der Dateiauswahl"));
    }
    drop(dialog);
    // Keine Benutzerkonfiguration als Testdaten. Controller::save ist im Test inaktiv.
    app.m.prefs = state::Prefs::default();
    app.m.prefs.switches[2] = true;
    app.m.items.insert(0, it.clone());
    app.act(Act::Home);
    let draw = |app: &mut Controller| -> Result<()> {
        g.begin()?;
        app.frame = view::draw(g, &mut app.m, wall, 0.01);
        g.end(&app.frame.glass)
    };
    let locate = |app: &Controller, act: Act| -> Result<(i32, i32)> {
        let r = app
            .frame
            .hits
            .iter()
            .rev()
            .find(|(_, a)| *a == act)
            .ok_or_else(|| Error::new(E_FAIL, "Widget-Aktion fehlt"))?
            .0;
        if app.frame.hit((r.cx(), r.cy())) != Some(act) {
            return Err(Error::new(E_FAIL, "Widget verdeckt"));
        }
        Ok((
            (r.cx() * g.scale).round() as i32,
            (r.cy() * g.scale).round() as i32,
        ))
    };
    let click = |app: &mut Controller, act: Act| -> Result<()> {
        let (x, y) = locate(app, act)?;
        app.event(Event::Down(x, y), g.scale);
        app.event(Event::Up(x, y), g.scale);
        Ok(())
    };
    unsafe {
        PostMessageW(Some(app.h), WM_HOTKEY, WPARAM(6), LPARAM(0))?;
    }
    process_events(app, g.scale);
    if app.m.page != Page::Settings {
        return Err(Error::new(E_FAIL, "Win + Alt + I"));
    }
    draw(app)?;
    click(app, Act::Tab(crate::settings::WINDOWS))?;
    draw(app)?;
    click(app, Act::Category(Some(0)))?;
    draw(app)?;
    click(app, Act::Scroll(6))?;
    if app.m.scroll != 6 {
        return Err(Error::new(E_FAIL, "Windows-Seiten scrollen"));
    }
    for ch in "Mikrofon".encode_utf16() {
        app.event(Event::Text(ch), g.scale);
    }
    draw(app)?;
    locate(app, Act::Row(0))?;
    if !app
        .m
        .results
        .first()
        .is_some_and(|it| it.path == "ms-settings:privacy-microphone")
    {
        return Err(Error::new(E_FAIL, "Windows-Suche"));
    }
    app.event(Event::Key(27, false), g.scale);
    draw(app)?;
    click(app, Act::Tab(1))?;
    draw(app)?;
    click(app, Act::Toggle(7))?;
    if app.m.prefs.switches[7] {
        return Err(Error::new(E_FAIL, "Notch-Schalter"));
    }
    click(app, Act::Toggle(7))?;
    app.act(Act::Home);
    log.push_str("Einstellungen, Windows-Kategorien, Suche, Scrollen und Notch-Schalter OK\n");
    draw(app)?;
    click(app, Act::Show(Page::Library))?;
    draw(app)?;
    if app.m.page != Page::Library || app.m.motion.origin.is_none() {
        return Err(Error::new(E_FAIL, "Widget öffnen"));
    }
    let _ = locate(app, Act::Pick)?;
    click(app, Act::Favorite(it.clone()))?;
    let status = probe.0.join("luma-status.log");
    if app.m.prefs.favorites.len() != 1 || !app.m.prefs.pins.is_empty() || status.exists() {
        return Err(Error::new(E_FAIL, "Widget anheften"));
    }
    click(app, Act::Home)?;
    draw(app)?;
    let (x, y) = locate(app, Act::Quick(it.clone()))?;
    app.event(Event::Right(x, y), g.scale);
    if !app.m.prefs.favorites.is_empty() {
        return Err(Error::new(E_FAIL, "Widget lösen"));
    }
    app.act(Act::Tab(1));
    app.event(Event::Key(0x47, true), g.scale);
    if app.m.prefs.favorites.len() != 1 {
        return Err(Error::new(E_FAIL, "Widget aus der Suche"));
    }
    draw(app)?;
    click(app, Act::Favorite(it.clone()))?;
    app.act(Act::Show(Page::Library));
    for c in "Luma Test".encode_utf16() {
        app.event(Event::Text(c), g.scale)
    }
    app.event(Event::Key(13, false), g.scale);
    app.event(Event::Key(27, false), g.scale);
    draw(app)?;
    app.m.prefs.switches[2] = false;
    app.m.reduce_motion = false;
    click(app, Act::Quick(it.clone()))?;
    if app.m.startup.as_ref().is_none_or(|s| s.path != it.path) {
        return Err(Error::new(E_FAIL, "Startanimation fehlt"));
    }
    draw(app)?;
    app.m.prefs.switches[2] = true;
    draw(app)?;
    if app.m.startup.is_some() {
        return Err(Error::new(E_FAIL, "Bewegung reduzieren"));
    }
    log.push_str("Startanimation und reduzierte Bewegung OK\n");
    let start = Instant::now();
    loop {
        if fs::read_to_string(&status).is_ok_and(|s| s.contains("Explorer visible=")) {
            break;
        }
        if start.elapsed() > Duration::from_secs(5) {
            return Err(Error::new(
                E_FAIL,
                "Kein Status vom gestarteten Luma-Testprozess",
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    app.act(Act::Home);
    for id in 1..=8 {
        app.m.prefs.add_favorite(catalog::Item::new(
            &format!("Demo {id}"),
            &format!(r"C:\Demo\{id}.exe"),
            catalog::Kind::App,
            "Demo",
        ));
    }
    draw(app)?;
    click(app, Act::CardPage(1))?;
    draw(app)?;
    if app.m.card_page != 1
        || app
            .frame
            .hits
            .iter()
            .filter(|(_, a)| matches!(a, Act::Quick(_)))
            .count()
            != 1
    {
        return Err(Error::new(E_FAIL, "Widget-Seite"));
    }
    app.event(Event::Wheel(-1), g.scale);
    if app.m.card_page != 0 {
        return Err(Error::new(E_FAIL, "Mausrad im Widget"));
    }
    app.m.items.remove(0);
    app.m.prefs = state::Prefs::default();
    app.m.ripple = None;
    app.m.toast = None;
    app.m.motion = Default::default();
    app.m.mouse = (-100., -100.);
    log.push_str("Dateidialog konfiguriert, Strg+G, Widget-Seiten und Mausrad OK\n");
    log.push_str("Widget hinzufügen, entfernen, suchen und Luma --status über .lnk starten OK\n");
    Ok(())
}
