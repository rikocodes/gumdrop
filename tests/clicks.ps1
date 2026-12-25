# Clicks a to-do on the board many times and counts misses, noting when someone else moved the mouse. About 40 seconds.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [int]$Times = 60)
$src = Get-Content "$PSScriptRoot\step5.ps1" -Raw
$from = $src.IndexOf('Add-Type -AssemblyName'); $to = $src.IndexOf('if ([F]::FindWindow(''BarControl''')
$Out = $env:TEMP; . ([scriptblock]::Create($src.Substring($from, $to - $from)))
if ([F]::FindWindow('BarControl', $null) -ne [IntPtr]::Zero) { 'another bar is running, not touching it'; exit 1 }
$box = Join-Path $env:TEMP "bar-clicks-$PID"; New-Item -ItemType Directory $box | Out-Null; $env:GUMDROP_HOME = $box
[IO.File]::WriteAllText("$box\settings.json", '{"todos": [{"text": "a", "done": false}]}')
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $mouse = [System.Windows.Forms.Cursor]::Position
Start-Bar
try {
  $clock = [F]::Island('Clock', $b.Left, $b.Right); $r = [F]::Rect($clock); $k = [F]::GetDpiForWindow($clock) / 96
  Point-At $clock (($r.R - $r.L) / $k - 28) 20; Click; $board = [F]::FindWindow('BarBoard', 'Board'); Pump 300
  $done = $false; $missed = 0; $moved = 0; $front = 0
  foreach ($i in 1..$Times) {
    Point-At $board (340 + $i % 40) (12 + 3 * 92 + 48); $was = [System.Windows.Forms.Cursor]::Position
    [F]::Mouse(2); Pump 30; [F]::Mouse(4); Pump 200
    $now = (Saved).todos[0].done
    if ($now -eq $done) { $missed++; if ([System.Windows.Forms.Cursor]::Position -ne $was) { $moved++ }; if ([F]::GetForegroundWindow() -ne $board) { $front++ } }
    $done = $now
  }
  "$Times clicks, $missed missed ($moved with the mouse moved by someone, $front with the board no longer in front)"
} finally { [System.Windows.Forms.Cursor]::Position = $mouse; Stop-Process -Id $bar.Id -Force; Remove-Item -Recurse $box; Start-Sleep 1 }
