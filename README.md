# Luma OS

**Luma Desktop 0.11.0** ist eine in Rust geschriebene Desktop-Oberfläche für Windows 11 x64. Sie verbindet ein Dashboard, ein animiertes Dock, eine eigene Taskleiste und den Screenshot-Editor Luma Capture. Windows bleibt das zugrunde liegende Betriebssystem.

[Handbuch](docs/Handbuch.md) · [Kurzbefehle](docs/images/Kurzbefehle-1440.png) · [Luma Server](Server/README.md) · [MIT-Lizenz](LICENSE)

![Luma mit Fokus-Timer, App-Widget, Mediensteuerung und Claude-Anzeige auf dem Desktop](docs/images/Dashboard-1440.png)

## Schnellstart

Du brauchst Windows 11 x64, Git, Rust Stable mit dem Ziel `x86_64-pc-windows-msvc`, die Visual Studio C++ Build Tools und das Windows SDK. Führe in PowerShell die folgenden Befehle aus.

```powershell
git clone https://github.com/sabiman204w-byte/hio.git
cd hio
cargo build --release --locked
.\target\release\Luma.exe --beside --dock
```

Dieser Start zeigt das Dock über der vorhandenen Windows-Taskleiste. **Win + Alt + H** öffnet das Dashboard. Mit **Win + Alt + T** wechselst du zwischen dem Windows- und dem Luma-Desktop.

| Aktion | Befehl im Projektordner |
| --- | --- |
| Luma mit eigener Taskleiste starten | `.\target\release\Luma.exe --dock` |
| Den Screenshot-Editor separat öffnen | `.\target\release\LumaCapture.exe` |
| Die Windows-Taskleiste zurückholen | `.\target\release\Luma.exe --restore` |
| Luma beenden und die Tasten freigeben | `.\target\release\Luma.exe --quit` |

Die Startoptionen gelten beim ersten Start einer Instanz. Ein erneuter Start öffnet das vorhandene Dashboard. Luma richtet keinen Autostart ein.

## Was steckt in Luma?

| Kontrollzentrum | Luma Capture |
| --- | --- |
| [![Glasmenü für WLAN, Bluetooth und Lautstärke](docs/images/Control-1440.png)](docs/images/Control-1440.png) | [![Bereichsauswahl mit Zeichenwerkzeugen](docs/images/Capture-1440.png)](docs/images/Capture-1440.png) |
| **Win + Alt + C** öffnet die Steuerung für WLAN, Bluetooth, Audio und Nicht stören. | **Win + Umschalt + S** oder **Druck** öffnet die Bereichs-, Fenster- und Monitorauswahl. |

- **Spiele und Apps** kannst du an das Dock heften oder direkt aus einem Widget starten. **Strg + Alt + Leertaste** öffnet die Suche.
- **Win + Alt + I** öffnet die Einstellungen für Glas, Bewegung, Widgets, Fenster und Tastenkürzel.
- **Claude** zeigt den Dienststatus und verfügbare lokale Nutzungswerte. Die [Hinweise zu Datenquellen und Netzwerkzugriffen](docs/Handbuch.md#claude-code-und-server) erklären die Abfragen und die optionale Statuszeile.
- **[Luma Server](Server/README.md)** ist ein separater WPF-Dateiclient mit einem Python-Helfer für Linux. Die [Vorschau](docs/images/Server-Projekte.png) nutzt wie die anderen Bilder Beispieldaten. Desktop und Capture funktionieren ohne den Server.

## Entwicklung

[Desktop und Windows-Integration](src/main.rs) · [Grafik](src/gfx.rs) · [Oberfläche](src/view) · [Capture](src/capture.rs) · [Screenshot-Kürzel](src/native/capture_keys.rs)

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --release --locked
.\target\release\Luma.exe --test
.\target\release\Luma.exe --preview
.\target\release\LumaCapture.exe --capture-preview
```

Die Vorschauen erscheinen unter `preview`. Die Tests, die Messung der Bildzeiten und die optionalen Integrationstests sind im [Handbuch](docs/Handbuch.md#aus-dem-quellcode-bauen) beschrieben. Beim Teilen von Fehlerberichten solltest du lokale Protokolle, Serveradressen und Zugangsdaten weglassen.

## Lizenz

Der Luma-Quellcode steht unter der [MIT-Lizenz](LICENSE). Hinweise zur Herkunft der Gestaltung und der verwendeten Ressourcen stehen im [Handbuch](docs/Handbuch.md#herkunft).
