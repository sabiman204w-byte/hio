//! Spiele und Programme bleiben lokale Windows-Verknüpfungen. Beim Einlesen
//! werden keine Programme geöffnet. Der Start erfolgt erst per Widget-Klick.
use crate::{
    apps,
    catalog::{Item, Kind},
};
use std::{fs, io::Read, path::Path};
use windows::{
    core::*,
    Win32::{
        System::Com::*,
        UI::Shell::{Common::COMDLG_FILTERSPEC, *},
    },
};

pub const PAGE_SIZE: usize = 8;
pub const CAPACITY: usize = 32;

fn extension(path: &Path, ext: &str) -> bool {
    path.extension()
        .is_some_and(|s| s.eq_ignore_ascii_case(ext))
}
pub fn supported(path: &str) -> bool {
    if path.chars().any(char::is_control) {
        return false;
    }
    if let Some(id) = path.strip_prefix("shell:AppsFolder\\") {
        return !id.trim().is_empty();
    }
    let p = Path::new(path);
    p.is_absolute() && ["exe", "lnk", "url"].iter().any(|e| extension(p, e))
}

pub fn game(item: &Item) -> bool {
    item.kind == Kind::App && matches!(item.detail.as_str(), "Steam" | "Epic Games")
}

fn protocol(url: &str) -> Option<&'static str> {
    if let Some(id) = url
        .strip_prefix("steam://rungameid/")
        .or_else(|| url.strip_prefix("steam://run/"))
    {
        return (id.bytes().all(|b| b.is_ascii_digit()) && id.parse::<u64>().is_ok_and(|v| v > 0))
            .then_some("Steam");
    }
    let (id, params) = url
        .strip_prefix("com.epicgames.launcher://apps/")?
        .split_once('?')?;
    (!id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_:%.~".contains(&b))
        && matches!(
            params,
            "action=launch" | "action=launch&silent=true" | "action=launch&silent=false"
        ))
    .then_some("Epic Games")
}
pub fn game_link(path: &Path) -> Option<(String, &'static str)> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(8192)
        .read_to_end(&mut bytes)
        .ok()?;
    let text = if bytes.starts_with(&[0xff, 0xfe]) {
        String::from_utf16_lossy(
            &bytes[2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| u16::from_le_bytes(*p))
                .collect::<Vec<_>>(),
        )
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let raw = text.lines().find_map(|s| s.trim().strip_prefix("URL="))?;
    Some((raw.into(), protocol(raw)?))
}
pub fn local(path: &Path, source: &str) -> Option<Item> {
    let s = path.to_str()?;
    if !supported(s) || !path.is_file() {
        return None;
    }
    let name = path.file_stem()?.to_str()?;
    let detail = if extension(path, "url") {
        game_link(path)?.1
    } else {
        source
    };
    Some(Item::new(name, s, Kind::App, detail))
}
pub fn desktop(path: &Path, out: &mut Vec<Item>) {
    for e in fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .take(1000)
    {
        let p = e.path();
        if (extension(&p, "lnk") || extension(&p, "url"))
            && !e.file_name().to_string_lossy().starts_with('~')
        {
            if let Some(item) = local(&p, "Desktop") {
                out.push(item)
            }
        }
    }
}

pub struct Selection {
    pub items: Vec<Item>,
    pub skipped: usize,
}
// Eigener STA-Thread. Auch bei länger geöffnetem Dialog bleiben Renderloop
// und Wächter der Windows-Leiste aktiv. Links sollen ihre Startparameter behalten.
pub fn picker() -> Result<IFileOpenDialog> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetTitle(w!("Spiele und Apps zum Widget hinzufügen"))?;
        dialog.SetOkButtonLabel(w!("Hinzufügen"))?;
        dialog.SetOptions(
            dialog.GetOptions()?
                | FOS_NOCHANGEDIR
                | FOS_NODEREFERENCELINKS
                | FOS_FILEMUSTEXIST
                | FOS_FORCEFILESYSTEM
                | FOS_ALLOWMULTISELECT
                | FOS_DONTADDTORECENT,
        )?;
        dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
            pszName: w!("Programme und Spielverknüpfungen"),
            pszSpec: w!("*.exe;*.lnk;*.url"),
        }])?;
        Ok(dialog)
    }
}
pub fn pick(owner: isize) -> Result<Selection> {
    let dialog = picker()?;
    unsafe {
        dialog.Show(Some(apps::hw(owner)))?;
        let results = dialog.GetResults()?;
        let len = results.GetCount()? as usize;
        let mut items = Vec::new();
        for i in 0..len.min(CAPACITY) {
            if let Some(it) = results
                .GetItemAt(i as u32)
                .ok()
                .and_then(|it| it.GetDisplayName(SIGDN_FILESYSPATH).ok())
                .and_then(|s| apps::take(s))
                .and_then(|p| local(Path::new(&p), "Datei"))
            {
                items.push(it)
            }
        }
        Ok(Selection {
            skipped: len - items.len(),
            items,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supported_targets() {
        for file in [
            r"C:\Games\Ein Spiel.EXE",
            r"D:\Shortcuts\ABC.url",
            r"D:\Apps\a.lnk",
            r"shell:AppsFolder\Anwendung!App",
        ] {
            assert!(supported(file))
        }
        for file in [
            "calc.exe",
            "https://example.org/a.exe",
            "shell:AppsFolder\\",
            "C:\\Apps\\abc.bat",
            "C:\\Apps\\hi\n.exe",
        ] {
            assert!(!supported(file))
        }
    }
    #[test]
    fn game_ids_only() {
        for url in [
            "steam://rungameid/123",
            "steam://run/123",
            "com.epicgames.launcher://apps/ab%3Acd:Game?action=launch",
        ] {
            assert!(protocol(url).is_some());
        }
        for url in [
            "steam://run/",
            "steam://run/0",
            "steam://rungameid/7//extra",
            "steam://open/console",
            "https://example.org",
            "com.epicgames.launcher://apps/game?action=launch&other=a",
        ] {
            assert!(protocol(url).is_none());
        }
    }
}
