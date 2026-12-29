# The many widgets: every one of them in the bar with something to say, its card, the buttons, the page in the settings to pick them from, and what many of them cost. Uses the real mouse and keys and asks websites, so only in the sandbox: sandbox.ps1 -Run step43 -Net. About five minutes.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'FAIL it changes settings of Windows, run this in the sandbox'; exit 1 }
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
function Open($class) { $w = Window $class; $w -and [N]::IsWindowVisible($w) }
function Theme { (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize').SystemUsesLightTheme }
# The readings are the first parts of the clock's island.
function Use-Nth($n) { @([System.Windows.Automation.AutomationElement]::FromHandle($clock).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition))[$n].GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Still 150 }
function Close-Card { if (Open 'BarBoard') { [K]::Tap(27); [void](Until 2 { -not (Open 'BarBoard') }) } }
$soon = (Get-Date).AddMinutes(90).ToString('yyyy-MM-dd HH:mm')
$s = @{ brought = $true; mended = $true; apps = @(); city = 'Rome'; repositories = @('microsoft/terminal'); websites = @('https://example.com', 'https://no-such-place.invalid'); countdowns = @(@{ title = 'Rome'; at = (Get-Date).AddDays(12).ToString('yyyy-MM-dd') }, @{ title = 'Exam'; at = $soon }); events = @(@{ title = 'Dentist'; at = $soon }) }
$groups = @('uptime', 'drives', 'connection', 'internet address', 'response time'), @('memory apps', 'today', 'week', 'day progress', 'month progress', 'year progress'), @('pollen', 'most read', 'services'), @('free games', 'game deals', 'launches', 'speed test'), @('holidays', 'forecast', 'weather details', 'rain', 'wind', 'uv'), @('earthquakes', 'releases', 'websites', 'hacker news'), @('on this day', 'notes', 'recent files', 'downloads', 'clipboard'), @('timer', 'pomodoro', 'countdown', 'keep awake', 'notifications', 'recycle bin'), @('volume', 'brightness', 'workspaces', 'power plan')
function Cost($names) { $s.bar = $names; Settings $s; Start-Bar 600; Away; Pump 9000; $bar.Refresh(); $was = $bar.TotalProcessorTime.TotalMilliseconds; Pump 15000; $bar.Refresh(); $ms = $bar.TotalProcessorTime.TotalMilliseconds - $was; "     $($names.Count) widgets: $([math]::Round($ms / 15, 1)) ms of processor each second, $([math]::Round($bar.PrivateMemorySize64 / 1MB)) MB"; Stop-Bar; $script:cost = $ms / 15 }
"     region: $((Get-ItemProperty 'HKCU:\Control Panel\International\Geo' -EA 0).Name)"
try {
  foreach ($g in $groups) {
    $s.bar = $g; Settings $s; Start-Bar 600; $clock = Island 'Clock' $b
    [void](Until 15 { -not (@(Parts $clock)[0..($g.Count - 1)] -match '^\W*\u2026\s*$') })
    $said = @(Parts $clock)[0..($g.Count - 1)] -replace '\b\d{1,3}(\.\d{1,3}){3}\b', 'IP'
    Say "in the bar: $($said -join ' | ')" (@(Parts $clock).Count -ge $g.Count + 2 -and -not ($said -match '^\W*\u2026\s*$')); Shot "bar-$($g[0])" $clock 6
    for ($i = 0; $i -lt $g.Count; $i++) { Use-Nth $i; Check { "$($g[$i]) opens a card" } { Open 'BarBoard' }; Pump 250; Shot "card-$($g[$i])" (Window 'BarBoard') 8; Close-Card }
    if ($g[0] -eq 'timer') {
      Use-Nth 0; Press (Window 'BarBoard') 60 52; Check { "a timer of five minutes: $(@(Parts $clock)[0])" } { @(Parts $clock)[0] -match '(5:00|4:5\d)' }; Shot 'card-timer-on' (Window 'BarBoard') 8; Close-Card
      Use-Nth 1; Press (Window 'BarBoard') 60 72; Check { "a pomodoro takes its place: $(@(Parts $clock)[0..1] -join ' | ')" } { @(Parts $clock)[1] -match '2[45]:\d+ Focus 1 of 4' -and @(Parts $clock)[0] -notmatch ':' }; Pump 200; Shot 'card-pomodoro-on' (Window 'BarBoard') 8
      $r = [N]::Rect((Window 'BarBoard')); Press (Window 'BarBoard') 60 116; Check { "on to the break: $(@(Parts $clock)[1])" } { @(Parts $clock)[1] -match '[45]:\d+ Break' }; Close-Card
      Use-Nth 3; Press (Window 'BarBoard') 60 52; Check { "awake for an hour: $(@(Parts $clock)[3])" } { @(Parts $clock)[3] -match '\d The PC stays awake' }; Close-Card
      Use-Nth 2; Point (Window 'BarBoard') 60 60; Shot 'card-countdown-over' (Window 'BarBoard') 8; [K]::Mouse(8); Pump 40; [K]::Mouse(16); Pump 500; Check { "a right click removes a day: $(@((Saved).countdowns).Count) left" } { @((Saved).countdowns).Count -eq 1 }; Close-Card
    }
    Say 'the bar still runs' (-not $bar.HasExited); Stop-Bar
  }
  # ---- Buttons ----
  $s.bar = @('dark mode', 'do not disturb', 'on-screen keyboard', 'show desktop', 'colour picker', 'screenshot', 'lock', 'microphone'); Settings $s; Start-Bar 600; $clock = Island 'Clock' $b; Shot 'bar-buttons' $clock 6
  Say "buttons: $(@(Parts $clock)[0..7] -join ' | ')" (@(Parts $clock).Count -ge 10)
  $was = Theme; Use-Nth 0; Check { "dark mode: $was, now $(Theme)" } { (Theme) -ne $was }; Say 'without a card' (-not (Open 'BarBoard')); Pump 500; Use-Nth 0; Check { 'and back' } { (Theme) -eq $was }
  Use-Nth 1; Check { "do not disturb: $(@(Parts $clock)[1])" } { (Saved).options -contains 'quiet' -and @(Parts $clock)[1] -like '*, on*' }; Use-Nth 1; Check { 'off again' } { (Saved).options -notcontains 'quiet' }
  Use-Nth 2; Check { 'the keyboard comes' } { Get-Process osk -EA 0 } 6; Get-Process osk -EA 0 | Stop-Process -Force -EA 0
  Stop-Bar
  $s.bar = @('task view', 'emoji', 'second screen', 'task manager', 'record', 'wi-fi', 'bluetooth', 'voice typing'); Settings $s; Start-Bar 600; $clock = Island 'Clock' $b; Shot 'bar-buttons-2' $clock 6
  Say "more buttons: $(@(Parts $clock)[0..7] -join ' | ')" (@(Parts $clock).Count -ge 10)
  function Front { $h = [N]::GetForegroundWindow(); [N]::Title($h) }
  $was = Front; Use-Nth 0; Check { "task view: '$was', now '$(Front)'" } { (Front) -ne $was }; Pump 500; Area 'task-view' 0 0 $b.Width $b.Height; [K]::Tap(27); Pump 700
  Use-Nth 1; Pump 1200; Area 'emoji' 0 0 $b.Width $b.Height; [K]::Tap(27); Pump 300
  Use-Nth 2; Pump 1200; Area 'second-screen' 0 0 $b.Width $b.Height; [K]::Tap(27); Pump 300
  Use-Nth 3; Check { 'Task Manager comes' } { Get-Process Taskmgr -EA 0 } 8; Get-Process Taskmgr -EA 0 | Stop-Process -Force -EA 0; Pump 500
  Use-Nth 4; Check { "it records: $(@(Parts $clock)[4])" } { @(Parts $clock)[4] -like '*Stop the recording*' } 6; Pump 1500; Use-Nth 4; Check { "and stops: $(@(Parts $clock)[4])" } { @(Parts $clock)[4] -like '*Record the screen*' } 10
  Stop-Bar
  # ---- Accounts, with keys that nobody has ----
  # ---- Habits, water and the speed ----
  $day = [int][math]::Floor(((Get-Date).Date - [datetime]'1970-01-01').TotalDays)
  $s.habits = @(@{ name = 'Read'; last = $day - 1; run = 4 }, @{ name = 'Walk'; last = $day - 3; run = 9 }); $s.bar = @('habits', 'water', 'speed test'); Settings $s; Start-Bar 600; $clock = Island 'Clock' $b
  Say "habits and water: $(@(Parts $clock)[0..2] -join ' | ')" (@(Parts $clock)[0] -like '0/2*' -and @(Parts $clock)[1] -like '0/8*')
  Use-Nth 0; Press (Window 'BarBoard') 60 80; Check { "a habit is done: $(@(Parts $clock)[0]), $((Saved).habits[0].run) days" } { @(Parts $clock)[0] -like '1/2*' -and (Saved).habits[0].run -eq 5 }
  Press (Window 'BarBoard') 60 126; Check { "one that was missed starts afresh: $((Saved).habits[1].run)" } { (Saved).habits[1].run -eq 1 }; Pump 200; Shot 'card-habits' (Window 'BarBoard') 8
  Press (Window 'BarBoard') 60 80; Check { "and not after all: $((Saved).habits[0].run)" } { (Saved).habits[0].run -eq 4 }
  Point (Window 'BarBoard') 60 126; [K]::Mouse(8); Pump 40; [K]::Mouse(16); Check { "a right click forgets one: $(@((Saved).habits).Count) left" } { @((Saved).habits).Count -eq 1 }; Close-Card
  Use-Nth 1; Shot 'card-water-0' (Window 'BarBoard') 8; Press (Window 'BarBoard') 60 112; Check { "a glass: $(@(Parts $clock)[1])" } { @(Parts $clock)[1] -like '1/8*' }; Pump 200; Shot 'card-water' (Window 'BarBoard') 8; Press (Window 'BarBoard') 60 140; Check { "one less: $(@(Parts $clock)[1])" } { @(Parts $clock)[1] -like '0/8*' }; Close-Card
  Use-Nth 2; Shot 'card-speed test-0' (Window 'BarBoard') 8; Press (Window 'BarBoard') 60 52; Check { "the speed: $(@(Parts $clock)[2])" } { @(Parts $clock)[2] -match 'bit/s' } 40; Pump 200; Shot 'card-speed test' (Window 'BarBoard') 8; Close-Card
  $s.Remove('habits'); Stop-Bar
  $long = 'notarealkey' * 6
  $keys = [ordered]@{ stripe = 'rk_test_notarealkey'; polar = 'polar_oat_notarealkey'; paddle = 'pdl_live_apikey_notarealkey'; 'dodo payments' = 'dodo_live_notarealkey'; gumroad = $long.Substring(0, 43); stocks = 'notarealkeynotarealkey'; plausible = $long.Substring(0, 64); dub = 'dub_notarealkey'; linear = 'lin_api_notarealkey'; 'github inbox' = 'ghp_notarealkey'; supabase = 'sbp_fcnotarealkey'; youtube = 'AIzanotarealkey'; gmail = 'abcd efgh ijkl mnop'; 'steam friends' = '0123456789ABCDEF' * 2; football = '0123456789abcdef' * 2 }
  $s.stocks = @('AAPL', 'bad symbol!'); $s.channels = @('YouTube'); $s.gmail = @('nobody@example.com', 'not an address'); $s.clubs = @('Juventus'); $all = @($keys.Keys)
  foreach ($from in 0, 5, 10) {
    $g = $all[$from..($from + 4)]; $s.bar = $g + 'clipboard'; Settings $s; Start-Bar 600; $clock = Island 'Clock' $b
    [void](Until 8 { @(@(Parts $clock)[0..4] -like '*add your key').Count -eq 5 }); Say "without a key: $(@(Parts $clock)[0..4] -join ' | ')" (@(@(Parts $clock)[0..4] -like '*add your key').Count -eq 5); Shot "bar-$($g[0])" $clock 6
    foreach ($i in 0..4) {
      $n = $g[$i]; Use-Nth $i; Pump 300; Shot "card-$n" (Window 'BarBoard') 8
      if ($i -eq 0) { [System.Windows.Forms.Clipboard]::SetText('sk_live_awholesecretkey'); Pump 500; Press (Window 'BarBoard') 60 125; Pump 300; Say "${n}: another text is not taken" (@(Parts $clock)[$i] -like '*add your key'); Pump 1800 }
      [System.Windows.Forms.Clipboard]::SetText($keys[$n]); Pump 500; Press (Window 'BarBoard') 60 125
      # There is no Steam in the sandbox, so its key is never sent.
      $want = if ($n -eq 'steam friends') { '*Sign in to Steam*' } else { '*key was refused' }; Check { "${n}: what comes of it: $(@(Parts $clock)[$i])" } { @(Parts $clock)[$i] -like $want } 12; Pump 200
      Say "${n}: Windows keeps it" ("$(cmdkey /list)" -like "*Gumdrop test/$n*"); Say 'and the settings do not' ((Get-Content "$box\settings.json" -Raw) -notmatch 'notarealkey|abcd ?efgh|0123456789abcdef')
      if ($i -eq 0) { Shot "card-$n-refused" (Window 'BarBoard') 8 }
      Press (Window 'BarBoard') 60 $(if ($n -eq 'steam friends') { 72 } else { 164 }); Check { "${n}: forgotten" } { @(Parts $clock)[$i] -like '*add your key' } 6; Say 'by Windows too' ("$(cmdkey /list)" -notlike "*Gumdrop test/$n*"); Close-Card
    }
    Say "no key among the copies: $(@(Parts $clock)[5])" (@(Parts $clock)[5] -like '1 *'); Stop-Bar
  }
  $s.stocks = @(); $s.channels = @(); $s.gmail = @(); $s.clubs = @(); $s.bar = @('sales', 'next hours', 'night light'); Settings $s; Start-Bar 600; $clock = Island 'Clock' $b; [void](Until 15 { @(Parts $clock)[1] -match '\d' })
  Say "no shop yet: $(@(Parts $clock)[0])" (@(Parts $clock)[0] -like '*Add a shop first'); Use-Nth 1; Pump 300; Shot 'card-next hours' (Window 'BarBoard') 8; Close-Card
  Use-Nth 0; Pump 300; Shot 'card-sales' (Window 'BarBoard') 8; Press (Window 'BarBoard') 60 100; Check { "a shop is added: $((Saved).bar)" } { (Saved).bar -contains 'polar' }; Stop-Bar
  # ---- Search and settings ----
  $s.bar = @(); $s.countdowns = @(); $s.websites = @(); Settings $s; Start-Bar 600; $clock = Island 'Clock' $b
  Ask 'countdown Paris tomorrow'; Check { "typed: $(@(Parts $clock)[0])" } { @(Parts $clock)[0] -like 'Tomorrow Paris' }
  Ask 'website example.com'; Check { "a website: $(@(Parts $clock)[1])" } { (Saved).websites -contains 'https://example.com' -and (Saved).bar -contains 'websites' }
  Ask 'stock aapl'; Check { "a share: $((Saved).stocks)" } { (Saved).stocks -contains 'AAPL' -and (Saved).bar -contains 'stocks' }; Ask 'stock AAPL'; Check { 'and out again' } { (Saved).bar -notcontains 'stocks' }
  Ask 'gmail me@gmail.com'; Check { "an address: $((Saved).gmail)" } { (Saved).gmail -contains 'me@gmail.com' -and (Saved).bar -contains 'gmail' }; Ask 'gmail off'; Check { 'and out again' } { (Saved).bar -notcontains 'gmail' }
  Ask 'football juventus'; Check { "a club: $((Saved).clubs)" } { (Saved).clubs -contains 'juventus' }; Ask 'football off'; Check { 'and out again' } { (Saved).bar -notcontains 'football' }
  Ask 'habit read a book'; Check { "a habit: $((Saved).habits.name)" } { (Saved).habits.name -contains 'read a book' }; Ask 'habit off'; Check { 'and out again' } { (Saved).bar -notcontains 'habits' }
  Ask 'youtube @YouTube'; Check { "a channel: $((Saved).channels)" } { (Saved).channels -contains 'YouTube' -and (Saved).bar -contains 'youtube' }; Ask 'youtube off'; Check { 'and out again' } { (Saved).bar -notcontains 'youtube' }
  Ask 'countdown off'; Check { 'gone with the last one' } { (Saved).bar -notcontains 'countdown' }
  Ask 'settings'; [void](Until 3 { Open 'BarSettings' }); $set = Window 'BarSettings'; Use $set 'Widgets, page*'; Pump 300; Shot 'widgets-page' $set 12
  Say "the page has them all: $(@((Parts $set) -match ', o(n|ff)$').Count)" (@((Parts $set) -match ', o(n|ff)$').Count -ge 99)
  Use $set 'Time since start, off'; Check { "picked: $((Saved).bar)" } { (Saved).bar -contains 'uptime' }; Use $set 'Moon, off'; Pump 400; Shot 'widgets-picked' $set 12
  Use $set 'Time since start, on'; Check { 'and taken out' } { (Saved).bar -notcontains 'uptime' }; [K]::Tap(27); Away
  $r = [N]::Rect($clock); Context $clock ((($r.R - $r.L) * 96 / [N]::GetDpiForWindow($clock)) - 60); Area 'menu' 0 0 $b.Width $b.Height; [K]::Tap(27); [K]::Tap(27); Stop-Bar
  # ---- What they cost ----
  $s.websites = @('https://example.com'); Cost @('moon'); $one = $cost
  Cost @('uptime', 'drives', 'connection', 'response time', 'week', 'day progress', 'forecast', 'rain', 'wind', 'earthquakes', 'websites', 'countdown'); Say "twelve calm ones cost little more than one" ($cost - $one -lt 10)
} finally { End-Test }
exit $fails
