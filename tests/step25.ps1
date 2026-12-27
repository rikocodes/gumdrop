# Checks folders made by dropping and their names, to-dos with a time, the Recycle Bin, the sign for a microphone in use, brightness, and copied pictures. It uses the real mouse and keys and is the only bar, so run it through sandbox.ps1. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
$pins = Programs 'One', 'Two', 'Three', 'Four'
function Folders { (Saved).apps | ForEach-Object { "$($_.name)$([int]$_.folder)" } }
Add-Type -AssemblyName Microsoft.VisualBasic
# Takes the icon at $from along these places, waits on the last one, and tells what the pill says before it lets go.
function Carry($from, $places, $hold, $shot) { Point $apps $from 22; [K]::Mouse(2); Pump 80; foreach ($x in $places) { Point $apps $x 22 }; Pump $hold; $script:said = Says; if ($shot) { Shot $shot $apps 12 }; [K]::Mouse(4); Pump 900 }
$store = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore'
function In-Use($what, $exe, $on) { $k = "$store\$what\NonPackaged\$($exe.Replace('\', '#'))"; if (-not (Test-Path $k)) { New-Item $k -Force | Out-Null }; $now = (Get-Date).ToFileTime(); if ($on) { New-ItemProperty $k LastUsedTimeStart -PropertyType QWord -Value $now -Force | Out-Null }; New-ItemProperty $k LastUsedTimeStop -PropertyType QWord -Value $(if ($on) { 0 } else { $now }) -Force | Out-Null }
try {
  Settings @{ brought = $true; apps = $pins; options = @() }; Start-Bar; Away
  Carry $First ($First + 10), ($First + 25), ($First + 44) 700 'drop'; Check { "held over Two: $said" } { $said -eq 'Drop to make a folder' }; Check { "made a folder: $(Folders)" } { "$(Folders)" -eq 'Two1 One1 Three0 Four0' }; Away; Shot 'dropped' $apps 10
  Carry ($First + 44) ($First + 30), ($First + 10), $First 700 'drop-in'; Check { "held over the folder: $said" } { $said -eq 'Drop to put it in the folder' }; Check { "Three went in: $(Folders)" } { "$(Folders)" -eq 'Two1 One1 Three1 Four0' }
  Carry ($First + 44) ($First + 20), $First, ($First + 20), ($First + 44) 500; Check { "carried back out, nothing changes: $(Folders)" } { "$(Folders)" -eq 'Two1 One1 Three1 Four0' }
  Carry ($First + 44) ($First + 30), ($First + 10), ($First - 12) 0; Check { "passed without waiting: $(Folders)" } { "$(Folders)" -eq 'Four0 Two1 One1 Three1' }
  Context $apps ($First + 44); Area 'menu-name' 0 ($b.Height - 300) 700 300; [System.Windows.Forms.SendKeys]::SendWait('n'); Pump 900; [System.Windows.Forms.SendKeys]::SendWait('Work'); Pump 500; Area 'naming' ($b.Width / 2 - 340) ($b.Height - 500) 680 500; [K]::Tap(13); Pump 700
  Check { "the name is kept: $((Saved).folders.name)" } { (Saved).folders.name -eq 'Work' }; Point $apps ($First + 44) 22; Pump 500; Check { "and shown: $(Says)" } { (Says) -like 'Work*Two, One, Three' }; Press $apps ($First + 44) 22; Shot 'folder-named' ([N]::Of($bar.Id, 'BarPanel', '')[0]) 20; Press $apps ($First + 44) 22; Away

  Skip-To 48; $at = (Get-Date).AddMinutes(1); $at = $at.AddSeconds(-$at.Second)
  Ask "todo stretch at $($at.ToString('HH:mm'))"; Ask 'todo buy milk tomorrow'; Ask 'todo sleep'
  Check { "to-dos: $(((Saved).todos | ForEach-Object { "$($_.text) [$($_.due)]" }) -join ', ')" } { "$((Saved).todos.due)".Trim() -eq "$($at.ToString('yyyy-MM-dd HH:mm')) $((Get-Date).AddDays(1).ToString('yyyy-MM-dd'))" }
  $ok = Until 75 { (Says) -like 'stretch*' }; Check { "told $([int]((Get-Date) - $at).TotalSeconds) s after its minute began: $(Says)" } { $ok -and [math]::Abs(((Get-Date) - $at).TotalSeconds) -lt 6 }; Shot 'todo-alert' $pill 10
  Stop-Bar; $late = (Get-Date).AddMinutes(-50).ToString('yyyy-MM-dd HH:mm'); Settings @{ brought = $true; apps = $pins; options = @('bin'); todos = @(@{ text = 'Pay rent'; done = $false; due = $late }, @{ text = 'Water the plants'; done = $false; due = (Get-Date).AddDays(3).ToString('yyyy-MM-dd') + ' 09:00' }, @{ text = 'Paid'; done = $true; due = $late }) }; Start-Bar
  Check { "missed while closed: $(Says)" } { (Says) -like 'Pay rent*' } 5; [void](Until 9 { (Says) -notlike 'Pay rent*' })
  $clock = Island 'Clock' $b; $r = [N]::Rect($clock); Press $clock (($r.R - $r.L) * 96 / [N]::GetDpiForWindow($clock) - 40) 22; Shot 'board' ([N]::Of($bar.Id, 'BarBoard', '')[0]) 10; [K]::Tap(27); Away; Pump 500
  Open-Pill; Shot 'pill-todos' $pill 10; Away; Pump 700

  $bin = { @((Parts $apps) -like 'Recycle Bin*')[0] }
  Check { "the bin is there: $(& $bin)" } { (& $bin) -like '*empty' }; Shot 'bin-empty' $apps 10
  'x' * 3000 | Set-Content "$box\old.txt"; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile("$box\old.txt", 'OnlyErrorDialogs', 'SendToRecycleBin'); $t = Get-Date
  Check { "one deleted file: $(& $bin)" } { (& $bin) -like '*1 item*' } 65; "     seen after $([math]::Round(((Get-Date) - $t).TotalSeconds, 1)) s"; Shot 'bin-full' $apps 10
  $x = End-Of $apps; Press $apps $x 22; Check { 'a click opens it' } { [bool]([N]::Of(0, 'CabinetWClass', '')) } 6; Pump 800; Area 'bin-open' 0 0 $b.Width $b.Height; [N]::Of(0, 'CabinetWClass', '') | ForEach-Object { [N]::Send($_, 0x10, 0, 0, 0) }; Pump 700
  Context $apps $x; Area 'bin-menu' 0 ($b.Height - 300) 700 300; [System.Windows.Forms.SendKeys]::SendWait('e'); Pump 1500; Area 'bin-ask' 0 0 $b.Width $b.Height; Say 'nothing is gone before the answer' ((& $bin) -like '*1 item*'); [System.Windows.Forms.SendKeys]::SendWait('{ENTER}'); Check { "emptied: $(& $bin)" } { (& $bin) -like '*empty' } 65

  $one = Start-Process "$box\One.exe" -PassThru; Pump 1200; Away
  In-Use 'microphone' "$box\One.exe" $true; Check { "microphone: $(Says)" } { (Says) -like 'One is using the microphone*' } 4; Shot 'mic-news' $pill 10; Pump 2500; Check { "stays: $(Says)" } { (Says) -like '*One is using the microphone' }; Shot 'mic' $pill 10
  In-Use 'webcam' "$box\One.exe" $true; Pump 3500; Check { "both: $(Says)" } { (Says) -like '*One is using the camera and the microphone' }; Shot 'mic-camera' $pill 10; Open-Pill; Shot 'mic-open' $pill 10; Away; Pump 700
  In-Use 'webcam' "$box\One.exe" $false; Check { 'the camera goes' } { (Says) -like '*using the microphone' } 4; Stop-Process $one; Check { 'an app that ended is not listening' } { (Says) -notlike '*using*' } 9; In-Use 'microphone' "$box\One.exe" $false; Pump 500; Shot 'mic-gone' $pill 10

  foreach ($v in 40, 65) { powercfg /setacvalueindex scheme_current sub_video aded5e82-b909-4619-9949-f5d71dac0bcb $v; powercfg /setdcvalueindex scheme_current sub_video aded5e82-b909-4619-9949-f5d71dac0bcb $v; powercfg /setactive scheme_current; Check { "brightness $v`: $(Says)" } { (Says) -eq "Brightness $v%" } 3 }; Shot 'brightness' $pill 10; Pump 2300

  function Picture($w, $h, $c) { $i = New-Object System.Drawing.Bitmap $w, $h; $g = [System.Drawing.Graphics]::FromImage($i); $g.Clear($c); $g.FillEllipse([System.Drawing.Brushes]::White, $w / 4, $h / 4, $w / 2, $h / 2); $i }
  [System.Windows.Forms.Clipboard]::SetImage((Picture 300 200 ([System.Drawing.Color]::SeaGreen))); Pump 700; [System.Windows.Forms.Clipboard]::SetText('some words'); Pump 500; [System.Windows.Forms.Clipboard]::SetImage((Picture 120 480 ([System.Drawing.Color]::Tomato))); Pump 700
  $d = New-Object System.Windows.Forms.DataObject; $d.SetImage((Picture 77 77 ([System.Drawing.Color]::Black))); $d.SetData('ExcludeClipboardContentFromMonitorProcessing', (New-Object IO.MemoryStream (, [byte[]](1, 0, 0, 0)))); [System.Windows.Forms.Clipboard]::SetDataObject($d, $true); Pump 700
  [K]::Tap(0x5B); Pump 700; [System.Windows.Forms.SendKeys]::SendWait('clip'); Pump 500; Area 'clips' ($b.Width / 2 - 340) ($b.Height - 560) 680 560; [K]::Tap(40); Pump 100; [K]::Tap(40); Pump 200; [K]::Tap(13); Pump 700
  $i = [System.Windows.Forms.Clipboard]::GetImage(); Check { "the older one is back on the clipboard: $($i.Width) x $($i.Height), $($i.GetPixel(5, 5).Name), PNG $([System.Windows.Forms.Clipboard]::ContainsData('PNG'))" } { $i.Width -eq 300 -and $i.GetPixel(5, 5).G -eq 139 -and [System.Windows.Forms.Clipboard]::ContainsData('PNG') }
  [K]::Tap(0x5B); Pump 700; [System.Windows.Forms.SendKeys]::SendWait('clip'); Pump 500; Area 'clips-again' ($b.Width / 2 - 340) ($b.Height - 560) 680 560; [K]::Tap(27); Pump 300
  Check { 'no picture on the disk' } { -not (Get-ChildItem $box -Recurse -Include *.png) };
} finally { End-Test }
