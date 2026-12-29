# What came with the version after 0.9.0: the keys of Alt+Tab, text in the pill, both sides of earbuds, the converter, the new readings, the colour picker and the wallpaper browser. Uses the real mouse and keys and hangs other wallpapers, so only in the sandbox: sandbox.ps1 -Run step38 -Net. About three minutes.
param([string]$Exe = "$PSScriptRoot\..\target\release\gumdrop.exe", [string]$Out = "$PSScriptRoot\..\target\snap")
if ($env:USERNAME -ne 'WDAGUtilityAccount') { 'FAIL it changes the wallpaper, run this in the sandbox'; exit 1 }
. "$PSScriptRoot\real.ps1" -Exe $Exe -Out $Out
Add-Type 'using System;using System.Runtime.InteropServices;using System.Text;public class W{[StructLayout(LayoutKind.Sequential)]struct C{public IntPtr d;public int n;public IntPtr p;}[DllImport("user32.dll")]static extern IntPtr SendMessageW(IntPtr h,uint m,IntPtr w,ref C l);public static void Say(IntPtr h,int what,string s){var b=Encoding.UTF8.GetBytes(s);var c=new C{d=(IntPtr)what,n=b.Length,p=Marshal.AllocHGlobal(b.Length)};Marshal.Copy(b,0,c.p,b.Length);SendMessageW(h,0x4A,IntPtr.Zero,ref c);Marshal.FreeHGlobal(c.p);}[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern bool SystemParametersInfoW(uint a,uint n,StringBuilder s,uint f);public static string Paper(){var s=new StringBuilder(500);SystemParametersInfoW(0x73,500,s,0);return s.ToString();}[DllImport("user32.dll")]public static extern void keybd_event(byte k,byte s,uint f,UIntPtr e);public static void Down(byte k){keybd_event(k,0,0,UIntPtr.Zero);}public static void Up(byte k){keybd_event(k,0,2,UIntPtr.Zero);}}'
function Open($class) { $w = Window $class; $w -and [N]::IsWindowVisible($w) }
function Click-On($h, $like) {
  $p = [System.Windows.Automation.AutomationElement]::FromHandle($h).FindAll('Children', [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $like -is [int] -or $_.Current.Name -like $like } | Select-Object -First 1 -Skip $(if ($like -is [int]) { $like } else { 0 })
  if (-not $p) { return Say "nothing is called $like" $false }
  $r = $p.Current.BoundingRectangle; Put (($r.Left + $r.Right) / 2) (($r.Top + $r.Bottom) / 2); Pump 100; [K]::Mouse(2); Pump 40; [K]::Mouse(4); Still 150
}
function Clip { [System.Windows.Forms.Clipboard]::GetText() }
try {
  $own = @(Programs 'One', 'Two', 'Three')
  Settings @{ brought = $true; mended = $true; apps = $own; city = 'Rome'; breaks = 30; bar = @('air quality', 'busiest apps', 'headlines', 'breaks') }; Start-Bar 600
  # ---- Alt+Tab ----
  foreach ($n in 'One', 'Two', 'Three') { $p = Start-Process "$box\$n.exe" -PassThru; Pump 900; $p.Refresh(); Press $p.MainWindowHandle 150 100 }
  $front = { [N]::Title([N]::GetForegroundWindow()) }
  Check { "Three is in front: $(& $front)" } { (& $front) -eq 'Three window' }
  [W]::Down(0x12); [K]::Tap(9); [void](Until 3 { Open 'BarSwitcher' }); Pump 300; Shot 'switch-numbers' (Window 'BarSwitcher'); [K]::Tap(0x33); Pump 200; [W]::Up(0x12)
  Check { "Alt+Tab and 3 goes to the third: $(& $front)" } { (& $front) -eq 'One window' }
  [W]::Down(0x12); [K]::Tap(9); [void](Until 3 { Open 'BarSwitcher' }); Pump 200; [K]::Tap(0x2E); $gone = Until 3 { -not (Get-Process Three -EA 0) }; Pump 300; Shot 'switch-closed' (Window 'BarSwitcher'); [K]::Tap(27); [W]::Up(0x12); Pump 200
  Say 'Del closes the chosen window' $gone; Check { "and the others stay: $((Get-Process One, Two -EA 0).Name -join ' ')" } { @(Get-Process One, Two -EA 0).Count -eq 2 }
  End-Programs; Away
  # ---- Text in the pill ----
  $from = 'using System.Windows.Forms;class T{[System.STAThread]static void Main(){var f=new Form{Text="Text",StartPosition=FormStartPosition.Manual,Left=300,Top=200,Width=300,Height=200,TopMost=true};f.MouseDown+=(s,e)=>f.DoDragDrop("Code 48151623",DragDropEffects.Copy);Application.Run(f);}}'
  Add-Type -TypeDefinition $from -ReferencedAssemblies System.Windows.Forms, System -OutputAssembly "$box\Text.exe" -OutputType WindowsApplication
  $p = Start-Process "$box\Text.exe" -PassThru; Pump 1200; Put 450 320; Pump 200; [K]::Mouse(2); Pump 200
  foreach ($i in 1..6) { Put (450 + 6 * $i) (320 + 6 * $i); Pump 40 }; foreach ($i in 1..4) { Point $pill (60 + $i % 2) 22 }; Pump 500; $over = Says; [K]::Mouse(4); Pump 900; Stop-Process $p -EA 0; Away
  Say "text can be dropped: $over" ($over -eq 'Drop to keep it here'); Pump 4500; Open-Pill; Shot 'pill-text' $pill
  [System.Windows.Forms.Clipboard]::SetText('else'); $r = [N]::Rect($pill); Point $pill 36 (($r.B - $r.T) * 96 / [N]::GetDpiForWindow($pill) - 48); Pump 300; Shot 'pill-text-name' $pill; [K]::Mouse(2); Pump 40; [K]::Mouse(4); Pump 300; Check { "a click copies the text: $(Clip)" } { (Clip) -eq 'Code 48151623' }; Away
  # ---- Readings ----
  $clock = Island 'Clock' $b; [void](Until 25 { @(Parts $clock | Select-Object -First 4) -notmatch "$([char]0x2026)$" -and (@(Parts $clock)[1]) -match '%' })
  $said = @(Parts $clock | Select-Object -First 4); Shot 'readings' $clock 6; "     $($said -join ' | ')"
  Say 'the air has a number' ($said[0] -match '\d'); Say 'the busiest app has one too' ($said[1] -match '\d%'); Say 'there is a headline' ($said[2].Length -gt 12); Say 'and the minutes to a break' ($said[3] -match '\d+ min')
  $names = 'air', 'busiest', 'headlines', 'breaks'
  foreach ($i in 0..3) { Click-On $clock $i; Say "$($names[$i]) opens" (Open 'BarBoard'); Shot "card-$($names[$i])" (Window 'BarBoard') 12
    if ($i -eq 3) { Point (Window 'BarBoard') 100 100; $r = [N]::Rect((Window 'BarBoard')); $k = [N]::GetDpiForWindow((Window 'BarBoard')) / 96; $tall = ($r.B - $r.T) / $k; Press (Window 'BarBoard') 100 ($tall - 28); Check { "a click chooses 60 minutes: $((Saved).breaks)" } { (Saved).breaks -eq 60 }; Shot 'card-breaks-60' (Window 'BarBoard') 12 }
    [K]::Tap(27); Still 200 }
  Click-On $clock 2; Press (Window 'BarBoard') 100 60; Check { 'a click on a headline opens the site' } { -not (Open 'BarBoard') -and (Get-Process msedge -EA 0) } 8; Pump 1500; Area 'headline-open' 0 0 $b.Width $b.Height; Get-Process msedge -EA 0 | Stop-Process -Force -EA 0; Pump 500
  # ---- Search ----
  Search '10 km in miles'; Shot 'search-convert' (Window 'BarSearch') 10; [K]::Tap(13); Check { "the converter copies its answer: $(Clip)" } { (Clip) -like '6.214*' }; if (Open 'BarSearch') { [K]::Tap(27) }
  Search 'headlines https://hnrss.org/frontpage'; Shot 'search-feed' (Window 'BarSearch') 10; [K]::Tap(27); Still
  Search 'a'; $s = Window 'BarSearch'; $r = [N]::Rect($s); $k = [N]::GetDpiForWindow($s) / 96; Press $s (($r.R - $r.L) / $k - 32) 25; Pump 2500; Area 'voice' 0 0 $b.Width $b.Height; "     after the microphone the search is open: $(Open 'BarSearch')"; [K]::Tap(27); Pump 500; [K]::Tap(27); Still
  # ---- Colour picker ----
  $f = New-Object System.Windows.Forms.Form -Property @{ FormBorderStyle = 'None'; StartPosition = 'Manual'; Left = 200; Top = 150; Width = 200; Height = 200; BackColor = [System.Drawing.Color]::FromArgb(18, 171, 205); TopMost = $true }; $f.Show(); Pump 300
  [System.Windows.Forms.Clipboard]::SetText('else'); Put 300 250; Ask 'colour picker'; Check { 'the picker opens' } { Open 'BarGlass' }; Put 301 250; Pump 200; Area 'picker' 150 100 500 400; [K]::Mouse(2); Pump 40; [K]::Mouse(4); Pump 300
  Check { "a click copies the colour: $(Clip)" } { (Clip) -eq '#12ABCD' }; Say 'and the screens are free again' (-not (Open 'BarGlass')); Area 'picked' 0 ($b.Height - 80) $b.Width 80
  Ask 'colour picker'; [void](Until 3 { Open 'BarGlass' }); [K]::Tap(27); Check { 'Esc leaves it' } { -not (Open 'BarGlass') }; Say 'without copying' ((Clip) -eq '#12ABCD'); $f.Close()
  # ---- Wallpapers ----
  $was = [W]::Paper(); "     before: $was"; Ask 'wallpapers'; $w = Window 'BarWallpapers'; Say 'the browser opens' (Open 'BarWallpapers'); $pics = { @((Parts $w) -match "$([char]0x2022)").Count }
  Check { "a page of pictures: $(& $pics)" } { (& $pics) -eq 12 } 70; Pump 5000; Shot 'walls' $w 12
  Point $w 100 200; Pump 200; Shot 'walls-hover' $w 12; Press $w 100 200; Check { "a click hangs one: $([W]::Paper())" } { [W]::Paper() -like '*wallpapers\now-*' } 40
  Check { "who made it is shown: $((Parts $w) -like 'On your desktop*')" } { @((Parts $w) -like 'On your desktop*').Count }; $first = [W]::Paper(); Area 'walls-hung' 0 0 $b.Width $b.Height
  Click-On $w 'Surprise me'; Check { "another by surprise: $([W]::Paper())" } { [W]::Paper() -ne $first -and [W]::Paper() -like '*now-*' } 70; Pump 500; Say 'only the last one is kept' (@(Get-ChildItem "$box\wallpapers\now-*.*" -Exclude now.txt).Count -eq 1)
  Click-On $w 'Put the old one back'; Check { "the old one is back: $([W]::Paper())" } { [W]::Paper() -eq $was -or [W]::Paper() -like '*wallpapers\old-*' -or [W]::Paper() -like '*\TranscodedWallpaper' } 10; Check { 'and there is no way back to offer' } { -not @((Parts $w) -like 'Put the old*').Count }; Area 'walls-back' 0 0 $b.Width $b.Height
  [System.Windows.Forms.SendKeys]::SendWait('lighthouse'); [K]::Tap(13); Pump 1500; Check { "words find some: $(& $pics)" } { (& $pics) -ge 4 } 70; Pump 4000; Shot 'walls-search' $w 12
  [K]::Tap(27); Check { 'Esc closes it' } { -not (Open 'BarWallpapers') }; Say 'the bar still runs' (-not $bar.HasExited)
  Stop-Bar
  # ---- Earbuds, told to a second bar as in step31 ----
  $bar = Start-Process $Exe -ArgumentList '--beside' -PassThru; Pump 2500; $pill = Island 'Now' $b; [W]::Say([N]::Of($bar.Id, 'BarBeside', '')[0], 2, "$([char]0xE7F6)|My earbuds|64|70|64|38"); Pump 2200; Shot 'earbuds-sides' $pill 10; $r = [N]::Rect($pill); Say 'the card of earbuds opens' ($r.B - $r.T -gt 90)
} finally { End-Test }
