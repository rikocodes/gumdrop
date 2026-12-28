# Checks the volume mixer on a second bar, by messages only: this script plays silence, and the bar has to list it, set it and mute it, and show what others change. Half a minute. Made for the sandbox, where no other app has sound.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
Add-Type @'
using System; using System.Runtime.InteropServices;
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Devices {}
[ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDevices { void All(int flow, int state, out ICount a); void Default(int flow, int role, out IDevice d); }
[ComImport, Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ICount { void Count(out int n); }
[ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDevice { void Activate(ref Guid id, int ctx, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object v); }
[ComImport, Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IManager { void A(); void B(); void Sessions(out ISessions s); }
[ComImport, Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ISessions { void Count(out int n); void Get(int i, [MarshalAs(UnmanagedType.IUnknown)] out object s); }
[ComImport, Guid("BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ISession { void A(); void B(); void C(); void D(); void E(); void F(); void G(); void H(); void I(); void J(); void K(); void Process(out int pid); }
[ComImport, Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] public interface ISimple { void Set(float v, IntPtr c); void Get(out float v); void SetMute(int m, IntPtr c); void GetMute(out int m); }
public class M {
  public static int Outputs() { ICount a; int n; ((IDevices)new Devices()).All(0, 1, out a); a.Count(out n); return n; }
  public static ISimple Of(int pid) {
    IDevice d; object o; ISessions all; int n, p; var id = typeof(IManager).GUID; ((IDevices)new Devices()).Default(0, 1, out d); d.Activate(ref id, 23, IntPtr.Zero, out o); ((IManager)o).Sessions(out all); all.Count(out n);
    for (int i = 0; i < n; i++) { all.Get(i, out o); ((ISession)o).Process(out p); if (p == pid) return (ISimple)o; } return null;
  }
  public static int Level(int pid) { float f; Of(pid).Get(out f); return (int)Math.Round(f * 100); }
  public static int Muted(int pid) { int m; Of(pid).GetMute(out m); return m; }
  public static void Set(int pid, float v) { Of(pid).Set(v, IntPtr.Zero); }
}
'@
function Say($what, $ok) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
function Spent { $c = (Get-Process -Id $bar.Id).CPU; Pump 4000; [int](((Get-Process -Id $bar.Id).CPU - $c) * 1000) }
function Down($h, $x, $y) { $p = At $h $x $y; [N]::Send($h, 0x201, 1, $p[0], $p[1]); Pump 60 }
function Up($h, $x, $y) { $p = At $h $x $y; [N]::Send($h, 0x202, 0, $p[0], $p[1]); Pump 400 }
# Two seconds of silence, over and over.
$wav = "$box\silence.wav"; $w = New-Object IO.BinaryWriter ([IO.File]::Create($wav)); $size = 32000
$w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36 + $size)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1); $w.Write([int]8000); $w.Write([int]16000); $w.Write([int16]2); $w.Write([int16]16); $w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write([int]$size); $w.Write((New-Object byte[] $size)); $w.Close()
$play = New-Object System.Media.SoundPlayer $wav
try {
  Settings @{ edge = 'top'; brought = $true; apps = $Own }; $play.PlayLooping(); Pump 800; [M]::Set($PID, 0.8); Start-Bar
  $clock = Island 'Clock' $b; $A = [System.Windows.Automation.AutomationElement]
  ($A::FromHandle($clock).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -eq 'Quick controls' }).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 1000
  $panel = [N]::Of($bar.Id, 'BarPanel', '')[0]; Shot 'mixer-main' $panel
  Click $panel 301 $(if (Get-CimInstance Win32_Battery) { 286 } else { 222 }); Pump 1500; Shot 'mixer' $panel
  $top = 54 + 50 * [M]::Outputs() + 30; $y = $top + 35; $x = { param($v) 64 + 238 * $v }
  Say "outputs: $([M]::Outputs()), the page has room for apps: $(([N]::Rect($panel).B - [N]::Rect($panel).T) * 96 / [N]::GetDpiForWindow($panel)) high" ((([N]::Rect($panel).B - [N]::Rect($panel).T) * 96 / [N]::GetDpiForWindow($panel)) -ge $top + 50)
  # A drag that wanders off the line, and off the panel.
  Down $panel (& $x 0.8) $y; Move-To $panel (& $x 0.5) $y; Move-To $panel (& $x 0.3) ($y + 90); Pump 300; $l = [M]::Level($PID); Say "level during a drag: $l" ([math]::Abs($l - 30) -le 1)
  Up $panel (& $x 0.3) ($y + 90); Shot 'mixer-30' $panel; $l = [M]::Level($PID); Say "and after it: $l" ([math]::Abs($l - 30) -le 1)
  Click $panel 34 ($top + 25); Say 'its icon mutes it' ([M]::Muted($PID) -eq 1); Pump 400; Shot 'mixer-muted' $panel
  Click $panel 34 ($top + 25); Say "and back, still at $([M]::Level($PID))" ([M]::Muted($PID) -eq 0 -and [math]::Abs([M]::Level($PID) - 30) -le 1)
  Click $panel 150 ($top + 12); Say 'a click on the name changes nothing' ([math]::Abs([M]::Level($PID) - 30) -le 1)
  # Released here without a press here, as after a double click on the arrow.
  Up $panel (& $x 1) $y; Say 'nor does letting go on the line' ([math]::Abs([M]::Level($PID) - 30) -le 1)
  Leave $panel; [M]::Set($PID, 0.65); Pump 2200; Shot 'mixer-65-from-outside' $panel; 'look at the picture: 65%'
  $c = Spent; Say "processor while the page is open: $c ms in 4 s" ($c -lt 80)
  Tap $panel 27; Pump 500; Tap $panel 27; Pump 800; Say 'escape goes back and closes' (-not [N]::IsWindowVisible($panel))
  $c = Spent; Say "processor once it is closed: $c ms in 4 s" ($c -lt 40)
  if ($bar.HasExited) { "FAIL bar closed, code $($bar.ExitCode)" }
} finally { $play.Stop(); Stop-Bar; Remove-Item -Recurse $box }
