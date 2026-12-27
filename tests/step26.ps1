# Checks do not disturb, the stopwatch, notes, growing and own icons, browser profiles, screen time, the graphics card and AI limits, French, and saving all settings. It uses the real mouse and keys and is the only bar, so run it through sandbox.ps1. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName Microsoft.VisualBasic
$pins = Programs 'One', 'Two', 'Three'
function Agent { '{"hook_event_name":"Stop","cwd":"C:\\work"}' | & $Exe agent Robot | Out-Null; Pump 900 }
function Search-Shot($name) { Area $name ($b.Width / 2 - 340) ($b.Height - 560) 680 560 }
try {
  New-Item -ItemType Directory "$box\images" | Out-Null; $i = New-Object System.Drawing.Bitmap 64, 40; [System.Drawing.Graphics]::FromImage($i).Clear([System.Drawing.Color]::Tomato); $i.Save("$box\images\mine.png")
  $soon = [DateTimeOffset]::Now.ToUnixTimeSeconds() + 9000; [IO.File]::WriteAllText("$box\in.json", "{`"rate_limits`":{`"five_hour`":{`"used_percentage`":23.5,`"resets_at`":$soon},`"seven_day`":{`"used_percentage`":41,`"resets_at`":$soon}}}"); $line = cmd /c "type `"$box\in.json`" | `"$Exe`" agent limits"; Check { "status line: $line" } { "$line" -like '5h 24%*7d 41%' }; Check { 'kept for the bar' } { Test-Path "$box\claude limits.json" }
  Settings @{ brought = $true; apps = $pins; options = @('quiet', 'grow', 'time'); bar = @('graphics card', 'screen time', 'AI limits'); icons = @(@{ app = $pins[1].app; picture = 'mine.png' }) }; $one = Start-Process "$box\One.exe" -PassThru; Pump 800; Start-Bar; Away; $began = Get-Date
  Area 'bar' 0 ($b.Height - 70) $b.Width 70
  $before = Says; Agent; Check { "quiet: $(Says)" } { (Says) -eq $before }; Open-Pill; Shot 'pill-quiet' $pill 10; Away; Pump 700
  Ask 'do not disturb'; Check { "turned off: $((Saved).options -join ', ')" } { (Saved).options -notcontains 'quiet' }; Agent; Check { "now it speaks: $(Says)" } { (Says) -like 'Robot is done*' } 3; [void](Until 9 { (Says) -notlike 'Robot*' })

  Ask 'stopwatch'; Pump 2300; Check { "stopwatch: $(Says)" } { (Says) -match '^0:0[1-5].*Stopwatch$' }; Shot 'watch' $pill 10; Open-Pill; Shot 'watch-open' $pill 10; Away; Pump 500; Ask 'stop timer'; Check { "ended: $(Says)" } { (Says) -match '^Stopwatch.*0:0\d$' }; [void](Until 5 { (Says) -notlike 'Stopwatch*' })

  Ask 'note buy bread'; Check { "note: $(Get-Content "$box\notes.txt")" } { (Get-Content "$box\notes.txt") -eq 'buy bread' }; Ask 'note'; Pump 500; $pad = [N]::Of($bar.Id, 'BarNotes', ''); Check { 'the notes open' } { [bool]$pad }
  [System.Windows.Forms.SendKeys]::SendWait('and milk'); Pump 1100; Check { "typed: $((Get-Content "$box\notes.txt") -join ' / ')" } { ((Get-Content "$box\notes.txt") -join '/') -eq 'buy bread/and milk' }; Shot 'notes' $pad[0] 6; Ask 'note eggs'; Check { 'added while open' } { (Get-Content "$box\notes.txt")[-1] -eq 'eggs' }; [N]::Send($pad[0], 0x10, 0, 0, 0); Pump 500; Check { 'closed' } { -not [N]::Of($bar.Id, 'BarNotes', '') }

  Point $apps ($First + 44) 22; Pump 600; Shot 'grow' $apps 20; Context $apps ($First + 44); Area 'menu-icon' 0 ($b.Height - 400) 700 400; [K]::Tap(27); Pump 200; Away

  $edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
  if (Test-Path $edge) {
    foreach ($p in 'Default', 'Profile 1') { Start-Process $edge "--no-first-run --profile-directory=`"$p`" about:blank"; $n = @(Parts $apps).Count; [void](Until 9 { @(Parts $apps).Count -gt $n }); Pump 1500 }
    Away; "     $((Parts $apps) -join ' | ')"; Area 'edge' 0 0 $b.Width $b.Height
    Get-Process msedge -EA 0 | ForEach-Object { [void]$_.CloseMainWindow() }; [void](Until 5 { -not (Get-Process msedge -EA 0) }); Stop-Bar; Get-Process msedge -EA 0 | Stop-Process -Force -EA 0; Pump 1000; $s = Saved; $s.apps = @($pins[0], @{ app = "MSEdge|$edge"; name = 'Edge' }); Settings $s; Start-Bar; Away
    Context $apps ($First + 44); [System.Windows.Forms.SendKeys]::SendWait('b'); Pump 400; Area 'menu-edge' 0 ($b.Height - 400) 700 400
    [K]::Tap(27); [K]::Tap(27); Pump 400; $s = Saved; $s.apps = @($s.apps[0..1]) + @{ app = "MSEdge.UserData.Profile1|$edge"; name = 'Edge 2' }; Stop-Bar; Settings $s; Start-Bar; Away; $n = @(Parts $apps).Count; Shot 'edge-pins' $apps 10
    Press $apps ($First + 88) 22; [void](Until 9 { @([N]::Of(0, 'Chrome_WidgetWin_1', '') | Where-Object { [N]::IsWindowVisible($_) }).Count }); Pump 1500; Away; Check { "a click on the second profile opens it in its own button: $((Parts $apps) -join ' | ')" } { @(Parts $apps).Count -eq $n }; $l = (Get-CimInstance Win32_Process -Filter "name='msedge.exe'" | Select-Object -First 1).CommandLine; "     $l"; Shot 'edge-open' $apps 10
    Get-Process msedge -EA 0 | Stop-Process -Force -EA 0; Pump 800
  } else { 'no Edge here' }

  # Screen time: One has 57 seconds from before, and gets the rest of its minute now. The windows change so that they are counted.
  Stop-Bar; Stop-Process $one -EA 0; $day = [int][math]::Floor(((Get-Date).Date - [datetime]'1970-01-01').TotalDays); [IO.File]::WriteAllText("$box\screen time.txt", "$day`t57`t$($pins[0].app)`n"); $s = Saved; $s.bar = @('screen time'); Settings $s; Start-Bar; $clock = Island 'Clock' $b; Say "not a minute yet: $((Parts $clock) -join ' | ')" ((Parts $clock) -like '0 min*')
  $one = Start-Process "$box\One.exe" -PassThru; Pump 5500; $two = Start-Process "$box\Two.exe" -PassThru; Pump 600; Search 'screen time'; Search-Shot 'time'; [K]::Tap(27); Skip-To 57; Check { "screen time: $((Parts $clock) -join ' | ')" } { (Parts $clock) -like '1 min*One*' } 9; Area 'bar-later' 0 ($b.Height - 70) $b.Width 70; Stop-Process $two

  function Copies { Ask 'gumdrop settings'; $script:set = Window 'BarSettings'; Use $set 'Bar, page*' }
  # The window of Windows that asks for a file: its name goes in once it is there.
  function File-Name($like) { Use $set $like; [void](Until 8 { [N]::Of($bar.Id, '#32770', '').Count }); Pump 700; Area "ask-$($like.Trim('*') -replace '\W')" 0 0 $b.Width $b.Height; [System.Windows.Forms.SendKeys]::SendWait("$zip{ENTER}"); Pump 300 }
  $zip = "$env:TEMP\copy.zip"; Copies; Shot 'settings' $set 6; File-Name 'All settings, Save*'; Check { 'all settings saved to a file' } { Test-Path $zip } 6; Pump 300
  Ask 'note gone after restoring'; Ask 'do not disturb'; Check { 'changed since' } { (Saved).options -contains 'quiet' }; Copies
  if (Test-Path $zip) { File-Name 'All settings, Restore*'; Check { 'and restored' } { (Saved).options -notcontains 'quiet' } 6; Check { "with the notes: $((Get-Content "$box\notes.txt")[-1])" } { (Get-Content "$box\notes.txt")[-1] -eq 'eggs' }; Check { 'the old state is kept' } { Test-Path "$box\before restore.zip" }; Remove-Item $zip }
  Stop-Bar; $s = Saved; $s | Add-Member language 'fr' -Force; Settings $s; Start-Bar; $pill = [N]::Of($bar.Id, 'BarIsland', '') | Sort-Object { [N]::Rect($_).L } | Select-Object -Skip 1 -First 1; Away; Ask ('chronom' + [char]0xE8 + 'tre'); Pump 1200; Check { "French: $(Says)" } { (Says) -like '*Chronom*' }; [K]::Tap(0x5B); Pump 700; [System.Windows.Forms.SendKeys]::SendWait('{?}'); Pump 700; Search-Shot 'help-fr'; [K]::Tap(27)
} finally { Get-Process msedge -EA 0 | Stop-Process -Force -EA 0; End-Test }
