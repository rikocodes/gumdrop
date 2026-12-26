# Checks that a tray icon from before the bar gets its right-click, and the keyboard language switcher. Puts the language back. About 20 seconds.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
$src = Get-Content "$PSScriptRoot\step5.ps1" -Raw
$from = $src.IndexOf('Add-Type -AssemblyName'); $to = $src.IndexOf('if ([F]::FindWindow(''BarControl''')
. ([scriptblock]::Create($src.Substring($from, $to - $from)))
if ([F]::FindWindow('BarControl', $null) -ne [IntPtr]::Zero) { 'another bar is running, not touching it'; exit 1 }
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices; using System.Windows.Forms;
// Like many apps, it tells how it wants its clicks only after its icon was accepted, and opens its menu on WM_CONTEXTMENU alone.
public class TrayApp : NativeWindow {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct DATA { public int size; public IntPtr hwnd; public int id, flags, message; public IntPtr icon; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string tip; public int state, mask; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string info; public int version; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string title; public int infoFlags; public Guid guid; public IntPtr balloon; }
  [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern bool Shell_NotifyIconW(int what, ref DATA d);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int RegisterWindowMessageW(string s);
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetKeyboardLayout(uint thread);
  [DllImport("user32.dll")] static extern IntPtr ActivateKeyboardLayout(IntPtr h, uint f);
  static readonly int Created = RegisterWindowMessageW("TaskbarCreated");
  DATA d; public int Menus; public bool Front;
  public TrayApp(IntPtr icon) { CreateHandle(new CreateParams()); d = new DATA { size = Marshal.SizeOf(typeof(DATA)), hwnd = Handle, id = 7, flags = 7, message = 0x8001, icon = icon, tip = "Tray test icon" }; Add(); }
  void Add() { if (Shell_NotifyIconW(0, ref d)) { d.version = 4; Shell_NotifyIconW(4, ref d); } }
  public void Remove() { Shell_NotifyIconW(2, ref d); DestroyHandle(); }
  protected override void WndProc(ref Message m) { if (m.Msg == Created) Add(); if (m.Msg == 0x8001 && ((long)m.LParam & 0xFFFF) == 0x7B) { Menus++; Front = SetForegroundWindow(Handle); } base.WndProc(ref m); }
  public static long Layout() { return (long)GetKeyboardLayout(0); }
  public static void Use(long h) { ActivateKeyboardLayout((IntPtr)h, 0); }
}
'@
$box = Join-Path ([IO.Path]::GetTempPath()) "bar-test-$PID"; New-Item -ItemType Directory -Force $box, $Out | Out-Null; $env:GUMDROP_HOME = $box
$mouse = [System.Windows.Forms.Cursor]::Position; $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $was = [TrayApp]::Layout()
$dot = New-Object System.Drawing.Bitmap 32, 32; [System.Drawing.Graphics]::FromImage($dot).Clear([System.Drawing.Color]::Magenta)
$tray = New-Object TrayApp $dot.GetHicon()
$form = New-Object System.Windows.Forms.Form -Property @{ StartPosition = 'Manual'; Left = $b.Left + 200; Top = $b.Top + 150; Width = 400; Height = 200; Text = 'Bar test window' }; $form.Show(); $form.Activate(); Pump 200
try {
  Start-Bar
  $clock = [F]::Island('Clock', $b.Left, $b.Right); $panel = [F]::FindWindow('BarPanel', 'Quick controls'); $k = [F]::GetDpiForWindow($clock) / 96
  $many = [System.Windows.Forms.InputLanguage]::InstalledInputLanguages.Count -gt 1
  Shot 'language' $clock
  Point-At $clock $(if ($many) { 80 } else { 24 }) 20; Click; Pump 700; Shot 'tray' $panel
  $r = [F]::Rect($panel); $img = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T); [System.Drawing.Graphics]::FromImage($img).CopyFromScreen($r.L, $r.T, 0, 0, $img.Size)
  $spot = $null; for ($y = 60; $y -lt $img.Height; $y += 4) { for ($x = 8; $x -lt $img.Width - 8; $x += 4) { $c = $img.GetPixel($x, $y); if ($c.R -gt 240 -and $c.B -gt 240 -and $c.G -lt 20) { $spot = @($x, $y) } } }
  "own tray icon in panel: $([bool]$spot)"
  if ($spot) { Point-At $panel ($spot[0] / $k) ($spot[1] / $k); [F]::Mouse(8); Pump 30; [F]::Mouse(16); Pump 600; "right-click asked for the menu: $($tray.Menus), could come to the front: $($tray.Front), panel closed: $(-not [F]::IsWindowVisible($panel))" }
  if ($many) {
    $form.Activate(); Pump 400
    Point-At $clock 20 20; Click; Pump 700; Shot 'languages' $panel
    $rows = [System.Windows.Forms.InputLanguage]::InstalledInputLanguages.Count; $size = ([F]::Rect($panel).R - [F]::Rect($panel).L) / 328 / $k
    foreach ($i in 0..([Math]::Min($rows, 6) - 1)) {
      if (-not [F]::IsWindowVisible($panel)) { Point-At $clock 20 20; Click; Pump 700 }
      Point-At $panel (120 * $size) ((54 + 50 * $i + 25) * $size); Click; Pump 500; Shot "language-$i" $clock
      "row ${i}: layout $('{0:X}' -f [TrayApp]::Layout()), test window in front again: $([F]::GetForegroundWindow() -eq $form.Handle)"
    }
    [F]::Key($WIN, 0); [F]::Tap(32); Pump 100; [F]::Key($WIN, 2); Pump 900; Shot 'language-keys' $clock; "Win+Space changed it to $('{0:X}' -f [TrayApp]::Layout()), see language-keys.png"
  }
  if ($bar.HasExited) { "BAR CRASHED, code $($bar.ExitCode)" }
} finally {
  $form.Activate(); Pump 100; [TrayApp]::Use($was); Pump 200
  [System.Windows.Forms.Cursor]::Position = $mouse; $tray.Remove(); $form.Close(); Stop-Bar; Remove-Item -Recurse $box
}
