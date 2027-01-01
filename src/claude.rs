//! Ausschließlich lokale Verbrauchsdaten. Netzwerkcode bekommt nur Host und Port.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn root() -> Option<PathBuf> {
    env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".claude")))
}
fn local() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("LumaDesktop"))
}
fn bounded(path: &Path, max: u64) -> Option<Vec<u8>> {
    let f = fs::File::open(path).ok()?;
    if f.metadata().ok()?.len() > max {
        return None;
    }
    let mut b = Vec::new();
    f.take(max + 1).read_to_end(&mut b).ok()?;
    (b.len() <= max as usize).then_some(b)
}
fn atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    let result = (|| {
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn statusline(dir: &Path) -> Option<Value> {
    let exe = dir.join("Luma-Status.exe").to_str()?.replace('\\', "/");
    if !exe
        .chars()
        .all(|c| c.is_alphanumeric() || "/:.-_ ".contains(c))
    {
        return None;
    }
    let command = if exe.contains(' ') {
        format!("\"{exe}\" --claude-line")
    } else {
        format!("{exe} --claude-line")
    };
    Some(json!({"type":"command","command":command}))
}
fn edit_settings(raw: &str, line: &Value, install: bool) -> Option<String> {
    let mut cfg: Value = serde_json::from_str(raw).ok()?;
    let obj = cfg.as_object_mut()?;
    if obj.get("statusLine").is_some_and(|s| s != line) {
        return None;
    }
    if install {
        if obj.contains_key("statusLine") {
            return Some(raw.to_owned());
        }
        let comma = if obj.is_empty() { "" } else { "," };
        let pos = raw.find('{')? + 1;
        let mut out = raw.to_owned();
        out.insert_str(pos, &format!("\n  \"statusLine\": {line}{comma}"));
        obj.insert("statusLine".into(), line.clone());
        (serde_json::from_str::<Value>(&out).ok()? == cfg).then_some(out)
    } else {
        obj.remove("statusLine");
        let s = raw.replacen(&format!("\n  \"statusLine\": {line},"), "", 1);
        if serde_json::from_str::<Value>(&s).ok()? == cfg {
            Some(s)
        } else {
            serde_json::to_string_pretty(&cfg).ok()
        }
    }
}
pub fn link(install: bool) -> Option<()> {
    let dir = local()?;
    let cfg = root()?.join("settings.json");
    let line = statusline(&dir)?;
    let raw = String::from_utf8(bounded(&cfg, 2_000_000)?).ok()?;
    let updated = edit_settings(&raw, &line, install)?;
    let helper = dir.join("Luma-Status.exe");
    if install {
        fs::create_dir_all(&dir).ok()?;
        let exe = fs::read(env::current_exe().ok()?).ok()?;
        atomic(&helper, &exe).ok()?;
    }
    if bounded(&cfg, 2_000_000)? != raw.as_bytes() {
        return None;
    }
    if updated != raw {
        atomic(&cfg, updated.as_bytes()).ok()?;
    }
    if !install {
        let _ = fs::remove_file(helper);
        let _ = fs::remove_file(dir.join("claude-usage.json"));
    }
    Some(())
}
#[derive(Default, Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Limit {
    pub left: f64,
    pub reset: u64,
}
#[derive(Default, Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Reading {
    pub at: u64,
    pub context: Option<f64>,
    pub capacity: Option<u64>,
    pub used: Option<u64>,
    pub five: Option<Limit>,
    pub week: Option<Limit>,
    pub spend: Option<Limit>,
}
fn percent(p: f64) -> Option<f64> {
    (0.0..=100.0).contains(&p).then_some(p)
}
fn limit(data: &Value, name: &str, at: u64) -> Option<Limit> {
    let d = &data["rate_limits"][name];
    let left = 100. - percent(d["used_percentage"].as_f64()?)?;
    let reset = d["resets_at"].as_u64()?;
    (reset > at).then_some(Limit { left, reset })
}
#[derive(Deserialize, Default)]
struct Tokens {
    input_tokens: u64,
    #[serde(default)]
    cache_creation_input_tokens: u64,
    #[serde(default)]
    cache_read_input_tokens: u64,
}
impl Tokens {
    fn count(&self) -> Option<u64> {
        self.input_tokens
            .checked_add(self.cache_creation_input_tokens)?
            .checked_add(self.cache_read_input_tokens)
    }
}
fn parse_line(v: &Value, at: u64) -> Option<Reading> {
    let ctx = v.get("context_window")?;
    let capacity = ctx["context_window_size"].as_u64().filter(|n| *n > 0);
    let used = serde_json::from_value::<Tokens>(ctx["current_usage"].clone())
        .ok()
        .and_then(|u| u.count());
    let context = ctx["remaining_percentage"]
        .as_f64()
        .and_then(percent)
        .or_else(|| {
            ctx["used_percentage"]
                .as_f64()
                .and_then(percent)
                .map(|p| 100. - p)
        })
        .or_else(|| percent(100. - 100. * used? as f64 / capacity? as f64));
    Some(Reading {
        at,
        context,
        capacity,
        used,
        five: limit(v, "five_hour", at),
        week: limit(v, "seven_day", at),
        spend: limit(v, "spend_limit", at),
    })
}
pub fn pct(n: Option<f64>) -> String {
    match n.and_then(percent) {
        Some(p) if p > 0. && p < 1. => "<1 %".into(),
        Some(p) if p > 99. && p < 100. => ">99 %".into(),
        Some(p) => format!("{p:.0} %"),
        None => "—".into(),
    }
}
pub fn status_input() -> Option<()> {
    let mut buf = Vec::new();
    io::stdin()
        .lock()
        .take(524_289)
        .read_to_end(&mut buf)
        .ok()?;
    if buf.len() > 524_288 {
        return None;
    }
    let v: Value = serde_json::from_slice(&buf).ok()?;
    let r = parse_line(&v, now())?;
    let mut label = format!("Claude Code   Kontext frei {}", pct(r.context));
    for (name, l) in [("5 h", &r.five), ("7 T", &r.week), ("Budget", &r.spend)] {
        if let Some(q) = l {
            label.push_str(&format!("   {name} frei {}", pct(Some(q.left))))
        }
    }
    let dir = local()?;
    fs::create_dir_all(&dir).ok()?;
    atomic(
        &dir.join("claude-usage.json"),
        &serde_json::to_vec(&r).ok()?,
    )
    .ok()?;
    writeln!(io::stdout().lock(), "{label}").ok()?;
    Some(())
}

