# Checks that a second bar leaves the screen while a browser shows a video over all of it, and comes back after. It opens a browser of its own, so run it through idle.ps1.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap", [string]$Browser = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
Add-Type 'using System;using System.Runtime.InteropServices;public class V{[DllImport("user32.dll")]public static extern bool IsZoomed(IntPtr h);[DllImport("user32.dll")]public static extern int GetWindowLongW(IntPtr h,int i);}'
$here = $b; $port = 9333
function Say($what, $want) { $up = @('Apps', 'Now', 'Clock' | Where-Object { [N]::IsWindowVisible((Island $_ $here)) }).Count; $ok = if ($want) { $up -eq 3 } else { $up -eq 0 }; "$(if ($ok) { 'ok  ' } else { 'FAIL' }) $what`: $up of 3 islands visible, $(@([N]::Of($bar.Id, 'BarFrost', '') | Where-Object { [N]::IsWindowVisible($_) -and [N]::Rect($_).L -ge $here.Left }).Count) of the glass behind them" }
function State { $w = [N]::Of(0, 'Chrome_WidgetWin_1', '') | Where-Object { [N]::Title($_) -like 'Video*' } | Select-Object -First 1; $r = [N]::Rect($w); "     browser: maximized $([V]::IsZoomed($w)) style $('{0:X8}' -f [V]::GetWindowLongW($w, -16)) at $($r.L),$($r.T),$($r.R),$($r.B)" }
# The page only goes fullscreen after a click, which the debugger can stand in for.
function Page($js) {
  $m = [Text.Encoding]::UTF8.GetBytes((@{ id = 1; method = 'Runtime.evaluate'; params = @{ expression = $js; userGesture = $true; awaitPromise = $true } } | ConvertTo-Json -Compress))
  $s = New-Object Net.WebSockets.ClientWebSocket; $none = [Threading.CancellationToken]::None
  $s.ConnectAsync([Uri]$script:page, $none).Wait(); $s.SendAsync([ArraySegment[byte]]$m, 'Text', $true, $none).Wait()
  $got = [ArraySegment[byte]](New-Object byte[] 4096); $n = $s.ReceiveAsync($got, $none).Result.Count; $s.Dispose(); $r = [Text.Encoding]::UTF8.GetString($got.Array, 0, $n); Pump 2500; $r -notmatch 'exceptionDetails'
}
$small = New-Object System.Windows.Forms.Form -Property @{ Text = 'On top'; FormBorderStyle = 'None'; StartPosition = 'Manual'; TopMost = $true; Bounds = (New-Object System.Drawing.Rectangle ($here.Left + 200), ($here.Top + 200), 200, 200) }
try {
  $small.Show() # it must not keep the bar there
  Settings @{ brought = $true; apps = $Own }; Start-Bar; Say 'before' $true
  $html = "$box\page.html"; [IO.File]::WriteAllText($html, '<title>Video</title><body style="background:#246">')
  $web = Start-Process $Browser -PassThru -ArgumentList "--user-data-dir=`"$box\web`"", "--remote-debugging-port=$port", '--remote-allow-origins=*', '--no-first-run', '--no-default-browser-check', '--start-maximized', "`"$html`""
  for ($i = 0; $i -lt 40 -and -not $page; $i++) { Pump 500; try { $page = @((Invoke-RestMethod "http://127.0.0.1:$port/json") | Where-Object { $_.title -eq 'Video' -and $_.type -eq 'page' })[0].webSocketDebuggerUrl } catch {} }
  Pump 2000; State; Say 'maximized browser' $true
  for ($i = 0; $i -lt 5 -and -not ($full = Page 'document.body.requestFullscreen()'); $i++) {}
  if (-not $full) { 'NOT TESTED: the browser refused to go fullscreen. Edge does this at times, run it again or pass -Browser.'; return }
  State; Say 'fullscreen' $false
  [void](Page 'document.exitFullscreen()'); State; Say 'after it' $true
} finally { $small.Close(); Stop-Bar; if ($web) { Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -like "*$box\web*" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -EA 0 }; Pump 800 }; Remove-Item -Recurse -Force $box -EA 0 }
