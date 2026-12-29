<p align="center">
  <img src="docs/hero.png" alt="Gumdrop at the bottom of a desktop: open apps, a pill with the song that is playing, and the clock. The pill is open above it and shows the song, timers, notifications, the week and to-dos.">
</p>

<h1 align="center">Gumdrop</h1>

<p align="center">
  A Windows 11 taskbar made of floating islands.<br>
  Its colours follow your wallpaper and the cover of the song that is playing, or you pick your own.
</p>

<p align="center">
  <a href="https://github.com/rikocodes/gumdrop/releases/latest"><img src="docs/download.svg" height="48" alt="Download for Windows 11"></a>
</p>

<p align="center">
  <a href="#install">Install</a> &nbsp;·&nbsp;
  <a href="#what-it-does">What it does</a> &nbsp;·&nbsp;
  <a href="#101-widgets">Widgets</a> &nbsp;·&nbsp;
  <a href="#your-data">Your data</a> &nbsp;·&nbsp;
  <a href="https://github.com/rikocodes/gumdrop/issues">Report a problem</a>
</p>

<p align="center"><sub>Free and open source. It is early software, so expect rough edges.</sub></p>

## What it does

<table>
<tr>
<td width="50%"><img src="docs/pill.png" alt="A close look at the open pill, with a song, its controls, timers, focus and notifications"></td>
<td width="50%">

### The pill

It shows what is happening now. Rest on it and it opens.

- The song, its lyrics, shuffle, repeat, a line you drag to any point, and how loud its app is. The wheel does that too while a song plays
- Timers, a stopwatch, notifications and login codes
- Only login codes and your own alerts while **Do not disturb** is on. Messages wait in the list
- One app you have heard enough from: right-click its notification to silence it for an hour or for good. Its login codes still come through, and **Settings**, **Clock, tray** lets it speak again
- Which app is using the microphone or the camera, and a button that mutes the microphone in every app
- The app you just closed. Click to open it again, without the work you did not save
- The volume, Caps Lock and a laptop's brightness when they change, and Bluetooth devices that come or go. The volume keys show it here instead of in Windows' own box
- Your week, your next event half an hour before it starts, and your to-dos when they are due
- Files, text and codes you drop on it, kept until you need them. A click copies a text
- The weather of the next four hours, once you choose a city

</td>
</tr>
<tr>
<td width="50%">

### The board

Click the clock for the rest of your day.

- Calendar, weather and world clocks
- Timers and your to-dos
- Processor, memory, disk and network
- [Your own widgets](examples/widgets/README.md)

</td>
<td width="50%"><img src="docs/board.png" alt="The board with a calendar, weather, PC load, world clocks and to-dos"></td>
</tr>
<tr>
<td width="50%"><img src="docs/search.png" alt="The search box with the answer to a sum"></td>
<td width="50%">

### Search

Press the Win key and type. Over a fullscreen game or video it brings the whole bar back too, until you are done.

- Apps, files and settings
- Sums, timers and the web, and units such as `10 km in miles`
- To-dos with a time, such as `todo pay rent friday 9am`
- Text and pictures you copied before, with `clip`
- `keep awake`, `mute the microphone`, and `dark mode` or `light mode` for all of Windows
- `colour picker` copies the colour of any point on the screen
- The microphone in the box starts the voice typing of Windows
- Quick notes with `note`, a screenshot with `screenshot`, and how long you used each app with `screen time`
- Film the screen with `record`, with the sound of the PC and, if you choose it, the microphone. The pill shows the time and a click stops it. The MP4 goes to `Videos\Gumdrop`
- Type `?` to see every command

</td>
</tr>
<tr>
<td width="50%">

### Volume mixer

Open the quick controls and click the arrow beside the volume.

- A slider for every app with sound
- Click an app's icon to mute it
- Switch between speakers and headphones

</td>
<td width="50%"><img src="docs/mixer.png" alt="The sound page with three outputs and a volume slider for each app"></td>
</tr>
</table>

### 101 widgets

<p align="center">
  <img src="docs/widgets.png" alt="The Widgets page of the settings, beside the cards of the forecast, habits and the year">
</p>

Pick them on the **Widgets** page of the settings and they sit in the bar beside the clock. A click on most of them opens a card about that one thing. The rest do their work at once, such as dark mode or a screenshot.

