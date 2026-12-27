# Checks the pill's date after changing the language, dropping files on the Recycle Bin, the volume keys, and the menu of a bar that hides. It uses the real mouse and keys and is the only bar, so run it through sandbox.ps1. About a minute.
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
$from = 'using System;using System.IO;using System.Windows.Forms;using System.Collections.Specialized;class From{[STAThread]static void Main(string[] a){var f=new Form{Text="From",StartPosition=FormStartPosition.Manual,Left=300,Top=200,Width=300,Height=200,TopMost=true};f.MouseDown+=(s,e)=>{var c=new StringCollection();c.Add(a[0]);var d=new DataObject();d.SetFileDropList(c);var r=f.DoDragDrop(d,DragDropEffects.Copy|DragDropEffects.Move|DragDropEffects.Link);File.WriteAllText(a[0]+".result",r.ToString());};Application.Run(f);}}'
Add-Type -TypeDefinition $from -ReferencedAssemblies System.Windows.Forms, System -OutputAssembly "$box\From.exe" -OutputType WindowsApplication
# Takes the file from the window to a place in an island, with the real mouse, and lets go there.
function Carry($file, $h, $x, $shot) {
  Set-Content $file 'test'; $p = Start-Process "$box\From.exe" "`"$file`"" -PassThru; Pump 1200
  [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point 450, 320; Pump 200; [K]::Mouse(2); Pump 200
  foreach ($i in 1..6) { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point (450 + 6 * $i), (320 + 6 * $i); [K]::mouse_event(1, 1, 0, 0, [UIntPtr]::Zero); Pump 40 }
  if ($x -le 0) { $x += End-Of $h } # counted from the end, which the window of the file moved
  foreach ($i in 1..4) { Point $h ($x + $i % 2) 22 }; Pump 500; $script:said = Says; Area $shot 0 ($b.Height - 70) $b.Width 70
  [K]::Mouse(4); Pump 1500; Stop-Process $p -EA 0; Away
}
$back = New-Object System.Windows.Forms.Form -Property @{ Text = 'Back' }
function Binned { (New-Object -ComObject Shell.Application).NameSpace(10).Items() | ForEach-Object Name }
try {
  Settings @{ brought = $true; apps = $Own; options = @('region', 'bin') }; Start-Bar; Away; "     in English: $(Says)"
  Ask 'gumdrop settings'; Pump 500; $set = [N]::Of($bar.Id, 'BarSettings', '')[0]; Click $set 295 31; $p = [N]::Rect($set)
  [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point (($p.L + $p.R) / 2), (($p.T + $p.B) / 2); foreach ($x in 1..20) { [K]::mouse_event(0x800, 0, 0, -120, [UIntPtr]::Zero); Pump 40 }; Pump 500
  foreach ($l in @(434, 'fr', 'cembre'), @(376, 'it', 'dicembre'), @(317, 'zh', '12'), @(259, 'en', 'December')) {
    Click $set $l[0] 366; Pump 900; $pill = [N]::Of($bar.Id, 'BarIsland', '') | Sort-Object { [N]::Rect($_).L } | Select-Object -Skip 1 -First 1; Area "pill-$($l[1])" ($b.Width / 2 - 200) ($b.Height - 70) 400 70
    Say "$($l[1]) at once: $(Says)" ((Saved).language -eq $l[1] -and "$(Says)" -like "*$($l[2])*")
  }
  Tap $set 27; Pump 400; $apps = Island 'Apps' $b; $pill = Island 'Now' $b; Away
  Carry "$box\Gone.txt" $apps 0 'bin'; Say "over the bin: $said" ($said -eq 'Drop to delete'); Say 'the file is gone' (-not (Test-Path "$box\Gone.txt")); Say 'and in the Recycle Bin' (@(Binned) -like 'Gone*')
  Carry "$box\Stays.txt" $apps -44 'not-bin'; Say "over an app: $said" ($said -ne 'Drop to delete'); Say 'the file stays' (Test-Path "$box\Stays.txt")
  Carry "$box\Kept.txt" $pill 60 'pill'; Say "over the pill: $said" ($said -eq 'Drop to keep it here'); Say 'the kept file stays' (Test-Path "$box\Kept.txt")
  foreach ($k in @(0xAF, 'up'), @(0xAE, 'down'), @(0xAD, 'mute'), @(0xAD, 'unmute')) { [K]::Tap($k[0]); Pump 700; $v = Says; Area "volume-$($k[1])" 0 ($b.Height - 260) $b.Width 260; Say "volume $($k[1]): $v" ($v -like 'Volume*%*' -or $v -like '*Muted*') }
  Stop-Bar; $back.WindowState = 'Maximized'; $back.Show()
  foreach ($how in 'hide', 'maximised') {
    Settings @{ brought = $true; apps = $Own; options = @($how) }; Start-Bar; $back.Activate(); Away; Pump 2500; $see = { [N]::IsWindowVisible($apps) }; Say "$how`: away" (-not (& $see))
    [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($b.Width / 4), ($b.Height - 1); [K]::Mouse(1); Pump 900; Context $apps $First; $m = @(Menus)[0]
    if ($m) {
      $r = [N]::Rect($m); foreach ($i in 0..1) { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($r.L + 40 + $i), ($r.B - 14); [K]::mouse_event(1, 1, 0, 0, [UIntPtr]::Zero); Pump 100 }
      Pump 3000; Area "menu-$how" 0 ($b.Height - 420) 900 420; Say "$how`: the menu and the one in it stay open: $(@(Menus).Count)" (@(Menus).Count -eq 2 -and (& $see))
      [K]::Tap(27); Pump 200; [K]::Tap(27); Away; Pump 2500; Say "$how`: goes once it is closed" (@(Menus).Count -eq 0 -and -not (& $see))
    } else { "FAIL $how`: no menu" }
    Stop-Bar
  }
  $back.Close()
  Stop-Bar; Pump 800; [K]::Tap(0xAF); Pump 700; Area 'volume-windows' 0 ($b.Height - 260) $b.Width 260
} finally { Get-Process From -EA 0 | Where-Object { $_.Path -like "$box*" } | Stop-Process; Stop-Bar; Pump 500; Remove-Item -Recurse $box -EA 0 }
