# Checks the offer to open a closed app again, the microphone button in the pill, and keeping the PC awake. It uses the real mouse and keys and is the only bar, so run it through sandbox.ps1 with -Mic. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
Add-Type @'
using System; using System.Runtime.InteropServices;
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Enumerator { }
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IEnumerator { int EnumAudioEndpoints(int flow, int state, out IList all); }
[Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IList { int GetCount(out int n); int Item(int i, out IDevice d); }
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDevice { int Activate(ref Guid id, int ctx, IntPtr p, [MarshalAs(UnmanagedType.IUnknown)] out object o); }
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IVolume { int a(); int b(); int c(); int d(); int e(); int f(); int g(); int h(); int i(); int j(); int k(); int SetMute([MarshalAs(UnmanagedType.Bool)] bool on, IntPtr c); int GetMute([MarshalAs(UnmanagedType.Bool)] out bool on); }
public class Mics {
  static IVolume[] All() { IList l; ((IEnumerator)new Enumerator()).EnumAudioEndpoints(1, 1, out l); int n; l.GetCount(out n); var v = new IVolume[n]; for (int i = 0; i < n; i++) { IDevice d; l.Item(i, out d); object o; var g = typeof(IVolume).GUID; d.Activate(ref g, 23, IntPtr.Zero, out o); v[i] = (IVolume)o; } return v; }
  public static string State() { string s = ""; foreach (var m in All()) { bool on; m.GetMute(out on); s += on ? "muted " : "open "; } return s.Trim(); }
  public static void Set(bool on) { foreach (var m in All()) m.SetMute(on, IntPtr.Zero); }
}
'@
function Awake { [bool]((powercfg /requests) -match 'gumdrop\.exe') }
$pins = Programs 'One', 'Twin'
Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class T{delegate bool E(IntPtr h,IntPtr l);[DllImport("user32.dll")]static extern bool EnumWindows(E f,IntPtr l);[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetWindowTextW(IntPtr h,StringBuilder s,int n);public static IntPtr Find(string t){IntPtr r=IntPtr.Zero;EnumWindows((h,l)=>{var s=new StringBuilder(99);GetWindowTextW(h,s,99);if(s.ToString()==t)r=h;return true;},IntPtr.Zero);return r;}}'
function Shut($title) { [N]::Send([T]::Find($title), 0x10, 0, 0, 0) }
$store = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore'
function In-Use($on) { $k = "$store\microphone\NonPackaged\$("$box\One.exe".Replace('\', '#'))"; if (-not (Test-Path $k)) { New-Item $k -Force | Out-Null }; $now = (Get-Date).ToFileTime(); if ($on) { New-ItemProperty $k LastUsedTimeStart -PropertyType QWord -Value $now -Force | Out-Null }; New-ItemProperty $k LastUsedTimeStop -PropertyType QWord -Value $(if ($on) { 0 } else { $now }) -Force | Out-Null }
$offer = '* closed*Click to reopen*'
try {
  Settings @{ brought = $true; apps = $pins; options = @() }; Start-Bar; Away
  Start-Process "$box\One.exe"; Start-Process "$box\Twin.exe"; Pump 6500
  Shut 'One window'; Check { "closed: $(Says)" } { (Says) -like 'One closed*Click to reopen' } 3; Pump 400; Shot 'closed' $pill 10
  Press $pill 60 22; Check { 'a click opens it again' } { [T]::Find('One window') -ne [IntPtr]::Zero } 6; Away; Check { "and the pill is done: $(Says)" } { (Says) -notlike $offer }
  Shut 'One window'; Pump 1500; Say "closed within five seconds, no offer: $(Says)" ((Says) -notlike $offer)
  Shut 'Twin second'; Pump 1500; Say "another window of it is open, no offer: $(Says)" ((Says) -notlike $offer)
  Shut 'Twin window'; Check { "the last one: $(Says)" } { (Says) -like 'Twin closed*' } 3; Point $pill 60 22; Pump 6500; Check { 'stays under the mouse' } { (Says) -like 'Twin closed*' }; Away; Check { 'then it goes' } { (Says) -notlike $offer } 7
  $one = Start-Process "$box\One.exe" -PassThru; Pump 6500; [void][N]::ShowWindow([T]::Find('One window'), 0); Pump 1500; Say "only hidden, no offer: $(Says)" ((Says) -notlike $offer); [void][N]::ShowWindow([T]::Find('One window'), 5)

  Check { "microphones here: $([Mics]::State())" } { [Mics]::State() -eq 'open' }
  In-Use $true; Check { 'in use' } { (Says) -like '*using the microphone' } 4; Pump 2500; Open-Pill; Shot 'mic-open' $pill 10
  Press $pill 190 81; Check { "one click: $([Mics]::State())" } { [Mics]::State() -eq 'muted' }; Shot 'mic-muted' $pill 10; Away; Check { "$(Says)" } { (Says) -like '*Microphone muted' }; Shot 'mic-rest' $pill 10
  In-Use $false; Pump 1000; Say "still shown after the call: $(Says)" ((Says) -like '*Microphone muted'); Open-Pill; Press $pill 190 81; Check { "and back: $([Mics]::State())" } { [Mics]::State() -eq 'open' }; Away; Check { "$(Says)" } { (Says) -notlike '*Microphone*' }
  [Mics]::Set($true); Pump 700; Say "muted elsewhere and not in use, no sign: $(Says)" ((Says) -notlike '*Microphone*'); In-Use $true; Check { 'in use, the sign shows it' } { (Says) -like '*Microphone muted' } 4; Pump 2500; Open-Pill; Press $pill 190 81; Check { "the pill can undo that too: $([Mics]::State())" } { [Mics]::State() -eq 'open' }; Away; In-Use $false; Pump 500
  Ask 'mute the mic'; Check { "from the search: $([Mics]::State())" } { [Mics]::State() -eq 'muted' }; Ask 'unmute'; Check { "and back: $([Mics]::State())" } { [Mics]::State() -eq 'open' }

  Check { 'the PC may sleep' } { -not (Awake) }; [K]::With(0x5B, 0x41); Pump 1200; $quick = [N]::Of($bar.Id, 'BarPanel', '')[0]
  Press $quick 193 104; Check { 'awake for an hour' } { Awake }; Shot 'awake-hour' $quick 10; Check { "$(Says)" } { (Says) -like '*The PC stays awake' }
  Press $quick 267 104; Check { 'without a limit' } { Awake }; Shot 'awake' $quick 10; Press $quick 60 104; Check { 'off again' } { -not (Awake) }; Press $quick 60 104; Check { 'the tile alone turns it on' } { Awake }; [K]::Tap(27); Away; Shot 'awake-rest' $pill 10
  Ask 'keep awake'; Check { 'off from the search' } { -not (Awake) }; Ask 'keep awake'; Check { 'on from the search' } { Awake }; Stop-Bar; Check { 'nothing keeps it awake once the bar is gone' } { -not (Awake) }
} finally { [Mics]::Set($false); End-Test }
