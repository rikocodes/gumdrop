# Drives the real bar with its own silent test song and its own full-screen window. Moves the mouse for a few seconds.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, System.Runtime.WindowsRuntime
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public class D {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  public static List<IntPtr> Islands(string name) { var v = new List<IntPtr>(); EnumWindows((h, l) => { var c = new StringBuilder(64); GetClassName(h, c, 64); var t = new StringBuilder(64); GetWindowTextW(h, t, 64); if (c.ToString() == "BarIsland" && t.ToString() == name) v.Add(h); return true; }, IntPtr.Zero); return v; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  // Without the shadow around it.
  public static RECT Rect(IntPtr h) {
    RECT r; GetWindowRect(h, out r); var c = new System.Text.StringBuilder(64); GetClassNameW(h, c, 64); var n = c.ToString();
    int e = (int)Math.Round((n == "BarIsland" ? 6 : n == "BarPanel" || n == "BarBoard" || n == "BarSearch" ? 22 : 0) * GetDpiForWindow(h) / 96.0);
    r.L += e; r.T += e; r.R -= e; r.B -= e; return r;
  }
}
'@
[void][D]::SetProcessDpiAwarenessContext([IntPtr]-4)
function Shot($name, $r, $pad = 8) {
  $img = New-Object System.Drawing.Bitmap ($r.R - $r.L + 2 * $pad), ($r.B - $r.T + 2 * $pad)
  [System.Drawing.Graphics]::FromImage($img).CopyFromScreen($r.L - $pad, $r.T - $pad, 0, 0, $img.Size); $img.Save("$Out\$name.png")
}
function Wait-Ms($ms) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 10 } }
function Move-To($r, $x, $y) { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($r.L + $x), ($r.T + $y); [D]::mouse_event(1, 1, 0, 0, [UIntPtr]::Zero) }
function Await($op, $type) {
  $m = [WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1
  $t = $m.MakeGenericMethod($type).Invoke($null, @($op)); [void]$t.Wait(5000); $t.Result
}
New-Item -ItemType Directory -Force $Out | Out-Null
$mouse = [System.Windows.Forms.Cursor]::Position
$bar = Start-Process $Exe -PassThru
try {
  Wait-Ms 1500
  $pills = [D]::Islands('Now'); $primary = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $pill = $pills | Where-Object { $r = [D]::Rect($_); $r.L -ge $primary.Left -and $r.R -le $primary.Right } | Select-Object -First 1
  $other = $pills | Where-Object { $_ -ne $pill } | Select-Object -First 1

  # A silent song whose name and length match a real one, so lyrics can be found.
  $song = (Invoke-RestMethod 'https://lrclib.net/api/search?track_name=Yesterday&artist_name=The+Beatles') | Where-Object { $_.syncedLyrics } | Select-Object -First 1
  $secs = [int]$song.duration; $wav = "$Out\silence.wav"; $size = 8000 * $secs
  $w = New-Object IO.BinaryWriter ([IO.File]::Create($wav))
  $w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36 + $size)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1); $w.Write([int]8000); $w.Write([int]8000); $w.Write([int16]1); $w.Write([int16]8); $w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write([int]$size)
  $b = New-Object byte[] $size; for ($i = 0; $i -lt $size; $i++) { $b[$i] = 128 }; $w.Write($b); $w.Close()
  [void][Windows.Media.Playback.MediaPlayer, Windows.Media.Playback, ContentType = WindowsRuntime]
  [void][Windows.Media.Core.MediaSource, Windows.Media.Core, ContentType = WindowsRuntime]
  [void][Windows.Media.Playback.MediaPlaybackItem, Windows.Media.Playback, ContentType = WindowsRuntime]
  [void][Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime]
  [void][Windows.Storage.Streams.RandomAccessStreamReference, Windows.Storage.Streams, ContentType = WindowsRuntime]
  $file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync((Resolve-Path $wav).Path)) ([Windows.Storage.StorageFile])
  $art = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync((Resolve-Path "$PSScriptRoot\..\spikes\identity\logo.png").Path)) ([Windows.Storage.StorageFile])
  $item = New-Object Windows.Media.Playback.MediaPlaybackItem ([Windows.Media.Core.MediaSource]::CreateFromStorageFile($file))
  $d = $item.GetDisplayProperties(); $d.Type = 'Music'; $d.MusicProperties.Title = $song.trackName; $d.MusicProperties.Artist = $song.artistName
  $d.Thumbnail = [Windows.Storage.Streams.RandomAccessStreamReference]::CreateFromFile($art); $item.ApplyDisplayProperties($d)
  $player = New-Object Windows.Media.Playback.MediaPlayer; $player.Source = $item; $player.Play()
  Wait-Ms 1200; Shot 'song' ([D]::Rect($pill))
  $player.PlaybackSession.Position = [TimeSpan]::FromSeconds(30); Wait-Ms 6500; Shot 'lyric' ([D]::Rect($pill))

  $c = $bar.TotalProcessorTime.TotalMilliseconds; Wait-Ms 10000; $bar.Refresh()
  "cpu over 10 s with lyrics showing: $([int]($bar.TotalProcessorTime.TotalMilliseconds - $c)) ms, private memory: $([math]::Round($bar.PrivateMemorySize64 / 1MB, 1)) MB"

  $r = [D]::Rect($pill); $c = $bar.TotalProcessorTime.TotalMilliseconds
  Move-To $r 100 20; Wait-Ms 900; $r = [D]::Rect($pill); Shot 'open' $r; $bar.Refresh()
  "open pill: $($r.R - $r.L) x $($r.B - $r.T), cpu to open: $([int]($bar.TotalProcessorTime.TotalMilliseconds - $c)) ms"
  Move-To $r 251 147; Wait-Ms 200; [D]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [D]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Wait-Ms 900
  "pause button: player is $($player.PlaybackSession.PlaybackState)"
  [System.Windows.Forms.Cursor]::Position = $mouse; Wait-Ms 900; $r = [D]::Rect($pill)
  "pill closed again: $($r.B - $r.T) high"
  $player.Dispose(); Wait-Ms 500

  # Game mode: our own borderless window over the main monitor.
  $f = New-Object System.Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; Bounds = $primary; Text = 'Fake game'; BackColor = 'Black' }
  $f.Show(); $f.Activate(); Wait-Ms 1500
  "game open: main bar visible=$([D]::IsWindowVisible($pill)), other bar visible=$([D]::IsWindowVisible($other))"
  $bar.Refresh(); $c = $bar.TotalProcessorTime.TotalMilliseconds; Wait-Ms 5000; $bar.Refresh(); "cpu over 5 s in game: $([int]($bar.TotalProcessorTime.TotalMilliseconds - $c)) ms"
  $f.Close(); Wait-Ms 1200; "game closed: main bar visible=$([D]::IsWindowVisible($pill))"

  # Click our own window's icon to minimise it, then again to bring it back.
  $f = New-Object System.Windows.Forms.Form -Property @{ StartPosition = 'Manual'; Location = $primary.Location; Text = 'Click test window'; ShowInTaskbar = $true }
  $f.Show(); $f.Activate(); Wait-Ms 900
  $apps = [D]::Islands('Apps') | Where-Object { $r = [D]::Rect($_); $r.L -ge $primary.Left -and $r.R -le $primary.Right } | Select-Object -First 1
  $r = [D]::Rect($apps); Move-To $r ($r.R - $r.L - 22) 20; Wait-Ms 500; Shot 'title' ([D]::Rect($pill)); Shot 'apps' $r
  foreach ($want in 'minimised', 'restored') { [D]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [D]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Wait-Ms 900; "after click, expected ${want}: minimised=$([D]::IsIconic($f.Handle))" }
  $f.Close()
} finally {
  [System.Windows.Forms.Cursor]::Position = $mouse
  if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" } else { Stop-Process -Id $bar.Id -Force }
  if ($player) { $player.Dispose() }
  Start-Sleep 1
}
