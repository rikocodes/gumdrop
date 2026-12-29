# Shared by the scripts that test a bar next to the one in use. They only send messages to that second bar, so the mouse and the keyboard stay free.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public class N {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  public static string Class(IntPtr h) { var s = new StringBuilder(64); GetClassNameW(h, s, 64); return s.ToString(); }
  public static string Title(IntPtr h) { var s = new StringBuilder(200); GetWindowTextW(h, s, 200); return s.ToString(); }
  /// Windows of a program with this class, and this title unless it is empty.
  public static IntPtr[] Of(uint pid, string cls, string title) { var v = new List<IntPtr>(); EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if ((pid == 0 || p == pid) && Class(h) == cls && (title == "" || Title(h) == title)) v.Add(h); return true; }, IntPtr.Zero); return v.ToArray(); }
  /// Every window of a program that shows, and where it is.
  public static string Look(int pid) { var s = new StringBuilder(); EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); RECT r; if (p == pid && IsWindowVisible(h) && GetWindowRect(h, out r)) s.Append(h).Append(' ').Append(r.L).Append(' ').Append(r.T).Append(' ').Append(r.R).Append(' ').Append(r.B).Append(';'); return true; }, IntPtr.Zero); return s.ToString(); }
  /// Without the shadow around it.
  public static RECT Rect(IntPtr h) { RECT r; GetWindowRect(h, out r); string n = Class(h); int e = (int)Math.Round((n == "BarIsland" ? 6 : n == "BarPanel" || n == "BarBoard" || n == "BarSearch" || n == "BarList" || n == "BarSettings" || n == "BarWallpapers" ? 22 : 0) * GetDpiForWindow(h) / 96.0); r.L += e; r.T += e; r.R -= e; r.B -= e; return r; }
  public static int Edge(IntPtr h) { RECT r; GetWindowRect(h, out r); return Rect(h).L - r.L; }
  public static void Send(IntPtr h, uint m, int w, int x, int y) { PostMessageW(h, m, (IntPtr)w, (IntPtr)((y << 16) | (x & 0xFFFF))); }
}
'@
[void][N]::SetProcessDpiAwarenessContext([IntPtr]-4)
function Pump($ms) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 5 } }
function Shot($name, $h, $room = 0) { $r = [N]::Rect($h); Area $name ($r.L - $room) ($r.T - $room) ($r.R - $r.L + 2 * $room) ($r.B - $r.T + 2 * $room) }
function Area($name, $x, $y, $w, $h) { $i = New-Object System.Drawing.Bitmap ([int]$w), ([int]$h); [System.Drawing.Graphics]::FromImage($i).CopyFromScreen([int]$x, [int]$y, 0, 0, $i.Size); $i.Save("$Out\$name.png"); $i.Dispose() }
# A place inside a window, in units, as the message wants it.
function At($h, $x, $y) { $k = [N]::GetDpiForWindow($h) / 96; $e = [N]::Edge($h); @([int]($x * $k + $e), [int]($y * $k + $e)) }
function Move-To($h, $x, $y) { $p = At $h $x $y; [N]::Send($h, 0x200, 0, $p[0], $p[1]); Pump 60 }
function Leave($h) { [N]::Send($h, 0x2A3, 0, 0, 0); Pump 60 }
function Click($h, $x, $y, $keys = 0) { Move-To $h $x $y; $p = At $h $x $y; [N]::Send($h, 0x201, 1 + $keys, $p[0], $p[1]); Pump 60; [N]::Send($h, 0x202, $keys, $p[0], $p[1]); Pump 250 }
function Middle($h, $x, $y) { $p = At $h $x $y; [N]::Send($h, 0x207, 16, $p[0], $p[1]); Pump 40; [N]::Send($h, 0x208, 0, $p[0], $p[1]); Pump 250 }
function Right($h, $x, $y) { $p = At $h $x $y; [N]::Send($h, 0x205, 0, $p[0], $p[1]); Pump 700 }
function Tap($h, $key) { [void][N]::PostMessageW($h, 0x100, [IntPtr]$key, [IntPtr]1); Pump 90 }
function Menus { @([N]::Of($bar.Id, '#32768', '') | Where-Object { [N]::IsWindowVisible($_) }) }
function Island($title, $screen) { [N]::Of($bar.Id, 'BarIsland', $title) | Where-Object { $r = [N]::Rect($_); $x = ($r.L + $r.R) / 2; $x -ge $screen.Left -and $x -le $screen.Right } | Select-Object -First 1 }
function Start-Bar { $script:bar = Start-Process $Exe -ArgumentList '--beside' -PassThru; Pump 2200 }
function Stop-Bar { if (-not $bar.HasExited) { Stop-Process -Id $bar.Id -Force; Pump 300 } }
function Saved { Get-Content "$box\settings.json" -Raw -Encoding UTF8 | ConvertFrom-Json }
# The scripts look for English words, whatever language Windows has.
function Settings($s) { if ($s -is [hashtable] -and -not $s.language) { $s.language = 'en' }; [IO.File]::WriteAllText("$box\settings.json", ($s | ConvertTo-Json -Depth 9)) }
# The test's own app is pinned, so its icons are always the first ones and a click never lands on an app that is in use.
$Own = @(@{ app = "|$env:windir\System32\charmap.exe"; name = 'Character Map' })
$First = 4 + 44 + 22
# The end of an island: where the count of apps that do not fit is.
function End-Of($h) { $r = [N]::Rect($h); ($r.R - $r.L) * 96 / [N]::GetDpiForWindow($h) - 4 - 22 }
$box = Join-Path ([IO.Path]::GetTempPath()) "bar-beside-$PID"; New-Item -ItemType Directory -Force $box, $Out | Out-Null; $env:GUMDROP_HOME = $box; Settings @{}
$screens = [System.Windows.Forms.Screen]::AllScreens | Sort-Object { -not $_.Primary } | ForEach-Object Bounds; $b = @($screens)[0]
