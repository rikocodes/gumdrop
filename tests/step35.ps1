# Checks that the Windows key brings the whole bar over a fullscreen window, and that it goes again once nothing of it is open. It uses the real mouse and keys and is the only bar, so run it through sandbox.ps1. A game that has the screen for itself is not tested. About half a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap", [string]$Browser = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe")
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
$dot = New-Object System.Drawing.Bitmap 1, 1; $g = [System.Drawing.Graphics]::FromImage($dot)
function Full($name, $top) { New-Object System.Windows.Forms.Form -Property @{ Text = $name; FormBorderStyle = 'None'; StartPosition = 'Manual'; TopMost = $top; BackColor = 'Teal'; Bounds = $b } }
# How many islands are really in sight: there, and not under the teal of the fullscreen window.
function Seen { @('Apps', 'Now', 'Clock' | Where-Object { $h = Island $_ $b; if (-not [N]::IsWindowVisible($h)) { return $false }; $r = [N]::Rect($h); $g.CopyFromScreen([int](($r.L + $r.R) / 2), ($r.T + 10), 0, 0, $dot.Size); $dot.GetPixel(0, 0).ToArgb() -ne [System.Drawing.Color]::Teal.ToArgb() }).Count }
function Shows($step) { Check { "$step`: $(Seen) of 3 islands" } { (Seen) -eq 3 } }
function Gone($step) { Check { "$step`: $(Seen) of 3 islands" } { (Seen) -eq 0 } }
function Open($class) { $h = Window $class; $h -and [N]::IsWindowVisible($h) }
function Win { [K]::Tap(0x5B) }
try {
  Settings @{ edge = 'bottom'; brought = $true; apps = $Own }; Start-Bar; Away; Shows 'before'
  foreach ($top in $false, $true) {
    $kind = if ($top) { 'always on top' } else { 'ordinary' }; $full = Full "Game $kind" $top; $full.Show(); $full.Activate(); Gone "$kind fullscreen window"
    Win; Check { 'the search opens' } { Open 'BarSearch' }; Shows 'and the bar with it'; Still; Area "search-$top" 0 0 $b.Width $b.Height; Pump 1500; Say 'both stay' ((Seen) -eq 3 -and (Open 'BarSearch'))
    Win; Gone 'the key again'; Check { "the window has the keyboard back: $([N]::Title([N]::GetForegroundWindow()))" } { [N]::GetForegroundWindow() -eq $full.Handle }
    Win; Shows 'and again'; Still; [K]::Tap(27); Gone 'Escape'
    Win; Shows 'to use the bar'; Still; $clock = Island 'Clock' $b; $r = [N]::Rect($clock); Press $clock (($r.R - $r.L) * 48 / [N]::GetDpiForWindow($clock)) 22; Check { 'a click on the clock side opens something' } { (Open 'BarBoard') -or (Open 'BarPanel') }; Pump 600; Say "the bar stays with it: $(Seen) of 3" ((Seen) -eq 3); Area "board-$top" 0 0 $b.Width $b.Height; [K]::Tap(27); Gone 'and goes after it'
    [K]::With(0x5B, 0x41); Check { 'Win+A' } { Open 'BarPanel' }; Shows 'has the bar too'; [K]::Tap(27); Gone 'after it'
    [K]::With(0x5B, 0x54); Shows 'Win+T'; Pump 600; Say 'it keeps the keyboard' ((Seen) -eq 3); [K]::Tap(27); Gone 'after it'
    Win; Shows 'before a click elsewhere'; Still; Put ($b.Width / 2) 60; [K]::Mouse(2); [K]::Mouse(4); Gone 'a click on the fullscreen window'
    $full.Close(); $full = $null; Shows 'once it is closed'; Win; Check { 'the search without a fullscreen window' } { Open 'BarSearch' }; Win; Pump 600; Say 'the bar stays' ((Seen) -eq 3)
  }
  $html = "$box\page.html"; [IO.File]::WriteAllText($html, '<title>Video</title><body style="background:#008080">')
  Start-Process $Browser -ArgumentList "--user-data-dir=`"$box\web`"", '--no-first-run', '--no-default-browser-check', '--start-maximized', "`"$html`""
  $web = { [N]::Of(0, 'Chrome_WidgetWin_1', '') | Where-Object { [N]::Title($_) -like 'Video*' } | Select-Object -First 1 }
  if (-not (Until 20 $web)) { 'NOT TESTED: no browser window came' } else {
    Pump 3000; Shows 'maximised browser'; Put ($b.Width / 2) 400; [K]::Mouse(2); [K]::Mouse(4); Pump 300; [K]::Tap(0x7A); if (-not (Until 5 { (Seen) -eq 0 })) { Area 'browser' 0 0 $b.Width $b.Height; 'NOT TESTED: the browser did not go fullscreen' } else {
      Pump 1500; Win; Shows 'over a fullscreen browser'; Pump 1000; Say 'it stays' ((Seen) -eq 3); Area 'browser' 0 0 $b.Width $b.Height; Win; Gone 'the key again'; Win; Shows 'and again'; [K]::Tap(27); Gone 'Escape'
    }
  }
} finally { if ($full) { $full.Close() }; Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -like "*$box\web*" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -EA 0 }; End-Test }
