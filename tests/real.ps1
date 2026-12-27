# Shared by the scripts that use the real mouse and keys, which are the only bar there and run in Windows Sandbox. They wait until the bar rests instead of a fixed time, and a check looks again for a few seconds before it fails.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
if ([N]::Of(0, 'BarControl', '').Count) { 'FAIL another bar is running, not touching it'; exit 1 }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
Add-Type 'using System;using System.Runtime.InteropServices;public class K{[DllImport("user32.dll")]static extern void keybd_event(byte k,byte s,uint f,UIntPtr e);[DllImport("user32.dll")]public static extern void mouse_event(uint f,int x,int y,int d,UIntPtr e);public static void Tap(byte k){keybd_event(k,0,0,UIntPtr.Zero);keybd_event(k,0,2,UIntPtr.Zero);}public static void With(byte m,byte k){keybd_event(m,0,0,UIntPtr.Zero);Tap(k);keybd_event(m,0,2,UIntPtr.Zero);}public static void Mouse(uint f){mouse_event(f,0,0,0,UIntPtr.Zero);}}'
$script:fails = 0
function Say($what, $ok) { if (-not $ok) { $script:fails++; Area "FAIL-$fails" 0 0 $b.Width $b.Height }; "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what$(if (-not $ok) { " (picture FAIL-$fails)" })" }
function Until($seconds, $test) { $t = [Diagnostics.Stopwatch]::StartNew(); while (-not ($r = [bool](& $test)) -and $t.Elapsed.TotalSeconds -lt $seconds) { Pump 40 }; $r }
# What is said about it is read after the wait.
function Check($what, $test, $seconds = 3) { $r = Until $seconds $test; Say (& $what) $r }
# Waits until no window of the bar has moved, grown, come or gone for a moment. $first is how long the bar may take to start.
function Still($first = 60, $rest = 140, $most = 2500) {
  Pump $first; $t = [Diagnostics.Stopwatch]::StartNew(); $was = ''; $since = 0
  while ($t.ElapsedMilliseconds -lt $most) { $now = [N]::Look($bar.Id); if ($now -ne $was) { $was = $now; $since = $t.ElapsedMilliseconds } elseif ($t.ElapsedMilliseconds - $since -ge $rest) { break }; Pump 15 }
}
# $rest: how long it must hold still. Icons of the tray and readings come a little later, so tests of the room between islands wait longer.
function Start-Bar($rest = 300) { $script:bar = Start-Process $Exe -PassThru; [void](Until 6 { @([N]::Of($bar.Id, 'BarIsland', '') | Where-Object { [N]::IsWindowVisible($_) }).Count -ge 3 }); Still 400 $rest 5000; $script:apps = Island 'Apps' $b; $script:pill = Island 'Now' $b }
function Put($x, $y) { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ([int]$x), ([int]$y); [K]::Mouse(1) }
function Point($h, $x, $y) { $r = [N]::Rect($h); $k = [N]::GetDpiForWindow($h) / 96; Put ($r.L + $x * $k) ($r.T + $y * $k); Pump 80 }
function Press($h, $x, $y) { Point $h $x $y; [K]::Mouse(2); Pump 40; [K]::Mouse(4); Still 120 }
function Away { Put ($b.Width / 2) 200; Still 300 }
function Context($h, $x) { Point $h $x 22; [K]::Mouse(8); Pump 40; [K]::Mouse(16); [void](Until 2 { @(Menus).Count }); Pump 120 }
function Open-Pill { Point $pill 60 22; [void](Until 3 { $r = [N]::Rect($pill); $r.B - $r.T -gt 90 * [N]::GetDpiForWindow($pill) / 96 }); Still }
function Parts($h) { [System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } }
# Uses the first part of a window with this name, wherever it is on its page.
function Use($h, $like) {
  $p = [System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like $like } | Select-Object -First 1
  if ($p) { $p.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Still 150 } else { Say "nothing is called $like" $false }
}
function Says { @(Parts $pill)[0] }
function Search($t) { [K]::Tap(0x5B); [void](Until 3 { $s = [N]::Of($bar.Id, 'BarSearch', ''); $s.Count -and [N]::IsWindowVisible($s[0]) }); Still; [System.Windows.Forms.SendKeys]::SendWait($t); Still 300 }
function Ask($t) { Search $t; [K]::Tap(13); Still 200 }
function Window($class) { @([N]::Of($bar.Id, $class, ''))[0] }
# Moves the clock of the sandbox to this second of the minute, so an alert is near. Never the clock of a real PC.
function Skip-To($second) { $now = Get-Date; if ($env:USERNAME -eq 'WDAGUtilityAccount' -and $now.Second -lt $second) { Set-Date $now.AddSeconds($second - $now.Second) | Out-Null } elseif ($now.Second -gt $second) { Pump ((60 - $now.Second) * 1000); Skip-To $second } }
# Small programs that each open windows with these names: 'One' has "One window".
function Programs($names) {
  Add-Type -TypeDefinition 'using System.Windows.Forms;using System.IO;class P{static void Main(string[] a){var n=Path.GetFileNameWithoutExtension(Application.ExecutablePath);if(n=="Twin")new Form{Text=n+" second",Width=300,Height=200}.Show();Application.Run(new Form{Text=n+" window",Width=300,Height=200});}}' -ReferencedAssemblies System.Windows.Forms -OutputAssembly "$box\program.exe" -OutputType WindowsApplication
  foreach ($n in $names) { Copy-Item "$box\program.exe" "$box\$n.exe"; @{ app = "|$box\$n.exe"; name = $n } }
}
function End-Programs { Get-Process -EA 0 | Where-Object { $_.Path -like "$box*" } | Stop-Process -Force -EA 0 }
# A bar that is gone before the test ends it has crashed.
function Stop-Bar { if (-not $bar) { return }; if ($bar.HasExited) { Say "the bar closed by itself, code $($bar.ExitCode)" $false } else { Stop-Process -Id $bar.Id -Force; [void]$bar.WaitForExit(3000) }; $script:bar = $null }
function End-Test { End-Programs; Stop-Bar; Pump 200; Remove-Item -Recurse $box -Force -EA 0 }
