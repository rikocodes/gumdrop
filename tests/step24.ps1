# Checks app folders, the pop-ups for volume and Caps Lock, an event during Focus, and hiding only while a window is maximised. It uses the real mouse and keys and is the only bar, so run it through sandbox.ps1. Up to three minutes.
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
# Four programs of our own, each with one window.
$code = 'using System.Windows.Forms;class P{static void Main(){Application.Run(new Form{Text="NAME window",Width=300,Height=200});}}'
$pins = foreach ($n in 'One', 'Two', 'Three', 'Four') { Add-Type -TypeDefinition $code.Replace('NAME', $n).Replace('class P', "class $n") -ReferencedAssemblies System.Windows.Forms -OutputAssembly "$box\$n.exe" -OutputType WindowsApplication; @{ app = "|$box\$n.exe"; name = $n } }
function Folders { (Saved).apps | ForEach-Object { "$($_.name)$([int]$_.folder)" } }
$back = New-Object System.Windows.Forms.Form -Property @{ Text = 'Big window'; StartPosition = 'Manual'; Left = 100; Top = 80; Width = 500; Height = 300; BackColor = [System.Drawing.Color]::SlateGray }
try {
  Settings @{ brought = $true; apps = $pins; options = @() }; Start-Bar; Away
  Context $apps ($First + 44); Area 'menu' 0 ($b.Height - 420) 700 420; [System.Windows.Forms.SendKeys]::SendWait('p'); Pump 400; Area 'menu-with' 0 ($b.Height - 420) 700 420; [K]::Tap(13); Pump 800
  Say "two apps in a folder: $(Folders)" ("$(Folders)" -eq 'One1 Two1 Three0 Four0')
  Context $apps ($First + 44); [System.Windows.Forms.SendKeys]::SendWait('p'); Pump 400; [K]::Tap(13); Pump 800
  Say "a third joins: $(Folders)" ("$(Folders)" -eq 'One1 Two1 Three1 Four0'); Away; Shot 'folder' $apps 10
  Point $apps $First 22; Pump 500; Say "the pill names them: $(Says)" ((Says) -eq 'One, Two, Three'); Shot 'folder-hover' $pill 10
  $panel = [N]::Of($bar.Id, 'BarPanel', '')[0]
  Press $apps $First 22; Shot 'folder-open' $panel 20; Say 'a click opens the list' ([N]::IsWindowVisible($panel))
  Press $apps $First 22; Say 'a second click closes it' (-not [N]::IsWindowVisible($panel))
  Press $apps $First 22; Press $panel 120 (54 + 75); Pump 1500; Say 'its second row starts Two' ([bool](Get-Process Two -EA 0)); Away; Shot 'folder-running' $apps 10
  Say "still one place: $((Parts $apps) -join ' | ')" (@((Parts $apps) -like '*Two*').Count -eq 1)
  Point $apps $First 22; Pump 900; $peek = [N]::Of($bar.Id, 'BarPeek', '')[0]; Say 'its window has a preview' ([N]::IsWindowVisible($peek)); Away; Pump 500
  # Carries the folder past Four.
  Point $apps $First 22; [K]::Mouse(2); Pump 80; foreach ($x in 10, 25, 40, 50) { Point $apps ($First + $x) 22 }; [K]::Mouse(4); Pump 800; Say "moved as a whole: $(Folders)" ("$(Folders)" -eq 'Four0 One1 Two1 Three1')
  Context $apps ($First + 44); Area 'menu-folder' 0 ($b.Height - 300) 700 300; [System.Windows.Forms.SendKeys]::SendWait('t'); Pump 400; [K]::Tap(13); Pump 800; Say "One taken out: $(Folders)" ("$(Folders)" -eq 'Four0 One0 Two1 Three1')
  Context $apps ($First + 88); [System.Windows.Forms.SendKeys]::SendWait('r'); Pump 800; Say "folder removed: $(Folders)" ("$(Folders)" -eq 'Four0 One0 Two0 Three0'); Away; Shot 'folder-gone' $apps 10
  Get-Process Two -EA 0 | Stop-Process; Pump 700

  [K]::Tap(0xAE); [K]::Tap(0xAE); Pump 500; Say "volume key: $(Says)" ((Says) -like 'Volume *%'); Shot 'volume' $pill 10; Area 'volume-screen' ($b.Width / 2 - 350) ($b.Height - 260) 700 260
  [K]::Tap(0xAD); Pump 500; Say "mute key: $(Says)" ((Says) -eq 'Muted'); Shot 'muted' $pill 10; [K]::Tap(0xAD); Pump 500; Say "again: $(Says)" ((Says) -like 'Volume *%')
  Pump 2300; Say "gone after a moment: $(Says)" ((Says) -notlike 'Volume*')
  $was = [Console]::CapsLock
  foreach ($i in 1, 2) { [K]::Tap(0x14); Pump 500; $on = [System.Windows.Forms.Control]::IsKeyLocked('CapsLock'); Say "caps lock key ($on): $(Says)" ((Says) -eq "Caps Lock is $(if ($on) { 'on' } else { 'off' })"); Shot "caps-$on" $pill 10 }
  Say 'both ways were seen' ([Console]::CapsLock -eq $was); Pump 2000

  # An event whose half hour is reached while Focus runs.
  Stop-Bar; $at = (Get-Date).AddSeconds(35).AddMinutes(31); Settings @{ brought = $true; apps = $pins; options = @(); events = @(@{ title = 'Dentist'; at = $at.ToString('yyyy-MM-dd HH:mm') }) }; Start-Bar; Away
  Ask 'focus 25'; Say "focus: $(Says)" ((Says) -like '*Focus*'); Shot 'focus' $pill 10
  for ($i = 0; $i -lt 100 -and (Says) -notlike 'Dentist*'; $i++) { Pump 1000 }; Say "event during focus, after $i s: $(Says)" ((Says) -like 'Dentist*starts at*'); Shot 'event' $pill 10
  [K]::Tap(0x14); Pump 400; Say 'caps lock leaves it there' ((Says) -like 'Dentist*'); [K]::Tap(0x14)
  Stop-Bar

  Settings @{ brought = $true; apps = $pins; options = @('hide') }; Start-Bar; Ask 'gumdrop settings'; Pump 600
  $set = [N]::Of($bar.Id, 'BarSettings', '')[0]; $A = [System.Windows.Automation.AutomationElement]
  function Use($like) { $n = $A::FromHandle($set).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like $like } | Select-Object -First 1; if ($n) { $n.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 900 } else { "FAIL no $like" } }
  Use 'Bar, page*'; Shot 'settings' $set 10; Use '*while a window is maximised*'; Say "one way of hiding at a time: $((Saved).options)" ("$((Saved).options)" -eq 'maximised'); Shot 'settings-after' $set 10; [K]::Tap(27); Pump 500
  $script:apps = Island 'Apps' $b; $script:pill = Island 'Now' $b; $see = { [N]::IsWindowVisible((Island 'Apps' $b)) }
  $back.Show(); $back.Activate(); Away; Pump 2500; Say 'stays with an ordinary window' (& $see)
  $back.WindowState = 'Maximized'; Pump 2600; Say 'goes when it is maximised' (-not (& $see)); Say "it has the whole screen: $($back.Bounds)" ($back.Bounds.Bottom -ge $b.Height); Area 'maximised' 0 ($b.Height - 200) $b.Width 200
  [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($b.Width / 4), ($b.Height - 1); [K]::Mouse(1); Pump 900; Say 'comes at the edge' (& $see); Away; Pump 2500; Say 'and goes again' (-not (& $see))
  [K]::Tap(0xAE); Pump 700; Say "a pop-up brings it: $(Says)" ((& $see) -and (Says) -like 'Volume*'); Pump 4500; Say 'then it goes' (-not (& $see))
  $c = (Get-Process -Id $bar.Id).CPU; Pump 5000; "     processor while hidden: $([math]::Round(((Get-Process -Id $bar.Id).CPU - $c) / 5 * 100, 2))% of one core"
  $back.WindowState = 'Normal'; Pump 1300; Say 'comes back when it is not' (& $see)
  $back.WindowState = 'Maximized'; Pump 2600; $back.WindowState = 'Minimized'; Pump 1300; Say 'and when it is minimised' (& $see)
  if ($bar.HasExited) { "FAIL bar closed, code $($bar.ExitCode)" }
} finally { $back.Close(); Get-Process One, Two, Three, Four -EA 0 | Where-Object { $_.Path -like "$box*" } | Stop-Process; Stop-Bar; Pump 500; Remove-Item -Recurse $box -EA 0 }
