# Building Platini

## Requirements

Everywhere: [Node.js](https://nodejs.org) 22.12 or later and [Rust](https://rustup.rs) (stable). In addition:

**Windows:** Visual Studio Build Tools with “Desktop development with C++”. WebView2 is part of Windows 11.

**macOS:**

```sh
xcode-select --install
```

**Linux (Debian/Ubuntu):**

```sh
sudo apt install build-essential curl file libwebkit2gtk-4.1-dev libssl-dev libxdo-dev librsvg2-dev libayatana-appindicator3-dev \
  pkg-config libclang-dev libxcb1-dev libxrandr-dev libdbus-1-dev libpipewire-0.3-dev libwayland-dev
```

The [Tauri documentation](https://v2.tauri.app/start/prerequisites/) lists the packages for other distributions.

## Run, test, build

The commands are the same on all three systems:

```sh
npm install
npm run tauri dev
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build
```

`npm run build` checks the types and builds the frontend. `npm run tauri build` creates the programs `platini` and `platini-cli` in `src-tauri/target/release/` and the installers in `src-tauri/target/release/bundle/`: MSI and EXE on Windows, APP and DMG on macOS, DEB, RPM and AppImage on Linux. Each package has to be built on its own operating system.

## Trophy sounds

A script computes the four sounds in `public/sounds/`:

```sh
npm run synthesize:sounds
```

To use your own sounds, put `bronze.mp3`, `silver.mp3`, `gold.mp3` or `platinum.mp3` into the same folder. MP3 files take precedence over the WAV files. Rebuild the app afterwards, because the sounds are built into it. If a file is missing entirely, Platini plays a built-in fallback sound.

Alternatively, `npm run generate:sounds` creates the MP3s with the [ElevenLabs Sound Effects API](https://elevenlabs.io/docs/api-reference/text-to-sound-effects/convert). Copy `.env.example` to `.env` and enter your API key. Every run uses ElevenLabs credits and replaces existing MP3s. Git ignores MP3s in this folder: check the terms of use before you share a build with such sounds.

## Trailer

Platini can present itself in 30 seconds, with made-up profiles and games. Your own progress is not touched. `Esc` ends the show.

```sh
platini --showcase
```

This turns it into a video. It needs [ffmpeg](https://ffmpeg.org) and takes a few minutes on Windows:

```sh
npm run tauri build -- --no-bundle
npm run trailer
```

The result is `trailer/platini-showcase.mp4`. `npm run trailer -- --check` only tests the sequence, without a video and without ffmpeg. Git ignores the `trailer` folder. The files shown on GitHub are smaller copies in `docs/images`.

**Your own music**, for example from Suno: save the track as `trailer/soundtrack.mp3` and run `npm run trailer` again. A shorter track is repeated, a longer one is cut. Platinum appears at 21.3 seconds, so cut the track to put its drop there. The script evens out the loudness, fades the music in and out and lowers it for each trophy. Check whether your Suno plan allows publishing.

**On Linux and macOS**, record the show in fullscreen with a program such as OBS, because frame-by-frame recording only works on Windows. The script then cuts the recording and replaces the sound. `--start` is the second at which the show begins in your recording:

```sh
npm run trailer -- --video recording.mp4 --start 2.5
```

## Publishing downloads

The workflow [release.yml](../.github/workflows/release.yml) builds the EXE, AppImage and DMG on GitHub and starts each file once as a test. A tag publishes them as a release. Set the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json` first.

```sh
git tag v0.2.0
git push origin v0.2.0
```
