# Checks the song in the open pill: play, skip, shuffle, repeat, dragging the line and how loud its app is, with two silent songs of its own. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
[void][Reflection.Assembly]::LoadWithPartialName('System.Runtime.WindowsRuntime')
function Await($op, $type) { $m = [WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1; $t = $m.MakeGenericMethod($type).Invoke($null, @($op)); [void]$t.Wait(5000); $t.Result }
foreach ($n in 'Windows.Media.Playback.MediaPlayer, Windows.Media.Playback', 'Windows.Media.Playback.MediaPlaybackList, Windows.Media.Playback', 'Windows.Media.Core.MediaSource, Windows.Media.Core', 'Windows.Media.Playback.MediaPlaybackItem, Windows.Media.Playback', 'Windows.Storage.StorageFile, Windows.Storage', 'Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control') { [void][Type]::GetType("$n, ContentType=WindowsRuntime") }
$manager = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
if (@($manager.GetSessions() | Where-Object { "$($_.GetPlaybackInfo().PlaybackStatus)" -eq 'Playing' }).Count) { 'other music is playing, not touching it'; exit 1 }
$size = 8000 * 200; $wav = "$box\s.wav"; $w = New-Object IO.BinaryWriter ([IO.File]::Create($wav))
$w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36 + $size)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $w.Write([int]16); $w.Write([int16]1); $w.Write([int16]1); $w.Write([int]8000); $w.Write([int]8000); $w.Write([int16]1); $w.Write([int16]8); $w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write([int]$size)
$quiet = [byte[]](,128 * 8000); foreach ($n in 1..200) { $w.Write($quiet) }; $w.Close()
$f = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($wav)) ([Windows.Storage.StorageFile])
# PowerShell does not see Add on a Windows list.
$add = [System.Collections.Generic.ICollection[Windows.Media.Playback.MediaPlaybackItem]].GetMethod('Add')
$list = New-Object Windows.Media.Playback.MediaPlaybackList
foreach ($t in 'Evening Light', 'Morning Rain') { $i = New-Object Windows.Media.Playback.MediaPlaybackItem ([Windows.Media.Core.MediaSource]::CreateFromStorageFile($f)); $d = $i.GetDisplayProperties(); $d.Type = 'Music'; $d.MusicProperties.Title = $t; $d.MusicProperties.Artist = 'Test Band'; $i.ApplyDisplayProperties($d); [void]$add.Invoke($list.Items, [object[]]@($i.PSObject.BaseObject)) }
$player = New-Object Windows.Media.Playback.MediaPlayer; $player.CommandManager.ShuffleBehavior.EnablingRule = 'Always'; $player.CommandManager.AutoRepeatModeBehavior.EnablingRule = 'Always'; $player.Source = $list
function Now { $s = $manager.GetCurrentSession(); $p = $s.GetPlaybackInfo(); [pscustomobject]@{ at = [int]$player.PlaybackSession.Position.TotalSeconds; status = "$($p.PlaybackStatus)"; shuffle = $p.IsShuffleActive; repeat = "$($p.AutoRepeatMode)"; seeks = $p.Controls.IsPlaybackPositionEnabled; title = (Await ($s.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])).Title } }
# From the window itself, so nothing in front of it gets into the picture.
Add-Type 'using System;using System.Runtime.InteropServices;public class Pw{[DllImport("user32.dll")]public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint f);}'
function Shot($name, $h) { $r = [N]::Rect($h); $e = [N]::Edge($h); $i = New-Object System.Drawing.Bitmap ($r.R - $r.L + 2 * $e), ($r.B - $r.T + 2 * $e); $g = [System.Drawing.Graphics]::FromImage($i); $dc = $g.GetHdc(); [void][Pw]::PrintWindow($h, $dc, 2); $g.ReleaseHdc($dc); $g.Dispose(); $i.Save("$Out\$name.png"); $i.Dispose() }
# The mouse as messages, held down between two places on the line.
function Drag($h, $x, $to, $y, [scriptblock]$held) { Move-To $h $x $y; $p = At $h $x $y; [N]::Send($h, 0x201, 1, $p[0], $p[1]); Pump 60; foreach ($n in 1..6) { Move-To $h ($x + ($to - $x) * $n / 6) $y }; Pump 300; & $held; $p = At $h $to $y; [N]::Send($h, 0x202, 0, $p[0], $p[1]); Pump 900 }
try {
  $player.Play(); Pump 1500; Settings @{ edge = 'top'; brought = $true; apps = $Own }; Start-Bar
  $pill = Island 'Now' $b; Move-To $pill 60 20; Pump 1500; Shot 'song-open' $pill; Now | Format-List
  Move-To $pill 250 111; Pump 400; Shot 'song-line' $pill
  Click $pill 250 111; Pump 600; "click in the middle of the line, wants 100: $((Now).at)"
  Drag $pill 250 306 111 { Shot 'song-held' $pill; "while held nothing moves yet: $((Now).at)" }; "dragged to three quarters, wants 150: $((Now).at) $((Now).title), mouse at $([System.Windows.Forms.Cursor]::Position)"
  Shot 'song-dragged' $pill
  Drag $pill 306 700 111 { }; "let go far outside, wants the end or the next song: $((Now).at) $((Now).title)"
  Drag $pill 200 -80 111 { }; "and past the start, wants 0: $((Now).at)"
  Click $pill 167 147; Pump 500; "shuffle on: $((Now).shuffle)"
  $was = (Now).title; Click $pill 335 147; Click $pill 293 147; Pump 900; "next song, wants another one: $was -> $((Now).title)"; Click $pill 335 147; Click $pill 335 147; Pump 500
  foreach ($n in 1..3) { Click $pill 335 147; Pump 500; "repeat: $((Now).repeat)"; if ($n -lt 3) { Shot "song-repeat-$n" $pill } }
  Click $pill 167 147; Pump 500; "shuffle off: $((Now).shuffle)"
  Click $pill 251 147; Pump 500; "paused: $((Now).status)"; Click $pill 250 111; Pump 600; "moves while paused, wants 100: $((Now).at)"; Shot 'song-paused' $pill; Click $pill 251 147; Pump 500; "and plays: $((Now).status)"
  $v = [System.Windows.Automation.AutomationElement]::FromHandle($pill).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition); "reader: $(($v | ForEach-Object { $_.Current.Name }) -join ' | ')"
  # How loud the player is. The bar asks Windows again every second, so a level that Windows did not take would jump back.
  function Loud { $n = [System.Windows.Automation.AutomationElement]::FromHandle($pill).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } | Where-Object { $_ -match 'Volume of .+, (\d+)%' } | Select-Object -First 1; if ($n -match '^(\w+), Volume of (.+), (\d+)%') { "$($Matches[1]) $($Matches[3])" } }
  function Say($what, $ok) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
  function Wheel($up) { [void][N]::PostMessageW($pill, 0x20A, [IntPtr]($(if ($up) { 120 } else { -120 }) * 65536), [IntPtr]0); Pump 60 }
  Say "the player has a line for its volume: $(Loud)" ((Loud) -eq 'Mute 100'); Shot 'song-loud' $pill
  Drag $pill 318 186 182 { Shot 'song-turning' $pill }; Pump 1500; Say "dragged to the middle: $(Loud)" ((Loud) -eq 'Mute 50')
  foreach ($n in 1..5) { Wheel $false }; Pump 1500; Say "five steps down with the wheel: $(Loud)" ((Loud) -eq 'Mute 40'); Wheel $true; Pump 1500; Say "and one up: $(Loud)" ((Loud) -eq 'Mute 42')
  Click $pill 27 182; Pump 1500; Say "a click on its sign makes it silent: $(Loud)" ((Loud) -eq 'Unmute 42'); Shot 'song-muted' $pill; Click $pill 27 182; Pump 1500; Say "and again gives it back: $(Loud)" ((Loud) -eq 'Mute 42')
  Drag $pill 186 700 182 { }; Pump 1200; Say "let go far outside is all the way: $(Loud)" ((Loud) -eq 'Mute 100')
  Leave $pill; Pump 900; Wheel $false; Pump 1500; Say "the wheel on the closed pill opens it first: $(Loud)" ((Loud) -eq 'Mute 100'); Wheel $false; Pump 1200; Say "and then turns it down: $(Loud)" ((Loud) -eq 'Mute 98')
  # With the keyboard: Win+N opens it, then two steps to the right are the play button.
  $hub = [N]::Of($bar.Id, 'BarBeside', '')[0]; $here = Island 'Now' ([System.Windows.Forms.Screen]::FromPoint([System.Windows.Forms.Cursor]::Position).Bounds); Leave $pill; Pump 600
  [void][N]::PostMessageW($hub, 0x8003, [IntPtr]14, [IntPtr]0); Pump 1200; Tap $here 39; Tap $here 39; Pump 300; Shot 'song-keyed' $here; Tap $here 13; Pump 600; "paused with the keyboard: $((Now).status)"
  Tap $here 13; Pump 600; "and plays again: $((Now).status)"; Tap $here 27; Pump 300
  if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" }
} finally { Stop-Bar; $player.Dispose(); Remove-Item -Recurse $box }
