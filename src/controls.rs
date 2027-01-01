//! Requests are serialized. Only explicit user actions can request radio access,
//! scan for new Bluetooth devices, pair, or change system state.
mod bluetooth;
pub mod mixer;
mod quiet;
mod wifi;
use crate::state::Page;
use std::{
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};
use windows::core::GUID;
use windows::Devices::Radios::*;
use windows::Win32::System::Com::*;

type Problem = &'static str;
#[derive(Clone, Debug, PartialEq)]
pub enum Connection {
    Network(GUID, String),
    Disconnect(GUID),
    Pair(String),
    Manage,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub connected: bool,
    pub action: Connection,
    profile: Option<String>,
    pub signal: Option<u32>,
}
impl Entry {
    fn wifi(
        name: String,
        id: GUID,
        profile: Option<String>,
        connected: bool,
        signal: Option<u32>,
    ) -> Self {
        let action = if connected {
            Connection::Disconnect(id)
        } else if let Some(s) = &profile {
            Connection::Network(id, s.clone())
        } else {
            Connection::Manage
        };
        Self {
            name,
            connected,
            action,
            profile,
            signal,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    Wifi,
    Bluetooth,
    Quiet,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Read,
    Discover,
    Mix(String, mixer::Adjustment),
    Set(Switch, bool),
    Use(Connection),
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub quiet: Option<bool>,
    pub connected: Option<bool>,
    pub limited: bool,
    pub nearby: bool,
    pub rows: Vec<Entry>,
    pub channels: Vec<mixer::Channel>,
    pub source: Page,
    pub busy: bool,
    pub message: Problem,
}
impl Snapshot {
    pub fn enabled(&self, k: Switch) -> Option<bool> {
        match k {
            Switch::Wifi => self.wifi,
            Switch::Bluetooth => self.bluetooth,
            Switch::Quiet => self.quiet,
        }
    }
    pub fn sample(page: Page) -> Self {
        let mut s = Self {
            wifi: Some(true),
            bluetooth: Some(true),
            quiet: Some(true),
            connected: Some(true),
            source: page,
            ..Self::default()
        };
        if page == Page::Mixer {
            s.channels = ["Musik", "Browser", "Systemklänge"]
                .into_iter()
                .enumerate()
                .map(|(i, name)| mixer::Channel {
                    id: i.to_string(),
                    name: name.into(),
                    percent: [72, 40, 28][i],
                    active: i == 0,
                    muted: i == 1,
                })
                .collect()
        } else if page == Page::Wifi {
            s.rows = ["Studio", "Atelier", "Gäste", "Terrasse"]
                .into_iter()
                .enumerate()
                .map(|(i, n)| {
                    Entry::wifi(
                        n.into(),
                        GUID::zeroed(),
                        (i < 2).then(|| n.into()),
                        i == 0,
                        Some(97 - i as u32 * 12),
                    )
                })
                .collect();
        } else if page == Page::Bluetooth {
            s.rows = ["Kopfhörer", "Tastatur", "Controller"]
                .into_iter()
                .enumerate()
                .map(|(i, n)| Entry {
                    name: n.into(),
                    connected: i < 2,
                    action: Connection::Manage,
                    profile: None,
                    signal: None,
                })
                .collect()
        }
        s
    }
}

fn radio(k: Switch) -> Option<Radio> {
    let kind = match k {
        Switch::Bluetooth => RadioKind::Bluetooth,
        Switch::Wifi => RadioKind::WiFi,
        Switch::Quiet => return None,
    };
    let devices = Radio::GetRadiosAsync().ok()?.join().ok()?;
    (0..devices.Size().ok()?)
        .filter_map(|i| devices.GetAt(i).ok())
        .find(|r| r.Kind().ok() == Some(kind))
}
fn state(k: Switch) -> Option<bool> {
    match radio(k)?.State().ok()? {
        RadioState::On => Some(true),
        RadioState::Off => Some(false),
        _ => None,
    }
}

fn change(k: Switch, on: bool) -> Result<(), Problem> {
    if k == Switch::Quiet {
        return quiet::set(on);
    }
    let err = "Funkzugriff verweigert";
    let r = radio(k).ok_or("Kein Funkadapter")?;
    let target = if on { RadioState::On } else { RadioState::Off };
    let result = r
        .SetStateAsync(target)
        .and_then(|op| op.join())
        .map_err(|_| err)?;
    if result != RadioAccessStatus::Allowed {
        return Err(err);
    }
    for _ in 0..15 {
        if r.State().ok() == Some(target) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100))
    }
    Err("Schaltvorgang nicht bestätigt")
}

fn read(page: Page, nearby: bool) -> Snapshot {
    let mut s = Snapshot {
        wifi: state(Switch::Wifi),
        bluetooth: state(Switch::Bluetooth),
        quiet: quiet::read(),
        connected: wifi::online(),
        source: page,
        nearby,
        ..Default::default()
    };
    if page == Page::Wifi && s.wifi != Some(false) {
        match wifi::read() {
            Ok((v, limited)) => {
                s.rows = v;
                s.limited = limited
            }
            Err(e) => s.message = e,
        }
    } else if page == Page::Bluetooth && s.bluetooth != Some(false) {
        match bluetooth::read(nearby) {
            Ok(v) => s.rows = v,
            Err(e) => s.message = e,
        }
    }
    s
}
pub fn panel(p: Page) -> bool {
    matches!(p, Page::Center | Page::Wifi | Page::Bluetooth | Page::Mixer)
}

