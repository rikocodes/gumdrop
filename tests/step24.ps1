# Checks app folders, the pop-ups for volume and Caps Lock, an event during Focus, and hiding only while a window is maximised. It uses the real mouse and keys and is the only bar, so run it through sandbox.ps1. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
$pins = Programs 'One', 'Two', 'Three', 'Four'
function Folders { (Saved).apps | ForEach-Object { "$($_.name)$([int]$_.folder)" } }
$back = New-Object System.Windows.Forms.Form -Property @{ Text = 'Big window'; StartPosition = 'Manual'; Left = 100; Top = 80; Width = 500; Height = 300; BackColor = [System.Drawing.Color]::SlateGray }
try {
  Settings @{ brought = $true; apps = $pins; options = @() }; Start-Bar; Away
  Context $apps ($First + 44); Area 'menu' 0 ($b.Height - 420) 700 420; [System.Windows.Forms.SendKeys]::SendWait('p'); Pump 400; Area 'menu-with' 0 ($b.Height - 420) 700 420; [K]::Tap(13); Pump 800
  Check { "two apps in a folder: $(Folders)" } { "$(Folders)" -eq 'One1 Two1 Three0 Four0' }
  Context $apps ($First + 44); [System.Windows.Forms.SendKeys]::SendWait('p'); Pump 400; [K]::Tap(13); Pump 800
  Check { "a third joins: $(Folders)" } { "$(Folders)" -eq 'One1 Two1 Three1 Four0' }; Away; Shot 'folder' $apps 10
  Point $apps $First 22; Pump 500; Check { "the pill names them: $(Says)" } { (Says) -eq 'One, Two, Three' }; Shot 'folder-hover' $pill 10
  $panel = [N]::Of($bar.Id, 'BarPanel', '')[0]
  Press $apps $First 22; Shot 'folder-open' $panel 20; Check { 'a click opens the list' } { [N]::IsWindowVisible($panel) }
  Press $apps $First 22; Check { 'a second click closes it' } { -not [N]::IsWindowVisible($panel) }
  Press $apps $First 22; Press $panel 120 (54 + 75); Pump 1500; Check { 'its second row starts Two' } { [bool](Get-Process Two -EA 0) }; Away; Shot 'folder-running' $apps 10
  Check { "still one place: $((Parts $apps) -join ' | ')" } { @((Parts $apps) -like '*Two*').Count -eq 1 }
  Point $apps $First 22; $peek = [N]::Of($bar.Id, 'BarPeek', '')[0]; Check { 'its window has a preview' } { [N]::IsWindowVisible($peek) }; Away; Pump 500
  # Carries the folder past Four.
  Point $apps $First 22; [K]::Mouse(2); Pump 80; foreach ($x in 10, 25, 40, 50) { Point $apps ($First + $x) 22 }; [K]::Mouse(4); Pump 800; Check { "moved as a whole: $(Folders)" } { "$(Folders)" -eq 'Four0 One1 Two1 Three1' }
  Context $apps ($First + 44); Area 'menu-folder' 0 ($b.Height - 300) 700 300; [System.Windows.Forms.SendKeys]::SendWait('t'); Pump 400; [K]::Tap(13); Pump 800; Check { "One taken out: $(Folders)" } { "$(Folders)" -eq 'Four0 One0 Two1 Three1' }
  Context $apps ($First + 88); [System.Windows.Forms.SendKeys]::SendWait('r'); Pump 800; Check { "folder removed: $(Folders)" } { "$(Folders)" -eq 'Four0 One0 Two0 Three0' }; Away; Shot 'folder-gone' $apps 10
  Get-Process Two -EA 0 | Stop-Process; Pump 700

  [K]::Tap(0xAE); [K]::Tap(0xAE); Pump 500; Check { "volume key: $(Says)" } { (Says) -like 'Volume *%' }; Shot 'volume' $pill 10; Area 'volume-screen' ($b.Width / 2 - 350) ($b.Height - 260) 700 260
  [K]::Tap(0xAD); Pump 500; Check { "mute key: $(Says)" } { (Says) -eq 'Muted' }; Shot 'muted' $pill 10; [K]::Tap(0xAD); Pump 500; Check { "again: $(Says)" } { (Says) -like 'Volume *%' }
  Check { "gone after a moment: $(Says)" } { (Says) -notlike 'Volume*' } 4
  $was = [Console]::CapsLock
  foreach ($i in 1, 2) { [K]::Tap(0x14); Pump 500; $on = [System.Windows.Forms.Control]::IsKeyLocked('CapsLock'); Check { "caps lock key ($on): $(Says)" } { (Says) -eq "Caps Lock is $(if ($on) { 'on' } else { 'off' })" }; Shot "caps-$on" $pill 10 }
  Check { 'both ways were seen' } { [Console]::CapsLock -eq $was }; Pump 2000

  # An event whose half hour is reached while Focus runs.
  Stop-Bar; Skip-To 48; $at = (Get-Date).AddMinutes(31); Settings @{ brought = $true; apps = $pins; options = @(); events = @(@{ title = 'Dentist'; at = $at.ToString('yyyy-MM-dd HH:mm') }) }; Start-Bar; Away
  Ask 'focus 25'; Check { "focus: $(Says)" } { (Says) -like '*Focus*' }; Shot 'focus' $pill 10
  Check { "event during focus: $(Says)" } { (Says) -like 'Dentist*starts at*' } 70; Shot 'event' $pill 10
  [K]::Tap(0x14); Pump 400; Say 'caps lock leaves it there' ((Says) -like 'Dentist*'); [K]::Tap(0x14)
  Stop-Bar

  Settings @{ brought = $true; apps = $pins; options = @('hide') }; Start-Bar; Ask 'gumdrop settings'; Pump 600
  $set = Window 'BarSettings'; Use $set 'Bar, page*'; Shot 'settings' $set 10; Use $set '*while a window is maximised*'; Check { "one way of hiding at a time: $((Saved).options)" } { "$((Saved).options)" -eq 'maximised' }; Shot 'settings-after' $set 10; [K]::Tap(27); Pump 500
  $script:apps = Island 'Apps' $b; $script:pill = Island 'Now' $b; $see = { [N]::IsWindowVisible((Island 'Apps' $b)) }
  $back.Show(); $back.Activate(); Away; Pump 2000; Say 'stays with an ordinary window' (& $see)
  $back.WindowState = 'Maximized'; Check { 'goes when it is maximised' } { -not (& $see) } 6; Check { "it has the whole screen: $($back.Bounds)" } { $back.Bounds.Bottom -ge $b.Height }; Area 'maximised' 0 ($b.Height - 200) $b.Width 200
  [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($b.Width / 4), ($b.Height - 1); [K]::Mouse(1); Check { 'comes at the edge' } { & $see }; Away; Check { 'and goes again' } { -not (& $see) } 6
  [K]::Tap(0xAE); Pump 700; Check { "a pop-up brings it: $(Says)" } { (& $see) -and (Says) -like 'Volume*' }; Check { 'then it goes' } { -not (& $see) } 8
  $c = (Get-Process -Id $bar.Id).CPU; Pump 5000; "     processor while hidden: $([math]::Round(((Get-Process -Id $bar.Id).CPU - $c) / 5 * 100, 2))% of one core"
  $back.WindowState = 'Normal'; Check { 'comes back when it is not' } { & $see }
  $back.WindowState = 'Maximized'; Check { 'goes again' } { -not (& $see) } 6; $back.WindowState = 'Minimized'; Check { 'and when it is minimised' } { & $see }
} finally { $back.Close(); End-Test }
