//! Lokal suchen, keine Übermittlung beim Tippen. Alle Shell- und Dateizugriffe
//! mit potenziell langen Wartezeiten laufen außerhalb des UI-Threads.
use crate::apps::{self, Ident, Pixels, Tracker, Win};
use crate::{library, state::Page};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::{fs, thread};
use windows::core::*;
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    App,
    File,
    Folder,
    Setting,
    Panel(Page),
    Capture,
    Shortcut,
    Web,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item(Arc<Entry>);
impl std::ops::Deref for Item {
    type Target = Entry;
    fn deref(&self) -> &Entry {
        &self.0
    }
}
#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    folded: String,
    pub name: String,
    pub path: String,
    pub kind: Kind,
    pub detail: String,
}
impl Item {
    pub fn new(name: &str, path: &str, kind: Kind, detail: &str) -> Self {
        Self(Arc::new(Entry {
            folded: if kind == Kind::Setting {
                format!(
                    "{name} {detail} {}",
                    path.trim_start_matches("ms-settings:")
                )
                .to_lowercase()
            } else {
                name.to_lowercase()
            },
            name: name.into(),
            path: path.into(),
            kind,
            detail: detail.into(),
        }))
    }
}
pub enum Request {
    Folder(String),
    Refresh,
}
pub enum Update {
    Picked(std::result::Result<library::Selection, bool>),
    Items(Vec<Item>),
    Folder(String, std::io::Result<Vec<Item>>),
    Windows(crate::workspace::Id, Vec<(Ident, Win)>),
    Icon(String, Option<Pixels>),
    Error(String),
}
// Nach Eingang einer Antwort darf die GUI sofort aufwachen, auch wenn
// im Leerlauf gerade kein Bildtakt läuft. WM_NULL löst kein Zeichnen aus.
#[derive(Clone)]
struct Updates {
    tx: Sender<Update>,
    owner: isize,
}
impl Updates {
    fn send(&self, msg: Update) -> std::result::Result<(), std::sync::mpsc::SendError<Update>> {
        self.tx.send(msg)?;
        unsafe {
            use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
            let _ = PostMessageW(Some(apps::hw(self.owner)), WM_NULL, WPARAM(0), LPARAM(0));
        }
        Ok(())
    }
}
pub struct Workers {
    updates: Updates,
    pub req: Sender<Request>,
    pub icons: Sender<String>,
    pub windows: std::sync::mpsc::SyncSender<()>,
    pub rx: Receiver<Update>,
    pub open: Sender<(String, bool)>,
}
impl Workers {
    pub fn pick(&self) -> bool {
        let t = self.updates.clone();
        thread::Builder::new()
            .name("Luma-Dateiauswahl".into())
            .spawn(move || unsafe {
                let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let result = init
                    .ok()
                    .and_then(|_| library::pick(t.owner))
                    .map_err(|e| e.code() == HRESULT::from_win32(ERROR_CANCELLED.0));
                if init.is_ok() {
                    CoUninitialize();
                }
                let _ = t.send(Update::Picked(result));
            })
            .is_ok()
    }
}
pub fn start(h: HWND) -> Workers {
    let (tx, rx) = channel();
    let tx = Updates {
        tx,
        owner: h.0 as isize,
    };
    let updates = tx.clone();
    let (req, jobs) = channel();
    let (windows, scan) = std::sync::mpsc::sync_channel(1);
    let (icons, images) = channel::<String>();
    let (open, launch) = channel::<(String, bool)>();
    let t = tx.clone();
    thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut tracker = Tracker::default();
        for () in scan {
            let id = crate::workspace::current();
            let list = tracker.scan();
            if id != crate::workspace::current() {
                continue;
            }
            if t.send(Update::Windows(id, list)).is_err() {
                break;
            }
        }
    });
    let t = tx.clone();
    thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        for path in images {
            let px = apps::shell_image(&path, 144, false);
            if t.send(Update::Icon(path, px)).is_err() {
                break;
            }
        }
    });
    let t = tx.clone();
    thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        for (path, widget) in launch {
            let path = if widget
                && Path::new(&path)
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("url"))
            {
                let Some((uri, _)) = library::game_link(Path::new(&path)) else {
                    let _ = t.send(Update::Error(
                        "Spielverknüpfung fehlt oder wurde geändert.".into(),
                    ));
                    continue;
                };
                uri
            } else {
                path
            };
            // Für Systemprogramme keinen gleichnamigen Fund im Arbeitsordner öffnen.
            let path = if matches!(path.as_str(), "taskmgr.exe" | "calc.exe") {
                let Some(system) = known(&FOLDERID_System) else {
                    let _ = t.send(Update::Error("Windows-Systemordner nicht verfügbar".into()));
                    continue;
                };
                PathBuf::from(system)
                    .join(&path)
                    .to_string_lossy()
                    .into_owned()
            } else {
                path
            };
            let file = Path::new(&path);
            // Manche Spiele suchen ihre Daten relativ zum Arbeitsverzeichnis.
            let cwd = file
                .parent()
                .filter(|_| {
                    file.is_absolute()
                        && file
                            .extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                })
                .map(|p| HSTRING::from(p.as_os_str()));
            let ok = unsafe {
                ShellExecuteW(
                    None,
                    w!("open"),
                    &HSTRING::from(&path),
                    None,
                    cwd.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr())),
                    SW_SHOWNORMAL,
                )
                .0 as isize
                    > 32
            };
            if !ok {
                let _ = t.send(Update::Error(
                    "Windows konnte das Ziel nicht öffnen.".into(),
                ));
            }
        }
    });
    thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        for job in jobs {
            let msg = match job {
                Request::Refresh => Update::Items(index()),
                Request::Folder(p) => Update::Folder(p.clone(), list(Path::new(&p), 5000)),
            };
            if tx.send(msg).is_err() {
                break;
            }
        }
    });
    let _ = req.send(Request::Refresh);
    Workers {
        updates,
        req,
        windows,
        icons,
        open,
        rx,
    }
}

