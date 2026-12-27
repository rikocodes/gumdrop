# Checks the transparency slider and the frosted glass switch on a second bar, over white, stripes and words: what is behind it, that a click lands on glass nobody can see, and what the settings save. It uses the mouse, so run it in Windows Sandbox. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
$A = [System.Windows.Automation.AutomationElement]
function Named($h, $like) { $A::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like $like } | Select-Object -First 1 }
function Press($h, $like) { (Named $h $like).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 500 }
function Frosts { @([N]::Of($bar.Id, 'BarFrost', '') | Where-Object { [N]::IsWindowVisible($_) }).Count }
function Say($what, $ok) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
function Cost($n) { $c = (Get-Process -Id $bar.Id).CPU; Pump 4000; "processor ${n}: $([math]::Round(((Get-Process -Id $bar.Id).CPU - $c) / 4 * 100, 1))% of one core" }
Add-Type @'
using System; using System.Runtime.InteropServices;
public class F {
  [StructLayout(LayoutKind.Sequential)] public struct P { public int X, Y; }
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n);
  public static string At(int x, int y) { var s = new System.Text.StringBuilder(64); GetClassNameW(WindowFromPoint(new P { X = x, Y = y }), s, 64); return s.ToString(); }
  public static void Click() { mouse_event(2, 0, 0, 0, IntPtr.Zero); System.Threading.Thread.Sleep(40); mouse_event(4, 0, 0, 0, IntPtr.Zero); }
}
'@
$here = $b
$f = New-Object System.Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; ShowInTaskbar = $false; Bounds = (New-Object System.Drawing.Rectangle $here.Left, $here.Top, $here.Width, $here.Height) }
$f.Add_Paint({ param($s, $e) $e.Graphics.Clear([System.Drawing.Color]::White); $font = New-Object System.Drawing.Font 'Segoe UI', 14
  for ($i = 0; $i -lt $s.Width; $i += 160) { $e.Graphics.FillRectangle((New-Object System.Drawing.SolidBrush @([System.Drawing.Color]::OrangeRed, [System.Drawing.Color]::RoyalBlue, [System.Drawing.Color]::Black)[($i / 160) % 3]), $i, 0, 60, $s.Height) }
  for ($i = 0; $i -lt $s.Height; $i += 30) { $e.Graphics.DrawString('words behind the glass ' * 12, $font, [System.Drawing.Brushes]::Gray, 0, $i) } }); $f.Show()
try {
  foreach ($mode in 'dark', 'light') { foreach ($blur in $true, $false) { foreach ($clear in 45, 80, 100) {
    $n = "clear-$mode-$clear-$(if ($blur) { 'frost' } else { 'plain' })"
    Settings @{ edge = 'top'; brought = $true; apps = $Own; bar = @('processor', 'memory'); todos = @(@{ text = 'Buy milk'; done = $false }); look = @{ mode = $mode; clear = $clear; tint = 50; corners = 100; flat = $false; blur = $blur } }; Start-Bar
    Area $n $here.Left $here.Top $here.Width 70
    $frosts = Frosts; Say "${n}: $frosts windows of blur" ($(if ($blur) { $frosts -ge 3 } else { $frosts -eq 0 }))
    if ($clear -eq 100) {
      $hub = [N]::Of($bar.Id, 'BarBeside', '')[0]; $r = [N]::Rect((Island 'Clock' $here)); $y = [int](($r.T + $r.B) / 2)
      Say "$n, all of the clock takes the mouse" (-not (@(($r.L + 4)..($r.R - 4) | Where-Object { [F]::At($_, $y) -ne 'BarIsland' }).Count))
      if ($mode -eq 'dark') { Cost $n }
      [void][N]::PostMessageW($hub, 0x8003, [IntPtr]14, [IntPtr]0); Pump 1200; Shot "$n-pill" (Island 'Now' $here) 20; $frosts = Frosts; Say "$n, the open pill is frosted: $frosts" ($frosts -eq $(if ($blur) { 3 } else { 1 })); [void][N]::PostMessageW($hub, 0x8003, [IntPtr]14, [IntPtr]0); Pump 900
      if (-not $blur) {
        Say "$n, and clear again once it closes" ((Frosts) -eq 0)
        # A real click between the letters of the clock opens the board.
        $board = [N]::Of($bar.Id, 'BarBoard', '')[0]; $k = [N]::GetDpiForWindow($board) / 96
        [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ([int]($r.R - 14 * $k)), ([int]($r.B - 5 * $k)); Pump 300; [F]::Click(); Pump 1200
        $open = @([N]::Of($bar.Id, 'BarBoard', '') + [N]::Of($bar.Id, 'BarPanel', '') | Where-Object { [N]::IsWindowVisible($_) })
        Say "$n, a real click on empty glass opens something" ($open.Count -gt 0); Say "$n, a window that opens keeps its blur: $(Frosts)" ((Frosts) -eq 1)
        if ($open) { Shot "$n-window" $open[0] 20; Tap $open[0] 27; Pump 500 }
      }
    }
    if ($bar.HasExited) { "FAIL the bar crashed, code $($bar.ExitCode)" }
    Stop-Bar
  } } }
  # A look from an older version has no word about blur, and stays as it was.
  Settings @{ edge = 'top'; brought = $true; apps = $Own; look = @{ mode = 'dark'; clear = 45; tint = 50; corners = 100; flat = $false } }; Start-Bar
  Say "an older look still has its blur: $(Frosts)" ((Frosts) -ge 3)
  $set = [N]::Of($bar.Id, 'BarSettings', '')[0]; $find = [N]::Of($bar.Id, 'BarSearch', '')[0]; Press (Island 'Apps' $here) 'Start'; foreach ($c in 'gumdrop set'.ToCharArray()) { [void][N]::PostMessageW($find, 0x102, [IntPtr][int]$c, [IntPtr]1) }; Pump 600; Tap $find 13; Pump 900
  if (-not [N]::IsWindowVisible($set)) { 'the settings did not open' }
  Say "it is still the Glass look at 45%" ((Named $set 'Glass, look, chosen') -and (Named $set 'Transparency, 45%'))
  Shot 'clear-settings' $set 20; Press $set 'Frosted glass*'; Say 'the switch is saved' ((Saved).look.blur -eq $false); Shot 'clear-settings-plain' $set 20
  Press $set 'Gumdrop, look*'; Say 'a solid look has no switch' (-not (Named $set 'Frosted glass*'))
} finally { $f.Close(); Stop-Bar; Remove-Item -Recurse $box }
