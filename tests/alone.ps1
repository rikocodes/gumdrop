# Checks updates that install by themselves. Like setup.ps1 it trusts a made-up GitHub, so it runs only in Windows Sandbox. About five minutes, three of them because nobody may touch the PC.
# Both versions need a test key in package\update.key, and -Sign is the signature of -New by it.
param([string]$Old, [string]$New, [string]$OldExe, [string]$NewExe, [string]$Version, [string]$Sign, [string]$Out)
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'only in Windows Sandbox'; exit 1 }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type 'using System; using System.Runtime.InteropServices; public class W { [StructLayout(LayoutKind.Sequential)] struct L { public uint S, T; } [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref L l); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t); [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e); [DllImport("user32.dll")] public static extern bool LockWorkStation(); public static double Idle() { var l = new L { S = 8 }; GetLastInputInfo(ref l); return unchecked((uint)Environment.TickCount - l.T) / 1000.0; } }'
[void](New-Item -ItemType Directory -Force $Out)
$exe = "$env:LOCALAPPDATA\Programs\Gumdrop\gumdrop.exe"; $file = "$env:APPDATA\Gumdrop\settings.json"; $sum = (Get-FileHash $New).Hash
function Say($what, $ok) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
function Shot($name) { $s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i = New-Object System.Drawing.Bitmap 1000, 600; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen(($s.Width - 1000) / 2, $s.Height - 600, 0, 0, $i.Size); $i.Save("$Out\$name.png"); $i.Dispose() }
function Wait-For($seconds, [scriptblock]$what) { for ($i = 0; $i -lt $seconds * 2; $i++) { if (& $what) { return $true }; Start-Sleep -Milliseconds 500 }; $false }
function Is-New { (Test-Path $exe) -and (Get-FileHash $exe -EA 0).Hash -eq (Get-FileHash $NewExe).Hash }
function Hub { [W]::FindWindowW('BarControl', $null) }
function Saved { Get-Content $file -Raw | ConvertFrom-Json }
function Pill-Says($like) { $h = [W]::FindWindowW('BarIsland', 'Now'); if ($h -eq [IntPtr]::Zero) { return $false }; @([System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like $like }).Count -gt 0 }
function Quit-Bar { if ((Hub) -ne [IntPtr]::Zero) { [void][W]::PostMessageW((Hub), 0x800E, 0, 0) }; [void](Wait-For 10 { -not (Get-Process gumdrop -EA 0) }) }
function Start-Bar { Remove-Item "$env:TEMP\asked.txt" -EA 0; Start-Process explorer $exe; [void](Wait-For 15 { (Hub) -ne [IntPtr]::Zero }); Start-Sleep 3 }
# The bar looks after a minute and thinks about installing once a minute. These are its own timers, only sooner.
function Look { [void][W]::PostMessageW((Hub), 0x113, 18, 0); [void](Wait-For 10 { (Asked '*latest') -gt 0 }); Start-Sleep 1 }
function Minute { [void][W]::PostMessageW((Hub), 0x113, 1, 0); Start-Sleep 4 }
function Setups { @(Get-Process gumdrop-setup* -EA 0).Count + (Asked '*setup.exe') }
function Touch { [W]::mouse_event(1, 3, 3, 0, 0); [W]::mouse_event(1, -3, -3, 0, 0) }
function Put-Old { Quit-Bar; Start-Process $Old '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /TASKS=""' ; [void](Wait-For 40 { (Hub) -ne [IntPtr]::Zero }); Start-Sleep 3; Quit-Bar }
. "$PSScriptRoot\github.ps1"
try {
  Release $sum 48
  [void](New-Item -ItemType Directory -Force (Split-Path $file)); Set-Content $file '{"language": "en"}'; Put-Old
  Say "new users start with it on: $((Saved).options)" ((Saved).options -contains 'auto updates')
  Start-Bar; Touch; Look; Say 'the pill says that it comes by itself' (Wait-For 5 { Pill-Says '*Installs by itself later*' }); Shot 'offer'
  Minute; Say "in use ($([int][W]::Idle()) s), so it waits" (-not (Asked '*signatures*') -and -not (Setups))
  while ([W]::Idle() -lt 185) { Start-Sleep 1 }
  Minute; Say 'nobody there, but without a signature it stays' ((Asked '*signatures*') -eq 1 -and -not (Setups))
  Minute; Say 'and it does not ask every minute' ((Asked '*signatures*') -eq 1)
  Quit-Bar; Set-Content "$env:TEMP\sign.txt" ('0' * 128) -NoNewline; Start-Bar; Look; Minute; Say 'a wrong signature does not help' ((Asked '*signatures*') -eq 1 -and -not (Setups))
  Copy-Item $Sign "$env:TEMP\sign.txt" -Force
  Quit-Bar; Release $sum 23; Start-Bar; Look; Minute; Say 'out for 23 hours, so it waits' (-not (Asked '*signatures*'))
  Quit-Bar; Release $sum 48; $keep = Get-Content $file -Raw; Set-Content $file '{"brought": true, "language": "en"}'
  Start-Bar; Look; Minute; Say 'someone who had it before has to click' ((Pill-Says '*Click to install it*') -and -not (Asked '*signatures*'))
  Quit-Bar; Set-Content $file $keep; Start-Bar; Look
  $full = Start-Process powershell '-Command "Add-Type -A System.Windows.Forms; $f = New-Object Windows.Forms.Form -Property @{ Text = ''film''; FormBorderStyle = ''None''; WindowState = ''Maximized''; TopMost = $true }; $f.ShowDialog()"' -PassThru -WindowStyle Hidden; Start-Sleep 6
  Minute; Say 'something is fullscreen, so it waits' (-not (Asked '*signatures*')); Stop-Process -Id $full.Id; Start-Sleep 2
  Remove-Item "$env:TEMP\asked.txt" -EA 0
  Release $sum 47; Minute; Say 'the release changed since it was found, so it waits' ((Asked '*latest') -eq 1 -and -not (Asked '*signatures*')); Release $sum 48
  # Setup cannot finish while something holds a file.
  Quit-Bar; $hold = [IO.File]::Open($exe, 'Open', 'Read', 'Read'); Release $sum 48; Start-Bar; Look; $was = (Get-Process gumdrop).Id
  Minute; Say 'setup fails, and the bar comes back' ((Wait-For 40 { (Hub) -ne [IntPtr]::Zero -and -not (Get-Process gumdrop | Where-Object Id -in $was) }) -and -not (Is-New)); $hold.Close(); Start-Sleep 3
  Remove-Item "$env:TEMP\asked.txt" -EA 0; Look; Minute; Say 'it is not tried again, but a click can' ((Saved).tried -eq $Version -and (Pill-Says '*Click to install it*') -and -not (Asked '*signatures*'))
  Quit-Bar; Set-Content $file $keep; Start-Bar; Look; Minute
  Say 'signed, two days old and nobody there: it installs' ((Wait-For 40 { Is-New }) -and (Wait-For 15 { (Hub) -ne [IntPtr]::Zero })); Start-Sleep 4
  Say "no administrator question ($([int][W]::Idle()) s without anyone)" (-not (Get-Process consent, certutil -EA 0))
  Minute; Say 'nobody sees the news yet' (-not (Pill-Says '*is installed*'))
  Touch; Minute; Say 'who comes back is told what is new' (Pill-Says "*$Version is installed*coffee*"); Shot 'news'; Start-Sleep 8
  Say 'once' ((Saved).tried -eq ''); Minute; Say 'and not again' (-not (Pill-Says '*is installed*coffee*'))
  # Locked, right after someone was there.
  Put-Old; Set-Content $file $keep; Start-Bar; Touch; Look; Minute; Say 'someone is there again, so it waits' (-not (Setups))
  "locked: $([W]::LockWorkStation())"; Start-Sleep 3; Minute; Say 'locked: it installs at once' ((Wait-For 40 { Is-New }) -and (Wait-For 15 { (Hub) -ne [IntPtr]::Zero }))
} finally { Stop-Process -Id $server.Id }
