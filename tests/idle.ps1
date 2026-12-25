# Waits until nobody has touched the PC for a while, then runs a test script. The scripts move the mouse and type, so they must never run while someone is working.
param([string]$Run, [int]$Quiet = 40, [int]$Minutes = 25, [Parameter(ValueFromRemainingArguments)]$Rest)
Add-Type 'using System;using System.Runtime.InteropServices;public class I{[StructLayout(LayoutKind.Sequential)]public struct L{public uint s,t;}[DllImport("user32.dll")]static extern bool GetLastInputInfo(ref L l);public static int Idle(){L l=new L();l.s=8;GetLastInputInfo(ref l);return (Environment.TickCount-(int)l.t)/1000;}}'
# A bar started by a test never reads or changes the real settings.
if (-not $env:GUMDROP_HOME) { $env:GUMDROP_HOME = Join-Path ([IO.Path]::GetTempPath()) 'bar-tests'; New-Item -ItemType Directory -Force $env:GUMDROP_HOME | Out-Null }
foreach ($s in $Run -split ';') {
  $t = [Diagnostics.Stopwatch]::StartNew(); while ([I]::Idle() -lt $Quiet -and $t.Elapsed.TotalMinutes -lt $Minutes) { Start-Sleep 2 }
  if ([I]::Idle() -lt $Quiet) { "PC in use for $Minutes minutes, not run: $s"; exit 1 }
  "--- $s"; $a = $s.Trim() -split ' '; powershell -NoProfile -STA -ExecutionPolicy Bypass -File "$PSScriptRoot\$($a[0]).ps1" @($a | Select-Object -Skip 1)
}
