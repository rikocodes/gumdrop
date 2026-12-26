# Checks the settings window and the looks on a second bar: every ready-made look, sliders, switches, keys and what is saved. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
$A = [System.Windows.Automation.AutomationElement]
function Named($h, $like) { $A::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like $like } | Select-Object -First 1 }
function Middle-Of($h, $like) { $r = (Named $h $like).Current.BoundingRectangle; $o = [N]::Rect($h); $k = [N]::GetDpiForWindow($h) / 96; @((($r.X + $r.Width / 2 - $o.L) / $k), (($r.Y + $r.Height / 2 - $o.T) / $k)) }
function Pick($like) { $m = Middle-Of $set $like; Click $set $m[0] $m[1]; Pump 700 }
function Bars($name) { foreach ($i in 'Apps', 'Now', 'Clock') { Shot "$name-$i" (Island $i $here) 6 } }
$mouse = [System.Windows.Forms.Cursor]::Position; $here = [System.Windows.Forms.Screen]::FromPoint($mouse).Bounds
# A plain window behind it, so the pictures show nothing private.
$back = New-Object System.Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; ShowInTaskbar = $false; TopMost = $true; Bounds = (New-Object System.Drawing.Rectangle ($here.Left + $here.Width / 2 - 500), ($here.Top + $here.Height / 2 - 450), 1000, 900) }
$back.Add_Paint({ param($s, $e) $r = $s.ClientRectangle; $e.Graphics.FillRectangle((New-Object System.Drawing.Drawing2D.LinearGradientBrush $r, ([System.Drawing.Color]::FromArgb(255, 196, 140)), ([System.Drawing.Color]::FromArgb(150, 70, 130)), 60.0), $r) })
try {
  Settings @{ edge = 'top'; brought = $true; apps = $Own; bar = @('processor', 'memory') }; $back.Show(); Start-Bar
  $set = [N]::Of($bar.Id, 'BarSettings', '')[0]; $find = [N]::Of($bar.Id, 'BarSearch', '')[0]
  (Named (Island 'Apps' $here) 'Start').GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 600
  foreach ($c in 'gumdrop set'.ToCharArray()) { [void][N]::PostMessageW($find, 0x102, [IntPtr][int]$c, [IntPtr]1) }; Pump 600; Tap $find 13; Pump 900
  "search opens it: $([N]::IsWindowVisible($set))"
  foreach ($l in 'Gumdrop', 'Glass', 'Paper', 'Ink', 'Candy') { Pick "$l, look*"; Shot "look-$l" $set 20; Bars "look-$l"; $s = (Saved).look; "$l saved: $($s.mode) clear $($s.clear) tint $($s.tint) corners $($s.corners) flat $($s.flat), chosen: $([bool](Named $set "$l, look, chosen"))" }
  Pick 'Gumdrop, look*'; Pick 'Colour, My own*'; Pick 'My colour*'; "own colour saved: $((Saved).look.accent)"; Shot 'own' $set 20; Bars 'own'
  # A drag, and the file only after it ends.
  $m = Middle-Of $set 'Round corners*'; $p = At $set $m[0] $m[1]; [N]::Send($set, 0x201, 1, $p[0], $p[1]); Pump 60; $q = At $set 185 $m[1]; [N]::Send($set, 0x200, 1, $q[0], $q[1]); Pump 300
  "during a drag: $((Saved).look.corners)"; [N]::Send($set, 0x202, 0, $q[0], $q[1]); Pump 400; "after it: $((Saved).look.corners)"; Shot 'square' $set 20; Bars 'square'
  # Keys: from the first page to the third, and a switch there.
  Tap $set 9; Tap $set 9; Tap $set 9; Tap $set 32; Pump 500; Shot 'bar-page' $set 20
  "page changed: $([bool](Named $set 'Bar, page, chosen'))"; Pick 'Names next to the icons*'; "names saved: $((Saved).options -contains 'names')"
  Pick 'Edge of the screen, Left*'; Pump 600; "edge saved: $((Saved).edge), still open: $([N]::IsWindowVisible($set))"; Pick 'Edge of the screen, Bottom*'; Pick 'Edge of the screen, Top*'
  Pick 'Clock, tray, page*'; Shot 'clock-page' $set 20; Pick 'Show seconds*'; Pump 400; "seconds saved: $((Saved).options -contains 'seconds')"; Pick 'Show seconds*'
  $c = (Get-Process -Id $bar.Id).CPU; Pump 5000; "processor while it stands open: $([math]::Round(((Get-Process -Id $bar.Id).CPU - $c) / 5 * 100, 1))% of one core"
  Tap $set 27; Pump 500; "escape closes it: $(-not [N]::IsWindowVisible($set))"
  $c = (Get-Process -Id $bar.Id).CPU; Pump 5000; "and once it is closed: $([math]::Round(((Get-Process -Id $bar.Id).CPU - $c) / 5 * 100, 1))%"
  # The other windows in the light look.
  Stop-Bar; Settings @{ edge = 'top'; brought = $true; apps = $Own; bar = @('processor', 'memory'); todos = @(@{ text = 'Buy milk'; done = $false }); look = @{ mode = 'light' } }; Start-Bar
  $clock = Island 'Clock' $here; $hub = [N]::Of($bar.Id, 'BarBeside', '')[0]
  (Named $clock 'Board*').GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 1500; Shot 'light-board' ([N]::Of($bar.Id, 'BarBoard', '')[0]) 20; Tap ([N]::Of($bar.Id, 'BarBoard', '')[0]) 27; Pump 400
  (Named $clock 'Quick controls').GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 1200; Shot 'light-quick' ([N]::Of($bar.Id, 'BarPanel', '')[0]) 20; Tap ([N]::Of($bar.Id, 'BarPanel', '')[0]) 27; Pump 400
  [void][N]::PostMessageW($hub, 0x8003, [IntPtr]14, [IntPtr]0); Pump 1200; Shot 'light-pill' (Island 'Now' $here) 20; Bars 'light'
  if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" }
} finally { $back.Close(); Stop-Bar; Remove-Item -Recurse $box }
