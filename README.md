<img src="assets/icon/png/icon-256.png" width="96" alt="The Gumdrop icon: three nested gumdrops">

# Gumdrop

A replacement for the Windows 11 taskbar, made of floating islands: your open apps, a pill that shows what is happening now, and the clock. Its colours follow your wallpaper and the cover of the song that is playing.

It is early software. **[Download it here](https://github.com/rikocodes/gumdrop/releases/latest)** for Windows 11.

![The board open above the clock, with the calendar, weather, PC load, world clocks and to-dos. The pill beside it shows a song.](docs/board.png)

## What it does

- **Apps:** open and pinned apps, and the icons that apps leave in the tray.
- **The pill:** the current song with its lyrics and controls (play, skip, shuffle, repeat, and a line you drag to any point), timers, notifications and login codes, your next event, and files you drop on it.
- **Search:** apps, files, settings, sums, timers and the web. Type `?` to see the commands.
- **Board:** calendar, weather, PC load, to-dos, world clocks and [your own widgets](examples/widgets/README.md).
- **Quick controls:** sound, brightness, Wi-Fi and Bluetooth.
- **Keyboard language:** shown next to the clock when you have more than one. Click it to switch.
- **Win key and Alt+Tab:** open its own search and window switcher.
- **Coding agents:** Claude Code and Codex can tell the pill when they finish or need you.

<img src="docs/pill.png" width="360" alt="The pill opened, with a song, timer, focus, notifications, the week and to-dos">

## Install

1. Download the zip from the [latest release](https://github.com/rikocodes/gumdrop/releases/latest) and unpack it to a folder where it can stay.
2. Start `gumdrop.exe`. Windows may warn you about an unknown publisher, because the app is not signed. **More info**, then **Run anyway**, starts it. With Smart App Control on, Windows blocks it.
3. To start it with Windows, press Win+R, enter `shell:startup`, and put a shortcut to `gumdrop.exe` in the folder that opens.

Notifications from other apps, and the login codes in them, only show up after one more step. Turn on Developer Mode in Windows settings, then run this in the unpacked folder and start Gumdrop again:

```powershell
powershell -ExecutionPolicy Bypass -File .\package\register.ps1
```

To remove Gumdrop, quit it, run the same line with `-Remove` at the end if you used it, and delete the folder and `%APPDATA%\Gumdrop`.

## Build it yourself

You need Windows 11 and [Rust](https://rustup.rs) with the Microsoft C++ build tools.

```powershell
cargo build --release
.\target\release\gumdrop.exe
```

The Windows taskbar is hidden while it runs. To get it back, right-click the bar and choose **Quit and bring back the Windows taskbar**. It also comes back if the bar stops unexpectedly.

`package\agents.ps1` adds Gumdrop to your Claude Code settings, and keeps a copy of the file as it was. Undo it with `-Remove`.

## Your data

Settings are one readable file, `%APPDATA%\Gumdrop\settings.json`. Copied text stays in memory unless you pin it. Notifications are not stored or sent anywhere.

The bar goes online only for these:

- The artist, title and length of the playing song go to [LRCLIB](https://lrclib.net) to find its lyrics.
- The city you choose goes to [Open-Meteo](https://open-meteo.com) for the weather.
- Calendar links and widget addresses that you add are fetched.

Web searches open in your browser, on Google.

## Tests

`cargo test` runs the unit tests. The scripts in `tests` drive the real bar with the mouse and keyboard and take pictures of the screen, so look at those pictures before you share them.

## Licence

[GPL-3.0-only](LICENSE)
