# Leaves islands out, and shares a look as a file, with the real mouse and keys. It is the only bar, so run it through sandbox.ps1. About a minute. One screen only: a layout for a second one is checked by the unit tests.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
$names = 'Apps', 'Now', 'Clock'
function Isles { ($names | Where-Object { $h = [N]::Of($bar.Id, 'BarIsland', $_); $h.Count -and [N]::IsWindowVisible($h[0]) }) -join ' ' }
function Box($name) { [N]::Rect([N]::Of($bar.Id, 'BarIsland', $name)[0]) }
# The least room between the islands that show, and to the ends of the screen.
function Least { $r = @((Isles).Split(' ') | ForEach-Object { Box $_ } | Sort-Object L); $v = @($r[0].L, ($b.Width - $r[-1].R)); for ($i = 1; $i -lt $r.Count; $i++) { $v += $r[$i].L - $r[$i - 1].R }; ($v | Measure-Object -Minimum).Minimum }
function Open-Settings($page) { Ask 'gumdrop settings'; $script:set = Window 'BarSettings'; Use $set "$page, page*" }
function File-Name($like) { Use $set $like; [void](Until 8 { [N]::Of($bar.Id, '#32770', '').Count }); Pump 700; Area "ask-$($like -replace '\W')" 0 0 $b.Width $b.Height; [System.Windows.Forms.SendKeys]::SendWait("$file{ENTER}"); Pump 300 }
function Offs { "$((Saved).off)" }
$pins = 'charmap', 'cmd', 'notepad', 'write', 'mspaint', 'calc', 'regedit', 'taskmgr', 'mmc', 'control', 'msinfo32', 'cleanmgr', 'dfrgui', 'osk', 'magnify', 'narrator', 'perfmon', 'resmon' | ForEach-Object { @{ app = "|$env:windir\System32\$_.exe"; name = $_ } }
$file = "$box\shared.gumdrop"
try {
  Settings @{ brought = $true; mended = $true; apps = $pins; bar = @('processor', 'memory') }; Start-Bar
  Say "all three are there: $(Isles)" ((Isles) -eq 'Apps Now Clock'); $long = (Box 'Apps').R - (Box 'Apps').L
  Open-Settings 'Bar'; Use $set 'Pill, on'; Check { "the pill goes: $(Isles), off: $(Offs)" } { (Isles) -eq 'Apps Clock' -and (Offs) -eq 'pill' }; Still
  Say "the apps take its room: $long before, $((Box 'Apps').R - (Box 'Apps').L) now, $(Least) px between them" ((Box 'Apps').R - (Box 'Apps').L -gt $long -and (Least) -ge 4); Shot 'settings' $set 6; Area 'no-pill' 0 ($b.Height - 80) $b.Width 80
  Use $set 'Clock and tray, on'; Check { "the clock goes too: $(Isles)" } { (Isles) -eq 'Apps' }; Still; Say "$(Least) px to the ends" ((Least) -ge 4)
  Use $set 'Apps, on'; Pump 500; Say "the last one stays: $(Isles)" ((Isles) -eq 'Apps')
  Use $set 'Pill, off'; Use $set 'Clock and tray, off'; Use $set 'Apps, on'; Check { "without the apps: $(Isles)" } { (Isles) -eq 'Now Clock' -and (Offs) -eq 'apps' }; [K]::Tap(27); Pump 400
  Stop-Bar; Start-Bar; Say "and after a restart: $(Isles)" ((Isles) -eq 'Now Clock')
  # The menu has the same choice. Its line starts with an S, and so do others, so it is found by its name.
  Context $pill 60; Area 'menu' 0 0 $b.Width $b.Height; [K]::Tap(27); Pump 300
  # Keys for what is not there do nothing, and Tab goes round the two that are.
  [K]::With(0x5B, 0x54); Pump 300; [K]::With(0x5B, 0x58); Pump 500; [K]::Tap(27); Pump 200; Say 'keys for the missing island do no harm' (-not $bar.HasExited)
  $r = Box 'Clock'; Put ($r.R - 40) (($r.T + $r.B) / 2); Pump 80; [K]::Mouse(2); foreach ($n in 1..12) { Put ($r.R - 40 - ($r.R - 260) * $n / 12) (($r.T + $r.B) / 2); Pump 25 }; [K]::Mouse(4); Away
  Say "two islands trade places: $((Saved).places -join ', '), $(Least) px between them" ((Box 'Clock').L -lt (Box 'Now').L -and (Least) -ge 4); $places = (Saved).places -join ', '

  # A look goes to a file, and comes back from it.
  Add-Type -AssemblyName System.Drawing; New-Item -ItemType Directory -Force "$box\images" | Out-Null; $i = New-Object System.Drawing.Bitmap 200, 60; $g = [System.Drawing.Graphics]::FromImage($i); $g.Clear([System.Drawing.Color]::OrangeRed); $i.Save("$box\images\My secret name.png"); $g.Dispose(); $i.Dispose()
  Stop-Bar; $s = Saved; $s.pill.picture = 'My secret name.png'; $s.look.clear = 35; $s.look.accent = '#ff8800'; $s.city = 'Rome'; Settings $s; Start-Bar; Shot 'look-mine' $pill 10
  Open-Settings 'Looks'; Shot 'settings-looks' $set 6; File-Name 'Share your look, Save*'; Check { 'the look is saved' } { Test-Path $file } 6; Pump 300
  $t = Get-Content $file -Raw; Say "it tells nothing else: $($t.Length) letters" ($t -notmatch 'secret|Rome|charmap'); [K]::Tap(27); Pump 300
  Stop-Bar; Remove-Item "$box\images\*"; Settings @{ brought = $true; mended = $true; apps = $pins[0..2]; city = 'Paris'; edge = 'top' }; Start-Bar; Say "a friend: $(Isles)" ((Isles) -eq 'Apps Now Clock')
  Open-Settings 'Looks'; File-Name 'Share your look, Open*'
  Check { "the friend has the look: $(Isles), clear $((Saved).look.clear), $((Saved).look.accent), $((Saved).edge), $((Saved).pill.picture)" } { (Isles) -eq 'Now Clock' -and (Saved).look.clear -eq 35 -and (Saved).look.accent -eq '#ff8800' -and (Saved).edge -eq 'bottom' -and (Saved).pill.picture -eq 'shared.png' } 6
  Say "and kept the rest: $((Saved).city), $((Saved).apps.Count) apps" ((Saved).city -eq 'Paris' -and (Saved).apps.Count -eq 3 -and ((Saved).places -join ', ') -eq $places); Still; Shot 'look-friend' ([N]::Of($bar.Id, 'BarIsland', 'Now')[0]) 10
  Use $set 'Share your look, Undo'; Check { "undone: $(Isles), clear $((Saved).look.clear), $((Saved).edge)" } { (Isles) -eq 'Apps Now Clock' -and (Saved).look.clear -ne 35 -and (Saved).edge -eq 'top' } 6; [K]::Tap(27); Pump 300
  # The way Windows opens the file: another start of the program tells the one that runs.
  Start-Process $Exe -ArgumentList "`"$file`"" -Wait; Check { "opened from the file: $(Isles)" } { (Isles) -eq 'Now Clock' -and (Saved).look.clear -eq 35 } 6; Check { "the pill says so: $(@(Parts ([N]::Of($bar.Id, 'BarIsland', 'Now')[0]))[0])" } { @(Parts ([N]::Of($bar.Id, 'BarIsland', 'Now')[0]))[0] -like 'New look*' }
  Set-Content $file 'nonsense'; $was = Get-Content "$box\settings.json" -Raw; Start-Process $Exe -ArgumentList "`"$file`"" -Wait; Pump 900; Say 'a wrong file changes nothing' ((Get-Content "$box\settings.json" -Raw) -eq $was)
} finally { End-Test }
