# Runs tests in Windows Sandbox, so they never touch the mouse or the windows in use: sandbox.ps1 -Exe X -Run "step17;step20;light -Song". Pictures and log.txt land in -Out. It cannot say how fast the bar is on the real PC, and has one screen.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\sandbox", [string]$Run = 'step20', [int]$Minutes = 20)
New-Item -ItemType Directory -Force "$Out\bin" | Out-Null; $Out = (Resolve-Path $Out).Path; Remove-Item "$Out\done.txt", "$Out\log.txt" -EA 0; Copy-Item $Exe "$Out\bin\gumdrop.exe"
# The sandbox has no Visual C++ runtime.
Copy-Item "$env:windir\System32\vcruntime140.dll", "$env:windir\System32\vcruntime140_1.dll" "$Out\bin" -EA 0
$lines = $Run.Split(';').Trim() | ForEach-Object { $n, $rest = $_ -split ' ', 2; "'== $_' >> C:\out\log.txt; & powershell -ExecutionPolicy Bypass -File C:\tests\$n.ps1 -Exe C:\bar\gumdrop.exe -Out C:\out $rest *>&1 | Out-File -Append C:\out\log.txt" }
Set-Content "$Out\go.ps1" (@('Copy-Item C:\out\bin C:\bar -Recurse') + $lines + "'done' > C:\out\done.txt")
$map = { param($from, $to, $read) "<MappedFolder><HostFolder>$from</HostFolder><SandboxFolder>$to</SandboxFolder><ReadOnly>$read</ReadOnly></MappedFolder>" }
Set-Content "$Out\test.wsb" "<Configuration><Networking>Disable</Networking><ClipboardRedirection>Disable</ClipboardRedirection><AudioInput>Disable</AudioInput><MappedFolders>$(& $map $PSScriptRoot 'C:\tests' 'true')$(& $map $Out 'C:\out' 'false')</MappedFolders><LogonCommand><Command>powershell -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\out\go.ps1</Command></LogonCommand></Configuration>"
Start-Process "$Out\test.wsb"
for ($i = 0; $i -lt $Minutes * 60 -and -not (Test-Path "$Out\done.txt"); $i++) { Start-Sleep 1 }
if (-not (Test-Path "$Out\done.txt")) { "not finished after $Minutes minutes" }
Get-Content "$Out\log.txt" -EA 0