fn known(id: &GUID) -> Option<String> {
    unsafe { apps::take(SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?) }
}
fn programs() -> Result<Vec<Item>> {
    unsafe {
        let root: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = root.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = vec![];
        loop {
            let mut slot = [None];
            items.Next(&mut slot, None)?;
            let Some(i) = slot[0].take() else { break };
            let Some(name) = i
                .GetDisplayName(SIGDN_NORMALDISPLAY)
                .ok()
                .and_then(|v| apps::take(v))
            else {
                continue;
            };
            let Some(id) = i
                .GetDisplayName(SIGDN_PARENTRELATIVEPARSING)
                .ok()
                .and_then(|v| apps::take(v))
            else {
                continue;
            };
            out.push(Item::new(
                &name,
                &format!("shell:AppsFolder\\{id}"),
                Kind::App,
                "App",
            ));
        }
        Ok(out)
    }
}
fn list(dir: &Path, max: usize) -> std::io::Result<Vec<Item>> {
    let mut v = vec![];
    for e in fs::read_dir(dir)?.flatten().take(max) {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }
        let folder = e.file_type().is_ok_and(|t| t.is_dir());
        v.push(Item::new(
            &name,
            &e.path().to_string_lossy(),
            if folder { Kind::Folder } else { Kind::File },
            if folder {
                "Ordner"
            } else {
                dir.file_name().and_then(|s| s.to_str()).unwrap_or("Datei")
            },
        ));
    }
    v.sort_by_cached_key(|i| (i.kind != Kind::Folder, i.name.to_lowercase()));
    Ok(v)
}
fn shortcuts(path: &Path, depth: u8, out: &mut Vec<Item>) {
    if depth == 0 {
        return;
    }
    for entry in fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .take(1000)
    {
        let p = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            shortcuts(&p, depth - 1, out)
        } else if p.extension().is_some_and(|s| s.eq_ignore_ascii_case("url")) {
            if let Some(game) = library::local(&p, "Startmenü") {
                out.push(game);
            }
        } else if p.extension().is_some_and(|s| s.eq_ignore_ascii_case("lnk")) {
            let name = p.file_stem().unwrap_or_default().to_string_lossy();
            out.push(Item::new(
                &name,
                &p.to_string_lossy(),
                Kind::App,
                "Startmenü",
            ));
        }
    }
}
pub fn capture_path() -> Option<std::path::PathBuf> {
    Some(
        std::env::current_exe()
            .ok()?
            .with_file_name("LumaCapture.exe"),
    )
}
// Only redirect Windows' own screenshot entry points. Keep custom tools,
// files with similar names, and screen recording requests untouched.
pub fn windows_snip(path: &str) -> bool {
    path.eq_ignore_ascii_case(r"shell:AppsFolder\Microsoft.ScreenSketch_8wekyb3d8bbwe!App")
        || path.eq_ignore_ascii_case("ms-screenclip:")
        || path.eq_ignore_ascii_case("SnippingTool.exe")
        || (Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("SnippingTool.exe"))
            && std::env::var("SystemRoot").is_ok_and(|root| {
                path.eq_ignore_ascii_case(&format!(r"{root}\System32\SnippingTool.exe"))
            }))
}
pub fn index() -> Vec<Item> {
    let mut v = programs().unwrap_or_default();
    for dir in [FOLDERID_Programs, FOLDERID_CommonPrograms] {
        if let Some(p) = known(&dir) {
            shortcuts(Path::new(&p), 5, &mut v)
        }
    }
    for dir in [FOLDERID_Desktop, FOLDERID_PublicDesktop] {
        if let Some(p) = known(&dir) {
            library::desktop(Path::new(&p), &mut v)
        }
    }
    v.retain(|entry| !windows_snip(&entry.path));
    v.sort_by(|a, b| {
        a.folded
            .cmp(&b.folded)
            .then_with(|| library::game(b).cmp(&library::game(a)))
    });
    v.dedup_by(|a, b| a.folded == b.folded);
    v.sort_by_key(|a| !library::game(a));
    for (name, page) in [
        ("Spiele & Apps · Widget", Page::Library),
        ("Kontrollzentrum · Nicht stören", Page::Center),
        ("WLAN", Page::Wifi),
        ("WiFi · Netzwerke", Page::Wifi),
        ("Lautstärkemixer", Page::Mixer),
        ("Nicht stören", Page::Center),
        ("Bluetooth · Geräte", Page::Bluetooth),
        ("Fenster anordnen", Page::Windows),
        ("Fokuszeit", Page::Focus),
        ("Musik steuern", Page::Player),
        ("Kalender", Page::Calendar),
        ("CPU und Arbeitsspeicher", Page::Stats),
        ("Claude · Kontingent, Kontext und Server", Page::Claude),
        ("Dateien durchsuchen", Page::Files),
        ("Luma anpassen", Page::Settings),
        ("Luma Einstellungen", Page::Settings),
        ("Taskleiste", Page::Settings),
    ] {
        v.push(Item::new(name, "", Kind::Panel(page), "Luma"));
    }
    let capture = capture_path().filter(|p| p.is_file());
    let mut entry = Item::new(
        "Luma Capture",
        capture.as_deref().and_then(Path::to_str).unwrap_or(""),
        if capture.is_some() {
            Kind::App
        } else {
            Kind::Capture
        },
        "Screenshot · Bildschirm ausschneiden",
    );
    Arc::get_mut(&mut entry.0).unwrap().folded.push_str(
        " screenshot bildschirm ausschneiden bildschirmfoto snipping tool snippingtool ausschnitt",
    );
    v.push(entry);
    for (name, target) in [
        ("Papierkorb öffnen", "shell:RecycleBinFolder"),
        ("Dieser PC", "shell:MyComputerFolder"),
        ("Alle Apps öffnen", "shell:AppsFolder"),
        ("Task-Manager öffnen", "taskmgr.exe"),
        ("Rechner öffnen", "calc.exe"),
        ("Anzeigegerät verbinden", "ms-settings:display"),
    ] {
        v.push(Item::new(name, target, Kind::Shortcut, "Windows-Aktion"));
    }
    for (name, id) in [
        ("Downloads", FOLDERID_Downloads),
        ("Desktop", FOLDERID_Desktop),
        ("Dokumente", FOLDERID_Documents),
        ("Bilder", FOLDERID_Pictures),
        ("Musik", FOLDERID_Music),
        ("Videos", FOLDERID_Videos),
    ] {
        if let Some(p) = known(&id) {
            v.push(Item::new(name, &p, Kind::Folder, "Schnellzugriff"));
            if let Ok(files) = list(Path::new(&p), 800) {
                v.extend(files)
            }
        }
    }
    v.extend(crate::settings::PAGES.iter().cloned());
    v
}
pub fn web(q: &str) -> String {
    let mut url = String::from("https://www.google.com/search?q=");
    for b in q.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            url.push(b as char)
        } else {
            url.push_str(&format!("%{b:02X}"))
        }
    }
    url
}
pub fn search(items: &[Item], query: &str, tab: usize) -> Vec<Item> {
    let q = query.trim().to_lowercase();
    let words: Vec<_> = q.split_whitespace().collect();
    let mut hits: [Vec<Item>; 4] = Default::default();
    for i in items {
        if !match tab {
            0 => true,
            1 => i.kind == Kind::App,
            2 => matches!(i.kind, Kind::File | Kind::Folder),
            3 => i.kind == Kind::Setting,
            4 => {
                matches!(i.kind, Kind::Panel(_) | Kind::Capture | Kind::Shortcut)
                    || (i.kind == Kind::App && i.name == "Luma Capture")
            }
            6 => library::game(i),
            _ => false,
        } {
            continue;
        }
        let name = &i.folded;
        if !words.iter().all(|w| name.contains(w)) {
            continue;
        }
        let score = if q.is_empty() {
            if i.detail == "Schnellzugriff" {
                0
            } else {
                1
            }
        } else if *name == q {
            0
        } else if name.starts_with(&q) {
            1
        } else if name.split_whitespace().any(|w| w.starts_with(&q)) {
            2
        } else {
            3
        };
        hits[score].push(i.clone());
    }
    let [mut out, starts, word, other] = hits;
    for list in [starts, word, other] {
        if out.is_empty() {
            out = list
        } else {
            out.extend(list)
        }
    }
    if tab == 5 || (tab == 0 && !q.is_empty() && "gemini".contains(&q)) {
        if tab == 5 && !q.is_empty() {
            out.push(Item::new(
                &format!("„{}“ suchen", query.trim()),
                &web(query.trim()),
                Kind::Web,
                "Google • im Browser",
            ));
        }
        out.push(Item::new(
            "Gemini",
            "https://gemini.google.com/",
            Kind::Web,
            "Im Browser öffnen",
        ));
    }
    out
}
pub fn parent(path: &str) -> String {
    PathBuf::from(path)
        .parent()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maps_only_windows_screenshot_targets() {
        assert!(windows_snip(
            r"shell:AppsFolder\Microsoft.ScreenSketch_8wekyb3d8bbwe!App"
        ));
        assert!(windows_snip("snippingtool.exe"));
        assert!(windows_snip("ms-screenclip:"));
        assert!(!windows_snip(r"C:\Games\SnippingTool.exe"));
        assert!(!windows_snip("ms-screenclip://capture/video"));
        assert!(!windows_snip(
            r"shell:AppsFolder\Microsoft.ScreenSketch_8wekyb3d8bbwe!Other"
        ));
    }
    #[test]
    fn lokaler_filter_und_rang() {
        let items = [
            Item::new("Meine Bilder", "x", Kind::Folder, ""),
            Item::new("Bild", "y", Kind::App, ""),
            Item::new("BILDschirm", "z", Kind::Setting, ""),
        ];
        assert_eq!(search(&items, "bild", 0)[0].path, "y");
        assert_eq!(search(&items, "Bild mein", 2)[0].path, "x");
        assert_eq!(search(&items, "bild", 3).len(), 1);
        assert!(search(&items, "", 0).iter().all(|x| x.kind != Kind::Web));
    }
    #[test]
    fn web_kodiert_parameter() {
        assert!(web("ä +&?#").ends_with("%C3%A4%20%2B%26%3F%23"));
    }
    #[test]
    fn lokale_anfrage_bleibt_lokal() {
        for tab in 0..5 {
            assert!(search(&[], "Datei ändern", tab).is_empty());
        }
        let hits = search(&[], "Datei ändern", 5);
        assert!(hits[0].path.ends_with("Datei%20%C3%A4ndern"));
        assert_eq!(hits[1].path, "https://gemini.google.com/");
    }
    #[test]
    fn nur_aktionen() {
        let items = [
            Item::new("Fenster", "", Kind::Panel(Page::Windows), "Luma"),
            Item::new("Ordner", "", Kind::Folder, ""),
        ];
        assert_eq!(search(&items, "", 4), items[..1]);
    }
}
