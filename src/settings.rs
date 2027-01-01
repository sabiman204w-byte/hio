//! Windows-Deep-Links für die Einstellungen und die gemeinsame Luma-Suche.
//! https://learn.microsoft.com/windows/apps/develop/launch/launch-settings
use crate::catalog::{Item, Kind};
use std::sync::LazyLock;

pub const WINDOWS: usize = 2;
pub const TABS: [(&str, char); 5] = [
    ("Desktop", '\u{e770}'),
    ("Fenster & Spiele", '\u{e7fc}'),
    ("Windows", '\u{e782}'),
    ("Kurzbefehle", '\u{e765}'),
    ("Version", '\u{e946}'),
];
pub struct Category(
    pub &'static str,
    pub char,
    pub &'static [(&'static str, &'static str)],
);
pub const GROUPS: &[Category] = &[
    Category(
        "System",
        '\u{e7f4}',
        &[
            ("Anzeige und Helligkeit", "display"),
            (
                "Erweiterte Anzeige und Bildwiederholrate",
                "display-advanced",
            ),
            ("Grafik und GPU", "display-advancedgraphics"),
            (
                "Standardgrafikeinstellungen",
                "display-advancedgraphics-default",
            ),
            ("Nachtmodus", "nightlight"),
            ("Sound und Lautstärke", "sound"),
            ("Audiogeräte", "sound-devices"),
            ("Lautstärkemixer", "apps-volume"),
            ("Audioeingang", "sound-defaultinputproperties"),
            ("Audioausgabe", "sound-defaultoutputproperties"),
            ("Benachrichtigungen und Nicht stören", "notifications"),
            ("Fokus", "quiethours"),
            ("Energie und Akku", "powersleep"),
            ("Energieempfehlungen", "energyrecommendations"),
            ("Speicher", "storagesense"),
            ("Speicheroptimierung", "storagepolicies"),
            ("Datenträger und Volumes", "disksandvolumes"),
            ("Bereinigungsempfehlungen", "storagerecommendations"),
            ("Speicherorte für neue Inhalte", "savelocations"),
            ("Multitasking und Fenster", "multitasking"),
            ("Zwischenablage", "clipboard"),
            ("Remotedesktop", "remotedesktop"),
            ("Auf diesen PC projizieren", "project"),
            ("Geräteübergreifende Nutzung", "crossdevice"),
            ("Problembehandlung", "troubleshoot"),
            ("Wiederherstellung", "recovery"),
            ("Aktivierung", "activation"),
            ("Für Entwickler", "developers"),
            ("Systeminformationen", "about"),
        ],
    ),
    Category(
        "Bluetooth & Geräte",
        '\u{e702}',
        &[
            ("Bluetooth", "bluetooth"),
            ("Verbundene Geräte", "connecteddevices"),
            ("Drucker und Scanner", "printers"),
            ("Mobilgeräte", "mobile-devices"),
            ("Kameras", "camera"),
            ("Maus", "mousetouchpad"),
            ("Touchpad", "devices-touchpad"),
            ("Toucheingabe", "devices-touch"),
            ("Stift und Windows Ink", "pen"),
            ("Automatische Wiedergabe", "autoplay"),
            ("USB", "usb"),
            ("Rad", "wheel"),
        ],
    ),
    Category(
        "Netzwerk & Internet",
        '\u{e701}',
        &[
            ("Netzwerkstatus", "network-status"),
            ("WLAN und WiFi", "network-wifi"),
            ("Bekannte Netzwerke", "network-wifisettings"),
            ("Ethernet und LAN", "network-ethernet"),
            ("VPN", "network-vpn"),
            ("Mobiler Hotspot", "network-mobilehotspot"),
            ("Flugzeugmodus", "network-airplanemode"),
            ("Proxy", "network-proxy"),
            ("Mobilfunk", "network-cellular"),
            ("Einwahl", "network-dialup"),
            (
                "Erweiterte Netzwerkeinstellungen",
                "network-advancedsettings",
            ),
        ],
    ),
    Category(
        "Personalisierung",
        '\u{e790}',
        &[
            ("Personalisierung", "personalization"),
            ("Hintergrund", "personalization-background"),
            ("Farben und Transparenz", "colors"),
            ("Designs", "themes"),
            ("Sperrbildschirm", "lockscreen"),
            ("Dynamische Beleuchtung", "personalization-lighting"),
            ("Texteingabe", "personalization-textinput"),
            ("Startmenü", "personalization-start"),
            ("Ordner im Startmenü", "personalization-start-places"),
            ("Windows-Taskleiste", "taskbar"),
            ("Schriftarten", "fonts"),
            ("Gerätenutzung", "deviceusage"),
        ],
    ),
    Category(
        "Apps",
        '\u{e71d}',
        &[
            ("Installierte Apps", "appsfeatures"),
            ("Standard-Apps", "defaultapps"),
            ("Optionale Features", "optionalfeatures"),
            ("Apps für Websites", "appsforwebsites"),
            ("Videowiedergabe", "videoplayback"),
            ("Autostart", "startupapps"),
        ],
    ),
    Category(
        "Konten",
        '\u{e77b}',
        &[
            ("Eigene Informationen", "yourinfo"),
            ("E-Mail und Konten", "emailandaccounts"),
            ("Anmeldeoptionen und PIN", "signinoptions"),
            ("Dynamische Sperre", "signinoptions-dynamiclock"),
            ("Familie", "family-group"),
            ("Andere Benutzer", "otherusers"),
            ("Windows-Sicherung", "backup"),
            ("Arbeits- oder Schulkonto", "workplace"),
            ("Kiosk", "assignedaccess"),
        ],
    ),
    Category(
        "Zeit & Sprache",
        '\u{e823}',
        &[
            ("Datum und Uhrzeit", "dateandtime"),
            ("Sprache und Region", "regionlanguage"),
            ("Regionales Format", "regionformatting"),
            ("Eingabe", "typing"),
            ("Erweiterte Tastatureinstellungen", "keyboard-advanced"),
            ("Spracherkennung", "speech"),
        ],
    ),
    Category(
        "Gaming",
        '\u{e7fc}',
        &[
            ("Game Bar", "gaming-gamebar"),
            ("Spielaufzeichnungen", "gaming-gamedvr"),
            ("Spielmodus", "gaming-gamemode"),
            ("Vollbildmodus für Spiele", "gaming-fullscreen"),
        ],
    ),
    Category(
        "Barrierefreiheit",
        '\u{e776}',
        &[
            ("Textgröße", "easeofaccess-display"),
            (
                "Visuelle Effekte und Animationen",
                "easeofaccess-visualeffects",
            ),
            ("Mauszeiger und Toucheingabe", "easeofaccess-mousepointer"),
            ("Textcursor", "easeofaccess-cursor"),
            ("Bildschirmlupe", "easeofaccess-magnifier"),
            ("Farbfilter", "easeofaccess-colorfilter"),
            ("Kontrastdesigns", "easeofaccess-highcontrast"),
            ("Sprachausgabe", "easeofaccess-narrator"),
            ("Audio", "easeofaccess-audio"),
            ("Untertitel", "easeofaccess-closedcaptioning"),
            ("Hörgeräte", "easeofaccess-hearingaids"),
            ("Sprachsteuerung", "easeofaccess-speechrecognition"),
            ("Tastatur", "easeofaccess-keyboard"),
            ("Maustasten", "easeofaccess-mouse"),
            ("Augensteuerung", "easeofaccess-eyecontrol"),
        ],
    ),
    Category(
        "Datenschutz",
        '\u{e72e}',
        &[
            ("Datenschutz und Sicherheit", "privacy"),
            ("Allgemeine Berechtigungen", "privacy-general"),
            ("Diagnose und Feedback", "privacy-feedback"),
            ("Aktivitätsverlauf", "privacy-activityhistory"),
            ("Online-Spracherkennung", "privacy-speech"),
            ("Freihand und Eingabe", "privacy-speechtyping"),
            ("Position und Standort", "privacy-location"),
            ("Kamerazugriff", "privacy-webcam"),
            ("Mikrofon", "privacy-microphone"),
            ("Sprachaktivierung", "privacy-voiceactivation"),
            ("Benachrichtigungszugriff", "privacy-notifications"),
            ("Kontoinformationen", "privacy-accountinfo"),
            ("Kontakte", "privacy-contacts"),
            ("Kalender", "privacy-calendar"),
            ("Telefonanrufe", "privacy-phonecalls"),
            ("Anrufliste", "privacy-callhistory"),
            ("E-Mail", "privacy-email"),
            ("Aufgaben", "privacy-tasks"),
            ("Messaging", "privacy-messaging"),
            ("Funktechnik", "privacy-radios"),
            ("Andere Geräte", "privacy-customdevices"),
            ("App-Diagnose", "privacy-appdiagnostics"),
            (
                "Automatische Dateidownloads",
                "privacy-automaticfiledownloads",
            ),
            ("Dokumente", "privacy-documents"),
            ("Downloads", "privacy-downloadsfolder"),
            ("Musik", "privacy-musiclibrary"),
            ("Bilder", "privacy-pictures"),
            ("Videos", "privacy-videos"),
            ("Dateisystem", "privacy-broadfilesystemaccess"),
            ("Screenshotrahmen", "privacy-graphicscapturewithoutborder"),
            (
                "Screenshots durch Apps",
                "privacy-graphicscaptureprogrammatic",
            ),
        ],
    ),
    Category(
        "Sicherheit & Suche",
        '\u{ea18}',
        &[
            ("Windows-Sicherheit und Defender", "windowsdefender"),
            ("Geräteverschlüsselung", "deviceencryption"),
            ("Mein Gerät suchen", "findmydevice"),
            ("Windows-Suche", "search"),
            ("Suchberechtigungen", "search-permissions"),
            ("Dateiindizierung", "search-moredetails"),
        ],
    ),
    Category(
        "Windows Update",
        '\u{e895}',
        &[
            ("Windows Update", "windowsupdate"),
            ("Updateverlauf", "windowsupdate-history"),
            ("Erweiterte Updateoptionen", "windowsupdate-options"),
            ("Optionale Updates", "windowsupdate-optionalupdates"),
            ("Nutzungszeit", "windowsupdate-activehours"),
            ("Übermittlungsoptimierung", "delivery-optimization"),
            ("Aktivitätsmonitor", "delivery-optimization-activity"),
            ("Windows-Insider-Programm", "windowsinsider"),
        ],
    ),
];
pub static PAGES: LazyLock<Vec<Item>> = LazyLock::new(|| {
    GROUPS
        .iter()
        .flat_map(|group| {
            group.2.iter().map(|(name, uri)| {
                Item::new(name, &format!("ms-settings:{uri}"), Kind::Setting, group.0)
            })
        })
        .collect()
});

pub fn results(group: Option<usize>, query: &str) -> Vec<Item> {
    if query.trim().is_empty() {
        return group
            .and_then(|i| GROUPS.get(i))
            .map(|g| {
                PAGES
                    .iter()
                    .filter(|it| it.detail == g.0)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
    }
    crate::catalog::search(&PAGES, query, 3)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_navigation() {
        let mut uris = std::collections::HashSet::new();
        for (i, g) in GROUPS.iter().enumerate() {
            let entries = results(Some(i), "");
            assert_eq!(entries.len(), g.2.len());
            for it in entries {
                assert!(it.path.starts_with("ms-settings:") && uris.insert(it.path.clone()));
            }
        }
        assert_eq!(uris.len(), PAGES.len());
        assert_eq!(
            results(Some(0), "Spielmod")[0].path,
            "ms-settings:gaming-gamemode"
        );
        assert!(results(None, "").is_empty());
    }
}