| Group | Some of what is there |
| :-- | :-- |
| **This PC** | Processor, graphics card with its temperature, memory, the apps that use the most, Bluetooth batteries, response time, an internet speed test |
| **Time and plans** | Next event, to-dos, pomodoro, countdowns, habits with the days in a row (type `habit read`), glasses of water, screen time, a reminder to take a break |
| **Weather** | Forecast, the next hours, chance of rain, wind, UV, pollen, air quality, sunrise and sunset, the moon |
| **The world** | Headlines from the news or any feed (`headlines https://…`), Hacker News, an exchange rate (`currency EUR USD`), games that are free now, game deals, rocket launches, stars of public GitHub repositories (`github owner/name`), and how much of your Claude and Codex plans is used |
| **Files and tools** | Notes, what you copied, recent files, downloads, the Recycle Bin |
| **Switches** | Volume, Wi-Fi, Bluetooth, the second screen, brightness, keep awake |
| **Your accounts** | Gmail, sales, stocks, football, Steam friends and more, see below |

<details>
<summary><b>Connect your accounts</b></summary>

Each one uses a key that you make yourself. Give it nothing but read access, copy it, and click the widget. Windows keeps it in its Credential Manager, and it goes to that service only.

- **Gmail:** your unread mail, with an [app password](https://support.google.com/accounts/answer/185833). Type `gmail name@gmail.com` in the search, copy the password, and click the widget. Google says that app passwords are not recommended when there is another way, because one opens your whole mailbox. Gumdrop opens it so that nothing can be changed, and only reads who wrote and the subject. Changing your Google password ends it
- **Sales:** what came in at Stripe, Polar, Paddle, Dodo Payments and Gumroad, today and in the last seven days, and all of them added up
- **Stocks:** shares in the United States with a free key of [Finnhub](https://finnhub.io), whose free plan is for personal use. Type `stock AAPL`
- **Football:** the matches of your clubs in twelve big competitions, a little late, with a free key of [football-data.org](https://www.football-data.org). Type `football Juventus`
- **Steam:** friends who are online, with your own [Steam key](https://steamcommunity.com/dev/apikey). Gumdrop is not made or approved by Valve
- **Work:** visitors from Plausible, clicks from Dub, open issues from Linear, what is unread on GitHub, whether your Supabase projects run, and subscribers on YouTube

These are new and not yet tried with real accounts, so please [report](https://github.com/rikocodes/gumdrop/issues) what looks wrong.

</details>

### And the taskbar itself

| Part | What you get |
| :-- | :-- |
| **Apps** | Badges, progress and live previews. Hold a pinned app over another to make a folder, and right-click the folder to name it. Apps without room in the bar are behind a number, where a cross closes them. Right-click any app for recent files, a new window, to give it an icon of your own, or to close it. A browser with several profiles can have a button for each. The Recycle Bin can sit at the end, and takes the files you drop on it. The far corner shows the desktop. |
| **Quick controls** | Sound with a volume mixer for each app, brightness, Wi-Fi, Bluetooth and tray icons. **Dark mode** changes Windows and its apps with one click. **Keep awake** stops the PC from sleeping, for an hour or until you turn it off. Airplane mode, night light, casting and accessibility open their page in Windows. |
| **Bluetooth devices** | When earbuds connect, the pill shows a 3D pair that turns, with the battery. AirPods and some Beats show the left one, the right one and the case apart. Move the mouse over it to turn it yourself. Other devices show their name and battery. |
| **Keyboard language** | Next to the clock when you have more than one. Click it to switch. |
| **Accessibility** | Arrows, Enter and Escape work in the bar, and screen readers can read it. |
| **Coding agents** | Claude Code and Codex can tell the pill when they finish or need you. |
| **Languages** | English, Simplified Chinese, Italian and French, for the bar and for what you type in search. It follows Windows, or you choose. |

<p align="center">
  <img src="docs/earbuds.png" width="560" alt="The pill when earbuds connect: a 3D pair of earbuds, their name and a battery of 64%">
</p>

### Make it yours

<p align="center">
  <img src="docs/looks.png" alt="The settings window three times, in the Paper, Gumdrop and Candy looks">
</p>

Right-click the bar and choose **Settings**, or type "Gumdrop settings" in search. Everything changes while you watch.

- Start from a ready-made look: Gumdrop, Glass, Paper, Ink or Candy
- Go dark, light, or the same as Windows
- Take the colour from your wallpaper, from Windows, or pick your own
- Choose how see-through the bar is, up to nothing but its icons and words, with or without frosted glass, and how round the corners are

<p align="center">
  <img src="docs/styles.png" alt="The Pill page of the settings, beside three pills playing a song: one with dots, one with threads and one with stripes">
</p>

The pill has a page of its own, **Pill**. Start from Channel or Resonance and change anything, or begin with nothing:

- A pattern that moves with the music: dots, threads or stripes, with its strength, size and speed
- Its own colour and background
- What happens when news arrives: a light, static or rings
- A picture or an animated GIF of yours, over the whole pill or at one end. You set its size, place and blur

What you make is kept as **Yours** while you try the others.

The bar itself can change too:

- Put it at any edge of the screen, a different one on each screen if you like (open the settings on that screen), hide it until the mouse gets there or only while a window is maximised, or show it on one screen only
- A second row when the apps do not fit in one. It is off until you turn it on, and goes away again when there is room
- Profiles keep the apps, places and look of the bar under a name. Save one with `save profile work`, and switch with `profile` or in the right-click menu
- Press Space on a file in Explorer or on the desktop to look at it: pictures, text, folders, and documents that Windows has a preview for. The arrow keys go to the next file. It is off until you turn it on in **Settings**, **Clock, tray**
- Drag any of its three islands along the edge. The others make room. Hold the apps by the four squares, and the pill or the clock anywhere
- Leave out the apps, the pill or the clock: right-click the bar and choose **Show on this screen**. Each screen keeps its own set and places
- Group the windows of an app, show names beside the icons, or let icons grow under the mouse
- Add a button for virtual desktops, or keep tray icons in the bar
- Start it with Windows, or not
- Show seconds, or write times the way your Windows region does
- Save all your settings to one file, and restore them on this PC or another
- Share your colours, pill style and layout as one small file, with **Share your look** in **Settings**, **Looks**. A friend opens it, and **Undo** brings their own look back

### Shortcuts

| Keys | What they do |
| :-- | :-- |
| <kbd>Win</kbd> | Search |
| <kbd>Alt</kbd> + <kbd>Tab</kbd> | Switch windows. <kbd>1</kbd> to <kbd>9</kbd> goes straight to one, and <kbd>Del</kbd> closes the chosen one |
| <kbd>Win</kbd> + <kbd>1</kbd> to <kbd>0</kbd> | Open or switch to that app |
| <kbd>Win</kbd> + <kbd>T</kbd> | Go to your apps |
| <kbd>Win</kbd> + <kbd>B</kbd> | Go to the clock |
| <kbd>Win</kbd> + <kbd>A</kbd> | Quick controls |
| <kbd>Win</kbd> + <kbd>N</kbd> | Open the pill |
| <kbd>Win</kbd> + <kbd>X</kbd> | The same list as in Windows |

> [!NOTE]
> Some things Windows does not let another app do well:
>
> - An app's recent files and the switching of virtual desktops use ways that Windows does not document, so an update can break them.
> - The glass turns solid when **Transparency effects** is off in Windows.
> - The bar cannot appear over a game that runs as administrator.
> - Notifications can be opened and dismissed, but not answered. A click opens the app, not the exact message.

## Install

1. Download `gumdrop-setup.exe` from the [latest release](https://github.com/rikocodes/gumdrop/releases/latest) and open it. Windows may warn you about an unknown publisher, because the app is not signed. **More info**, then **Run anyway**, starts it. With Smart App Control on, Windows blocks it.
2. Leave the box for notifications on if you want to see them, and the login codes in them, in the pill. Windows then asks for an administrator once.

Gumdrop then starts with Windows by itself. To change that, right-click the bar, choose **Settings**, then **Bar**, and use **Start with Windows**. If you made a shortcut in `shell:startup` for an older version, delete it: the switch does not see it.

The Windows taskbar is hidden while Gumdrop runs. To get it back, right-click the bar and choose **Quit and bring back the Windows taskbar**. It also comes back if the bar stops unexpectedly.

When a new version is out, the pill tells you. Click it, or right-click the bar and choose **Update to Gumdrop**. With **Install updates by itself** in **Settings**, **Bar**, it installs without a click a day after it came out: once nobody has used the PC for three minutes or it is locked, and while nothing is fullscreen, playing or counting down. It installs only what is signed with the project's own key, which is not kept on GitHub. New users start with this on. If you had Gumdrop before 0.8.0, turn it on yourself. **Look for updates** turns all of it off.

**Settings**, **About** shows your version and what's new, and looks for a newer one when you ask.

To remove Gumdrop, uninstall it in **Installed apps** in Windows settings. Your settings stay in `%APPDATA%\Gumdrop` until you delete that folder.

<details>
<summary><b>What the administrator question is for</b></summary>

Windows shows notifications only to apps with a signed package. Gumdrop has a small one, signed with a certificate of its own, and Windows has to trust that certificate first. It goes into this PC's **Trusted People** list. Its private key was made in a throwaway Windows Sandbox and deleted right after signing, so nothing else can be signed with it. `package/sign.ps1` shows how. Uninstalling removes both, and asks for an administrator again.

</details>

<details>
<summary><b>Without setup</b></summary>

The release also has a zip. Unpack it to a folder where it can stay and start `gumdrop.exe`. It tells you about new versions, but you replace it yourself. For notifications, run this in the unpacked folder and start Gumdrop again:

```powershell
powershell -ExecutionPolicy Bypass -File .\package\register.ps1
```

To remove it, turn off **Start with Windows**, quit it, run the same line with `-Remove` at the end if you used it, and delete the folder.

</details>

## Your data

Settings are one readable file, `%APPDATA%\Gumdrop\settings.json`. Copied text stays in memory unless you pin it. The last ten copied pictures stay in memory too, and are never saved. Copies that an app marks as private, as password managers do, are left out. Which app uses the microphone or the camera comes from the list that Windows keeps for its own privacy page. Gumdrop never listens or looks itself, also not when it mutes the microphone. Your notes are in `notes.txt` in the same folder. Screen time is only counted once you turn it on, and is kept for seven days in `screen time.txt` there. A saved copy of your settings holds your notes too, but not your screen time. A shared look holds only your colours, pill style, layout and the pill's picture. The limits of your AI plans are read from what Claude Code, the Claude desktop app and Codex already have on this PC. Notifications are not stored or sent anywhere: after a restart, Gumdrop reads the ones that Windows still has. Dismissing one, or opening its app, also removes it from Windows. Silencing an app also turns off its banner and sound in Windows, and letting it speak again puts both back. The recent files in the start panel come from the list that Windows keeps.

The bar goes online only for these:

- The artist, title and length of the playing song go to [LRCLIB](https://lrclib.net) to find its lyrics.
- The city you choose goes to [Open-Meteo](https://open-meteo.com) for the weather and the air quality.
- If you show headlines, they are fetched from the BBC, ANSA or franceinfo, by your language, or from the feed you typed.
- If you follow repositories, their names go to GitHub every half hour.
- The voice typing of Windows sends what you say to Microsoft.
- If you show an exchange rate, the two currencies go to [Frankfurter](https://frankfurter.dev).
- Calendar links and widget addresses that you add are fetched.
- Widgets that you put in the bar ask the web too: holidays from [Nager.Date](https://date.nager.at), your internet address from [ipify](https://www.ipify.org), what happened on this day from Wikipedia, earthquakes from the [USGS](https://earthquake.usgs.gov), stories from Hacker News, what was read the most on Wikipedia, free games from [GamerPower](https://www.gamerpower.com), game deals from [CheapShark](https://www.cheapshark.com), rocket launches from [The Space Devs](https://thespacedevs.com), and how GitHub, Cloudflare, Discord, Claude, OpenAI, Vercel, npm and Supabase are doing, from their own status pages. The response time goes to a server of Cloudflare, websites that you watch are asked every five minutes, and so are your accounts with your own keys, YouTube once an hour. The speed test downloads up to 85 MB from Cloudflare, only when you click it.
- GitHub is asked for the newest version when Gumdrop starts and every six hours. You can turn this off.

Web searches open in your browser, on Google.

## For developers

<details>
<summary><b>Build it yourself</b></summary>

You need Windows 11 and [Rust](https://rustup.rs) with the Microsoft C++ build tools.

```powershell
cargo build --release
.\target\release\gumdrop.exe
```

`package\agents.ps1` adds Gumdrop to your Claude Code settings, and keeps a copy of the file as it was. It also makes Gumdrop its status line when you have none, because in a terminal only a status line gets to see the limits of your plan. The Claude desktop app needs nothing: Gumdrop reads the numbers it writes down. It writes them when it starts, and every 15 minutes if you opened its tray menu in the last day. Older numbers show their time under the mouse. Undo it with `-Remove`.

`cargo test` runs the unit tests. The scripts in `tests` drive the real bar and take pictures of the screen, so look at those pictures before you share them.

</details>

## Licence

[GPL-3.0-only](LICENSE)
