# What the bar costs a second at rest and while the mouse moves over each part, as processor time, on a second bar that only gets messages. Under a minute. It fails when the bar never rests. Compare two builds in one sandbox, and more than once.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap", [int]$Size = 150)
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type 'using System;using System.Runtime.InteropServices;public class G{[DllImport("kernel32.dll")]static extern bool QueryProcessCycleTime(IntPtr p,out ulong c);public static ulong Of(IntPtr p){ulong c;QueryProcessCycleTime(p,out c);return c;}}'
$mhz = (Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0').'~MHz'
# `move` gets a number that goes up 60 times a second.
function Cost($name, $ms, $move) {
  $c = [G]::Of($bar.Handle); $t = [Diagnostics.Stopwatch]::StartNew(); $n = 0
  while ($t.ElapsedMilliseconds -lt $ms) { if ($move) { & $move $n; $n++ }; Start-Sleep -Milliseconds 15 }
  $bar.Refresh(); "     ${name}: $([math]::Round(([G]::Of($bar.Handle) - $c) / $mhz / 1000 / $t.ElapsedMilliseconds * 1000, 1)) ms a second, $([int]($bar.PrivateMemorySize64 / 1MB)) MB"
}
function Slide($h, $n, $from, $long, $y) { $p = At $h ($from + $long * (0.5 + 0.5 * [math]::Sin($n / 20))) $y; [N]::Send($h, 0x200, 0, $p[0], $p[1]) }
$pins = 'charmap', 'cmd', 'notepad', 'write', 'mspaint', 'regedit', 'taskmgr', 'mmc' | ForEach-Object { @{ app = "|$env:windir\System32\$_.exe"; name = $_ } }
try {
  Settings @{ brought = $true; mended = $true; size = $Size; apps = $pins; bar = @('processor', 'memory', 'network', 'date'); todos = @(@{ text = 'Buy milk'; done = $false }, @{ text = 'Call mum'; done = $false }) }
  Start-Bar; [void]$bar.Handle; Pump 4000; $apps = Island 'Apps' $b; $pill = Island 'Now' $b; $clock = Island 'Clock' $b
  $rest = Cost 'at rest' 6000; $rest; "$(if ([double]($rest -replace '.*: ([\d.]+) ms.*', '$1') -lt 30) { 'ok  ' } else { 'FAIL' }) it rests, also with a graph that has no room"
  $w = (End-Of $apps); Cost 'mouse along the apps' 4000 { param($n) Slide $apps $n 10 $w 22 }; Leave $apps; Pump 600
  $w = (End-Of $clock); Cost 'mouse along the clock' 4000 { param($n) Slide $clock $n 10 $w 22 }; Leave $clock; Pump 600
  Move-To $pill 60 20; Pump 1500; Shot 'open' $pill 10; Cost 'pill open, mouse still' 4000
  Cost 'pill open, mouse over its rows' 5000 { param($n) $p = At $pill (60 + 240 * (0.5 + 0.5 * [math]::Sin($n / 13))) (80 + 180 * (0.5 + 0.5 * [math]::Sin($n / 29))); [N]::Send($pill, 0x200, 0, $p[0], $p[1]) }; Leave $pill; Pump 1000
  $r = [N]::Rect($clock); $k = [N]::GetDpiForWindow($clock) / 96; Click $clock (($r.R - $r.L) / $k - 40) 22; Pump 1500; $board = [N]::Of($bar.Id, 'BarBoard', '')[0]; Shot 'board' $board 10
  Cost 'board open, mouse still' 4000
  Cost 'board open, mouse over it' 4000 { param($n) $p = At $board (60 + 500 * (0.5 + 0.5 * [math]::Sin($n / 13))) (60 + 300 * (0.5 + 0.5 * [math]::Sin($n / 29))); [N]::Send($board, 0x200, 0, $p[0], $p[1]) }
} finally { Stop-Bar; Remove-Item -Recurse $box -Force -EA 0 }
