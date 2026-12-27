# Checks that a full board fits a small screen, and that the islands never reach each other: everything on, on screens from small to big, with names, on every edge and in the longest language. It uses the real mouse and is the only bar, so run it through sandbox.ps1. About a minute. -Before checks another version instead.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap", [string]$Before = '')
if ($Before) { $Exe = $Before }
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
Add-Type @'
using System; using System.Runtime.InteropServices;
public class S {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct MODE { [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string name; public short v, dv, size, extra; public int fields, x, y, o, fo; public short c, d, yr, tt, col; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string form; public short lp; public int bits, w, h, fl, hz, a, b, m, dt, r1, r2, pw, ph; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(ref MODE m, int f);
  [StructLayout(LayoutKind.Sequential)] public struct BOX { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out BOX r);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
  public static int Set(int w, int h) { var m = new MODE(); m.size = (short)Marshal.SizeOf(m); m.w = w; m.h = h; m.fields = 0x180000; return ChangeDisplaySettingsW(ref m, 0); }
}
'@
# An island without its shadow, in pixels. Its thickness tells how big a unit is.
function Isle($n) { $h = $script:isles[$n]; $r = New-Object S+BOX; [void][S]::GetWindowRect($h, [ref]$r); $k = [Math]::Min($r.B - $r.T, $r.R - $r.L) / 56; $e = [Math]::Round(6 * $k); [pscustomobject]@{ H = $h; K = $k; L = $r.L + $e; T = $r.T + $e; R = $r.R - $e; B = $r.B - $e } }
function Point($x, $y) { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ([int]$x), ([int]$y); [S]::mouse_event(1, 0, 0, 0, [UIntPtr]::Zero) }
# The room left on both sides of the pill, in units.
function Gaps($side) { $a = Isle 0; $p = Isle 1; $c = Isle 2; if ($side) { @([Math]::Round(($p.T - $a.B) / $a.K), [Math]::Round(($c.T - $p.B) / $a.K)) } else { @([Math]::Round(($p.L - $a.R) / $a.K), [Math]::Round(($c.L - $p.R) / $a.K)) } }
# The least room there was for so long, also while things still move.
function Watch($ms, $side) { $t = [Diagnostics.Stopwatch]::StartNew(); $w = 999; while ($t.ElapsedMilliseconds -lt $ms) { $w = [Math]::Min($w, (Gaps $side | Measure-Object -Minimum).Minimum); Pump 12 }; $w }
# Eight icons next to the clock, and a window with a long name.
$dot = New-Object System.Drawing.Bitmap 16, 16; [System.Drawing.Graphics]::FromImage($dot).Clear([System.Drawing.Color]::Orange)
$icons = 1..8 | ForEach-Object { New-Object System.Windows.Forms.NotifyIcon -Property @{ Icon = [System.Drawing.Icon]::FromHandle($dot.GetHicon()); Text = "Tray icon $_"; Visible = $true } }
$long = New-Object System.Windows.Forms.Form -Property @{ Text = 'A window with a name that is much longer than the pill can ever show on one line, whatever the screen'; StartPosition = 'Manual'; Left = 100; Top = 80; Width = 300; Height = 200 }; $long.Show()
$pins = 'charmap', 'cmd', 'notepad', 'write', 'mspaint', 'calc', 'regedit', 'taskmgr', 'mmc', 'control', 'msinfo32', 'cleanmgr', 'dfrgui', 'osk', 'magnify', 'narrator', 'perfmon', 'resmon' | ForEach-Object { @{ app = "|$env:windir\System32\$_.exe"; name = $_ } }
$all = 'processor', 'memory', 'disk', 'network', 'date', 'world clock'
"screen $($b.Width) x $($b.Height) at $([N]::GetDpiForWindow($long.Handle)); 1920 x 1080 gives $([S]::Set(1920, 1080))"; Pump 1500; $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; "now $($b.Width) x $($b.Height)"
function Case($name, $size, $more = @(), $edge = 'bottom', $language = 'en', $few = $false) {
  $side = $edge -in 'left', 'right'
  Settings @{ brought = $true; size = $size; edge = $edge; language = $language; options = @('desktops', 'bin', 'seconds') + $more; apps = $(if ($few) { $pins[0..2] } else { $pins }); bar = $(if ($few) { $all[0, 4] } else { $all }); clocks = @('Europe/Paris'); tray = @('powershell.exe') }
  Point ($b.Width / 2) 200; Start-Bar 1200
  $script:isles = [N]::Of($bar.Id, 'BarIsland', '') | Where-Object { [N]::IsWindowVisible($_) } | Sort-Object { $r = [N]::Rect($_); $r.L + $r.T } # their names are in the language of the case
  $a = Isle 0; $c = Isle 2; $units = [Math]::Round($(if ($side) { $b.Height } else { $b.Width }) / $a.K)
  $g = Gaps $side; $worst = ($g | Measure-Object -Minimum).Minimum
  if ($side) { Area $name $(if ($edge -eq 'left') { 0 } else { $b.Width - 70 * $a.K }) 0 (70 * $a.K) $b.Height } else { Area $name 0 $(if ($edge -eq 'top') { 0 } else { $b.Height - 62 * $a.K }) $b.Width (62 * $a.K) }
  # The mouse goes along both islands, so everything that grows or speaks has its turn.
  foreach ($i in $a, $c) { $n = 14; foreach ($j in 0..$n) { if ($side) { Point (($i.L + $i.R) / 2) ($i.T + 8 + ($i.B - $i.T - 16) * $j / $n) } else { Point ($i.L + 8 + ($i.R - $i.L - 16) * $j / $n) (($i.T + $i.B) / 2) }; $now = Watch 110 $side; if ($now -lt $worst) { $worst = $now; if ($now -lt 5) { Area "$name-worst" 0 0 $b.Width $b.Height } } } }
  Say "$name, $units units: $($g -join ' and ') beside the pill, $worst at the least under the mouse" ($worst -ge 5)
  if (-not $side) { Point ($b.Width / 2) 200; Still 250; $p = Isle 1; Point (($p.L + $p.R) / 2) (($p.T + $p.B) / 2); [void](Until 3 { $p = Isle 1; $p.B - $p.T -gt 100 * $a.K }); Still; $p = Isle 1; $g = @([Math]::Round(($p.L - (Isle 0).R) / $a.K), [Math]::Round(((Isle 2).L - $p.R) / $a.K)); Area "$name-open" 0 0 $b.Width $b.Height; Say "  open, $($g -join ' and ') beside it" ($p.B - $p.T -gt 150 * $a.K -and ($g | Measure-Object -Minimum).Minimum -ge 5) }
  Stop-Bar
}
try {
  Case 'big' 75; Case 'full-hd' ([int]($b.Width / 19.2)); Case 'names' ([int]($b.Width / 19.2)) @('names'); Case 'few-names' 100 @('names') -few $true
  Case 'large' 130; Case 'half' 150 -language 'fr'; Case 'small' 200 -language 'it'
  Case 'left' 100 -edge 'left'; Case 'right' 150 -edge 'right'; Case 'top' 150 @('grow') 'top'
  # A board with more cards than a small screen is high.
  Settings @{ brought = $true; size = 200; options = @(); apps = @($pins[0]); clocks = @('Europe/Paris'); todos = @(1..8 | ForEach-Object { @{ text = "Thing $_"; done = $false } }) }
  Point 200 200; Start-Bar; $script:isles = @(Island 'Apps' $b; Island 'Now' $b; Island 'Clock' $b)
  $c = Isle 2; Point ($c.R - 40 * $c.K) (($c.T + $c.B) / 2); foreach ($m in 2, 4) { [S]::mouse_event($m, 0, 0, 0, [UIntPtr]::Zero); Pump 60 }; Still 300 200
  $r = New-Object S+BOX; [void][S]::GetWindowRect([N]::Of($bar.Id, 'BarBoard', '')[0], [ref]$r); $z = ($r.R - $r.L) / 744; $top = $r.T + 22 * $z
  Area 'board' 0 0 $b.Width $b.Height; Say "a full board starts at $([int]$top) and ends at $([int]($r.B - 22 * $z)) of $($b.Height)" ($top -ge 0 -and $r.B - 22 * $z -le $c.T)
  Point ($r.L + (22 + 340) * $z) ($r.T + (22 + 12 + 4 * 92 + 34 + 28 + 14) * $z); foreach ($m in 2, 4) { [S]::mouse_event($m, 0, 0, 0, [UIntPtr]::Zero); Pump 60 }; Pump 500
  Say "a click lands on the right line: $((Saved).todos.done -join ' ')" ((Saved).todos[1].done -and @((Saved).todos | Where-Object done).Count -eq 1)
} finally { Stop-Bar; $icons | ForEach-Object Dispose; $long.Close(); Remove-Item $box -Recurse -Force -EA 0 }
