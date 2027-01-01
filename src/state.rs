use crate::{
    apps::{Ident, Win},
    catalog::{self, Item, Kind},
    gfx::{Bmp, R},
    system::{Cmd, Sys},
};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};
use windows::Win32::System::SystemInformation::GetLocalTime;

pub const DAYS: [&str; 7] = [
    "Montag",
    "Dienstag",
    "Mittwoch",
    "Donnerstag",
    "Freitag",
    "Samstag",
    "Sonntag",
];
pub const MONTHS: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Date {
    pub y: i32,
    pub m: i32,
    pub d: i32,
    pub hh: u16,
    pub mm: u16,
}
impl Date {
    pub fn now() -> Self {
        let t = unsafe { GetLocalTime() };
        Self {
            y: t.wYear as i32,
            m: t.wMonth as i32,
            d: t.wDay as i32,
            hh: t.wHour,
            mm: t.wMinute,
        }
    }
    pub fn shift(&self, delta: i32) -> Self {
        let a = self.m - 1 + delta;
        Self {
            y: self.y + a.div_euclid(12),
            m: a.rem_euclid(12) + 1,
            d: 1,
            ..*self
        }
    }
    pub fn days(self) -> i32 {
        match self.m {
            2 if self.y % 4 == 0 && (self.y % 100 != 0 || self.y % 400 == 0) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }
    pub fn weekday(self) -> i32 {
        let y = if self.m < 3 { self.y - 1 } else { self.y };
        (y + y / 4 - y / 100
            + y / 400
            + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][self.m as usize - 1]
            + self.d
            + 6)
        .rem_euclid(7)
    }
    pub fn time(self) -> String {
        format!("{:02}:{:02}", self.hh, self.mm)
    }
    pub fn label(self) -> String {
        format!(
            "{}, {}. {}",
            DAYS[self.weekday() as usize],
            self.d,
            MONTHS[self.m as usize - 1]
        )
    }
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    #[default]
    None,
    Search,
    Files,
    Windows,
    Center,
    Wifi,
    Bluetooth,
    Mixer,
    Player,
    Calendar,
    Settings,
    Stats,
    Claude,
    Launch,
    Library,
    Focus,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Show(Page),
    Device(crate::controls::Action),
    Home,
    Dial,
    Taskbar,
    Tray,
    Capture,
    Arrange,
    Hide,
    Quit,
    Tab(usize),
    Category(Option<usize>),
    Demo,
    Row(usize),
    Pin(usize),
    Pick,
    Favorite(Item),
    Quick(Item),
    CardPage(i32),
    Pinned(usize),
    Min(isize),
    Zoom(isize),
    Close(isize, u32),
    Hover,
    Switch(isize),
    Snap(isize, bool),
    Open(String),
    Up,
    Refresh,
    Media(u8),
    Volume(R),
    Toggle(usize),
    Month(i32),
    Timer(u64),
    Pause,
    Scroll(i32),
}
pub const OPTIONS: [&str; 10] = [
    "Nachtmodus",
    "Weniger Transparenz",
    "Bewegung reduzieren",
    "Widgets in der Uhransicht",
    "Dock automatisch einklappen",
    "Kleine Dock-Symbole",
    "Runde App-Fenster",
    "Kompakte Notch über Apps",
    "Runde Ecken und Notch im Vollbild",
    "Startanimation",
];
pub const TILES: usize = 7;
#[derive(Debug)]
pub struct Prefs {
    pub switches: [bool; OPTIONS.len()],
    pub pins: Vec<Item>,
    pub favorites: Vec<Item>,
    pub positions: [Option<(f32, f32)>; TILES],
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            switches: [
                true, false, false, true, true, false, true, true, true, true,
            ],
            pins: vec![],
            favorites: vec![],
            positions: [None; TILES],
        }
    }
}
impl Prefs {
    fn file() -> Option<PathBuf> {
        Some(
            PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("LumaDesktop")
                .join("desktop.ini.txt"),
        )
    }
    fn parse(s: &str) -> Self {
        let mut p = Self::default();
        let mut lines = s.lines();
        if let Some(flags) = lines.next() {
            for (dst, b) in p.switches.iter_mut().zip(flags.bytes()) {
                if b == b'1' || b == b'0' {
                    *dst = b == b'1'
                }
            }
        }
        for line in lines.take(6 + TILES + crate::library::CAPACITY) {
            if let Some((name, path)) = line
                .strip_prefix("@quick\t")
                .and_then(|s| s.split_once('\t'))
            {
                p.add_favorite(Item::new(name, path, Kind::App, "Im Widget"));
                continue;
            }
            if let Some(s) = line.strip_prefix("@widget ") {
                let mut v = s.split_ascii_whitespace();
                if let (Some(i), Some(x), Some(y)) = (
                    v.next().and_then(|x| x.parse::<usize>().ok()),
                    v.next().and_then(|x| x.parse::<f32>().ok()),
                    v.next().and_then(|x| x.parse::<f32>().ok()),
                ) {
                    if i < TILES && x.is_finite() && y.is_finite() {
                        p.positions[i] = Some((x.clamp(0., 1.), y.clamp(0., 1.)))
                    }
                }
                continue;
            }
            if let Some((name, path)) = line.split_once('\t') {
                if p.pins.len() < 6
                    && !name.is_empty()
                    && (path.starts_with("shell:AppsFolder\\") || PathBuf::from(path).is_absolute())
                {
                    p.pins.push(Item::new(name, path, Kind::App, "App"));
                }
            }
        }
        p
    }
    pub fn read() -> Self {
        Self::file()
            .and_then(|f| fs::read_to_string(f).ok())
            .map(|s| Self::parse(&s))
            .unwrap_or_default()
    }
    pub fn favorite(&self, it: &Item) -> Option<usize> {
        self.favorites
            .iter()
            .position(|v| v.path.eq_ignore_ascii_case(&it.path))
    }
    pub fn add_favorite(&mut self, it: Item) -> bool {
        if self.favorites.len() >= crate::library::CAPACITY
            || it.name.trim().is_empty()
            || it.kind != Kind::App
            || !crate::library::supported(&it.path)
            || self.favorite(&it).is_some()
        {
            return false;
        }
        self.favorites.push(it);
        true
    }
    fn serialize(&self) -> String {
        let mut data: String = self
            .switches
            .iter()
            .map(|b| if *b { '1' } else { '0' })
            .collect();
        for p in &self.pins {
            data.push_str(&format!(
                "\n{}\t{}",
                p.name.replace(['\t', '\r', '\n'], " "),
                p.path
            ));
        }
        for (i, p) in self.positions.iter().enumerate() {
            if let Some((x, y)) = p {
                data.push_str(&format!("\n@widget {i} {x} {y}"))
            }
        }
        for item in &self.favorites {
            data.push_str(&format!(
                "\n@quick\t{}\t{}",
                item.name.replace(['\t', '\n', '\r'], " "),
                item.path
            ));
        }
        data
    }
    pub fn store(&self) -> std::io::Result<()> {
        let data = self.serialize();
        let f = Self::file().ok_or_else(|| std::io::Error::other("LOCALAPPDATA"))?;
        fs::create_dir_all(f.parent().unwrap())?;
        let temp = f.with_extension("tmp");
        fs::write(&temp, data)?;
        fs::rename(temp, f)
    }
}
#[derive(Default)]
pub struct Timer {
    pub until: Option<Instant>,
    pub left: u64,
    pub duration: u64,
}
impl Timer {
    pub fn set(&mut self, sec: u64) {
        self.duration = sec;
        self.left = sec;
        self.until = (sec > 0).then(|| Instant::now() + Duration::from_secs(sec))
    }
    pub fn pause(&mut self) {
        if self.until.take().is_none() && self.left > 0 {
            self.until = Some(Instant::now() + Duration::from_secs(self.left))
        }
    }
    pub fn tick(&mut self) -> bool {
        if let Some(t) = self.until {
            self.left = t
                .saturating_duration_since(Instant::now())
                .as_secs_f64()
                .ceil() as u64;
            if self.left == 0 {
                self.until = None;
                return true;
            }
        }
        false
    }
    pub fn label(&self) -> String {
        format!("{:02}:{:02}", self.left / 60, self.left % 60)
    }
}
pub const ROWS: usize = 6;
pub struct Startup {
    pub name: String,
    pub path: String,
    pub since: Instant,
}
impl Startup {
    pub const DURATION: f32 = 1.65;
    pub fn new(name: String, path: String) -> Self {
        Self {
            name,
            path,
            since: Instant::now(),
        }
    }
}
pub struct Model {
    pub category: Option<usize>,
    pub startup: Option<Startup>,
    pub controls: crate::controls::Snapshot,
    pub covered: bool,
    pub island: f32,
    pub moving: Option<usize>,
    pub guide: (Option<f32>, Option<f32>),
    pub usage: crate::claude::Usage,
    pub services: crate::services::Services,
    pub checking: bool,
    pub prefs: Prefs,
    pub dashboard: bool,
    /// Nur die bewusste Rückkehr zu Windows darf die Desktopfläche abschalten.
    pub replace: bool,
    pub tray_until: Option<Instant>,
    pub bar_inset: f32,
    pub ripple: Option<((f32, f32), Instant)>,
    pub graph_at: Instant,
    pub motion: crate::motion::Motion,
    pub focus_minutes: u64,
    pub card_page: usize,
    pub home: bool,
    pub collapsed: bool,
    pub page: Page,
    pub tab: usize,
    pub query: String,
    pub folder: String,
    pub items: Vec<Item>,
    pub results: Vec<Item>,
    pub windows: Vec<(Ident, Win)>,
    pub foreground: isize,
    pub icons: HashMap<String, Option<Bmp>>,
    pub selected: usize,
    pub scroll: usize,
    pub loading: bool,
    pub issue: String,
    pub now: Date,
    pub month: i32,
    pub timer: Timer,
    pub sys: Sys,
    pub art: Option<Bmp>,
    pub ram: Vec<f32>,
    pub cpu: Vec<f32>,
    pub toast: Option<(String, Instant)>,
    pub mouse: (f32, f32),
    pub reduce_motion: bool,
    pub high_contrast: bool,
    pub no_backdrop: bool,
    pub hooks: [bool; 9],
}
impl Model {
    pub fn new(sys: Sys) -> Self {
        Self {
            controls: Default::default(),
            category: None,
            startup: None,
            covered: false,
            island: 0.,
            moving: None,
            guide: (None, None),
            usage: Default::default(),
            services: Default::default(),
            checking: false,
            prefs: Prefs::default(),
            dashboard: true,
            replace: false,
            tray_until: None,
            bar_inset: 0.,
            ripple: None,
            graph_at: Instant::now(),
            motion: Default::default(),
            focus_minutes: 25,
            card_page: 0,
            home: true,
            collapsed: false,
            page: Page::None,
            tab: 0,
            query: String::new(),
            folder: String::new(),
            items: vec![],
            results: vec![],
            windows: vec![],
            foreground: 0,
            icons: HashMap::new(),
            selected: 0,
            scroll: 0,
            loading: true,
            issue: String::new(),
            now: Date::now(),
            month: 0,
            timer: Timer::default(),
            sys,
            art: None,
            ram: vec![],
            cpu: vec![],
            toast: None,
            mouse: (-500., -500.),
            reduce_motion: false,
            high_contrast: false,
            no_backdrop: false,
            hooks: [true; 9],
        }
    }
    pub fn wants_guard(&mut self, now: Instant) -> bool {
        if !self.replace || self.tray_until.is_some_and(|t| now >= t) {
            self.tray_until = None;
        }
        self.replace && self.tray_until.is_none()
    }
    pub fn dark(&self) -> bool {
        self.prefs.switches[0] || self.high_contrast
    }
    pub fn live_island(&self) -> bool {
        self.timer.left > 0 || self.sys.media.as_ref().is_some_and(|s| s.playing)
    }
    pub fn solid(&self) -> bool {
        self.prefs.switches[1] || self.high_contrast
    }
    pub fn still(&self) -> bool {
        self.prefs.switches[2] || self.reduce_motion
    }
    /// Die Leiste zeigt nur ganze Minuten. Ohne sichtbare Uhr genügt es,
    /// das Datum für das nächste Öffnen des Kalenders zu aktualisieren.
    pub fn update_clock(&mut self, time: Date) -> bool {
        let changed = self.now != time;
        self.now = time;
        changed && (self.home || self.replace || self.page == Page::Calendar)
    }
    pub fn notify(&mut self, s: &str) {
        self.toast = Some((s.into(), Instant::now() + Duration::from_secs(3)))
    }
    pub fn choose_focus(&mut self, direction: i32) {
        if self.timer.left == 0 {
            self.focus_minutes = (self.focus_minutes as i64 - 5 * i64::from(direction.signum()))
                .clamp(5, 120) as u64;
        }
    }
    pub fn show(&mut self, page: Page) {
        self.motion.origin = None;
        if !self.folder.is_empty() {
            self.loading = self.items.is_empty()
        }
        self.page = page;
        self.collapsed = false;
        self.tab = 0;
        self.category = None;
        if page != Page::None {
            self.startup = None;
        }
        self.month = 0;
        self.query.clear();
        self.folder.clear();
        self.scroll = 0;
        self.selected = 0;
        self.results.clear();
        self.issue.clear();
        self.refilter();
    }
    pub fn refilter(&mut self) {
        self.scroll = 0;
        self.selected = 0;
        match self.page {
            Page::Settings => {
                self.results = if self.tab == crate::settings::WINDOWS {
                    crate::settings::results(self.category, &self.query)
                } else {
                    vec![]
                }
            }
            Page::Library => {
                self.results = match self.tab {
                    2 => catalog::search(&self.prefs.favorites, &self.query, 1),
                    1 => catalog::search(&self.items, &self.query, 6),
                    _ => catalog::search(&self.items, &self.query, 1),
                }
            }
            Page::Search => self.results = catalog::search(&self.items, &self.query, self.tab),
            Page::Files if self.folder.is_empty() => {
                self.results = self
                    .items
                    .iter()
                    .filter(|i| i.detail == "Schnellzugriff")
                    .cloned()
                    .collect()
            }
            _ => {}
        }
    }
    pub fn card_scroll(&mut self, d: i32) {
        let max = self.prefs.favorites.len().saturating_sub(1) / crate::library::PAGE_SIZE;
        self.card_page = self.card_page.saturating_add_signed(d as isize).min(max);
    }
    pub fn count(&self) -> usize {
        if self.page == Page::Mixer {
            self.controls.channels.len()
        } else if matches!(self.page, Page::Wifi | Page::Bluetooth) {
            self.controls.rows.len()
        } else if self.page == Page::Windows {
            self.windows.len()
        } else {
            self.results.len()
        }
    }
    pub fn select(&mut self, delta: i32) {
        self.selected = self
            .selected
            .saturating_add_signed(delta as isize)
            .min(self.count().saturating_sub(1));
        self.scroll = self
            .scroll
            .clamp(self.selected.saturating_sub(ROWS - 1), self.selected)
            .min(self.count().saturating_sub(ROWS))
    }
    pub fn scroll(&mut self, delta: i32) {
        self.scroll = self
            .scroll
            .saturating_add_signed(delta as isize)
            .min(self.count().saturating_sub(ROWS));
        self.selected = self.selected.clamp(self.scroll, self.scroll + ROWS - 1);
    }
    pub fn media_action(&self, n: u8) -> Cmd {
        match n {
            0 => Cmd::Prev,
            1 => Cmd::Play,
            2 => Cmd::Next,
            _ => Cmd::Mute,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_bar_timeout_does_not_change_desktop_mode() {
        let mut m = Model::new(crate::system::initial());
        let t = Instant::now();
        m.replace = true;
        m.tray_until = Some(t + Duration::from_secs(15));
        assert!(!m.wants_guard(t));
        assert!(m.replace);
        assert!(m.wants_guard(t + Duration::from_secs(15)));
        assert!(m.replace && m.tray_until.is_none());
        m.replace = false;
        assert!(!m.wants_guard(t + Duration::from_secs(30)));
    }
    #[test]
    fn taskleistenuhr_im_leerlauf_und_um_mitternacht() {
        let mut m = Model::new(crate::system::initial());
        m.home = false;
        m.replace = true;
        m.now = Date {
            y: 2026,
            m: 12,
            d: 31,
            hh: 23,
            mm: 58,
        };
        assert!(!m.update_clock(m.now));
        assert!(m.update_clock(Date { mm: 59, ..m.now }));
        let midnight = Date {
            y: 2027,
            m: 1,
            d: 1,
            hh: 0,
            mm: 0,
        };
        assert!(m.update_clock(midnight));
        assert_eq!(m.now.time(), "00:00");
        assert!(!m.update_clock(midnight));
        m.replace = false;
        assert!(!m.update_clock(Date { mm: 1, ..midnight }));
        assert_eq!(m.now.mm, 1);
        m.page = Page::Calendar;
        assert!(m.update_clock(Date { mm: 2, ..midnight }));
    }
    #[test]
    fn scrollen_und_kuerzere_trefferliste() {
        let mut m = Model::new(crate::system::initial());
        m.results = vec![Item::new("A", "X", Kind::File, ""); 17];
        m.select(42);
        assert_eq!((m.scroll, m.selected), (11, 16));
        m.scroll(-6);
        assert_eq!((m.scroll, m.selected), (5, 10));
        m.results.truncate(3);
        m.select(0);
        assert_eq!((m.scroll, m.selected), (0, 2));
        m.results.clear();
        m.select(-1);
        assert_eq!((m.scroll, m.selected), (0, 0));
    }
    #[test]
    fn fokus_laeuft_einmal_ab() {
        let mut m = Model::new(crate::system::initial());
        m.timer.set(300);
        assert!(m.live_island());
        m.timer.until = Some(Instant::now() - Duration::from_secs(2));
        assert!(m.timer.tick());
        assert!(!m.timer.tick());
        assert!(!m.live_island());
    }
    #[test]
    fn focus_wheel_stops_at_bounds_and_does_not_change_running_timer() {
        let mut m = Model::new(crate::system::initial());
        for _ in 0..30 {
            m.choose_focus(-1)
        }
        assert_eq!(m.focus_minutes, 120);
        for _ in 0..30 {
            m.choose_focus(1)
        }
        assert_eq!(m.focus_minutes, 5);
        m.timer.set(300);
        m.choose_focus(-1);
        assert_eq!(m.focus_minutes, 5);
    }
    #[test]
    fn glass_without_windows_backdrop_respects_local_switch() {
        let mut m = Model::new(crate::system::initial());
        m.no_backdrop = true;
        assert!(!m.solid());
        m.prefs.switches[1] = true;
        assert!(m.solid());
    }
    #[test]
    fn systemvorgaben_bleiben_wirksam() {
        let mut m = Model::new(crate::system::initial());
        m.high_contrast = true;
        m.reduce_motion = true;
        assert!(m.dark() && m.solid() && m.still());
    }
    #[test]
    fn widgets_positionen_bleiben_im_bild() {
        let p=Prefs::parse("100100\n@widget 5 0.4 1.2\n@widget 2 -1 0.5\n@widget 99 0 0\n@widget 0 0 NaN\nEditor\tshell:AppsFolder\\editor");
        assert_eq!(p.positions[5], Some((0.4, 1.)));
        assert_eq!(p.positions[2], Some((0., 0.5)));
        assert!(p.positions[0].is_none());
        assert_eq!(p.pins.len(), 1);
    }
    #[test]
    fn library_roundtrip_limit_and_independent_dock() {
        let mut prefs = Prefs::parse("010101\n@widget 6 0.1 0.8\nEditor\tshell:AppsFolder\\editor");
        assert_eq!(prefs.favorites.len(), 0);
        for i in 0..crate::library::CAPACITY {
            let it = Item::new(
                &format!("Spiel {i}"),
                &format!(r"C:\Äpfel\Spiel {i}.exe"),
                Kind::App,
                "Datei",
            );
            assert!(prefs.add_favorite(it.clone()));
            assert!(!prefs.add_favorite(it));
        }
        assert!(!prefs.add_favorite(Item::new("Plus", r"C:\Plus.exe", Kind::App, "Datei")));
        let other = Prefs::parse(&prefs.serialize());
        assert_eq!(other.serialize(), prefs.serialize());
        assert_eq!(other.pins.len(), 1);
        assert_eq!(other.positions[6], Some((0.1, 0.8)));
        assert_eq!(other.favorites.len(), 32);
        assert!(Prefs::parse("111111\n@quick\tGame\thttps://example.org")
            .favorites
            .is_empty());
    }
    #[test]
    fn widget_pages_and_library_search() {
        let mut m = Model::new(crate::system::initial());
        for i in 0..9 {
            m.prefs.add_favorite(Item::new(
                &format!("Programm {i}"),
                &format!(r"C:\Spiel {i}.exe"),
                Kind::App,
                "Datei",
            ));
        }
        m.card_scroll(40);
        assert_eq!(m.card_page, 1);
        m.prefs.favorites.pop();
        m.card_scroll(0);
        assert_eq!(m.card_page, 0);
        m.items = vec![
            Item::new("Bild", r"C:\Bild.exe", Kind::App, "App"),
            Item::new("Garten", r"C:\Garten.url", Kind::App, "Epic Games"),
        ];
        m.show(Page::Library);
        assert_eq!(m.count(), 2);
        m.tab = 1;
        m.refilter();
        assert_eq!(m.count(), 1);
        m.tab = 2;
        m.query = "pr 5".into();
        m.refilter();
        assert_eq!(m.results[0].name, "Programm 5");
    }
    #[test]
    fn kalender() {
        let d = Date {
            y: 2027,
            m: 1,
            d: 1,
            hh: 9,
            mm: 4,
        };
        assert_eq!(d.weekday(), 4);
        assert_eq!(d.shift(-1).m, 12);
        assert_eq!(d.shift(-1).y, 2026);
        assert_eq!(d.shift(13).days(), 29);
        assert_eq!(Date { y: 2100, m: 2, ..d }.days(), 28);
        assert_eq!(d.time(), "09:04");
    }
    #[test]
    fn pause_und_reset() {
        let mut t = Timer::default();
        t.set(25 * 60);
        t.pause();
        assert_eq!(t.label(), "25:00");
        assert!(t.until.is_none());
        t.pause();
        assert!(t.until.is_some());
        t.set(0);
        assert!(!t.tick());
    }
    #[test]
    fn corner_preference_upgrades_old_settings() {
        assert!(Prefs::parse("100110\n").switches[6]);
        let mut old = Prefs::parse("1001100\n");
        assert!(!old.switches[6]);
        assert_eq!(old.switches[7..], [true, true, true]);
        old.switches[8] = false;
        assert_eq!(Prefs::parse(&old.serialize()).switches, old.switches);
    }
    #[test]
    fn zeilen_ignorieren() {
        let p =
            Prefs::parse("10\nUnvollständig\nfoo\thttps://test\nEditor\tshell:AppsFolder\\notepad");
        assert_eq!(p.pins.len(), 1);
        assert!(p.switches[0] && p.switches[3]);
    }
}
