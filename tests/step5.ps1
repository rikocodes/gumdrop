# Checks copied text, workspaces, agent news, the board and custom widgets. Settings go to a temporary folder, never the real one. About a minute.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public class F {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string a, string b);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr p, IntPtr after, string a, string b);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint f, UIntPtr e);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n);
  // Without the shadow around it.
  public static RECT Rect(IntPtr h) {
    RECT r; GetWindowRect(h, out r); var c = new System.Text.StringBuilder(64); GetClassNameW(h, c, 64); var n = c.ToString();
    int e = (int)Math.Round((n == "BarIsland" ? 6 : n == "BarPanel" || n == "BarBoard" || n == "BarSearch" ? 22 : 0) * GetDpiForWindow(h) / 96.0);
    r.L += e; r.T += e; r.R -= e; r.B -= e; return r;
  }
  public static IntPtr Island(string title, int left, int right) { IntPtr h = IntPtr.Zero; while ((h = FindWindowEx(IntPtr.Zero, h, "BarIsland", title)) != IntPtr.Zero) { RECT r = Rect(h); if (r.L >= left && r.R <= right) return h; } return h; }
  public static void Tap(byte k) { keybd_event(k, 0, 0, UIntPtr.Zero); keybd_event(k, 0, 2, UIntPtr.Zero); }
  public static void Key(byte k, uint f) { keybd_event(k, 0, f, UIntPtr.Zero); }
  public static void Mouse(uint f) { mouse_event(f, 0, 0, 0, UIntPtr.Zero); }
}
'@
[void][F]::SetProcessDpiAwarenessContext([IntPtr]-4)
$WIN = 0x5B; $ESC = 27; $ENTER = 13; $DOWN = 40
function Pump($ms) { $t = [Diagnostics.Stopwatch]::StartNew(); while ($t.ElapsedMilliseconds -lt $ms) { [System.Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 5 } }
function Shot($name, $h) { $r = [F]::Rect($h); $i = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T); [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($r.L, $r.T, 0, 0, $i.Size); $i.Save("$Out\$name.png") }
function Point-At($h, $x, $y) { $r = [F]::Rect($h); $k = [F]::GetDpiForWindow($h) / 96; [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ([int]($r.L + $x * $k)), ([int]($r.T + $y * $k)); [F]::Mouse(1); Pump 80 }
function Click { [F]::Mouse(2); Pump 30; [F]::Mouse(4); Pump 300 }
function Chars($t) { foreach ($c in $t.ToCharArray()) { [void][F]::SendMessage($script:se, 0x102, [IntPtr][int]$c, [IntPtr]0) } }
function Ask($t, [switch]$Go) { [F]::Tap($WIN); Pump 300; Chars $t; Pump 250; if ($Go) { [F]::Tap($ENTER); Pump 350 } }
function Start-Bar { $script:bar = Start-Process $Exe -PassThru; Pump 2500; $script:se = [F]::FindWindow('BarSearch', 'Search') }
function Stop-Bar { Stop-Process -Id $script:bar.Id -Force; Pump 1200 }
function Saved { Get-Content "$box\settings.json" -Raw -Encoding UTF8 | ConvertFrom-Json }
if ([F]::FindWindow('BarControl', $null) -ne [IntPtr]::Zero) { 'another bar is running, not touching it'; exit 1 }
$box = Join-Path ([IO.Path]::GetTempPath()) "bar-test-$PID"; New-Item -ItemType Directory -Force "$box\widgets", $Out | Out-Null; $env:GUMDROP_HOME = $box
Copy-Item "$PSScriptRoot\..\examples\widgets\github-stars.json" "$box\widgets\a.json"
Set-Content "$box\data.json" '{"build": {"passed": 128, "failed": 0}}'
Set-Content "$box\widgets\b.json" ('{"title": "My build", "file": ' + (ConvertTo-Json "$box\data.json") + ', "show": "{build.passed} passed", "note": "{build.failed} failed"}')
$soon = (Get-Date).AddMinutes(4); $day = Get-Date -Format yyyyMMdd
$ics = "BEGIN:VCALENDAR`r`nBEGIN:VEVENT`r`nUID:1`r`nDTSTART:$($soon.ToString('yyyyMMddTHHmm00'))`r`nDURATION:PT30M`r`nSUMMARY:Design review`r`nEND:VEVENT`r`nBEGIN:VEVENT`r`nUID:2`r`nDTSTART;VALUE=DATE:$day`r`nRRULE:FREQ=WEEKLY`r`nSUMMARY:Gym day`r`nEND:VEVENT`r`nEND:VCALENDAR"
[IO.File]::WriteAllText("$box\cal.ics", $ics)
$mouse = [System.Windows.Forms.Cursor]::Position; $start = [F]::GetForegroundWindow(); $clip = Get-Clipboard -Raw
$safe = -not ([System.Windows.Forms.Clipboard]::ContainsImage() -or [System.Windows.Forms.Clipboard]::ContainsFileDropList())
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $char = $null
$form = New-Object System.Windows.Forms.Form -Property @{ StartPosition = 'Manual'; Left = $b.Left + 200; Top = $b.Top + 150; Width = 640; Height = 400; Text = 'Bar test window' }; $form.Show(); Pump 200
try {
  Start-Bar
  if ($safe) {
    Set-Clipboard 'bartest alpha'; Pump 400; Set-Clipboard 'bartest beta'; Pump 400
    $d = New-Object System.Windows.Forms.DataObject; $d.SetText('bartest hidden'); $d.SetData('ExcludeClipboardContentFromMonitorProcessing', (New-Object IO.MemoryStream (, [byte[]](1, 0, 0, 0)))); [System.Windows.Forms.Clipboard]::SetDataObject($d, $true); Pump 400
    Ask 'clip bartest'; Shot 'clip' $se; [F]::Tap($DOWN); Pump 80; Chars ([string][char]16); Pump 200; Shot 'clip-pin' $se; [F]::Tap($ENTER); Pump 400
    "copied from history: $((Get-Clipboard -Raw).Trim()), pinned: $((Saved).pins -join ',')"
    Ask 'clip bartest hidden' -Go; "password-manager copy kept out: $((Get-Clipboard -Raw).Trim() -ne 'bartest hidden')"
  } else { 'clipboard holds a picture or files, history not tested' }
  Ask '?'; Shot 'help' $se; [F]::Tap($ESC); Pump 200
  Ask 'todo Buy milk' -Go; Ask 'todo Send the invoice' -Go; Ask 'weather Rome' -Go; Ask "calendar $box\cal.ics" -Go; Ask 'clock tokyo' -Go; Ask 'clock new york' -Go
  $s = Saved; "saved: $($s.todos.Count) to-dos, city $($s.city), clocks $($s.clocks -join ' '), calendars $($s.calendars.Count)"
  $pill = [F]::Island('Now', $b.Left, $b.Right); $clock = [F]::Island('Clock', $b.Left, $b.Right)
  Pump 900; Shot 'meeting' $pill

  $r = [F]::Rect($clock); $k = [F]::GetDpiForWindow($clock) / 96
  Point-At $clock (($r.R - $r.L) / $k - 28) 20; Click
  $board = [F]::FindWindow('BarBoard', 'Board'); "board open: $([F]::IsWindowVisible($board))"
  $bar.Refresh(); $c = $bar.TotalProcessorTime.TotalMilliseconds; Pump 7000; $bar.Refresh()
  "board open for 7 s: $([int]($bar.TotalProcessorTime.TotalMilliseconds - $c)) ms, private memory $([math]::Round($bar.PrivateMemorySize64 / 1MB, 1)) MB"
  Shot 'board' $board
  # First to-do: the right column starts at 312, below four rows and a half of cards.
  $h = ([F]::Rect($board).B - [F]::Rect($board).T) / $k; Point-At $board 340 (12 + 5 * 92 + 48); Click; "to-do ticked: $((Saved).todos[0].done)"
  Point-At $board 610 (12 + 57); Click; Pump 200; Shot 'board-timer' $board; Point-At $board 545 (12 + 57); Click
  [F]::Tap($ESC); Pump 300; "board closed by escape: $(-not [F]::IsWindowVisible($board))"

  '{"hook_event_name":"Stop","cwd":"C:\\code\\my-app"}' | & $Exe agent 'Claude Code' | Out-Null; Pump 700; Shot 'agent-done' $pill
  & $Exe agent Codex '{\"type\":\"agent-turn-complete\",\"cwd\":\"C:\\code\\site\"}' | Out-Null; Pump 700; Shot 'agent-codex' $pill
  $form.WindowState = 'Minimized'; Pump 400; Point-At $pill 60 20; Click; Pump 400; "click on the note brought its window back: $([F]::GetForegroundWindow() -eq $form.Handle)"

  # Workspaces. Only this script's window and one small program are in it, so your own windows never move.
  Ask 'save workspace bartest' -Go; $s = Saved
  $mine = @($s.workspaces[0].windows | Where-Object { $_.title -eq 'Bar test window' }); "own window saved: $($mine.Count -eq 1), at $($mine[0].at -join ',')"
  Stop-Bar
  $s.workspaces[0].windows = @($mine[0], [pscustomobject]@{ app = "|$env:WINDIR\System32\charmap.exe"; title = 'x'; show = 1; at = @(($b.Left + 900), ($b.Top + 200), ($b.Left + 1400), ($b.Top + 760)) })
  [IO.File]::WriteAllText("$box\settings.json", ($s | ConvertTo-Json -Depth 9)); $was = @(Get-Process charmap -ErrorAction SilentlyContinue | ForEach-Object Id)
  Start-Bar; $before = $form.Bounds; $form.Left += 300; $form.Top += 200; $form.Width -= 100; Pump 300
  Ask 'workspace bartest' -Go; Pump 2500
  "window put back: $($form.Bounds -eq $before)"
  $char = Get-Process charmap -ErrorAction SilentlyContinue | Where-Object { $_.Id -notin $was }
  if ($char) { $q = [F]::Rect($char.MainWindowHandle); "missing app started: True, left $($q.L) (wanted $($b.Left + 900)), top $($q.T) (wanted $($b.Top + 200) plus the strip only when the bar is on top)" } else { 'missing app started: False' }
  [System.Windows.Forms.Cursor]::Position = $mouse; Pump 5000; $bar.Refresh(); $c = $bar.TotalProcessorTime.TotalMilliseconds; Pump 8000; $bar.Refresh()
  "idle with a calendar: $([int]($bar.TotalProcessorTime.TotalMilliseconds - $c)) ms in 8 s, private memory $([math]::Round($bar.PrivateMemorySize64 / 1MB, 1)) MB"
} finally {
  [System.Windows.Forms.Cursor]::Position = $mouse; $form.Close(); if ($char) { Stop-Process -Id $char.Id }
  if ($clip -and $safe) { Set-Clipboard $clip }
  if ($bar.HasExited) { "BAR STOPPED, code $($bar.ExitCode)" } else { Stop-Process -Id $bar.Id -Force }
  Remove-Item -Recurse -Force $box; Start-Sleep 1
}
