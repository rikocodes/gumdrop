# Clicks through the Wi-Fi and sound output lists. It never joins a network or turns Wi-Fi off. Sound moves to another output for a second and back.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes, WindowsBase
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Devices {}
[ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDevices { void All(int flow, int state, out ICount a); void Default(int flow, int role, out IDevice d); }
[ComImport, Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ICount { void Count(out int n); }
[ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDevice { void Activate(ref Guid id, int ctx, IntPtr p, out IVolume v); void Skip(); void GetId([MarshalAs(UnmanagedType.LPWStr)] out string s); }
[ComImport, Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] public interface IVolume { void A(); void B(); void C(); void D(); void Set(float v, IntPtr c); void E(); void Get(out float v); void F(); void G(); void H(); void I(); void SetMute(int m, IntPtr c); void GetMute(out int m); }
public class Q {
  public static int Outputs() { ICount a; int n; ((IDevices)new Devices()).All(0, 1, out a); a.Count(out n); return n; }
  public static string Output(int role) { IDevice d; string s; ((IDevices)new Devices()).Default(0, role, out d); d.GetId(out s); return s; }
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
function Size($h) { $r = [Q]::Rect($h); [int](($r.B - $r.T) * 96 / [Q]::GetDpiForWindow($h)) }
function Key($v) { [Q]::keybd_event($v, 0, 0, [UIntPtr]::Zero); [Q]::keybd_event($v, 0, 2, [UIntPtr]::Zero); Pump 450 }
New-Item -ItemType Directory -Force $Out | Out-Null
if (Get-Process gumdrop, bar -ErrorAction SilentlyContinue) { 'a bar is already running, not touching it'; exit 1 }
$mouse = [System.Windows.Forms.Cursor]::Position; $was = [Q]::Output(1); $calls = [Q]::Output(2)
$bar = Start-Process $Exe -PassThru
try {
  Pump 3000; $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $clock = [Q]::Find('BarIsland', 'Clock', $b.Left, $b.Right)
  # By name, since the language label can come first.
  $A = [System.Windows.Automation.AutomationElement]; ($A::FromHandle($clock).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -eq 'Quick controls' }).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 1000
  $panel = [Q]::Find('BarPanel', 'Quick controls', -99999, 99999); $main = Size $panel; Shot 'lists-main' $panel
  # A double click must open the list and join nothing.
  $net = Get-NetConnectionProfile | Where-Object InterfaceAlias -match 'Wi-?Fi' | Select-Object -ExpandProperty Name
  Point-At $panel 80 40; [Q]::Mouse(2, 0); [Q]::Mouse(4, 0); [Q]::Mouse(2, 0); [Q]::Mouse(4, 0); Pump 700
  "Wi-Fi list opened: $((Size $panel) -ne $main), panel $main then $(Size $panel) high"; Pump 5000; Shot 'lists-wifi' $panel
  Point-At $panel 160 200; for ($i = 0; $i -lt 3; $i++) { [Q]::Mouse(0x800, -120); Pump 60 }; Pump 500; Shot 'lists-scrolled' $panel
  Key 27; "escape goes back: $((Size $panel) -eq $main -and [Q]::IsWindowVisible($panel))"
  Point-At $panel 301 $(if (Get-CimInstance Win32_Battery) { 222 } else { 158 }); Click; Pump 400; Shot 'lists-sound' $panel; $n = [Q]::Outputs(); "outputs listed: $n"
  # From the last row to the first, until the sound is somewhere else, and then back.
  for ($i = $n - 1; $i -ge 0 -and [Q]::Output(1) -eq $was; $i--) { Point-At $panel 120 (54 + 50 * $i + 25); Click; Pump 500 }
  "sound moved: $([Q]::Output(1) -ne $was), calls moved with it: $([Q]::Output(2) -eq [Q]::Output(1))"; Shot 'lists-sound-moved' $panel
  for ($i = 0; $i -lt $n -and [Q]::Output(1) -ne $was; $i++) { Point-At $panel 120 (54 + 50 * $i + 25); Click; Pump 500 }
  "sound is back: $([Q]::Output(1) -eq $was), calls too: $([Q]::Output(2) -eq $calls)"
  Point-At $panel 26 28; Click; "arrow goes back: $((Size $panel) -eq $main)"
  Key 27; "escape closes: $(-not [Q]::IsWindowVisible($panel))"
  "still on the same Wi-Fi: $($net -eq (Get-NetConnectionProfile | Where-Object InterfaceAlias -match 'Wi-?Fi' | Select-Object -ExpandProperty Name))"
  [System.Windows.Forms.Cursor]::Position = $mouse; Pump 2000
  $bar.Refresh(); $c = $bar.TotalProcessorTime.TotalMilliseconds; Pump 8000; $bar.Refresh()
  "idle: $([int]($bar.TotalProcessorTime.TotalMilliseconds - $c)) ms in 8 s, private memory $([math]::Round($bar.PrivateMemorySize64 / 1MB, 1)) MB"
} finally {
  [System.Windows.Forms.Cursor]::Position = $mouse
  if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" } else { Stop-Process -Id $bar.Id -Force }
  Start-Sleep 1
}
