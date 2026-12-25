# Checks the full panel in the pill: tiles, week, typing, messages, focus, and the login code. Settings go to a temporary folder. About a minute.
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
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  // Drags from one place to another beside the script, because Windows holds the script while something is dragged.
  public static void Drag(int x, int y, int x2, int y2) {
    new System.Threading.Thread(() => {
      SetCursorPos(x, y); Mouse(1); System.Threading.Thread.Sleep(60); Mouse(2); System.Threading.Thread.Sleep(120);
      for (int i = 1; i <= 30; i++) { SetCursorPos(x + (x2 - x) * i / 30, y + (y2 - y) * i / 30); Mouse(1); System.Threading.Thread.Sleep(15); }
      System.Threading.Thread.Sleep(500); Mouse(4);
    }).Start();
  }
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
$box = Join-Path ([IO.Path]::GetTempPath()) "bar-test-$PID"; New-Item -ItemType Directory -Force $box, $Out | Out-Null; $env:GUMDROP_HOME = $box
foreach ($n in 'Report.txt', 'Notes.txt', 'Dropped.txt') { Set-Content "$box\$n" 'test' }
$now = Get-Date
@{ apps = @(@{ app = "|$env:WINDIR\System32\charmap.exe"; name = 'charmap' }); bar = @('processor', 'memory'); stash = @("$box\Report.txt", "$box\Notes.txt")
  todos = @(@{ text = 'Buy milk'; done = $false }, @{ text = 'Old one'; done = $true }, @{ text = 'Send the invoice'; done = $false })
  events = @(@{ title = 'Dentist'; at = $now.AddDays(1).ToString('yyyy-MM-dd') + ' 10:15' }, @{ title = 'Walk'; at = $now.AddDays(1).ToString('yyyy-MM-dd') + ' 17:00' }) } | ConvertTo-Json -Depth 5 | ForEach-Object { [IO.File]::WriteAllText("$box\settings.json", $_) }
