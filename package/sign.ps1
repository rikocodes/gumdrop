# Makes package\Gumdrop.msix and gumdrop.cer, which let Windows show Gumdrop your notifications. The key is thrown away
# right after, so nobody can sign anything else that this certificate would vouch for. That is why both files are kept in git
# and are made again only when AppxManifest.xml changes. Everybody then gets the administrator question once more.
# Run it in Windows Sandbox, so the key never touches a PC: sign.ps1 -Tools <Windows SDK bin\...\x64> -Out <folder>
param([Parameter(Mandatory)][string]$Tools, [string]$Out = $PSScriptRoot)
$ErrorActionPreference = 'Stop'
$box = New-Item -ItemType Directory (Join-Path ([IO.Path]::GetTempPath()) "gumdrop-$PID")
Copy-Item "$PSScriptRoot\AppxManifest.xml", "$PSScriptRoot\*.png" $box
& "$Tools\makeappx.exe" pack /o /nv /d $box /p "$Out\Gumdrop.msix"; if ($LASTEXITCODE) { throw 'makeappx' }
# For signing code only, and not able to vouch for other certificates.
$c = New-SelfSignedCertificate -Type Custom -Subject 'CN=Gumdrop' -FriendlyName Gumdrop -KeyUsage DigitalSignature -KeyExportPolicy NonExportable -CertStoreLocation Cert:\CurrentUser\My -NotAfter (Get-Date).AddYears(20) -TextExtension '2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}'
try {
  & "$Tools\signtool.exe" sign /fd SHA256 /sha1 $c.Thumbprint "$Out\Gumdrop.msix"; if ($LASTEXITCODE) { throw 'signtool' }
  [void](Export-Certificate -Cert $c -FilePath "$Out\gumdrop.cer")
} finally { Remove-Item "Cert:\CurrentUser\My\$($c.Thumbprint)" -DeleteKey; Remove-Item -Recurse $box }
"signed with $($c.Thumbprint)"
