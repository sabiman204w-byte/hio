//! Windows owns every profile and credential. No password is read or persisted.
use super::{Connection, Entry, Problem};
use std::ptr::{addr_of, null_mut};
use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Win32::{Foundation::HANDLE, NetworkManagement::WiFi::*};

struct Session(HANDLE);
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            WlanCloseHandle(self.0, None);
        }
    }
}
struct Block<T>(*mut T);
impl<T> Drop for Block<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WlanFreeMemory(self.0.cast()) }
        }
    }
}

fn name(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|u| *u == 0).unwrap_or(b.len())])
}
const UNAVAILABLE: &str = "WLAN-Dienst nicht verfügbar";
impl Session {
    fn open() -> Result<Self, Problem> {
        let mut h = HANDLE::default();
        if unsafe { WlanOpenHandle(2, None, &mut 0, &mut h) } != 0 {
            return Err(UNAVAILABLE);
        }
        Ok(Self(h))
    }
    fn adapter(&self) -> Result<(GUID, bool), Problem> {
        unsafe {
            let mut list = Block(null_mut());
            if WlanEnumInterfaces(self.0, None, &mut list.0) != 0 || list.0.is_null() {
                return Err(UNAVAILABLE);
            }
            let p = list.0;
            let items = std::slice::from_raw_parts(
                addr_of!((*p).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>(),
                (*p).dwNumberOfItems as usize,
            );
            let connected = |i: &WLAN_INTERFACE_INFO| i.isState == wlan_interface_state_connected;
            let a = items
                .iter()
                .find(|i| connected(i))
                .or_else(|| items.first())
                .ok_or("Kein WLAN-Adapter")?;
            Ok((a.InterfaceGuid, connected(a)))
        }
    }
    fn saved(&self, id: GUID, online: bool) -> Result<Vec<Entry>, Problem> {
        let mut rows = vec![];
        if online {
            rows.push(Entry::wifi("Aktuelles WLAN".into(), id, None, true, None));
        }
        unsafe {
            let mut list = Block(null_mut());
            if WlanGetProfileList(self.0, &id, None, &mut list.0) != 0 || list.0.is_null() {
                return Err("WLAN-Zugriff fehlt");
            }
            let p = list.0;
            for profile in std::slice::from_raw_parts(
                addr_of!((*p).ProfileInfo).cast::<WLAN_PROFILE_INFO>(),
                (*p).dwNumberOfItems as usize,
            ) {
                let n = name(&profile.strProfileName);
                if !n.is_empty() {
                    rows.push(Entry::wifi(n.clone(), id, Some(n), false, None))
                }
            }
        }
        Ok(rows)
    }
    fn networks(&self, id: GUID, online: bool) -> Result<(Vec<Entry>, bool), Problem> {
        unsafe {
            let mut list = Block(null_mut());
            let err = WlanGetAvailableNetworkList(self.0, &id, 0, None, &mut list.0);
            if err == 5 {
                return self.saved(id, online).map(|v| (v, true));
            }
            if err != 0 || list.0.is_null() {
                return Err("Netze konnten nicht geladen werden");
            }
            let p = list.0;
            let mut rows = vec![];
            for n in std::slice::from_raw_parts(
                addr_of!((*p).Network).cast::<WLAN_AVAILABLE_NETWORK>(),
                (*p).dwNumberOfItems as usize,
            ) {
                let ssid = &n.dot11Ssid;
                let Some(b) = ssid.ucSSID.get(..ssid.uSSIDLength as usize) else {
                    continue;
                };
                let title = String::from_utf8_lossy(b).replace(char::is_control, "");
                if title.is_empty() {
                    continue;
                }
                let profile = name(&n.strProfileName);
                let current = n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0;
                let profile =
                    (!profile.is_empty() && n.bNetworkConnectable.as_bool()).then_some(profile);
                rows.push(Entry::wifi(
                    title,
                    id,
                    profile,
                    current,
                    Some(n.wlanSignalQuality.min(100)),
                ))
            }
            rows.sort_by_key(|r| {
                (
                    !r.connected,
                    !matches!(r.action, Connection::Network(_, _)),
                    std::cmp::Reverse(r.signal),
                )
            });
            Ok((rows, false))
        }
    }
}

pub fn online() -> Option<bool> {
    Some(Session::open().ok()?.adapter().ok()?.1)
}

pub fn read() -> Result<(Vec<Entry>, bool), Problem> {
    let s = Session::open()?;
    let (id, online) = s.adapter()?;
    s.networks(id, online)
}

pub fn change(id: GUID, profile: Option<&str>) -> Result<(), Problem> {
    let s = Session::open()?;
    let (live, online) = s.adapter()?;
    if id != live {
        return Err("Adapter gewechselt · neu laden");
    }
    let result = if let Some(profile) = profile {
        let wide = HSTRING::from(profile);
        let params = WLAN_CONNECTION_PARAMETERS {
            wlanConnectionMode: wlan_connection_mode_profile,
            strProfile: PCWSTR(wide.as_ptr()),
            dot11BssType: dot11_BSS_type_any,
            ..Default::default()
        };
        unsafe { WlanConnect(s.0, &id, &params, None) }
    } else {
        if !online {
            return Ok(());
        }
        unsafe { WlanDisconnect(s.0, &id, None) }
    };
    if result != 0 {
        return Err("Windows hat die Anfrage abgelehnt");
    }
    // WlanConnect only queues the request. Never assume that association succeeded.
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(350));
        let (_, now) = s.adapter()?;
        if profile.is_none() && !now {
            return Ok(());
        }
        if let Some(target) = profile.filter(|_| now) {
            let (list, limited) = s.networks(id, now)?;
            if limited {
                return Err("Angefragt · Profil nicht überprüfbar");
            }
            if list
                .iter()
                .any(|e| e.connected && e.profile.as_deref() == Some(target))
            {
                return Ok(());
            }
        }
    }
    Err("Verbindung nicht bestätigt")
}
