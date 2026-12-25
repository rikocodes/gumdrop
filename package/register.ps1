# Registers bar.exe with Windows for this user, so new notifications reach it as they arrive.
# It needs Developer Mode, because the package is not signed yet. Undo with: register.ps1 -Remove
param([string]$Folder = "$PSScriptRoot\..\target\release", [switch]$Remove)
$ErrorActionPreference = 'Stop'
Get-AppxPackage NewTaskbar.Bar | Remove-AppxPackage
if ($Remove) { 'removed'; exit }
Add-AppxPackage -Register "$PSScriptRoot\AppxManifest.xml" -ExternalLocation (Resolve-Path $Folder).Path
"registered: $((Get-AppxPackage NewTaskbar.Bar).PackageFullName)"
