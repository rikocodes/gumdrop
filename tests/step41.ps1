# The second row of apps. Uses the real mouse, so in the sandbox: sandbox.ps1 -Run step41. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
function Tall { $r = [N]::Rect($apps); $k = [N]::GetDpiForWindow($apps) / 96; [int](($r.B - $r.T) / $k) }
function Wide { $r = [N]::Rect($apps); $k = [N]::GetDpiForWindow($apps) / 96; [int](($r.R - $r.L) / $k) }
function Names { @((Saved).apps.name) }
function Kept { $w = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea; [int](($b.Height - $w.Height + $b.Width - $w.Width) * 96 / [N]::GetDpiForWindow($apps)) }
function Drag($x, $y, $to, $down) { Point $apps $x $y; [K]::Mouse(2); foreach ($n in 1..12) { Point $apps ($x + ($to - $x) * $n / 12) ($y + ($down - $y) * $n / 12); Pump 10 }; [K]::Mouse(4); Still 250 }
$pins = @(Programs (1..45 | ForEach-Object { "App$_" }))
$base = @{ brought = $true; mended = $true; bar = @() }
try {
  # Off, it is as before.
  Settings ($base + @{ apps = $pins[0..24]; options = @() }); Start-Bar 600; Away
  Say "off: $(Tall) high, $(Kept) kept free, $(@(Parts $apps) -like '*more apps')" ((Tall) -eq 44 -and (Kept) -eq 56 -and (@(Parts $apps) -like '*more apps')); Stop-Bar
  # On, but there is room.
  Settings ($base + @{ apps = $pins[0..4]; options = @('rows', 'bin') }); Start-Bar 600; Away
  Say "few apps: $(Tall) high, $(Kept) kept free" ((Tall) -eq 44 -and (Kept) -eq 56); Stop-Bar
  # On, and needed.
  Settings ($base + @{ apps = $pins[0..24]; options = @('rows', 'bin') }); Start-Bar 600; Away; Area 'two-rows' 0 ($b.Height - 200) $b.Width 200; $n = [Math]::Floor(((Wide) - 4 - 44 - 44) / 44)
  Say "two rows: $(Tall) high, $(Kept) kept free, $n in the first, all there" ((Tall) -eq 84 -and (Kept) -eq 96 -and -not (@(Parts $apps) -like '*more apps') -and @(Parts $apps).Count -eq 27)
  Point $apps 26 22; Pump 400; $over = Says; Say "over the first of the second row the pill says $over" ($over -eq "App$($n + 1)")
  Point $apps 70 62; Pump 400; $over = Says; Say "over the first of the first row it says $over" ($over -eq 'App1')
  Point $apps ((Wide) - 26) 62; Pump 400; $over = Says; Say "at the end of the first row it says $over" ($over -like 'Recycle Bin*'); Area 'over-bin' 0 ($b.Height - 200) $b.Width 200
  # Carried from the first row to the second and back.
  Drag 70 62 114 22; Say "carried up: $((Names)[0..2] -join ' '), App1 is number $((Names).IndexOf('App1') + 1)" ((Names).IndexOf('App1') -eq $n + 2); Area 'carried-up' 0 ($b.Height - 200) $b.Width 200
  Drag 114 22 70 62; Say "and back: App1 is number $((Names).IndexOf('App1') + 1)" ((Names).IndexOf('App1') -eq 0)
  # A click opens it, and its preview stays clear of both rows.
  Press $apps 70 22; Check { 'a click in the second row opens that app' } { Get-Process "App$($n + 2)" -EA 0 }; Away
  # About one time in fifty a preview does not come at the first try, also before there were two rows.
  Point $apps 70 22; if (-not (Until 2 { [N]::IsWindowVisible((Window 'BarPeek')) })) { Away; Point $apps 70 22 }; Check { 'its preview opens' } { [N]::IsWindowVisible((Window 'BarPeek')) }; Pump 500; Say 'and stays clear of both rows' ([N]::Rect((Window 'BarPeek')).B -le [N]::Rect($apps).T); Area 'preview' 0 0 $b.Width $b.Height; Away
  Search 'a'; Area 'search' 0 0 $b.Width $b.Height; [K]::Tap(27); Stop-Bar
  # More than two rows can hold.
  Settings ($base + @{ apps = $pins; options = @('rows') }); Start-Bar 600; Away; $more = @(Parts $apps) -like '*more apps'
  Say "45 apps: $(Tall) high, $more" ((Tall) -eq 84 -and $more); Area 'more' 0 ($b.Height - 200) $b.Width 200
  Use $apps '*more apps'; Check { 'the rest opens' } { [N]::IsWindowVisible((Window 'BarPanel')) }; Pump 400; Area 'more-open' 0 0 $b.Width $b.Height; [K]::Tap(27); Away; Stop-Bar
  # Other edges.
  foreach ($e in 'left', 'right', 'top') {
    Settings ($base + @{ apps = $pins[0..24]; options = @('rows', 'bin'); edge = $e }); Start-Bar 600; Away; Area $e 0 0 $b.Width $b.Height
    $far = if ($e -in 'left', 'top') { 62 } else { 22 }; if ($e -eq 'top') { Point $apps 26 $far } else { Point $apps $far 26 }; Pump 400
    $says = Says; Say "${e}: $(Kept) kept free, and the second row starts with $says" ((Kept) -eq 96 -and $(if ($e -eq 'top') { $says -eq "App$($n + 1)" } else { $true }) -and -not $bar.HasExited); Stop-Bar
  }
} finally { End-Test }
exit $fails
