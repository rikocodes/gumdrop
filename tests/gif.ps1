# What a GIF in the pill costs on a second bar: no picture, closed, open, with a song, and behind a full-screen window. About two minutes. With -Look it takes pictures instead: with a pattern, a song and a timer. Made for the sandbox, because it plays a song and covers the screen.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap", [switch]$Look)
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
# The made-up song of light.ps1.
$tree = [Management.Automation.Language.Parser]::ParseFile("$PSScriptRoot\light.ps1", [ref]$null, [ref]$null)
[void][Reflection.Assembly]::LoadWithPartialName('System.Runtime.WindowsRuntime')
foreach ($f in $tree.FindAll({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -in 'Await', 'Start-Song' }, $true)) { . ([scriptblock]::Create($f.Extent.Text)) }
Add-Type @'
using System; using System.IO; using System.Runtime.InteropServices;
public class G {
  [DllImport("kernel32.dll")] static extern bool QueryProcessCycleTime(IntPtr p, out ulong c);
  public static ulong Of(IntPtr p) { ulong c; QueryProcessCycleTime(p, out c); return c; }
  // Drifting colours. Without packing, because only the size in memory counts. A still one has the same frame over and over.
  public static void Make(string path, int w, int h, int frames, bool still) {
    using (var f = new BinaryWriter(File.Create(path))) {
      f.Write(new byte[] { 71, 73, 70, 56, 57, 97 }); f.Write((short)w); f.Write((short)h); f.Write(new byte[] { 0xF7, 0, 0 });
      for (int i = 0; i < 256; i++) for (int k = 0; k < 3; k++) f.Write((byte)(128 + 110 * Math.Sin(i * Math.PI / 128 + k * 2.1)));
      f.Write(new byte[] { 0x21, 0xFF, 11 }); f.Write(System.Text.Encoding.ASCII.GetBytes("NETSCAPE2.0")); f.Write(new byte[] { 3, 1, 0, 0, 0 });
      for (int n = 0; n < frames; n++) {
        double t = still ? 0 : n * 2 * Math.PI / frames;
        f.Write(new byte[] { 0x21, 0xF9, 4, 4, (byte)(n % 3 == 2 ? 4 : 3), 0, 0, 0, 0x2C, 0, 0, 0, 0 }); f.Write((short)w); f.Write((short)h); f.Write(new byte[] { 0, 8 });
        var o = new MemoryStream(); int bits = 0, held = 0;
        Action<int> put = c => { bits |= c << held; held += 9; while (held >= 8) { o.WriteByte((byte)bits); bits >>= 8; held -= 8; } };
        for (int i = 0; i < w * h; i++) {
          if (i % 250 == 0) put(256);
          int x = i % w, y = i / w; put((int)(128 + 60 * Math.Sin(x / 37.0 + t) + 60 * Math.Sin(y / 23.0 - t + x / 90.0)) & 255);
        }
        put(257); if (held > 0) o.WriteByte((byte)bits);
        var b = o.ToArray(); for (int i = 0; i < b.Length; i += 255) { int c = Math.Min(255, b.Length - i); f.Write((byte)c); f.Write(b, i, c); }
        f.Write((byte)0);
      }
      f.Write((byte)0x3B);
    }
  }
}
'@
$mhz = (Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0').'~MHz'
function Cost($name) { Pump 5000; $v = foreach ($n in 1..3) { $c = [G]::Of($bar.Handle); $t = [Diagnostics.Stopwatch]::StartNew(); Pump 5000; [math]::Round(([G]::Of($bar.Handle) - $c) / $mhz / $t.ElapsedMilliseconds * 5, 1) }; $bar.Refresh(); "     ${name}: $($v -join ', ') ms in 5 s, $([int]($bar.PrivateMemorySize64 / 1MB)) MB" }
function Wear($picture, $pattern = 'none', $big = 50) { Settings @{ edge = 'bottom'; size = 115; brought = $true; apps = $Own; bar = @('processor', 'memory', 'disk', 'weather', 'world clock'); look = @{ mode = 'dark'; accent = '#446bff'; clear = 60; tint = 50; corners = 100 }; pill = @{ pattern = $pattern; picture = $picture; show = 50; fit = 'fill'; big = $big } }; Start-Bar }
function Pill { Island 'Now' $b }
function Ask($t) {
  $find = [N]::Of($bar.Id, 'BarSearch', '')[0]; $all = [System.Windows.Automation.Condition]::TrueCondition
  ([System.Windows.Automation.AutomationElement]::FromHandle((Island 'Apps' $b)).FindAll('Children', $all) | Where-Object { $_.Current.Name -eq 'Start' }).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 600
  foreach ($c in $t.ToCharArray()) { [void][N]::PostMessageW($find, 0x102, [IntPtr][int]$c, [IntPtr]1) }; Pump 600; Tap $find 13; Pump 900
}
New-Item -ItemType Directory -Force "$box\images" | Out-Null; [G]::Make("$box\images\moves.gif", 460, 256, 59, $false); [G]::Make("$box\images\still.gif", 460, 256, 4, $true)
$player = $null; $back = New-Object System.Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; ShowInTaskbar = $false; BackColor = [System.Drawing.Color]::FromArgb(110, 90, 130); Bounds = (New-Object System.Drawing.Rectangle $b.X, ($b.Y + 60), $b.Width, ($b.Height - 60)) }
try {
  $back.Show()
  if ($Look) {
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
    # The same frame over and over, so two builds can be laid side by side.
    foreach ($p in @('plain', 'none', 50), @('dots', 'dots', 50), @('small', 'none', 0)) { Wear 'still.gif' $p[1] $p[2]; Pump 2500; Shot "still-$($p[0])" (Pill) 10; Move-To (Pill) 60 20; Pump 2500; Shot "still-$($p[0])-open" (Pill) 10; Stop-Bar }
    Wear 'moves.gif'; Pump 2500; Ask 'timer 5 min'; Pump 1500
    foreach ($n in 0..9) { Shot "timer-$n" (Pill) 10; Pump 420 }
    Move-To (Pill) 60 20; Pump 2000; foreach ($n in 0..5) { Shot "timer-open-$n" (Pill) 10; Pump 420 }; Leave (Pill); Stop-Bar
    Start-Song; Pump 1000
    foreach ($p in 'none', 'dots') { Wear 'moves.gif' $p; Pump 3500; foreach ($n in 0..3) { Shot "song-$p-$n" (Pill) 10; Pump 130 }; Move-To (Pill) 60 20; Pump 2500; foreach ($n in 0..2) { Shot "song-$p-open-$n" (Pill) 10; Pump 400 }; Leave (Pill); Stop-Bar }
  } else {
    Wear ''; Cost 'no picture, closed'; Stop-Bar
    Wear 'moves.gif'; Cost 'GIF, closed'
    Move-To (Pill) 60 20; Pump 1000; Cost 'GIF, open'; Shot 'gif-open' (Pill) 10; Leave (Pill); Pump 1000
    Start-Song; Cost 'GIF, closed, with a song'; Shot 'gif-song' (Pill) 10; $player.Pause()
    $full = New-Object System.Windows.Forms.Form -Property @{ Text = 'Full'; FormBorderStyle = 'None'; StartPosition = 'Manual'; Bounds = $b; BackColor = 'Black' }; $full.Show(); $full.Activate(); Pump 2500
    if ([N]::IsWindowVisible((Pill))) { '     not checked: the bar did not hide' } else { Cost 'GIF, hidden behind a full-screen window' }; $full.Close()
  }
  if ($bar.HasExited -and -not $Look) { "FAIL bar closed, code $($bar.ExitCode)" }
} finally { $back.Close(); if ($player) { $player.Dispose() }; Stop-Bar; Remove-Item -Recurse $box -EA 0 }
