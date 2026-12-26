<p align="center"><img src="docs/images/title.png" alt="Platini: Go for platinum. On your PC, too. Next to it, cups in bronze, silver and gold, with the glowing platinum trophy in the middle"></p>

<p align="center">
  <a href="#download"><b>Download</b></a> &nbsp;·&nbsp;
  <a href="#getting-started"><b>Getting started</b></a> &nbsp;·&nbsp;
  <a href="#which-trophies-does-my-game-get"><b>Trophies</b></a> &nbsp;·&nbsp;
  <a href="#discord"><b>Discord</b></a> &nbsp;·&nbsp;
  <a href="docs/manual.md"><b>Manual</b></a>
</p>

<p align="center">
  <a href="../../actions/workflows/ci.yml"><img src="../../actions/workflows/ci.yml/badge.svg" alt="Test status"></a>
  <a href="#made-with-claude"><img src="https://img.shields.io/badge/made_with-Claude-d97757" alt="Made with Claude"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-0b56d6" alt="MIT license"></a>
</p>

Start a game, and Platini detects it and awards trophies in bronze, silver and gold. Earn them all and you get **platinum**. For Steam games, these are the game's real achievements. Platini needs no account, and your progress stays on your computer.

<p align="center"><a href="docs/images/trailer.mp4"><img src="docs/images/trailer.webp" width="100%" alt="Animated trailer: the profile switches to level 310, the mini HUD counts from 42 to 50, popups for bronze, silver and gold appear, then the platinum trophy with screenshot and card"></a></p>
<p align="center"><a href="docs/images/trailer.mp4"><b>▶ Watch the trailer with sound</b></a> (30 seconds)<br><sub>Everything you see of Platini is the real app. The game, profiles and playtimes are made up for the trailer.</sub></p>

> [!WARNING]
> **Platini is new and surely still has a few bugs.** If something does not work, [report it](../../issues/new/choose) and tell us which system and which game you use.

> [!NOTE]
> The interface is available in English and German and follows your system language.

## Download

<p align="center">
  <a href="../../releases/latest/download/Platini-Windows-Setup.exe"><img src="docs/images/download-windows.png" width="32%" alt="Download for Windows 10 and 11 (EXE)"></a>
  <a href="../../releases/latest/download/Platini-Linux.AppImage"><img src="docs/images/download-linux.png" width="32%" alt="Download for Linux (AppImage, x86_64)"></a>
  <a href="../../releases/latest/download/Platini-macOS.dmg"><img src="docs/images/download-macos.png" width="32%" alt="Download for macOS (DMG, Intel and Apple Silicon)"></a>
</p>

Prefer not to install anything? There is a [portable EXE](../../releases/latest/download/Platini-Windows-Portable.exe) for Windows. It needs WebView2, which is part of Windows 11.

## Discord

Get help, report bugs and show off your platinum trophies:

