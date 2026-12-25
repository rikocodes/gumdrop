# Checks search and Alt+Tab with simulated keys, on windows this script opens itself. Takes about 30 seconds.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Threading;
public class K {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern IntPtr FindWindow(string a, string b);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint f, UIntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  // Without the shadow around it.
  public static RECT Rect(IntPtr h) {
    RECT r; GetWindowRect(h, out r); var c = new System.Text.StringBuilder(64); GetClassNameW(h, c, 64); var n = c.ToString();
    int e = (int)Math.Round((n == "BarIsland" ? 6 : n == "BarPanel" || n == "BarBoard" || n == "BarSearch" ? 22 : 0) * GetDpiForWindow(h) / 96.0);
    r.L += e; r.T += e; r.R -= e; r.B -= e; return r;
  }
  public static void Down(byte k) { keybd_event(k, 0, 0, UIntPtr.Zero); }
  public static void Up(byte k) { keybd_event(k, 0, 2, UIntPtr.Zero); }
  public static void Tap(byte k) { Down(k); Up(k); }
  [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
  [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc, int x, int y);
  static IntPtr screen = GetDC(IntPtr.Zero);
  public static uint Pixel(int x, int y) { return GetPixel(screen, x, y); }
  /// Milliseconds until the colour on screen at x, y is no longer `was`: the picture has really arrived.
  public static double Seen(int x, int y, uint was) { var t = Stopwatch.StartNew(); while (t.ElapsedMilliseconds < 2000) if (GetPixel(screen, x, y) != was) return t.Elapsed.TotalMilliseconds; return -1; }
  /// Milliseconds until the window shows, or -1 after two seconds.
  public static double Wait(IntPtr h) { var t = Stopwatch.StartNew(); while (t.ElapsedMilliseconds < 2000) { if (IsWindowVisible(h)) return t.Elapsed.TotalMilliseconds; Thread.SpinWait(200); } return -1; }
}
'@
[void][K]::SetProcessDpiAwarenessContext([IntPtr]-4)
$WIN = 0x5B; $ALT = 0xA4; $TAB = 9; $ESC = 27; $ENTER = 13
function Pump($ms) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 5 } }
function Say($text) { foreach ($c in $text.ToUpper().ToCharArray()) { [K]::Tap([byte][char]$c); Pump 25 } }
function Shot($name, $h) { $r = [K]::Rect($h); $i = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T); [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($r.L, $r.T, 0, 0, $i.Size); $i.Save("$Out\$name.png") }
function Median($v) { $s = @($v | Sort-Object); $s[[int][math]::Floor($s.Count / 2)] }
New-Item -ItemType Directory -Force $Out | Out-Null
if ([K]::FindWindow('BarControl', $null) -ne [IntPtr]::Zero) { 'another bar is running, not touching it'; exit 1 }
$start = [K]::GetForegroundWindow(); $clip = Get-Clipboard -Raw
# Only text can be put back afterwards, so leave a copied picture or file alone.
$safe = -not ([System.Windows.Forms.Clipboard]::ContainsImage() -or [System.Windows.Forms.Clipboard]::ContainsFileDropList())
$bar = Start-Process $Exe -PassThru
$forms = @()
try {
  Pump 2500
  $at = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $n = 0
  $forms = foreach ($t in 'Spike red', 'Spike green', 'Spike blue') { $f = New-Object System.Windows.Forms.Form -Property @{ StartPosition = 'Manual'; Left = $at.Left + 80 + 60 * $n; Top = $at.Top + 80 + 60 * $n; Width = 700; Height = 420; Text = $t; BackColor = $t.Split(' ')[1] }; $f.Show(); $f.Activate(); Pump 250; $n++; $f }
  $red, $green, $blue = $forms
  $sw = [K]::FindWindow('BarSwitcher', 'Switch window'); $se = [K]::FindWindow('BarSearch', 'Search')

  # Alt+Tab goes to the previous window, five times, timing how fast it shows.
  $ms = @(); $ok = 0
  foreach ($i in 1..5) {
    $from = [K]::GetForegroundWindow()
    [K]::Down($ALT); [K]::Tap($TAB); $ms += [K]::Wait($sw); Pump 120; [K]::Up($ALT); Pump 300
    if ([K]::GetForegroundWindow() -ne $from -and -not [K]::IsWindowVisible($sw)) { $ok++ }
  }
  "alt+tab switched ${ok}/5, shown in median $([math]::Round((Median $ms),1)) ms, worst $([math]::Round(($ms | Measure-Object -Maximum).Maximum,1)) ms"
  # Typing narrows the list while Alt is held.
  $blue.Activate(); Pump 300
  [K]::Down($ALT); [K]::Tap($TAB); Pump 200; Say 'spike'; Pump 350; Shot 'switch-all' $sw; Say ' red'; Pump 350; Shot 'switch-red' $sw; [K]::Up($ALT); Pump 400
  "typing 'spike red' went to it: $([K]::GetForegroundWindow() -eq $red.Handle), letters leaked: $($red.Text -ne 'Spike red')"
  [K]::Down($ALT); [K]::Tap($TAB); Pump 150; [K]::Tap($ESC); Pump 200; [K]::Up($ALT); Pump 250
  "escape stayed put: $([K]::GetForegroundWindow() -eq $red.Handle), closed: $(-not [K]::IsWindowVisible($sw))"

  $ms = @()
  foreach ($i in 1..5) { [K]::Tap($WIN); $ms += [K]::Wait($se); Pump 250; $focused = [K]::GetForegroundWindow() -eq $se; [K]::Tap($ESC); Pump 250 }
  "search shown in median $([math]::Round((Median $ms),1)) ms, worst $([math]::Round(($ms | Measure-Object -Maximum).Maximum,1)) ms, has focus: $focused, closed by escape: $(-not [K]::IsWindowVisible($se))"
  # From key press to picture on the monitor. Red covers the places both windows appear in.
  $red.Bounds = $at; $red.Activate(); Pump 500
  $r = [K]::Rect($sw); $x = [int]($at.Left + $at.Width / 2); $seen = @{ tab = @(); find = @() }
  foreach ($i in 1..5) {
    $y = [int]($at.Top + $at.Height / 2) - 60; $was = [K]::Pixel($x, $y); [K]::Down($ALT); [K]::Tap($TAB); $seen.tab += [K]::Seen($x, $y, $was); [K]::Tap($ESC); [K]::Up($ALT); Pump 250
    $y = $at.Bottom - 80; $was = [K]::Pixel($x, $y); [K]::Tap($WIN); $seen.find += [K]::Seen($x, $y, $was); Pump 50; [K]::Tap($ESC); Pump 250
  }
  "on screen after: alt+tab $(($seen.tab | ForEach-Object { [math]::Round($_, 1) }) -join ', ') ms; search $(($seen.find | ForEach-Object { [math]::Round($_, 1) }) -join ', ') ms"
  $red.Bounds = New-Object System.Drawing.Rectangle ($at.Left + 80), ($at.Top + 80), 700, 420; Pump 200
  [K]::Tap($WIN); Pump 300; Shot 'search-empty' $se; Say 'calc'; Pump 900; Shot 'search-app' $se; [K]::Tap($ESC); Pump 200
  [K]::Tap($WIN); Pump 300; Say 'bluetooth'; Pump 600; Shot 'search-setting' $se; [K]::Tap($ESC); Pump 200
  [K]::Tap($WIN); Pump 300; Say 'cargo'; Pump 1200; Shot 'search-file' $se; [K]::Tap($ESC); Pump 200
  # "12*12": the * is Shift+8 on some layouts, so use the number pad key.
  [K]::Tap($WIN); Pump 300; foreach ($k in 0x61, 0x62, 0x6A, 0x61, 0x62) { [K]::Tap($k); Pump 25 }; Pump 200; Shot 'search-sum' $se; [K]::Tap($(if ($safe) { $ENTER } else { $ESC })); Pump 300
  if ($safe) { "sum copied: $((Get-Clipboard -Raw).Trim())" }
  [K]::Tap($WIN); Pump 300; Say 'timer 3s'; Pump 200; [K]::Tap($ENTER); Pump 900
  "search closed by enter: $(-not [K]::IsWindowVisible($se))"
  Shot 'timer-run' ([K]::FindWindow('BarIsland', 'Now')); Pump 3200; Shot 'timer-done' ([K]::FindWindow('BarIsland', 'Now'))
  $bar.Refresh(); $c = $bar.TotalProcessorTime.TotalMilliseconds; Pump 6000; $bar.Refresh()
  "idle afterwards: $([int]($bar.TotalProcessorTime.TotalMilliseconds - $c)) ms in 6 s, private memory $([math]::Round($bar.PrivateMemorySize64 / 1MB, 1)) MB"
} finally {
  [K]::Up($ALT); [K]::Up($WIN)
  $forms | ForEach-Object { $_.Close() }
  if ($clip) { Set-Clipboard $clip }
  if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" } else { Stop-Process -Id $bar.Id -Force }
  Start-Sleep 1
}
