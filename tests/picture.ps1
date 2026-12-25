# Takes the picture for the readme: the pill with a song, and the board, with made-up content on a plain background.
# With -Swap it closes the Gumdrop that is running first, and starts it again at the end. About 30 seconds.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\picture", [switch]$Swap)
$Exe = [IO.Path]::GetFullPath($Exe); $Out = [IO.Path]::GetFullPath($Out)
# The helpers and the made-up song are the ones light.ps1 uses.
$light = Get-Content "$PSScriptRoot\light.ps1" -Raw -Encoding UTF8
. ([scriptblock]::Create($light.Substring($light.IndexOf('Add-Type -AssemblyName'), $light.IndexOf("if ([F]::FindWindow('BarControl'") - $light.IndexOf('Add-Type -AssemblyName'))))
Add-Type 'using System;using System.Runtime.InteropServices;public class Q{[DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);[DllImport("user32.dll")]public static extern bool PostThreadMessage(uint t,uint m,IntPtr w,IntPtr l);}'
$real = [F]::FindWindow('BarControl', $null); $again = $null
if ($real -ne [IntPtr]::Zero) {
  if (-not $Swap) { 'another bar is running, not touching it'; exit 1 }
  $p = 0; $t = [Q]::GetWindowThreadProcessId($real, [ref]$p); $old = Get-Process -Id $p; $again = $old.Path
  [void][Q]::PostThreadMessage($t, 0x12, [IntPtr]0, [IntPtr]0); [void]$old.WaitForExit(5000); Pump 1000
}
$from = $light.IndexOf('$box = Join-Path'); $to = $light.IndexOf('$player = $null; $mouse')
$box = Join-Path ([IO.Path]::GetTempPath()) "bar-picture-$PID"; $keep = $env:GUMDROP_HOME
. ([scriptblock]::Create($light.Substring($from, $to - $from)))
$player = $null; $mouse = [System.Windows.Forms.Cursor]::Position; $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $day = (Get-Date).ToString('yyyy-MM-dd'); $next = (Get-Date).AddDays(1).ToString('yyyy-MM-dd')
@{ brought = $true; size = 130; city = 'London'; bar = @('processor', 'memory', 'weather', 'date'); clocks = @('America/New_York', 'Asia/Tokyo')
  apps = @(@{ app = "|$env:WINDIR\System32\notepad.exe"; name = 'Notepad' })
  todos = @(@{ text = 'Buy milk'; done = $false }, @{ text = 'Send the invoice'; done = $false }, @{ text = 'Book the train'; done = $true })
  events = @(@{ title = 'Dentist'; at = "$next 10:15" }, @{ title = 'Walk'; at = "$next 17:00" }) } | ConvertTo-Json -Depth 5 | ForEach-Object { [IO.File]::WriteAllText("$box\settings.json", $_) }
# One row short of the whole screen, because the bar steps aside for a full-screen window.
$back = New-Object System.Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; ShowInTaskbar = $false; Bounds = (New-Object System.Drawing.Rectangle $b.Left, ($b.Top + 1), $b.Width, ($b.Height - 1)) }
$back.Add_Paint({ param($s, $e) $r = $s.ClientRectangle; $e.Graphics.FillRectangle((New-Object System.Drawing.Drawing2D.LinearGradientBrush $r, ([System.Drawing.Color]::FromArgb(255, 196, 140)), ([System.Drawing.Color]::FromArgb(150, 70, 130)), 60.0), $r) })
function Whole($name) { $i = New-Object System.Drawing.Bitmap $b.Width, ($b.Height - 1); $g = [System.Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($b.Left, $b.Top + 1, 0, 0, $i.Size); $g.Dispose(); $i.Save("$Out\$name.png"); $i.Dispose() }
function Away { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($b.Left + 1200), ($b.Top + 500); Pump 500 }
try {
  $back.Show(); $back.Activate(); Start-Song; Away; Start-Bar; Pump 5000
  $pill = [F]::Island('Now', $b.Left, $b.Right); $clock = [F]::Island('Clock', $b.Left, $b.Right); $k = [F]::GetDpiForWindow($clock) / 96
  Whole 'rest'
  Point-At $pill 100 20; Pump 1500; Whole 'pill'; Away; Pump 800
  $r = [F]::Rect($clock); Point-At $clock (($r.R - $r.L) / $k - 28) 20; Click; Pump 2500; Whole 'board'; [F]::Tap($ESC); Pump 300
  "pictures in $Out"
} finally {
  [System.Windows.Forms.Cursor]::Position = $mouse; if ($player) { $player.Dispose() }; if ($bar -and -not $bar.HasExited) { Stop-Process -Id $bar.Id -Force }; Pump 1500; $back.Close()
  Remove-Item -Recurse -Force $box -ErrorAction SilentlyContinue
  if ($again) { Remove-Item Env:GUMDROP_HOME -ErrorAction SilentlyContinue; Start-Process $again; 'started your own again' } else { $env:GUMDROP_HOME = $keep }
}
