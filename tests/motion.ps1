# Plays every animation in front of a plain backdrop, films it, and reports how smooth it was. Settings go to a temporary folder. About 40 seconds.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\motion", [switch]$Film, [switch]$Still)
$src = Get-Content "$PSScriptRoot\step5.ps1" -Raw
$from = $src.IndexOf('Add-Type -AssemblyName'); $to = $src.IndexOf('if ([F]::FindWindow(''BarControl''')
. ([scriptblock]::Create($src.Substring($from, $to - $from)))
if ([F]::FindWindow('BarControl', $null) -ne [IntPtr]::Zero) { 'another bar is running, not touching it'; exit 1 }
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Collections.Generic; using System.Drawing; using System.Drawing.Imaging; using System.Runtime.InteropServices; using System.Threading; using System.Diagnostics;
public static class Cam {
  static Thread t; static volatile bool on; public static List<string> Marks = new List<string>(); static Stopwatch w = new Stopwatch(); static object key = new object(); static BlockingQ q;
  class BlockingQ { public Queue<KeyValuePair<long, Bitmap>> Q = new Queue<KeyValuePair<long, Bitmap>>(); }
  public static void Start(int x, int y, int wd, int ht, string dir) {
    on = true; q = new BlockingQ(); w.Restart();
    t = new Thread(() => { while (on) { var b = new Bitmap(wd, ht, PixelFormat.Format24bppRgb); long at = w.ElapsedMilliseconds; using (var g = Graphics.FromImage(b)) g.CopyFromScreen(x, y, 0, 0, b.Size); lock (key) q.Q.Enqueue(new KeyValuePair<long, Bitmap>(at, b)); int left = (int)(16 - (w.ElapsedMilliseconds - at)); if (left > 0) Thread.Sleep(left); } });
    t.Start();
    var enc = Array.Find(ImageCodecInfo.GetImageEncoders(), e => e.MimeType == "image/jpeg"); var ps = new EncoderParameters(1); ps.Param[0] = new EncoderParameter(System.Drawing.Imaging.Encoder.Quality, 90L);
    for (int i = 0; i < 3; i++) new Thread(() => { while (true) { KeyValuePair<long, Bitmap> f; lock (key) { if (q.Q.Count == 0) { if (!on) return; f = default(KeyValuePair<long, Bitmap>); } else f = q.Q.Dequeue(); } if (f.Value == null) { Thread.Sleep(3); continue; } f.Value.Save(dir + "\\" + f.Key.ToString("000000") + ".jpg", enc, ps); f.Value.Dispose(); } }).Start();
  }
  public static void Stop() { on = false; t.Join(); while (true) { lock (key) if (q.Q.Count == 0) break; Thread.Sleep(20); } Thread.Sleep(300); }
}
'@
[void](New-Item -ItemType Directory -Force $Out); Remove-Item "$Out\*.jpg" -ErrorAction SilentlyContinue
$box = Join-Path $env:TEMP "bar-motion-$PID"; New-Item -ItemType Directory $box | Out-Null; $env:GUMDROP_HOME = $box
[IO.File]::WriteAllText("$box\settings.json", '{"todos": [{"text": "Send the invoice", "done": false}, {"text": "Buy milk", "done": false}, {"text": "Book the train", "done": true}], "clocks": ["America/New_York", "Asia/Tokyo"]}')
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $mouse = [System.Windows.Forms.Cursor]::Position; $start = [F]::GetForegroundWindow()
$back = New-Object System.Windows.Forms.Form -Property @{ FormBorderStyle = 'Sizable'; StartPosition = 'Manual'; Text = 'Backdrop'; BackColor = [System.Drawing.Color]::FromArgb(58, 66, 92); Left = $b.Left; Top = $b.Top; Width = $b.Width; Height = $b.Height - 52 }
$small = foreach ($c in 'SteelBlue', 'IndianRed') { New-Object System.Windows.Forms.Form -Property @{ StartPosition = 'Manual'; Left = $b.Left + 200; Top = $b.Top + 60; Width = 300; Height = 200; Text = "Demo $c"; BackColor = $c } }
if ($Still) { function Start-Bar { $script:bar = Start-Process $Exe '--still' -PassThru; Pump 2500; $script:se = [F]::FindWindow('BarSearch', 'Search') } }
# Moves like a hand: eased, in small steps.
function Go($h, $x, $y, $ms = 260) {
  $r = [F]::Rect($h); $k = [F]::GetDpiForWindow($h) / 96; $a = [System.Windows.Forms.Cursor]::Position; $tx = $r.L + $x * $k; $ty = $r.T + $y * $k; $t = [Diagnostics.Stopwatch]::StartNew()
  do { $p = [math]::Min(1, $t.ElapsedMilliseconds / $ms); $e = 1 - [math]::Pow(1 - $p, 3); [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ([int]($a.X + ($tx - $a.X) * $e)), ([int]($a.Y + ($ty - $a.Y) * $e)); [F]::Mouse(1); Pump 6 } while ($p -lt 1)
}
function Tap-It { [F]::Mouse(2); Pump 90; [F]::Mouse(4); Pump 60 }
function Part($name, [scriptblock]$do) { $bar.Refresh(); $c = $bar.TotalProcessorTime.TotalMilliseconds; $t = [Diagnostics.Stopwatch]::StartNew(); & $do; $bar.Refresh(); "{0}: {1} ms of processor time in {2} ms" -f $name, [int]($bar.TotalProcessorTime.TotalMilliseconds - $c), $t.ElapsedMilliseconds }
# A silent song with a made-up name, so the pill has something to show.
[void][Reflection.Assembly]::LoadWithPartialName('System.Runtime.WindowsRuntime')
function Await($op, $type) { $m = [WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1; $t = $m.MakeGenericMethod($type).Invoke($null, @($op)); [void]$t.Wait(5000); $t.Result }
function Start-Song {
  $wav = "$box\s.wav"; $size = 8000 * 200; $w = New-Object IO.BinaryWriter ([IO.File]::Create($wav))
  $w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36 + $size)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1); $w.Write([int]8000); $w.Write([int]8000); $w.Write([int16]1); $w.Write([int16]8); $w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write([int]$size)
  $w.Write([byte[]](,128 * $size)); $w.Close()
  $i = New-Object System.Drawing.Bitmap 400, 400; $g = [System.Drawing.Graphics]::FromImage($i); $g.SmoothingMode = 'AntiAlias'
  $g.FillRectangle((New-Object System.Drawing.Drawing2D.LinearGradientBrush (New-Object System.Drawing.Point 0, 0), (New-Object System.Drawing.Point 0, 400), ([System.Drawing.Color]::FromArgb(245, 130, 72)), ([System.Drawing.Color]::FromArgb(120, 30, 60))), 0, 0, 400, 400)
  $g.FillEllipse((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 226, 170))), 120, 90, 160, 160); $g.FillRectangle((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(70, 18, 46))), 0, 270, 400, 130); $g.Dispose(); $i.Save("$box\c.png")
  foreach ($n in 'Windows.Media.Playback.MediaPlayer, Windows.Media.Playback', 'Windows.Media.Core.MediaSource, Windows.Media.Core', 'Windows.Media.Playback.MediaPlaybackItem, Windows.Media.Playback', 'Windows.Storage.StorageFile, Windows.Storage', 'Windows.Storage.Streams.RandomAccessStreamReference, Windows.Storage.Streams') { [void][Type]::GetType("$n, ContentType=WindowsRuntime") }
  $f = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($wav)) ([Windows.Storage.StorageFile]); $a = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync("$box\c.png")) ([Windows.Storage.StorageFile])
  $m = New-Object Windows.Media.Playback.MediaPlaybackItem ([Windows.Media.Core.MediaSource]::CreateFromStorageFile($f)); $d = $m.GetDisplayProperties(); $d.Type = 'Music'; $d.MusicProperties.Title = 'Evening Light'; $d.MusicProperties.Artist = 'Test Band'
  $d.Thumbnail = [Windows.Storage.Streams.RandomAccessStreamReference]::CreateFromFile($a); $m.ApplyDisplayProperties($d); $script:player = New-Object Windows.Media.Playback.MediaPlayer; $script:player.Source = $m; $script:player.Play()
}
$player = $null
try {
  $back.Show(); $back.Activate(); Pump 200
  Start-Bar
  $apps = [F]::Island('Apps', $b.Left, $b.Right); $pill = [F]::Island('Now', $b.Left, $b.Right); $clock = [F]::Island('Clock', $b.Left, $b.Right)
  $panel = [F]::FindWindow('BarPanel', 'Quick controls'); $board = [F]::FindWindow('BarBoard', 'Board')
  $k = [F]::GetDpiForWindow($clock) / 96; $h = [int](760 * $k); if ($Film) { [Cam]::Start($b.Left, $b.Bottom - $h, $b.Width, $h, $Out) }
  $wide = { param($w) $r = [F]::Rect($w); ($r.R - $r.L) / $k }
  Part 'windows opening' { foreach ($s in $small) { $s.Show(); Pump 500 } }
  Part 'mouse along the icons' { $n = & $wide $apps; Go $apps 24 20 200; Go $apps ($n - 24) 20 900; Go $apps 60 20 700 }
  Part 'drag an icon' { $n = & $wide $apps; Go $apps ($n - 24) 20 300; [F]::Mouse(2); Pump 120; Go $apps ($n - 110) 16 500; Pump 100; [F]::Mouse(4); Pump 500 }
  Part 'windows closing' { foreach ($s in $small) { $s.Close(); Pump 350 } }
  Part 'message in the pill' { Go $clock -300 20 200; Pump 200; '{"hook_event_name":"Stop","cwd":"C:\\code\\my-app"}' | & $Exe agent 'Claude Code' | Out-Null; Pump 1500; Go $pill 90 20 300; Tap-It; Pump 600 }
  Part 'quick controls' { Go $clock 30 20 400; Tap-It; Pump 700; Go $panel 80 40 300; Pump 200; Go $panel 180 96 300; Pump 300; Go $panel 250 40 250; Pump 250; [F]::Tap($ESC); Pump 400 }
  Part 'board' { $n = & $wide $clock; Go $clock ($n - 28) 20 300; Tap-It; Pump 900; Go $board 270 28 300; Tap-It; Pump 450; Tap-It; Pump 450; Go $board 160 140 300; Tap-It; Pump 300; Go $board 220 206 300; Tap-It; Pump 500 }
  Part 'to-do' { $r = [F]::Rect($board); Go $board 360 (($r.B - $r.T) / $k - 12 - 84) 300; Go $board 345 (12 + 4 * 92 + 48) 250; Tap-It; Pump 700; [F]::Tap($ESC); Pump 400 }
  Part 'search' { $script:se = [F]::FindWindow('BarSearch', 'Search'); [F]::Tap($WIN); Pump 350; foreach ($c in 'set'.ToCharArray()) { Chars $c.ToString(); Pump 130 }; Pump 300; foreach ($i in 1..4) { [F]::Tap($DOWN); Pump 150 }; Pump 300; [F]::Tap($ESC); Pump 400 }
  Part 'timer in the pill' { Ask 'timer 6 sec' -Go; Pump 7600; Go $pill 60 20 300; Tap-It; Pump 700 }
  "to-do ticked by a click: $((Get-Content "$box\settings.json" -Raw | ConvertFrom-Json).todos[0].done)"
  Part 'song' { Go $pill 60 -200 250; Start-Song; Pump 1800; Go $pill 120 20 300; Pump 1300; Go $pill 251 147 300; Tap-It; Pump 900; Tap-It; Pump 900; Go $pill 60 -200 250; Pump 900; $script:player.Dispose(); Pump 700 }
  Part 'at rest' { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($b.Left + 600), ($b.Top + 300); Pump 1500 }
  $bar.Refresh(); $c = $bar.TotalProcessorTime.TotalMilliseconds; Pump 5000; $bar.Refresh(); "idle: $([int]($bar.TotalProcessorTime.TotalMilliseconds - $c)) ms in 5 s, private memory $([math]::Round($bar.PrivateMemorySize64 / 1MB, 1)) MB"
  if ($Film) { [Cam]::Stop(); "film: $(@(Get-ChildItem "$Out\*.jpg").Count) frames in $Out" }
} finally {
  if ($player) { try { $player.Dispose() } catch {} }
  if ($Film) { try { [Cam]::Stop() } catch {} }
  foreach ($f in @($back) + $small) { try { $f.Close() } catch {} }
  Stop-Bar; [System.Windows.Forms.Cursor]::Position = $mouse; Remove-Item -Recurse -Force $box -ErrorAction SilentlyContinue
}
