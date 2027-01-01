//! Hintergrund-Arbeit: Lautstärke, Musik, Auslastung, Netzwerk.
use crate::apps::{main_color, Pixels};
use crate::gfx::C;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Media::Control::*;
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::GetSystemTimes;
use windows::Win32::UI::Shell::SHCreateMemStream;

pub enum Cmd {
    Volume(f32),
    Mute,
    Play,
    Next,
    Prev,
}

#[derive(Clone)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub pos: f64,
    pub dur: f64,
    pub at: Instant,
    pub art: Option<Arc<Pixels>>,
    pub color: Option<C>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Net {
    Off,
    Lan,
    Wifi,
}

#[derive(Clone)]
pub struct Sys {
    pub cpu: f32,
    pub ram: f32,
    pub ram_gb: (f32, f32),
    pub down: f64,
    pub up: f64,
    pub net: Net,
    pub device: String,
    pub vol: f32,
    pub muted: bool,
    pub media: Option<Media>,
    /// Zählt bei jeder Änderung hoch.
    pub rev: u64,
    /// Zählt bei jeder neuen Messung (einmal pro Sekunde).
    pub tick: u64,
}

pub struct Shared {
    pub sys: Mutex<Sys>,
}

pub fn initial() -> Sys {
    Sys {
        cpu: 0.0,
        ram: 0.0,
        ram_gb: (0.0, 0.0),
        down: 0.0,
        up: 0.0,
        net: Net::Off,
        device: String::new(),
        vol: 0.5,
        muted: false,
        media: None,
        rev: 0,
        tick: 0,
    }
}
pub fn start() -> (Arc<Shared>, Sender<Cmd>) {
    let s = Arc::new(Shared {
        sys: Mutex::new(initial()),
    });
    let (tx, rx) = std::sync::mpsc::channel();
    let a = s.clone();
    std::thread::spawn(move || worker(a, rx));
    (s, tx)
}

pub fn endpoint() -> Result<IMMDevice> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        e.GetDefaultAudioEndpoint(eRender, eConsole)
    }
}