#[derive(Default, Deserialize)]
struct Settings {
    #[serde(default)]
    env: Env,
    #[serde(rename = "statusLine")]
    line: Option<Value>,
}
#[derive(Default, Deserialize)]
struct Env {
    #[serde(rename = "ANTHROPIC_BASE_URL")]
    server: Option<String>,
    #[serde(rename = "CLAUDE_CODE_DISABLE_1M_CONTEXT")]
    small: Option<String>,
    #[serde(rename = "CLAUDE_CODE_MAX_CONTEXT_TOKENS")]
    size: Option<String>,
}
fn settings() -> Option<Settings> {
    let path = root()?.join("settings.json");
    if !path.exists() {
        return Some(Settings::default());
    }
    serde_json::from_slice(&bounded(&path, 2_000_000)?).ok()
}
pub fn server() -> Option<String> {
    let cfg = settings()?;
    Some(
        env::var("ANTHROPIC_BASE_URL")
            .ok()
            .or(cfg.env.server)
            .unwrap_or_else(|| "https://api.anthropic.com".into()),
    )
}

// Für Code-Sitzungen in Desktop ohne Statuszeile. Der Deserialisierer überspringt
// Texte, Werkzeugargumente, Projektpfade und alle übrigen Sitzungsinhalte.
#[derive(Deserialize)]
struct Entry<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    #[serde(default, rename = "isSidechain")]
    side: bool,
    #[serde(borrow)]
    message: Option<Message<'a>>,
}
#[derive(Deserialize)]
struct Message<'a> {
    model: &'a str,
    usage: Tokens,
}
fn tail(data: &[u8]) -> Option<(String, u64)> {
    for line in data.rsplit(|c| *c == b'\n').take(240) {
        if !line.windows(11).any(|w| w == b"\"assistant\"") {
            continue;
        }
        let Ok(Entry {
            kind: "assistant",
            side: false,
            message: Some(m),
        }) = serde_json::from_slice::<Entry>(line)
        else {
            continue;
        };
        if m.model.len() > 100 || !m.model.starts_with("claude-") {
            continue;
        }
        if let Some(n) = m.usage.count().filter(|n| *n > 0) {
            return Some((m.model.into(), n));
        }
    }
    None
}
fn capacity(model: &str, env: &Env) -> Option<u64> {
    let dir = root()?.join("cache").join("model-catalog");
    let mut found = None;
    if let Ok(files) = dir.read_dir() {
        for file in files.flatten().take(16) {
            let Some(b) = bounded(&file.path(), 1024 * 1024) else {
                continue;
            };
            let Ok(v) = serde_json::from_slice::<Value>(&b) else {
                continue;
            };
            if let Some(models) = v
                .pointer("/catalog/config/models")
                .and_then(Value::as_array)
            {
                found = models
                    .iter()
                    .find(|m| m["id"] == model)
                    .and_then(|m| m["runtime"]["max_input_tokens"].as_u64());
                if found.is_some() {
                    break;
                }
            }
        }
    }
    let cap = env
        .size
        .as_ref()
        .and_then(|n| n.parse::<u64>().ok())
        .filter(|n| *n >= 1000)
        .or(found);
    if env.small.as_deref() == Some("1") {
        Some(cap.unwrap_or(200000).min(200000))
    } else {
        cap
    }
}
fn latest_project(dir: &Path) -> Option<(PathBuf, u64, u64)> {
    let mut best = None;
    for project in dir.read_dir().ok()?.flatten() {
        if !project.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let Ok(files) = project.path().read_dir() else {
            continue;
        };
        for f in files.flatten() {
            if f.path().extension().is_none_or(|e| e != "jsonl") {
                continue;
            }
            let Ok(m) = f.metadata() else { continue };
            if !m.is_file() || m.len() == 0 {
                continue;
            }
            let Ok(time) = m.modified() else { continue };
            let stamp = time
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            if best.as_ref().is_none_or(|(_, t, _)| stamp > *t) {
                best = Some((f.path(), stamp, m.len()))
            }
        }
    }
    best
}
fn fallback(p: &Path, at: u64, settings: &Env) -> Option<Reading> {
    let mut f = fs::File::open(p).ok()?;
    let size = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(size.saturating_sub(1024 * 1024)))
        .ok()?;
    let mut data = Vec::new();
    f.take(1024 * 1024).read_to_end(&mut data).ok()?;
    let (model, used) = tail(&data)?;
    let cap = capacity(&model, settings).filter(|v| *v >= used);
    Some(Reading {
        at,
        capacity: cap,
        used: Some(used),
        context: cap.map(|n| 100. - 100. * used as f64 / n as f64),
        ..Default::default()
    })
}
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Usage {
    pub read: Reading,
    pub approx: bool,
    pub linked: bool,
    pub limits_at: u64,
}
fn combine(mut cli: Reading, other: Option<Reading>, at: u64, linked: bool) -> Usage {
    for l in [&mut cli.five, &mut cli.week, &mut cli.spend] {
        if l.as_ref()
            .is_some_and(|n| n.reset <= at || percent(n.left).is_none())
        {
            *l = None
        }
    }
    let limits_at = cli.at;
    let mut approx = false;
    if let Some(d) = other.filter(|n| n.at > cli.at) {
        cli.at = d.at;
        cli.capacity = d.capacity;
        cli.used = d.used;
        cli.context = d.context;
        approx = true;
    }
    Usage {
        read: cli,
        approx,
        linked,
        limits_at,
    }
}
#[derive(Default)]
pub struct Monitor {
    last_file: Option<(PathBuf, u64, u64)>,
    recent: Option<Reading>,
}
impl Monitor {
    pub fn read(&mut self, scan: bool) -> Usage {
        let at = now();
        let data = local();
        let cli = data
            .as_ref()
            .and_then(|d| bounded(&d.join("claude-usage.json"), 8192))
            .and_then(|b| serde_json::from_slice::<Reading>(&b).ok())
            .filter(|c| c.at <= at + 60)
            .unwrap_or_default();
        let settings = settings().unwrap_or_default();
        let linked = data.as_ref().is_some_and(|d| {
            settings.line.is_some()
                && settings.line == statusline(d)
                && d.join("Luma-Status.exe").is_file()
        });
        if scan {
            let key = root().and_then(|d| latest_project(&d.join("projects")));
            if self.last_file != key {
                self.recent = key
                    .as_ref()
                    .and_then(|(p, t, _)| fallback(p, *t, &settings.env));
                self.last_file = key;
            }
        }
        combine(cli, self.recent.clone(), at, linked)
    }
}
pub fn watch() -> Receiver<Usage> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut monitor = Monitor::default();
        let mut last = None;
        for i in 0u64.. {
            let u = monitor.read(i % 4 == 0);
            if last.as_ref() != Some(&u) {
                if tx.send(u.clone()).is_err() {
                    break;
                }
                last = Some(u)
            }
            std::thread::sleep(Duration::from_secs(3))
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cli_nur_kennzahlen() {
        let line = json!({"session_id":"private","cwd":"private","model":{"id":"private"},
            "context_window":{"context_window_size":200000,"remaining_percentage":62,
                "current_usage":{"input_tokens":800,"cache_read_input_tokens":75000,"cache_creation_input_tokens":200,"output_tokens":9000}},
            "rate_limits":{"five_hour":{"used_percentage":28.5,"resets_at":201},"seven_day":{"used_percentage":92,"resets_at":501}}});
        let r = parse_line(&line, 105).unwrap();
        assert_eq!(r.used, Some(76000));
        assert_eq!(r.context, Some(62.));
        assert_eq!(r.five.as_ref().unwrap().left, 71.5);
        assert_eq!(r.week.as_ref().unwrap().left, 8.);
        assert!(!serde_json::to_string(&r).unwrap().contains("private"));
        let end = combine(r, None, 201, true);
        assert!(end.read.five.is_none() && end.read.week.is_some());
    }
    #[test]
    fn fehlend_ist_nicht_null_prozent() {
        let input = json!({"context_window":{"used_percentage":null},
            "rate_limits":{"five_hour":{"used_percentage":101,"resets_at":300},"seven_day":{"used_percentage":100,"resets_at":351}}});
        let r = parse_line(&input, 190).unwrap();
        assert!(r.context.is_none() && r.five.is_none());
        assert_eq!(r.week.unwrap().left, 0.);
        assert_eq!(pct(None), "—");
        assert_eq!(pct(Some(0.)), "0 %");
        assert_eq!(pct(Some(0.1)), "<1 %");
        assert!(parse_line(&json!({}), 190).is_none());
    }
    #[test]
    fn lokale_sitzung_keine_subagents() {
        let data=br#"broken
        {"type":"assistant","message":{"model":"claude-test","usage":{"input_tokens":450,"cache_creation_input_tokens":25,"cache_read_input_tokens":8000},"content":"private"}}
        {"type":"assistant","isSidechain":true,"message":{"model":"claude-other","usage":{"input_tokens":200}}}
        {"type":"user","message":{"content":"private"}}"#;
        assert_eq!(tail(data), Some(("claude-test".into(), 8475)));
    }
    #[test]
    fn neuester_kontext_und_getrennte_limits() {
        let a = Reading {
            at: 50,
            context: Some(71.),
            spend: Some(Limit {
                left: 58.,
                reset: 91,
            }),
            ..Default::default()
        };
        let b = Reading {
            at: 60,
            context: Some(38.),
            ..Default::default()
        };
        let u = combine(a, Some(b), 72, true);
        assert!(u.approx);
        assert_eq!(
            (u.read.at, u.read.context, u.limits_at),
            (60, Some(38.), 50)
        );
        assert_eq!(u.read.spend.unwrap().left, 58.);
    }
    #[test]
    fn bestehende_statuszeile_bleibt_erhalten() {
        let line = json!({"command":"Luma-Status.exe --claude-line","type":"command"});
        let other = r#"{"statusLine":{"type":"command","command":"other"}}"#;
        assert!(edit_settings(other, &line, true).is_none());
        assert!(edit_settings(other, &line, false).is_none());
        let old = r#"{"model":"test","hooks":{"test":[]}}"#;
        let new = edit_settings(old, &line, true).unwrap();
        assert_eq!(edit_settings(&new, &line, true).unwrap(), new);
        assert_eq!(edit_settings(&new, &line, false).unwrap(), old);
    }
}
