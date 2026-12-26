# Takes the pictures for the readme from a second bar with made-up content. It never closes the bar in use or touches the mouse. About 30 seconds.
# With -NoSong it leaves out the pill, so it can run while other music plays.
# Each window is photographed by itself, so nothing else on the screen gets in. Look at them before you share them: apps.png also shows the apps that are open.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\picture", [int]$Size = 160, [switch]$NoSong)
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
# The made-up song is the one light.ps1 uses.
$light = Get-Content "$PSScriptRoot\light.ps1" -Raw -Encoding UTF8; $from = $light.IndexOf('[void][Reflection.Assembly]::LoadWithPartialName'); $to = $light.IndexOf('$player = $null; $mouse')
$player = $null; . ([scriptblock]::Create($light.Substring($from, $to - $from)))
[void][Type]::GetType('Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType=WindowsRuntime')
$manager = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
if (-not $NoSong -and @($manager.GetSessions() | Where-Object { "$($_.GetPlaybackInfo().PlaybackStatus)" -eq 'Playing' }).Count) { 'other music is playing, not touching it'; exit 1 }
Add-Type 'using System;using System.Runtime.InteropServices;public class Pw{[StructLayout(LayoutKind.Sequential)]struct D{public IntPtr What;public int Size;public IntPtr Data;}[DllImport("user32.dll")]public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint f);[DllImport("user32.dll")]static extern IntPtr SendMessageW(IntPtr h,uint m,IntPtr w,ref D d);public static void Tell(IntPtr h,string s){var b=System.Text.Encoding.Unicode.GetBytes(s);var p=Marshal.AllocHGlobal(b.Length);Marshal.Copy(b,0,p,b.Length);var d=new D{What=IntPtr.Zero,Size=b.Length,Data=p};SendMessageW(h,0x4A,IntPtr.Zero,ref d);Marshal.FreeHGlobal(p);}}'
function Shot($name, $h) { $r = [N]::Rect($h); $e = [N]::Edge($h); $i = New-Object System.Drawing.Bitmap ($r.R - $r.L + 2 * $e), ($r.B - $r.T + 2 * $e); $g = [System.Drawing.Graphics]::FromImage($i); $dc = $g.GetHdc(); [void][Pw]::PrintWindow($h, $dc, 2); $g.ReleaseHdc($dc); $g.Dispose(); $i.Save("$Out\$name.png"); "$name $($i.Width)x$($i.Height), edge $e"; $i.Dispose() }
$next = (Get-Date).AddDays(1).ToString('yyyy-MM-dd'); $day = (Get-Date).ToString('yyyy-MM-dd'); $win = "|$env:windir"
Settings @{ edge = 'top'; brought = $true; size = $Size; city = 'London'; bar = @('memory', 'weather', 'date'); clocks = @('America/New_York', 'Asia/Tokyo')
  apps = @(@{ app = "$win\explorer.exe"; name = 'File Explorer' }, @{ app = "$win\System32\notepad.exe"; name = 'Notepad' }, @{ app = "$win\System32\charmap.exe"; name = 'Character Map' }, @{ app = "$win\regedit.exe"; name = 'Registry Editor' })
  todos = @(@{ text = 'Buy milk'; done = $false }, @{ text = 'Send the invoice'; done = $false }, @{ text = 'Book the train'; done = $true })
  events = @(@{ title = 'Cinema with Sam'; at = "$day 20:30" }, @{ title = 'Dentist'; at = "$next 10:15" }, @{ title = 'Walk'; at = "$next 17:00" }) }
try {
  if (-not $NoSong) { Start-Song; $player.CommandManager.ShuffleBehavior.EnablingRule = 'Always'; $player.CommandManager.AutoRepeatModeBehavior.EnablingRule = 'Always'; Pump 1500 }; Start-Bar; Pump 5000
  $hub = [N]::Of($bar.Id, 'BarBeside', '')[0]; $pill = Island 'Now' $b; $clock = Island 'Clock' $b; $apps = Island 'Apps' $b; $find = [N]::Of($bar.Id, 'BarSearch', '')[0]; $board = [N]::Of($bar.Id, 'BarBoard', '')[0]
  if (-not $NoSong) { Shot 'rest' $pill }; Shot 'clock' $clock; Shot 'apps' $apps
  Click $clock ((End-Of $clock) - 8) 20; Pump 1800; Shot 'board' $board; Click $clock ((End-Of $clock) - 8) 20; Leave $clock; Pump 500
  if (-not $NoSong) {
    [Pw]::Tell($hub, "Maya`nI'll be there in ten minutes"); Pump 6000
    $player.PlaybackSession.Position = [TimeSpan]::FromSeconds(74); Pump 500; 
    # The way Win+N opens it, on the screen with the mouse. A mouse that is only pretended can leave again at once.
    $pill = Island 'Now' ([System.Windows.Forms.Screen]::FromPoint([System.Windows.Forms.Cursor]::Position).Bounds)
    [void][N]::PostMessageW($hub, 0x8003, [IntPtr]14, [IntPtr]0); Pump 1200
    # It opens on the list of notifications, which has real ones too. This goes back to the week.
    Click $pill (101 * $Size / 100) (269 * $Size / 100); Pump 1200; Shot 'pill' $pill; [void][N]::PostMessageW($hub, 0x8003, [IntPtr]14, [IntPtr]0); Pump 600
  }
  [void][N]::PostMessageW($hub, 0x8003, [IntPtr]0, [IntPtr]0); Pump 700; "search open: $([N]::IsWindowVisible($find))"; foreach ($c in '(240 + 60) / 4'.ToCharArray()) { [void][N]::PostMessageW($find, 0x102, [IntPtr][int]$c, [IntPtr]1); Pump 40 }; Pump 1500; Shot 'search' $find
  Tap $find 27; Pump 400
  # The settings window in three looks.
  Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase; $A = [System.Windows.Automation.AutomationElement]; $set = [N]::Of($bar.Id, 'BarSettings', '')[0]
  [void][N]::PostMessageW($hub, 0x8003, [IntPtr]0, [IntPtr]0); Pump 700; foreach ($c in 'gumdrop set'.ToCharArray()) { [void][N]::PostMessageW($find, 0x102, [IntPtr][int]$c, [IntPtr]1) }; Pump 700; Tap $find 13; Pump 2200
  foreach ($l in 'Paper', 'Candy', 'Gumdrop') {
    $r = ($A::FromHandle($set).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like "$l, look*" } | Select-Object -First 1).Current.BoundingRectangle; $o = [N]::Rect($set); $k = [N]::GetDpiForWindow($set) / 96
    Click $set (($r.X + $r.Width / 2 - $o.L) / $k) (($r.Y + $r.Height / 2 - $o.T) / $k); Leave $set; Pump 1500; Shot "look-$l" $set
  }
  if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" }
} finally { Stop-Bar; if ($player) { $player.Dispose() }; Remove-Item -Recurse $box -ErrorAction SilentlyContinue }
