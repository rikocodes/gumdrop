# Checks do not disturb, the stopwatch, notes, growing and own icons, browser profiles, screen time, the graphics card and AI limits, French, and saving all settings. It uses the real mouse and keys and is the only bar, so run it through sandbox.ps1. About two minutes.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
if ([N]::Of(0, 'BarControl', '').Count) { 'another bar is running, not touching it'; exit 1 }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
Add-Type 'using System;using System.Runtime.InteropServices;public class K{[DllImport("user32.dll")]static extern void keybd_event(byte k,byte s,uint f,UIntPtr e);[DllImport("user32.dll")]public static extern void mouse_event(uint f,int x,int y,int d,UIntPtr e);public static void Tap(byte k){keybd_event(k,0,0,UIntPtr.Zero);keybd_event(k,0,2,UIntPtr.Zero);}public static void Mouse(uint f){mouse_event(f,0,0,0,UIntPtr.Zero);}}'
function Say($what, $ok) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
function Start-Bar { $script:bar = Start-Process $Exe -PassThru; Pump 2500; $script:apps = Island 'Apps' $b; $script:pill = Island 'Now' $b }
function Point($h, $x, $y) { $r = [N]::Rect($h); $k = [N]::GetDpiForWindow($h) / 96; [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ([int]($r.L + $x * $k)), ([int]($r.T + $y * $k)); [K]::Mouse(1); Pump 150 }
function Press($h, $x, $y) { Point $h $x $y; [K]::Mouse(2); Pump 40; [K]::Mouse(4); Pump 700 }
function Away { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($b.Width / 2), 200; [K]::Mouse(1); Pump 400 }
function Context($h, $x) { Point $h $x 22; [K]::Mouse(8); Pump 40; [K]::Mouse(16); Pump 700 }
function Parts($h) { [System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } }
function Says { @(Parts $pill)[0] }
function Ask($t) { [K]::Tap(0x5B); Pump 700; [System.Windows.Forms.SendKeys]::SendWait($t); Pump 700; [K]::Tap(13); Pump 600 }
Add-Type -AssemblyName Microsoft.VisualBasic
function Until($seconds, $test) { for ($i = 0; $i -lt $seconds * 5 -and -not (& $test); $i++) { Pump 200 }; [bool](& $test) }
$code = 'using System.Windows.Forms;class P{static void Main(){Application.Run(new Form{Text="NAME window",Width=300,Height=200});}}'
$pins = foreach ($n in 'One', 'Two', 'Three') { Add-Type -TypeDefinition $code.Replace('NAME', $n).Replace('class P', "class $n") -ReferencedAssemblies System.Windows.Forms -OutputAssembly "$box\$n.exe" -OutputType WindowsApplication; @{ app = "|$box\$n.exe"; name = $n } }
function Agent { '{"hook_event_name":"Stop","cwd":"C:\\work"}' | & $Exe agent Robot | Out-Null; Pump 900 }
function Search-Shot($name) { Area $name ($b.Width / 2 - 340) ($b.Height - 560) 680 560 }
try {
  New-Item -ItemType Directory "$box\images" | Out-Null; $i = New-Object System.Drawing.Bitmap 64, 40; [System.Drawing.Graphics]::FromImage($i).Clear([System.Drawing.Color]::Tomato); $i.Save("$box\images\mine.png")
  $soon = [DateTimeOffset]::Now.ToUnixTimeSeconds() + 9000; [IO.File]::WriteAllText("$box\in.json", "{`"rate_limits`":{`"five_hour`":{`"used_percentage`":23.5,`"resets_at`":$soon},`"seven_day`":{`"used_percentage`":41,`"resets_at`":$soon}}}"); $line = cmd /c "type `"$box\in.json`" | `"$Exe`" agent limits"; Say "status line: $line" ("$line" -like '5h 24%*7d 41%'); Say 'kept for the bar' (Test-Path "$box\claude limits.json")
  Settings @{ brought = $true; apps = $pins; options = @('quiet', 'grow', 'time'); bar = @('graphics card', 'screen time', 'AI limits'); icons = @(@{ app = $pins[1].app; picture = 'mine.png' }) }; $one = Start-Process "$box\One.exe" -PassThru; Pump 800; Start-Bar; Away; $began = Get-Date
  Area 'bar' 0 ($b.Height - 70) $b.Width 70
  $before = Says; Agent; Say "quiet: $(Says)" ((Says) -eq $before); Point $pill 60 22; Pump 1300; Shot 'pill-quiet' $pill 10; Away; Pump 700
  Ask 'do not disturb'; Say "turned off: $((Saved).options -join ', ')" ((Saved).options -notcontains 'quiet'); Agent; Say "now it speaks: $(Says)" (Until 3 { (Says) -like 'Robot is done*' }); Pump 6500

  Ask 'stopwatch'; Pump 2300; Say "stopwatch: $(Says)" ((Says) -match '^0:0[1-5].*Stopwatch$'); Shot 'watch' $pill 10; Point $pill 60 22; Pump 1300; Shot 'watch-open' $pill 10; Away; Pump 500; Ask 'stop timer'; Say "ended: $(Says)" ((Says) -match '^Stopwatch.*0:0\d$'); Pump 3500

  Ask 'note buy bread'; Say "note: $(Get-Content "$box\notes.txt")" ((Get-Content "$box\notes.txt") -eq 'buy bread'); Ask 'note'; Pump 500; $pad = [N]::Of($bar.Id, 'BarNotes', ''); Say 'the notes open' ([bool]$pad)
  [System.Windows.Forms.SendKeys]::SendWait('and milk'); Pump 1100; Say "typed: $((Get-Content "$box\notes.txt") -join ' / ')" (((Get-Content "$box\notes.txt") -join '/') -eq 'buy bread/and milk'); Shot 'notes' $pad[0] 6; Ask 'note eggs'; Say 'added while open' ((Get-Content "$box\notes.txt")[-1] -eq 'eggs'); [N]::Send($pad[0], 0x10, 0, 0, 0); Pump 500; Say 'closed' (-not [N]::Of($bar.Id, 'BarNotes', ''))

  Point $apps ($First + 44) 22; Pump 600; Shot 'grow' $apps 20; Context $apps ($First + 44); Area 'menu-icon' 0 ($b.Height - 400) 700 400; [K]::Tap(27); Pump 400; Away

  $edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
  if (Test-Path $edge) {
    foreach ($p in 'Default', 'Profile 1') { Start-Process $edge "--no-first-run --profile-directory=`"$p`" about:blank"; Pump 7000 }
    Away; "     $((Parts $apps) -join ' | ')"; Area 'edge' 0 0 $b.Width $b.Height
    Get-Process msedge -EA 0 | ForEach-Object { [void]$_.CloseMainWindow() }; Pump 5000; Stop-Bar; Get-Process msedge -EA 0 | Stop-Process -Force -EA 0; Pump 1000; $s = Saved; $s.apps = @($pins[0], @{ app = "MSEdge|$edge"; name = 'Edge' }); Settings $s; Start-Bar; Away
    Context $apps ($First + 44); [System.Windows.Forms.SendKeys]::SendWait('b'); Pump 400; Area 'menu-edge' 0 ($b.Height - 400) 700 400
    [K]::Tap(27); [K]::Tap(27); Pump 400; $s = Saved; $s.apps = @($s.apps[0..1]) + @{ app = "MSEdge.UserData.Profile1|$edge"; name = 'Edge 2' }; Stop-Bar; Settings $s; Start-Bar; Away; $n = @(Parts $apps).Count; Shot 'edge-pins' $apps 10
    Press $apps ($First + 88) 22; Pump 6000; Away; Say "a click on the second profile opens it in its own button: $((Parts $apps) -join ' | ')" (@(Parts $apps).Count -eq $n); $l = (Get-CimInstance Win32_Process -Filter "name='msedge.exe'" | Select-Object -First 1).CommandLine; "     $l"; Shot 'edge-open' $apps 10
    Get-Process msedge -EA 0 | Stop-Process -Force -EA 0; Pump 800
  } else { 'no Edge here' }

  Stop-Process $one; $one = Start-Process "$box\One.exe" -PassThru; Pump 1000; Away; for ($i = 0; $i -lt 66; $i++) { [K]::Mouse(1); Pump 1000 }; [K]::Tap(0x5B); Pump 700; [System.Windows.Forms.SendKeys]::SendWait('screen time'); Pump 900; Search-Shot 'time'; [K]::Tap(27); Pump 400; Area 'bar-later' 0 ($b.Height - 70) $b.Width 70

  Ask 'gumdrop settings'; Pump 500; $set = [N]::Of($bar.Id, 'BarSettings', '')[0]; Click $set 330 30; foreach ($x in 1..20) { [K]::mouse_event(0x800, 0, 0, -120, [UIntPtr]::Zero); $p = [N]::Rect($set); [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point (($p.L + $p.R) / 2), (($p.T + $p.B) / 2); Pump 40 }; Pump 500; Shot 'settings' $set 6
  $zip = "$env:TEMP\copy.zip"; Click $set 245 408; Pump 2500; Area 'save-as' 0 0 $b.Width $b.Height; [System.Windows.Forms.SendKeys]::SendWait("$zip{ENTER}"); Say 'all settings saved to a file' (Until 6 { Test-Path $zip }); Pump 600
  Ask 'note gone after restoring'; $s = Saved; Ask 'do not disturb'; Say 'changed since' ((Saved).options -contains 'quiet'); Ask 'gumdrop settings'; Pump 500; $set = [N]::Of($bar.Id, 'BarSettings', '')[0]; Shot 'settings-again' $set 6
  if (-not (Test-Path $zip)) { 'no file to restore' } else { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point (($p.L + $p.R) / 2), (($p.T + $p.B) / 2); foreach ($x in 1..20) { [K]::mouse_event(0x800, 0, 0, -120, [UIntPtr]::Zero); Pump 40 }; Pump 500; Click $set 391 408; Pump 2500; [System.Windows.Forms.SendKeys]::SendWait("$zip{ENTER}"); Say 'and restored' (Until 6 { (Saved).options -notcontains 'quiet' }); Say "with the notes: $((Get-Content "$box\notes.txt")[-1])" ((Get-Content "$box\notes.txt")[-1] -eq 'eggs'); Say 'the old state is kept' (Test-Path "$box\before restore.zip"); Remove-Item $zip }
  Stop-Bar; $s = Saved; $s | Add-Member language 'fr' -Force; Settings $s; Start-Bar; $pill = [N]::Of($bar.Id, 'BarIsland', '') | Sort-Object { [N]::Rect($_).L } | Select-Object -Skip 1 -First 1; Away; Ask ('chronom' + [char]0xE8 + 'tre'); Pump 1200; Say "French: $(Says)" ((Says) -like '*Chronom*'); [K]::Tap(0x5B); Pump 700; [System.Windows.Forms.SendKeys]::SendWait('{?}'); Pump 700; Search-Shot 'help-fr'; [K]::Tap(27)
  if ($bar.HasExited) { "FAIL bar closed, code $($bar.ExitCode)" }
} finally { Get-Process One, Two, Three -EA 0 | Where-Object { $_.Path -like "$box*" } | Stop-Process; Stop-Bar; Pump 500; Remove-Item -Recurse $box -EA 0 }
