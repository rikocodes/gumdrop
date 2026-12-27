# Checks that every app pinned to the Windows taskbar arrives in Gumdrop, also for somebody whose older version missed some. Only for Windows Sandbox (sandbox.ps1), because it pins 24 programs. With -Before and an older gumdrop.exe it shows what that one finds. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap", [string]$Before = '')
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'Only in Windows Sandbox: this changes the pinned apps.'; return }
New-Item -ItemType Directory -Force $Out | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$file = "$env:APPDATA\Gumdrop\settings.json"; $key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband'
$shell = New-Object -ComObject WScript.Shell
# Programs that Windows has everywhere, each with a file of its own.
$names = @('charmap', 'cleanmgr', 'cmd', 'control', 'cttune', 'dfrgui', 'dxdiag', 'eudcedit', 'fsquirt', 'iexpress', 'magnify', 'mmc', 'msconfig', 'msinfo32', 'mspaint', 'mstsc', 'narrator', 'notepad', 'odbcad32', 'osk', 'perfmon', 'regedt32', 'resmon', 'taskmgr', 'winver', 'write', 'mobsync', 'wscript', 'sndvol', 'recdisc' | Where-Object { Test-Path "$env:SystemRoot\System32\$_.exe" } | Select-Object -First 24)
$folder = "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"
Add-Type 'using System; using System.Runtime.InteropServices; public class Ids {
  [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern int SHParseDisplayName(string n, IntPtr c, out IntPtr l, uint i, IntPtr o);
  [DllImport("shell32.dll")] static extern uint ILGetSize(IntPtr l);
  public static byte[] Of(string path) { IntPtr l; Marshal.ThrowExceptionForHR(SHParseDisplayName(path, IntPtr.Zero, out l, 0, IntPtr.Zero)); var b = new byte[ILGetSize(l)]; Marshal.Copy(l, b, 0, b.Length); return b; } }'
# Added behind what Windows itself pinned, in the form it uses. Explorer does not look at this again until it restarts.
$real = [byte[]](Get-ItemProperty $key).Favorites; $all = New-Object System.Collections.Generic.List[byte]; $all.AddRange($real); $all.RemoveAt($all.Count - 1)
$i = 0; $own = 0; while ($real[$i] -eq 0) { $i += 5 + [BitConverter]::ToInt32($real, $i + 1); $own++ }
$odd = 0
foreach ($n in $names) {
  $l = $shell.CreateShortcut("$folder\Pin $n.lnk"); $l.TargetPath = "$env:SystemRoot\System32\$n.exe"; $l.Save()
  $one = [Ids]::Of("$folder\Pin $n.lnk"); $at = [BitConverter]::ToString($one).IndexOf([BitConverter]::ToString([Text.Encoding]::Unicode.GetBytes("Pin $n.lnk"))) / 3
  # On a disk with many files, the number in front of a file name reads as a letter. Every second one gets such a number here.
  $one[$at - 2] = 0x5E * ($odd++ % 2); $one[$at - 1] = 0
  $all.Add(0); $all.AddRange([BitConverter]::GetBytes([int]$one.Length)); $all.AddRange($one)
}
$all.Add(255); Set-ItemProperty $key Favorites $all.ToArray() -Type Binary
$want = $own + $names.Count; "$want pins, $own of them from Windows itself"
function Apps($program, $json, $picture) {
  New-Item -ItemType Directory -Force (Split-Path $file) | Out-Null
  if ($json) { [IO.File]::WriteAllText($file, $json) }
  $p = Start-Process $program -ArgumentList '--beside' -PassThru; Start-Sleep 5
  $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $shot = New-Object System.Drawing.Bitmap $s.Width, $s.Height
  [System.Drawing.Graphics]::FromImage($shot).CopyFromScreen(0, 0, 0, 0, $shot.Size); $shot.Save("$Out\$picture.png")
  if ($p.HasExited) { "FAIL $picture`: it closed" | Out-Host }
  Stop-Process -Id $p.Id -Force -EA 0; Start-Sleep 1
  @(([IO.File]::ReadAllText($file) | ConvertFrom-Json).apps)
}
function Say($what, $ok) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
if ($Before) {
  $old = Apps $Before '{"language": "en"}' 'before'; "     the older version finds $($old.Count) of $want"
  $new = Apps $Exe '' 'after-update'; Say "after an update: $($new.Count) of $want" ($new.Count -eq $want)
}
$new = Apps $Exe '{"language": "en"}' 'first-start'; Say "at the first start: $($new.Count) of $want" ($new.Count -eq $want)
function Alone { @(([IO.File]::ReadAllText($file) | ConvertFrom-Json).options) -contains 'auto updates' }
Say 'new users get updates by themselves' (Alone)
Say 'in the order of Windows' (($new.name | Where-Object { $_ -like 'Pin *' }) -join ',' -eq (($names | ForEach-Object { "Pin $_" }) -join ','))
# Somebody took one off that every version had found, and one of the others was missed. Only that one comes back.
$left = @($new | Where-Object { $_.name -ne "Pin $($names[0])" -and $_.name -ne "Pin $($names[1])" })
$again = Apps $Exe (@{ language = 'en'; brought = $true; apps = $left } | ConvertTo-Json -Depth 5) 'taken-off'
Say 'others only when they choose to' (-not (Alone)); Say 'one taken off by hand stays off' ($again.name -notcontains "Pin $($names[0])"); Say 'the missed one arrives' ($again.name -contains "Pin $($names[1])")
$again = Apps $Exe (@{ language = 'en'; brought = $true; mended = $true; apps = $left } | ConvertTo-Json -Depth 5) 'later'
Say 'and that happens once' ($again.Count -eq $left.Count)
