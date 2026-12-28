# Checks that the bar finds its place again when the resolution changes, also while Explorer hangs in the middle of a build. It changes the resolution and freezes Explorer, so it only runs in Windows Sandbox, through sandbox.ps1. About half a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'FAIL this only runs in Windows Sandbox'; exit 1 }
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
Add-Type @'
using System; using System.Diagnostics; using System.Runtime.InteropServices;
public class Screens {
  [DllImport("ntdll.dll")] static extern int NtSuspendProcess(IntPtr p);
  [DllImport("ntdll.dll")] static extern int NtResumeProcess(IntPtr p);
  [DllImport("user32.dll")] static extern int GetSystemMetrics(int n);
  public static string Now() { return GetSystemMetrics(0) + "x" + GetSystemMetrics(1); }
  public static void Freeze(bool on) { foreach (var p in Process.GetProcessesByName("explorer")) { if (on) NtSuspendProcess(p.Handle); else NtResumeProcess(p.Handle); } }
}
'@
# sandbox.ps1 sees the file and changes the size of the window, which the resolution follows in a few steps.
function Resize($size) { $was = [Screens]::Now(); [IO.File]::WriteAllText('C:\out\size.txt', $size); $ok = Until 10 { [Screens]::Now() -ne $was }; Pump 1500; Remove-Item C:\out\size.txt; Say "the resolution went from $was to $([Screens]::Now())" $ok }
function Bottom { ([N]::Of($bar.Id, 'BarIsland', '') | Where-Object { [N]::IsWindowVisible($_) } | ForEach-Object { [N]::Rect($_).B } | Measure-Object -Maximum).Maximum }
function Height { [int]([Screens]::Now() -split 'x')[1] }
# Its lower edge is a small gap above the end of the screen.
function Fits { $gap = (Height) - (Bottom); $gap -ge 0 -and $gap -lt 30 }
function Placed($step, $seconds = 6) { Check { "$step`: the bar ends at $(Bottom) on a screen of $([Screens]::Now())" } { Fits } $seconds }
try {
  Settings @{ edge = 'bottom'; apps = $Own }; Start-Bar; Placed 'at the start'
  Resize '1000x650'; Placed 'a smaller screen'; Resize '1300x800'; Placed 'a larger one'; Pump 3000
  foreach ($size in '1000x650', '1300x800') {
    # Explorer hangs right after the old islands went, when the bar has read the size of the screen and still has to reserve its strip. The news of the resolution then comes in the middle of the build.
    try {
      [N]::Send(([N]::Of($bar.Id, 'BarControl', '')[0]), 0x7E, 32, 0, 0); $t = [Diagnostics.Stopwatch]::StartNew()
      while (($n = [N]::Of($bar.Id, 'BarIsland', '').Count) -and $t.ElapsedMilliseconds -lt 3000) {}
      [Screens]::Freeze($true); Say 'Explorer hangs in the middle of a build' ($n -eq 0); Pump 300; Resize $size
    } finally { [Screens]::Freeze($false) }
    Placed 'changed while Explorer hung' 12
  }
  Pump 2500; $was = @([N]::Of($bar.Id, 'BarIsland', '')) -join ' '; Pump 5000; Say 'then it is left alone' ((@([N]::Of($bar.Id, 'BarIsland', '')) -join ' ') -eq $was)
} finally { [Screens]::Freeze($false); End-Test }
exit $fails
