# Silences one app and lets it speak again, on a second bar that is told about messages, because a test has none of its own. About half a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type 'using System;using System.Runtime.InteropServices;public class T{[StructLayout(LayoutKind.Sequential)]struct C{public IntPtr id;public int size;public IntPtr data;}[DllImport("user32.dll")]static extern IntPtr SendMessageW(IntPtr h,uint m,IntPtr w,ref C c);public static void Note(IntPtr h,string s){var b=System.Text.Encoding.UTF8.GetBytes(s);var c=new C();c.id=(IntPtr)3;c.size=b.Length;c.data=Marshal.AllocHGlobal(b.Length);Marshal.Copy(b,0,c.data,b.Length);SendMessageW(h,0x4A,IntPtr.Zero,ref c);Marshal.FreeHGlobal(c.data);}}'
$script:fails = 0
function Say($what, $ok) { if (-not $ok) { $script:fails++; Area "FAIL-$fails" 0 0 $b.Width $b.Height }; "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
function Note($s) { [T]::Note([N]::Of($bar.Id, 'BarBeside', '')[0], $s); Pump 500 }
function Parts($h) { [System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) }
function Says { @(Parts (Island 'Now' $b))[0].Current.Name }
function Hush { Pump 7600 }
# Opens the menu on the pill, uses the line that starts with these letters, and gives back a picture.
function Pick($keys, $shot) { Right (Island 'Now' $b) 60 22; Area $shot 0 0 $b.Width $b.Height; $m = @(Menus)[0]; foreach ($k in $keys) { [N]::Send($m, 0x100, $k, 0, 0); Pump 150 }; Pump 500 }
$chat = 'Acme.Chat_1a2b!App'; $mail = 'Post.Mail_1a2b!App'
try {
  Settings @{ brought = $true; mended = $true; apps = $Own }; Start-Bar
  Note "$chat|Ann|Lunch?"; Say "a message shows: $(Says)" ((Says) -like 'Ann*Lunch*')
  Pick @(0x28, 0x0D) 'menu'; $s = @((Saved).silent); $now = [math]::Floor(((Get-Date) - (Get-Date '1970-01-01')).TotalMinutes)
  Say "silent for an hour: $($s.name), $($s.until - $now) minutes, the pill says $(Says)" ($s.Count -eq 1 -and $s.app -eq $chat -and [math]::Abs($s.until - $now - 60) -le 1 -and (Says) -like '*silent until*'); Shot 'silent' (Island 'Now' $b) 10; Pump 2200
  Note "$chat|Ann|Hello again"; Say "its next message says nothing: $(Says)" ((Says) -notlike 'Ann*')
  Note "$mail|Bob|Report"; Say "another app still speaks: $(Says)" ((Says) -like 'Bob*'); Hush
  Note "$chat|Acme|Your code is 482913"; Say "a login code still comes: $(Says)" ((Says) -eq '482913'); Stop-Bar
  # The hour is over, and the other one is for good.
  Settings @{ brought = $true; mended = $true; apps = $Own; silent = @(@{ app = $chat; name = 'Chat'; until = $now - 1 }, @{ app = $mail; name = 'Mail'; until = 0 }) }; Start-Bar
  Say "after the hour only the other one is left: $((Saved).silent.name)" ("$((Saved).silent.name)" -eq 'Mail'); Note "$chat|Ann|Back"; Say "and it speaks: $(Says)" ((Says) -like 'Ann*'); Hush
  Note "$mail|Bob|Quiet"; Say "for good is for good: $(Says)" ((Says) -notlike 'Bob*')
  # The settings list it, and a click there lets it speak.
  $find = [N]::Of($bar.Id, 'BarSearch', '')[0]; ((Parts (Island 'Apps' $b)) | Where-Object { $_.Current.Name -eq 'Start' }).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 600
  foreach ($c in 'gumdrop settings'.ToCharArray()) { [void][N]::PostMessageW($find, 0x102, [IntPtr][int]$c, [IntPtr]1) }; Pump 600; Tap $find 13; Pump 900; $set = [N]::Of($bar.Id, 'BarSettings', '')[0]
  function Use($like) { $p = (Parts $set) | Where-Object { $_.Current.Name -like $like } | Select-Object -First 1; if ($p) { $p.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 500 } else { Say "nothing is called $like" $false } }
  Use 'Clock, tray, page*'; Shot 'settings' $set 6; Use 'Mail, on'; Say "unmuted in the settings: $(@((Saved).silent).Count) left" (@((Saved).silent | Where-Object { $_ }).Count -eq 0); Tap $set 27; Pump 500
  Note "$mail|Bob|Loud"; Say "it speaks again: $(Says)" ((Says) -like 'Bob*')
  Pick @(0x28, 0x28, 0x0D) 'menu-again'; Say "for good from the menu: until $((Saved).silent.until)" ("$((Saved).silent.until)" -eq '0')
} finally { Stop-Bar; Remove-Item -Recurse $box -Force -EA 0 }
