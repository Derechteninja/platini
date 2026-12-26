<p align="center"><img src="docs/bilder/titel.png" alt="Platini: Hol dir Platin. Auch auf dem PC. Daneben Pokale in Bronze, Silber und Gold und in der Mitte die leuchtende Platin-Trophäe"></p>

<p align="center">
  <a href="#herunterladen"><b>Herunterladen</b></a> &nbsp;·&nbsp;
  <a href="#so-startest-du-es"><b>Starten</b></a> &nbsp;·&nbsp;
  <a href="#welche-trophäen-bekommt-mein-spiel"><b>Trophäen</b></a> &nbsp;·&nbsp;
  <a href="docs/handbuch.md"><b>Handbuch</b></a>
</p>

<p align="center">
  <a href="../../actions/workflows/ci.yml"><img src="../../actions/workflows/ci.yml/badge.svg" alt="Status der Tests"></a>
  <a href="#mit-claude-gemacht"><img src="https://img.shields.io/badge/gemacht_mit-Claude-d97757" alt="Gemacht mit Claude"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/Lizenz-MIT-0b56d6" alt="MIT-Lizenz"></a>
</p>

Du startest ein Spiel, Platini erkennt es und vergibt Trophäen in Bronze, Silber und Gold. Hast du alle, kommt **Platin**. Bei Steam-Spielen sind das die echten Erfolge des Spiels. Platini braucht kein Konto, und dein Spielstand bleibt auf deinem Rechner.

<p align="center"><img src="docs/bilder/spielszene.png" alt="Animation: In einer Fantasy-Spielszene erscheint oben rechts erst das Popup einer Gold-Trophäe, dann das glänzende Popup der Platin-Trophäe"></p>
<p align="center"><sub>Das Popup ist das echte aus Platini. Das Spiel dahinter ist für dieses Bild erfunden.</sub></p>

> [!WARNING]
> **Platini ist neu und hat bestimmt noch ein paar Bugs.** Wenn etwas nicht klappt, [melde den Fehler](../../issues/new/choose). Schreib dazu, welches System und welches Spiel du benutzt.

## Herunterladen

<p align="center">
  <a href="../../releases/latest/download/Platini-Windows-Setup.exe"><img src="docs/bilder/download-windows.png" width="32%" alt="Für Windows 10 und 11 herunterladen (EXE)"></a>
  <a href="../../releases/latest/download/Platini-Linux.AppImage"><img src="docs/bilder/download-linux.png" width="32%" alt="Für Linux herunterladen (AppImage, x86_64)"></a>
  <a href="../../releases/latest/download/Platini-macOS.dmg"><img src="docs/bilder/download-macos.png" width="32%" alt="Für macOS herunterladen (DMG, Intel und Apple Silicon)"></a>
</p>

Lieber ohne Installation? Für Windows gibt es auch eine [portable EXE](../../releases/latest/download/Platini-Windows-Portable.exe). Sie braucht WebView2, das in Windows 11 enthalten ist.

## So startest du es

Beim ersten Start warnen Windows und macOS, weil die Dateien kein gekauftes Zertifikat haben. Klapp dein System auf:

<details open>
<summary><b>Windows</b></summary>

1. `Platini-Windows-Setup.exe` herunterladen und doppelklicken.
2. Erscheint „Der Computer wurde durch Windows geschützt“, auf **Weitere Informationen** und dann **Trotzdem ausführen** klicken.
3. Platini danach über das Startmenü öffnen.

Blockiert die „Smart App Control“ von Windows 11 die Datei, gibt es kein „Trotzdem ausführen“. Eine Ausnahme für einzelne Programme bietet Windows dort nicht an.

</details>

<details>
<summary><b>Linux</b></summary>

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

</details>

<details>
<summary><b>macOS</b></summary>

1. `Platini-macOS.dmg` öffnen und **Platini** in den Ordner **Programme** ziehen.
2. Platini einmal starten. macOS blockiert es. Im Hinweis auf **Fertig** klicken, nicht auf „In den Papierkorb legen“.
3. Innerhalb einer Stunde **Systemeinstellungen → Datenschutz & Sicherheit** öffnen, nach unten scrollen und bei Platini auf **Dennoch öffnen** klicken. Danach bestätigen und das Mac-Passwort eingeben.

</details>

Lass Platini laufen und starte dein Spiel, am besten im **randlosen Fenstermodus**, weil exklusives Vollbild das Popup verdecken kann. Schließt du das Fenster, wartet Platini im Infobereich weiter. `Alt+P` oder ein erneuter Start holt es zurück.

## Vier Stufen bis Platin

<p align="center"><img src="docs/bilder/stufen.png" alt="Bronze gibt 15 Punkte, Silber 30, Gold 90 und Platin 300"></p>

Aus den Punkten aller Spiele berechnet Platini dein Level von 1 bis 999.

## Welche Trophäen bekommt mein Spiel?

| Dein Spiel | Deine Trophäen |
| --- | --- |
| **Steam** | Die echten Erfolge des Spiels, wenn vorhanden auf Deutsch |
| **GOG** über Heroic mit Comet | Die echten Erfolge des Spiels |
| **Alle anderen**, zum Beispiel Epic, Rockstar, Ubisoft, Lutris, Faugus, Minecraft oder eine einzelne EXE | Acht Ziele für Spielzeit und Spieltage, dazu Platin |