#[derive(Default)]
pub struct Manager {
    pending: Option<Receiver<Snapshot>>,
    changing: bool,
    pub wake: isize,
    last: Option<Instant>,
}
impl Manager {
    pub fn request(&mut self, page: Page, action: Action, s: &mut Snapshot) {
        if !panel(page) {
            return;
        }
        let explicit = action != Action::Read;
        // A refresh may be superseded, a state-changing operation may not.
        if self.pending.is_some() && (self.changing || !explicit) {
            return;
        }
        self.changing = matches!(action, Action::Set(..) | Action::Mix(..) | Action::Use(..));
        let (tx, rx) = mpsc::channel();
        // Windows requires RequestAccessAsync to be called on the UI thread.
        let access = matches!(action, Action::Set(Switch::Wifi | Switch::Bluetooth, _))
            .then(Radio::RequestAccessAsync);
        let wake = self.wake;
        let nearby = action == Action::Discover;
        s.message = "";
        s.busy = explicit || page != s.source || s.rows.is_empty() && page != Page::Center;
        self.pending = Some(rx);
        self.last = Some(Instant::now());
        let _ = thread::Builder::new()
            .name("luma-controls".into())
            .spawn(move || unsafe {
                if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                    return;
                }
                if page == Page::Mixer {
                    let edit = match &action {
                        Action::Mix(id, op) => Some((id.as_str(), op)),
                        _ => None,
                    };
                    let mut next = Snapshot {
                        source: page,
                        ..Default::default()
                    };
                    match mixer::sessions(edit) {
                        Ok(v) => next.channels = v,
                        Err(e) => next.message = e,
                    }
                    if tx.send(next).is_ok() && wake != 0 {
                        use windows::Win32::{
                            Foundation::{LPARAM, WPARAM},
                            UI::WindowsAndMessaging::{PostMessageW, WM_NULL},
                        };
                        let _ = PostMessageW(
                            Some(crate::apps::hw(wake)),
                            WM_NULL,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                    CoUninitialize();
                    return;
                }
                let result = match action {
                    Action::Set(kind, on) => {
                        if access.is_some_and(|op| {
                            op.and_then(|v| v.join()).ok() != Some(RadioAccessStatus::Allowed)
                        }) {
                            Err("Windows erlaubt keinen Funkzugriff")
                        } else {
                            change(kind, on)
                        }
                    }
                    Action::Use(Connection::Network(id, profile)) => {
                        wifi::change(id, Some(&profile))
                    }
                    Action::Use(Connection::Disconnect(id)) => wifi::change(id, None),
                    Action::Use(Connection::Pair(ref id)) => bluetooth::pair(id),
                    _ => Ok(()),
                };
                let mut next = read(page, nearby);
                if let Err(e) = result {
                    next.message = e
                }
                if tx.send(next).is_ok() && wake != 0 {
                    use windows::Win32::{
                        Foundation::{LPARAM, WPARAM},
                        UI::WindowsAndMessaging::{PostMessageW, WM_NULL},
                    };
                    let _ =
                        PostMessageW(Some(crate::apps::hw(wake)), WM_NULL, WPARAM(0), LPARAM(0));
                }
                CoUninitialize();
            });
    }
    pub fn tick(&mut self, page: Page, s: &mut Snapshot) -> bool {
        let mut dirty = false;
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(next) => {
                    dirty = *s != next;
                    *s = next;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    s.busy = false;
                    s.message = "Abfrage fehlgeschlagen";
                    s.source = page;
                    dirty = true
                }
                Err(mpsc::TryRecvError::Empty)
                    if !self.changing
                        && self
                            .last
                            .is_some_and(|t| t.elapsed() > Duration::from_secs(30)) =>
                {
                    *s = Snapshot {
                        source: page,
                        message: "Zeitüberschreitung · erneut laden",
                        ..Default::default()
                    };
                    dirty = true;
                }
                Err(mpsc::TryRecvError::Empty) => return false,
            }
            self.pending = None;
            self.last = Some(Instant::now())
        }
        if panel(page)
            && (page != s.source
                || (matches!(page, Page::Center | Page::Mixer)
                    && self
                        .last
                        .is_none_or(|t| t.elapsed() > Duration::from_secs(6))))
        {
            self.request(page, Action::Read, s);
            dirty = true
        }
        dirty
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_only_controls() {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() }
        let s = read(Page::Center, false);
        println!(
            "audio sessions={:?}",
            mixer::sessions(None).map(|v| v.len())
        );
        println!(
            "radio wifi={:?} connected={:?} bluetooth={:?} quiet={:?}",
            s.wifi, s.connected, s.bluetooth, s.quiet
        );
        if s.bluetooth == Some(true) {
            let rows = bluetooth::read(false).unwrap();
            println!(
                "paired endpoints={} active={}",
                rows.len(),
                rows.iter().filter(|e| e.connected).count()
            );
        }
        unsafe { CoUninitialize() }
    }
    #[test]
    fn wifi_only_reuses_saved_profiles() {
        let s = Snapshot::sample(Page::Wifi);
        assert!(matches!(s.rows[0].action, Connection::Disconnect(_)));
        assert!(matches!(s.rows[1].action, Connection::Network(..)));
        assert_eq!(s.rows[2].action, Connection::Manage);
    }
}
