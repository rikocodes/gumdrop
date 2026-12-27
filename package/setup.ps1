# Builds gumdrop-setup.exe from a finished gumdrop.exe. Needs Inno Setup 6.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\setup", [string]$Version = ([regex]'(?m)^version = "(.+)"').Match((Get-Content "$PSScriptRoot\..\Cargo.toml" -Raw)).Groups[1].Value)
$ErrorActionPreference = 'Stop'
$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 is not installed' }
[void](New-Item -ItemType Directory -Force "$Out\licenses")
$crate = Get-ChildItem "$env:USERPROFILE\.cargo\registry\src\*\windows-0.62*" -Directory | Select-Object -First 1
Copy-Item "$crate\license-mit" "$Out\licenses\windows-rs-MIT.txt"
$print = (New-Object Security.Cryptography.X509Certificates.X509Certificate2 "$PSScriptRoot\gumdrop.cer").Thumbprint
& $iscc /Q "/DVersion=$Version" "/DExe=$((Resolve-Path $Exe).Path)" "/DLicenses=$((Resolve-Path "$Out\licenses").Path)" "/DPrint=$print" "/O$((Resolve-Path $Out).Path)" "$PSScriptRoot\gumdrop.iss"
if ($LASTEXITCODE) { throw 'ISCC' }
"$Out\gumdrop-setup.exe"
