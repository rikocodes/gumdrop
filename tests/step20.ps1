# Checks the Pill page of the settings on a second bar: the ready-made styles, a change of your own, a picture, what is saved, and what news looks like. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
$A = [System.Windows.Automation.AutomationElement]
function Named($h, $like) { $A::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like $like } | Select-Object -First 1 }
function Pick($like, $wait = 700) { $n = Named $set $like; if (-not $n) { "FAIL no '$like' on the page"; return }; $r = $n.Current.BoundingRectangle; $o = [N]::Rect($set); $k = [N]::GetDpiForWindow($set) / 96; Click $set (($r.X + $r.Width / 2 - $o.L) / $k) (($r.Y + $r.Height / 2 - $o.T) / $k); Pump $wait }
function Open-Page {
  $script:set = [N]::Of($bar.Id, 'BarSettings', '')[0]; $find = [N]::Of($bar.Id, 'BarSearch', '')[0]
  (Named (Island 'Apps' $b) 'Start').GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 600
  foreach ($c in 'gumdrop set'.ToCharArray()) { [void][N]::PostMessageW($find, 0x102, [IntPtr][int]$c, [IntPtr]1) }; Pump 600; Tap $find 13; Pump 900; Pick 'Pill, page*'
}
function To-End { foreach ($i in 1..12) { [void][N]::PostMessageW($set, 0x20A, [IntPtr](-120 * 65536), [IntPtr]0) }; Pump 700 }
# Presses a slider at one place and drags it to another, both from 0 to 1. It is still held afterwards.
function Drag($like, $from, $to) { $r = (Named $set $like).Current.BoundingRectangle; $o = [N]::Rect($set); $k = [N]::GetDpiForWindow($set) / 96; $y = ($r.Y + $r.Height / 2 - $o.T) / $k; $x = { param($v) ($r.X - $o.L) / $k + 10 + ($r.Width / $k - 20) * $v }
  $p = At $set (& $x $from) $y; [N]::Send($set, 0x201, 1, $p[0], $p[1]); Pump 100; $p = $script:p = At $set (& $x $to) $y; [N]::Send($set, 0x200, 1, $p[0], $p[1]); Pump 150 }
