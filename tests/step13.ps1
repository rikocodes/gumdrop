# Checks badges and progress on icons, one icon for all windows of an app, names next to icons, and the list behind the count. On every screen. About 40 seconds.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Settings @{ edge = 'top'; brought = $true; apps = $Own; everywhere = $true }
$was = @(Get-Process charmap -ErrorAction SilentlyContinue | ForEach-Object Id)
function Mine { @(Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin $was }) }
function Wide($h) { $r = [N]::Rect($h); [int](($r.R - $r.L) * 96 / [N]::GetDpiForWindow($h)) }
# The start of the app island, where the test's own icons are. The rest shows what is open on this PC.
function Start-Of($name, $h, $units) { $r = [N]::Rect($h); $k = [N]::GetDpiForWindow($h) / 96; Area $name ($r.L - 6) ($r.T - 6) ($units * $k + 6) ($r.B - $r.T + 12) }
function Restart($options) { Stop-Bar; Settings @{ edge = 'top'; brought = $true; apps = $Own; everywhere = $true; options = $options }; Start-Bar }
$forms = @()
try {
  1..3 | ForEach-Object { Start-Process charmap }; Pump 1500
  Start-Bar
  $w = @(Mine | ForEach-Object MainWindowHandle); $hub = [N]::Of($bar.Id, 'BarBeside', '')[0]; $apps = Island 'Apps' $b
  $alone = Wide $apps
  $red = [System.Drawing.SystemIcons]::Error.Handle; $u = 0x400
  [void][N]::PostMessageW($hub, $u + 79, $w[0], $red)
  [void][N]::PostMessageW($hub, $u + 64, $w[1], [IntPtr]40000)
  [void][N]::PostMessageW($hub, $u + 65, $w[2], [IntPtr]4); [void][N]::PostMessageW($hub, $u + 64, $w[2], [IntPtr]20000)
  Pump 900; Start-Of 'signs' $apps 190
  $n = 0; foreach ($s in $screens) { $n++; $h = Island 'Apps' $s; if ($h) { Start-Of "signs-screen$n" $h 190 } }; "screens: $n"
  Restart @('group'); $apps = Island 'Apps' $b; $one = Wide $apps; "three windows took $alone, one icon takes $one"
  $peek = [N]::Of($bar.Id, 'BarPeek', '')[0]; Click $apps $First 20; Pump 600; "a click on a group shows its windows: $([N]::IsWindowVisible($peek))"; Shot 'group' $peek 12; Start-Of 'group-icon' $apps 100
  Leave $apps; Pump 500; Right $apps $First 20; $m = Menus; if ($m) { Shot 'menu-group' $m[0] }; Tap $apps 27
  Restart @('names'); $apps = Island 'Apps' $b; "with names: $(Wide $apps)"
  $forms = 1..16 | ForEach-Object { $f = New-Object System.Windows.Forms.Form -Property @{ StartPosition = 'Manual'; Left = $b.Left + 300 + 12 * $_; Top = $b.Top + 300 + 12 * $_; Width = 300; Height = 160; Text = "Bar test $_" }; $f.Show(); Pump 40; $f }
  Pump 900; $r = [N]::Rect($apps); "stays in its half: $(($r.R - $b.Left) -lt $b.Width / 2)"; Start-Of 'names' $apps 200
  $quick = [N]::Of($bar.Id, 'BarPanel', '')[0]; Click $apps (End-Of $apps) 20; Pump 700; "the count opens a list: $([N]::IsWindowVisible($quick))"
  1..24 | ForEach-Object { [N]::Send($quick, 0x20A, -120 * 65536, 0, 0); Pump 40 }; Pump 500; Shot 'more' $quick 12
  $r = [N]::Rect($quick); Click $quick 100 (($r.B - $r.T) * 96 / [N]::GetDpiForWindow($quick) - 30); Pump 600; $t = [N]::Title([N]::GetForegroundWindow()); "a row brings its window: $($t -eq 'Bar test 16') , list gone: $(-not [N]::IsWindowVisible($quick))"
  Right (Island 'Now' $b) 30 20; $m = Menus; if ($m) { Shot 'menu-looks' $m[0] }; Tap (Island 'Now' $b) 27
  if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" }
} finally { $forms | ForEach-Object { $_.Close() }; Stop-Bar; Mine | Stop-Process; Remove-Item -Recurse $box }
