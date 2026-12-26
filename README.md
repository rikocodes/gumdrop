<img src="assets/icon/png/icon-256.png" width="96" alt="The Gumdrop icon: three nested gumdrops">

# Gumdrop

A replacement for the Windows 11 taskbar, made of floating islands: your open apps, a pill that shows what is happening now, and the clock. Its colours follow your wallpaper and the cover of the song that is playing.

It is early software. **[Download it here](https://github.com/rikocodes/gumdrop/releases/latest)** for Windows 11.

![The board open above the clock, with the calendar, weather, PC load, world clocks and to-dos. The pill beside it shows a song.](docs/board.png)

## What it does

- **Apps:** open and pinned apps, with badges and progress. Rest on one for live previews, right-click it for its recent files, a new window, or to close it. A click in the far corner shows the desktop.
- **The pill:** the current song with its lyrics and controls (play, skip, shuffle, repeat, and a line you drag to any point), timers, notifications and login codes, your next event, and files you drop on it.
- **Search:** apps, files, settings, sums, timers and the web. Type `?` to see the commands.
- **Board:** calendar, weather, PC load, to-dos, world clocks and [your own widgets](examples/widgets/README.md).
- **Quick controls:** sound, brightness, Wi-Fi, Bluetooth and the icons that apps leave in the tray. Airplane mode, night light, casting and accessibility open their page in Windows. The wheel on the sound icon changes the volume.
- **Keyboard language:** shown next to the clock when you have more than one. Click it to switch.
- **Shortcuts:** the Win key opens search, and Alt+Tab its own window switcher. Win+1 to Win+0 and Win+T go to your apps, Win+B to the clock, Win+A to the quick controls, Win+N to the pill, and Win+X opens the same list as in Windows. Arrows, Enter and Escape work in the bar, and screen readers can read it.
- **Coding agents:** Claude Code and Codex can tell the pill when they finish or need you.

<img src="docs/pill.png" width="360" alt="The pill opened, with a song, timer, focus, notifications, the week and to-dos">

**Settings**, in the right-click menu or by typing "Gumdrop settings" in search, changes how everything looks while you watch: dark or light, the colour, how much frosted glass and how round. Start from a ready-made look (Gumdrop, Glass, Paper, Ink or Candy) and change what you like.

The bar can stand at any edge of the screen, hide until the mouse reaches that edge, or show on one screen only. You can also group the windows of an app, show names beside icons, add a button for virtual desktops, keep tray icons in the bar, show seconds, and write times the way your Windows region does.

Some things Windows does not let another app do well:

- An app's recent files and the switching of virtual desktops use ways that Windows does not document, so an update can break them.
- Notifications can be opened and dismissed, but not answered. A click opens the app, not the exact message.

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

Settings are one readable file, `%APPDATA%\Gumdrop\settings.json`. Copied text stays in memory unless you pin it. Notifications are not stored or sent anywhere: after a restart, Gumdrop reads the ones that Windows still has. Dismissing one, or opening its app, also removes it from Windows. The recent files in the start panel come from the list that Windows keeps.

The bar goes online only for these:

- The artist, title and length of the playing song go to [LRCLIB](https://lrclib.net) to find its lyrics.
- The city you choose goes to [Open-Meteo](https://open-meteo.com) for the weather.
- Calendar links and widget addresses that you add are fetched.

Web searches open in your browser, on Google.

## Tests

`cargo test` runs the unit tests. The scripts in `tests` drive the real bar with the mouse and keyboard and take pictures of the screen, so look at those pictures before you share them.

## Licence

[GPL-3.0-only](LICENSE)
