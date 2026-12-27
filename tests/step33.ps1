# Checks the offer to open a closed app again, the microphone button in the pill, and keeping the PC awake. It uses the real mouse and keys and is the only bar, so run it through sandbox.ps1 with -Mic. About a minute and a half.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
if ([N]::Of(0, 'BarControl', '').Count) { 'another bar is running, not touching it'; exit 1 }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
Add-Type 'using System;using System.Runtime.InteropServices;public class K{[DllImport("user32.dll")]static extern void keybd_event(byte k,byte s,uint f,UIntPtr e);[DllImport("user32.dll")]public static extern void mouse_event(uint f,int x,int y,int d,UIntPtr e);public static void Tap(byte k){keybd_event(k,0,0,UIntPtr.Zero);keybd_event(k,0,2,UIntPtr.Zero);}public static void With(byte m,byte k){keybd_event(m,0,0,UIntPtr.Zero);Tap(k);keybd_event(m,0,2,UIntPtr.Zero);}public static void Mouse(uint f){mouse_event(f,0,0,0,UIntPtr.Zero);}}'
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
function Say($what, $ok) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
function Point($h, $x, $y) { $r = [N]::Rect($h); $k = [N]::GetDpiForWindow($h) / 96; [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ([int]($r.L + $x * $k)), ([int]($r.T + $y * $k)); [K]::Mouse(1); Pump 150 }
function Press($h, $x, $y) { Point $h $x $y; [K]::Mouse(2); Pump 40; [K]::Mouse(4); Pump 500 }
function Away { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($b.Width / 2), 200; [K]::Mouse(1); Pump 700 }
function Says { [System.Windows.Automation.AutomationElement]::FromHandle($pill).FindFirst('Children', [System.Windows.Automation.Condition]::TrueCondition).Current.Name }
function Until($seconds, $test) { for ($i = 0; $i -lt $seconds * 5 -and -not (& $test); $i++) { Pump 200 }; [bool](& $test) }
function Ask($t) { [K]::Tap(0x5B); Pump 700; [System.Windows.Forms.SendKeys]::SendWait($t); Pump 700; Area "ask-$($t -replace '\W')" ($b.Width / 2 - 340) ($b.Height - 560) 680 560; [K]::Tap(13); Pump 600 }
function Awake { [bool]((powercfg /requests) -match 'gumdrop\.exe') }
$code = 'using System.Windows.Forms;class NAME{static void Main(){MORE Application.Run(new Form{Text="NAME window",Width=300,Height=200});}}'
foreach ($n in 'One', 'Twin') { Add-Type -TypeDefinition $code.Replace('NAME', $n).Replace('MORE', $(if ($n -eq 'Twin') { 'new Form{Text="Twin second",Width=300,Height=200}.Show();' })) -ReferencedAssemblies System.Windows.Forms -OutputAssembly "$box\$n.exe" -OutputType WindowsApplication }
$pins = foreach ($n in 'One', 'Twin') { @{ app = "|$box\$n.exe"; name = $n } }
Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class T{delegate bool E(IntPtr h,IntPtr l);[DllImport("user32.dll")]static extern bool EnumWindows(E f,IntPtr l);[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetWindowTextW(IntPtr h,StringBuilder s,int n);public static IntPtr Find(string t){IntPtr r=IntPtr.Zero;EnumWindows((h,l)=>{var s=new StringBuilder(99);GetWindowTextW(h,s,99);if(s.ToString()==t)r=h;return true;},IntPtr.Zero);return r;}}'
function Shut($title) { [N]::Send([T]::Find($title), 0x10, 0, 0, 0) }
$store = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore'
function In-Use($on) { $k = "$store\microphone\NonPackaged\$("$box\One.exe".Replace('\', '#'))"; if (-not (Test-Path $k)) { New-Item $k -Force | Out-Null }; $now = (Get-Date).ToFileTime(); if ($on) { New-ItemProperty $k LastUsedTimeStart -PropertyType QWord -Value $now -Force | Out-Null }; New-ItemProperty $k LastUsedTimeStop -PropertyType QWord -Value $(if ($on) { 0 } else { $now }) -Force | Out-Null }
$offer = '* closed*Click to reopen*'
try {
  Settings @{ brought = $true; apps = $pins; options = @() }; $script:bar = Start-Process $Exe -PassThru; Pump 2500; $script:pill = Island 'Now' $b; Away
  Start-Process "$box\One.exe"; Start-Process "$box\Twin.exe"; Pump 6500
  Shut 'One window'; Say "closed: $(Says)" (Until 3 { (Says) -like 'One closed*Click to reopen' }); Pump 400; Shot 'closed' $pill 10
  Press $pill 60 22; Say 'a click opens it again' (Until 6 { [T]::Find('One window') -ne [IntPtr]::Zero }); Away; Say "and the pill is done: $(Says)" ((Says) -notlike $offer)
  Shut 'One window'; Pump 1500; Say "closed within five seconds, no offer: $(Says)" ((Says) -notlike $offer)
  Shut 'Twin second'; Pump 1500; Say "another window of it is open, no offer: $(Says)" ((Says) -notlike $offer)
  Shut 'Twin window'; Say "the last one: $(Says)" (Until 3 { (Says) -like 'Twin closed*' }); Point $pill 60 22; Pump 6500; Say 'stays under the mouse' ((Says) -like 'Twin closed*'); Away; Say 'then it goes' (Until 7 { (Says) -notlike $offer })
  $one = Start-Process "$box\One.exe" -PassThru; Pump 6500; [void][N]::ShowWindow([T]::Find('One window'), 0); Pump 1500; Say "only hidden, no offer: $(Says)" ((Says) -notlike $offer); [void][N]::ShowWindow([T]::Find('One window'), 5)

  Say "microphones here: $([Mics]::State())" ([Mics]::State() -eq 'open')
  In-Use $true; Say 'in use' (Until 4 { (Says) -like '*using the microphone' }); Pump 2500; Point $pill 60 22; Pump 1300; Shot 'mic-open' $pill 10
  Press $pill 190 81; Say "one click: $([Mics]::State())" ([Mics]::State() -eq 'muted'); Shot 'mic-muted' $pill 10; Away; Say "$(Says)" ((Says) -like '*Microphone muted'); Shot 'mic-rest' $pill 10
  In-Use $false; Pump 1000; Say "still shown after the call: $(Says)" ((Says) -like '*Microphone muted'); Point $pill 60 22; Pump 1300; Press $pill 190 81; Say "and back: $([Mics]::State())" ([Mics]::State() -eq 'open'); Away; Say "$(Says)" ((Says) -notlike '*Microphone*')
  [Mics]::Set($true); Pump 700; Say "muted elsewhere and not in use, no sign: $(Says)" ((Says) -notlike '*Microphone*'); In-Use $true; Say 'in use, the sign shows it' (Until 4 { (Says) -like '*Microphone muted' }); Pump 2500; Point $pill 60 22; Pump 1300; Press $pill 190 81; Say "the pill can undo that too: $([Mics]::State())" ([Mics]::State() -eq 'open'); Away; In-Use $false; Pump 500
  Ask 'mute the mic'; Say "from the search: $([Mics]::State())" ([Mics]::State() -eq 'muted'); Ask 'unmute'; Say "and back: $([Mics]::State())" ([Mics]::State() -eq 'open')

  Say 'the PC may sleep' (-not (Awake)); [K]::With(0x5B, 0x41); Pump 1200; $quick = [N]::Of($bar.Id, 'BarPanel', '')[0]
  Press $quick 193 104; Say 'awake for an hour' (Awake); Shot 'awake-hour' $quick 10; Say "$(Says)" ((Says) -like '*The PC stays awake')
  Press $quick 267 104; Say 'without a limit' (Awake); Shot 'awake' $quick 10; Press $quick 60 104; Say 'off again' (-not (Awake)); Press $quick 60 104; Say 'the tile alone turns it on' (Awake); [K]::Tap(27); Away; Shot 'awake-rest' $pill 10
  Ask 'keep awake'; Say 'off from the search' (-not (Awake)); Ask 'keep awake'; Say 'on from the search' (Awake); Stop-Bar; Say 'nothing keeps it awake once the bar is gone' (-not (Awake))
} finally { [Mics]::Set($false); Get-Process One, Twin -EA 0 | Where-Object { $_.Path -like "$box*" } | Stop-Process; Stop-Bar; Pump 500; Remove-Item -Recurse $box -EA 0 }
