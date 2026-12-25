# Checks the marks under the app icons on every screen, and the menu switch that shows open apps on all of them. Quits a running bar only with -Quit.
# Does not use the mouse. The menu part waits until nobody types. Settings go to a temporary folder. Needs two screens. About 25 seconds.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap\marks", [switch]$Quit)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Collections.Generic; using System.Text; using System.Runtime.InteropServices;
public class M {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] struct LI { public uint s, t; }
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string a, string b);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] public static extern bool PostThreadMessage(uint t, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LI l);
  public static int Idle() { var l = new LI(); l.s = 8; GetLastInputInfo(ref l); return Environment.TickCount - (int)l.t; }
  public static List<IntPtr> Islands() { var v = new List<IntPtr>(); EnumWindows((h, l) => { var c = new StringBuilder(64); GetClassNameW(h, c, 64); var t = new StringBuilder(64); GetWindowTextW(h, t, 64); if (c.ToString() == "BarIsland" && t.ToString() == "Apps") v.Add(h); return true; }, IntPtr.Zero); return v; }
}
'@
[void][M]::SetProcessDpiAwarenessContext([IntPtr]-4)
function Pump($ms) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 5 } }
function Shot($name) { foreach ($h in [M]::Islands()) { $r = New-Object M+RECT; [void][M]::GetWindowRect($h, [ref]$r); $i = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T); [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($r.L, $r.T, 0, 0, $i.Size); $i.Save("$Out\$name-$(if ($r.L -lt $left.Bounds.Right) { 'left' } else { 'right' }).png") } }
function Quit-Bar { $h = [M]::FindWindow('BarControl', $null); if ($h -ne [IntPtr]::Zero) { $p = 0; $t = [M]::GetWindowThreadProcessId($h, [ref]$p); [void][M]::PostThreadMessage($t, 0x12, [IntPtr]0, [IntPtr]0); [void](Get-Process -Id $p).WaitForExit(5000); Pump 1000 } }
function Start-Bar { $script:bar = Start-Process $Exe -PassThru; Pump 2500 }
if ([M]::FindWindow('BarControl', $null) -ne [IntPtr]::Zero) { if ($Quit) { Quit-Bar } else { 'another bar is running, not touching it'; exit 1 } }
$box = Join-Path ([IO.Path]::GetTempPath()) "bar-marks-$PID"; New-Item -ItemType Directory -Force $box, $Out | Out-Null; $env:GUMDROP_HOME = $box
$left, $right = [System.Windows.Forms.Screen]::AllScreens | Sort-Object { $_.Bounds.X } | Select-Object -First 2
# This script's own program is pinned, so its windows on one screen have a pin on the other.
$me = (Get-Process -Id $PID).Path.Replace('\', '\\')
function Settings($on) { [IO.File]::WriteAllText("$box\settings.json", "{`"apps`": [{`"app`": `"|$me`", `"name`": `"PowerShell`"}], `"brought`": true, `"everywhere`": $on}") }
$form = New-Object System.Windows.Forms.Form -Property @{ StartPosition = 'Manual'; Left = $left.Bounds.Left + 300; Top = $left.Bounds.Top + 300; Width = 360; Height = 200; Text = 'Bar test window' }
try {
  Settings 'false'; Start-Bar; Shot '1-closed'
  [void][M]::ShowWindow($form.Handle, 4); Pump 900; Shot '2-open'
  [void][M]::ShowWindow($form.Handle, 7); foreach ($i in 1..6) { Pump 25; Shot "3-dip$i" }; Pump 900; Shot '4-minimized'
  [void][M]::ShowWindow($form.Handle, 4); Pump 900; Shot '5-back'
  [void][M]::ShowWindow($form.Handle, 7); Pump 600
  Quit-Bar; Settings 'true'; Start-Bar; Shot '6-everywhere'
  $t = [Diagnostics.Stopwatch]::StartNew(); while ([M]::Idle() -lt 4000 -and $t.Elapsed.TotalSeconds -lt 90) { Pump 200 }
  if ([M]::Idle() -ge 4000) {
    $h = [M]::Islands()[0]; [void][M]::PostMessage($h, 0x205, [IntPtr]0, [IntPtr](10 * 65536 + 30)); Pump 500
    # On the empty start button: Show in the bar, Size, then the switch.
    foreach ($k in 40, 40, 40, 13) { [void][M]::PostMessage($h, 0x100, [IntPtr]$k, [IntPtr]1); Pump 80 }
    Pump 900; "menu turned it off: $(-not (Get-Content "$box\settings.json" -Raw | ConvertFrom-Json).everywhere)"; Shot '7-menu-off'
  } else { 'PC in use, menu not tried' }
  "bar still running: $(-not $bar.HasExited)"
} finally { $form.Close(); Quit-Bar; Remove-Item -Recurse -Force $box -ErrorAction SilentlyContinue }
