# Checks the pill's date after changing the language, dropping files on the Recycle Bin, the volume keys, and the menu of a bar that hides. It uses the real mouse and keys and is the only bar, so run it through sandbox.ps1. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName Microsoft.VisualBasic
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
# The month as each language writes it, so this works all year.
$fr, $it, $en = 'fr-FR', 'it-IT', 'en-US' | ForEach-Object { (Get-Date).ToString('MMMM', [Globalization.CultureInfo]$_) }; $zh = "$((Get-Date).Month)$([char]0x6708)"
try {
  Settings @{ brought = $true; apps = $Own; options = @('region', 'bin') }; Start-Bar; Away; "     in English: $(Says)"
  Ask 'gumdrop settings'; Pump 500; $set = Window 'BarSettings'; Use $set 'Bar, page*'
  foreach ($l in @('Fran*', 'fr', $fr), @('Italiano', 'it', $it), @("$([char]0x4E2D)*", 'zh', $zh), @('English', 'en', $en)) {
    Use $set "*, $($l[0])"; $pill = [N]::Of($bar.Id, 'BarIsland', '') | Sort-Object { [N]::Rect($_).L } | Select-Object -Skip 1 -First 1; Area "pill-$($l[1])" ($b.Width / 2 - 200) ($b.Height - 70) 400 70
    Check { "$($l[1]) at once: $(Says)" } { (Saved).language -eq $l[1] -and "$(Says)" -like "*$($l[2])*" }
  }
  Tap $set 27; Pump 400; $apps = Island 'Apps' $b; $pill = Island 'Now' $b; Away
  Carry "$box\Gone.txt" $apps 0 'bin'; Check { "over the bin: $said" } { $said -eq 'Drop to delete' }; Check { 'the file is gone' } { -not (Test-Path "$box\Gone.txt") }; Check { 'and in the Recycle Bin' } { @(Binned) -like 'Gone*' }
  Carry "$box\Stays.txt" $apps -44 'not-bin'; Check { "over an app: $said" } { $said -ne 'Drop to delete' }; Check { 'the file stays' } { Test-Path "$box\Stays.txt" }
  Carry "$box\Kept.txt" $pill 60 'pill'; Check { "over the pill: $said" } { $said -eq 'Drop to keep it here' }; Check { 'the kept file stays' } { Test-Path "$box\Kept.txt" }
  foreach ($k in @(0xAF, 'up'), @(0xAE, 'down'), @(0xAD, 'mute'), @(0xAD, 'unmute')) { [K]::Tap($k[0]); [void](Until 2 { (Says) -like 'Volume *%*' -or (Says) -like '*Muted*' }); Pump 200; $v = Says; Area "volume-$($k[1])" 0 ($b.Height - 260) $b.Width 260; Check { "volume $($k[1]): $v" } { $v -like 'Volume*%*' -or $v -like '*Muted*' } }
  Stop-Bar; $back.WindowState = 'Maximized'; $back.Show()
  foreach ($how in 'hide', 'maximised') {
    Settings @{ brought = $true; apps = $Own; options = @($how) }; Start-Bar; $back.Activate(); Away; $see = { [N]::IsWindowVisible($apps) }; Check { "$how`: away" } { -not (& $see) } 6
    [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($b.Width / 4), ($b.Height - 1); [K]::Mouse(1); Pump 900; Context $apps $First; $m = @(Menus)[0]
    if ($m) {
      $r = [N]::Rect($m); foreach ($i in 0..1) { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($r.L + 40 + $i), ($r.B - 14); [K]::mouse_event(1, 1, 0, 0, [UIntPtr]::Zero); Pump 100 }
      Pump 2500; Area "menu-$how" 0 ($b.Height - 420) 900 420; Say "$how`: the menu and the one in it stay open: $(@(Menus).Count)" (@(Menus).Count -eq 2 -and (& $see))
      [K]::Tap(27); Pump 200; [K]::Tap(27); Away; Check { "$how`: goes once it is closed" } { @(Menus).Count -eq 0 -and -not (& $see) } 6
    } else { Say "$how`: no menu" $false }
    Stop-Bar
  }
  $back.Close()
  Stop-Bar; Pump 800; [K]::Tap(0xAF); Pump 700; Area 'volume-windows' 0 ($b.Height - 260) $b.Width 260
} finally { if ($env:USERNAME -eq 'WDAGUtilityAccount') { Clear-RecycleBin -Force -EA 0 }; End-Test } # the next test expects an empty bin; never empties the one of a real PC
