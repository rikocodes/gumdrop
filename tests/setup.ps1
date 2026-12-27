# Checks setup, updating and uninstalling. It trusts a made-up GitHub and installs for real, so it runs only in Windows Sandbox. About two minutes.
# -Old and -New are setup files of two versions, -OldExe and -NewExe the programs inside them. The new one must be version -Version.
param([string]$Old, [string]$New, [string]$OldExe, [string]$NewExe, [string]$Version, [string]$Out)
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'only in Windows Sandbox'; exit 1 }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type 'using System; using System.Runtime.InteropServices; public class W { [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t); [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e); }'
[void](New-Item -ItemType Directory -Force $Out)
$dir = "$env:LOCALAPPDATA\Programs\Gumdrop"; $exe = "$dir\gumdrop.exe"
$gone = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{6F0B1C0E-6E0B-4C55-9D0C-3A3B8F6C2D71}_is1'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
function Say($what, $ok) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
function Shot($name) { $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i = New-Object System.Drawing.Bitmap 1000, 600; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen(($s.Width - 1000) / 2, $s.Height - 600, 0, 0, $i.Size); $i.Save("$Out\$name.png"); $i.Dispose() }
function Is-Same($a, $b) { (Test-Path $a) -and (Get-FileHash $a).Hash -eq (Get-FileHash $b).Hash }
function Wait-For($seconds, [scriptblock]$what) { for ($i = 0; $i -lt $seconds * 2; $i++) { if (& $what) { return $true }; Start-Sleep -Milliseconds 500 }; $false }
function Bar { [W]::FindWindowW('BarControl', $null) -ne [IntPtr]::Zero }
function Taskbar { [W]::IsWindowVisible([W]::FindWindowW('Shell_TrayWnd', $null)) }
function Install($file, $tasks) { (Start-Process $file "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /TASKS=`"$tasks`" /LOG=`"$Out\setup.log`"" -PassThru | ForEach-Object { [void]$_.Handle; $_.WaitForExit(); $_ }).ExitCode } # -Wait would wait for the bar too
function Uninstall { Start-Process "$dir\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES' -Wait; [void](Wait-For 10 { -not (Test-Path $exe) }) }
function Trusted { @(Get-ChildItem Cert:\LocalMachine\TrustedPeople | Where-Object Subject -eq 'CN=Gumdrop').Count }

# A GitHub of our own on this machine, with a certificate that only this sandbox trusts.
$c = New-SelfSignedCertificate -DnsName 'api.github.com', 'github.com' -CertStoreLocation Cert:\LocalMachine\My
$root = New-Object Security.Cryptography.X509Certificates.X509Store 'Root', 'LocalMachine'; $root.Open('ReadWrite'); $root.Add($c); $root.Close()
Add-Content "$env:windir\System32\drivers\etc\hosts" "`n127.0.0.1 api.github.com github.com"
[void](netsh http add sslcert ipport=0.0.0.0:443 certhash=$($c.Thumbprint) appid='{6F0B1C0E-6E0B-4C55-9D0C-3A3B8F6C2D71}')
function Release($sum) { @{ tag_name = "v$Version"; assets = @(@{ name = 'gumdrop-setup.exe'; digest = "sha256:$sum"; browser_download_url = "https://github.com/rikocodes/gumdrop/releases/download/v$Version/gumdrop-setup.exe" }) } | ConvertTo-Json -Depth 5 | Set-Content "$env:TEMP\release.json" }
Set-Content "$env:TEMP\server.ps1" @"
`$l = New-Object Net.HttpListener; `$l.Prefixes.Add('https://+:443/'); `$l.Start()
while (`$true) {
  `$q = `$l.GetContext(); Add-Content '$env:TEMP\asked.txt' `$q.Request.Url
  `$b = [IO.File]::ReadAllBytes(`$(if (`$q.Request.Url.AbsolutePath -like '/repos/*') { '$env:TEMP\release.json' } else { '$New' }))
  `$q.Response.ContentLength64 = `$b.Length; `$q.Response.OutputStream.Write(`$b, 0, `$b.Length); `$q.Response.Close()
}
"@
$server = Start-Process powershell "-ExecutionPolicy Bypass -File $env:TEMP\server.ps1" -WindowStyle Hidden -PassThru
function Asked($like) { @(Get-Content "$env:TEMP\asked.txt" -EA 0 | Where-Object { $_ -like $like }).Count }
# What a screen reader can read in the pill.
function Pill-Says($like) { $h = [W]::FindWindowW('BarIsland', 'Now'); if ($h -eq [IntPtr]::Zero) { return $false }; @([System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like $like }).Count -gt 0 }
function Press-Pill([switch]$Right) {
  $r = [System.Windows.Automation.AutomationElement]::FromHandle([W]::FindWindowW('BarIsland', 'Now')).Current.BoundingRectangle
  [void][W]::SetCursorPos($r.X + $r.Width / 2, $r.Y + $r.Height / 2); Start-Sleep -Milliseconds 50
  $(if ($Right) { 8, 16 } else { 2, 4 }) | ForEach-Object { [W]::mouse_event($_, 0, 0, 0, 0) }
}
try {
  Release ('0' * 64)
  Say 'setup works without Developer Mode' ((Install $Old 'notifications') -eq 0 -and -not (Get-ItemProperty HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock -EA 0).AllowDevelopmentWithoutDevLicense)
  Say 'the bar starts' (Wait-For 15 { Bar }); Start-Sleep 3
  Say 'the program, the shortcut and the entry in Installed apps are there' ((Is-Same $exe $OldExe) -and (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Gumdrop.lnk") -and (Test-Path $gone))
  Say 'it starts with Windows' ((Get-ItemProperty $run).Gumdrop -eq "`"$exe`"")
  $p = Get-AppxPackage Gumdrop; Say "registered, trusted once: $($p.PackageFullName) $($p.SignatureKind)" ($p -and (Trusted) -eq 1)
  & "$PSScriptRoot\toast.ps1"; Say 'a notification reaches the pill' (Wait-For 12 { Pill-Says 'Gumdrop test*' }); Shot 'notification'
  Say 'it finds the new version' (Wait-For 80 { (Asked '*latest') -gt 0 }); Say 'the pill offers it' (Wait-For 5 { Pill-Says "*$Version is out*" }); Shot 'offer'; Start-Sleep 8
  Press-Pill -Right; Start-Sleep 1; Shot 'menu'; $p = [System.Windows.Forms.Cursor]::Position; [void][W]::SetCursorPos($p.X + 60, $p.Y - 58); Start-Sleep -Milliseconds 200; [W]::mouse_event(2, 0, 0, 0, 0); [W]::mouse_event(4, 0, 0, 0, 0) # Update to, third from below
  Say 'the menu fetches it' (Wait-For 10 { (Asked '*setup.exe') -eq 1 }); Start-Sleep 2; Shot 'refused'
  Say 'a file with the wrong checksum is refused' ((Asked '*setup.exe') -eq 1 -and (Is-Same $exe $OldExe) -and (Bar))
  # The offer is kept, so the bar starts again to hear the right checksum.
  Press-Pill -Right; Start-Sleep 1 # an open menu must not stop setup
  Release (Get-FileHash $New).Hash; Remove-Item "$env:TEMP\asked.txt"; $before = (Get-Process gumdrop).Id
  [void](Install $New 'notifications'); Start-Sleep 1; Say 'running setup over it closes and starts the bar' ((Wait-For 15 { Bar }) -and -not (Get-Process gumdrop | Where-Object Id -in $before))
  Say 'and puts the new program there' (Is-Same $exe $NewExe)
  [void](Install $Old 'notifications'); [void](Wait-For 15 { Bar }); Remove-Item "$env:TEMP\asked.txt" -EA 0
  [void](Wait-For 80 { Pill-Says "*$Version is out*" })
  $reg = (Get-AppxPackage Gumdrop).PackageFullName
  Say 'a click on the offer updates it' ($(Press-Pill; $true) -and (Wait-For 30 { Is-Same $exe $NewExe }) -and (Wait-For 15 { Bar }))
  Say 'notifications stay on' ((Get-AppxPackage Gumdrop).PackageFullName -eq $reg -and (Trusted) -eq 1)
  Start-Sleep 3; & "$PSScriptRoot\toast.ps1"; Say 'and still reach the pill' (Wait-For 12 { Pill-Says 'Gumdrop test*' })
  # Something else holds the file, so setup has to give up.
  $hold = [IO.File]::Open("$dir\LICENSE", 'Open', 'Read', 'None'); $code = Install $New 'notifications'; $hold.Close()
  Say "when setup fails ($code), the bar comes back" ($code -ne 0 -and (Wait-For 15 { Bar }))
  Uninstall; Start-Sleep 1; Shot 'uninstalled'
  Say 'uninstalling takes everything away' (-not (Test-Path $exe) -and -not (Get-AppxPackage Gumdrop) -and (Trusted) -eq 0 -and -not (Get-ItemProperty $run -EA 0).Gumdrop -and -not (Test-Path $gone))
  Say 'and gives the Windows taskbar back' (-not (Bar) -and (Taskbar))
  Say 'settings stay' (Test-Path "$env:APPDATA\Gumdrop\settings.json")
  Say 'without notifications nothing is trusted or registered' ((Install $Old '') -eq 0 -and (Wait-For 15 { Bar }) -and (Trusted) -eq 0 -and -not (Get-AppxPackage Gumdrop))
  Uninstall
} finally { Stop-Process -Id $server.Id }
