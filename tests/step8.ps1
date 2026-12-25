# Checks the small islands beside the clock and the start panel. Settings go to a temporary folder. About a minute.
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
@{ bar = @('processor', 'memory', 'network', 'weather', 'date', 'world clock'); clocks = @('Europe/London'); city = 'Rome'
  apps = @('notepad', 'charmap', 'mspaint' | ForEach-Object { @{ app = "|$env:WINDIR\System32\$_.exe"; name = $_ } }) } | ConvertTo-Json -Depth 5 | ForEach-Object { [IO.File]::WriteAllText("$box\settings.json", $_) }
$mouse = [System.Windows.Forms.Cursor]::Position
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $char = $null; $was = @(Get-Process charmap -ErrorAction SilentlyContinue | ForEach-Object Id)
function Away { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($b.Left + 1200), ($b.Top + 700); Pump 500 }
$script:n = 0
function Cost($what, $ms) { $bar.Refresh(); $c = $bar.TotalProcessorTime.TotalMilliseconds; Pump $ms; $bar.Refresh(); "${what}: $([int]($bar.TotalProcessorTime.TotalMilliseconds - $c)) ms in $($ms / 1000) s, private memory $([math]::Round($bar.PrivateMemorySize64 / 1MB, 1)) MB" }
function Wide { $r = [F]::Rect($clock); ($r.R - $r.L) / ([F]::GetDpiForWindow($clock) / 96) }
try {
  Away; Start-Bar; $clock = [F]::Island('Clock', $b.Left, $b.Right); $pill = [F]::Island('Now', $b.Left, $b.Right)
  Pump 12000; Shot 'rich-rest' $clock; $w = Wide; "islands beside the clock: $([int]$w) wide"
  # Points at each one from the left. It grows while the mouse is on it, so the place is measured again each time.
  foreach ($x in 40, 130, 220) { Point-At $clock $x 20; Pump 700; Shot "rich-over-$x" $clock; "at ${x}: $([int](Wide)) wide"; Away }
  Point-At $clock 40 20; for ($i = 0; $i -lt 14; $i++) { Shot ("rich-grow-{0:00}" -f $i) $clock; Start-Sleep -Milliseconds 8 }; Away
  Ask 'bar weather' -Go; Ask 'bar date' -Go; Away; Shot 'rich-fewer' $clock; "taken out: $((Saved).bar -join ', '), $([int](Wide)) wide"
  Cost 'at rest, four small islands' 15000

  # The start panel. Restart and Shut down are pressed once at most here: the second press would really do it.
  [F]::Tap($WIN); Pump 900; Shot 'start' $se
  foreach ($k in $DOWN, 39, 39) { [F]::Tap($k); Pump 90 }; Pump 300; Shot 'start-chosen' $se
  $r = [F]::Rect($se); $k = [F]::GetDpiForWindow($se) / 96; $foot = ($r.B - $r.T) / $k - 26
  Point-At $se 482 $foot; Pump 400; Shot 'start-sleep' $se; Point-At $se 526 $foot; Pump 300; Click; Shot 'start-sure' $se; "restart asks first, still open: $([F]::IsWindowVisible($se))"
  Point-At $se 60 $foot; Pump 300; Click; Pump 900; Shot 'start-all' $se; Chars 'note'; Pump 700; Shot 'start-all-note' $se; [F]::Tap($ESC); Pump 400; Away
  [F]::Tap($WIN); Pump 400; Chars 'calc'; Pump 900; Shot 'start-calc' $se; [F]::Tap($ESC); Pump 400
  [F]::Tap($WIN); Pump 400; Chars 'how tall is k2'; Pump 900; Shot 'start-web' $se; [F]::Tap($ESC); Pump 400
  Ask 'charmap' ; [F]::Tap($ESC); Pump 300; $old = @(Get-Process charmap -ErrorAction SilentlyContinue).Count
  [F]::Tap($WIN); Pump 600; foreach ($k in $DOWN, 39) { [F]::Tap($k); Pump 90 }; [F]::Tap($ENTER); Pump 1500; $c = @(Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $_.StartTime -gt $now }); "a pinned app starts from the panel: $($c.Count -gt $old)"; if ($c) { [void]$c[0].CloseMainWindow() }
} finally {
  [F]::Mouse(4); [System.Windows.Forms.Cursor]::Position = $mouse
  if ($bar.HasExited) { "BAR STOPPED, code $($bar.ExitCode)" } else { Stop-Process -Id $bar.Id -Force }
  Remove-Item -Recurse -Force $box; Start-Sleep 1
}
