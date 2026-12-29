# A bar that stands at another edge than the one of the main screen, dark mode for Windows, the moon and stars on GitHub. Uses the real mouse and keys and changes the colours of Windows, so only in the sandbox: sandbox.ps1 -Run step40 -Net. About a minute.
# The sandbox has one screen. Its own name in the settings file is empty, so an edge for '' puts it through the same road as a second screen.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'FAIL it changes the colours of Windows, run this in the sandbox'; exit 1 }
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
function Theme { $t = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'; "$($t.SystemUsesLightTheme)$($t.AppsUseLightTheme)" }
function Open($class) { $w = Window $class; $w -and [N]::IsWindowVisible($w) }
function Inside($h) { $r = [N]::Rect($h); $r.L -ge $b.Left -and $r.T -ge $b.Top -and $r.R -le $b.Right -and $r.B -le $b.Bottom }
$own = @(Programs 'One', 'Two')
try {
  # ---- Moon, GitHub, dark mode ----
  Settings @{ brought = $true; mended = $true; apps = $own; bar = @('moon') }; Start-Bar 600; $clock = Island 'Clock' $b
  Check { "the moon: $((Parts $clock) -join ' | ')" } { (Parts $clock) -match '\d+% (New|Full|First|Last|Waxing|Waning)' }
  Ask 'github microsoft/terminal'; Check { "stars: $((Parts $clock) -join ' | ')" } { (Parts $clock) -like '*k microsoft/terminal*' } 15; Shot 'readings' $clock 10
  Press $clock 40 22; Check { 'the moon opens' } { Open 'BarBoard' }; Pump 500; Shot 'moon' (Window 'BarBoard') 10; [K]::Tap(27); Away
  Use $clock '*microsoft/terminal*'; Check { 'the repository opens' } { Open 'BarBoard' }; Pump 500; Shot 'github' (Window 'BarBoard') 10; [K]::Tap(27); Away
  Ask 'github microsoft/terminal'; Check { 'typed again it goes' } { -not ((Parts $clock) -like '*microsoft/terminal*') }
  Ask 'light mode'; Check { "light: $(Theme)" } { (Theme) -eq '11' }; Pump 800; Area 'light' 0 0 $b.Width $b.Height
  Ask 'dark mode'; Check { "dark: $(Theme)" } { (Theme) -eq '00' }; Pump 500
  [K]::With(0x5B, 0x41); Check { 'the quick controls open' } { Open 'BarPanel' }; Pump 500; Shot 'panel-dark' (Window 'BarPanel') 10; Press (Window 'BarPanel') 60 168; Check { "their dark mode turns it off: $(Theme)" } { (Theme) -eq '11' }; Pump 500; Shot 'panel-light' (Window 'BarPanel') 10; [K]::Tap(27); Away
  Stop-Bar
  # ---- Another edge ----
  foreach ($e in 'left', 'right', 'top') {
    Settings @{ brought = $true; mended = $true; apps = $own; edge = 'bottom'; edges = @(@{ screen = ''; edge = $e }); bar = @('moon', 'memory') }; Start-Bar 600; $clock = Island 'Clock' $b; Away
    $strip = 60 * [N]::GetDpiForWindow($apps) / 96
    $at = { foreach ($h in $apps, $pill, $clock) { $r = [N]::Rect($h); switch ($e) { 'left' { $r.R -le $b.Left + $strip } 'right' { $r.L -ge $b.Right - $strip } 'top' { $r.B -le $b.Top + $strip } } } }
    Say "${e}: every island is there" (-not ((& $at) -contains $false))
    $w = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea; $kept = switch ($e) { 'left' { $w.Left } 'right' { $b.Right - $w.Right } 'top' { $w.Top } }
    Say "${e}: windows leave $kept for it" ($kept -gt 20 -and $w.Bottom -ge $b.Bottom - $(if ($e -eq 'bottom') { 100 } else { 0 }))
    Search 'a'; Say "${e}: the search is on the screen" (Inside (Window 'BarSearch')); Area "$e-search" 0 0 $b.Width $b.Height; [K]::Tap(27); Still
    $r = [N]::Rect($clock); $k = $strip / 60; if ($e -eq 'top') { Press $clock (($r.R - $r.L) / $k - 20) 22 } else { Press $clock 22 (($r.B - $r.T) / $k - 20) }
    Check { "${e}: the board opens on the screen" } { (Open 'BarBoard') -and (Inside (Window 'BarBoard')) }; Pump 500; Area "$e-board" 0 0 $b.Width $b.Height; [K]::Tap(27); Away
    Say "${e}: the bar still runs" (-not $bar.HasExited); Stop-Bar
  }
} finally { End-Test }
exit $fails