- 🌍 **International server (English):** [discord.gg/ykWtsSf4YQ](https://discord.gg/ykWtsSf4YQ)
- 🇩🇪 **German server (Deutsch):** [discord.gg/JuMCB4ApW4](https://discord.gg/JuMCB4ApW4)

## Getting started

Windows and macOS show a warning on first launch because the files have no paid certificate. Open the section for your system:

<details open>
<summary><b>Windows</b></summary>

1. Download `Platini-Windows-Setup.exe` and double-click it.
2. If “Windows protected your PC” appears, click **More info** and then **Run anyway**.
3. Open Platini from the Start menu.

If Smart App Control in Windows 11 blocks the file, there is no “Run anyway”. Windows does not offer exceptions for single programs there.

</details>

<details>
<summary><b>Linux</b></summary>

```sh
cd ~/Downloads
chmod +x Platini-Linux.AppImage
./Platini-Linux.AppImage
```

You can also use your file manager: right-click, Properties, allow running as a program, then double-click. If the system says FUSE is missing, start it like this:

```sh
./Platini-Linux.AppImage --appimage-extract-and-run
```

It is built on Ubuntu 24.04. The libraries on much older systems may be too old.

</details>

<details>
<summary><b>macOS</b></summary>

1. Open `Platini-macOS.dmg` and drag **Platini** into the **Applications** folder.
2. Start Platini once. macOS blocks it. Click **Done** in the message, not “Move to Trash”.
3. Within an hour, open **System Settings → Privacy & Security**, scroll down and click **Open Anyway** next to Platini. Then confirm and enter your Mac password.

</details>

Keep Platini running and start your game, ideally in **borderless window mode**, because exclusive fullscreen can cover the popup. When you close the window, Platini keeps waiting in the tray. `Alt+P` or starting it again brings it back.

## Four tiers up to platinum

<p align="center"><img src="docs/images/tiers.png" alt="Bronze is worth 15 points, silver 30, gold 90 and platinum 300"></p>

Platini turns the points from all your games into a level from 1 to 999.

## Which trophies does my game get?

| Your game | Your trophies |
| --- | --- |
| **Steam** | The game's real achievements. If the game is also on PS5, PS4 or PS3, with the tiers and the platinum trophy from PlayStation |
| **GOG** through Heroic with Comet | The same as for Steam |
| **Everything else**, such as Epic, Rockstar, Ubisoft, Lutris, Faugus, Minecraft or a single EXE | Eight goals for playtime and days played, plus platinum |

Steam games without achievements get the eight goals, too. Want more? Build your [own set](docs/manual.md#your-own-trophy-set), read [log files](docs/manual.md#events-from-log-files-emulators-mods-scripts) or trigger trophies through the [local API](docs/manual.md#triggering-events-from-a-game).

## Your trophy cabinet

<p align="center"><img src="docs/images/app.png" alt="Main window with level, progress, trophies and recently played games"></p>

<table>
  <tr>
    <td width="50%"><img src="docs/images/platinum-card.png" alt="Platinum card with game title, trophies per tier, playtime and platinum trophy"></td>
    <td width="50%"><img src="docs/images/mini-hud.png" alt="Mini HUD with two pinned trophies and their progress"></td>
  </tr>
  <tr>
    <td valign="top"><b>Platinum card</b><br>Your platinum as an image to share, 1600 × 900 pixels</td>
    <td valign="top"><b>Mini HUD</b><br>Pinned trophies on top of the game, toggled with <code>Alt+H</code></td>
  </tr>
  <tr>
    <td valign="top"><b>Platinum screenshot</b><br>Platini captures the moment you earn platinum. You can turn this off.</td>
    <td valign="top"><b>Multiple profiles</b><br>Everyone on the computer has their own progress.</td>
  </tr>
  <tr>
    <td valign="top"><b>Spoiler protection</b><br>Hidden trophies give nothing away until you earn them.</td>
    <td valign="top"><b>For tinkerers</b><br>HTTP API, WebSocket and command line, reachable only from your own computer</td>
  </tr>
</table>

## Made with Claude

Platini was made with [Claude](https://claude.com/claude-code), the AI by Anthropic. Claude created the code, the texts, the trophy sounds and the graphics, including the 3D cups on this page, made in Blender. The music in the trailer was made with Suno. Automated tests run on Windows, Linux and macOS with every change. There can still be bugs.

## Contributing and building

Platini is built with Tauri v2, Rust, SQLite, React and Tailwind. [Building Platini](docs/building.md) explains how to build it and how to record the trailer. Ideas and improvements are welcome, see [Contributing](CONTRIBUTING.md). Please report vulnerabilities as described in [Security](SECURITY.md).

## License and trademarks

The source code, the graphics and the included trophy sounds are under the [MIT license](LICENSE). The sounds are computed by `scripts/synthesize_sounds.mjs`, and the trophies are original vector graphics. The music in the trailer is not covered by the MIT license. Bundled libraries have their own licenses. The PlayStation tiers come from the dataset [Gaming Profiles 2025](https://www.kaggle.com/datasets/artyomkruglov/gaming-profiles-2025-steam-playstation-xbox) by Artyom Kruglov, published under CC0. The names of the platinum trophies belong to the publishers of the games.

Platini is an independent project and is not affiliated with Sony, Valve, Epic Games, GOG, Ubisoft, Rockstar Games, Mojang, Heroic Games Launcher, Lutris, Faugus Launcher, RetroArch, ElevenLabs, Suno or Anthropic. All trademarks belong to their owners.
