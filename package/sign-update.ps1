# Signs a release, so that copies of Gumdrop install it by themselves. Without this they only offer it, and a click installs it.
#   sign-update.ps1 -New            makes the key, once. It stays in Windows' certificate store on this PC, and a copy with a password of yours goes to -Backup.
#   sign-update.ps1 -Version 0.9.0  after GitHub has published that release. Commit the file it writes to main.
# The private key must never get to GitHub: it is there for the day that somebody else gets into the account.
param([switch]$New, [string]$Version, [string]$Backup = "$env:USERPROFILE\Documents\gumdrop-update-key.pfx")
$ErrorActionPreference = 'Stop'
$subject = 'CN=Gumdrop updates'
$mine = @(Get-ChildItem Cert:\CurrentUser\My | Where-Object Subject -eq $subject)
function Hex($b) { ([BitConverter]::ToString($b) -replace '-').ToLower() }
if ($New) {
  if ($mine) { throw 'There is a key already. Copies in use trust only that one.' }
  if (Test-Path $Backup) { throw "$Backup is there already" }
  $word = Read-Host 'A password for the copy of the key' -AsSecureString
  if (-not $word.Length) { throw 'no password' }
  $c = New-SelfSignedCertificate -Type Custom -Subject $subject -KeyAlgorithm ECDSA_nistP256 -KeyUsage DigitalSignature -CertStoreLocation Cert:\CurrentUser\My -NotAfter (Get-Date).AddYears(50)
  [void](Export-PfxCertificate $c $Backup -Password $word)
  $public = [Security.Cryptography.X509Certificates.ECDsaCertificateExtensions]::GetECDsaPublicKey($c).Key.Export([Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob)
  [IO.File]::WriteAllText("$PSScriptRoot\update.key", (Hex $public))
  "The key is made. Keep $Backup somewhere safe outside this PC, with its password."
  return
}
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw 'Which version? Like -Version 0.9.0' }
if ($mine.Count -ne 1) { throw "There are $($mine.Count) keys here instead of one. Open the .pfx copy to bring it back." }
# The tag on GitHub has to be the one made on this PC.
$here = git -C $PSScriptRoot rev-parse "v$Version^{commit}"; if ($LASTEXITCODE) { throw "no tag v$Version here" }
$there = @(git -C $PSScriptRoot ls-remote origin "refs/tags/v$Version" "refs/tags/v$Version^{}")[-1] -split '\s' | Select-Object -First 1
if ($here -ne $there) { throw "v$Version on GitHub is $there, and here $here" }
$file = [IO.Path]::GetTempFileName()
try {
  [Net.ServicePointManager]::SecurityProtocol = 'Tls12'; $ProgressPreference = 'SilentlyContinue'
  Invoke-WebRequest "https://github.com/rikocodes/gumdrop/releases/download/v$Version/gumdrop-setup.exe" -OutFile $file -UseBasicParsing
  $text = "gumdrop $Version $((Get-FileHash $file).Hash.ToLower())"
} finally { Remove-Item $file }
$key = [Security.Cryptography.X509Certificates.ECDsaCertificateExtensions]::GetECDsaPrivateKey($mine[0])
$sign = $key.SignData([Text.Encoding]::ASCII.GetBytes($text), [Security.Cryptography.HashAlgorithmName]::SHA256)
[void](New-Item -ItemType Directory -Force "$PSScriptRoot\signatures")
[IO.File]::WriteAllText("$PSScriptRoot\signatures\v$Version.txt", (Hex $sign))
"signed: $text"
