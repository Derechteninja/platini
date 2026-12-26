# Manual

Everything beyond [download and first launch](../README.md).

> Platini is in German on German systems and in English everywhere else. Trophies that already exist, such as the demo set, keep the language they were created in.

## Using Platini

Click a trophy to open its details. There you can pin it to the mini HUD (up to 5 locked trophies). For hidden trophies, “Show spoiler anyway” reveals the title and condition.

- **Tray:** When you close the window, Platini keeps running in the tray and waits for events. Quit it from the menu of the tray icon. On GNOME, the icon needs an extension such as “AppIndicator Support”.
- **Hotkeys:** `Alt+P` shows and hides the main window, `Alt+H` the mini HUD. You can change both in the settings. If a hotkey does not respond, another program is probably using it, for example a window manager such as GlazeWM. Global hotkeys usually do not work on Wayland.
- **Mini HUD:** While locked, it lets clicks through to the game. To move it, turn off “Lock the mini HUD” in the settings.
- **Platinum screenshot:** Only at the moment you earn platinum, Platini captures the screen with the mouse pointer and saves the image to `screenshots/` in the data folder. It shows everything that is open there. macOS asks for the “Screen Recording” permission. On Wayland it depends on the desktop. If the capture fails, the main window shows a message, and the trophy still counts.
- **Platinum clip:** Off by default. It needs [ffmpeg](https://ffmpeg.org) in the `PATH`. The clip shows the 10 seconds after the unlock, without sound. On Linux, this only works with X11.
- **Platinum card:** Saves a PNG with 1600 × 900 pixels to your pictures folder under `Platini`.

Levels 1 to 999 come from the points of all sets in the active profile: bronze 15, silver 30, gold 90, platinum 300. The star is bronze up to level 299, silver up to 599, gold up to 998 and platinum at 999.

## Profiles

A profile stands for a player or a separate playthrough. Trophies, level, playtime, pins and platinum cards are separate. Sets, settings and watchers apply to all profiles.

Create and rename profiles under “Profiles” in the main window. You can switch there, at the top of the main window, in the tray menu or on the command line:

```sh
platini-cli profile list
platini-cli profile create "Second run"
platini-cli profile switch "Second run"
platini-cli profile switch "Player"
platini-cli profile delete "Second run" --confirm
```

`Player` (German: `Spieler`) is the name of the first profile until you rename it. Events, backups and `platini-cli` always refer to the active profile. `backup import` also adds to the active profile, even if the backup comes from another one. The output names both. Progress from before profiles existed becomes the first profile on first launch.

## Games and their trophies

While Platini is running, it detects started games without any setup and creates a trophy set for each. Every 5 seconds, it compares the running programs with the game lists of the launchers.

Where the trophies come from depends on the game:

| Game | Trophies |
| --- | --- |
| Steam game with achievements | The game's real achievements, in your language if it is German and the game has it, otherwise in English. Platini reads them from `appcache/stats` in the Steam folder. |
| GOG game through Heroic | The real achievements from Comet's database. Comet must be enabled for the game in Heroic. |
| Everything else, such as games from Rockstar, Epic or a single EXE | Eight milestones for playtime and days played, plus platinum |

- These other games do not store achievements that Platini can read. For them, Platini only learns what happens in the game through a [log watcher](#events-from-log-files-emulators-mods-scripts) or the [API](#triggering-events-from-a-game).
- Is the game also on PlayStation? Then its PlayStation trophies count, see [PlayStation trophies](#playstation-trophies).
- Platini imports earlier achievements with their date and without a popup.
- The tier depends on rarity: gold for under 5% of players, silver for under 20%, otherwise bronze. If the value is not on your computer, Platini estimates it from the position in the list. A tier never changes once it is assigned, unless Platini finds the PlayStation list for the game.
- Platini does not look anything up online for this and does not change any launcher files.

### PlayStation trophies

Platini compares the names of the game's achievements with the trophy lists of PS5, PS4 and PS3 games. If they match a list, the game gets:

- the bronze, silver and gold tiers from PlayStation
- the PlayStation name of the platinum trophy, with the console in its description
- platinum for the base game trophies alone. DLC trophies and achievements that only exist on PC are extras and marked as DLC.

If several consoles match equally well, PS5 comes before PS4 and PS3. Trophies that only exist on PlayStation are left out because you could never earn them on PC. Titles and descriptions still come from your PC game.

This works offline and without a PlayStation account. The lists are part of Platini and date from February 2025, so newer games keep their previous tiers. It needs achievements that Platini can read, so it does not work for games from Epic, Rockstar or a single EXE. Platini recognizes DLC by the points of the list, which can be off by a few trophies.

### Where Platini looks

Platini reads these sources:

| Launcher | Systems | Files |
| --- | --- | --- |
| Steam | Linux (including Flatpak), Windows, macOS | `steamapps/libraryfolders.vdf`, `appmanifest_*.acf` |
| Non-Steam games added to Steam | Linux, Windows, macOS | `userdata/*/config/shortcuts.vdf`. Platini uses the name from Steam. |
| Epic Games | Windows, macOS | `Manifests/*.item` |
| GOG, Ubisoft, Rockstar | Windows | Registry |
| Heroic | Linux (including Flatpak), Windows, macOS | `installed.json` from Epic, GOG and Amazon, `sideload_apps/library.json` |
| Lutris | Linux (including Flatpak) | `pga.db`, `games/*.yml` |
| Faugus | Linux (including Flatpak) | `games.json` |
| Minecraft (Java) | Linux, Windows, macOS | Command line of the process |
| No launcher | Linux (including Wine), Windows, macOS | Typical files next to the program, such as `UnityPlayer.dll`, `steam_api64.dll` or `goggame-*.info`. Platini also uses the Windows game list and the app category on macOS. |

- A session counts after 10 seconds. If the game restarts within 60 seconds, the same session continues. The break and the computer's sleep time do not count as playtime.
- If a game has the same name as a trophy set you created, it belongs to that set. You can change this on its card under “Recently played”. There you can also exclude a program that Platini mistakes for a game.
- If a game also reports its time through `/api/v1/playtime`, the higher of the two values counts.
- If Steam on Windows is not in `Program Files (x86)`, Platini finds it as soon as Steam is running.
- You can turn off tracking and session popups in the settings.
- **Copy save files (off by default):** While a game that is not from Steam is running, and once after you quit it, Platini copies changed files of up to 5 MB to `saves/` in the data folder. It looks in the game folder and in folders named after the game or its program, for example in Documents, “Saved Games”, AppData or `~/Library/Application Support`. On Linux, it also looks in the user folders Proton creates for Steam. macOS may ask for access to your Documents folder. The copies show how a game stores its progress. They do not unlock anything and never leave your computer. Platini skips caches, logs and folders that often contain sign-in data, and stops at 200 MB per session. Check the files before you share them.

The WebSocket stream reports sessions as `{"type": "session_start", "profile_id": 1, "game_id": "steam:620", "title": "...", "started_at": 1790000000, "seconds": 10}` and `session_stop`.

## Events from log files (emulators, mods, scripts)

A watcher reads new lines in a log file and turns them into events. Create a JSON file in the data folder under `watchers/`, for example `retroarch.json`:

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

- `pattern` is a regular expression in [Rust syntax](https://docs.rs/regex/latest/regex/#syntax). In JSON, every backslash is doubled. The first matching rule applies to each line.
- `event` and `amount` can insert groups from the pattern. If text follows a group directly, write `${1}`. Without `amount`, the value is 1.
- A relative path in `log` starts at `logs/` in the data folder. `"enabled": false` turns the watcher off.
- The first time, Platini starts at the end of the file. After that, it remembers the position, even across restarts. If the log is emptied or created again, it starts from the beginning.
- Logs must be stored as UTF-8 or ASCII.

**Allow folders:** Platini only reads from `logs/` in the data folder and from folders you allow, either under “Log watchers” in the main window or like this:

```sh
platini-cli watcher allow ~/.config/retroarch/logs
```

**Test first:** A dry run shows which lines would trigger which event and saves nothing. In the main window, go to “Log watchers” and use pasted lines or the real log. On the command line:

```sh
platini-cli watcher list
platini-cli watcher test retroarch
platini-cli watcher test retroarch sample.log
```

Limits: 50 watchers, 100 rules per watcher, 512 characters per pattern, 8 KB per line. Longer lines are skipped.

## Triggering events from a game

While Platini is running, the popup appears at the top right over the game. If it is not running, missed popups appear at the next launch, but without a platinum screenshot.

The game should run in borderless window mode, because exclusive fullscreen can cover other windows. On Linux with Wayland, programs may not place their own windows, so the popup and HUD can appear elsewhere.

For all methods:

- The event name is the trophy's `slug`.
- A trophy is unlocked and reported only once. For progress trophies, however, every call counts, so send only one per game event.
- There is no event for platinum.

### HTTP and WebSocket

While the app is running, it listens on `127.0.0.1:47821`. The port is in the settings. Every request needs the token from the `api-token` file in the data folder, which Platini creates on first launch.

| Method | Path | Purpose |
| --- | --- | --- |
| POST | `/api/v1/events` | Report an event: `set_id`, `event_key`, `amount` (1 if omitted) |
| POST | `/api/v1/webhook` | Several events at once, with dry run (see below) |
| POST | `/api/v1/playtime` | Add playtime: `set_id`, `seconds` (1 to 86400) |
| GET | `/api/v1/sets` | All sets with trophies and progress |
| GET | `/api/v1/profile` | Player name, level, points, trophies per tier |
| WS | `/api/v1/stream` | Live events |

Linux:

```sh
curl http://127.0.0.1:47821/api/v1/events \
  -H "Authorization: Bearer $(cat ~/.local/share/platini/api-token)" \
  -H "Content-Type: application/json" \
  -d '{ "set_id": "demo", "event_key": "defeat_100", "amount": 5 }'
```

macOS: the same call with `"$HOME/Library/Application Support/Platini/api-token"` as the token file.

Windows (PowerShell):

```powershell
$token = Get-Content "$env:APPDATA\Platini\api-token"
Invoke-RestMethod http://127.0.0.1:47821/api/v1/events -Method Post -Headers @{ Authorization = "Bearer $token" } -ContentType "application/json" -Body '{ "set_id": "demo", "event_key": "defeat_100", "amount": 5 }'
```

The response is `{"unlocked": [...]}` with the trophies this call unlocked. Errors arrive as `{"error": "..."}`: status 401 for a wrong token, 403 for a foreign `Host` or `Origin`, 429 for more than 100 requests per second, 400 for an unknown set or event. If the request is malformed, has unknown fields or is larger than 64 KB, the server answers with 400, 413, 415 or 422 and plain text.

If you cannot set headers for the WebSocket, append the token: `ws://127.0.0.1:47821/api/v1/stream?token=...`. This only works for the stream, and in a browser only from pages on `http://localhost` or `http://127.0.0.1`. Each message has the form `{"type": "progress", "set_id": "demo", "trophy": {...}}`. For an unlock, `type` is `unlock`. The playtime is the higher of the detected time and the time reported through `playtime`.

#### Webhook for scripts

```sh
curl http://127.0.0.1:47821/api/v1/webhook \
  -H "Authorization: Bearer $(cat ~/.local/share/platini/api-token)" \
  -H "Content-Type: application/json" \
  -d '{ "source": "my-script", "dry_run": true, "events": [{ "set_id": "demo", "event_key": "defeat_100", "amount": 5 }] }'
```

The webhook accepts all events or none. With `"dry_run": true`, it only checks them and names the trophies it would unlock. It allows 1 to 50 events, 64 KB per request and an `amount` of up to 1000000. It rejects unknown fields. After 30 quick requests, the limit is 5 per second. Beyond that, it answers with status 429.

### platini-cli

Everything except `webhook` also works while the app is not running:

```sh
platini-cli emit demo defeat_100 --amount 5
platini-cli emit demo defeat_100 --amount 5 --dry-run
platini-cli webhook demo first_boss --dry-run
platini-cli unlock demo first_boss
platini-cli status
platini-cli status demo
platini-cli reset demo --confirm
platini-cli import my-game.json
platini-cli backup export backup.json
platini-cli backup import backup.json
```

- `emit` and `unlock` print a JSON array of the unlocked trophies. The exit code is not 0 if there is an error.
- `webhook` sends the event to the running app instead of writing to the database directly. Use it to test the API.
- `reset` deletes the set's progress in the active profile. The screenshot files stay.
- `backup export` never overwrites an existing file. It contains sets, playtime and the progress of the active profile, but no settings, watchers, images or sounds.
- `backup import` adds to the existing state. Higher progress is kept.

If `platini-cli` is not in your `PATH`, use the full path:

| System | Path |
| --- | --- |
| Windows, installed | `%LOCALAPPDATA%\Platini\platini-cli.exe` |
| macOS, installed | `/Applications/Platini.app/Contents/MacOS/platini-cli` |
| Linux, AppImage | `./Platini-Linux.AppImage status` instead of `platini-cli status` |
| Linux and macOS, built yourself | `src-tauri/target/release/platini-cli` |
| Windows, built yourself | `src-tauri\target\release\platini-cli.exe` |

`platini emit` and `platini import` still work.

## Your own trophy set

In the data folder, create a folder with a `trophies.json` under `sets/`. Platini imports it at launch and after every change:

```
sets/
  my-game/
    trophies.json
    banner.jpg
    hunter.png
    hunter.mp3
```

```json
{
  "id": "my-game",
  "title": "My Game",
  "banner": "banner.jpg",
  "trophies": [
    { "slug": "platinum", "tier": "PLATINUM", "title": "Master", "description": "Earn everything." },
    { "slug": "kills", "tier": "SILVER", "title": "Hunter", "description": "Defeat 100 enemies.", "target": 100, "icon": "hunter.png", "sound": "hunter.mp3" },
    { "slug": "secret", "tier": "GOLD", "title": "Finder", "description": "Find the room.", "hidden": true },
    { "slug": "dlc_boss", "tier": "GOLD", "title": "Ice King", "description": "Defeat the DLC boss.", "dlc": true }
  ]
}
```

- `tier` is `BRONZE`, `SILVER`, `GOLD` or `PLATINUM`. A set can have at most one platinum.
- A `target` above 1 makes it a progress trophy.
- Trophies with `"dlc": true` do not count toward platinum.
- `banner` and `icon` can be PNG, JPG, WebP or SVG, `sound` MP3, WAV or OGG. The files must be in the set's folder, even after resolving links, and no larger than 10 MB. Platini checks that the content matches the extension.
- Limits: 200 folders, 2000 trophies per set, 1 MB per `trophies.json`, 64 characters for `id` and `slug`, 200 for `title`, 1000 for `description`.
- If something is invalid, the main window shows the reason, and the set stays unchanged.
- Importing again updates the set and keeps your progress. Trophies or sets you delete from the folder stay in Platini.

You can also load a set without its own files with `platini-cli import my-game.json`.

## Saved progress

| System | Data folder |
| --- | --- |
| Linux | `~/.local/share/platini/` |
| Windows | `%APPDATA%\Platini\` |
| macOS | `~/Library/Application Support/Platini/` |

It contains `platini.db` with progress and settings, `signing-key`, `api-token`, `sets/`, `watchers/`, `logs/`, `screenshots/` and, if turned on, `saves/`.

Every entry is signed with a separate key per profile. Entries edited by hand or copied from another profile do not count.

**When you move to another computer**, copy `platini.db` and `signing-key` together while the app is closed. Platini does not start without the key. `platini-cli status` shows the reason. `platini-cli backup export` and `backup import` are easier, because a backup does not need the key.

[SECURITY.md](../SECURITY.md) explains what the protections do and do not cover.
