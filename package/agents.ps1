# Tells Claude Code to report to the bar when it finishes or needs you. Undo with: agents.ps1 -Remove
# It also shows the limits of your plan as the status line, unless you have one. It only adds or removes its own entries in your Claude Code settings, and keeps a copy of the file as it was.
# For Codex, add this line to %USERPROFILE%\.codex\config.toml yourself:  notify = ["<path to gumdrop.exe>", "agent", "Codex"]
param([switch]$Remove, [string]$File = "$env:USERPROFILE\.claude\settings.json", [string]$Exe = $(if (Test-Path "$PSScriptRoot\..\gumdrop.exe") { "$PSScriptRoot\..\gumdrop.exe" } else { "$PSScriptRoot\..\target\release\gumdrop.exe" }))
$ErrorActionPreference = 'Stop'
$Exe = [IO.Path]::GetFullPath($Exe)
$all = if (Test-Path $File) { Get-Content $File -Raw -Encoding UTF8 | ConvertFrom-Json } else { [pscustomobject]@{} }
if (Test-Path $File) { Copy-Item $File "$File.before-gumdrop" -Force }
if (-not $all.hooks) { $all | Add-Member hooks ([pscustomobject]@{}) -Force }
foreach ($event in 'Stop', 'Notification') {
  $keep = @($all.hooks.$event | Where-Object { $_ -and -not ($_.hooks | Where-Object { $_.command -match '\\(gumdrop|bar)\.exe$' -and $_.args[0] -eq 'agent' }) })
  if (-not $Remove) {
    $entry = [ordered]@{ hooks = @([ordered]@{ type = 'command'; command = $Exe; args = @('agent', 'Claude Code'); async = $true; timeout = 10 }) }
    if ($event -eq 'Notification') { $entry.Insert(0, 'matcher', 'permission_prompt|elicitation_dialog|agent_needs_input') }
    $keep += [pscustomobject]$entry
  }
  if ($keep.Count) { $all.hooks | Add-Member $event $keep -Force } else { $all.hooks.PSObject.Properties.Remove($event) }
}
# The status line of Claude Code is the only place that gets the limits of your plan. One of your own stays as it is.
$ours = $all.statusLine.command -match '(gumdrop|bar)\.exe"? agent limits$'
if ($Remove) { if ($ours) { $all.PSObject.Properties.Remove('statusLine') } }
elseif ($ours -or -not $all.statusLine) {
  $path = $Exe.Replace('\', '/')
  if ($path -match ' ') { $path = "`"$path`"" }
  $all | Add-Member statusLine ([pscustomobject]@{ type = 'command'; command = "$path agent limits" }) -Force
}
if (-not @($all.hooks.PSObject.Properties).Count) { $all.PSObject.Properties.Remove('hooks') }
[IO.File]::WriteAllText($File, ($all | ConvertTo-Json -Depth 50), (New-Object Text.UTF8Encoding $false))
if ($Remove) { 'removed' } else { "added to $File" }
