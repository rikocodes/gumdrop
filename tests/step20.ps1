# Checks the Pill page of the settings on a second bar: the ready-made styles, a change of your own, a picture, what is saved, and what news looks like. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
$A = [System.Windows.Automation.AutomationElement]
function Named($h, $like) { $A::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like $like } | Select-Object -First 1 }
function Pick($like, $wait = 700) { $n = Named $set $like; if (-not $n) { "FAIL no '$like' on the page"; return }; $r = $n.Current.BoundingRectangle; $o = [N]::Rect($set); $k = [N]::GetDpiForWindow($set) / 96; Click $set (($r.X + $r.Width / 2 - $o.L) / $k) (($r.Y + $r.Height / 2 - $o.T) / $k); Pump $wait }
function Say($what, $ok) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
# Now and then the pill was missing from a picture, and nobody knows why yet.
function Now($name) { $h = Island 'Now' $b; Shot "$name-pill" $h 10; $i = [System.Drawing.Bitmap]::FromFile("$Out\$name-pill.png"); $c = $i.GetPixel($i.Width / 2, 20).ToArgb(); $i.Dispose(); if ($c -eq $back.BackColor.ToArgb()) { "FAIL no pill in $name, visible: $([N]::IsWindowVisible($h))" } }
$back = New-Object System.Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; ShowInTaskbar = $false; TopMost = $true; BackColor = [System.Drawing.Color]::FromArgb(110, 90, 130); Bounds = (New-Object System.Drawing.Rectangle $b.X, $b.Y, $b.Width, ($b.Height - 60)) } # not the whole screen, or the bar hides behind it
# A picture of its own: a sun on a slope.
New-Item -ItemType Directory -Force "$box\images" | Out-Null
$i = New-Object System.Drawing.Bitmap 600, 300; $g = [System.Drawing.Graphics]::FromImage($i); $g.Clear([System.Drawing.Color]::SteelBlue); $g.FillEllipse([System.Drawing.Brushes]::Gold, 220, 60, 160, 160); $g.FillRectangle([System.Drawing.Brushes]::SeaGreen, 0, 210, 600, 90); $g.Dispose(); $i.Save("$box\images\sun.png"); $i.Dispose()
try {
  Settings @{ edge = 'top'; brought = $true; apps = $Own }; $back.Show(); Start-Bar
  $set = [N]::Of($bar.Id, 'BarSettings', '')[0]; $find = [N]::Of($bar.Id, 'BarSearch', '')[0]
  (Named (Island 'Apps' $b) 'Start').GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 600
  foreach ($c in 'gumdrop set'.ToCharArray()) { [void][N]::PostMessageW($find, 0x102, [IntPtr][int]$c, [IntPtr]1) }; Pump 600; Tap $find 13; Pump 900
  Pick 'Pill, page*'; Shot 'pill-plain' $set 20; Now 'plain'
  foreach ($s in @('Channel', 'dots', 'static'), @('Resonance', 'threads', 'rings')) {
    Pick "$($s[0]), pill style*"; $p = (Saved).pill; Say "$($s[0]) saved: $($p.pattern), $($p.accent), $($p.arrive)" ($p.pattern -eq $s[1] -and $p.arrive -eq $s[2]); Shot "pill-$($s[0])" $set 20; Now $s[0]
  }
  Pick 'Pattern, Stripes*'; Say 'a change becomes Yours' ((Named $set 'Yours, pill style, chosen') -and (Saved).pill.pattern -eq 'stripes'); Shot 'pill-yours' $set 20; Now 'yours'
  Pick 'Plain, pill style*'; Say 'back to plain' ((Saved).pill.pattern -eq 'none'); Pick 'Yours, pill style*'; Say 'Yours is still there' ((Saved).pill.pattern -eq 'stripes')
  foreach ($i in 1..9) { [void][N]::PostMessageW($set, 0x20A, [IntPtr](-120 * 65536), [IntPtr]0) }; Pump 700; Shot 'pill-end' $set 20 # to the end of the page
  Pick 'When news arrives, Static*' 0; Now 'news-static'; Say 'arrival changed' ((Saved).pill.arrive -eq 'static'); Pump 1500; Pick 'When news arrives, Rings*' 0; Now 'news-rings'; Say 'arrival saved' ((Saved).pill.arrive -eq 'rings')
  $c = (Get-Process -Id $bar.Id).CPU; Pump 5000; "     processor while the page stands open: $([math]::Round(((Get-Process -Id $bar.Id).CPU - $c) / 5 * 100, 1))% of one core"
  Tap $set 27; Pump 500
  foreach ($fit in 'fill', 'left', 'right') { Stop-Bar; Settings @{ edge = 'top'; brought = $true; apps = $Own; pill = @{ pattern = 'none'; picture = 'sun.png'; show = 70; fit = $fit } }; Start-Bar; Now "picture-$fit"; if ($fit -eq 'left') { Move-To (Island 'Now' $b) 60 20; Pump 1500; Shot 'picture-open-left' (Island 'Now' $b) 10 } }
  $n = Island 'Now' $b; Move-To $n 60 20; Pump 1500; Shot 'picture-open' (Island 'Now' $b) 10; Leave $n; Pump 800
  $i = New-Object System.Drawing.Bitmap 200, 300; $g = [System.Drawing.Graphics]::FromImage($i); $g.FillEllipse([System.Drawing.Brushes]::HotPink, 10, 20, 180, 270); $g.Dispose(); $i.Save("$box\images\clear.png"); $i.Dispose()
  Stop-Bar; Settings @{ edge = 'top'; brought = $true; apps = $Own; pill = @{ pattern = 'none'; picture = 'clear.png'; fit = 'right' } }; Start-Bar; Now 'clear'; $n = Island 'Now' $b; Move-To $n 60 20; Pump 1500; Shot 'clear-open' (Island 'Now' $b) 10; Leave $n; Pump 800
  Stop-Bar; Settings @{ edge = 'top'; brought = $true; apps = $Own; pill = @{ pattern = 'dots'; picture = 'gone.png' } }; Start-Bar; Say 'a missing picture does no harm' (-not $bar.HasExited); Now 'gone'
  if ($bar.HasExited) { "FAIL bar closed, code $($bar.ExitCode)" }
} finally { $back.Close(); Stop-Bar; Remove-Item -Recurse $box }
