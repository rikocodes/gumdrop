# The card of earbuds that connect, and the readings that came with it. A test has no Bluetooth, so the second bar is told what connects. It also measures what the card costs. About two minutes. Made for the sandbox, because it shows a second bar.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type @'
using System; using System.Runtime.InteropServices;
public class D {
  [StructLayout(LayoutKind.Sequential)] struct COPY { public IntPtr id; public int size; public IntPtr data; }
  [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, ref COPY c);
  [DllImport("kernel32.dll")] static extern bool QueryProcessCycleTime(IntPtr p, out ulong c);
  public static ulong Of(IntPtr p) { ulong c; QueryProcessCycleTime(p, out c); return c; }
  public static int Connect(IntPtr h, string s) { var b = System.Text.Encoding.UTF8.GetBytes(s); var c = new COPY(); c.id = (IntPtr)2; c.size = b.Length; c.data = Marshal.AllocHGlobal(b.Length); Marshal.Copy(b, 0, c.data, b.Length); var r = (int)SendMessageW(h, 0x4A, IntPtr.Zero, ref c); Marshal.FreeHGlobal(c.data); return r; }
}
'@
function Say($what, $ok) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
function Pill { Island 'Now' $b }
function Tall { $r = [N]::Rect((Pill)); [math]::Round(($r.B - $r.T) * 96 / [N]::GetDpiForWindow((Pill))) }
function Joins($sign, $name, $full) { [void][D]::Connect([N]::Of($bar.Id, 'BarBeside', '')[0], "$([char]$sign)|$name|$full") }
$mhz = (Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0').'~MHz'
function Cost($name, $ms) { $c = [D]::Of($bar.Handle); $t = [Diagnostics.Stopwatch]::StartNew(); Pump $ms; $all = $t.ElapsedMilliseconds; $bar.Refresh(); "     ${name}: $([math]::Round(([D]::Of($bar.Handle) - $c) / $mhz / 1000 / $all * 100, 2))% of one core, $([math]::Round($bar.PrivateMemorySize64 / 1MB, 1)) MB" }
$base = @{ brought = $true; size = 100; apps = $Own; todos = @(@{ text = 'Buy milk'; done = $false }, @{ text = 'Call mum'; done = $true }, @{ text = 'Water the plants'; done = $false }); bar = @('devices', 'to-dos', 'next event', 'network', 'currencies'); look = @{ mode = 'dark'; accent = '#5b9bff' } }
try {
  Settings $base; Start-Bar; [void]$bar.Handle; Pump 2500
  Say "at rest the pill is $(Tall) high" ((Tall) -eq 44)
  Shot 'readings' (Island 'Clock' $b) 10
  Right (Island 'Clock' $b) 400 22; Area 'menu' ($b.Right - 900) ($b.Bottom - 800) 900 800; Menus | ForEach-Object { [N]::Send($_, 0x100, 0x1B, 0, 0) }; Pump 600
  Cost 'at rest' 8000
  $n = 0
  foreach ($d in @(0xE7F6, 'My earbuds', 64), @(0xE7F6, 'Studio headphones', 80), @(0xE962, 'Desk mouse', 15), @(0xE7FC, 'Wireless Controller', 55), @(0xE8EA, 'Phone', '')) {
    Joins $d[0] $d[1] $d[2]
    if ($n -eq 0) { foreach ($i in 0..7) { Shot "arrives-$i" (Pill) 10; Pump 90 } }
    Pump 1500; $like = if ($n) { 44 } else { 124 }; Say "$($d[1]) makes the pill $(Tall) high" ((Tall) -eq $like); Shot "card-$n" (Pill) 10; $n++
  }
  Joins 0xE7F6 'My earbuds' 64; Pump 2000; Click (Pill) 60 60; Pump 900; Say "a click closes it: $(Tall)" ((Tall) -eq 44); Leave (Pill)
  Shot 'readings-devices' (Island 'Clock' $b) 10
  Joins 0xE7F6 'My earbuds' 64; Cost 'arriving, the first 1.7 s' 1700; Cost 'swaying' 3000
  Pump 1800; Say "after five seconds it is gone: $(Tall)" ((Tall) -eq 44)
  Pump 1500; Cost 'at rest again' 8000
  Joins 0xE7F6 'AirPods Pro' 72; Cost 'AirPods arriving, the first 1.7 s' 1700; Shot 'airpods' (Pill) 10; Cost 'AirPods swaying' 2500; Pump 2500
  # The mouse turns it and keeps it.
  Joins 0xE7F6 'My earbuds' 64; Pump 2200; Shot 'turn-0' (Pill) 10
  foreach ($x in 0..20) { Move-To (Pill) (40 + $x * 10) 60 }; Shot 'turn-1' (Pill) 10; Pump 6000
  Say "under the mouse it stays: $(Tall)" ((Tall) -eq 124); Leave (Pill); Pump 2600; Say "and goes when the mouse goes: $(Tall)" ((Tall) -eq 44)
  # A click on the battery in the bar shows the emptiest first.
  Click (Island 'Clock' $b) 30 22; Pump 900; Say "a click on the battery tells the emptiest: $(Tall)" ((Tall) -eq 44); Shot 'clicked' (Pill) 10
  foreach ($i in 1, 2) { Click (Island 'Clock' $b) 30 22; Pump 900 }; Say "and two more clicks reach the earbuds: $(Tall)" ((Tall) -eq 124); Shot 'clicked-again' (Pill) 10; Leave (Island 'Clock' $b); Stop-Bar
  foreach ($e in 'top', 'left') { Settings ($base + @{ edge = $e }); Start-Bar; Joins 0xE7F6 'My earbuds' 64; Pump 2200; Shot "edge-$e" (Pill) 10; Stop-Bar }
  $clear = $base.Clone(); $clear.look = @{ mode = 'dark'; accent = '#5b9bff'; clear = 100; blur = $false }; Settings $clear; Start-Bar; Joins 0xE7F6 'My earbuds' 64; Pump 2200; Shot 'clear' (Pill) 10; Stop-Bar
  $light = $base.Clone(); $light.look = @{ mode = 'light'; accent = '#e0467c' }; $light.size = 150; Settings $light; Start-Bar; foreach ($n in 'My earbuds', 'AirPods Pro') { Joins 0xE7F6 $n 64; Pump 2200; Shot "light-$n" (Pill) 10 }; Stop-Bar
} finally { Stop-Bar; Remove-Item $box -Recurse -Force -EA 0 }
