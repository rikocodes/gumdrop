<img src="assets/icon/png/icon-256.png" width="96" alt="The app icon: an arch with a pearl inside">

# New taskbar

A replacement for the Windows 11 taskbar, made of floating islands: your open apps, a pill that shows what is happening now, and the clock. Its colours follow your wallpaper and the cover of the song that is playing. The name is a working title.

It is early software, version 0.1.0, and has to be built from source.

## What it does

- **Apps:** open and pinned apps, and the icons that apps leave in the tray.
- **The pill:** the current song with its lyrics, timers, notifications and login codes, your next event, and files you drop on it.
- **Search:** apps, files, settings, sums, timers and the web. Type `?` to see the commands.
- **Board:** calendar, weather, PC load, to-dos, world clocks and [your own widgets](examples/widgets/README.md).
- **Quick controls:** sound, brightness, Wi-Fi and Bluetooth.
- **Win key and Alt+Tab:** open its own search and window switcher.
- **Coding agents:** Claude Code and Codex can tell the pill when they finish or need you.

## Build and run

You need Windows 11 and [Rust](https://rustup.rs) with the Microsoft C++ build tools.

```powershell
cargo build --release
.\target\release\bar.exe
```

The Windows taskbar is hidden while it runs. To get it back, right-click the bar and choose **Quit and bring back the Windows taskbar**. It also comes back if the bar stops unexpectedly.

Two optional scripts, each undone with `-Remove`:

- `package\register.ps1` lets notifications arrive as they happen. It needs Developer Mode, because the package is not signed.
- `package\agents.ps1` adds the bar to your Claude Code settings, and keeps a copy of the file as it was.

## Your data

Settings are one readable file, `%APPDATA%\Bar\settings.json`. Copied text stays in memory unless you pin it. Notifications are not stored or sent anywhere.

The bar goes online only for these:

- The artist, title and length of the playing song go to [LRCLIB](https://lrclib.net) to find its lyrics.
- The city you choose goes to [Open-Meteo](https://open-meteo.com) for the weather.
- Calendar links and widget addresses that you add are fetched.

Web searches open in your browser, on Google.

## Tests

`cargo test` runs the unit tests. The scripts in `tests` drive the real bar with the mouse and keyboard and take pictures of the screen, so look at those pictures before you share them.

## Licence

[GPL-3.0-only](LICENSE)
