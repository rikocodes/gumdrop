# The AI limits next to the clock, from what the Claude desktop app writes down. Made for the sandbox, because it writes such a file. About 15 seconds.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$kept = "$env:APPDATA\Claude\plan-usage-history.json"; if (Test-Path $kept) { 'FAIL there is a real one, run this in the sandbox'; exit 1 }
function Texts { [System.Windows.Automation.AutomationElement]::FromHandle((Island 'Clock' $b)).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | ForEach-Object { $_.Current.Name } }
try {
  $now = [DateTimeOffset]::Now.ToUnixTimeMilliseconds(); New-Item -ItemType Directory -Force (Split-Path $kept) | Out-Null
  Set-Content $kept "{`"version`":2,`"samples`":[{`"t`":$($now - 60000),`"u`":{`"fh`":17,`"sd`":42}}]}"
  Settings @{ brought = $true; mended = $true; apps = $Own; bar = @('AI limits') }; Start-Bar; Pump 2500
  $t = (Texts) -join ' | '; "$(if ($t -match '\d+%') { 'ok  ' } else { 'FAIL' }) the limits show: $t"; Shot 'limits' (Island 'Clock' $b) 10
  Move-To (Island 'Clock' $b) 30 22; Pump 900; Shot 'limits-more' (Island 'Clock' $b) 10
} finally { Stop-Bar; Remove-Item $kept -EA 0; Remove-Item -Recurse $box -Force -EA 0 }
