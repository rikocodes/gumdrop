# Checks the frosted glass on a second bar: it is blurred, sits right behind each window, moves and goes away with it, and lets clicks through. About a minute. -Other takes the screen without the mouse.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap", [switch]$Other)
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
$A = [System.Windows.Automation.AutomationElement]
function Named($h, $like) { $A::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like $like } | Select-Object -First 1 }
function Press($h, $like) { (Named $h $like).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() }
function Frosts { @([N]::Of($bar.Id, 'BarFrost', '') | Where-Object { [N]::IsWindowVisible($_) }) }
# Every see-through window needs one of exactly its size behind it.
function Fits($n) { $w = @([N]::Of($bar.Id, 'BarIsland', '')) + @([N]::Of($bar.Id, 'BarBoard', '')) | Where-Object { [N]::IsWindowVisible($_) }; "$n, windows the blur does not cover: $(@($w | Where-Object { [F]::Behind($_) -ne "BarFrost $([F]::Place($_))" }).Count) of $(@($w).Count)" }
function Cost($n) { $c = (Get-Process -Id $bar.Id).CPU; Pump 5000; "processor ${n}: $([math]::Round(((Get-Process -Id $bar.Id).CPU - $c) / 5 * 100, 1))% of one core, memory $([math]::Round((Get-Process -Id $bar.Id).PrivateMemorySize64 / 1MB)) MB" }
Add-Type @'
using System; using System.Runtime.InteropServices;
public class F {
  [StructLayout(LayoutKind.Sequential)] public struct Box { public int L, T, R, B; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n);
  static string Class(IntPtr h) { var s = new System.Text.StringBuilder(64); GetClassNameW(h, s, 64); return s.ToString(); }
  [StructLayout(LayoutKind.Sequential)] public struct P { public int X, Y; }
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Box r);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint n);
  public static void Move(IntPtr h, int x, int y) { Box r; GetWindowRect(h, out r); SetWindowPos(h, IntPtr.Zero, r.L + x, r.T + y, 0, 0, 0x15); }
  public static string Place(IntPtr h) { Box r; GetWindowRect(h, out r); return r.L + " " + r.T + " " + r.R + " " + r.B; }
  public static string Behind(IntPtr h) { h = GetWindow(h, 2); return Class(h) + " " + Place(h); }
  public static string Corner(IntPtr h) { Box r; GetWindowRect(h, out r); return Class(WindowFromPoint(new P { X = r.L, Y = r.B - 1 })); }
}
'@
$mouse = [System.Windows.Forms.Cursor]::Position; $here = [System.Windows.Forms.Screen]::AllScreens | Where-Object { $_.Bounds.Contains($mouse) -ne [bool]$Other } | Select-Object -First 1 | ForEach-Object Bounds
# Stripes and words behind everything: they show at once whether something is blurred, and the pictures show nothing private.
function Back($x, $y, $w, $h) {
  $f = New-Object System.Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; ShowInTaskbar = $false; TopMost = $true; Bounds = (New-Object System.Drawing.Rectangle $x, $y, $w, $h) }
  $f.Add_Paint({ param($s, $e) $e.Graphics.Clear([System.Drawing.Color]::White); $font = New-Object System.Drawing.Font 'Segoe UI', 14
    for ($i = 0; $i -lt $s.Width; $i += 160) { $e.Graphics.FillRectangle((New-Object System.Drawing.SolidBrush @([System.Drawing.Color]::OrangeRed, [System.Drawing.Color]::RoyalBlue, [System.Drawing.Color]::Gold)[($i / 160) % 3]), $i, 0, 60, $s.Height) }
    for ($i = 0; $i -lt $s.Height; $i += 30) { $e.Graphics.DrawString('words behind the glass ' * 12, $font, [System.Drawing.Brushes]::Black, 0, $i) } }); $f.Show(); $f
}
$backs = @((Back $here.Left $here.Top $here.Width 110), (Back ($here.Left + $here.Width / 2 - 500) ($here.Top + 110) 1000 800), (Back ($here.Right - 900) ($here.Top + 110) 900 800))
try {
  $glass = @{ mode = 'dark'; clear = 45; tint = 50; corners = 100; flat = $false }
  foreach ($mode in 'dark', 'light') {
    $glass.mode = $mode; Settings @{ edge = 'top'; brought = $true; apps = $Own; bar = @('processor', 'memory'); todos = @(@{ text = 'Buy milk'; done = $false }); look = $glass }; Start-Bar
    $clock = Island 'Clock' $here; $hub = [N]::Of($bar.Id, 'BarBeside', '')[0]; $board = [N]::Of($bar.Id, 'BarBoard', '')[0]; $set = [N]::Of($bar.Id, 'BarSettings', '')[0]
    $rest = (Frosts).Count; "$mode, frosted windows at rest: $rest"
    foreach ($i in 'Apps', 'Now', 'Clock') { Shot "frost$(if ($Other) { 2 })-$mode-$i" (Island $i $here) 10 }
    Fits 'at rest'
    if ($mode -eq 'dark') { Cost 'at rest' }
    Press $clock 'Board*'; Pump 60; Shot "frost$(if ($Other) { 2 })-$mode-board-1" $board 20; Pump 60; Shot "frost$(if ($Other) { 2 })-$mode-board-2" $board 20; Pump 1000; Shot "frost$(if ($Other) { 2 })-$mode-board" $board 20; "with the board: $((Frosts).Count)"
    if ($mode -eq 'dark') { Cost 'with the board open' }
    [F]::Move($board, -40, 30); Pump 200; "right behind it after a move: $([F]::Behind($board) -eq "BarFrost $([F]::Place($board))"), its empty corner belongs to: $([F]::Corner($board))"
    Tap $board 27; Pump 700; "board closed: $((Frosts).Count)"
    [void][N]::PostMessageW($hub, 0x8003, [IntPtr]14, [IntPtr]0); Pump 1200; Shot "frost$(if ($Other) { 2 })-$mode-pill" (Island 'Now' $here) 20; Fits 'with the pill open'
    if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" }
    Stop-Bar
  }
  # Without glass there is no extra window.
  $glass.clear = 0; Settings @{ edge = 'top'; brought = $true; apps = $Own; look = $glass }; Start-Bar; "without glass: $(@([N]::Of($bar.Id, 'BarFrost', '')).Count)"; Cost 'without glass'
} finally { $backs | ForEach-Object { $_.Close() }; Stop-Bar; Remove-Item -Recurse $box }