fn worker(s: Arc<Shared>, rx: Receiver<Cmd>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .and_then(|o| o.join())
        .ok();
    let mut vol: Option<IAudioEndpointVolume> = None;
    let mut vol_at = Instant::now() - Duration::from_secs(60);
    let mut slow = Instant::now() - Duration::from_secs(60);
    let mut last_cpu = cpu_times();
    let mut last_net = (0u64, 0u64, Instant::now());
    let mut art_for = String::new();
    let mut art: (Option<Arc<Pixels>>, Option<C>) = (None, None);
    let mut art_tries = 0;
    let mut last_media = Instant::now() - Duration::from_secs(5);
    let mut first = true;
    let mut cached_media: Option<Media> = None;
    loop {
        let cmd = rx.recv_timeout(if std::mem::take(&mut first) {
            Duration::ZERO
        } else {
            Duration::from_millis(900)
        });
        if let Err(std::sync::mpsc::RecvTimeoutError::Disconnected) = cmd {
            return;
        }
        // Das Standardgerät kann wechseln, z. B. beim Einstecken eines Headsets.
        if vol_at.elapsed() > Duration::from_secs(3) {
            let device = endpoint().ok();
            let name = device.as_ref().and_then(|d| unsafe {
                let store=d.OpenPropertyStore(STGM_READ).ok()?;
                Some(store.GetValue(&windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName).ok()?.to_string())
            }).unwrap_or_default();
            s.sys.lock().unwrap().device = name;
            vol = device.and_then(|d| unsafe { d.Activate(CLSCTX_ALL, None).ok() });
            vol_at = Instant::now();
        }
        let sess = mgr.as_ref().and_then(|m| m.GetCurrentSession().ok());
        let media_request = matches!(cmd, Ok(Cmd::Play | Cmd::Next | Cmd::Prev));
        if let Ok(c) = cmd {
            unsafe {
                match (c, &vol, &sess) {
                    (Cmd::Volume(v), Some(e), _) => {
                        let _ = e.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null());
                        if v > 0.0 {
                            let _ = e.SetMute(false, std::ptr::null());
                        }
                    }
                    (Cmd::Mute, Some(e), _) => {
                        let m = e.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                        let _ = e.SetMute(!m, std::ptr::null());
                    }
                    (Cmd::Play, _, Some(m)) => {
                        let _ = m.TryTogglePlayPauseAsync().and_then(|o| o.join());
                    }
                    (Cmd::Next, _, Some(m)) => {
                        let _ = m.TrySkipNextAsync().and_then(|o| o.join());
                    }
                    (Cmd::Prev, _, Some(m)) => {
                        let _ = m.TrySkipPreviousAsync().and_then(|o| o.join());
                    }
                    _ => {}
                }
            }
        }
        let (v, mu) = vol
            .as_ref()
            .map(|e| unsafe {
                (
                    e.GetMasterVolumeLevelScalar().unwrap_or(0.0),
                    e.GetMute().map(|b| b.as_bool()).unwrap_or(false),
                )
            })
            .unwrap_or((0.0, true));

        let update_media = media_request || last_media.elapsed() > Duration::from_millis(800);
        if update_media {
            cached_media = sess
                .as_ref()
                .and_then(|m| read_media(m).ok())
                .filter(|m| !m.title.is_empty());
            last_media = Instant::now()
        }
        let mut media = cached_media.clone();
        if let (Some(m), Some(se)) = (&mut media, &sess) {
            let id = format!("{}\n{}", m.title, m.artist);
            if id != art_for {
                art_for = id;
                art = (None, None);
                art_tries = 0;
            }
            if update_media && art.0.is_none() && art_tries < 5 {
                art_tries += 1;
                if let Ok(p) = read_art(se) {
                    art = (Some(Arc::new(p.0)), Some(p.1));
                }
            }
            m.art = art.0.clone();
            m.color = art.1;
        }

        let stats = (slow.elapsed() > Duration::from_millis(1500)).then(|| {
            slow = Instant::now();
            let now = cpu_times();
            let (di, dt) = (
                (now.0.saturating_sub(last_cpu.0)) as f32,
                (now.1.saturating_sub(last_cpu.1)) as f32,
            );
            last_cpu = now;
            let mut ms = MEMORYSTATUSEX {
                dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            unsafe {
                let _ = GlobalMemoryStatusEx(&mut ms);
            }
            let gb = 1073741824.0;
            let (kind, rx_b, tx_b) = net_bytes();
            let el = last_net.2.elapsed().as_secs_f64().max(0.1);
            let rate = if last_net.0 == 0 || rx_b < last_net.0 || tx_b < last_net.1 {
                (0.0, 0.0)
            } else {
                (
                    (rx_b - last_net.0) as f64 / el,
                    (tx_b - last_net.1) as f64 / el,
                )
            };
            last_net = (rx_b, tx_b, Instant::now());
            let total = ms.ullTotalPhys as f32 / gb;
            (
                if dt > 0.0 {
                    (1.0 - di / dt).clamp(0.0, 1.0)
                } else {
                    0.0
                },
                ms.dwMemoryLoad as f32 / 100.0,
                (total - ms.ullAvailPhys as f32 / gb, total),
                kind,
                rate,
            )
        });

        let mut g = s.sys.lock().unwrap();
        let same = match (&g.media, &media) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.title == b.title
                    && a.artist == b.artist
                    && a.playing == b.playing
                    && a.art.is_some() == b.art.is_some()
                    && a.dur == b.dur
            }
            _ => false,
        };
        if let (Some(a), Some(b)) = (&g.media, &mut media) {
            if a.pos == b.pos && a.playing == b.playing && a.title == b.title {
                b.at = a.at;
            }
        }
        if !same || (g.vol - v).abs() > 0.001 || g.muted != mu {
            g.rev += 1;
        }
        g.media = media;
        g.vol = v;
        g.muted = mu;
        if let Some((cpu, ram, gb, net, rate)) = stats {
            g.cpu = cpu;
            g.ram = ram;
            g.ram_gb = gb;
            g.net = net;
            g.down = rate.0;
            g.up = rate.1;
            g.rev += 1;
            g.tick += 1;
        }
    }
}

