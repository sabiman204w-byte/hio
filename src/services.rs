//! Zwei getrennte HTTPS-Abfragen. Keine Anmeldedaten, Cookies oder Weiterleitungen.
use crate::claude;
use std::{
    ffi::c_void,
    ptr::null_mut,
    sync::mpsc::{self, Receiver, SyncSender},
    time::{Duration, Instant},
};
use windows::{core::*, Win32::Networking::WinHttp::*};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Services {
    pub host: String,
    pub gateway: String,
    pub ok: Option<bool>,
    pub code: String,
    pub api: String,
    pub at: u64,
}
fn address(url: &str) -> Option<(&str, u16)> {
    let base = url
        .strip_prefix("https://")?
        .split(['/', '?', '#'])
        .next()?;
    let (host, port) = match base.split_once(':') {
        Some((host, port)) => (host, port.parse::<u16>().ok()?),
        None => (base, 443),
    };
    (port > 0
        && host.len() <= 253
        && host.split('.').all(|s| {
            !s.is_empty()
                && s.len() <= 63
                && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        }))
    .then_some((host, port))
}
struct Handle(*mut c_void);
impl Handle {
    fn new(h: *mut c_void) -> Result<Self> {
        if h.is_null() {
            Err(Error::from_thread())
        } else {
            Ok(Self(h))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}
fn request(host: &str, port: u16, status: bool) -> Result<(u32, Vec<u8>)> {
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("Luma/0.2"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            None,
            None,
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 3500, 3500, 3500, 4500)?;
        let conn = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
        let (verb, path) = if status {
            (w!("GET"), w!("/api/v2/summary.json"))
        } else {
            (w!("HEAD"), w!("/"))
        };
        let req = Handle::new(WinHttpOpenRequest(
            conn.0,
            verb,
            path,
            None,
            None,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let flags =
            WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES;
        WinHttpSetOption(
            Some(req.0),
            WINHTTP_OPTION_DISABLE_FEATURE,
            Some(&flags.to_ne_bytes()),
        )?;
        WinHttpSendRequest(req.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(req.0, null_mut())?;
        let mut code = 0u32;
        let mut size = 4;
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            None,
            Some((&mut code as *mut u32).cast()),
            &mut size,
            null_mut(),
        )?;
        let mut body = Vec::new();
        if status && code == 200 {
            let since = Instant::now();
            let mut buf = [0u8; 8192];
            loop {
                let mut n = 0;
                WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n)?;
                if n == 0 {
                    break;
                }
                if body.len() + n as usize > 1024 * 1024 || since.elapsed() > Duration::from_secs(8)
                {
                    return Err(Error::empty());
                }
                body.extend_from_slice(&buf[..n as usize])
            }
        }
        Ok((code, body))
    }
}
fn reason(e: Error) -> &'static str {
    match (e.code().0 as u32) & 0xffff {
        ERROR_WINHTTP_TIMEOUT => "Zeitüberschreitung",
        ERROR_WINHTTP_CANNOT_CONNECT => "Keine Verbindung",
        ERROR_WINHTTP_NAME_NOT_RESOLVED => "DNS-Fehler",
        ERROR_WINHTTP_SECURE_CHANNEL_ERROR
        | ERROR_WINHTTP_SECURE_FAILURE
        | ERROR_WINHTTP_SECURE_CERT_CN_INVALID
        | ERROR_WINHTTP_SECURE_CERT_DATE_INVALID
        | ERROR_WINHTTP_SECURE_INVALID_CA
        | ERROR_WINHTTP_SECURE_INVALID_CERT => "TLS-Fehler",
        _ => "Verbindungsfehler",
    }
}
fn components(data: &[u8]) -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_slice(data).ok()?;
    let components = v["components"].as_array()?;
    let find = |name: &str| {
        let s = components.iter().find(|c| {
            c["name"].as_str().is_some_and(|s| {
                s == name
                    || s.strip_prefix(name)
                        .is_some_and(|rest| rest.starts_with(" ("))
            })
        });
        match s.and_then(|c| c["status"].as_str()) {
            Some("operational") => "Betriebsbereit",
            Some("under_maintenance") => "Wartung",
            Some("degraded_performance") => "Eingeschränkt",
            Some("partial_outage") => "Teilausfall",
            Some("major_outage") => "Ausfall",
            _ => "Unbekannt",
        }
        .to_owned()
    };
    Some((find("Claude Code"), find("Claude API")))
}
fn gateway() -> (String, String, Option<bool>) {
    let config = claude::server().unwrap_or_default();
    let Some((host, port)) = address(&config) else {
        return ("Konfiguration".into(), "HTTPS-Adresse fehlt".into(), None);
    };
    let start = Instant::now();
    let (msg, ok) = match request(host, port, false) {
        Ok((code, _)) => {
            let time = start.elapsed().as_millis();
            if (200..300).contains(&code) {
                (format!("Erreichbar · {time} ms"), Some(true))
            } else {
                (
                    format!("HTTP {code} · {time} ms"),
                    if code >= 500 { Some(false) } else { None },
                )
            }
        }
        Err(e) => (reason(e).to_owned(), Some(false)),
    };
    (host.into(), msg, ok)
}
pub fn probe() -> Services {
    let job = std::thread::spawn(gateway);
    let status = match request("status.claude.com", 443, true) {
        Ok((200, data)) => components(&data),
        _ => None,
    };
    let (code, api) = status.unwrap_or_else(|| ("Nicht abrufbar".into(), "Nicht abrufbar".into()));
    let (host, gateway, ok) = job.join().unwrap_or_default();
    Services {
        host,
        gateway,
        ok,
        code,
        api,
        at: claude::now(),
    }
}
pub struct Watch {
    pub refresh: SyncSender<()>,
    pub reports: Receiver<Services>,
}
pub fn watch() -> Watch {
    let (tx, reports) = mpsc::channel();
    let (refresh, events) = mpsc::sync_channel(1);
    std::thread::spawn(move || loop {
        if tx.send(probe()).is_err() {
            break;
        }
        if events.recv_timeout(Duration::from_secs(180))
            == Err(mpsc::RecvTimeoutError::Disconnected)
        {
            break;
        }
    });
    Watch { refresh, reports }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ziel_ohne_pfad_und_ohne_zugangsdaten() {
        assert_eq!(
            address("https://test.example:443/a?secret=123"),
            Some(("test.example", 443))
        );
        for url in [
            "http://localhost",
            "https://name:key@host",
            "https://bad host",
            "file://test",
            "https://:443",
        ] {
            assert_eq!(address(url), None)
        }
    }
    #[test]
    fn einzelstatus_statt_gesamtstatus() {
        let b=br#"{"components":[{"name":"Claude API (api.anthropic.com)","status":"partial_outage"},{"name":"Claude Code","status":"operational"}]}"#;
        assert_eq!(
            components(b),
            Some(("Betriebsbereit".into(), "Teilausfall".into()))
        );
        assert!(components(b"html").is_none())
    }
}
