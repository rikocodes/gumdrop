# Checks starting with Windows on a second bar: the switch, what Task Manager switched off, and a copy in a new folder. In Windows Sandbox also the first start of a new user. About half a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, WindowsBase
$A = [System.Windows.Automation.AutomationElement]
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; $allowed = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
$mine = 'Gumdrop test' # with settings of its own, the bar uses this name and not the real entry
$path = (Resolve-Path $Exe).Path
function Entry($key, $name) { (Get-ItemProperty $key -Name $name -EA 0).$name }
function Clear-Entry($name) { foreach ($k in $run, $allowed) { Remove-ItemProperty $k -Name $name -EA 0 } }
function Named($h, $like) { $A::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -like $like } | Select-Object -First 1 }
function Pick($like) { (Named $set $like).GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 900 } # also what is scrolled away
function Open-Settings {
  $script:set = [N]::Of($bar.Id, 'BarSettings', '')[0]; $find = [N]::Of($bar.Id, 'BarSearch', '')[0]
  (Named (Island 'Apps' $b) 'Start').GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); Pump 600
  foreach ($c in 'gumdrop set'.ToCharArray()) { [void][N]::PostMessageW($find, 0x102, [IntPtr][int]$c, [IntPtr]1) }; Pump 600; Tap $find 13; Pump 900
  Pick 'Bar, page*'
}
function Say($what, $ok) { "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what" }
try {
  Clear-Entry $mine; Settings @{ edge = 'top'; brought = $true; apps = $Own }; Start-Bar
  Say 'someone who had it before gets no entry' (-not (Entry $run $mine))
  Open-Settings; Say 'the switch is off' (Named $set 'Start with Windows, off'); Shot 'startup-off' $set 20
  Pick 'Start with Windows*'; Say 'the switch turns on' (Named $set 'Start with Windows, on'); Shot 'startup-on' $set 20
  Say "the entry opens this copy: $(Entry $run $mine)" ((Entry $run $mine) -eq "`"$path`"")
  Pick 'Start with Windows*'; Say 'off again, and the entry is gone' ((Named $set 'Start with Windows, off') -and -not (Entry $run $mine))
  Say 'it looks for updates' (Named $set 'Look for updates, on'); Pick 'Look for updates*'; Say 'and that can be turned off' ((Named $set 'Look for updates, off') -and (Saved).options -contains 'no updates'); Shot 'updates-off' $set 20
  if (Test-Path (Join-Path (Split-Path $path) 'unins000.exe')) { # the way setup leaves it
    Say 'without looking there is nothing to install by itself' (-not (Named $set 'Install updates by itself*')); Pick 'Look for updates*'
    Pick 'Install updates by itself, off'; Say 'updates can install by themselves' ((Named $set 'Install updates by itself, on') -and (Saved).options -contains 'auto updates'); Shot 'updates-alone' $set 20
  }
  Pick 'About, page*'; Say "the version is there: $((Named $set 'Gumdrop *').Current.Name)" (Named $set 'Gumdrop *.*.*, Not looked*'); Shot 'about' $set 20
  Pick 'Updates, Check now'; Pump 4000; Say "it looks: $((Named $set 'Gumdrop *').Current.Name)" (-not (Named $set 'Gumdrop *, *ook*')); Shot 'about-looked' $set 20; Pick 'Bar, page*'
  Pick 'Start with Windows*'; Tap $set 27; Pump 500
  # The way Task Manager switches it off.
  if (-not (Test-Path $allowed)) { [void](New-Item $allowed -Force) }
  Set-ItemProperty $allowed -Name $mine -Type Binary -Value ([byte[]](3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8))
  Open-Settings; Say 'off in Task Manager shows as off' (Named $set 'Start with Windows, off')
  Pick 'Start with Windows*'; Say 'and can be turned on here' ((Named $set 'Start with Windows, on') -and -not (Entry $allowed $mine))
  Stop-Bar; Set-ItemProperty $run -Name $mine -Value '"C:\Old folder\gumdrop.exe"'; Start-Bar
  Say 'a copy in a new folder takes over the entry' ((Entry $run $mine) -eq "`"$path`"")
  Stop-Bar
  if ($env:USERNAME -eq 'WDAGUtilityAccount') {
    # The real first start, with real settings. Never outside the sandbox.
    $env:GUMDROP_HOME = $null; Clear-Entry 'Gumdrop'; Remove-Item -Recurse "$env:APPDATA\Gumdrop" -EA 0
    $bar = Start-Process $Exe -PassThru; Pump 4000; Say "a new user gets the entry: $(Entry $run 'Gumdrop')" ((Entry $run 'Gumdrop') -eq "`"$path`""); Stop-Bar; Pump 1000
    Clear-Entry 'Gumdrop'; $bar = Start-Process $Exe -PassThru; Pump 4000; Say 'once turned off, it stays off' (-not (Entry $run 'Gumdrop')); Stop-Bar; Pump 1000
    $register = Join-Path (Split-Path $path) 'package\register.ps1'
    if (Test-Path $register) {
      # Registered with Windows, a program can get a registry of its own that nobody else sees.
      [void](New-Item 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock' -Force); Set-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock' -Name AllowDevelopmentWithoutDevLicense -Type DWord -Value 1
      & $register; Remove-Item -Recurse "$env:APPDATA\Gumdrop" -EA 0
      $bar = Start-Process $Exe -PassThru; Pump 4000; Say 'a registered copy gets the entry too' ((Entry $run 'Gumdrop') -eq "`"$path`""); Stop-Bar
    } else { 'not checked: a registered copy (no package folder beside the program)' }
  }
} finally { Stop-Bar; Clear-Entry $mine; Remove-Item -Recurse $box -EA 0 }
