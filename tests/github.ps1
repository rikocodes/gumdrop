# Shared by setup.ps1 and alone.ps1, only in Windows Sandbox. Needs $New, the setup file it hands out, and $Version. A signature is there once $env:TEMP\sign.txt is.
# A GitHub of our own on this machine, with a certificate that only this sandbox trusts.
$c = New-SelfSignedCertificate -DnsName 'api.github.com', 'github.com', 'raw.githubusercontent.com' -CertStoreLocation Cert:\LocalMachine\My
$root = New-Object Security.Cryptography.X509Certificates.X509Store 'Root', 'LocalMachine'; $root.Open('ReadWrite'); $root.Add($c); $root.Close()
Add-Content "$env:windir\System32\drivers\etc\hosts" "`n127.0.0.1 api.github.com github.com raw.githubusercontent.com"
[void](netsh http add sslcert ipport=0.0.0.0:443 certhash=$($c.Thumbprint) appid='{6F0B1C0E-6E0B-4C55-9D0C-3A3B8F6C2D71}')
# $hours since it came out.
function Release($sum, $hours = 0) { $out = [DateTime]::UtcNow.AddHours(-$hours).ToString("yyyy-MM-ddTHH:mm:ssZ"); @{ tag_name = "v$Version"; published_at = $out; assets = @(@{ created_at = $out; name = 'gumdrop-setup.exe'; digest = "sha256:$sum"; browser_download_url = "https://github.com/rikocodes/gumdrop/releases/download/v$Version/gumdrop-setup.exe" }) } | ConvertTo-Json -Depth 5 | Set-Content "$env:TEMP\release.json" }
Set-Content "$env:TEMP\server.ps1" @"
`$l = New-Object Net.HttpListener; `$l.Prefixes.Add('https://+:443/'); `$l.Start()
while (`$true) {
  `$q = `$l.GetContext(); Add-Content '$env:TEMP\asked.txt' `$q.Request.Url
  if (`$q.Request.Url.AbsolutePath -like '*/signatures/*' -and -not (Test-Path '$env:TEMP\sign.txt')) { `$q.Response.StatusCode = 404; `$q.Response.Close(); continue }
  `$b = [IO.File]::ReadAllBytes(`$(if (`$q.Request.Url.AbsolutePath -like '/repos/*') { '$env:TEMP\release.json' } elseif (`$q.Request.Url.AbsolutePath -like '*/signatures/*') { '$env:TEMP\sign.txt' } else { '$New' }))
  `$q.Response.ContentLength64 = `$b.Length; `$q.Response.OutputStream.Write(`$b, 0, `$b.Length); `$q.Response.Close()
}
"@
$server = Start-Process powershell "-ExecutionPolicy Bypass -File $env:TEMP\server.ps1" -WindowStyle Hidden -PassThru
function Asked($like) { @(Get-Content "$env:TEMP\asked.txt" -EA 0 | Where-Object { $_ -like $like }).Count }
