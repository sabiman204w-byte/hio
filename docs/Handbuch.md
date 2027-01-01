# Luma Desktop · Handbuch

[Zum Schnellstart](../README.md) · [Luma Server](../Server/README.md) · [MIT-Lizenz](../LICENSE)

Alle Befehle mit `.\Luma.exe` oder `.\LumaCapture.exe` beziehen sich auf das Verzeichnis `target\release` nach dem Build. Die Befehle im Abschnitt „Aus dem Quellcode bauen“ laufen im Stammverzeichnis des Repositorys.

## Luma-Einstellungen

**Win + Alt + I** oder ein Klick auf **Luma** oben links öffnet die Einstellungen. Mit **Tab** wechselst du zwischen den fünf Bereichen.

- Desktop steuert Nachtmodus, Glas, Bewegung, Widgets, Dock und den Wechsel zu Windows.
- Fenster & Spiele bietet separate Schalter für die Fensterrundung, die kompakte Notch, die Darstellung im Vollbild und die Startanimation. **Start ausprobieren** spielt die Animation ohne App-Start ab. Die Vorschau entfällt bei reduzierter Bewegung.
- Windows bietet 149 Direktlinks in zwölf Kategorien. Tippe z. B. „Spielmodus“ oder „Mikrofon“. **Strg + F** öffnet die Suche, Pfeile und Mausrad wechseln den Treffer, **Enter** öffnet die gewählte Seite. **Esc** führt zuerst zur Übersicht zurück. Die Links verwenden die [Windows-Einstellungsseiten](https://learn.microsoft.com/windows/apps/develop/launch/launch-settings). Verfügbarkeit und Ziel hängen von Windows-Version, Hardware und Richtlinien ab. Über **Alle Einstellungen** öffnest du die vollständige Windows-App.
- [Kurzbefehle](images/Kurzbefehle-1440.png) zeigt die Verfügbarkeit der Tastenkombinationen.
- Version zeigt die Luma-Version, Windows-Build, Auflösung des Hauptmonitors, Arbeitsspeicher und Desktopmodus.

## Luma Capture

Solange Luma läuft, öffnen **Win + Umschalt + S** und **Druck** direkt Luma Capture. **Win + Alt + S** bleibt als weiteres Kürzel erhalten. Unter **Win + Alt + I → Kurzbefehle** siehst du die Verfügbarkeit jeder Taste. Die Suche nach „Snipping Tool“ und vorhandene Luma-Pins für den Windows-App-Eintrag führen ebenfalls zu Capture.

Beim Beenden gibt Luma die Tasten automatisch frei. Das Snipping Tool bleibt installiert und über Windows manuell startbar. Die Windows-Einstellungen und die Tastenkombination für Videoaufnahmen bleiben unverändert. Luma verwendet [RegisterHotKey](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey) und für die Druck-Taste sowie ein bereits belegtes **Win + Umschalt + S** einen [Tastatur-Hook](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc) auf einem eigenen Thread. Luma protokolliert keine Tastatureingaben.

Du kannst **LumaCapture.exe** auch direkt starten. Du findest Capture auch im Startmenü, als **Screenshot** im [Kontrollzentrum](images/Control-1440.png) und auf breiten Bildschirmen über die Kamera oben im Dashboard. Die Suche versteht auch „Bildschirmfoto“. Liegen beide EXE-Dateien nebeneinander, kannst du die App aus der Suche ans Dock und ins Widget **Spiele & Apps** heften.

[Editor mit Werkzeugen](images/Capture-1440.png)

Ziehe einen Bereich auf oder wähle **Fenster** oder **Monitor** und klicke auf das gewünschte Ziel. Beim Aufziehen hilft die Lupe. Die Glasleisten verwenden eine weichgezeichnete Kopie der Aufnahme und brechen das Licht an den Rändern. Ein Klick auf den Farbpunkt öffnet die Palette. Die aktiven Werkzeuge und Aufnahmemodi wechseln mit einer Federbewegung. Die Größenangabe zeigt echte Bildpixel. Mit **3 Sek.** verschwindet der Editor und nimmt nach drei Sekunden ein neues Bild auf. Dabei gehen bisherige Markierungen verloren.

| Taste | Im Editor |
|---|---|
| 1, 2, 3 | Bereich, Fenster oder Monitor auswählen |
| Strg + A | Gesamte Bildschirmfläche über alle Monitore auswählen |
| V | Ausschnitt verschieben oder an den Kanten anpassen |
| Pfeiltasten | Auswahl um einen Pixel verschieben |
| Umschalt + Pfeiltasten | Breite oder Höhe um einen Pixel verändern |
| P, A, R, B | Stift, Pfeil, Rahmen oder deckende Schwärzung |
| F | Nächste Farbe |
| Strg + Z, Strg + Y | Markierung zurücknehmen oder wiederholen |
| Tab | Werkzeugleisten aus- und einblenden |
| Enter oder Strg + C | Auswahl in die Zwischenablage kopieren |
| Strg + S | Neue PNG-Datei unter **Bilder → Luma** speichern |
| Strg + Umschalt + S | Ziel für die PNG-Datei wählen |
| Entf oder Rechtsklick in der Auswahl | Auswahl und Markierungen zurücksetzen |
| Esc | Schließen und die aktuelle Aufnahme verwerfen |

Bei jedem Start liest Capture einmal die sichtbaren Bildschirmpixel mit [BitBlt](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-bitblt) ein. Im Fenstermodus sind überlagernde Inhalte innerhalb der Fenstergrenzen ebenfalls sichtbar. Geschützte Flächen oder exklusives Vollbild können im Bild fehlen. Die gemeinsame Fläche aller Monitore ist auf 16.384 Pixel je Achse und 72 Millionen Pixel insgesamt begrenzt.

Das Bild bleibt bis zum Kopieren oder Speichern im Arbeitsspeicher und Grafikspeicher. Capture lädt keine Bilder hoch. Beim Export schreibt es nur die ausgewählten Pixel mit den Markierungen. Eine Schwärzung ersetzt den betroffenen Bildinhalt durch schwarze Pixel. Für kopierte Bilder gelten die Windows-Einstellungen der [Zwischenablage](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats). Der Bilderordner kann über einen Dienst wie OneDrive synchronisiert sein.

## Kontrollzentrum und Fenster

**Win + Alt + C** öffnet das [Kontrollzentrum](images/Control-1440.png). Der Schalter rechts ändert den jeweiligen Zustand. Ein Klick links auf das Symbol oder die Beschriftung öffnet die Details. **Rücktaste** führt von den Gerätelisten und dem Mixer zurück. **F5** aktualisiert die Ansicht. Geräteabfragen laufen im Hintergrund.

- **WLAN** zeigt die erreichbaren Netze und ihre Signalstärke auf dem verbundenen oder ersten WLAN-Adapter. Gespeicherte Profile lassen sich verbinden und die bestehende Verbindung lässt sich trennen. Bei neuen Netzen übernimmt Windows die Einrichtung. Luma liest keine WLAN-Passwörter. Wenn Windows den [Standortzugriff](https://learn.microsoft.com/en-us/windows/win32/nativewifi/wi-fi-access-location-changes) verweigert, zeigt Luma nach Möglichkeit gespeicherte Profile ohne Reichweitenangabe.
- **Bluetooth** unterscheidet gekoppelte und verbundene Bluetooth- und LE-Endpunkte. Ein Gerät kann mehrere Endpunkte haben. **Gerät hinzufügen** sucht nach koppelbaren Geräten. **Koppeln** startet die [Windows-Kopplung](https://learn.microsoft.com/en-us/windows/apps/develop/devices-sensors/pair-devices). PIN, Bestätigung und die Verwaltung bereits gekoppelter Geräte bleiben bei Windows.
- **Funkzugriff** fordert Luma erst beim Schalten an. Wenn Windows den [Zugriff auf den Funkadapter](https://learn.microsoft.com/en-us/uwp/api/windows.devices.radios.radio.requestaccessasync) sperrt, bleibt der gemessene Zustand sichtbar. Ein Zahnrad führt bei fehlender Steuerung zu den Systemeinstellungen.
- **Nicht stören** steuert die manuelle Windows-Profilwahl. Automatische Regeln etwa für Spiele oder bestimmte Uhrzeiten gelten unabhängig davon. Die Schnittstelle [IQuietHoursSettings](https://github.com/bitdisaster/windows-focus-assist/blob/master/lib/quiethours.idl) ist undokumentiert und versionsabhängig. Bei unbekannten Profilen oder fehlender Schnittstelle öffnet Luma die Benachrichtigungseinstellungen. Der Fokus-Timer bleibt unabhängig davon. **Nachtmodus** betrifft das Aussehen von Luma.
- **Lautstärkemixer** öffnet sich über den Gerätenamen unter dem Lautstärkeregler. Der Regler steuert den Gesamtausgang. Darunter kannst du die [Audiositzungen](https://learn.microsoft.com/en-us/windows/win32/api/audiopolicy/nf-audiopolicy-iaudiosessionmanager2-getsessionenumerator) des Standardausgangs einzeln stummschalten oder in Fünf-Prozentpunkt-Schritten ändern. Eine App kann mehrere Sitzungen haben. Zur Wahl eines anderen Ausgabegeräts öffnet Luma die Windows-Soundeinstellungen.

**Win + Alt + W** zeigt die Fensterübersicht. Ein Rechtsklick auf ein laufendes Fenster im Dock wählt dessen Zeile aus. Bei ruhigem Zeiger bietet die Dock-Vorschau dieselben fünf Aktionen. Die Pfeile ordnen das Fenster links oder rechts an. Minus minimiert, das Quadrat maximiert oder stellt wieder her. Das rote X und ein Mittelklick auf das laufende Fenster fordern die App über WM_CLOSE zum Schließen auf. Die App entscheidet über Speicherrückfragen. Luma beendet keine fremden Prozesse zwangsweise.

Sobald ein App-Fenster den Bereich der aufgeklappten Notch belegt, wechselt Luma zur kompakten, klickdurchlässigen Notch. Der kleine Strich leuchtet bei laufender Musik oder Fokuszeit mintgrün. Bei erkanntem Vollbild verschwinden Dock und Hinweise. Mit **Runde Ecken und Notch im Vollbild** schaltest du auch die kleinen Einblendungen im Vollbild gemeinsam aus. Die Option gilt für alle Vollbild-Apps auf dem Hauptmonitor. Luma-Menüs haben Vorrang.

### Runde Fenster und Bewegung

**Luma → Fenster & Spiele → Runde App-Fenster** ist im Luma-Desktop standardmäßig eingeschaltet. Luma fordert für geeignete frei stehende Fenster über [DwmSetWindowAttribute](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmsetwindowattribute) die reguläre Windows-11-Rundung an. Wenn du die Option abschaltest, zum Windows-Modus wechselst oder Luma regulär beendest, stellt Luma die vorherige Vorgabe an den noch vorhandenen Fenstern wieder her. Ein von der App selbst geänderter Wert bleibt erhalten.

[Windows entscheidet über die tatsächliche Rundung](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-rounded-corners). Bei einer maximierten Vordergrund-App und bei randlosem Vollbild auf dem Hauptmonitor zeichnet Luma kleine schwarze, klickdurchlässige Masken über die Ecken. Bei hohem Kontrast entfallen die Masken und die kompakte Notch. Windows-Snap, eigene Fensterformen, erhöhte Rechte und exklusives Vollbild können die Darstellung einschränken. Luma schneidet keine fremden Fenster zu und ändert deren Eingabebereiche nicht.

Die beiden Pfeile in der Fensterübersicht und Dock-Vorschau ordnen das Fenster im Arbeitsbereich seines Monitors an. Die Bewegung dauert rund 185 ms. Bei aktivierter Rundung bleibt ein schmaler Abstand zwischen den Fenstern und zum Dock. Mit **Bewegung reduzieren** entfällt die Animation. Beim manuellen Ziehen und Vergrößern pausieren regelmäßige Fenstersuchen und laufende Widget-Animationen im Hintergrund. Windows und die bewegte App steuern dabei die Darstellung des Fensters. Ein Wechsel des virtuellen Desktops bricht die Luma-Bewegung ab.

## Desktop hinter den Apps

Im Luma-Modus liegen Hintergrundbild und Widgets auf einer eigenen Fensterfläche. Wenn du Apps öffnest, verkleinerst oder schließt, bleibt der Luma-Desktop dahinter sichtbar. Klicke auf ein frei liegendes Widget, um es zu benutzen. Du kannst es auch mit der Maus verschieben. Mit **Win + Alt + H** holst du das Dashboard vor die Apps. Ein erneuter Druck im Dashboard ohne offenes Menü führt zurück zur App. Der passive Dock-Modus öffnet beim Tippen keine Suche. Wenn du zwischenzeitlich eine andere App aktiviert hast, behält sie den Fokus. Der diagonale Pfeil oben rechts auf der hinteren Fläche hat dieselbe Funktion. **Esc** schließt zuerst ein geöffnetes Menü und gibt anschließend die Sicht auf deine Apps frei.

Der Desktop hat eine eigene Grafikfläche. Beide Ebenen teilen sich das Grafikgerät und die zwischengespeicherten Symbole. Luma prüft die Fensterreihenfolge beim Vordergrundwechsel und regelmäßig im Betrieb. Das Desktopfenster verwendet [SetWindowPos](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowpos) ohne Aktivierung. Bei einer bildschirmfüllenden maximierten App pausiert die Aktualisierung der hinteren Fläche, solange sie verdeckt ist. Bei Vollbildspielen kann sich das Dock ausblenden.

Der Luma-Desktop bleibt aktiv, wenn du den Windows-Infobereich kurz öffnest oder wenn der Taskleistenwächter neu starten muss. Wird das Hintergrundfenster ausgeblendet, minimiert oder hinter die Windows-Symbole verschoben, prüft Luma die Position bei einer [Änderung der Fensterposition](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-windowposchanged) und zusätzlich in regelmäßigen Abständen.

Der Modus gilt während der laufenden Luma-Sitzung. **Win + Alt + T** gibt den Windows-Desktop samt Symbolen und Taskleiste wieder frei. Auch beim Beenden verschwindet die Luma-Fläche. Desktopdateien bleiben erhalten und sind in Luma unter **Dateien → Desktop** erreichbar. Anmeldung, Sperrbildschirm, Sicherheitsdialoge, Startmenü und zusätzliche Monitore gehören weiterhin zu Windows. Beim Systemstart, vor dem Start von Luma und bei Windows-eigenen Übergängen kann Windows kurz sichtbar sein. Luma richtet keinen Autostart ein.

### Virtuelle Desktops

Wechsle mit den üblichen Windows-Tastenkürzeln. Die Fensterleiste prüft über den [Windows-Desktopmanager](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-ivirtualdesktopmanager), welche Fenster auf dem aktuellen Desktop verfügbar sind. Der Wechsel schließt alte Menüs und Vorschauen. Luma verwirft angefangene Klicks und liest die Fenster nach dem Übergang nochmals ein. Die Widgets und angehefteten Programme gelten für alle Arbeitsflächen.

Bei leeren Arbeitsflächen verwendet Luma als zusätzlichen Hinweis die von Explorer bereitgestellte Desktopkennung. Der Zugriff auf den Registry-Wert `CurrentVirtualDesktop` ist lesend und versionsabhängig. Wenn er fehlt, bleiben die Fensterprüfung und der DWM-Sichtbarkeitstest aktiv. Luma wechselt keine Arbeitsfläche selbstständig. Die eigene Hintergrundfläche und das Dock können dem aktiven Desktop folgen, ohne fremde Fenster zu verschieben. `--status` meldet mit `desktop_current` und `dock_current`, ob die beiden Flächen zum aktuellen Desktop gehören und vom Fenstermanager freigegeben sind.

## Start und Rückkehr zu Windows

1. Starte **Luma.exe** in `target\release` per Doppelklick. Das Dashboard öffnet sich ohne Installation oder Administratorrechte.
2. **Esc** schließt ein offenes Panel. Im Dashboard bringt dich **Esc** oder das Minus oben rechts zu deinen Apps und der Luma-Taskleiste.
3. Klicke im Dock auf das blaue **Luma**-Symbol oder drücke **Win + Alt + H**. Auch ein zweiter Start der EXE öffnet das Dashboard.
4. Der kleine Pfeil oben rechts im Dashboard und **Windows-Leiste · 15 s** im Raketenmenü zeigen für 15 Sekunden die Windows-Taskleiste samt Infobereich. Dabei bleibt der Luma-Desktop bestehen. Ein zweiter Klick beendet die Anzeige vorzeitig. Mit **Win + Alt + T** wechselst du bewusst zwischen dem vollständigen Luma-Desktop und dem Windows-Desktop mit kleinem Dock. Auch **Luma-Desktop aktivieren** in den Luma-Einstellungen bringt dich zurück.
5. **Luma → Luma beenden** oben links im Dashboard stellt die Windows-Leiste wieder her. Auch **Alt + F4** beendet Luma, wenn das Luma-Fenster den Fokus hat.

### Startoptionen und Wiederherstellung

| PowerShell in `target\release` | Wirkung |
| --- | --- |
| `.\LumaCapture.exe` | Startet den Screenshot-Editor als eigene App. |
| `.\Luma.exe --capture` | Öffnet denselben Editor in einem eigenen Prozess. Funktioniert auch ohne die separate EXE. |
| `.\Luma.exe --dock` | Startet mit Desktop und Dock hinter bzw. vor den Apps. Das Dashboard bleibt im Hintergrund. |
| `.\Luma.exe --beside --dock` | Startet mit dem kleinen Dock über der normalen Windows-Leiste. |
| `.\Luma.exe --restore` | Holt die Windows-Leiste zurück. Eine laufende Luma-Instanz wechselt ins kleine Dock. |
| `.\Luma.exe --quit` | Beendet die laufende Instanz und gibt die Taskleiste frei. |
| `.\Luma.exe --status` | Schreibt den Status der Capture-Kürzel (`snip_hotkey`, `print_screen`, `capture_hotkey`), Sichtbarkeit, Bildschirmgröße, Arbeitsbereich und die Position der Luma-Fläche in der Fensterreihenfolge in `luma-status.log`. |

Die Startoptionen für die Darstellung gelten beim ersten Start einer Instanz. Beim nächsten normalen Start übernimmt Luma wieder die Taskleiste. Es wird kein Autostart eingerichtet.

Ein zweiter Luma-Prozess wacht über die Windows-Leiste. Erst wenn die Oberfläche angezeigt wird und der Wächter bereit ist, blendet er die Originalleiste aus. Beendet sich die Oberfläche unerwartet oder sendet sie etwa acht Sekunden kein Lebenszeichen mehr, fordert der Wächter Windows auf, die Leiste wieder anzuzeigen. Der Wächter zählt während des [Energiesparmodus](https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-waitformultipleobjects) keine verpassten Lebenszeichen. Nach einem Ausfall des Wächters versucht die laufende Oberfläche automatisch, ihn neu zu starten. Zwischen den Versuchen liegen zunächst 0,5 Sekunden, später bis zu 8 Sekunden. Die Windows-Leiste kann währenddessen kurz sichtbar sein. Falls beide Prozesse gleichzeitig beendet wurden, kannst du `--restore` verwenden. Die Windows-Einstellung zum automatischen Ausblenden bleibt unverändert.

Um Luma zu entfernen, trenne bei aktivierter Claude-Statuszeile zuerst die Verknüpfung mit `.\Luma.exe --unlink-claude`. Beende dann Luma und lösche die entpackten Dateien. Wenn du Widgets verschiebst, Einstellungen oder Pins speicherst, entsteht zusätzlich `%LOCALAPPDATA%\LumaDesktop\desktop.ini.txt`. Das Löschen dieser Datei bei beendetem Programm setzt Luma zurück.

## Claude Code und Server

Klicke im Dock auf das orange Claude-Symbol oder im Dashboard auf das Claude-Widget rechts oben. Beim Überfahren des Dock-Symbols erscheint eine Kurzfassung. Alternativ findest du das Panel über die Luma-Suche mit „Claude“. Alle Prozentangaben zeigen den **freien Anteil**. Der farbige Punkt neben dem Symbol gilt für den eingerichteten Server.

| Anzeige | Bedeutung |
| --- | --- |
| Claude-Server | Luma prüft die HTTPS-Erreichbarkeit der in `ANTHROPIC_BASE_URL` konfigurierten Adresse. Eine erfolgreiche Antwort zeigt die Latenz. Ein TLS-Fehler bedeutet, dass die verschlüsselte Verbindung fehlgeschlagen ist. |
| Claude Code und Claude API | Der [offizielle Dienststatus](https://status.claude.com/api) meldet beide Komponenten separat. Auch wenn sie betriebsbereit sind, kann es Probleme mit einem anderen Anbieter geben. |
| Kontext | Verfügbarer Platz in der zuletzt gemeldeten Code-Sitzung. Ein **≈** kennzeichnet eine Schätzung aus den lokalen Eingabe- und Cache-Token sowie der ermittelten Fenstergröße. Der Zeitstempel im Panel hilft bei der Einordnung älterer Sitzungen. |
| 5 Stunden und 7 Tage | Restkontingent und Zeit bis zum Reset, soweit Claude Code sie übermittelt. Ein gemeldetes Gateway-Budget kann an die Stelle des 5-Stunden-Werts treten. |
| — | Die Quelle liefert keinen aktuellen Wert. Nach einem Reset verschwindet das Kontingent bis zur nächsten Meldung. |

**Erneut prüfen** oder **F5** aktualisiert die beiden Serverabfragen. Sie laufen auch alle drei Minuten im Hintergrund. Luma verwendet eine HEAD-Anfrage an den HTTPS-Host auf dem Pfad `/` und eine GET-Anfrage an `https://status.claude.com/api/v2/summary.json`. Beide erfolgen ohne Anmeldung, Cookies und Weiterleitungen. Die Prüfung kontrolliert die Erreichbarkeit. Sie bestätigt keinen Zugriff auf ein Modell. Die Zugangsdaten und Gesprächsinhalte bleiben lokal. **Kontingent öffnen** führt im Browser zur persönlichen [Claude-Nutzungsseite](https://claude.ai/settings/usage).

### Lokale Statuszeile

Die [Claude-Code-Statuszeile](https://code.claude.com/docs/en/statusline) übermittelt Kontext und verfügbare Limits mit der nächsten unterstützten Antwort. Das hängt vom Tarif, Anbieter und Client ab. Bei einem eigenen Gateway können Kontingente ganz fehlen. Luma schickt keine Testnachricht. Eine offene Sitzung muss die geänderte Konfiguration eventuell erst neu laden.

- `.\Luma.exe --link-claude` richtet die Verknüpfung einmalig ein, wenn die Claude-Code-Einstellungen existieren und keine andere Statuszeile belegt ist. Dabei wird nur das Feld `statusLine` ergänzt. Luma nutzt `%USERPROFILE%\.claude\settings.json` oder das Verzeichnis aus `CLAUDE_CONFIG_DIR`. Bei einem Luma-Update aktualisiert derselbe Befehl den Helfer.
- Der Rust-Helfer `%LOCALAPPDATA%\LumaDesktop\Luma-Status.exe` läuft bei Statusmeldungen von Claude Code auch dann, wenn das Luma-Fenster geschlossen ist. Er zeigt die Restwerte im Terminal an und schreibt nur Zahlen, Zeitpunkte und leere Werte in `claude-usage.json`. Die Datei enthält weder Projektpfade noch Sitzungskennungen, Schlüssel oder Chattexte.
- Fehlt eine neuere Meldung der Statuszeile, sucht Luma alle zwölf Sekunden im lokalen Claude-Code-Verzeichnis `projects` nach einer geänderten Hauptsitzung. Es wertet maximal das letzte MiB der neuesten JSONL-Datei nach Modell und Tokenzählern aus. Die Schätzung berücksichtigt den lokalen Modellkatalog und die [Kontextkonfiguration](https://code.claude.com/docs/en/model-config). Sie gilt für die letzte Code-Sitzung. Den verbleibenden Anteil des Abos kann man daraus nicht ableiten.
- `.\Luma.exe --unlink-claude` entfernt die Luma-Statuszeile, den Helfer und die lokale Messdatei. Die Schätzung aus dem lokalen Sitzungsprotokoll bleibt bei laufendem Luma verfügbar.
- `.\Luma.exe --check-claude` schreibt Diagnosewerte ohne Adresse oder Chattexte in `luma-claude.log`. Das Protokoll enthält Nutzungswerte und gehört nicht in eine weitergegebene ZIP-Datei.

## Spiele und Apps starten

Beim Start aus dem Widget, dem App-Katalog oder über einen App-Pin zeigt Luma für 1,65 Sekunden das Symbol und den Namen. Die Animation läuft parallel zum Start und endet vorzeitig, sobald ein Vollbildprogramm übernimmt. **Bewegung reduzieren** und die entsprechende Windows-Vorgabe haben Vorrang.

1. Öffne das Dashboard mit **Win + Alt + H**. Rechts unter CPU und RAM liegt **Spiele & Apps**. Solange das Widget leer ist, zeigt es bis zu vier Vorschläge mit einem kleinen Plus. Ein Klick fügt den Vorschlag zum Widget hinzu.
2. Klicke auf **+** im Kopf des Widgets. Tippe den Namen ein und wähle **Hinzufügen**. Du kannst mehrere Zeilen auswählen. **Fertig** führt zum Dashboard. In der normalen App-Suche funktioniert auch das Gamepad-Symbol neben der Stecknadel oder **Strg + G**.
3. Über **Durchsuchen** kannst du eine oder mehrere Programmdateien (`.exe`), Windows-Verknüpfungen (`.lnk`) oder unterstützte Steam- und Epic-Spielverknüpfungen (`.url`) auswählen. Die Verknüpfung eines Launchers behält dessen Startparameter. Luma startet direkt gewählte EXE-Dateien mit dem Programmordner als Arbeitsverzeichnis.
4. Ein Klick auf ein angeheftetes Symbol startet das Spiel oder die App. Luma gibt den Blick auf deine Fenster frei. Mit dem Mausrad über dem Widget oder den Pfeilen wechselst du zwischen bis zu vier Seiten mit je acht Symbolen. Rechtsklick entfernt den Eintrag aus dem Widget. Die Datei und die Pins im Dock bleiben erhalten.

Die Liste **Spiele** erkennt lokale Windows-Spielverknüpfungen für Steam und Epic Games auf dem persönlichen und öffentlichen Desktop sowie im Startmenü. Die Liste **Alle Apps** enthält auch die Einträge des Windows-App-Ordners. **F5** aktualisiert den Katalog. Der Filter **Im Widget** zeigt alle gewählten Einträge, auch selbst ausgewählte Dateien. Die gespeicherten Pfade liegen zusammen mit den Widgetpositionen lokal in `%LOCALAPPDATA%\LumaDesktop\desktop.ini.txt`. Verschobene oder gelöschte Verknüpfungen kannst du entfernen und neu auswählen.

Für den Start über einen Launcher muss dieser installiert sein. Anmeldung, Installation des Spiels, Updates und Ladezeit hängen vom Launcher ab. Luma liest keine Spielkonten aus. Die Symbole „Drift“ und „Orbit“ in den Vorschauen sind gezeichnete Beispiele.

## Dashboard und Dock

Die [Live-Demo von Grwoth](https://grwoth.io/de/#demo) war die visuelle Referenz für das einzelne Dock, die seitlich angeordneten Glaswidgets und die Insel am oberen Rand. Die Umsetzung in Luma läuft lokal in Rust.

- **Dock-Vorschau** zeigt den aktuellen Titel, Claude-Kontingente oder ein [Livebild des Fensters](https://learn.microsoft.com/en-us/windows/win32/dwm/thumbnail-ovw). Das Fensterbild wird vom Windows-Fenstermanager bereitgestellt und von Luma weder ausgelesen noch gespeichert. Im Bildtest und bei fehlender Vorschau siehst du das App-Symbol. Bei geschützten Inhalten kann das Bild schwarz bleiben.
- **Fokuszeit** lässt sich vor dem Start mit dem Mausrad über der Kachel oder im geöffneten Fokusfenster in Fünf-Minuten-Schritten von 5 bis 120 Minuten einstellen. **Starten** beginnt den Countdown. Zum Pausieren und Fortsetzen kannst du dieselbe Taste verwenden.
- **Widgets verschieben** geht direkt mit gedrückter linker Maustaste. Beim Ziehen helfen Ausrichtungslinien. Luma speichert die Positionen relativ zur Bildschirmgröße. **Anordnen** oben links setzt die sieben Positionen zurück.
- **Links** stehen Fokuszeit, Kalenderwoche, Uhr und Musik. Ein Klick auf die Uhr öffnet den Kalender. Über **Uhr** oben links kommst du zur großen Ansicht. **Widgets** führt wieder zurück. Das Musik-Widget verwendet das Cover der aktiven Windows-Mediensitzung. Wenn kein Cover vorliegt, zeichnet Luma eine eigene Illustration. Bewegst du den Zeiger auf die Kachel, schiebt sich eine Schallplatte hervor. Die kleine Skala unter der Uhr zeigt den Fortschritt des aktuellen Tages.
- **Rechts** stehen Claude, die Systemwerte und das Widget **Spiele & Apps**. Die farbigen Ringe zeigen den freien Anteil. Meldet Claude keine Limits, erhält der Kontext mehr Platz. Bewege den Zeiger über die CPU- und RAM-Kurven, um einen früheren Messpunkt abzulesen. Ein Klick öffnet die Systemansicht.
- **Oben** öffnet sich die schwarze Insel beim Überfahren. Sie zeigt je nach Zustand Musiksteuerung oder Timer und blendet kurze Meldungen ein. Bei freiem oberen Bildschirmrand zieht sich die inaktive Insel zu einem schmalen Griff zurück. Wenn ein Fenster den Bereich belegt, verschwindet auch der Griff. Das Dashboard und die Widgets sind über **Win + Alt + H** erreichbar.
- **Unten** öffnet die Rakete das Startmenü mit Schnellzugriff und Suche. Tippe einen App-Namen, um zu suchen. Der Papierkorb ganz rechts öffnet den Windows-Papierkorb. Die Windows-Taste behält ihre normale Funktion.
- **Offene Fenster** erkennst du an den Punkten im Dock. Ein Klick aktiviert das Fenster. Im Taskleistenmodus minimiert ein weiterer Klick das bereits aktive Fenster. Die Anzahl hängt von der verfügbaren Breite ab. Die Fensterübersicht bietet Zugriff auf die übrigen Fenster.
- **Bewegung** umfasst die gestaffelte Einblendung der Widgets, die Vergrößerung benachbarter Symbole, mitlaufende Lichtreflexe, die Musikinsel und die Menüübergänge. Menüs öffnen sich vom angeklickten Symbol oder Widget aus. Der Hintergrund wird weichgezeichnet. Beim Schließen kehrt das Menü an seinen Ausgangspunkt zurück. Unter **Luma** kannst du Animationen reduzieren oder den Nachtmodus umschalten.

## Bedienung

| Tastenkürzel | Funktion |
| --- | --- |
| Win + Alt + I | Luma-Einstellungen |
| Win + Alt + H | Dashboard öffnen oder zur App zurückkehren |
| Win + Alt + T | Zwischen Luma- und Windows-Desktop wechseln |
| Strg + Alt + Leertaste | Suche |
| Win + Alt + C | Kontrollzentrum |
| Win + Umschalt + S oder Druck | Luma Capture |
| Win + Alt + S | Luma Capture öffnen (alternativ) |
| Win + Alt + W | Fensterübersicht |
| Tab | Nächste Suchkategorie |
| ↑ und ↓, Bild auf und Bild ab, Enter | Auswählen und öffnen |
| Strg + P | Gewählte App im Dock anheften oder lösen |
| Strg + G | Gewählte App in der Suche zum Widget hinzufügen oder aus dem Widget entfernen |
| Enter in der Widget-Auswahl | Gewählten Eintrag hinzufügen oder lösen |
| F5 | App-Katalog oder offenen Ordner aktualisieren |
| Rücktaste in der Dateiansicht | Übergeordneter Ordner |
| ← und → im Kalender | Monat wechseln |

Globale Kürzel gelten nur während Luma läuft. In den Luma-Einstellungen werden die auf diesem Rechner erfolgreich registrierten Kombinationen angezeigt. Wenn eine andere App ein Kürzel belegt, nutze die Schaltflächen der Leiste oder das Dock.

- **Dock** hat feste Einstiege, bis zu sechs eigene App-Pins und die vorderen offenen Fenster. Klicke in der App-Suche auf die Stecknadel. Rechtsklick auf einen eigenen Pin löst ihn. Die Fensterübersicht zeigt weitere Fenster und bietet Wechseln, Minimieren sowie Anordnen links oder rechts. Manche Programme erzwingen eigene Fenstergrößen.
- **Suche** kombiniert den Windows-App-Ordner, Startmenü-Verknüpfungen, Dateien, Systemseiten und Aktionen. Die lokale Dateisuche liest je bis zu 800 Einträge direkt in Downloads, Desktop, Dokumente, Bilder, Musik und Videos. Die Ordneransicht zeigt bis zu 5.000 Einträge pro Verzeichnis. Über „Im Explorer öffnen“ gelangst du zu den vollständigen Windows-Dateifunktionen.
- **Web** öffnet die bestätigte Suche im Standardbrowser. Das Sternsymbol öffnet Gemini im Browser. Luma hat keinen KI-Schlüssel, sendet keine lokalen Suchbegriffe an Gemini und hat keinen eigenen KI-Chat. Beim Tippen erfolgt keine Websuche.
- **Kontrollzentrum** bietet Funksteuerung, „Nicht stören“, Medien, Lautstärke und den Mixer. Auf dem Lautstärkeregler kannst du auch das Mausrad verwenden.
- **Medien** nutzt die von Windows bereitgestellte Mediensitzung. Cover, Titel, Fortschritt, Vor, Zurück und Pause hängen von der jeweiligen abspielenden App ab. Luma zeichnet keinen Ton auf.
- **Fokus** zählt 5, 25 oder 50 Minuten herunter und zeigt das Ende visuell an. Der Countdown läuft innerhalb der App. Die Option „Nicht stören“ steuerst du separat über die verlinkte Windows-Seite.
- **System** zeigt Prozessor- und Speicherauslastung sowie Sende- und Empfangsraten der ermittelten Netzwerkschnittstelle. Durch die periodische Messung sind die Werte leicht verzögert.

## Umfang und Technik

Luma ersetzt die sichtbare Taskleiste auf dem Hauptmonitor für die Dauer der Sitzung. Die Taskleisten weiterer Bildschirme, das Windows-Startmenü, die Anmeldung, Systemdateien, das Windows-Hintergrundbild und fremde Programme bleiben unverändert. Explorer läuft weiter. Die Originalsymbole anderer Programme im Infobereich sind über die zurückgeschaltete Windows-Taskleiste zugänglich. Die EXE ist lokal gebaut und nicht digital signiert.

Der Wechsel verwendet [ShowWindowAsync](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-showwindowasync). Luma nutzt den vorhandenen Arbeitsbereich. Wenn am unteren Bildschirmrand der Platz fehlt, versucht es, vorübergehend eine [Desktop-AppBar](https://learn.microsoft.com/en-us/windows/win32/shell/application-desktop-toolbars) zu reservieren. Wenn die Übernahme fehlschlägt, wechselt Luma ins Dock. Eine Verwendung zusammen mit weiteren Taskleistenersatzprogrammen ist ungetestet.

Rust mit dem Microsoft-Crate `windows`, Direct3D 11, Direct2D, DirectWrite, WIC und Windows Composition. Luma berechnet das Profil der Glasränder in Rust aus dem Abstand zur Kontur und der Neigung der Oberfläche. Auf dem Dashboard lenkt eine [Direct2D-Verschiebungskarte](https://learn.microsoft.com/en-us/windows/win32/direct2d/displacement-map) die Hintergrundpixel an dieser Kontur ab. Eine Maske lässt die Kontur klar und blendet zum weichgezeichneten Kern über. Die obere Dockkante folgt der Bewegung der Symbole mit einem eigenen Wellenprofil. Über anderen Fenstern verwendet das kompakte Dock dieselbe animierte Kante. Bei eingeschalteter Windows-Transparenz nutzt es den Host-Backdrop. Ist sie ausgeschaltet, spiegelt die Leiste stattdessen das Luma-Hintergrundbild. Die Windows-Vorgaben bleiben unverändert. **Luma → Weniger Transparenz** oder hoher Kontrast deaktivieren den Glaseffekt. Luma nimmt dabei keine Bilder anderer Fenster auf. Das Erscheinungsbild hängt von Windows-Transparenzeffekten und Grafiktreiber ab. Luma beachtet hohe Kontraste und reduzierte Bewegung. Eine vollständige Screenreader-Integration ist nicht enthalten.

Das Rendering reagiert auf Eingabe, Animationen und geänderte Inhalte. Luma übernimmt den Bildtakt des Windows-Desktops bis 240 Hz und verwendet für die Zeit zwischen Bildern einen [lokalen hochauflösenden Timer](https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-createwaitabletimerexw). Falls Windows die Frequenz des Desktops nicht meldet, dienen der aktuelle Anzeigemodus und zuletzt 60 Hz als Rückfallwerte. Die Musikinsel nutzt denselben Takt. Nach einer Pause beginnt die Bewegung mit einem normalen Zeitschritt. Im Leerlauf ruht der Bildtakt. Die erreichte Bildrate hängt von Monitor, Treiber und Auslastung ab. Windows-Abfragen für Medien, Lautstärke, Systemauslastung, App-Katalog, Fenster und Symbole laufen auf Hintergrundthreads. Ein Grafikfehler löst einen begrenzten Neuaufbau aus. Bei fehlender D3D-Hardwarebeschleunigung versucht die App WARP.

Mit `.\Luma.exe --benchmark` prüfst du den Bildtakt in einem unsichtbaren Fenster. Die fünf Durchläufe zeigen eine Fahrt über das Dock im Dashboard, die geöffnete Insel mit Timer, die kompakte Taskleiste, schnelle Menüwechsel und die gleichzeitige Aktualisierung beider Grafikflächen. Die Datei `luma-benchmark.log` enthält für jeweils zwei Sekunden nach 700 ms Aufwärmzeit die Abstände zwischen den Zeichenstarts inklusive Grafikübergabe und Nachrichtenverarbeitung. Der Wert p95 gibt die Zeit an, die 95 Prozent dieser Abstände höchstens dauern. Die Messung erfasst keine tatsächlich am Monitor ausgegebenen Bilder. Du kannst sie bei laufender Luma-Leiste ausführen.

Bei einem lokalen Vergleich mit 2880 × 1800 Pixeln, 200 % Skalierung und 100 Hz ergaben sich folgende Zeitabstände in Millisekunden. Jeder Eintrag zeigt den Median und in Klammern p95. Die Werte hängen vom Gerät und der momentanen Auslastung ab.

| Test im unsichtbaren Fenster | 0.3.0 | 0.4.0 | 0.5.0 | 0.6.0 |
| --- | ---: | ---: | ---: | ---: |
| Dashboard und Dock | 20,80 (31,95) | 10,00 (10,26) | 10,04 (10,34) | 10,03 (10,38) |
| Geöffnete Insel mit Timer | 49,54 (55,75) | 10,01 (10,34) | 10,02 (10,42) | 10,00 (10,33) |
| Kompakte Taskleiste | 24,10 (31,03) | 10,00 (10,33) | 10,01 (10,31) | 10,00 (10,23) |
| Menüwechsel | – | 10,00 (10,32) | 10,02 (10,39) | 9,99 (10,39) |

Der lokale Test von Version 0.10.0 bei 2880 × 1800 Pixeln und 200 % Skalierung erreichte in den fünf Durchläufen im Mittel jeweils 100 Zeichenstarts pro Sekunde. Bei gleichzeitig bewegtem Desktop und Dock lag der Median bei 10,00 ms und p95 bei 10,38 ms. Im kompakten Dock lag p95 bei 10,40 ms. Von 1.000 gemessenen Intervallen dauerte keines länger als 20 ms. Diese Werte betreffen den Test im unsichtbaren Fenster.

Ab Version 0.6.0 meldet Windows einen Wechsel des Vordergrundfensters direkt an Luma. Bei fehlender Ereignismeldung bleibt die periodische Abfrage aktiv. Die Oberfläche wacht bei neuen Suchergebnissen, Fenstern und Symbolen sofort auf. Unveränderte Widgets hinter einem offenen Menü bleiben als Textur im Grafikspeicher. Die App-Suche bereitet Kleinbuchstaben einmal beim Einlesen vor und gibt Verweise auf die Einträge nach Trefferqualität gruppiert zurück.

Derselbe Suchtest mit 5.000 synthetischen Einträgen lief lokal in beiden Release-Builds. Die Tabelle zeigt den Median von 200 Filtervorgängen nach 20 Aufwärmdurchläufen. Der Test umfasst das Erstellen der Trefferliste. Er misst weder die Erstindizierung noch die Zeit für die Bildausgabe.

| Suchtext | Treffer | 0.5.0 | 0.6.0 |
| --- | ---: | ---: | ---: |
| Leer | 5.000 | 1.045,9 µs | 86,5 µs |
| sp | 1.250 | 592,7 µs | 164,7 µs |
| spiel 24 | 89 | 434,3 µs | 160,2 µs |

Die Öffnungsanimation des Startmenüs erreicht im Modell mit festen 10-ms-Schritten 90 % des Federwegs nach 110 ms. In Version 0.5.0 waren es 160 ms. Die Tabelle dokumentiert den damaligen Vergleich.

Beim Test mit dem sichtbaren Dock in Version 0.5.0 erfasste Luma während der Bewegung 201 Neuzeichnungen in 2,009 Sekunden. Ein späteres ruhiges Intervall über 2,204 Sekunden enthielt keine Neuzeichnungen. Die Messung betrifft den Renderer der App. Die Zahl der physisch angezeigten Bilder kann abweichen.

Für eine lokale Leistungsmessung startet `.\Luma.exe --profile` eine neue Instanz mit Protokollierung. Eine bereits laufende Instanz muss dafür zuerst beendet werden. Die Datei `luma-profile.log` enthält alle zwei Sekunden CPU-Zeit, Ansicht und Bildzähler. Die Protokollierung endet beim Beenden von Luma. Beim normalen Start bleibt sie aus. Mit `.\Luma.exe --dock --profile --sweep` läuft beim Start ein 6,5-sekündiger Bewegungstest auf der sichtbaren Leiste. Er verändert den Mauszeiger nicht und endet bei eigener Eingabe im Dock.

## Aus dem Quellcode bauen

Vorausgesetzt sind Rust Stable für `x86_64-pc-windows-msvc`, die Visual Studio C++ Build Tools als Linker-Toolchain und das Windows SDK. Desktop, Capture und ihr Build-Skript sind in Rust geschrieben. Für die separate Server-App siehe [Build mit .NET](../Server/README.md#entwicklung). Für das EXE-Symbol verwendet das Build-Skript den Windows-Ressourcencompiler. Der Build benötigt keinen WebView und keine Node-Laufzeit.

```powershell
cargo build --locked --release
cargo test --locked --release
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
.\target\release\Luma.exe --test
.\target\release\Luma.exe --preview
.\target\release\LumaCapture.exe --capture-preview
```

Die Vorschau von Capture verwendet ausschließlich das mitgelieferte Wellenbild. Mit `LumaCapture.exe --capture-preview --motion` entstehen 360 Einzelbilder im Ordner `target\capture-motion`. Sie rendert den Editor und schreibt separat die ausgewählte Fläche mit einem Pfeil als PNG. Die Tests prüfen unter anderem die Übernahme eines künstlichen GDI-Bilds, den exakten Ausschnitt bei 200 % Skalierung, deckende Schwärzung, die Zeilenfolge für die Zwischenablage und die Schaltflächen im unsichtbaren Editor. Die Tests ändern die Zwischenablage nicht. Ein temporäres Fenster prüft die Rücknahme der Rundung und die Zielposition nach 20 Bewegungsschritten.

Der Windows-Test verwendet ein unsichtbares Fenster. Er prüft die lokale Indizierung, Eingabepfade, klickbare Fensterregionen und die Darstellungsmodi. In 32 Wechseln prüft er zusätzlich das Zusammenspiel beider Grafikflächen, den Klick auf das Spiele-Widget und das Freigeben der Desktopfläche. Zusätzlich prüft er 24 simulierte Wechsel der Arbeitsfläche und 24 Wechsel ins Dashboard und zurück. Er prüft in 16 weiteren Durchgängen, ob beim Umschalten des Infobereichs im Testmodell dieselbe Desktopfläche erhalten bleibt. Für die Startprüfung erzeugt Luma eine temporäre Verknüpfung auf sich selbst, startet darüber `Luma.exe --status` und entfernt die Testdateien. Der Test konfiguriert den Dateidialog ohne ihn anzuzeigen. Er schreibt Messwerte in `luma-test.log`. Der Bildtest prüft außerdem die Schalter und den Weg vom Dock zum Schließen-Knopf bei ausgeblendeter Notch. Er rendert mit festen Beispieldaten in `preview`. Mit `--motion --startup` erzeugst du 150 Bilder der Spielstartvorschau in `target\startup-motion`. Mit `--motion` erzeugst du 600 Einzelbilder für die Animation mit 60 Bildern pro Sekunde in `target\motion`. Die Tests öffnen keine fremden Apps und ändern keine Audio- oder Desktop-Einstellungen.

Der optionale Integrationstest `cargo test --release --locked own_window_across_two_desktops -- --ignored` setzt zwei vorhandene virtuelle Windows-Desktops voraus. Er verschiebt ein eigenes temporäres Testfenster dreimal auf den zweiten Desktop und zurück. Der angezeigte Desktop bleibt während des Tests gleich.

## Herkunft

Die Grafik- und Windows-Hilfsfunktionen in `gfx.rs`, `apps.rs`, `system.rs` und `paste.rs` basieren auf dem lokalen Rust-Projekt `nova-taskleiste`. Luma ist eigenständig baubar. Alle für den Build benötigten Module liegen in diesem Repository.

Die Gestaltung orientiert sich an [Apple Materials](https://developer.apple.com/design/human-interface-guidelines/materials), [Meet Liquid Glass](https://developer.apple.com/videos/play/wwdc2025/219/), [Google Gemini Visual Design](https://design.google/library/gemini-ai-visual-design) und [Material 3 Expressive](https://design.google/library/expressive-material-design-google-research). Die Windows-Integration verwendet [HostBackdropBrush](https://learn.microsoft.com/en-us/uwp/api/windows.ui.composition.compositor.createhostbackdropbrush), [Windows-Einstellungslinks](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings) und die installierte Schrift [Segoe Fluent Icons](https://learn.microsoft.com/en-us/windows/apps/design/iconography/segoe-fluent-icons-font). Apple- und Google-UI-Quellcode wurde nicht eingebunden. Das eigenständige Hintergrundbild [Brandung](../assets/Brandung.png) entstand mit dem integrierten Imagegen-Tool. Der [vollständige Prompt](../assets/Brandung.txt) liegt bei.
