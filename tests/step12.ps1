# Checks what an app icon can do: previews, another window, closing, ending, its menu, clearing the desktop, and that the edge is remembered. About 40 seconds.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Settings @{ edge = 'top'; brought = $true }
$was = @(Get-Process charmap -ErrorAction SilentlyContinue | ForEach-Object Id)
function Mine { @(Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin $was }) }
try {
  Start-Bar
  $one = Start-Process charmap -PassThru; Pump 1500; $w = $one.MainWindowHandle
  $apps = Island 'Apps' $b; $peek = [N]::Of($bar.Id, 'BarPeek', '')[0]
  Move-To $apps (Last-Icon $apps) 20; Pump 200; "previews wait: $(-not [N]::IsWindowVisible($peek))"
  Pump 900; "previews came: $([N]::IsWindowVisible($peek))"; Shot 'peek' $peek 12
  1..9 | ForEach-Object { Move-To $peek (60 + $_ % 2) 80; if ($_ -eq 1) { Leave $apps } }; "stay while the mouse is on them: $([N]::IsWindowVisible($peek))"; Shot 'peek-over' $peek 12
  Leave $peek; Pump 500; "go when it leaves: $(-not [N]::IsWindowVisible($peek))"
  [void][N]::ShowWindow($w, 7); Pump 500; Move-To $apps (Last-Icon $apps) 20; Pump 900; Shot 'peek-small' $peek 12
  Click $peek 60 80; Pump 300; "a click brings a minimized window back: $(-not [N]::IsIconic($w)), previews gone: $(-not [N]::IsWindowVisible($peek))"
  Leave $apps; Middle $apps (Last-Icon $apps) 20; Pump 1200; "middle click opened another: $((Mine).Count -eq 2)"
  Click $apps (Last-Icon $apps) 20 4; Pump 1200; "Shift and click too: $((Mine).Count -eq 3)"
  Leave $apps; Move-To $apps (Last-Icon $apps) 20; Pump 900; $r = [N]::Rect($peek); $k = [N]::GetDpiForWindow($peek) / 96
  Click $peek (($r.R - $r.L) / $k - 27) 26; Pump 600; "the cross closed one: $((Mine).Count -eq 2)"
  Leave $peek; Leave $apps; Right $apps (Last-Icon $apps) 20; $m = Menus; if ($m) { Shot 'menu-app' $m[0] }; "menu open: $($m.Count)"
  Tap $apps 38; Tap $apps 38; Tap $apps 13; Pump 700; "End task ended one: $((Mine).Count -eq 1)"
  Right $apps (Last-Icon $apps) 20; Tap $apps 38; Tap $apps 38; Tap $apps 38; Tap $apps 13; Pump 700; "Close window closed the last: $((Mine).Count -eq 0)"
  $form = New-Object System.Windows.Forms.Form -Property @{ StartPosition = 'Manual'; Left = $b.Left + 300; Top = $b.Top + 300; Width = 400; Height = 200; Text = 'Bar test window' }; $form.Show(); Pump 300
  $clock = Island 'Clock' $b; $r = [N]::Rect($clock); $x = ($r.R - $r.L) / $k + 2
  Move-To $clock $x 44; Pump 400; Shot 'corner' $clock 6
  Click $clock $x 44; Pump 1200; $c = [N]::Class([N]::GetForegroundWindow()); "corner cleared the desktop: $($c -in 'WorkerW', 'Progman') ($c)"; Shot 'desktop-bar' $clock 6
  Click $clock $x 44; Pump 1200; "a second click brought the windows back: $([N]::Class([N]::GetForegroundWindow()) -notin 'WorkerW', 'Progman')"
  $form.Close(); $pill = Island 'Now' $b
  Right $pill 30 20; $m = Menus; if ($m) { Shot 'menu-bar' $m[0] }; Tap $pill 38; Tap $pill 38; Tap $pill 13; Pump 900
  "edge saved: $((Saved).edge)"; Stop-Bar; Start-Bar; $r = [N]::Rect((Island 'Now' $b)); "still at the bottom after a restart: $($r.T -gt ($b.Top + $b.Bottom) / 2)"
  if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" }
} finally { Stop-Bar; Mine | Stop-Process; Remove-Item -Recurse $box }
