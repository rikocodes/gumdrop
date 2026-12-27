# Checks package\sign-update.ps1 with a made-up release. It makes a key, so it runs only in Windows Sandbox. A few seconds.
param([string]$Package, [string]$Out)
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'only in Windows Sandbox'; exit 1 }
function Say($what, $ok) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
function Bytes($file) { $h = [IO.File]::ReadAllText($file); [byte[]](0..($h.Length / 2 - 1) | ForEach-Object { [Convert]::ToByte($h.Substring($_ * 2, 2), 16) }) }
$dir = "$env:TEMP\package"; Copy-Item $Package $dir -Recurse; $sign = "$dir\sign-update.ps1"; $copy = "$env:TEMP\key.pfx"
$word = ConvertTo-SecureString 'only a test' -AsPlainText -Force; $tag = 'aaaa'
# These stand in for the person, git and GitHub.
function Read-Host { $word }
function git { $global:LASTEXITCODE = 0; if ($args -contains 'ls-remote') { "$tag`trefs/tags/v1.2.3" } else { 'aaaa' } }
function Invoke-WebRequest($Uri, $OutFile, [switch]$UseBasicParsing) { [IO.File]::WriteAllText($OutFile, 'setup') }
& $sign -New -Backup $copy
$public = [Security.Cryptography.CngKey]::Import((Bytes "$dir\update.key"), [Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob)
$sha = [Security.Cryptography.SHA256]::Create(); $sum = ([BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::ASCII.GetBytes('setup'))) -replace '-').ToLower()
function Good { ([Security.Cryptography.ECDsaCng]$public).VerifyData([Text.Encoding]::ASCII.GetBytes("gumdrop 1.2.3 $sum"), (Bytes "$dir\signatures\v1.2.3.txt"), [Security.Cryptography.HashAlgorithmName]::SHA256) }
& $sign -Version 1.2.3; Say 'the signature fits the public key' (Good)
Say 'a second key is refused' $(try { [void](& $sign -New -Backup "$copy.2"); $false } catch { $true })
$tag = 'bbbb'; Say 'another tag on GitHub is refused' $(try { [void](& $sign -Version 1.2.3); $false } catch { "$_" -like '*on GitHub is bbbb*' }); $tag = 'aaaa'
$mine = Get-ChildItem Cert:\CurrentUser\My | Where-Object Subject -eq 'CN=Gumdrop updates'; Remove-Item "Cert:\CurrentUser\My\$($mine.Thumbprint)" -DeleteKey; Remove-Item "$dir\signatures\*"
Say 'without the key nothing is signed' $(try { [void](& $sign -Version 1.2.3); $false } catch { $true })
[void](Import-PfxCertificate $copy Cert:\CurrentUser\My -Password $word); & $sign -Version 1.2.3; Say 'the copy brings it back' (Good)
