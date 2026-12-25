# Starts the bar, photographs only the strip it occupies on each monitor, and measures idle cost.
# Then kills it to check that the watchdog puts the Windows taskbar back.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [int]$Idle = 20, [string]$Out = "$PSScriptRoot\..\target\snap", [switch]$Top)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public class Snap {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct MI { public int Size; public RECT Mon, Work; public uint Flags; }
  delegate bool Each(IntPtr m, IntPtr dc, IntPtr r, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumDisplayMonitors(IntPtr dc, IntPtr r, Each f, IntPtr l);
  [DllImport("user32.dll")] static extern bool GetMonitorInfo(IntPtr m, ref MI i);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern IntPtr FindWindow(string a, string b);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr p, IntPtr after, string a, string b);
  // The bar has a hidden window of the same class, so look at all of them.
  public static bool Taskbar() { IntPtr h = IntPtr.Zero; while ((h = FindWindowEx(IntPtr.Zero, h, "Shell_TrayWnd", null)) != IntPtr.Zero) if (IsWindowVisible(h)) return true; return false; }
  public static string Work() { string s = ""; EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, (m, d, r, l) => { var i = new MI(); i.Size = Marshal.SizeOf(i); GetMonitorInfo(m, ref i); s += "[" + i.Work.L + "," + i.Work.T + " to " + i.Work.R + "," + i.Work.B + "] "; return true; }, IntPtr.Zero); return s; }
}
'@
[void][Snap]::SetProcessDpiAwarenessContext([IntPtr]-4)
New-Item -ItemType Directory -Force $Out | Out-Null
$before = [Snap]::Work()
$opt = @{ FilePath = $Exe; PassThru = $true }
if ($Top) { $opt.ArgumentList = '--top' }
$p = Start-Process @opt
Start-Sleep 3
if ($p.HasExited) { "bar exited early with code $($p.ExitCode)"; exit 1 }
"taskbar hidden: $(-not [Snap]::Taskbar())"
"work areas with bar: $([Snap]::Work())"
"every monitor keeps room for the bar: $(-not ([System.Windows.Forms.Screen]::AllScreens | Where-Object { $_.Bounds.Height - $_.WorkingArea.Height -lt 45 }))"
$n = 0
foreach ($s in [System.Windows.Forms.Screen]::AllScreens) {
  $b = $s.Bounds; $y = if ($Top) { $b.Top } else { $b.Bottom - 60 }
  $img = New-Object System.Drawing.Bitmap $b.Width, 60
  $g = [System.Drawing.Graphics]::FromImage($img); $g.CopyFromScreen($b.Left, $y, 0, 0, $img.Size)
  $img.Save("$Out\strip$n.png"); $n++
}
$p.Refresh(); $c = $p.TotalProcessorTime.TotalMilliseconds
Start-Sleep $Idle
$p.Refresh()
"cpu over $Idle s: {0:n0} ms, private memory: {1:n1} MB, working set: {2:n1} MB, start-up cpu: {3:n0} ms" -f ($p.TotalProcessorTime.TotalMilliseconds - $c), ($p.PrivateMemorySize64 / 1MB), ($p.WorkingSet64 / 1MB), $c
Stop-Process -Id $p.Id -Force
Start-Sleep 2
"taskbar back after a crash: $([Snap]::Taskbar())"
"work areas unchanged after: $($before -eq [Snap]::Work())"