fn cpu_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    let f = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
    (f(i), f(k) + f(u))
}

fn net_bytes() -> (Net, u64, u64) {
    unsafe {
        let mut idx = 0u32;
        // Fragt nur die lokale Routing-Tabelle ab, es wird nichts gesendet.
        if GetBestInterface(u32::from_ne_bytes([1, 1, 1, 1]), &mut idx) != 0 {
            return (Net::Off, 0, 0);
        }
        let mut r = MIB_IF_ROW2 {
            InterfaceIndex: idx,
            ..Default::default()
        };
        if GetIfEntry2(&mut r).0 != 0 {
            return (Net::Off, 0, 0);
        }
        (
            if r.Type == 71 { Net::Wifi } else { Net::Lan },
            r.InOctets,
            r.OutOctets,
        )
    }
}

fn read_media(m: &GlobalSystemMediaTransportControlsSession) -> Result<Media> {
    let p = m.TryGetMediaPropertiesAsync()?.join()?;
    let playing = m.GetPlaybackInfo()?.PlaybackStatus()?
        == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let (pos, dur) = m
        .GetTimelineProperties()
        .map(|t| {
            let s = |x: Result<windows::Foundation::TimeSpan>| {
                x.map(|t| t.Duration as f64 / 1e7).unwrap_or(0.0)
            };
            (s(t.Position()), s(t.EndTime()))
        })
        .unwrap_or((0.0, 0.0));
    Ok(Media {
        title: p.Title()?.to_string(),
        artist: p.Artist()?.to_string(),
        playing,
        pos,
        dur,
        at: Instant::now(),
        art: None,
        color: None,
    })
}

fn read_art(m: &GlobalSystemMediaTransportControlsSession) -> Result<(Pixels, C)> {
    let st = m
        .TryGetMediaPropertiesAsync()?
        .join()?
        .Thumbnail()?
        .OpenReadAsync()?
        .join()?;
    let n = (st.Size()? as u32).min(12_000_000);
    let rd = DataReader::CreateDataReader(&st)?;
    let n = rd.LoadAsync(n)?.join()?;
    let mut v = vec![0u8; n as usize];
    rd.ReadBytes(&mut v)?;
    unsafe {
        let f: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let ms = SHCreateMemStream(Some(&v)).ok_or_else(Error::empty)?;
        let fr = f
            .CreateDecoderFromStream(&ms, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?
            .GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        fr.GetSize(&mut w, &mut h)?;
        // Mittig quadratisch zuschneiden, dann verkleinern.
        let q = w.min(h).max(1);
        let clip = f.CreateBitmapClipper()?;
        clip.Initialize(
            &fr,
            &WICRect {
                X: ((w - q) / 2) as i32,
                Y: ((h - q) / 2) as i32,
                Width: q as i32,
                Height: q as i32,
            },
        )?;
        let sc = f.CreateBitmapScaler()?;
        sc.Initialize(&clip, 288, 288, WICBitmapInterpolationModeFant)?;
        let cv = f.CreateFormatConverter()?;
        cv.Initialize(
            &sc,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let mut data = vec![0u8; 288 * 288 * 4];
        cv.CopyPixels(std::ptr::null(), 288 * 4, &mut data)?;
        let c = main_color(&data);
        Ok((
            Pixels {
                w: 288,
                h: 288,
                data,
            },
            c,
        ))
    }
}
