# A click on a reading opens only that one, and the pill sets how loud the player is. Made for the sandbox: it writes a file of the Claude app and plays a silent song. About a minute. -Online adds the ones that ask a website, for a sandbox with -Net.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap", [switch]$Online)
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$kept = "$env:APPDATA\Claude\plan-usage-history.json"; if (Test-Path $kept) { 'FAIL there is a real one, run this in the sandbox'; exit 1 }
function Check($what, $ok) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
function Texts($h) { [System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { [pscustomobject]@{ name = $_.Current.Name; at = $_.Current.BoundingRectangle } } }
function Board { [N]::Of($bar.Id, 'BarBoard', '')[0] }
function Wide($h) { $r = [N]::Rect($h); [math]::Round(($r.R - $r.L) * 96 / [N]::GetDpiForWindow($h)) }
function Shows { [N]::IsWindowVisible((Board)) }
# The middle of a reading, in units inside its island. It is asked again each time, because one under the mouse is wider.
function Spot($n) { $c = Island 'Clock' $b; $p = @(Texts $c)[$n].at; $r = [N]::Rect($c); (($p.Left + $p.Right) / 2 - $r.L) * 96 / [N]::GetDpiForWindow($c) }
function Press($n) { $c = Island 'Clock' $b; Move-To $c (Spot $n) 22; Pump 500; Click $c (Spot $n) 22; Pump 700 }
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$now = [DateTimeOffset]::Now.ToUnixTimeMilliseconds(); New-Item -ItemType Directory -Force (Split-Path $kept) | Out-Null
Set-Content $kept "{`"version`":2,`"samples`":[{`"t`":$($now - 1800000),`"u`":{`"fh`":17,`"sd`":95}}]}"
$soon = (Get-Date).AddHours(1).ToString('yyyy-MM-dd HH:mm'); $later = (Get-Date).AddDays(1).ToString('yyyy-MM-dd')
$today = [int][math]::Floor(((Get-Date) - [datetime]'1970-01-01').TotalDays)
$common = @{ brought = $true; mended = $true; apps = $Own; clocks = @('Asia/Tokyo', 'America/New_York'); todos = @(@{ text = 'Buy milk'; done = $false }, @{ text = 'Call the bank'; done = $false }); events = @(@{ title = 'Dentist'; at = $soon }, @{ title = 'Holiday'; at = $later }); options = @('time') }
try {
  Set-Content "$box\screen time.txt" ((0..6 | ForEach-Object { "$($today - $_)`t$(3600 * (1 + $_ % 3))`t|C:\Windows\notepad.exe" }) + "$today`t1500`t|C:\Windows\explorer.exe" -join "`n")
  foreach ($set in @(, @('AI limits', 'processor', 'memory', 'to-dos', 'world clock', 'date')), @(, @('screen time', 'next event', 'network', 'disk', 'graphics card', 'devices'))) {
    $names = $set[0]; $s = $common.Clone(); $s.bar = $names; Settings $s; Start-Bar; Pump 5500; $clock = Island 'Clock' $b
    Check "all six are in the bar: $((Texts $clock | Select-Object -First 6 | ForEach-Object name) -join ' | ')" (@(Texts $clock).Count -ge 8)
    for ($i = 0; $i -lt $names.Count; $i++) {
      $at = $screen.X + (Spot $i); Press $i
      if ($names[$i] -eq 'date') { Check 'the date opens the whole board' ((Shows) -and (Wide (Board)) -eq 700) } else { $front = [N]::GetForegroundWindow(); Check "$($names[$i]) opens by itself, in front: $([N]::Class($front)) $([N]::Title($front))" ((Shows) -and (Wide (Board)) -eq 320) }
      Shot "details-$($names[$i] -replace ' ', '-')" (Board) 12
      if ($names[$i] -eq 'to-dos') {
        Click (Board) 60 52; Check 'a click ticks a to-do' ((Saved).todos[0].done); Shot 'details-ticked' (Board) 12
        Right (Board) 60 52; Check 'and a right click removes it' (@((Saved).todos).Count -eq 1)
      }
      if ($i -eq 1) { Press 0; Check 'another reading takes its place' ((Shows) -and (Wide (Board)) -eq 320); Press 0; Check 'the same one closes it' (-not (Shows)); Press 1
        Move-To $clock 5 40; Leave $clock; Pump 700; $r = [N]::Rect($clock); Click $clock (($r.R - $r.L) * 96 / [N]::GetDpiForWindow($clock) - 40) 22; Pump 700; Check 'the clock goes on to the whole board' ((Shows) -and (Wide (Board)) -eq 700) }
      if (Shows) { Tap (Board) 27; Pump 400 }; Check 'Esc closes it' (-not (Shows))
    }
    Leave $clock; Check 'the bar still runs' (-not $bar.HasExited); Stop-Bar
  }
  if ($Online) {
    $s = $common.Clone(); $s.bar = @('weather', 'sun', 'currencies'); $s.city = 'Rome'; $s.money = 'EUR USD'; Settings $s; Start-Bar; Pump 9000; $clock = Island 'Clock' $b
    "online: $((Texts $clock | Select-Object -First 3 | ForEach-Object name) -join ' | ')"
    foreach ($i in 0..2) { Press $i; Check "$($s.bar[$i]) opens by itself" ((Shows) -and (Wide (Board)) -eq 320); Shot "details-$($s.bar[$i])" (Board) 12; Tap (Board) 27; Pump 400 }
    Leave $clock; Stop-Bar
  }
  # At the side of the screen it stands beside the bar.
  $s = $common.Clone(); $s.bar = @('AI limits'); $s.edge = 'left'; Settings $s; Start-Bar; Pump 1500; $clock = Island 'Clock' $b; Click $clock 22 20; Pump 700; $r = [N]::Rect((Board)); $c = [N]::Rect($clock)
  Check "at the side it stands beside the bar" ((Shows) -and $r.L -ge $c.R -and $r.B -le $screen.Bottom); Shot 'details-side' (Board) 60; Stop-Bar
} finally { Stop-Bar; Remove-Item $kept -EA 0; Remove-Item -Recurse $box -Force -EA 0 }
