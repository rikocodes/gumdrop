# Registers gumdrop.exe with Windows for this user, so new notifications reach it as they arrive.
# It needs Developer Mode, because the package is not signed yet. Undo with: register.ps1 -Remove
param([string]$Folder = $(if (Test-Path "$PSScriptRoot\..\gumdrop.exe") { "$PSScriptRoot\.." } else { "$PSScriptRoot\..\target\release" }), [switch]$Remove)
$ErrorActionPreference = 'Stop'
'Gumdrop', 'NewTaskbar.Bar' | ForEach-Object { Get-AppxPackage $_ } | Remove-AppxPackage # the second is its name before Gumdrop
if ($Remove) { 'removed'; exit }
Add-AppxPackage -Register "$PSScriptRoot\AppxManifest.xml" -ExternalLocation (Resolve-Path $Folder).Path
"registered: $((Get-AppxPackage Gumdrop).PackageFullName)"
