# Opens Calculator from search and closes it again, and checks that Win+R still reaches Windows.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe")
Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class L{[DllImport("user32.dll")]public static extern void keybd_event(byte v,byte s,uint f,UIntPtr e);[DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();[DllImport("user32.dll")]static extern int GetClassName(IntPtr h,StringBuilder s,int n);[DllImport("user32.dll")]public static extern IntPtr FindWindow(string a,string b);[DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);public static void Tap(byte k){keybd_event(k,0,0,UIntPtr.Zero);keybd_event(k,0,2,UIntPtr.Zero);}public static string Front(){var s=new StringBuilder(64);GetClassName(GetForegroundWindow(),s,64);return s.ToString();}}'
$old = @(Get-Process CalculatorApp -ErrorAction SilentlyContinue).Id
$bar = Start-Process $Exe -PassThru
try {
  Start-Sleep 2
  [L]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero); [L]::Tap(0x52); [L]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 900
  "Win+R opened: $([L]::Front()), search stayed closed: $(-not [L]::IsWindowVisible([L]::FindWindow('BarSearch', 'Search')))"
  if ([L]::Front() -eq '#32770') { [L]::Tap(27) }; Start-Sleep -Milliseconds 400
  [L]::Tap(0x5B); Start-Sleep -Milliseconds 300
  foreach ($c in 'CALCULATOR'.ToCharArray()) { [L]::Tap([byte]$c); Start-Sleep -Milliseconds 25 }
  Start-Sleep -Milliseconds 300; [L]::Tap(13); Start-Sleep 3
  $new = @(Get-Process CalculatorApp -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin $old })
  "Calculator opened from search: $($new.Count -gt 0), in front: $([L]::Front())"
  $new | Stop-Process
} finally { if ($bar.HasExited) { 'BAR CRASHED' } else { Stop-Process -Id $bar.Id -Force }; Start-Sleep 1 }
