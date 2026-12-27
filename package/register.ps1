# Registers gumdrop.exe with Windows for this user, so it can show the notifications of other apps. Undo with: register.ps1 -Remove
# Windows asks for an administrator once, to trust the certificate of Gumdrop.msix. Its key no longer exists, see sign.ps1.
param([string]$Folder = $(if (Test-Path "$PSScriptRoot\..\gumdrop.exe") { "$PSScriptRoot\.." } else { "$PSScriptRoot\..\target\release" }), [switch]$Remove)
$ErrorActionPreference = 'Stop'
$print = (New-Object Security.Cryptography.X509Certificates.X509Certificate2 "$PSScriptRoot\gumdrop.cer").Thumbprint
function Set-Trust([string]$Arguments) { $p = Start-Process "$env:windir\System32\certutil.exe" $Arguments -Verb RunAs -WindowStyle Hidden -Wait -PassThru; if ($p.ExitCode) { throw "certutil: $($p.ExitCode)" } }
$trusted = Test-Path "Cert:\LocalMachine\TrustedPeople\$print"
if (-not $Remove -and -not $trusted) { Set-Trust "-addstore TrustedPeople `"$PSScriptRoot\gumdrop.cer`"" }
'Gumdrop', 'NewTaskbar.Bar' | ForEach-Object { Get-AppxPackage $_ } | Remove-AppxPackage # the second is its name before Gumdrop
if ($Remove) { if ($trusted) { Set-Trust "-delstore TrustedPeople $print" }; 'removed'; exit }
Add-AppxPackage "$PSScriptRoot\Gumdrop.msix" -ExternalLocation (Resolve-Path $Folder).Path
"registered: $((Get-AppxPackage Gumdrop).PackageFullName)"
