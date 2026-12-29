# The blur is a window of its own right behind each island. Checks that it stays behind, whatever happens to the order of the windows: in front it hides every icon. Uses the real keys, so only in the sandbox: sandbox.ps1 -Run step39. Less than a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'FAIL it stops programs and presses keys, run this in the sandbox'; exit 1 }
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
Add-Type @'
using System; using System.Diagnostics; using System.Runtime.InteropServices; using System.Text;
public class O {
  [DllImport("user32.dll")] static extern IntPtr GetTopWindow(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr p);
  [DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr p);
  /// The islands and what lies behind them, from front to back: I an island, f its blur, G what Windows shows for a program that hangs.
  public static string Order() { var s = new StringBuilder(); int n = 0; for (var h = GetTopWindow(IntPtr.Zero); h != IntPtr.Zero && n++ < 2000; h = GetWindow(h, 2)) { if (!IsWindowVisible(h)) continue; var b = new StringBuilder(64); GetClassNameW(h, b, 64); var c = b.ToString(); if (c == "BarIsland") s.Append("I"); else if (c == "BarFrost") s.Append("f"); else if (c == "Ghost") s.Append("G"); } return s.ToString(); }
}
'@
$keep = 0x13 # neither moved, sized nor activated
function Right-Order($what) { Pump 500; $o = [O]::Order(); Say "$what`: $o" ($o -match '^(If)+$') }
function Blurs { @([N]::Of($bar.Id, 'BarFrost', '') | Where-Object { [N]::IsWindowVisible($_) }) }
function Isles { @([N]::Of($bar.Id, 'BarIsland', '') | Where-Object { [N]::IsWindowVisible($_) }) }
try {
  Settings @{ brought = $true; mended = $true; look = @{ mode = 'dark'; accent = '#3d67ff'; clear = 100; tint = 50; corners = 100; flat = $false; blur = $true } }; Start-Bar 1500
  Right-Order 'at the start'; Shot 'start' (Isles)[0]
  $shell = New-Object -ComObject Shell.Application
  $shell.ToggleDesktop(); Pump 700; Right-Order 'the desktop shown'; $shell.ToggleDesktop(); Pump 700; Right-Order 'and hidden again'
  $form = { param($top) New-Object System.Windows.Forms.Form -Property @{ Text = 'Full'; FormBorderStyle = 'None'; StartPosition = 'Manual'; TopMost = $top; Bounds = $b } }
  foreach ($top in $false, $true) { $f = & $form $top; $f.Show(); $f.Activate(); Pump 900; "     while it fills the screen: $([O]::Order())"; $f.Close(); Pump 700; Right-Order "after a full screen, on top $top" }
  foreach ($h in Isles) { [void][O]::SetWindowPos($h, [IntPtr]-2, 0, 0, 0, 0, $keep) }; Pump 200; foreach ($h in Isles) { [void][O]::SetWindowPos($h, [IntPtr]-1, 0, 0, 0, 0, $keep) }; Right-Order 'another program moved the islands'
  # A PC that is too busy: the bar answers nothing for a while.
  $p = Get-Process -Id $bar.Id
  [void][O]::NtSuspendProcess($p.Handle); foreach ($h in Isles) { [void][N]::PostMessageW($h, 0x200, [IntPtr]0, [IntPtr]0x140014) }; Pump 9000; "     while it hangs: $([O]::Order())"; [void][O]::NtResumeProcess($p.Handle); Pump 1500; Right-Order 'after the bar hung'
  foreach ($h in Blurs) { [void][O]::SetWindowPos($h, [IntPtr]-1, 0, 0, 0, 0, $keep) }; Right-Order 'another program raised the blur'; Shot 'raised' (Isles)[0]
  foreach ($h in Blurs) { [void][O]::BringWindowToTop($h) }; Right-Order 'Windows made the blur the active window'
  foreach ($h in Blurs) { [void][O]::SetWindowPos($h, [IntPtr]-1, 0, 0, 0, 0, $keep -bor 0x400) }; Right-Order 'raised without asking it first'
  Get-Process explorer | Stop-Process -Force; Pump 6000; Right-Order 'after Explorer started again'
} finally { Stop-Bar; Remove-Item -Recurse $box }
