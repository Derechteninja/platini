# Handbuch

Alles, was über [Herunterladen und Starten](../README.md) hinausgeht.

## Bedienung

Ein Klick auf eine Trophäe öffnet die Details. Dort lässt sie sich ans Mini-HUD anpinnen (höchstens 5 offene Trophäen), und bei versteckten Trophäen zeigt „Spoiler trotzdem anzeigen“ Titel und Bedingung.

- **Infobereich:** Beim Schließen läuft Platini im Infobereich weiter und wartet auf Events. Beenden geht über das Menü des Symbols. Unter GNOME braucht das Symbol eine Erweiterung wie „AppIndicator Support“.
- **Tastenkürzel:** `Alt+P` blendet die Übersicht ein und aus, `Alt+H` das Mini-HUD. Beide lassen sich in den Einstellungen ändern. Reagiert ein Kürzel nicht, belegt es vermutlich ein anderes Programm, zum Beispiel ein Fenstermanager wie GlazeWM. Unter Wayland funktionieren globale Kürzel in der Regel nicht.
- **Mini-HUD:** Fixiert lässt es Klicks zum Spiel durch. Zum Verschieben „Mini-HUD fixieren“ in den Einstellungen ausschalten.
- **Platin-Screenshot:** Nur im Moment der Platin-Trophäe nimmt Platini den Bildschirm mit dem Mauszeiger auf und legt das Bild in `screenshots/` im Datenordner ab. Es ist also alles zu sehen, was dort gerade offen ist. macOS fragt dafür nach der Berechtigung „Bildschirmaufnahme“. Unter Wayland hängt es vom Desktop ab; klappt die Aufnahme nicht, zeigt die Übersicht eine Meldung, und die Trophäe zählt trotzdem.
- **Platin-Clip:** Ist ab Werk aus und braucht [ffmpeg](https://ffmpeg.org) im `PATH`. Der Clip zeigt die 10 Sekunden ab der Freischaltung, ohne Ton. Unter Linux geht das nur mit X11.
- **Platin-Card:** Speichert ein PNG mit 1600 × 900 Pixeln im Bilder-Ordner unter `Platini`.

Level 1 bis 999 berechnet sich aus den Punkten aller Sets im aktiven Profil: Bronze 15, Silber 30, Gold 90, Platin 300. Der Stern ist bis Level 299 bronzen, bis 599 silbern, bis 998 golden und auf 999 platin.

## Profile

Ein Profil steht für einen Spieler oder einen eigenen Durchlauf. Getrennt sind Trophäen, Level, Spielzeit, Pins und Platin-Cards. Sets, Einstellungen und Watcher gelten für alle.

Angelegt und umbenannt werden Profile über „Profile“ in der Übersicht. Umschalten geht dort, im Kopf der Übersicht, im Menü des Symbols im Infobereich oder über die Kommandozeile:

```sh
platini-cli profile list
platini-cli profile create "Testlauf"
platini-cli profile switch "Testlauf"
platini-cli profile switch "Spieler"
platini-cli profile delete "Testlauf" --confirm
```

Events, Backups und `platini-cli` beziehen sich immer auf das aktive Profil. `backup import` ergänzt ebenfalls das aktive Profil, auch wenn das Backup aus einem anderen stammt; die Ausgabe nennt beide Namen. Ein vorhandener Spielstand aus der Zeit vor den Profilen wird beim ersten Start zum ersten Profil.

## Spiele und ihre Trophäen

Solange Platini läuft, erkennt es gestartete Spiele ohne Einrichtung und legt für jedes ein eigenes Trophäen-Set an. Alle 5 Sekunden vergleicht es die laufenden Programme mit den Spielelisten der Launcher.

Woher die Trophäen kommen, hängt vom Spiel ab:

| Spiel | Trophäen |
| --- | --- |
| Steam-Spiel mit Erfolgen | Die echten Erfolge des Spiels, wenn vorhanden auf Deutsch. Platini liest dazu `appcache/stats` im Steam-Ordner. |
| GOG-Spiel über Heroic | Die echten Erfolge aus der Datenbank von Comet. Dafür muss Comet in Heroic für das Spiel aktiv sein. |
| Alle anderen, etwa von Rockstar, Epic oder als einzelne EXE | Acht Meilensteine für Spielzeit und Spieltage plus Platin |

- Diese anderen Spiele legen keine Erfolge ab, die Platini lesen kann. Was im Spiel passiert, erfährt es dort nur über einen [Log-Watcher](#events-aus-log-dateien-emulatoren-mods-skripte) oder die [Schnittstelle](#events-aus-einem-spiel-auslösen).
- Erfolge von früher übernimmt Platini mit ihrem Datum und ohne Einblendung.
- Die Stufe richtet sich nach der Seltenheit: unter 5 % der Spieler Gold, unter 20 % Silber, sonst Bronze. Fehlt die Angabe auf dem Rechner, schätzt Platini sie nach der Position in der Liste. Eine einmal vergebene Stufe bleibt.
- Platini fragt dafür nichts im Internet ab und ändert keine Dateien der Launcher.

Diese Quellen liest Platini:

| Launcher | Systeme | Gelesene Dateien |
| --- | --- | --- |
| Steam | Linux (auch Flatpak), Windows, macOS | `steamapps/libraryfolders.vdf`, `appmanifest_*.acf` |
| Epic Games | Windows, macOS | `Manifests/*.item` |
| GOG, Ubisoft, Rockstar | Windows | Registry |
| Heroic | Linux (auch Flatpak), Windows, macOS | `installed.json` von Epic, GOG und Amazon, `sideload_apps/library.json` |
| Lutris | Linux (auch Flatpak) | `pga.db`, `games/*.yml` |
| Faugus | Linux (auch Flatpak) | `games.json` |
| Minecraft (Java) | Linux, Windows, macOS | Befehlszeile des Prozesses |
| Ohne Launcher | Linux (auch über Wine), Windows, macOS | Typische Dateien neben dem Programm, zum Beispiel `UnityPlayer.dll`, `steam_api64.dll` oder `goggame-*.info`. Dazu kommen die Spieleliste von Windows und die App-Kategorie unter macOS. |

- Eine Sitzung zählt ab 10 Sekunden. Startet das Spiel innerhalb von 60 Sekunden neu, läuft dieselbe Sitzung weiter. Die Pause und der Ruhezustand des Rechners zählen nicht als Spielzeit.
- Heißt ein Spiel genauso wie ein Trophäen-Set, das du selbst angelegt hast, gehört es zu diesem Set. Ändern kannst du das auf der Karte unter „Zuletzt gespielt“. Dort lässt sich auch ein Programm ausnehmen, das Platini fälschlich für ein Spiel hält.
- Meldet ein Spiel seine Zeit zusätzlich selbst über `/api/v1/playtime`, gilt der höhere der beiden Werte.
- Liegt Steam unter Windows nicht in `Program Files (x86)`, findet Platini es, sobald Steam läuft.
- Die Erfassung und die Einblendungen lassen sich in den Einstellungen abschalten.

Der WebSocket-Stream meldet Sitzungen als `{"type": "session_start", "profile_id": 1, "game_id": "steam:620", "title": "...", "started_at": 1790000000, "seconds": 10}` und `session_stop`.

## Events aus Log-Dateien (Emulatoren, Mods, Skripte)

Ein Watcher liest neue Zeilen einer Log-Datei und macht daraus Events. Lege dafür im Datenordner unter `watchers/` eine JSON-Datei an, zum Beispiel `retroarch.json`:

```json
{
  "name": "RetroArch",
  "set_id": "demo",
  "log": "~/.config/retroarch/logs/retroarch.log",
  "rules": [
    { "pattern": "Boss defeated", "event": "first_boss" },
    { "pattern": "enemies killed: (\\d+)", "event": "defeat_100", "amount": "$1" },
    { "pattern": "^UNLOCK (?P<slug>\\w+)", "event": "$slug" }
  ]
}
```

- `pattern` ist ein regulärer Ausdruck in [Rust-Syntax](https://docs.rs/regex/latest/regex/#syntax). In JSON wird jeder Backslash verdoppelt. Pro Zeile gilt die erste passende Regel.
- `event` und `amount` können Gruppen aus dem Muster einsetzen. Folgt auf eine Gruppe direkt Text, schreibe `${1}`. Ohne `amount` zählt 1.
- Ein relativer Pfad in `log` zählt ab `logs/` im Datenordner. `"enabled": false` schaltet den Watcher ab.
- Beim ersten Mal beginnt Platini am Ende der Datei. Danach merkt es sich die Position, auch über Neustarts. Wird das Log geleert oder neu angelegt, beginnt es von vorn.
- Die Logs müssen als UTF-8 oder ASCII gespeichert sein.

**Ordner freigeben:** Gelesen wird nur aus `logs/` im Datenordner und aus Ordnern, die du freigibst, entweder unter „Log-Watcher“ in der Übersicht oder so:

```sh
platini-cli watcher allow ~/.config/retroarch/logs
```

**Erst testen:** Der Probelauf zeigt, welche Zeilen welches Event auslösen würden, und speichert nichts. In der Übersicht geht das unter „Log-Watcher“ mit eingefügten Zeilen oder dem echten Log, auf der Kommandozeile so:

```sh
platini-cli watcher list
platini-cli watcher test retroarch
platini-cli watcher test retroarch beispiel.log
```

Grenzen: 50 Watcher, 100 Regeln je Watcher, 512 Zeichen je Muster, 8 KB je Zeile. Längere Zeilen werden übersprungen.

## Events aus einem Spiel auslösen

Läuft Platini, erscheint das Popup oben rechts über dem Spiel. Läuft es nicht, kommen verpasste Popups beim nächsten Start; einen Platin-Screenshot gibt es dann nicht.

Das Spiel sollte im randlosen Fenstermodus laufen, weil exklusives Vollbild andere Fenster verdecken kann. Unter Linux mit Wayland dürfen Programme ihre Fenster nicht selbst platzieren, dort können Popup und HUD an anderer Stelle erscheinen.

Für alle Wege gilt:

- Der Event-Name ist der `slug` der Trophäe.
- Eine Trophäe wird nur einmal freigeschaltet und gemeldet. Bei Fortschritts-Trophäen zählt aber jeder Aufruf, also pro Spielereignis nur einmal senden.
- Für Platin gibt es kein Event.

### HTTP und WebSocket

Solange die App läuft, hört sie auf `127.0.0.1:47821`. Der Port steht in den Einstellungen. Jede Anfrage braucht das Token aus der Datei `api-token` im Datenordner, die Platini beim ersten Start anlegt.

| Methode | Pfad | Zweck |
| --- | --- | --- |
| POST | `/api/v1/events` | Event melden: `set_id`, `event_key`, `amount` (ohne Angabe 1) |
| POST | `/api/v1/webhook` | Mehrere Events auf einmal, mit Probelauf (siehe unten) |
| POST | `/api/v1/playtime` | Gespielte Zeit addieren: `set_id`, `seconds` (1 bis 86400) |
| GET | `/api/v1/sets` | Alle Sets mit Trophäen und Fortschritt |
| GET | `/api/v1/profile` | Spielername, Level, Punkte, Trophäen je Stufe |
| WS | `/api/v1/stream` | Live-Ereignisse |

Linux:

```sh
curl http://127.0.0.1:47821/api/v1/events \
  -H "Authorization: Bearer $(cat ~/.local/share/platini/api-token)" \
  -H "Content-Type: application/json" \
  -d '{ "set_id": "demo", "event_key": "defeat_100", "amount": 5 }'
```

macOS: derselbe Aufruf mit `"$HOME/Library/Application Support/Platini/api-token"` als Token-Datei.

Windows (PowerShell):

```powershell
$token = Get-Content "$env:APPDATA\Platini\api-token"
Invoke-RestMethod http://127.0.0.1:47821/api/v1/events -Method Post -Headers @{ Authorization = "Bearer $token" } -ContentType "application/json" -Body '{ "set_id": "demo", "event_key": "defeat_100", "amount": 5 }'
```

Die Antwort lautet `{"unlocked": [...]}` mit den Trophäen, die dieser Aufruf freigeschaltet hat. Fehler kommen als `{"error": "..."}`: Status 401 bei falschem Token, 403 bei fremdem `Host` oder `Origin`, 429 bei mehr als 100 Anfragen pro Sekunde, 400 bei unbekanntem Set oder Event. Ist der Aufbau der Anfrage falsch, enthält sie unbekannte Felder oder mehr als 64 KB, antwortet der Server mit 400, 413, 415 oder 422 und reinem Text.

Wer beim WebSocket keine Header setzen kann, hängt das Token an: `ws://127.0.0.1:47821/api/v1/stream?token=...`. Das geht nur beim Stream und im Browser nur von Seiten, die selbst auf `http://localhost` oder `http://127.0.0.1` liegen. Jede Nachricht hat die Form `{"type": "progress", "set_id": "demo", "trophy": {...}}`; bei einer Freischaltung ist `type` gleich `unlock`. Als Spielzeit gilt der höhere Wert aus erkannter und über `playtime` gemeldeter Zeit.

#### Webhook für Skripte

```sh
curl http://127.0.0.1:47821/api/v1/webhook \
  -H "Authorization: Bearer $(cat ~/.local/share/platini/api-token)" \
  -H "Content-Type: application/json" \
  -d '{ "source": "mein-skript", "dry_run": true, "events": [{ "set_id": "demo", "event_key": "defeat_100", "amount": 5 }] }'
```

Der Webhook übernimmt alle Events oder keines. Mit `"dry_run": true` prüft er sie nur und nennt die Trophäen, die er freischalten würde. Erlaubt sind 1 bis 50 Events, 64 KB je Anfrage und eine `amount` bis 1000000. Unbekannte Felder lehnt er ab. Nach 30 schnellen Anfragen sind es höchstens 5 pro Sekunde, darüber antwortet er mit Status 429.

### platini-cli

Funktioniert bis auf `webhook` auch, wenn die App nicht läuft:

```sh
platini-cli emit demo defeat_100 --amount 5
platini-cli emit demo defeat_100 --amount 5 --dry-run
platini-cli webhook demo first_boss --dry-run
platini-cli unlock demo first_boss
platini-cli status
platini-cli status demo
platini-cli reset demo --confirm
platini-cli import mein-spiel.json
platini-cli backup export sicherung.json
platini-cli backup import sicherung.json
```

- `emit` und `unlock` geben ein JSON-Array der freigeschalteten Trophäen aus. Bei einem Fehler ist der Exit-Code ungleich 0.
- `webhook` schickt das Event an die laufende App, statt direkt in die Datenbank zu schreiben. So lässt sich die Schnittstelle prüfen.
- `reset` löscht den Fortschritt des Sets im aktiven Profil, die Screenshot-Dateien bleiben.
- `backup export` überschreibt keine vorhandene Datei. Enthalten sind Sets sowie Spielzeit und Fortschritt des aktiven Profils, nicht aber Einstellungen, Watcher, Bilder und Sounds.
- `backup import` ergänzt den vorhandenen Stand. Höherer Fortschritt bleibt erhalten.

Liegt `platini-cli` nicht im `PATH`, gib den vollen Pfad an:

| System | Pfad |
| --- | --- |
| Windows, installiert | `%LOCALAPPDATA%\Platini\platini-cli.exe` |
| macOS, installiert | `/Applications/Platini.app/Contents/MacOS/platini-cli` |
| Linux, AppImage | `./Platini-Linux.AppImage status` statt `platini-cli status` |
| Linux und macOS, selbst gebaut | `src-tauri/target/release/platini-cli` |
| Windows, selbst gebaut | `src-tauri\target\release\platini-cli.exe` |

`platini emit` und `platini import` funktionieren weiterhin.

## Eigenes Trophäen-Set

Lege im Datenordner unter `sets/` einen Ordner mit einer `trophies.json` an. Platini importiert ihn beim Start und nach jeder Änderung:

```
sets/
  mein-spiel/
    trophies.json
    banner.jpg
    jaeger.png
    jaeger.mp3
```

```json
{
  "id": "mein-spiel",
  "title": "Mein Spiel",
  "banner": "banner.jpg",
  "trophies": [
    { "slug": "platin", "tier": "PLATINUM", "title": "Meister", "description": "Verdiene alles." },
    { "slug": "kills", "tier": "SILVER", "title": "Jäger", "description": "Besiege 100 Gegner.", "target": 100, "icon": "jaeger.png", "sound": "jaeger.mp3" },
    { "slug": "geheim", "tier": "GOLD", "title": "Finder", "description": "Finde den Raum.", "hidden": true },
    { "slug": "dlc_boss", "tier": "GOLD", "title": "Eiskönig", "description": "Besiege den DLC-Boss.", "dlc": true }
  ]
}
```

- `tier` ist `BRONZE`, `SILVER`, `GOLD` oder `PLATINUM`. Platin gibt es höchstens einmal pro Set.
- Mit einem `target` über 1 wird daraus eine Fortschritts-Trophäe.
- Trophäen mit `"dlc": true` zählen nicht für Platin.
- `banner` und `icon` dürfen PNG, JPG, WebP oder SVG sein, `sound` MP3, WAV oder OGG. Die Dateien müssen im Ordner des Sets liegen, auch nach Auflösen von Verknüpfungen, und höchstens 10 MB groß sein. Platini prüft, ob der Inhalt zur Endung passt.
- Grenzen: 200 Ordner, 2000 Trophäen je Set, 1 MB je `trophies.json`, 64 Zeichen für `id` und `slug`, 200 für `title`, 1000 für `description`.
- Ist etwas ungültig, zeigt die Übersicht den Grund, und das Set bleibt unverändert.
- Ein erneuter Import aktualisiert das Set und behält den Spielstand. Trophäen oder Sets, die du aus dem Ordner löschst, bleiben in Platini erhalten.

Ein Set ohne eigene Dateien lässt sich auch mit `platini-cli import mein-spiel.json` laden.

## Spielstand

| System | Datenordner |
| --- | --- |
| Linux | `~/.local/share/platini/` |
| Windows | `%APPDATA%\Platini\` |
| macOS | `~/Library/Application Support/Platini/` |

Darin liegen `platini.db` mit Spielstand und Einstellungen, `signing-key`, `api-token`, `sets/`, `watchers/`, `logs/` und `screenshots/`.

Jeder Eintrag ist signiert, mit einem eigenen Schlüssel je Profil. Von Hand geänderte oder aus einem anderen Profil kopierte Einträge zählen nicht.

**Beim Umzug auf einen anderen Rechner** kopiere `platini.db` und `signing-key` zusammen, bei beendeter App. Fehlt der Schlüssel, startet Platini nicht. Den Grund zeigt `platini-cli status`. Einfacher geht es mit `platini-cli backup export` und `backup import`; ein Backup braucht den Schlüssel nicht.

Was die Schutzmaßnahmen leisten und was nicht, steht in [SECURITY.md](../SECURITY.md).
