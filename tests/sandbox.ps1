# Runs tests in Windows Sandbox: sandbox.ps1 -Exe X -Run "step17;step20;light -Song". Its window is minimised, because one in front hands every move of the mouse inside it on to the real mouse. log.txt lands in -Out, the pictures in a folder there for each test. -Mic lends it the microphone, -Net the internet, -Keep leaves it open. It cannot say how fast the bar is on the real PC, and has one screen. A test that writes a size such as 1800x1000 to C:\out\size.txt gets about that resolution, until it takes the file away. The exit code is the number of failures.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\sandbox", [string]$Run = 'step20', [int]$Minutes = 20, [switch]$Mic, [switch]$Net, [switch]$Keep)
if ((wsb list --raw | ConvertFrom-Json).WindowsSandboxEnvironments.Count) { 'a sandbox is open already, and there can be only one'; exit 1 }
Add-Type @'
using System; using System.Diagnostics; using System.Runtime.InteropServices;
public class Host {
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each f, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr h, int n);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f);
  /// The screen inside follows the size of the window, but not while it is minimised. So it stands far outside of every screen for that, and never in front.
  public static void Size(int w, int t) { foreach (var p in Process.GetProcessesByName("WindowsSandboxRemoteSession")) EnumWindows((h, l) => { uint o; GetWindowThreadProcessId(h, out o); if (o == p.Id && IsWindowVisible(h)) { if (IsIconic(h)) ShowWindowAsync(h, 4); SetWindowPos(h, (IntPtr)1, -12000, -12000, w, t, 0x10); } return true; }, IntPtr.Zero); }
  /// Minimises every window of the sandbox, and tells how many there are and how many of them are down.
  public static int[] Down() { int all = 0, down = 0; foreach (var p in Process.GetProcessesByName("WindowsSandboxRemoteSession")) EnumWindows((h, l) => { uint o; GetWindowThreadProcessId(h, out o); if (o == p.Id && IsWindowVisible(h)) { all++; if (IsIconic(h)) down++; else ShowWindowAsync(h, 6); } return true; }, IntPtr.Zero); return new[] { all, down }; }
}
'@
New-Item -ItemType Directory -Force "$Out\bin" | Out-Null; $Out = (Resolve-Path $Out).Path; Remove-Item "$Out\done.txt", "$Out\log.txt", "$Out\size.txt" -EA 0; Copy-Item $Exe "$Out\bin\gumdrop.exe"
$lines = $Run.Split(';').Trim() | ForEach-Object { $n, $rest = $_ -split ' ', 2; "'== $_' >> C:\out\log.txt; `$t = Get-Date; `$w = [Diagnostics.Stopwatch]::StartNew(); & powershell -ExecutionPolicy Bypass -File C:\tests\$n.ps1 -Exe C:\bar\gumdrop.exe -Out C:\out\$($_ -replace '\W+', '-') $rest *>&1 | Out-File -Append C:\out\log.txt; if (`$LASTEXITCODE) { 'FAIL $_ stopped before its end' >> C:\out\log.txt }; ""     `$([int]`$w.Elapsed.TotalSeconds) s"" >> C:\out\log.txt" }
# Windows turns animations off in a remote window, and then nothing in the bar moves. This turns them on inside the sandbox only.
$moving = "Add-Type 'using System;using System.Runtime.InteropServices;public class M{[DllImport(""user32.dll"")]public static extern bool SystemParametersInfo(uint a,uint b,IntPtr c,uint d);}'; 'animations on: ' + [M]::SystemParametersInfo(0x1043, 0, [IntPtr]1, 0) > C:\out\log.txt"
Set-Content "$Out\go.ps1" (@('Copy-Item C:\out\bin C:\bar -Recurse; New-Item -ItemType Directory C:\target, $env:APPDATA\Gumdrop -Force; Set-Content $env:APPDATA\Gumdrop\settings.json ''{"language": "en"}''', $moving) + $lines + "'done' > C:\out\done.txt")
$map = { param($from, $to, $read) "<MappedFolder><HostFolder>$from</HostFolder><SandboxFolder>$to</SandboxFolder><ReadOnly>$read</ReadOnly></MappedFolder>" }
$config = "<Configuration><Networking>$(if ($Net) { 'Enable' } else { 'Disable' })</Networking><ClipboardRedirection>Disable</ClipboardRedirection><AudioInput>$(if ($Mic) { 'Enable' } else { 'Disable' })</AudioInput><MappedFolders>$(& $map $PSScriptRoot 'C:\tests' 'true')$(& $map $Out 'C:\out' 'false')</MappedFolders></Configuration>"
$took = [Diagnostics.Stopwatch]::StartNew()
# Now and then a sandbox never signs in, and then another one does.
foreach ($try in 1..3) {
  $id = (wsb start --raw -c $config | ConvertFrom-Json).Id; if (-not $id) { 'the sandbox does not start'; exit 1 }
  Start-Process wsb "connect --id $id" -WindowStyle Hidden; $t = [Diagnostics.Stopwatch]::StartNew(); $in = $false
  while (-not $in -and $t.Elapsed.TotalSeconds -lt 45) { $d = [Host]::Down(); if ($d[0] -and $d[0] -eq $d[1]) { wsb exec --id $id -r ExistingLogin -c 'cmd /c exit 0' *> $null; $in = $LASTEXITCODE -eq 0 }; Start-Sleep -Milliseconds 50 }
  if ($in) { break }; wsb stop --id $id
}
if (-not $in) { 'the sandbox never signed in'; exit 1 }
try {
  $go = Start-Process wsb "exec --id $id -r ExistingLogin -c `"powershell -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\out\go.ps1`"" -PassThru -WindowStyle Hidden
  while ($took.Elapsed.TotalMinutes -lt $Minutes -and -not $go.HasExited -and -not (Test-Path "$Out\done.txt")) { if ("$(Get-Content "$Out\size.txt" -EA 0)" -match '^(\d+)x(\d+)$') { [Host]::Size($Matches[1], $Matches[2]) } else { [void][Host]::Down() }; Start-Sleep -Milliseconds 200 }
} finally { if ($Keep) { "still open: wsb stop --id $id" } else { wsb stop --id $id } }
$log = @(Get-Content "$Out\log.txt" -EA 0); $log; $bad = @($log -match '^FAIL').Count
if (-not (Test-Path "$Out\done.txt")) { $bad++; "FAIL not finished after $([int]$took.Elapsed.TotalSeconds) s" }
"$(@($log -match '^ok').Count) ok, $bad failed, $([int]$took.Elapsed.TotalSeconds) s"; exit $bad
