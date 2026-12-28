# Checks that the bar stays in sight when a window that is always on top comes forward over it, and stays below one that fills the screen, like a screenshot tool. Run it first: after a test that uses the real mouse, Windows does not let its windows come forward. About 20 seconds.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
. "$PSScriptRoot\beside.ps1" -Exe $Exe -Out $Out
$top = { param($high, $colour) New-Object System.Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; ShowInTaskbar = $false; TopMost = $true; BackColor = $colour; Bounds = (New-Object System.Drawing.Rectangle $b.X, $b.Y, $b.Width, $high) } }
$back = & $top ($b.Height - 60) 'Purple'; $full = & $top $b.Height 'Teal'; $side = & $top 300 'Olive'; $side.Top = $b.Y + 400
$dot = New-Object System.Drawing.Bitmap 1, 1; $g = [System.Drawing.Graphics]::FromImage($dot)
# How many of the islands can be seen, going by the colour in the middle of each.
function Say($what, $form, $want) {
  $seen = @('Apps', 'Now', 'Clock' | Where-Object { $r = [N]::Rect((Island $_ $b)); $g.CopyFromScreen([int](($r.L + $r.R) / 2), ($r.T + 10), 0, 0, $dot.Size); $dot.GetPixel(0, 0).ToArgb() -ne $form.BackColor.ToArgb() }).Count
  "$(if ($seen -eq $want) { 'ok  ' } else { 'FAIL' }) $what`: $seen of 3 islands in sight"
}
try {
  Settings @{ edge = 'top'; brought = $true; apps = $Own }; $back.Show(); $side.Show(); $side.Activate(); Start-Bar; Say 'at the start' $back 3
  foreach ($n in 1..3) { $side.Activate(); Pump 300; $back.Activate(); Pump 700; Say "another window came forward, $n" $back 3 }
  Stop-Bar; $side.Activate(); $script:bar = Start-Process $Exe -ArgumentList '--beside' -PassThru
  while (-not [N]::Of($bar.Id, 'BarIsland', '')) { Pump 5 }; $back.Activate(); Pump 2000; Say 'it came forward while the bar started' $back 3
  $full.Show(); $full.Activate(); Pump 700; Say 'one that fills the screen' $full 0
  $full.Close(); Pump 700; $back.Activate(); Pump 700; Say 'and after it' $back 3
} finally { $back.Close(); $side.Close(); $full.Close(); Stop-Bar; Remove-Item -Recurse $box }
