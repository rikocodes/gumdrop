# Opens the pill six times and prints the processor time, plus what a measuring build says about its frames. About 15 seconds.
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
function Start-Bar { $script:bar = Start-Process $Exe -PassThru -RedirectStandardError "$PSScriptRoot\..\target\open.txt"; Pump 2500; $script:se = [F]::FindWindow('BarSearch', 'Search') }
function Stop-Bar { Stop-Process -Id $script:bar.Id -Force; Pump 1200 }
function Saved { Get-Content "$box\settings.json" -Raw -Encoding UTF8 | ConvertFrom-Json }
if ([F]::FindWindow('BarControl', $null) -ne [IntPtr]::Zero) { 'another bar is running, not touching it'; exit 1 }
$box = Join-Path ([IO.Path]::GetTempPath()) "bar-test-$PID"; New-Item -ItemType Directory -Force $box, $Out | Out-Null; $env:GUMDROP_HOME = $box
foreach ($n in 'Report.txt', 'Notes.txt', 'Dropped.txt') { Set-Content "$box\$n" 'test' }
$now = Get-Date
@{ apps = @(@{ app = "|$env:WINDIR\System32\charmap.exe"; name = 'charmap' }); bar = @('processor', 'memory'); stash = @("$box\Report.txt", "$box\Notes.txt")
  todos = @(@{ text = 'Buy milk'; done = $false }, @{ text = 'Old one'; done = $true }, @{ text = 'Send the invoice'; done = $false })
  events = @(@{ title = 'Dentist'; at = $now.AddDays(1).ToString('yyyy-MM-dd') + ' 10:15' }, @{ title = 'Walk'; at = $now.AddDays(1).ToString('yyyy-MM-dd') + ' 17:00' }) } | ConvertTo-Json -Depth 5 | ForEach-Object { [IO.File]::WriteAllText("$box\settings.json", $_) }
$mouse = [System.Windows.Forms.Cursor]::Position
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $char = $null; $was = @(Get-Process charmap -ErrorAction SilentlyContinue | ForEach-Object Id)
function Away { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($b.Left + 1200), ($b.Top + 700); Pump 500 }
try {
  Away; Start-Bar; Pump 3000; $pill = [F]::Island('Now', $b.Left, $b.Right)
  foreach ($i in 1..6) { $bar.Refresh(); $c = $bar.TotalProcessorTime.TotalMilliseconds; Point-At $pill 60 20; Pump 1200; $bar.Refresh(); $r = [F]::Rect($pill); "open: $($r.B - $r.T) px high, $([int]($bar.TotalProcessorTime.TotalMilliseconds - $c)) ms in 1.3 s"; Away; Pump 700 }
  Point-At $pill 60 20; Pump 1500; $bar.Refresh(); $c = $bar.TotalProcessorTime.TotalMilliseconds; Pump 5000; $bar.Refresh(); "kept open: $([int]($bar.TotalProcessorTime.TotalMilliseconds - $c)) ms in 5 s"; Shot 'panel-kept' $pill; Away
  $bar.Refresh(); "by thread, ms: $(($bar.Threads | ForEach-Object { [int]$_.TotalProcessorTime.TotalMilliseconds } | Sort-Object -Descending | Select-Object -First 12) -join ', ')"
} finally { [System.Windows.Forms.Cursor]::Position = $mouse; Stop-Process -Id $bar.Id -Force; Pump 500; Remove-Item -Recurse -Force $box }
Get-Content "$PSScriptRoot\..\target\open.txt"
