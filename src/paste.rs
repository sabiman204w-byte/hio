use windows::Win32::Foundation::*;
/// Text aus der Zwischenablage.
pub fn paste() -> String {
    use windows::Win32::System::{DataExchange::*, Memory::*};
    unsafe {
        if OpenClipboard(None).is_err() {
            return String::new();
        }
        let s = GetClipboardData(13).ok().and_then(|h| {
            let m = HGLOBAL(h.0);
            let p = GlobalLock(m) as *const u16;
            if p.is_null() {
                return None;
            }
            let n = (0..GlobalSize(m) / 2)
                .take_while(|i| *p.add(*i) != 0)
                .count();
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            let _ = GlobalUnlock(m);
            Some(s)
        });
        let _ = CloseClipboard();
        s.unwrap_or_default()
    }
}
