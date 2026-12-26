# Checks notifications, the clock, tray icons that stay in the bar, the quick controls and the start panel. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
Add-Type -ReferencedAssemblies System.Windows.Forms @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Windows.Forms;
public class Ear : NativeWindow { public List<int> Heard = new List<int>(); public Ear() { CreateHandle(new CreateParams()); } protected override void WndProc(ref Message m) { if (m.Msg == 1025) Heard.Add((int)m.LParam & 0xFFFF); base.WndProc(ref m); } }
public static class Say {
  [StructLayout(LayoutKind.Sequential)] struct D { public IntPtr What; public int Size; public IntPtr Data; }
  [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, ref D d);
  [DllImport("user32.dll")] public static extern IntPtr LoadIconW(IntPtr i, IntPtr n);
  public static void Data(IntPtr h, long what, byte[] b) { var p = Marshal.AllocHGlobal(b.Length); Marshal.Copy(b, 0, p, b.Length); var d = new D { What = (IntPtr)what, Size = b.Length, Data = p }; SendMessageW(h, 0x4A, IntPtr.Zero, ref d); Marshal.FreeHGlobal(p); }
}
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IVol { int a(); int b(); int c(); int SetDb(float f, IntPtr g); int Set(float f, IntPtr g); int GetDb(out float f); int Get(out float f); int d(); int e(); int f(); int g(); int SetMute(bool m, IntPtr g); int GetMute(out bool m); }
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDev { int Activate(ref Guid id, int ctx, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o); }
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IEnum { int a(); int Default(int flow, int role, out IDev d); }
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Enumer { }
public static class Vol {
  static IVol V() { IDev d; ((IEnum)new Enumer()).Default(0, 1, out d); var id = typeof(IVol).GUID; object o; d.Activate(ref id, 23, IntPtr.Zero, out o); return (IVol)o; }
  public static float Get() { float f; V().Get(out f); return f; } public static bool Muted() { bool m; V().GetMute(out m); return m; }
  public static void Put(float f, bool m) { var v = V(); v.Set(f, IntPtr.Zero); v.SetMute(m, IntPtr.Zero); }
}
'@
$A = [System.Windows.Automation.AutomationElement]; $volume = [Vol]::Get(); $muted = [Vol]::Muted(); $ear = New-Object Ear
function Key($what) { [void][N]::PostMessageW($hub, 0x8003, [IntPtr]$what, [IntPtr]0); Pump 800 }
function Tell($title, $body) { [Say]::Data($hub, 0, [Text.Encoding]::Unicode.GetBytes("$title`n$body")); Pump 120 }
function Named($h, $like) { $A::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like $like } | Select-Object -First 1 }
# The middle of a named button, in units inside its island.
function Middle-Of($h, $like) { $r = (Named $h $like).Current.BoundingRectangle; $o = [N]::Rect($h); $k = [N]::GetDpiForWindow($h) / 96; @((($r.X + $r.Width / 2 - $o.L) / $k), (($r.Y + $r.Height / 2 - $o.T) / $k)) }
function Tall($h) { $r = [N]::Rect($h); [math]::Round(($r.B - $r.T) * 96 / [N]::GetDpiForWindow($h)) }
function Wide($h) { $r = [N]::Rect($h); [math]::Round(($r.R - $r.L) * 96 / [N]::GetDpiForWindow($h)) }
function Add-Icon { $d = New-Object byte[] 964; foreach ($v in @(0, 0x34753423), @(4, 0), @(12, [int]$ear.Handle), @(16, 5), @(20, 7), @(24, 1025), @(28, [int][Say]::LoadIconW([IntPtr]::Zero, [IntPtr]32516))) { [BitConverter]::GetBytes([int]$v[1]).CopyTo($d, $v[0]) }; [Text.Encoding]::Unicode.GetBytes('Test icon').CopyTo($d, 32); [Say]::Data($hub, 1, $d); Pump 500 }
function Look { $script:hub = [N]::Of($bar.Id, 'BarBeside', '')[0]; $s = [System.Windows.Forms.Screen]::FromPoint([System.Windows.Forms.Cursor]::Position).Bounds; $script:pill = Island 'Now' $s; $script:clock = Island 'Clock' $s }
try {
  Settings @{ edge = 'bottom'; brought = $true; apps = $Own; tray = @('powershell.exe') }; Start-Bar; Look
  Shot 'clock-plain' $clock 6; Add-Icon; Pump 600; Shot 'clock-tray' $clock 6
  $m = Middle-Of $clock 'Test icon'; Click $clock $m[0] $m[1]; "tray icon in the bar hears a click: $($ear.Heard -contains 0x202)"; Pump 400; Shot 'tray-name' $pill 6
  Right $clock $m[0] $m[1]; "and a right click: $($ear.Heard -contains 0x205)"; Leave $clock
  # Notifications: the list, taking one away, taking all away.
  1..3 | ForEach-Object { Tell "Sender $_" "Message number $_, for a test" }; Pump 500; Key 14; Pump 700; Shot 'notes' $pill 6; $h3 = Tall $pill
  # Counted from the end, because a song above the list moves it. A song that starts or ends spoils one round, never all three.
  $less = foreach ($i in 1..3) { $h = Tall $pill; Move-To $pill 100 ($h - 66); Pump 300; Shot 'notes-over' $pill 6; Click $pill 346 ($h - 66); Pump 700; $h - (Tall $pill) }; "each one taken away makes it shorter by: $less"
  Click $pill 190 ((Tall $pill) - 31); Pump 700; Shot 'notes-none' $pill 6; Key 14
  # The wheel on the signs next to the clock.
  $m = Middle-Of $clock 'Quick controls'; Move-To $clock $m[0] $m[1]; [N]::Send($clock, 0x20A, 7864320, 0, 0); Pump 500; $up = [Vol]::Get(); Shot 'volume' $pill 6
  [N]::Send($clock, 0x20A, -7864320, 0, 0); Pump 400; "wheel: $([math]::Round($volume * 100)) up to $([math]::Round($up * 100)) down to $([math]::Round([Vol]::Get() * 100))"; Leave $clock
  $quick = [N]::Of($bar.Id, 'BarPanel', '')[0]; Key 13; Pump 500; Shot 'quick' $quick
  if ([N]::Of(0, 'ApplicationFrameWindow', 'Settings').Count) { 'Settings is open already, so its pages are left alone' } else {
    Click $quick 124 97; Pump 2500; $w = [N]::Of(0, 'ApplicationFrameWindow', 'Settings') | Select-Object -First 1; "Night light opens Settings: $([bool]$w)"; if ($w) { [void][N]::PostMessageW($w, 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Pump 500 }
  }
  # The start panel. A bar under test does nothing for sign out, restart and the like.
  $find = [N]::Of($bar.Id, 'BarSearch', '')[0]; $apps = Island 'Apps' ([System.Windows.Forms.Screen]::FromPoint([System.Windows.Forms.Cursor]::Position).Bounds)
  (Named $apps 'Start').GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 900; Shot 'start' $find
  Click $find 486 164; Pump 400; Shot 'start-sure' $find; "Sign out asks again: $([N]::IsWindowVisible($find))"
  $t = Tall $find; Click $find 180 164; Pump 900; "Recent files opens a list: $((Tall $find) -gt $t)"; Tap $find 27; Stop-Bar
  # The clock with seconds and the Windows format, at the bottom and at the side.
  foreach ($e in 'bottom', 'left') {
    Settings @{ edge = $e; brought = $true; apps = $Own; tray = @('powershell.exe'); options = @('seconds', 'region') }; Start-Bar; Look; Add-Icon; Pump 1200
    $a1 = Wide $clock; Shot "clock-$e" $clock 6; Pump 1100; "$e, holds still: $($a1 -eq (Wide $clock))"; Shot "clock-$e-2" $clock 6; Shot "date-$e" $pill 6
    $c = (Get-Process -Id $bar.Id).CPU; Pump 3000; "$e, processor with seconds: $([math]::Round(((Get-Process -Id $bar.Id).CPU - $c) / 3 * 100, 1))% of one core"
    if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" }; Stop-Bar
  }
} finally { Stop-Bar; [Vol]::Put($volume, $muted); Remove-Item -Recurse $box }
