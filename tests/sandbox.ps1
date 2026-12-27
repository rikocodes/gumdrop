# Runs tests in Windows Sandbox, so they never touch the mouse or the windows in use: sandbox.ps1 -Exe X -Run "step17;step20;light -Song". log.txt lands in -Out, the pictures in a folder there for each test. -Mic lends it the microphone. It cannot say how fast the bar is on the real PC, and has one screen.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\sandbox", [string]$Run = 'step20', [int]$Minutes = 20, [switch]$Mic)
New-Item -ItemType Directory -Force "$Out\bin" | Out-Null; $Out = (Resolve-Path $Out).Path; Remove-Item "$Out\done.txt", "$Out\log.txt" -EA 0; Copy-Item $Exe "$Out\bin\gumdrop.exe"
$lines = $Run.Split(';').Trim() | ForEach-Object { $n, $rest = $_ -split ' ', 2; "'== $_' >> C:\out\log.txt; & powershell -ExecutionPolicy Bypass -File C:\tests\$n.ps1 -Exe C:\bar\gumdrop.exe -Out C:\out\$($_ -replace '\W+', '-') $rest *>&1 | Out-File -Append C:\out\log.txt" }
# Windows turns animations off in a remote window, and then nothing in the bar moves. This turns them on inside the sandbox only.
$moving = "Add-Type 'using System;using System.Runtime.InteropServices;public class M{[DllImport(""user32.dll"")]public static extern bool SystemParametersInfo(uint a,uint b,IntPtr c,uint d);}'; 'animations on: ' + [M]::SystemParametersInfo(0x1043, 0, [IntPtr]1, 0) > C:\out\log.txt"
Set-Content "$Out\go.ps1" (@('Copy-Item C:\out\bin C:\bar -Recurse; New-Item -ItemType Directory C:\target, $env:APPDATA\Gumdrop -Force; Set-Content $env:APPDATA\Gumdrop\settings.json ''{"language": "en"}''', $moving) + $lines + "'done' > C:\out\done.txt")
$map = { param($from, $to, $read) "<MappedFolder><HostFolder>$from</HostFolder><SandboxFolder>$to</SandboxFolder><ReadOnly>$read</ReadOnly></MappedFolder>" }
Set-Content "$Out\test.wsb" "<Configuration><Networking>Disable</Networking><ClipboardRedirection>Disable</ClipboardRedirection><AudioInput>$(if ($Mic) { 'Enable' } else { 'Disable' })</AudioInput><MappedFolders>$(& $map $PSScriptRoot 'C:\tests' 'true')$(& $map $Out 'C:\out' 'false')</MappedFolders><LogonCommand><Command>powershell -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\out\go.ps1</Command></LogonCommand></Configuration>"
Start-Process "$Out\test.wsb"
for ($i = 0; $i -lt $Minutes * 60 -and -not (Test-Path "$Out\done.txt"); $i++) { Start-Sleep 1 }
if (-not (Test-Path "$Out\done.txt")) { "not finished after $Minutes minutes" }
Get-Content "$Out\log.txt" -EA 0
