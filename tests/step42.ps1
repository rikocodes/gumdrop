# Saved profiles, the file preview and the screen recorder. Uses the real mouse and keys, so in the sandbox: sandbox.ps1 -Run step42. About a minute and a half.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
function Names { @((Saved).apps.name) -join ' ' }
function Peep { $w = Window 'BarPreview'; if ($w -and [N]::IsWindowVisible($w)) { [N]::Title($w) } else { '' } }
function Tap-In($key) { [K]::Tap($key); Pump 350 }
$pins = @(Programs (1..4 | ForEach-Object { "App$_" }))
$base = @{ brought = $true; mended = $true; bar = @() }
$files = Join-Path $env:TEMP "peep-$PID"; $films = Join-Path ([Environment]::GetFolderPath('MyVideos')) 'Gumdrop'
try {
  # ---- Profiles ----
  Settings ($base + @{ apps = $pins; options = @('bin', 'quiet') }); Start-Bar 600; Away
  Ask 'save profile work'; Check { "saved as $((Saved).profile)" } { (Saved).profile -eq 'work' -and @((Saved).profiles).Count -eq 1 }; Stop-Bar
  $s = Saved; $s.apps = @($s.apps[3]); $s.options = @('quiet'); $s.edge = 'left'; $s.profile = ''; $s.city = 'Rome'; Settings $s; Start-Bar 600; Away; Area 'other' 0 0 $b.Width $b.Height
  Search 'profile'; Area 'profiles' 0 0 $b.Width $b.Height; [K]::Tap(13); Still 400
  Check { "switched: $(Names), $((Saved).edge), $((Saved).options -join ' '), $((Saved).city)" } { (Names) -eq 'App1 App2 App3 App4' -and (Saved).edge -eq 'bottom' -and (Saved).options -contains 'bin' -and (Saved).options -contains 'quiet' -and (Saved).city -eq 'Rome' }
  Say "and the one before was kept: $((Saved).profiles.name -join ', ')" (((Saved).profiles.name -join ',') -eq 'work,Before'); Away; Area 'work' 0 0 $b.Width $b.Height
  Ask 'profile before'; Check { "and back: $(Names), $((Saved).edge)" } { (Names) -eq 'App4' -and (Saved).edge -eq 'left' }
  Ask 'delete profile work'; Check { 'one deleted' } { (@((Saved).profiles).name -join ',') -eq 'Before' }; Stop-Bar

  # ---- A look at files ----
  New-Item -ItemType Directory -Force $files, "$files\a folder" | Out-Null; 'x' > "$files\a folder\inside.txt"
  Copy-Item (Get-ChildItem "$env:windir\Web\Wallpaper" -Recurse -Filter *.jpg | Select-Object -First 1).FullName "$files\b.jpg"
  [IO.File]::WriteAllText("$files\c.txt", ((1..200 | ForEach-Object { "Line $_, caf$([char]0xE9)" }) -join "`n")); [IO.File]::WriteAllBytes("$files\d.bin", [byte[]](0..255)); 'far' > "$files\e.txt"
  [IO.File]::WriteAllText("$files\f.rtf", '{\rtf1\ansi{\b Bold} and plain}')
  Settings ($base + @{ apps = $pins; options = @('preview') }); Start-Bar 600; Away
  Start-Process explorer "/select,`"$files\a folder`""; [void](Until 15 { [N]::Class([N]::GetForegroundWindow()) -eq 'CabinetWClass' }); Pump 2500
  Tap-In 0x20; Check { "Space shows $(Peep)" } { (Peep) -eq 'a folder' } 5; Area 'peep-folder' 0 0 $b.Width $b.Height
  foreach ($f in 'b.jpg', 'c.txt', 'd.bin', 'e.txt', 'f.rtf') { Tap-In 0x28; Check { "the arrow goes on to $(Peep)" } { (Peep) -eq $f } 6; Pump $(if ($f -eq 'f.rtf') { 5000 } else { 400 }); Area "peep-$f" 0 0 $b.Width $b.Height }
  Say 'an RTF is shown by the program of Windows for it' ((Get-Process prevhost -EA 0) -ne $null)
  Tap-In 0x1B; Check { 'Esc closes it' } { -not (Peep) }; Pump 1200
  Tap-In 0x20; Check { 'Space opens it again' } { Peep } 5; Tap-In 0x20; Check { 'and Space closes it' } { -not (Peep) }; Pump 1200
  Tap-In 0x26; Pump 300; Tap-In 0x71; [System.Windows.Forms.SendKeys]::SendWait('g'); Pump 1200; [K]::Tap(0x20); Pump 200; [System.Windows.Forms.SendKeys]::SendWait('h{ENTER}'); Pump 800
  Say "while a file gets a name Space is a space: $((Get-ChildItem $files).Name -join ', ')" ((Test-Path "$files\g h.txt") -and -not (Peep))
  [K]::With(0x11, 0x45); Pump 600; [K]::Tap(0x20); Pump 700; Say 'and in the search of Explorer nothing opens' (-not (Peep)); [K]::Tap(0x1B); Pump 300; [K]::With(0x12, 0x73); Pump 600
  $other = Start-Process charmap -PassThru; [void](Until 8 { [N]::Class([N]::GetForegroundWindow()) -ne 'CabinetWClass' }); Pump 800; [K]::Tap(0x20); Pump 700; Say 'nor in another app' (-not (Peep)); Stop-Process -Id $other.Id -Force -EA 0; Stop-Bar

  # ---- The recorder ----
  Remove-Item $films -Recurse -Force -EA 0
  Settings ($base + @{ apps = $pins }); Start-Bar 600; Away
  Search 'record'; Area 'record' 0 0 $b.Width $b.Height; [K]::Tap(13); Check { "the pill says $(Says)" } { (Says) -like '0:0*Recording*' }
  $song = New-Object System.Media.SoundPlayer (Get-ChildItem "$env:windir\Media" -Filter 'Alarm01.wav').FullName; $song.Play()
  foreach ($i in 1..40) { Put (200 + $i * 15) 300; Pump 60 }; Area 'recording' 0 0 $b.Width $b.Height; Say "and counts: $(Says)" ((Says) -match '^0:0[2-9]'); $song.Stop()
  Press $pill 60 22; Check { "a click stops it: $(Says)" } { (Says) -like 'Recording saved*' } 8; Area 'recorded' 0 0 $b.Width $b.Height
  $one = @(Get-ChildItem $films -EA 0); Say "one file, $($one.Name), $($one[0].Length) bytes" ($one.Count -eq 1 -and $one[0].Length -gt 5000); $one | Copy-Item -Destination "$Out\clicked.mp4"
  Pump 9000; Ask 'record'; Pump 2500; Search 'record'; Area 'stop' 0 0 $b.Width $b.Height; [K]::Tap(13); Check { 'the search stops it too' } { (Says) -like 'Recording saved*' } 8
  # One that is cut off.
  Pump 9000; Ask 'record'; Pump 5000; Stop-Process -Id $bar.Id -Force; Pump 500
  $last = Get-ChildItem $films | Sort-Object LastWriteTime | Select-Object -Last 1; Copy-Item $last.FullName "$Out\cut.mp4"; Say "after a crash $($last.Length) bytes are left" ($last.Length -gt 5000 -and @(Get-ChildItem $films).Count -eq 3)
  $script:bar = $null
} finally { End-Test; Remove-Item $files -Recurse -Force -EA 0 }
exit $fails
