<p align="center"><img src="docs/bilder/banner.png" alt="Platini: Trophäen mit Platin für deine PC-Spiele, für Windows, Linux und macOS"></p>

<p align="center">
  <a href="../../actions/workflows/ci.yml"><img src="../../actions/workflows/ci.yml/badge.svg" alt="Status der Tests"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/Lizenz-MIT-0b46c4" alt="MIT-Lizenz"></a>
  <img src="https://img.shields.io/badge/Windows%20%7C%20Linux%20%7C%20macOS-04123d" alt="Windows, Linux und macOS">
</p>

Platini erkennt, welches Spiel du startest, und gibt dir dafür Trophäen in Bronze, Silber und Gold. Hast du alle, kommt Platin. Bei Steam-Spielen sind das die echten Erfolge des Spiels. Alles bleibt auf deinem Rechner, ohne Konto und ohne Cloud.

<p align="center"><img src="docs/bilder/popup.png" width="430" alt="Animation: Erst erscheint das Popup einer Bronze-Trophäe, dann das glänzende Popup einer Platin-Trophäe"></p>

## Herunterladen und starten

| System | Datei |
| --- | --- |
| Windows 10 und 11 | [**Platini-Windows-Setup.exe**](../../releases/latest/download/Platini-Windows-Setup.exe) oder ohne Installation [Platini-Windows-Portable.exe](../../releases/latest/download/Platini-Windows-Portable.exe) (braucht WebView2, in Windows 11 enthalten) |
| Linux (x86_64) | [**Platini-Linux.AppImage**](../../releases/latest/download/Platini-Linux.AppImage) |
| macOS (Intel und Apple Silicon) | [**Platini-macOS.dmg**](../../releases/latest/download/Platini-macOS.dmg) |

Die Dateien sind nicht mit einem gekauften Zertifikat signiert. Windows und macOS warnen deshalb beim ersten Start.

### Windows

1. `Platini-Windows-Setup.exe` herunterladen und doppelklicken.
2. Erscheint „Der Computer wurde durch Windows geschützt“, auf **Weitere Informationen** und dann **Trotzdem ausführen** klicken.
3. Platini danach über das Startmenü öffnen.

Blockiert die „Smart App Control“ von Windows 11 die Datei, gibt es kein „Trotzdem ausführen“. Eine Ausnahme für einzelne Programme bietet Windows dort nicht an.

### Linux

```sh
cd ~/Downloads
chmod +x Platini-Linux.AppImage
./Platini-Linux.AppImage
```

Statt im Terminal geht es auch im Dateimanager: Rechtsklick, Eigenschaften, das Ausführen als Programm erlauben, dann doppelklicken. Meldet das System, dass FUSE fehlt, starte es so:

```sh
./Platini-Linux.AppImage --appimage-extract-and-run
```

Gebaut wird auf Ubuntu 24.04. Deutlich ältere Systeme können zu alte Bibliotheken haben.

### macOS

1. `Platini-macOS.dmg` öffnen und **Platini** in den Ordner **Programme** ziehen.
2. Platini einmal starten. macOS blockiert es. Im Hinweis auf **Fertig** klicken, nicht auf „In den Papierkorb legen“.
3. Innerhalb einer Stunde **Systemeinstellungen → Datenschutz & Sicherheit** öffnen, nach unten scrollen und bei Platini auf **Dennoch öffnen** klicken. Danach bestätigen und das Mac-Passwort eingeben.

## Danach

Lass Platini laufen und starte dein Spiel. Schließt du das Fenster, wartet Platini im Infobereich weiter. `Alt+P` oder ein erneuter Start von Platini holt es zurück.

Am besten läuft das Spiel im **randlosen Fenstermodus**, weil exklusives Vollbild das Popup verdecken kann.

![Übersicht mit Level, Trophäenschrank, zuletzt gespielten Spielen und der Liste der Trophäen](docs/bilder/uebersicht.png)

## Welche Trophäen bekommt ein Spiel?

| Spiel | Trophäen |
| --- | --- |
| Steam-Spiel mit Erfolgen | Die echten Erfolge des Spiels, wenn vorhanden auf Deutsch |
| GOG-Spiel über Heroic mit Comet | Die echten Erfolge des Spiels |
| Alle anderen, zum Beispiel Epic, Rockstar, Ubisoft, Lutris, Faugus, Minecraft, einzelne EXE-Dateien und Steam-Spiele ohne Erfolge | Acht Ziele für Spielzeit und Spieltage plus Platin |

Die Spiele in der letzten Zeile legen keine Erfolge ab, die Platini lesen kann. Eigene Trophäen für sie gehen über [Log-Dateien](docs/handbuch.md#events-aus-log-dateien-emulatoren-mods-skripte), die [lokale Schnittstelle](docs/handbuch.md#events-aus-einem-spiel-auslösen) oder ein [eigenes Set](docs/handbuch.md#eigenes-trophäen-set).

## Was noch drin ist

<table>
  <tr>
    <td width="50%"><img src="docs/bilder/platin-card.png" alt="Platin-Card mit Spieltitel, Trophäen je Stufe, Spielzeit und Platin-Trophäe"></td>
    <td width="50%"><img src="docs/bilder/mini-hud.png" alt="Mini-HUD mit drei angepinnten Trophäen und ihrem Fortschritt"></td>
  </tr>
  <tr>
    <td><b>Platin-Card:</b> ein Bild zum Teilen, 1600 × 900 Pixel</td>
    <td><b>Mini-HUD:</b> angepinnte Trophäen über dem Spiel, ein- und ausblenden mit <code>Alt+H</code></td>
  </tr>
</table>

- Level 1 bis 999, berechnet aus allen verdienten Trophäen
- Mehrere Profile mit eigenem Fortschritt
- Automatischer Screenshot im Moment der Platin-Trophäe, abschaltbar
- Versteckte Trophäen mit Spoiler-Schutz
- HTTP-API, WebSocket und Kommandozeile für Mods und Skripte, nur auf dem eigenen Rechner erreichbar

## Mehr

- [Handbuch](docs/handbuch.md): Bedienung, Profile, eigene Sets, Log-Watcher, Schnittstelle, Spielstand
- [Selbst bauen](docs/bauen.md): Voraussetzungen, Befehle, eigene Sounds
- [Mitmachen](CONTRIBUTING.md) und [Sicherheit](SECURITY.md)

Gebaut mit Tauri v2, Rust, SQLite, React und Tailwind.

## Lizenz und Marken

Der Quelltext, die Grafiken und die mitgelieferten Sounds stehen unter der [MIT-Lizenz](LICENSE). Die Sounds berechnet `scripts/synthesize_sounds.mjs`, die Trophäen sind eigene Vektorgrafiken. Die eingebundenen Bibliotheken haben eigene Lizenzen.

Platini ist ein unabhängiges Projekt und steht in keiner Verbindung zu Sony, Valve, Epic Games, GOG, Ubisoft, Rockstar Games, Mojang, Heroic Games Launcher, Lutris, Faugus Launcher, RetroArch oder ElevenLabs. Alle genannten Marken gehören ihren Inhabern.