$mouse = [System.Windows.Forms.Cursor]::Position
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $char = $null; $was = @(Get-Process charmap -ErrorAction SilentlyContinue | ForEach-Object Id)
function Away { [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($b.Left + 1200), ($b.Top + 700); Pump 500 }
function Toast($title, $body) {
  $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml("<toast><visual><binding template='ToastGeneric'><text>$title</text><text>$body</text></binding></visual><audio silent='true'/></toast>")
  $t = New-Object Windows.UI.Notifications.ToastNotification $x; $script:n++; $t.Tag = "bar$script:n"; $t.Group = "bar"; $script:notifier.Show($t)
}
$app = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
[void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType = WindowsRuntime]
$script:notifier = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($app); $script:n = 0
# The song, when there is one, decides how far down the rest starts. So look for the tiles from the bottom of a known list.
function Size { $r = [F]::Rect($pill); $k = [F]::GetDpiForWindow($pill) / 96; ($r.B - $r.T) / $k }
function Open { Point-At $pill 60 20; Pump 1300; $script:h = Size }
$script:h = 0; $files = 6 + 44 + 20 + 8; $todos = 6 + 2 * 28
try {
  Away; Start-Bar; Pump 1500
  $pill = [F]::Island('Now', $b.Left, $b.Right)
  Toast 'Mia' 'Dinner at eight? Bring the good olives.'; Pump 1500; Shot 'panel-note' $pill; Pump 6500
  Toast 'Example Bank' 'Your login code is 482913. It expires in 10 minutes.'; for ($i = 0; $i -lt 60 -and (Size) -gt 0; $i++) { Shot ("code-{0:00}" -f $i) $pill; Start-Sleep -Milliseconds 15 }
  Point-At $pill 60 20; Pump 300; Shot 'code-over' $pill; $safe = -not ([System.Windows.Forms.Clipboard]::ContainsImage() -or [System.Windows.Forms.Clipboard]::ContainsFileDropList()); $clip = Get-Clipboard -Raw
  if ($safe) { Click; "code copied: $(Get-Clipboard -Raw)"; if ($clip) { Set-Clipboard $clip } else { [System.Windows.Forms.Clipboard]::Clear() } } else { 'clipboard holds a picture or files, code not clicked' }
  Away; Pump 2500; if (-not $safe) { Pump 43000 }

  for ($i = 0; $i -lt 26; $i++) { if ($i -eq 0) { Point-At $pill 60 20 }; Shot ("open-{0:00}" -f $i) $pill; Start-Sleep -Milliseconds 10 }
  Open; Shot 'panel' $pill; "panel is $([int]$h) high"
  # From the bottom: files, to-dos, 6, the line to type in.
  $add = $h - $files - $todos - 6 - 15
  Point-At $pill 120 $add; Pump 300; Shot 'panel-over-add' $pill; Click; Pump 200; "the pill has the keyboard: $([F]::GetForegroundWindow() -eq $pill)"
  foreach ($c in 'Haircut 23:50'.ToCharArray()) { [void][F]::SendMessage($pill, 0x102, [IntPtr][int]$c, [IntPtr]0) }; Pump 250; Shot 'panel-typing' $pill; [F]::Tap($ENTER); Pump 900
  "event typed in the pill: $((Saved).events | Where-Object title -eq 'Haircut' | ForEach-Object at)"
  foreach ($c in 'Water the plants'.ToCharArray()) { [void][F]::SendMessage($pill, 0x102, [IntPtr][int]$c, [IntPtr]0) }; [F]::Tap($ENTER); Pump 900; Shot 'panel-added' $pill
  "to-do typed in the pill: $('Water the plants' -in (Saved).todos.text)"; [F]::Tap($ESC); Pump 500; "closed by escape: $((Size) -lt 60)"; Away; Pump 600

  # The chips start 26 below the first row of tiles, which is 54 + 8 above the second. Found by looking for the start of the calendar.
  Open; $top = $script:h - $files - ($todos + 28) - 6 - 34 - 28 * [math]::Min(3, @((Saved).events).Count) - 54 - 6 - 124
  Point-At $pill 45 ($top + 37); Pump 250; Shot 'panel-over-timer' $pill; Click; Pump 900; Shot 'panel-timer' $pill
  Point-At $pill 100 ($top + 37); Pump 300; Shot 'panel-over-stop' $pill; Click; Pump 500; Shot 'panel-stopped' $pill
  Point-At $pill 280 ($top + 30); Click; Pump 700; Shot 'panel-focus' $pill
  Away; Pump 700; Shot 'focus-rest' $pill; Toast 'Mia' 'Are you there?'; Pump 1500; Shot 'focus-quiet' $pill
  Open; Point-At $pill 100 ($top + 62 + 30); Click; Pump 900; Shot 'panel-messages' $pill
  Point-At $pill 100 ($top + 62 + 30); Click; Pump 700
  $c = ([int]$now.DayOfWeek + 6) % 7; if ($c -lt 6) { Point-At $pill (18 + ($c + 1.5) * 344 / 7) ($top + 124 + 6 + 25); Click; Pump 700; Shot 'panel-tomorrow' $pill }
  Point-At $pill 280 ($top + 62 + 30); Click; Pump 900; $se = [F]::FindWindow('BarSearch', 'Search'); "workspaces tile opens search: $([F]::IsWindowVisible($se))"; Shot 'panel-spaces' $se; [F]::Tap($ESC); Away
  Pump 1500; $bar.Refresh(); $c = $bar.TotalProcessorTime.TotalMilliseconds; Pump 8000; $bar.Refresh(); "at rest: $([int]($bar.TotalProcessorTime.TotalMilliseconds - $c)) ms in 8 s, private memory $([math]::Round($bar.PrivateMemorySize64 / 1MB, 1)) MB"
} finally {
  try { [Windows.UI.Notifications.ToastNotificationManager]::History.RemoveGroup('bar', $app) } catch {}
  [F]::Mouse(4); [System.Windows.Forms.Cursor]::Position = $mouse
  if ($bar.HasExited) { "BAR STOPPED, code $($bar.ExitCode)" } else { Stop-Process -Id $bar.Id -Force }
  Remove-Item -Recurse -Force $box; Start-Sleep 1
}
