# Carries every island along the edge with the real mouse, and closes apps from "More apps". It is the only bar, so run it through sandbox.ps1. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
Add-Type @'
using System; using System.Runtime.InteropServices;
public class S {
  [StructLayout(LayoutKind.Sequential)] public struct BOX { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out BOX r);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
}
'@
function Button($f) { [S]::mouse_event($f, 0, 0, 0, [UIntPtr]::Zero); Pump 60 }
function Point($x, $y) { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ([int]$x), ([int]$y); [S]::mouse_event(1, 0, 0, 0, [UIntPtr]::Zero) }
function Press($x, $y) { Point $x $y; Pump 80; Button 2; Button 4; Still 150 }
# An island without its shadow: where it is along the edge, in units, and how big a unit is.
function Isle($name) {
  $r = New-Object S+BOX; [void][S]::GetWindowRect($script:isles[$name], [ref]$r); $e = 6 * $k
  $a, $z = $(if ($side) { ($r.T + $e), ($r.B - $e) } else { ($r.L + $e), ($r.R - $e) }); $m = $(if ($side) { ($r.L + $r.R) / 2 } elseif ($script:top) { $r.T + $e + 22 * $k } else { $r.B - $e - 22 * $k })
  [pscustomobject]@{ Name = $name; A = $a / $k; Z = $z / $k; Mid = $m }
}
function Row { 'Apps', 'Now', 'Clock' | ForEach-Object { Isle $_ } | Sort-Object A }
function Order { (Row).Name -join ' ' }
# The least room between two islands, or between one and the end of the screen.
function Least { $r = @(Row); [Math]::Round((@($r[0].A, ($r[1].A - $r[0].Z), ($r[2].A - $r[1].Z), ($full - $r[2].Z)) | Measure-Object -Minimum).Minimum, 1) }
# The same for a while, so it also counts while things still move.
function Watch($ms) { $t = [Diagnostics.Stopwatch]::StartNew(); $w = 999; while ($t.ElapsedMilliseconds -lt $ms) { $w = [Math]::Min($w, (Least)); Pump 12 }; $w }
function At-Edge($u, $mid) { if ($side) { Point $mid ($u * $k) } else { Point ($u * $k) $mid } }
function Start-One($s) {
  $s.brought = $s.mended = $true; if ($null -eq $s.options) { $s.options = @('desktops', 'bin') }; Settings $s
  Point ($b.Width / 2) 200; Start-Bar $(if ($s.bar.Count -gt 2) { 1200 } else { 300 }); Again
}
function Again {
  $script:isles = @{}; foreach ($n in 'Apps', 'Now', 'Clock') { $script:isles[$n] = Island $n $b }
  $r = New-Object S+BOX; [void][S]::GetWindowRect($isles.Apps, [ref]$r); $script:side = $r.B - $r.T -gt $r.R - $r.L; $script:top = $r.T -lt 100 -and -not $side
  $script:k = [Math]::Min($r.B - $r.T, $r.R - $r.L) / 56; $script:least = 6 - 1.6 / $k; $script:full = $(if ($side) { $b.Height } else { $b.Width }) / $k
}
# Takes an island at a part that is no app, and carries it until that part is at $to. The room between islands counts on the way, but not to the one that is carried, which lies over them.
function Carry($name, [double]$grab, [double]$to) {
  $i = Isle $name; $from = $(if ($grab -ge 0) { $i.A + $grab } else { $i.Z + $grab })
  At-Edge $from $i.Mid; Pump 100; Button 2
  foreach ($n in 1..12) { At-Edge ($from + ($to - $from) * $n / 12) $i.Mid; Pump 25 }
  Pump 250; $script:held = Isle $name; Button 4; At-Edge ($full / 2) 200; Point ($b.Width / 2) 200; Still 300 200
}
$pins = 'charmap', 'cmd', 'notepad', 'write', 'mspaint', 'calc', 'regedit', 'taskmgr', 'mmc', 'control', 'msinfo32', 'cleanmgr', 'dfrgui', 'osk', 'magnify', 'narrator', 'perfmon', 'resmon' | ForEach-Object { @{ app = "|$env:windir\System32\$_.exe"; name = $_ } }
$all = 'processor', 'memory', 'disk', 'network', 'date'
$bottom = { Area $args[0] 0 ($b.Height - 230 * $k) $b.Width (230 * $k) }
try {
  Start-One @{ size = 75; apps = $pins[0..3]; bar = $all[0, 1] }
  $home0 = Row; Say "at home: $(Order), $(Least) between them on $([int]$full) units" ((Order) -eq 'Apps Now Clock' -and [Math]::Abs(($home0[1].A + $home0[1].Z) / 2 - $full / 2) -lt 1.5 -and [Math]::Abs($full - $home0[2].Z - 6) -lt 1.5)
  Carry 'Now' 20 20; Say "the pill goes to the start: $(Order), it starts at $([Math]::Round((Isle 'Now').A, 1)), $(Least) between them" ((Order) -eq 'Now Apps Clock' -and (Isle 'Now').A -lt 8 -and (Least) -ge $least)
  & $bottom 'pill-first'
  $apps = (Isle 'Apps').A; $p = Isle 'Now'; At-Edge (($p.A + $p.Z) / 2) $p.Mid; [void](Until 3 { $p = Isle 'Now'; $p.Z - $p.A -gt 370 }); Still; $p = Isle 'Now'; & $bottom 'pill-first-open'
  Say "  it opens to $([int]($p.Z - $p.A)) and the apps hold still: $([Math]::Round((Isle 'Apps').A - $apps, 1)), $(Least) between them" ($p.Z - $p.A -gt 370 -and [Math]::Abs((Isle 'Apps').A - $apps) -lt 1 -and (Least) -ge $least)
  # Taken while it is open, which is how a mouse nearly always finds it.
  Carry 'Now' 200 ($full * 0.72); Say "taken while open: $(Order), its middle at $([Math]::Round(((Isle 'Now').A + (Isle 'Now').Z) / 2 / $full, 2)) of the edge, $(Least) between them" ((Order) -eq 'Apps Now Clock' -and [Math]::Abs((Isle 'Now').A - $held.A) -lt 12 -and (Least) -ge $least)
  Say "  the apps are back at the start: $([Math]::Round((Isle 'Apps').A, 1))" ((Isle 'Apps').A -lt 8)
  Carry 'Clock' -20 330; Say "the clock goes to the start: $(Order), held at $([int]$held.A), $(Least) between them" ((Order) -eq 'Clock Apps Now' -and (Least) -ge $least)
  Carry 'Apps' 20 ($full - 60); Say "the apps go to the end: $(Order), they end $([Math]::Round($full - (Isle 'Apps').Z, 1)) before it, $(Least) between them" ((Row)[2].Name -eq 'Apps' -and $full - (Isle 'Apps').Z -lt 8 -and (Least) -ge $least)
  & $bottom 'all-moved'; $was = Row; $places = (Saved).places -join ', '
  # A click still is a click, and the board opens with the clock.
  $c = Isle 'Clock'; Press (($c.Z - 40) * $k) $c.Mid; $r = [N]::Of($bar.Id, 'BarBoard', '')[0]; $q = New-Object S+BOX; [void][S]::GetWindowRect($r, [ref]$q); & $bottom 'board-by-clock'
  Say "a click opens the board at $([int]($q.L / $k + 22)) to $([int]($q.R / $k - 22)), and the clock ends at $([int]$c.Z)" ([N]::IsWindowVisible($r) -and ([Math]::Abs($q.R / $k - 22 - $c.Z) -lt 3 -or $q.L / $k + 22 -lt 8))
  Press (($c.Z - 40) * $k) $c.Mid
  Stop-Bar; Start-Bar; Again; $now = Row
  Say "after a restart: $($places), $(Order)" ((Order) -eq ($was.Name -join ' ') -and -not (0..2 | Where-Object { [Math]::Abs($was[$_].A - $now[$_].A) -gt 6 }))
  # The menu puts them back: Position (the first of two that start with a P), then the line that starts with a P.
  $p = Isle 'Clock'; Point (($p.Z - 40) * $k) $p.Mid; Pump 100; Button 8; Button 16; Pump 500; foreach ($n in 'p', '{RIGHT}', 'p') { [System.Windows.Forms.SendKeys]::SendWait($n); Pump 400 }; Point ($b.Width / 2) 200; Pump 900
  Say "the menu puts them back: $((Saved).places -join ', ')" ((Order) -eq 'Apps Now Clock' -and [Math]::Abs((Isle 'Apps').A - 6) -lt 1.5 -and [Math]::Abs((Isle 'Clock').Z - $home0[2].Z) -lt 1.5)
  Stop-Bar
  # Every order on a small and a big screen, with everything on. Out of the middle the pill leaves more room for the apps.
  foreach ($size in 75, 200) { foreach ($case in @('apps 0', 'pill 5000', 'clock 10000'), @('pill 0', 'apps 5000', 'clock 10000'), @('clock 0', 'apps 5000', 'pill 10000'), @('apps 3000', 'clock 3100', 'pill 3200')) {
    Start-One @{ size = $size; apps = $pins; bar = $all; places = $case }
    $worst = $moving = Least; foreach ($n in 'Apps', 'Clock') { $i = Isle $n; foreach ($j in 0..6) { At-Edge ($i.A + 8 + ($i.Z - $i.A - 16) * $j / 6) $i.Mid; $moving = [Math]::Min($moving, (Watch 130)); $worst = [Math]::Min($worst, (Least)) } }
    $p = Isle 'Now'; At-Edge (($p.A + $p.Z) / 2) $p.Mid; $moving = [Math]::Min($moving, (Watch 900)); $worst = [Math]::Min($worst, (Least)); Area "size-$size-$($case[0] -replace ' ', '-')" 0 0 $b.Width $b.Height
    Say "$($case -join ', ') on $([int]$full) units: apps $([int]((Isle 'Apps').Z - (Isle 'Apps').A)), $worst between them at the least, $moving while they move" ($worst -ge $least -and $moving -gt 0); Stop-Bar
  } }
  foreach ($edge in 'left', 'top') {
    Start-One @{ size = 100; edge = $edge; apps = $pins[0..2]; bar = @(); places = @('apps 0', 'pill 5000', 'clock 10000') }
    Carry 'Now' 20 20; Say "${edge}: $(Order), $(Least) between them" ((Order) -eq 'Now Apps Clock' -and (Least) -ge $least); Area "edge-$edge" 0 0 $b.Width $b.Height; Stop-Bar
  }
  # An icon still moves inside the island, and the island stays.
  Start-One @{ size = 100; apps = $pins[0..3] }; $i = Isle 'Apps'; At-Edge ($i.A + 4 + 88 + 22) $i.Mid; Pump 100; Button 2; foreach ($n in 1..10) { At-Edge ($i.A + 4 + 88 + 22 + 9.5 * $n) $i.Mid; Pump 25 }; Button 4; Pump 600
  Say "an icon is carried, not the island: $((Saved).apps.name -join ' ')" ((Saved).apps[0].name -ne 'charmap' -and [Math]::Abs((Isle 'Apps').A - $i.A) -lt 1); Stop-Bar
  # "More apps": three windows without room in the bar.
  $forms = 1..3 | ForEach-Object { $f = New-Object System.Windows.Forms.Form -Property @{ Text = "Window number $_"; StartPosition = 'Manual'; Left = 40 * $_; Top = 40 * $_; Width = 300; Height = 160 }; $f.Show(); $f }
  Start-One @{ size = 200; apps = $pins; options = @() }; $began = Get-Date; $open = { @($forms | Where-Object { -not $_.IsDisposed -and $_.Visible }).Count }
  $i = Isle 'Apps'; Press (($i.Z - 26) * $k) $i.Mid; $h = [N]::Of($bar.Id, 'BarPanel', '')[0]
  # The list starts with closed apps, so it goes to its end.
  $q = New-Object S+BOX; $box2 = { [void][S]::GetWindowRect($h, [ref]$q); [pscustomobject]@{ L = $q.L / $k + 22; T = $q.T / $k + 22; R = $q.R / $k - 22; B = $q.B / $k - 22 } }
  $w = & $box2; Point (($w.L + 150) * $k) (($w.T + 100) * $k); foreach ($n in 1..20) { [S]::mouse_event(0x800, 0, 0, -120, [UIntPtr]::Zero); Pump 15 }; Pump 500; Area 'more-apps' 0 0 $b.Width $b.Height
  $end = { $w = & $box2; @((($w.R - 34) * $k), (($w.B - 35) * $k)) }
  $e = & $end; Point $e[0] $e[1]; Pump 300; Area 'more-apps-cross' 0 0 $b.Width $b.Height; Press $e[0] $e[1]
  Say "the cross closes one app: $(& $open) of 3 left, the list stays open" ((& $open) -eq 2 -and [N]::IsWindowVisible($h))
  $e = & $end; Press $e[0] $e[1]; while (((Get-Date) - $began).TotalSeconds -lt 5.5) { Pump 100 }; $e = & $end; Press $e[0] $e[1]; Area 'more-apps-after' 0 0 $b.Width $b.Height; Say "and the others: $(& $open) left" ((& $open) -eq 0)
  Check { "the pill offers to open it again: $(Says)" } { (Says) -like '* closed*Click to reopen' }
  $e = & $end; Press $e[0] $e[1]; Pump 600; Say 'a closed app has no cross: a click there starts it and closes the list' (-not [N]::IsWindowVisible($h)); Stop-Bar
  # The last one that had no room: nothing is left to show.
  $forms = 1..12 | ForEach-Object { $f = New-Object System.Windows.Forms.Form -Property @{ Text = "Window number $_"; StartPosition = 'Manual'; Left = 30 * $_; Top = 30; Width = 300; Height = 160 }; $f.Show(); $f }
  Start-One @{ size = 200; apps = @(); options = @() }; $i = Isle 'Apps'; Press (($i.Z - 26) * $k) $i.Mid; $h = [N]::Of($bar.Id, 'BarPanel', '')[0]; $n = 0
  while ([N]::IsWindowVisible($h) -and $n -lt 12) { $e = & $end; Press $e[0] $e[1]; $n++ }
  Say "$n crosses until everything fits, $(& $open) of 12 windows left and the list is gone" ($n -ge 1 -and $n -lt 12 -and (& $open) -gt 0 -and (& $open) -ge 12 - $n) # an app that was started above may be in the list too
} finally { $forms | ForEach-Object { if ($_) { $_.Dispose() } }; End-Test }
