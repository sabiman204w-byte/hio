//! Lokaler Bildtakt mit absoluten Terminen. Keine globale Änderung der
//! Windows-Timerauflösung und keine aktive Warteschleife im Leerlauf.
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE, HWND},
    Graphics::{Dwm::*, Gdi::*},
    System::Threading::*,
    UI::WindowsAndMessaging::*,
};

fn period() -> Duration {
    unsafe {
        let mut info = DWM_TIMING_INFO {
            cbSize: size_of::<DWM_TIMING_INFO>() as u32,
            ..Default::default()
        };
        if DwmGetCompositionTimingInfo(HWND::default(), &mut info).is_ok() {
            let r = info.rateRefresh;
            let hz = r.uiNumerator as f64 / r.uiDenominator as f64;
            if (24.0..=600.0).contains(&hz) {
                return Duration::from_secs_f64(1.0 / hz.min(240.0));
            }
        }
        let mut mode = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        if EnumDisplaySettingsW(None, ENUM_CURRENT_SETTINGS, &mut mode).as_bool()
            && mode.dmDisplayFrequency >= 24
        {
            return Duration::from_secs_f64(1. / mode.dmDisplayFrequency.min(240) as f64);
        }
    }
    Duration::from_secs_f64(1. / 60.)
}

pub struct Clock {
    timer: Option<HANDLE>,
    next: Instant,
    last: Option<Instant>,
    period: Duration,
    armed: Option<Instant>,
}
impl Default for Clock {
    fn default() -> Self {
        Self::new()
    }
}
impl Clock {
    pub fn new() -> Self {
        let timer = unsafe {
            CreateWaitableTimerExW(
                None,
                None,
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )
            .or_else(|_| CreateWaitableTimerExW(None, None, 0, TIMER_ALL_ACCESS.0))
            .ok()
        };
        Self {
            timer,
            period: period(),
            next: Instant::now(),
            last: None,
            armed: None,
        }
    }
    pub fn refresh(&mut self) {
        self.period = period();
        self.next = Instant::now();
        self.last = None;
    }
    pub fn hz(&self) -> f64 {
        1.0 / self.period.as_secs_f64()
    }
    pub fn due(&self) -> bool {
        Instant::now() >= self.next
    }
    pub fn step(&mut self) -> f32 {
        self.advance(Instant::now())
    }
    fn advance(&mut self, now: Instant) -> f32 {
        let dt = self
            .last
            .map(|t| now.saturating_duration_since(t))
            .unwrap_or(self.period);
        self.last = Some(now);
        // Kleine Verspätungen nicht über alle folgenden Bilder aufsummieren.
        // Nach Aussetzern keinen Stapel verpasster Bilder nachzeichnen.
        self.next =
            if now.saturating_duration_since(self.next) > self.period * 3 / 4 || now < self.next {
                now + self.period
            } else {
                self.next + self.period
            };
        if dt > self.period * 4 {
            self.period
        } else {
            dt.min(Duration::from_millis(42))
        }
        .as_secs_f32()
    }
    pub fn wait(&mut self) {
        let delay = self.next.saturating_duration_since(Instant::now());
        if delay.is_zero() {
            return;
        }
        let ms = delay.as_micros().div_ceil(1000).max(1) as u32;
        unsafe {
            if let Some(h) = self.timer {
                let due = -(delay.as_nanos().div_ceil(100) as i64);
                if self.armed == Some(self.next)
                    || SetWaitableTimer(h, &due, 0, None, None, false).is_ok()
                {
                    self.armed = Some(self.next);
                    let event = MsgWaitForMultipleObjectsEx(
                        Some(&[h]),
                        ms + 5,
                        QS_ALLINPUT,
                        MWMO_INPUTAVAILABLE,
                    );
                    if event == windows::Win32::Foundation::WAIT_OBJECT_0 {
                        self.armed = None;
                    }
                    return;
                }
            }
            MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
}
impl Drop for Clock {
    fn drop(&mut self) {
        if let Some(h) = self.timer.take() {
            unsafe {
                let _ = CloseHandle(h);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_deadlines_and_idle_restart() {
        let mut c = Clock::new();
        let start = Instant::now();
        c.next = start;
        c.period = Duration::from_millis(10);
        c.advance(start);
        c.advance(start + Duration::from_millis(12));
        assert_eq!(c.next, start + Duration::from_millis(20));
        let wake = start + Duration::from_secs(2);
        assert_eq!(c.advance(wake), 0.010);
        assert_eq!(c.next, wake + c.period);
    }
}
