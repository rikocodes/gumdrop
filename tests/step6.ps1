# Checks pinned apps, numbers in the bar, the day view, typed events and kept files. Settings go to a temporary folder, never the real one. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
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
function Start-Bar { $script:bar = Start-Process $Exe -PassThru; Pump 2500; $script:se = [F]::FindWindow('BarSearch', 'Search') }
function Stop-Bar { Stop-Process -Id $script:bar.Id -Force; Pump 1200 }
function Saved { Get-Content "$box\settings.json" -Raw -Encoding UTF8 | ConvertFrom-Json }
if ([F]::FindWindow('BarControl', $null) -ne [IntPtr]::Zero) { 'another bar is running, not touching it'; exit 1 }
$box = Join-Path ([IO.Path]::GetTempPath()) "bar-test-$PID"; New-Item -ItemType Directory -Force $box, $Out | Out-Null; $env:GUMDROP_HOME = $box
foreach ($n in 'Report.txt', 'Notes.txt', 'Dropped.txt') { Set-Content "$box\$n" 'test' }
$now = Get-Date
@{ apps = @(@{ app = "|$env:WINDIR\System32\charmap.exe"; name = 'charmap' }); bar = @('processor', 'memory'); stash = @("$box\Report.txt", "$box\Notes.txt")
  todos = @(@{ text = 'Buy milk'; done = $false }, @{ text = 'Old one'; done = $true }, @{ text = 'Send the invoice'; done = $false })
  events = @(@{ title = 'Dentist'; at = $now.AddDays(1).ToString('yyyy-MM-dd') + ' 10:15' }) } | ConvertTo-Json -Depth 5 | ForEach-Object { [IO.File]::WriteAllText("$box\settings.json", $_) }
