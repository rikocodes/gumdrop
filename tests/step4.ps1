# Checks messages, login codes, tray icons and quick controls. It never toggles Wi-Fi or Bluetooth, and puts the volume back.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Devices {}
[ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDevices { void Skip(); void Default(int flow, int role, out IDevice d); }
[ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDevice { void Activate(ref Guid id, int ctx, IntPtr p, out IVolume v); }
[ComImport, Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] public interface IVolume { void A(); void B(); void C(); void D(); void Set(float v, IntPtr c); void E(); void Get(out float v); void F(); void G(); void H(); void I(); void SetMute(int m, IntPtr c); void GetMute(out int m); }
public class Q {
  public static IVolume Volume() { IDevice d; IVolume v; ((IDevices)new Devices()).Default(0, 1, out d); var id = typeof(IVolume).GUID; d.Activate(ref id, 23, IntPtr.Zero, out v); return v; }
  public static int Level() { float f; Volume().Get(out f); return (int)Math.Round(f * 100); }
  public static void SetLevel(float f) { Volume().Set(f, IntPtr.Zero); }
  public static float Raw() { float f; Volume().Get(out f); return f; }
  public static int Muted() { int m; Volume().GetMute(out m); return m; }
  public static void SetMuted(int m) { Volume().SetMute(m, IntPtr.Zero); }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Phys { public IntPtr H; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string N; }
  [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr h, uint f);
  [DllImport("dxva2.dll", CharSet = CharSet.Unicode)] static extern bool GetPhysicalMonitorsFromHMONITOR(IntPtr m, uint n, [Out] Phys[] p);
  [DllImport("dxva2.dll")] static extern bool GetMonitorBrightness(IntPtr p, out uint a, out uint c, out uint b);
  [DllImport("dxva2.dll")] static extern bool SetMonitorBrightness(IntPtr p, uint v);
  [DllImport("dxva2.dll")] static extern bool DestroyPhysicalMonitor(IntPtr p);
  // Reads the brightness of the window's monitor, or -1. Sets it first when set >= 0.
  public static int Light(IntPtr h, int set) { var p = new Phys[1]; uint a, c, b; if (!GetPhysicalMonitorsFromHMONITOR(MonitorFromWindow(h, 2), 1, p)) return -1; if (set >= 0) SetMonitorBrightness(p[0].H, (uint)set); bool ok = GetMonitorBrightness(p[0].H, out a, out c, out b); DestroyPhysicalMonitor(p[0].H); return ok ? (int)c : -1; }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte v, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  public static IntPtr Find(string cls, string title, int left, int right) { IntPtr hit = IntPtr.Zero; EnumWindows((h, l) => { var c = new StringBuilder(64); GetClassNameW(h, c, 64); var t = new StringBuilder(64); GetWindowTextW(h, t, 64); RECT r = Rect(h); if (c.ToString() == cls && t.ToString() == title && r.L >= left && r.R <= right) hit = h; return true; }, IntPtr.Zero); return hit; }
  // Without the shadow around it.
  public static RECT Rect(IntPtr h) {
    RECT r; GetWindowRect(h, out r); var c = new System.Text.StringBuilder(64); GetClassNameW(h, c, 64); var n = c.ToString();
    int e = (int)Math.Round((n == "BarIsland" ? 6 : n == "BarPanel" || n == "BarBoard" || n == "BarSearch" ? 22 : 0) * GetDpiForWindow(h) / 96.0);
    r.L += e; r.T += e; r.R -= e; r.B -= e; return r;
  }
  public static void Mouse(uint f, int d) { mouse_event(f, 0, 0, d, UIntPtr.Zero); }
}
'@
[void][Q]::SetProcessDpiAwarenessContext([IntPtr]-4)
function Pump($ms) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 5 } }
function Shot($name, $h) { $r = [Q]::Rect($h); $i = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T); [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($r.L, $r.T, 0, 0, $i.Size); $i.Save("$Out\$name.png") }
function Point-At($h, $x, $y) { $r = [Q]::Rect($h); $k = [Q]::GetDpiForWindow($h) / 96; [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ([int]($r.L + $x * $k)), ([int]($r.T + $y * $k)); [Q]::Mouse(1, 0); Pump 60 }
function Click { [Q]::Mouse(2, 0); Pump 30; [Q]::Mouse(4, 0); Pump 350 }
function Toast($title, $body) {
  [void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; [void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType = WindowsRuntime]
  $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml("<toast><visual><binding template='ToastGeneric'><text>$title</text><text>$body</text></binding></visual><audio silent='true'/></toast>")
  $t = New-Object Windows.UI.Notifications.ToastNotification $x; $script:n++; $t.Tag = "bar$script:n"; $t.Group = "bar"; $script:notifier.Show($t)
}
$app = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$script:notifier = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($app); $script:n = 0
if (Get-Process gumdrop, bar -ErrorAction SilentlyContinue) { 'a bar is already running, not touching it'; exit 1 }
$mouse = [System.Windows.Forms.Cursor]::Position; $clip = Get-Clipboard -Raw
$safe = -not ([System.Windows.Forms.Clipboard]::ContainsImage() -or [System.Windows.Forms.Clipboard]::ContainsFileDropList())
# A plain magenta square, so it can be told apart from every real icon before clicking.
$dot = New-Object System.Drawing.Bitmap 32, 32; [System.Drawing.Graphics]::FromImage($dot).Clear([System.Drawing.Color]::Magenta)
$tray = New-Object System.Windows.Forms.NotifyIcon -Property @{ Icon = [System.Drawing.Icon]::FromHandle($dot.GetHicon()); Text = 'Tray test icon'; Visible = $true }
$script:clicks = @(); $tray.add_MouseUp({ param($s, $e) $script:clicks += "$($e.Button)" })
$bar = Start-Process $Exe -PassThru
try {
  Pump 3000; $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $pill = [Q]::Find('BarIsland', 'Now', $b.Left, $b.Right); $clock = [Q]::Find('BarIsland', 'Clock', $b.Left, $b.Right)
  Toast 'Mia' 'Dinner at eight? Bring the good olives.'; Pump 1500; Shot 'note' $pill
  Toast 'Example Bank' 'Your login code is 482913. It expires in 10 minutes.'; Pump 1500; Shot 'code' $pill
  Toast 'Mia' 'Hello again'; Pump 1200; Shot 'code-stays' $pill
  if ($safe) { Point-At $pill 60 20; Click; "code copied: $((Get-Clipboard -Raw).Trim())"; Shot 'copied' $pill }
  Pump 1800; Point-At $pill 60 20; [Q]::Mouse(0x800, 120); Pump 500; Shot 'missed' $pill

  Shot 'status' $clock; Point-At $clock 24 20; Click; Pump 700
  $panel = [Q]::Find('BarPanel', 'Quick controls', -99999, 99999)
  "panel open: $([Q]::IsWindowVisible($panel))"
  $r = [Q]::Rect($panel); $k = [Q]::GetDpiForWindow($panel) / 96; $w = ($r.R - $r.L) / $k; $h = ($r.B - $r.T) / $k
  Shot 'panel' $panel
  "panel size: $w x $h"
  $raw = [Q]::Raw(); $mute = [Q]::Muted(); $light = [Q]::Light($panel, -1)
  # The line runs from 56 to 272. Sound row centre is 96, brightness 140.
  Point-At $panel 164 96; [Q]::Mouse(2, 0); Pump 60; Point-At $panel 142 96; [Q]::Mouse(4, 0); Pump 400
  "volume after dragging to 40%: $([Q]::Level())%"; Shot 'panel-volume' $panel
  Point-At $panel 28 96; Click; $flip = [Q]::Muted(); Click; "mute button: $mute, then $flip, then $([Q]::Muted())"
  [Q]::SetLevel($raw); [Q]::SetMuted($mute); Pump 300
  if ($light -ge 0) { Point-At $panel 164 140; Click; Pump 1200; "brightness was $light, after a click at 50%: $([Q]::Light($panel, -1))"; [void][Q]::Light($panel, $light); Pump 300; "brightness put back: $([Q]::Light($panel, -1) -eq $light)" }
  $img = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T); [System.Drawing.Graphics]::FromImage($img).CopyFromScreen($r.L, $r.T, 0, 0, $img.Size)
  for ($y = 150; $y -lt $h; $y += 6) { for ($x = 16; $x -lt $w - 12; $x += 6) { $c = $img.GetPixel([int]($x * $k), [int]($y * $k)); if ($c.R -gt 240 -and $c.B -gt 240 -and $c.G -lt 20) { $spot = @($x, $y) } } }
  "own tray icon in panel: $([bool]$spot)"
  if ($spot) { Point-At $panel $spot[0] $spot[1]; Pump 200; Shot 'panel-tip' $panel; Click; "tray click received: $script:clicks" }
  [Q]::keybd_event(27, 0, 0, [UIntPtr]::Zero); [Q]::keybd_event(27, 0, 2, [UIntPtr]::Zero); Pump 300
  "panel closed by escape: $(-not [Q]::IsWindowVisible($panel))"
  [System.Windows.Forms.Cursor]::Position = $mouse; Pump 8000
  $bar.Refresh(); $c = $bar.TotalProcessorTime.TotalMilliseconds; Pump 8000; $bar.Refresh()
  "idle: $([int]($bar.TotalProcessorTime.TotalMilliseconds - $c)) ms in 8 s, private memory $([math]::Round($bar.PrivateMemorySize64 / 1MB, 1)) MB"
} finally {
  [System.Windows.Forms.Cursor]::Position = $mouse; $tray.Dispose()
  if ($null -ne $raw) { [Q]::SetLevel($raw); [Q]::SetMuted($mute); "volume put back: $([Math]::Abs([Q]::Raw() - $raw) -lt 0.005)" }
  if ($clip) { Set-Clipboard $clip }
  [Windows.UI.Notifications.ToastNotificationManager]::History.RemoveGroup('bar', $app)
  if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" } else { Stop-Process -Id $bar.Id -Force }
  Start-Sleep 1
}
