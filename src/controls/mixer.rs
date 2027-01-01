//! Match an exact WASAPI session instance even when the process has multiple streams.
use super::Problem;
use windows::{
    core::*,
    Win32::{
        Foundation::CloseHandle,
        Media::Audio::*,
        System::{Com::CLSCTX_ALL, Threading::*},
    },
};

#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub percent: u8,
    pub muted: bool,
    pub active: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Adjustment {
    Volume(i8),
    Mute(bool),
}

fn label(pid: u32) -> String {
    if pid == 0 {
        return "Systemklänge".into();
    }
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut b = [0u16; 1024];
            let mut n = b.len() as u32;
            let result =
                QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
            let _ = CloseHandle(p);
            if result.is_ok() {
                let file = crate::apps::file_name(&String::from_utf16_lossy(&b[..n as usize]));
                return file.trim_end_matches(".exe").to_owned();
            }
        }
    }
    format!("App {pid}")
}
fn session(c: IAudioSessionControl) -> Result<(Channel, ISimpleAudioVolume)> {
    unsafe {
        let session: IAudioSessionControl2 = c.cast()?;
        let vol: ISimpleAudioVolume = c.cast()?;
        let id = session.GetSessionInstanceIdentifier()?;
        if id.is_null() {
            return Err(Error::empty());
        }
        let id = crate::apps::take(id).ok_or_else(Error::empty)?;
        let name = label(session.GetProcessId()?);
        let percent = (vol.GetMasterVolume()? * 100.).round() as u8;
        let muted = vol.GetMute()?.as_bool();
        let active = c.GetState()? == AudioSessionStateActive;
        Ok((
            Channel {
                id,
                name,
                percent,
                muted,
                active,
            },
            vol,
        ))
    }
}
pub fn sessions(edit: Option<(&str, &Adjustment)>) -> std::result::Result<Vec<Channel>, Problem> {
    const MISSING: &str = "Audiogerät nicht verfügbar";
    const FAILED: &str = "Änderung nicht übernommen";
    unsafe {
        let device = crate::system::endpoint().map_err(|_| MISSING)?;
        let manager: IAudioSessionManager2 =
            device.Activate(CLSCTX_ALL, None).map_err(|_| MISSING)?;
        let list = manager.GetSessionEnumerator().map_err(|_| MISSING)?;
        let mut rows = vec![];
        let mut found = edit.is_none();
        for i in 0..list.GetCount().map_err(|_| MISSING)? {
            let Ok(c) = list.GetSession(i) else { continue };
            if c.GetState().ok() == Some(AudioSessionStateExpired) {
                continue;
            }
            let Ok((mut entry, v)) = session(c) else {
                continue;
            };
            if let Some((_, action)) = edit.filter(|(id, _)| *id == entry.id) {
                match action {
                    Adjustment::Volume(d) => {
                        let value = (i16::from(entry.percent) + i16::from(*d)).clamp(0, 100);
                        v.SetMasterVolume(value as f32 / 100., std::ptr::null())
                            .map_err(|_| FAILED)?;
                        entry.percent =
                            (v.GetMasterVolume().map_err(|_| FAILED)? * 100.).round() as u8;
                    }
                    Adjustment::Mute(m) => {
                        v.SetMute(*m, std::ptr::null()).map_err(|_| FAILED)?;
                        entry.muted = v.GetMute().map_err(|_| FAILED)?.as_bool();
                    }
                }
                found = true
            }
            rows.push(entry)
        }
        rows.sort_by_key(|r| (!r.active, r.name.to_lowercase()));
        if !found {
            return Err("Wiedergabe beendet · neu laden");
        }
        Ok(rows)
    }
}