function Drop { [N]::Send($set, 0x202, 0, $p[0], $p[1]); Pump 1200 }
function Say($what, $ok) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
# Without App::rise the backdrop could come forward over the bar, and the pill was missing from the picture. step29.ps1 checks that.
function Now($name) { $h = Island 'Now' $b; Shot "$name-pill" $h 10; $i = [System.Drawing.Bitmap]::FromFile("$Out\$name-pill.png"); $c = $i.GetPixel($i.Width / 2, 20).ToArgb(); $i.Dispose(); if ($c -eq $back.BackColor.ToArgb()) { "FAIL no pill in $name, visible: $([N]::IsWindowVisible($h))" } }
$back = New-Object System.Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; ShowInTaskbar = $false; TopMost = $true; BackColor = [System.Drawing.Color]::FromArgb(110, 90, 130); Bounds = (New-Object System.Drawing.Rectangle $b.X, $b.Y, $b.Width, ($b.Height - 60)) } # not the whole screen, or the bar hides behind it
# A picture of its own: a sun on a slope.
New-Item -ItemType Directory -Force "$box\images" | Out-Null
$i = New-Object System.Drawing.Bitmap 600, 300; $g = [System.Drawing.Graphics]::FromImage($i); $g.Clear([System.Drawing.Color]::SteelBlue); $g.FillEllipse([System.Drawing.Brushes]::Gold, 220, 60, 160, 160); $g.FillRectangle([System.Drawing.Brushes]::SeaGreen, 0, 210, 600, 90); $g.Dispose(); $i.Save("$box\images\sun.png"); $i.Dispose()
try {
  Settings @{ edge = 'top'; brought = $true; apps = $Own }; $back.Show(); Start-Bar
  Open-Page; Shot 'pill-plain' $set 20; Now 'plain'
  foreach ($s in @('Channel', 'dots', 'static'), @('Resonance', 'threads', 'rings')) {
    Pick "$($s[0]), pill style*"; $p = (Saved).pill; Say "$($s[0]) saved: $($p.pattern), $($p.accent), $($p.arrive)" ($p.pattern -eq $s[1] -and $p.arrive -eq $s[2]); Shot "pill-$($s[0])" $set 20; Now $s[0]
  }
  Pick 'Pattern, Stripes*'; Say 'a change becomes Yours' ((Named $set 'Yours, pill style, chosen') -and (Saved).pill.pattern -eq 'stripes'); Shot 'pill-yours' $set 20; Now 'yours'
  Pick 'Plain, pill style*'; Say 'back to plain' ((Saved).pill.pattern -eq 'none'); Pick 'Yours, pill style*'; Say 'Yours is still there' ((Saved).pill.pattern -eq 'stripes')
  To-End; Shot 'pill-end' $set 20 # to the end of the page
  Pick 'When news arrives, Static*' 0; Now 'news-static'; Say 'arrival changed' ((Saved).pill.arrive -eq 'static'); Pump 1500; Pick 'When news arrives, Rings*' 0; Now 'news-rings'; Say 'arrival saved' ((Saved).pill.arrive -eq 'rings')
  $c = (Get-Process -Id $bar.Id).CPU; Pump 5000; "     processor while the page stands open: $([math]::Round(((Get-Process -Id $bar.Id).CPU - $c) / 5 * 100, 1))% of one core"
  Tap $set 27; Pump 500
  foreach ($fit in 'fill', 'left', 'right') { Stop-Bar; Settings @{ edge = 'top'; brought = $true; apps = $Own; pill = @{ pattern = 'none'; picture = 'sun.png'; show = 70; fit = $fit } }; Start-Bar; Now "picture-$fit"; if ($fit -eq 'left') { Move-To (Island 'Now' $b) 60 20; Pump 1500; Shot 'picture-open-left' (Island 'Now' $b) 10 } }
  $n = Island 'Now' $b; Move-To $n 60 20; Pump 1500; Shot 'picture-open' (Island 'Now' $b) 10; Leave $n; Pump 800
  $i = New-Object System.Drawing.Bitmap 200, 300; $g = [System.Drawing.Graphics]::FromImage($i); $g.FillEllipse([System.Drawing.Brushes]::HotPink, 10, 20, 180, 270); $g.Dispose(); $i.Save("$box\images\clear.png"); $i.Dispose()
  Stop-Bar; Settings @{ edge = 'top'; brought = $true; apps = $Own; pill = @{ pattern = 'none'; picture = 'clear.png'; fit = 'right' } }; Start-Bar; Now 'clear'; $n = Island 'Now' $b; Move-To $n 60 20; Pump 1500; Shot 'clear-open' (Island 'Now' $b) 10; Leave $n; Pump 800
  Stop-Bar; Settings @{ edge = 'top'; brought = $true; apps = $Own; pill = @{ pattern = 'dots'; picture = 'gone.png' } }; Start-Bar; Say 'a missing picture does no harm' (-not $bar.HasExited); Now 'gone'
  # A ball that rolls to the right, twelve frames of 60 ms.
  [IO.File]::WriteAllBytes("$box\images\ball.gif", [Convert]::FromBase64String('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'))
  Add-Type 'using System;using System.Runtime.InteropServices;public class Cy{[DllImport("kernel32.dll")]static extern bool QueryProcessCycleTime(IntPtr p,out ulong c);public static ulong Of(IntPtr p){ulong c;QueryProcessCycleTime(p,out c);return c;}}'
  $mhz = (Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0').'~MHz'
  function Spent { $c = [Cy]::Of($bar.Handle); Pump 5000; [int](([Cy]::Of($bar.Handle) - $c) / $mhz / 1000) }
  function Differ($x, $y) { (Get-FileHash "$Out\$x.png").Hash -ne (Get-FileHash "$Out\$y.png").Hash }
  foreach ($pic in 'sun.png', 'ball.gif') {
    Stop-Bar; Settings @{ edge = 'top'; brought = $true; apps = $Own; pill = @{ pattern = 'none'; picture = $pic; show = 100 } }; Start-Bar; Pump 1500
    foreach ($n in 1..3) { Now "$pic-$n"; Pump 170 }; $moves = (Differ "$pic-1-pill" "$pic-2-pill") -or (Differ "$pic-2-pill" "$pic-3-pill"); Say "$pic moves: $moves" ($moves -eq ($pic -eq 'ball.gif'))
    "     closed: $(Spent) ms in 5 s"; $n = Island 'Now' $b; Move-To $n 60 20; Pump 1500; Shot "$pic-open" (Island 'Now' $b) 10; "     open: $(Spent) ms in 5 s, memory $([int]((Get-Process -Id $bar.Id).PrivateMemorySize64 / 1MB)) MB"; Leave $n; Pump 800
  }
  # Blurred, larger or smaller, and moved.
  foreach ($k in @('blur', @{ blur = 60 }), @('large-left', @{ big = 100; across = 0 }), @('small-right', @{ big = 0; across = 100 }), @('moved', @{ across = 75; down = 0 })) {
    Stop-Bar; Settings @{ edge = 'top'; brought = $true; apps = $Own; pill = @{ pattern = 'none'; picture = 'sun.png'; show = 100 } + $k[1] }; Start-Bar; Now "place-$($k[0])"
  }
  Stop-Bar; Settings @{ edge = 'top'; brought = $true; apps = $Own; pill = @{ pattern = 'none'; picture = 'ball.gif'; show = 100; blur = 40; big = 70; across = 30 } }; Start-Bar; Pump 1500
  foreach ($n in 1..3) { Now "blur-gif-$n"; Pump 170 }; Say 'a blurred and moved GIF still plays' ((Differ 'blur-gif-1-pill' 'blur-gif-2-pill') -or (Differ 'blur-gif-2-pill' 'blur-gif-3-pill'))
  # The same four with the sliders themselves.
  Open-Page; To-End; Shot 'pill-sliders' $set 20
  foreach ($k in @('Picture size', 'big', 20), @('Left and right', 'across', 80), @('Up and down', 'down', 10), @('Picture blur', 'blur', 80)) { Drag "$($k[0]),*" 0.5 ($k[2] / 100); Now "held-$($k[1])"; Drop; $v = (Saved).pill.($k[1]); Say "$($k[0]) saved: $v" ([Math]::Abs($v - $k[2]) -le 1) }
  foreach ($n in 1..3) { Now "let-go-$n"; Pump 170 }; Say 'the GIF plays on after the blur slider' ((Differ 'let-go-1-pill' 'let-go-2-pill') -or (Differ 'let-go-2-pill' 'let-go-3-pill')); Tap $set 27; Pump 500
  # A window over the whole screen hides the bar, and then nothing has to move.
  $full = New-Object System.Windows.Forms.Form -Property @{ Text = 'Full'; FormBorderStyle = 'None'; StartPosition = 'Manual'; Bounds = $b; BackColor = 'Black' }; $full.Show(); $full.Activate(); Pump 2500
  if ([N]::IsWindowVisible((Island 'Now' $b))) { '     not checked: the bar did not hide' } else { $c = Spent; Say "hidden: $c ms in 5 s" ($c -lt 15) }; $full.Close(); Pump 1500
  if ($bar.HasExited) { "FAIL bar closed, code $($bar.ExitCode)" }
} finally { $back.Close(); Stop-Bar; Remove-Item -Recurse $box }
