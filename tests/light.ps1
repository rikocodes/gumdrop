# Films the light around the pill and the drifting colours in the open one, and prints what both cost. About 100 seconds, because the shortest timer is a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap", [switch]$Song, [switch]$Bars, [string]$Style) # -Bars measures only the closed pill, -Style gives it a pattern: dots, threads or stripes
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public class F {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string a, string b);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr p, IntPtr after, string a, string b);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint f, UIntPtr e);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n);
  // Without the shadow around it.
  public static RECT Rect(IntPtr h) {
    RECT r; GetWindowRect(h, out r); var c = new System.Text.StringBuilder(64); GetClassNameW(h, c, 64); var n = c.ToString();
    int e = (int)Math.Round((n == "BarIsland" ? 6 : n == "BarPanel" || n == "BarBoard" || n == "BarSearch" ? 22 : 0) * GetDpiForWindow(h) / 96.0);
    r.L += e; r.T += e; r.R -= e; r.B -= e; return r;
  }
  public static IntPtr Island(string title, int left, int right) { IntPtr h = IntPtr.Zero; while ((h = FindWindowEx(IntPtr.Zero, h, "BarIsland", title)) != IntPtr.Zero) { RECT r = Rect(h); if (r.L >= left && r.R <= right) return h; } return h; }
  public static void Tap(byte k) { keybd_event(k, 0, 0, UIntPtr.Zero); keybd_event(k, 0, 2, UIntPtr.Zero); }
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  // Drags from one place to another beside the script, because Windows holds the script while something is dragged.
  public static void Drag(int x, int y, int x2, int y2) {
    new System.Threading.Thread(() => {
      SetCursorPos(x, y); Mouse(1); System.Threading.Thread.Sleep(60); Mouse(2); System.Threading.Thread.Sleep(120);
      for (int i = 1; i <= 30; i++) { SetCursorPos(x + (x2 - x) * i / 30, y + (y2 - y) * i / 30); Mouse(1); System.Threading.Thread.Sleep(15); }
      System.Threading.Thread.Sleep(500); Mouse(4);
    }).Start();
  }
  public static void Mouse(uint f) { mouse_event(f, 0, 0, 0, UIntPtr.Zero); }
}
'@
[void][F]::SetProcessDpiAwarenessContext([IntPtr]-4)
$WIN = 0x5B; $ESC = 27; $ENTER = 13; $DOWN = 40
function Pump($ms) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 5 } }
function Shot($name, $h) { $r = [F]::Rect($h); $i = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T); [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($r.L, $r.T, 0, 0, $i.Size); $i.Save("$Out\$name.png") }
function Point-At($h, $x, $y) { $r = [F]::Rect($h); $k = [F]::GetDpiForWindow($h) / 96; [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ([int]($r.L + $x * $k)), ([int]($r.T + $y * $k)); [F]::Mouse(1); Pump 80 }
function Click { [F]::Mouse(2); Pump 30; [F]::Mouse(4); Pump 300 }
function Chars($t) { foreach ($c in $t.ToCharArray()) { [void][F]::SendMessage($script:se, 0x102, [IntPtr][int]$c, [IntPtr]0) } }
function Ask($t, [switch]$Go) { [F]::Tap($WIN); Pump 300; Chars $t; Pump 250; if ($Go) { [F]::Tap($ENTER); Pump 350 } }
function Start-Bar { $script:bar = Start-Process $Exe -PassThru -RedirectStandardError "$PSScriptRoot\..\target\open.txt"; Pump 2500; $script:se = [F]::FindWindow('BarSearch', 'Search') }
function Stop-Bar { Stop-Process -Id $script:bar.Id -Force; Pump 1200 }
function Saved { Get-Content "$box\settings.json" -Raw -Encoding UTF8 | ConvertFrom-Json }
if ([F]::FindWindow('BarControl', $null) -ne [IntPtr]::Zero) { 'another bar is running, not touching it'; exit 1 }
$box = Join-Path ([IO.Path]::GetTempPath()) "bar-test-$PID"; New-Item -ItemType Directory -Force $box, $Out | Out-Null; $env:GUMDROP_HOME = $box
if ($Style) { [IO.File]::WriteAllText("$box\settings.json", "{`"pill`": {`"pattern`": `"$Style`"}}") }
# A barely audible song with a made-up name, because silent bars never move. It is there, so the pill has something to show.
[void][Reflection.Assembly]::LoadWithPartialName('System.Runtime.WindowsRuntime')
function Await($op, $type) { $m = [WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1; $t = $m.MakeGenericMethod($type).Invoke($null, @($op)); [void]$t.Wait(5000); $t.Result }
function Start-Song {
  $wav = "$box\s.wav"; $size = 8000 * 200; $w = New-Object IO.BinaryWriter ([IO.File]::Create($wav))
  $w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36 + $size)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1); $w.Write([int]8000); $w.Write([int]8000); $w.Write([int16]1); $w.Write([int16]8); $w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write([int]$size)
  $beat = [byte[]](0..7999 | ForEach-Object { 128 + [math]::Round((1 + 3 * [math]::Abs([math]::Sin($_ / 640))) * [math]::Sin($_ * 0.16)) }); foreach ($n in 1..200) { $w.Write($beat) }; $w.Close()
  $i = New-Object System.Drawing.Bitmap 400, 400; $g = [System.Drawing.Graphics]::FromImage($i); $g.SmoothingMode = 'AntiAlias'
  $g.FillRectangle((New-Object System.Drawing.Drawing2D.LinearGradientBrush (New-Object System.Drawing.Point 0, 0), (New-Object System.Drawing.Point 0, 400), ([System.Drawing.Color]::FromArgb(245, 130, 72)), ([System.Drawing.Color]::FromArgb(120, 30, 60))), 0, 0, 400, 400)
  $g.FillEllipse((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 226, 170))), 120, 90, 160, 160); $g.FillRectangle((New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(70, 18, 46))), 0, 270, 400, 130); $g.Dispose(); $i.Save("$box\c.png")
  foreach ($n in 'Windows.Media.Playback.MediaPlayer, Windows.Media.Playback', 'Windows.Media.Core.MediaSource, Windows.Media.Core', 'Windows.Media.Playback.MediaPlaybackItem, Windows.Media.Playback', 'Windows.Storage.StorageFile, Windows.Storage', 'Windows.Storage.Streams.RandomAccessStreamReference, Windows.Storage.Streams') { [void][Type]::GetType("$n, ContentType=WindowsRuntime") }
  $f = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($wav)) ([Windows.Storage.StorageFile]); $a = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync("$box\c.png")) ([Windows.Storage.StorageFile])
  $m = New-Object Windows.Media.Playback.MediaPlaybackItem ([Windows.Media.Core.MediaSource]::CreateFromStorageFile($f)); $d = $m.GetDisplayProperties(); $d.Type = 'Music'; $d.MusicProperties.Title = 'Evening Light'; $d.MusicProperties.Artist = 'Test Band'
  $d.Thumbnail = [Windows.Storage.Streams.RandomAccessStreamReference]::CreateFromFile($a); $m.ApplyDisplayProperties($d); $script:player = New-Object Windows.Media.Playback.MediaPlayer; $script:player.Source = $m; $script:player.Play()
}
$player = $null; $mouse = [System.Windows.Forms.Cursor]::Position; $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
function Away { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($b.Left + 1200), ($b.Top + 700); Pump 500 }
# Counted in processor cycles: Windows' own process times miss short work that a timer starts, and then say 0.
Add-Type 'using System;using System.Runtime.InteropServices;public class Cy{[DllImport("kernel32.dll")]static extern bool QueryProcessCycleTime(IntPtr p,out ulong c);public static ulong Of(IntPtr p){ulong c;QueryProcessCycleTime(p,out c);return c;}}'
$mhz = (Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0').'~MHz'
function Spent([scriptblock]$do) { $c = [Cy]::Of($bar.Handle); & $do; [int](([Cy]::Of($bar.Handle) - $c) / $mhz / 1000) }
# A strip around the middle of the pill, wide enough for the glow outside it.
function Strip($r) { $i = New-Object System.Drawing.Bitmap 520, 64; $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen([int](($r.L + $r.R) / 2 - 260), $r.T - 10, 0, 0, $i.Size); $g.Dispose(); $i }
function Film($name, [string]$json, $ms = 1900) {
  $r = [F]::Rect($pill); if ($json) { $json | & $Exe agent 'Claude Code' | Out-Null }; $t = [Diagnostics.Stopwatch]::StartNew(); $v = @()
  while ($t.ElapsedMilliseconds -lt $ms) { $v += Strip $r; Pump 90 }
  $n = [math]::Min($v.Count, 34); $s = New-Object System.Drawing.Bitmap 520, (64 * $n); $g = [System.Drawing.Graphics]::FromImage($s); for ($i = 0; $i -lt $n; $i++) { $g.DrawImageUnscaled($v[$i], 0, 64 * $i) }; $g.Dispose(); $s.Save("$Out\$name.png")
}
# How different two pictures are, on a few thousand spots.
function Apart($a, $c) { $p = [System.Drawing.Bitmap]::FromFile("$Out\$a.png"); $q = [System.Drawing.Bitmap]::FromFile("$Out\$c.png"); $n = 0; $d = 0; for ($x = 4; $x -lt [math]::Min($p.Width, $q.Width); $x += 9) { for ($y = 4; $y -lt [math]::Min($p.Height, $q.Height); $y += 9) { $u = $p.GetPixel($x, $y); $w = $q.GetPixel($x, $y); $n++; if ([math]::Abs($u.R - $w.R) + [math]::Abs($u.G - $w.G) + [math]::Abs($u.B - $w.B) -gt 6) { $d++ } } }; $p.Dispose(); $q.Dispose(); [int](100 * $d / $n) }
try {
  Away; Start-Bar; Pump 3000; $pill = [F]::Island('Now', $b.Left, $b.Right)
  "at rest: $(Spent { Pump 5000 }) ms in 5 s"
  if (-not $Song -and -not $Bars) {
  "light, done: $(Spent { Film 'light-done' '{"hook_event_name":"Stop","cwd":"C:\\code\\my-app"}' }) ms, message included"
  Pump 6500
  "light, needs you: $(Spent { Film 'light-asks' '{"hook_event_name":"Notification","cwd":"C:\\code\\my-app","message":"Permission to run"}' }) ms, message included"
  Pump 6500 }
  $k = 'Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager'; [void][Type]::GetType("$k, Windows.Media.Control, ContentType=WindowsRuntime"); $sessions = Await (([Type]"$k, Windows.Media.Control, ContentType=WindowsRuntime")::RequestAsync()) ([Type]"$k, Windows.Media.Control, ContentType=WindowsRuntime")
  Start-Song; Pump 2500
  "closed with a song: $(Spent { Pump 5000 }) ms in 5 s"
  Shot 'closed-song' $pill
  if ($Bars) { return }
  Point-At $pill 60 20; Pump 1500; Shot 'colours-0' $pill
  "open with a song: $(Spent { Pump 5000 }) ms in 5 s"; Shot 'colours-1' $pill; Pump 3000; Shot 'colours-2' $pill
  "the colours moved on $(Apart 'colours-0' 'colours-1')% of the panel"
  Away; Pump 700; Ask 'timer 1 min' -Go; $end = [Diagnostics.Stopwatch]::StartNew(); $script:player.Pause(); Pump 1500; Point-At $pill 60 20; Pump 2500
  # Another player that is playing takes the pill over, and then nothing can be said about a pause.
  $others = @($sessions.GetSessions() | Where-Object { "$($_.GetPlaybackInfo().PlaybackStatus)" -eq 'Playing' }).Count
  Shot 'colours-3' $pill; "open and paused, with a timer: $(Spent { Pump 5000 }) ms in 5 s"; Shot 'colours-4' $pill
  if ($others) { 'pause: not checked, other music is playing' } else { "paused: $(Apart 'colours-3' 'colours-4')% of the panel changed (timer and clock only)" }
  Away; Pump 700; "memory: $((Get-Process -Id $bar.Id).PrivateMemorySize64 / 1MB -as [int]) MB"
  Pump ([math]::Max(0, 59300 - $end.ElapsedMilliseconds)); Film 'light-timer' '' 3000
} finally { [System.Windows.Forms.Cursor]::Position = $mouse; if ($script:player) { $script:player.Dispose() }; Stop-Process -Id $bar.Id -Force; Pump 500; Remove-Item -Recurse -Force $box }
Get-Content "$PSScriptRoot\..\target\open.txt"
