# Luma Server 1.1

[Luma Desktop](../README.md) · [Lokale Vorschau](../docs/images/Server-Projekte.png)

Die WPF-Oberfläche verwendet das Wellenmotiv aus Luma als gemeinsamen Hintergrund für die Glasflächen. Die Seitenleiste, der Speicherbalken und die Liste bewegen sich bei einem Ordnerwechsel. Die Einstellung **Bewegung reduzieren** in Luma gilt für die Server-App ab ihrem nächsten Start. Die Animationen berücksichtigen auch die Windows-Einstellungen.

Starte nach der Einrichtung die Datei `Luma Server.exe` im Ausgabeordner. Die App verbindet sich für jeden Auftrag über Windows OpenSSH. Die Anzeige „Verbunden“ bezieht sich auf die letzte erfolgreiche Abfrage. Mit **F5** aktualisierst du den aktuellen Ordner.

## Ein Projekt übertragen

Zieh den Projektordner in **Meine Projekte** oder klicke **Projekt hochladen**. Für einzelne Dateien verwende **Dateien**. Prüfe den Zielordner und bestätige den Upload. Die Dateien landen auf dem KVM in `/srv/luma/Projekte`. Gleichnamige Ziele bleiben erhalten. Projektordner werden erst nach dem Übertragen sichtbar. Der Upload startet und veröffentlicht keinen Code.

Luma überspringt bei Ordneruploads die Unterordner `.git`, `node_modules`, `.venv` und `__pycache__` sowie Dateisystemverweise. Prüfe vor dem Upload Konfigurationsdateien und Zugangsdaten. Auch .env-Dateien können übertragen werden. Der Hauptbesitzer des gemeinsamen KVM hat als Administrator Zugriff auf die Dateien.

## Dateien verwalten

- Doppelklick öffnet einen Unterordner oder eine UTF-8-Textdatei bis 256 KB. **Strg+S** speichert eine Änderung. Die alte Version wandert in den Papierkorb. Eine zwischenzeitlich geänderte Datei wird nicht überschrieben.
- **F2** benennt ein Element um. **Strg+X** merkt es zum Verschieben vor. Im Zielordner fügt **Strg+V** es ein. **Esc** hebt die Auswahl auf oder bricht die Übertragung ab.
- **Strg+F** sucht im geöffneten Ordner. **Rücktaste** geht eine Ebene nach oben. **Strg+Umschalt+N** erstellt einen Ordner.
- **Download** kopiert eine Datei oder den gewählten Ordner auf den PC. Wähle einen Zielordner, der noch kein gleichnamiges Element enthält.
- **Entf** verschiebt das ausgewählte Element nach Bestätigung in den Papierkorb. **Wiederherstellen** bringt es zum ursprünglichen Ort oder bei fehlendem Ordner nach **Meine Projekte**. Bei einer Namenskollision bekommt die wiederhergestellte Datei einen Zusatz. Der Papierkorb belegt weiter Speicher auf dem Server.

## Serverkonfiguration

Die Server-App ist optional. Desktop und Capture benötigen weder den Server noch .NET.

- Im Normalbetrieb liest der Windows-Client eine IPv4-Adresse aus `%LOCALAPPDATA%\LumaDesktop\server-ip.txt`. Er verwendet Windows OpenSSH, den lokalen Schlüssel `%USERPROFILE%\.ssh\id_ed25519` und die Hostschlüsselprüfung. Im Repository liegen keine Zugangsdaten.
- Der Client erwartet unter Linux den Befehl `/usr/bin/python3 -I /opt/luma/files.py`. Das SSH-Ziel ist derzeit fest auf das Konto `root` gesetzt. Prüfe das Berechtigungskonzept vor einem Einsatz. Für die lokale Vorschau brauchst du weder SSH noch einen Server.
- Der [Python-Helfer](files.py) wechselt vor dem Lesen eines Auftrags zum Benutzer `luma-data`. Er erwartet die Ordner `Projekte`, `Papierkorb` und `Transfer` unter `/srv/luma` mit Schreibrechten für diesen Benutzer.
- **Live-Apps** und **Quellkopien** sind anfangs leer. Die lokale Serverkopie von `files.py` kann in `LIVE_SOURCES` eine Zuordnung von Anzeigenamen zu `Path`-Objekten enthalten. `SOURCE` kann auf ein Verzeichnis mit Unterordnern der Form `<Name>/app` zeigen. Diese Quellordner werden schreibgeschützt angeboten. **Als Projekt kopieren** erstellt eine Arbeitskopie unter **Meine Projekte**. Verwende nur Ordner, deren Inhalt du freigeben möchtest.
- Die Schnellzugriffe **Dashboard** und **Projektseite** lesen optional die Umgebungsvariablen `LUMA_DASHBOARD_URL` und `LUMA_SITE_URL`. Sie akzeptieren HTTPS-Adressen ohne eingebettete Anmeldedaten.

## Entwicklung

Unter Windows 11 x64 mit dem .NET 8 SDK im Stammverzeichnis des Repositorys ausführen.

```powershell
dotnet publish .\Server\LumaServer.csproj -c Release -o .\target\luma-server
& '.\target\luma-server\Luma Server.exe' --preview .\preview
```

Der Client benötigt die .NET-8-Desktop-Laufzeit. `--preview` erzeugt sechs Bilder mit Beispieldaten. `--preview-motion` rendert 270 Einzelbilder. Beide Modi arbeiten offline.

Das [Testprojekt](Checks/Program.cs) lässt sich mit `dotnet build .\Server\Checks\Checks.csproj -c Release` separat kompilieren. **Ein Start des Testprojekts überträgt echte Daten** und hinterlässt einen Testordner auf dem konfigurierten Server. Der optionale Kopiertest erwartet unter dem Namen aus `LUMA_TEST_SOURCE` ein freigegebenes Testprojekt mit `package.json` und einer leeren Testdatei namens `.env`.