Auch Steam-Spiele ohne Erfolge bekommen die acht Ziele. Du willst mehr? Bau dir ein [eigenes Set](docs/handbuch.md#eigenes-trophäen-set), lies [Log-Dateien](docs/handbuch.md#events-aus-log-dateien-emulatoren-mods-skripte) aus oder löse Trophäen über die [lokale Schnittstelle](docs/handbuch.md#events-aus-einem-spiel-auslösen) aus.

## Dein Trophäenschrank

<p align="center"><img src="docs/bilder/app.png" alt="Hauptfenster mit Level, Fortschritt, Trophäenschrank und den zuletzt gespielten Spielen"></p>

<table>
  <tr>
    <td width="50%"><img src="docs/bilder/platin-card.png" alt="Platin-Card mit Spieltitel, Trophäen je Stufe, Spielzeit und Platin-Trophäe"></td>
    <td width="50%"><img src="docs/bilder/mini-hud.png" alt="Mini-HUD mit drei angepinnten Trophäen und ihrem Fortschritt"></td>
  </tr>
  <tr>
    <td valign="top"><b>Platin-Card</b><br>Dein Platin als Bild zum Teilen, 1600 × 900 Pixel</td>
    <td valign="top"><b>Mini-HUD</b><br>Angepinnte Trophäen über dem Spiel, ein und aus mit <code>Alt+H</code></td>
  </tr>
  <tr>
    <td valign="top"><b>Platin-Screenshot</b><br>Platini hält den Moment fest, in dem du Platin holst. Lässt sich abschalten.</td>
    <td valign="top"><b>Mehrere Profile</b><br>Jeder am Rechner hat seinen eigenen Fortschritt.</td>
  </tr>
  <tr>
    <td valign="top"><b>Spoiler-Schutz</b><br>Versteckte Trophäen verraten nichts, bis du sie hast.</td>
    <td valign="top"><b>Für Bastler</b><br>HTTP-API, WebSocket und Kommandozeile, nur auf dem eigenen Rechner erreichbar</td>
  </tr>
</table>

## Mit Claude gemacht

Platini wurde mit [Claude](https://claude.com/claude-code) gemacht, der KI von Anthropic. Claude hat den Code, die Texte, die Sounds und die Grafiken erstellt, die 3D-Pokale auf dieser Seite in Blender. Automatische Tests laufen bei jeder Änderung auf Windows, Linux und macOS. Fehler können trotzdem drin sein.

## Mitmachen und selbst bauen

Platini besteht aus Tauri v2, Rust, SQLite, React und Tailwind. Wie du es baust, steht unter [Selbst bauen](docs/bauen.md). Ideen und Verbesserungen sind willkommen, siehe [Mitmachen](CONTRIBUTING.md). Sicherheitslücken bitte wie in [Sicherheit](SECURITY.md) beschrieben melden.

## Trailer

Platini führt sich in 30 Sekunden selbst vor, mit erfundenen Profilen und Spielen. Dein Spielstand bleibt dabei unberührt. `Esc` beendet die Vorführung. In den Downloads von Version 0.1.0 fehlt sie noch.

```sh
platini --showcase
```

Ein Video daraus macht dieser Befehl. Er braucht [ffmpeg](https://ffmpeg.org) und unter Windows ein paar Minuten:

```sh
npm run tauri build -- --no-bundle
npm run trailer
```

Das Ergebnis liegt in `trailer/platini-showcase.mp4`. `npm run trailer -- --check` prüft nur den Ablauf, ohne Video und ohne ffmpeg.

<details>
<summary><b>Eigene Musik unterlegen, zum Beispiel aus Suno</b></summary>

<br>

1. Lege den Track als `trailer/soundtrack.mp3` ab. Ein kürzerer wird wiederholt, ein längerer gekürzt.
2. Starte `npm run trailer` noch einmal.

Die Musik wird auf eine einheitliche Lautstärke gebracht, ein- und ausgeblendet und bei jeder Trophäe kurz leiser. Die Trophäen-Sounds kommen aus `public/sounds`: deine [ElevenLabs-Dateien](docs/bauen.md#trophäen-sounds) als MP3, sonst die mitgelieferten WAVs. Prüfe vor dem Veröffentlichen, ob dein Suno-Tarif das erlaubt. Der Ordner `trailer` landet nicht in Git.

</details>

<details>
<summary><b>Trailer unter Linux und macOS</b></summary>

<br>

Das Bild-für-Bild-Verfahren gibt es nur unter Windows. Nimm die Vorführung sonst mit einem Programm wie OBS im Vollbild auf. Das Skript schneidet sie zu und ersetzt den Ton. `--start` ist die Sekunde, in der die Vorführung in deiner Aufnahme beginnt:

```sh
npm run trailer -- --video aufnahme.mp4 --start 2.5
```

</details>

## Lizenz und Marken

Der Quelltext, die Grafiken und die mitgelieferten Sounds stehen unter der [MIT-Lizenz](LICENSE). Die Sounds berechnet `scripts/synthesize_sounds.mjs`, die Trophäen sind eigene Vektorgrafiken. Die eingebundenen Bibliotheken haben eigene Lizenzen.

Platini ist ein unabhängiges Projekt und steht in keiner Verbindung zu Sony, Valve, Epic Games, GOG, Ubisoft, Rockstar Games, Mojang, Heroic Games Launcher, Lutris, Faugus Launcher, RetroArch, ElevenLabs oder Anthropic. Alle genannten Marken gehören ihren Inhabern.
