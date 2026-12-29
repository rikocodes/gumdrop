# Takes the pictures for the readme from a second bar with made-up content. It never closes the bar in use or touches the mouse. About a minute.
# With -NoSong it leaves out the pill, so it can run while other music plays.
# Each window is photographed by itself, so nothing else on the screen gets in. Look at them before you share them: apps.png also shows the apps that are open.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\picture", [int]$Size = 160, [switch]$NoSong, [string]$Wall) # -Wall puts this picture on the desktop first, for its colours. Only for the sandbox
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
if ($Wall) { Add-Type 'using System.Runtime.InteropServices;public class Wl{[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern bool SystemParametersInfoW(uint a,uint b,string c,uint d);}'; [void][Wl]::SystemParametersInfoW(20, 0, $Wall, 3); [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point 5, ($b.Height - 90); Pump 2000 }
# The made-up song is the one light.ps1 uses.
$light = Get-Content "$PSScriptRoot\light.ps1" -Raw -Encoding UTF8; $from = $light.IndexOf('[void][Reflection.Assembly]::LoadWithPartialName'); $to = $light.IndexOf('$player = $null; $mouse')
$player = $null; . ([scriptblock]::Create($light.Substring($from, $to - $from)))
[void][Type]::GetType('Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType=WindowsRuntime')
$manager = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
if (-not $NoSong -and @($manager.GetSessions() | Where-Object { "$($_.GetPlaybackInfo().PlaybackStatus)" -eq 'Playing' }).Count) { 'other music is playing, not touching it'; exit 1 }
Add-Type 'using System;using System.Runtime.InteropServices;public class Pw{[StructLayout(LayoutKind.Sequential)]struct D{public IntPtr What;public int Size;public IntPtr Data;}[DllImport("user32.dll")]public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint f);[DllImport("user32.dll")]static extern IntPtr SendMessageW(IntPtr h,uint m,IntPtr w,ref D d);public static void Tell(IntPtr h,string s){var b=System.Text.Encoding.Unicode.GetBytes(s);var p=Marshal.AllocHGlobal(b.Length);Marshal.Copy(b,0,p,b.Length);var d=new D{What=IntPtr.Zero,Size=b.Length,Data=p};SendMessageW(h,0x4A,IntPtr.Zero,ref d);Marshal.FreeHGlobal(p);}public static void Tell(IntPtr h,int what,int size,IntPtr p){var d=new D{What=(IntPtr)what,Size=size,Data=p};SendMessageW(h,0x4A,IntPtr.Zero,ref d);Marshal.FreeHGlobal(p);}}'
function Shot($name, $h) { $r = [N]::Rect($h); $e = [N]::Edge($h); $i = New-Object System.Drawing.Bitmap ($r.R - $r.L + 2 * $e), ($r.B - $r.T + 2 * $e); $g = [System.Drawing.Graphics]::FromImage($i); $dc = $g.GetHdc(); [void][Pw]::PrintWindow($h, $dc, 2); $g.ReleaseHdc($dc); $g.Dispose(); $i.Save("$Out\$name.png"); "$name $($i.Width)x$($i.Height), edge $e"; $i.Dispose() }
$next = (Get-Date).AddDays(1).ToString('yyyy-MM-dd'); $day = (Get-Date).ToString('yyyy-MM-dd'); $win = "|$env:windir"
Settings @{ edge = 'top'; brought = $true; size = $Size; city = 'London'; bar = @('memory', 'weather', 'date'); clocks = @('America/New_York', 'Asia/Tokyo')
  apps = @(@{ app = "$win\explorer.exe"; name = 'File Explorer' }, @{ app = "|${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"; name = 'Edge' }, @{ app = "$win\System32\charmap.exe"; name = 'Character Map' }, @{ app = "$win\regedit.exe"; name = 'Registry Editor' })
  todos = @(@{ text = 'Buy milk'; done = $false }, @{ text = 'Send the invoice'; done = $false }, @{ text = 'Book the train'; done = $true })
  events = @(@{ title = 'Cinema with Sam'; at = "$day 20:30" }, @{ title = 'Dentist'; at = "$next 10:15" }, @{ title = 'Walk'; at = "$next 17:00" }) }
try {
  if (-not $NoSong) { Start-Song; $player.CommandManager.ShuffleBehavior.EnablingRule = 'Always'; $player.CommandManager.AutoRepeatModeBehavior.EnablingRule = 'Always'; Pump 1500 }; Start-Bar; Pump 5000
  $hub = [N]::Of($bar.Id, 'BarBeside', '')[0]; $pill = Island 'Now' $b; $clock = Island 'Clock' $b; $apps = Island 'Apps' $b; $find = [N]::Of($bar.Id, 'BarSearch', '')[0]; $board = [N]::Of($bar.Id, 'BarBoard', '')[0]
  if (-not $NoSong) { Shot 'rest' $pill }; Shot 'clock' $clock; Shot 'apps' $apps
  Click $clock ((End-Of $clock) - 8) 20; Pump 24000; Shot 'board' $board; Click $clock ((End-Of $clock) - 8) 20; Leave $clock; Pump 500
  if (-not $NoSong) {
    [Pw]::Tell($hub, "Maya`nI'll be there in ten minutes"); Pump 6000
    $player.PlaybackSession.Position = [TimeSpan]::FromSeconds(74); Pump 500; 
    # The way Win+N opens it, on the screen with the mouse. A mouse that is only pretended can leave again at once.
    $pill = Island 'Now' ([System.Windows.Forms.Screen]::FromPoint([System.Windows.Forms.Cursor]::Position).Bounds)
    [void][N]::PostMessageW($hub, 0x8003, [IntPtr]14, [IntPtr]0); Pump 1200
    # It opens on the list of notifications, which has real ones too. This goes back to the week.
    Click $pill (101 * $Size / 100) (269 * $Size / 100); Pump 1200; Shot 'pill' $pill; Shot 'clock' $clock; [void][N]::PostMessageW($hub, 0x8003, [IntPtr]14, [IntPtr]0); Pump 600
  }
  [void][N]::PostMessageW($hub, 0x8003, [IntPtr]0, [IntPtr]0); Pump 700; "search open: $([N]::IsWindowVisible($find))"; foreach ($c in '(240 + 60) / 4'.ToCharArray()) { [void][N]::PostMessageW($find, 0x102, [IntPtr][int]$c, [IntPtr]1); Pump 40 }; Pump 1500; Shot 'search' $find
  Tap $find 27; Pump 400
  # The settings window in three looks. By the mouse, because the keyboard leaves a ring.
  function Pick($like) {
    $r = ($A::FromHandle($set).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like $like } | Select-Object -First 1).Current.BoundingRectangle; $o = [N]::Rect($set); $k = [N]::GetDpiForWindow($set) / 96
    Click $set (($r.X + $r.Width / 2 - $o.L) / $k) (($r.Y + $r.Height / 2 - $o.T) / $k); Leave $set; Pump 1500
  }
  Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase; $A = [System.Windows.Automation.AutomationElement]; $set = [N]::Of($bar.Id, 'BarSettings', '')[0]
  [void][N]::PostMessageW($hub, 0x8003, [IntPtr]0, [IntPtr]0); Pump 700; foreach ($c in 'gumdrop set'.ToCharArray()) { [void][N]::PostMessageW($find, 0x102, [IntPtr][int]$c, [IntPtr]1) }; Pump 700; Tap $find 13; Pump 2200
  foreach ($l in 'Paper', 'Candy', 'Gumdrop') {
    Pick "$l, look*"; Shot "look-$l" $set
  }
  # The Pill page, and a pill in each pattern.
  Pick 'Pill, page*'; Pick 'Resonance, pill style*'; Shot 'page-pill' $set; Pick 'Channel, pill style*'; Pick 'Widgets, page*'; Shot 'page-widgets' $set; Tap $set 27; Pump 800; $kept = Saved
  # A few widgets with their cards. The forecast needs the internet.
  $names = 'forecast', 'habits', 'year progress', 'moon', 'pomodoro'; $were = $kept.bar; $kept.bar = $names
  $kept | Add-Member -Force habits @(@{ name = 'Read'; last = [int]([datetime]::Now.Date - [datetime]'1970-01-01').TotalDays; run = 12 }, @{ name = 'Walk'; last = [int]([datetime]::Now.Date - [datetime]'1970-01-01').TotalDays - 1; run = 4 })
  Stop-Bar; Settings $kept; Start-Bar; Pump 6000; $clock = Island 'Clock' $b; Shot 'bar-widgets' $clock
  foreach ($i in 0..4) { @($A::FromHandle($clock).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition))[$i].GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 2500; $card = [N]::Of($bar.Id, 'BarBoard', '')[0]; Leave $card; Shot "card-$($names[$i])" $card; Tap $card 27; Pump 700 }
  $kept.bar = $were
  # Earbuds that connect. The second bar is told so.
  $pill = Island 'Now' $b; $kept.pill = $null; Stop-Bar; Settings $kept; if (-not $NoSong) { $player.Pause() }; Start-Bar; Pump 1500; $pill = Island 'Now' $b
  $m = [Text.Encoding]::UTF8.GetBytes([char]0xE7F6 + '|My earbuds|64'); $p = [Runtime.InteropServices.Marshal]::AllocHGlobal($m.Length); [Runtime.InteropServices.Marshal]::Copy($m, 0, $p, $m.Length); [Pw]::Tell(([N]::Of($bar.Id, 'BarBeside', '')[0]), 2, $m.Length, $p); Pump 2600; Shot 'earbuds' $pill
  if (-not $NoSong) { $player.Play(); foreach ($n in 'dots', 'threads', 'stripes') { Stop-Bar; $kept.pill = @{ pattern = $n }; Settings $kept; Start-Bar; Pump 3500; Shot "song-$n" (Island 'Now' $b) } }
  if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" }
} finally { Stop-Bar; if ($player) { $player.Dispose() }; Remove-Item -Recurse $box -ErrorAction SilentlyContinue }
