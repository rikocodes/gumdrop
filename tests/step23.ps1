# Checks that the pill keeps moving while a menu is open: it has a song's full width again as soon as the mouse is off the app, and its words stay inside. About 15 seconds. It plays a silent song.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
# The made-up song of light.ps1, with a title about as long as a line of lyrics.
$tree = [Management.Automation.Language.Parser]::ParseFile("$PSScriptRoot\light.ps1", [ref]$null, [ref]$null)
[void][Reflection.Assembly]::LoadWithPartialName('System.Runtime.WindowsRuntime')
foreach ($f in $tree.FindAll({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -in 'Await', 'Start-Song' }, $true)) { . ([scriptblock]::Create($f.Extent.Text.Replace('Evening Light', 'I give you my word as you'))) }
function Wide($h) { $r = [N]::Rect($h); [math]::Round(($r.R - $r.L) * 96 / [N]::GetDpiForWindow($h)) }
function Check($what, $ok, $got) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) ${what}: $got" }
function Differ($a, $b) { $x = New-Object System.Drawing.Bitmap "$Out\$a.png"; $y = New-Object System.Drawing.Bitmap "$Out\$b.png"; $n = 0; for ($i = 0; $i -lt [math]::Min($x.Width, $y.Width); $i += 2) { for ($j = 0; $j -lt [math]::Min($x.Height, $y.Height); $j += 2) { $p = $x.GetPixel($i, $j); $q = $y.GetPixel($i, $j); if ([math]::Abs($p.R - $q.R) + [math]::Abs($p.G - $q.G) + [math]::Abs($p.B - $q.B) -gt 20) { $n++ } } }; $x.Dispose(); $y.Dispose(); $n }
$player = $null
try {
  Settings @{ edge = 'top'; brought = $true; apps = $Own }; Start-Bar; Start-Song; Pump 2500
  $apps = Island 'Apps' $b; $pill = Island 'Now' $b; $full = Wide $pill; Check 'width with a song' ($full -ge 335) $full
  Move-To $apps $First 20; Pump 900; $name = Wide $pill; Check 'narrower for the name of an app' ($name -lt 200) $name
  Right $apps $First 20; $m = Menus; Check 'menu open' ($m.Count -eq 1) $m.Count
  Leave $apps; foreach ($n in 1..6) { Shot "grows-$n" $pill 12 }; Pump 900
  $open = Wide $pill; Check 'full width again while the menu is open' ([math]::Abs($open - $full) -le 1) $open; Shot 'menu-open' $pill 12
  Check 'menu still open' ((Menus).Count -eq 1) (Menus).Count
  $c = (Get-Process -Id $bar.Id).CPU; Pump 5000; "     processor with the menu open: $([math]::Round(((Get-Process -Id $bar.Id).CPU - $c) / 5 * 100, 1))% of one core"
  Tap $apps 27; Pump 500; Check 'menu closed' ((Menus).Count -eq 0) (Menus).Count
  # The mouse works again right after it. While a menu is open Windows gives it every move, so nothing else can light up.
  $clock = Island 'Clock' $b; Shot 'clock-calm' $clock; Move-To $clock ((End-Of $clock) - 10) 20; Pump 500; Shot 'clock-lit' $clock; $d = Differ 'clock-calm' 'clock-lit'; Check 'the clock lights up under the mouse' ($d -gt 100) "$d spots"; Leave $clock; Pump 500
  # Without a menu it goes the same way.
  Move-To $apps $First 20; Pump 900; Leave $apps; foreach ($n in 1..6) { Shot "plain-$n" $pill 12 }; Pump 700; $w = Wide $pill; Check 'and without a menu' ([math]::Abs($w - $full) -le 1) $w
  Check 'still running' (-not $bar.HasExited) (-not $bar.HasExited)
} finally { Stop-Bar; if ($player) { $player.Dispose() }; Remove-Item -Recurse -Force $box -EA 0 }
