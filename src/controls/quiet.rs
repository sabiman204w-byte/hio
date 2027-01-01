//! Optional Windows QuietHours COM contract. The selected profile is distinct
//! from automatic rules. Reject unknown profiles and unsupported builds.
use windows::core::{IUnknown, IUnknown_Vtbl, GUID, HRESULT, HSTRING, PCWSTR, PWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER};

#[windows_core::interface("6bff4732-81ec-4ffb-ae67-b6c1bc29631f")]
unsafe trait IQuietHoursSettings: IUnknown {
    unsafe fn selected(&self, out: *mut PWSTR) -> HRESULT;
    unsafe fn select_profile(&self, id: PCWSTR) -> HRESULT;
}
const CLASS: GUID = GUID::from_u128(0xf53321fa_34f8_4b7f_b9a3_361877cb94cf);
const OFF: &str = "Microsoft.QuietHoursProfile.Unrestricted";
const ON: &str = "Microsoft.QuietHoursProfile.PriorityOnly";
const ALARMS: &str = "Microsoft.QuietHoursProfile.AlarmsOnly";

fn settings() -> Option<IQuietHoursSettings> {
    unsafe { CoCreateInstance(&CLASS, None, CLSCTX_LOCAL_SERVER).ok() }
}
pub fn read() -> Option<bool> {
    let obj = settings()?;
    let mut value = PWSTR::null();
    unsafe {
        obj.selected(&mut value).ok().ok()?;
        if value.is_null() {
            return None;
        }
        match crate::apps::take(value)?.as_str() {
            ON | ALARMS => Some(true),
            OFF => Some(false),
            _ => None,
        }
    }
}
pub fn set(on: bool) -> Result<(), super::Problem> {
    let err = "Profil nicht verfügbar";
    if read().ok_or(err)? == on {
        return Ok(());
    }
    let id = HSTRING::from(if on { ON } else { OFF });
    unsafe {
        settings()
            .ok_or(err)?
            .select_profile(PCWSTR(id.as_ptr()))
            .ok()
            .map_err(|_| err)?
    }
    if read() == Some(on) {
        Ok(())
    } else {
        Err("Profil nicht bestätigt")
    }
}
