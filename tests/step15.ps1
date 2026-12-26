# Checks the button for virtual desktops, the menu on Start, the shortcuts with the Windows key, the keyboard inside the bar, and what a screen reader finds. About 40 seconds.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
$A = [System.Windows.Automation.AutomationElement]; $one = $null
# The keys themselves are taken by the bar in use, so this one gets the message its own key hook would send.
function Key($what, $c = 0) { [void][N]::PostMessageW($hub, 0x8003, [IntPtr]$what, [IntPtr]$c); Pump 700 }
function Names($h) { $A::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) }
try {
  Settings @{ edge = 'top'; brought = $true; apps = $Own; options = @('desktops') }; Start-Bar
  $apps = Island 'Apps' $b; $pill = Island 'Now' $b; $clock = Island 'Clock' $b; $hub = [N]::Of($bar.Id, 'BarBeside', '')[0]; $First += 44
  Move-To $apps 70 20; Pump 700; Shot 'desks' $apps 6; Shot 'desks-pill' $pill 6
  Right $apps 70 20; $m = Menus; if ($m) { Shot 'menu-desks' $m[0] }; Tap $apps 27; "desktops menu: $($m.Count)"
  Right $apps 26 20; $m = Menus; if ($m) { Shot 'menu-start' $m[0] }; Tap $apps 27; "Start menu: $($m.Count)"
  # The bar follows the screen the mouse is on. Everything below looks at whichever that is.
  $s = [System.Windows.Forms.Screen]::FromPoint([System.Windows.Forms.Cursor]::Position).Bounds; $apps = Island 'Apps' $s; $pill = Island 'Now' $s; $clock = Island 'Clock' $s
  Key 10 0; $one = @(Get-Process charmap -ErrorAction SilentlyContinue | Sort-Object StartTime)[-1]; Pump 900; "Win+1 opened the app: $([bool]$one)"
  Key 10 0; Pump 300; "Win+1 again puts it away: $([N]::IsIconic($one.MainWindowHandle))"; Key 10 0; "and brings it back: $(-not [N]::IsIconic($one.MainWindowHandle))"
  Key 15; $m = Menus; "Win+X: $($m.Count)"; Tap $apps 27
  Key 10 0x400; $m = Menus; "Win+Alt+1: $($m.Count)"; Tap $apps 27
  Key 11; "Win+T gives the bar the keyboard: $([N]::GetForegroundWindow() -eq $apps)"; Pump 600; Shot 'keyed' $apps 6
  Tap $apps 36; Tap $apps 37; Pump 300; "left from Start is the end of the clock: $([N]::GetForegroundWindow() -eq $clock)"; Tap $clock 27; Pump 300
  "Escape gives it back: $([N]::Class([N]::GetForegroundWindow()) -ne 'BarIsland')"
  $quick = [N]::Of($bar.Id, 'BarPanel', '')[0]; Key 13; Pump 300; "Win+A opens the quick controls: $([N]::IsWindowVisible($quick))"; Key 13
  $h = [N]::Rect($pill); Key 14; Pump 600; Shot 'pill-open' $pill; $r = [N]::Rect($pill); "Win+N opens the pill: $(($r.B - $r.T) -gt ($h.B - $h.T) * 1.5)"; Key 14; Pump 500
  foreach ($w in $apps, $pill, $clock) { $v = @(Names $w); "reader: $($A::FromHandle($w).Current.Name), $($v.Count) buttons, all named $(-not ($v | Where-Object { -not $_.Current.Name })), all placed $(-not ($v | Where-Object { $_.Current.BoundingRectangle.Width -lt 4 }))" }
  $v = @(Names $apps); "first ones: $($v[0].Current.Name) | $($v[1].Current.Name) | $($v[2].Current.Name.Split(',')[0])"
  $r = $v[0].Current.BoundingRectangle; "found by place: $($A::FromPoint((New-Object System.Windows.Point ($r.X + 10), ($r.Y + 10))).Current.Name)"
  $status = @(Names $clock) | Where-Object { $_.Current.Name -eq 'Quick controls' }; $status.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 700; "a reader can press one: $([N]::IsWindowVisible($quick))"
  if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" }
} finally { Stop-Bar; if ($one -and -not $one.HasExited) { Stop-Process -Id $one.Id }; Remove-Item -Recurse $box }
