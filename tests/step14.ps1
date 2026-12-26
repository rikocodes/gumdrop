# Checks the bar at the left and right, stepping aside, and a bar on one screen only. About 50 seconds.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
function Restart($more) { if ($bar) { Stop-Bar }; Settings (@{ brought = $true; apps = $Own; bar = @('memory', 'processor'); city = '' } + $more); Start-Bar }
function At-Edge($h, $s, $edge) { $r = [N]::Rect($h); $gap = switch ($edge) { 'left' { $r.L - $s.Left } 'right' { $s.Right - $r.R } 'top' { $r.T - $s.Top } default { $s.Bottom - $r.B } }; $gap -ge 0 -and $gap -lt 20 }
$one = $null
try {
  foreach ($edge in 'left', 'right') {
    Restart @{ edge = $edge }; if (-not $one) { $one = Start-Process charmap -PassThru; Pump 1500 }
    $n = 0; foreach ($s in $screens) { $n++; foreach ($t in 'Apps', 'Now', 'Clock') { $h = Island $t $s; "$edge, screen $n, ${t}: at the edge $(At-Edge $h $s $edge)"; Shot "$edge-$n-$t" $h 6 } }
    $apps = Island 'Apps' $b; $clock = Island 'Clock' $b; $peek = [N]::Of($bar.Id, 'BarPeek', '')[0]; $k = [N]::GetDpiForWindow($apps) / 96
    Move-To $apps 20 $First; Pump 900; "previews: $([N]::IsWindowVisible($peek))"; Shot "$edge-peek" $peek 12; Leave $apps; Pump 500
    $r = [N]::Rect($clock); Click $clock 20 (($r.B - $r.T) / $k - 24); Pump 900; $board = [N]::Of($bar.Id, 'BarBoard', '')[0]; "the clock opens the board: $([N]::IsWindowVisible($board))"
    $q = [N]::Rect($board); "it is inside the screen: $($q.L -ge $b.Left -and $q.R -le $b.Right -and $q.T -ge $b.Top -and $q.B -le $b.Bottom)"; Shot "$edge-board" $board 12
    Click $clock 20 (($r.B - $r.T) / $k - 24); Pump 400
  }
  foreach ($edge in 'bottom', 'left') {
    Restart @{ edge = $edge; options = @('hide') }; $apps = Island 'Apps' $b
    $line = [N]::Of($bar.Id, 'BarEdge', '') | Where-Object { $r = [N]::Rect($_); $r.L -ge $b.Left -and $r.R -le $b.Right } | Select-Object -First 1
    Pump 1200; "$edge steps aside: $(-not [N]::IsWindowVisible($apps))"
    Move-To $line 1 1; Pump 700; "comes back at the edge: $([N]::IsWindowVisible($apps))"; Shot "hide-$edge" $apps 6
    Move-To $apps 20 20; Leave $line; Pump 1600; "stays under the mouse: $([N]::IsWindowVisible($apps))"
    Leave $apps; Pump 1900; "goes again: $(-not [N]::IsWindowVisible($apps))"
  }
  if (@($screens).Count -gt 1) {
    $second = @([System.Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary })[0]
    Restart @{ edge = 'top'; screen = $second.DeviceName }; "only on the second screen: $([bool](Island 'Apps' $second.Bounds) -and -not (Island 'Apps' $b))"; Shot 'one-screen' (Island 'Now' $second.Bounds) 6
    Restart @{ edge = 'top'; screen = 'gone' }; "a screen that is gone leaves all of them: $([bool](Island 'Apps' $second.Bounds) -and [bool](Island 'Apps' $b))"
  }
  if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" }
} finally { Stop-Bar; if ($one -and -not $one.HasExited) { Stop-Process -Id $one.Id }; Remove-Item -Recurse $box }
