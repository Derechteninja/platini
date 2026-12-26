# Platini selbst bauen

## Voraussetzungen

Überall: [Node.js](https://nodejs.org) ab Version 22.12 und [Rust](https://rustup.rs) (stable). Zusätzlich:

**Windows:** Visual Studio Build Tools mit „Desktopentwicklung mit C++“. WebView2 ist in Windows 11 enthalten.

**macOS:**

```sh
xcode-select --install
```

**Linux (Debian/Ubuntu):**

```sh
sudo apt install build-essential curl file libwebkit2gtk-4.1-dev libssl-dev libxdo-dev librsvg2-dev libayatana-appindicator3-dev \
  pkg-config libclang-dev libxcb1-dev libxrandr-dev libdbus-1-dev libpipewire-0.3-dev libwayland-dev
```

Pakete für andere Distributionen stehen in der [Tauri-Dokumentation](https://v2.tauri.app/start/prerequisites/).

## Starten, testen, bauen

Die Befehle sind auf allen drei Systemen gleich:

```sh
npm install
npm run tauri dev
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build
```

`npm run build` prüft die Typen und baut das Frontend. `npm run tauri build` erzeugt die Programme `platini` und `platini-cli` in `src-tauri/target/release/` und die Installationspakete in `src-tauri/target/release/bundle/`: MSI und EXE unter Windows, APP und DMG unter macOS, DEB, RPM und AppImage unter Linux. Jedes Paket muss auf seinem eigenen Betriebssystem gebaut werden.

## Trophäen-Sounds

Die vier Sounds in `public/sounds/` berechnet ein Skript:

```sh
npm run synthesize:sounds
```

Für eigene Sounds lege `bronze.mp3`, `silver.mp3`, `gold.mp3` oder `platinum.mp3` in denselben Ordner. MP3-Dateien haben Vorrang vor den WAV-Dateien. Danach die App neu bauen, weil die Sounds fest darin stecken. Fehlt eine Datei ganz, spielt Platini einen eingebauten Ersatzklang.

Alternativ erzeugt `npm run generate:sounds` die MP3s über die [ElevenLabs Sound Effects API](https://elevenlabs.io/docs/api-reference/text-to-sound-effects/convert). Dafür `.env.example` nach `.env` kopieren und den API-Key eintragen. Jeder Lauf verbraucht ElevenLabs-Guthaben und ersetzt vorhandene MP3s. Git ignoriert MP3s in diesem Ordner: Prüfe die Nutzungsbedingungen, bevor du einen Build mit solchen Sounds weitergibst.

## Downloads veröffentlichen

Der Ablauf [release.yml](../.github/workflows/release.yml) baut EXE, AppImage und DMG auf GitHub und startet jede Datei einmal zur Probe. Ein Tag veröffentlicht sie als Release. Die Version steht vorher in `package.json`, `src-tauri/Cargo.toml` und `src-tauri/tauri.conf.json`.

```sh
git tag v0.1.0
git push origin v0.1.0
```