$mouse = [System.Windows.Forms.Cursor]::Position
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $char = $null; $was = @(Get-Process charmap -ErrorAction SilentlyContinue | ForEach-Object Id)
$form = New-Object System.Windows.Forms.Form -Property @{ StartPosition = 'Manual'; Left = $b.Left + 200; Top = $b.Top + 150; Width = 640; Height = 400; Text = 'Bar test window'; AllowDrop = $true }
$script:got = ''; $script:effect = ''
$form.Add_MouseDown({ $d = New-Object System.Windows.Forms.DataObject; $c = New-Object System.Collections.Specialized.StringCollection; [void]$c.Add("$box\Dropped.txt"); $d.SetFileDropList($c); $script:effect = $form.DoDragDrop($d, 'Copy, Move, Link') })
$form.Add_DragEnter({ $_.Effect = 'Copy' }); $form.Add_DragDrop({ $script:got = $_.Data.GetData('FileDrop') -join ',' })
$form.Show(); Pump 200
function Mid($h, $x, $y) { $r = [F]::Rect($h); $k = [F]::GetDpiForWindow($h) / 96; [int]($r.L + $x * $k); [int]($r.T + $y * $k) }
function Away { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($b.Left + 1200), ($b.Top + 700); Pump 500 }
function Chars-Running { Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin $was } | Select-Object -First 1 }
try {
  Away; Start-Bar; Pump 2500
  $apps = [F]::Island('Apps', $b.Left, $b.Right); $pill = [F]::Island('Now', $b.Left, $b.Right); $clock = [F]::Island('Clock', $b.Left, $b.Right)
  Shot 'gaps-apps' $apps; Shot 'gaps-clock' $clock; Shot 'gaps-pill' $pill

  Point-At $apps 70 20; Click; Pump 1500; $char = Chars-Running; "pinned app started: $([bool]$char)"; Away; Shot 'gaps-apps-running' $apps
  if ($char) { [void]$char.CloseMainWindow(); Pump 900; "closed again: $([bool]$char.WaitForExit(2000))" }; Shot 'gaps-apps-closed' $apps
  Point-At $apps 70 20; [F]::Mouse(8); Pump 30; [F]::Mouse(16); Pump 400; [F]::Tap($DOWN); Pump 60; [F]::Tap($ENTER); Pump 500; "unpinned from the menu: $(@((Saved).apps).Count -eq 0)"; Shot 'gaps-unpinned' $pill; Away; Pump 1500

  Ask 'Gym Fri 7am'; Shot 'gaps-event' $se; [F]::Tap($ENTER); Pump 500; Shot 'gaps-event-added' $pill
  $e = (Saved).events | Where-Object title -eq 'Gym'; "event saved: $($e.at)"; Pump 2000
  if ($now.Hour -lt 23) { $soon = (Get-Date).AddMinutes(20).ToString('HH:mm'); Ask "Call $soon" -Go; Pump 300; Shot 'gaps-meeting' $pill; $r = [F]::Rect($pill); Point-At $pill 60 20; Click; Away }

  $m = $bar.TotalProcessorTime
  Point-At $pill 60 20; Pump 1200; Shot 'gaps-day' $pill; $r = [F]::Rect($pill); $k = [F]::GetDpiForWindow($pill) / 96; "pill open: $([int](($r.B - $r.T) / $k)) high"
  # Counted from the bottom, because a playing song sits on top: the files take 78, then two to-dos of 28.
  $h = ($r.B - $r.T) / $k; Point-At $pill 251 147; Pump 500; Shot 'gaps-music-hover' $pill; Point-At $pill 100 ($h - 78 - 42); Click; Pump 500; Shot 'gaps-day-ticked' $pill; "to-do ticked: $((Saved).todos[0].done)"
  # Files are above the last line. Drag the first one to the test window.
  Point-At $pill 36 ($h - 50); Pump 400; Shot 'gaps-day-file' $pill
  $p = Mid $pill 36 ($h - 50); [F]::Drag($p[0], $p[1], ($form.Left + 300), ($form.Top + 200)); Pump 1800; "dragged out: $([IO.Path]::GetFileName($got)), file still there: $(Test-Path "$box\Report.txt")"; Away
  $p = Mid $pill 60 20; [F]::Drag(($form.Left + 300), ($form.Top + 200), $p[0], $p[1]); $t = [Diagnostics.Stopwatch]::StartNew(); Pump 1500; Shot 'gaps-kept' $pill
  "dropped on the pill: $([IO.Path]::GetFileName((Saved).stash[0])), told the other program '$effect', file still there: $(Test-Path "$box\Dropped.txt")"; Away; Pump 1500

  $r = [F]::Rect($clock); $k = [F]::GetDpiForWindow($clock) / 96; Point-At $clock (($r.R - $r.L) / $k - 28) 20; Click; Pump 2500
  $board = [F]::FindWindow('BarBoard', 'Board'); Point-At $board 400 (12 + 2 * 92 + 40); Pump 200; Shot 'gaps-board' $board; Click; Pump 400; "disk card kept in the bar: $('disk' -in (Saved).bar)"; [F]::Tap($ESC); Pump 400; Away; Pump 1500; Shot 'gaps-clock-3' $clock
  Ask 'bar memory' -Go; "memory taken out by typing: $('memory' -notin (Saved).bar)"
  Away; Pump 5000; $bar.Refresh(); $c = $bar.TotalProcessorTime.TotalMilliseconds; Pump 15000; $bar.Refresh()
  $c2 = [int]($bar.TotalProcessorTime.TotalMilliseconds - $c); "at rest with two numbers in the bar: $c2 ms in 15 s, private memory $([math]::Round($bar.PrivateMemorySize64 / 1MB, 1)) MB"
  Ask 'bar processor' -Go; Ask 'bar disk' -Go; Away; Pump 3000; $bar.Refresh(); $c = $bar.TotalProcessorTime.TotalMilliseconds; Pump 15000; $bar.Refresh(); "the same without numbers (a playing song counts in both): $([int]($bar.TotalProcessorTime.TotalMilliseconds - $c)) ms"
  # Size: right-click the clock, Size, Large.
  function Pick($downs) { $clock = [F]::Island('Clock', $b.Left, $b.Right); $r = [F]::Rect($clock); Point-At $clock 30 20; [F]::Mouse(8); Pump 30; [F]::Mouse(16); Pump 400; [F]::Tap($DOWN); Pump 60; [F]::Tap($DOWN); Pump 60; [F]::Tap(39); Pump 300; for ($i = 0; $i -lt $downs; $i++) { [F]::Tap($DOWN); Pump 60 }; Shot-Screen "gaps-size-menu"; [F]::Tap($ENTER); Pump 1500; Away }
  function Shot-Screen($name) { $i = New-Object System.Drawing.Bitmap 420, 260; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Right - 420, $b.Bottom - 260, 0, 0, $i.Size); $i.Save("$Out\$name.png") }
  function Tell { $r = [F]::Rect([F]::Island('Apps', $b.Left, $b.Right)); "size $((Saved).size): island $($r.B - $r.T) px high, reserved $($b.Bottom - [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea.Bottom) px" }
  Tell; Pick 2; Tell; Shot 'gaps-apps-large' ([F]::Island('Apps', $b.Left, $b.Right)); Shot 'gaps-clock-large' ([F]::Island('Clock', $b.Left, $b.Right)); Pick 1; Tell
} finally {
  [F]::Mouse(4); [System.Windows.Forms.Cursor]::Position = $mouse; $form.Close(); if ($char -and -not $char.HasExited) { Stop-Process -Id $char.Id }
  if ($bar.HasExited) { "BAR STOPPED, code $($bar.ExitCode)" } else { Stop-Process -Id $bar.Id -Force }
  Remove-Item -Recurse -Force $box; Start-Sleep 1
}
