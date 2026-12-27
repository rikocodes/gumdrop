; Builds gumdrop-setup.exe with Inno Setup 6: see setup.ps1
; Gumdrop itself runs it with /VERYSILENT to update.
[Setup]
AppId={{6F0B1C0E-6E0B-4C55-9D0C-3A3B8F6C2D71}
AppName=Gumdrop
AppVersion={#Version}
VersionInfoVersion={#Version}
AppPublisher=Gumdrop
AppPublisherURL=https://github.com/rikocodes/gumdrop
DefaultDirName={localappdata}\Programs\Gumdrop
PrivilegesRequired=lowest
MinVersion=10.0.22000
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
CloseApplications=no
SetupIconFile=..\assets\icon\icon.ico
UninstallDisplayIcon={app}\gumdrop.exe
UninstallDisplayName=Gumdrop
WizardStyle=modern
WizardSmallImageFile=..\assets\icon\png\icon-256.png
SolidCompression=yes
OutputBaseFilename=gumdrop-setup

[Messages]
WizardSelectTasks=Install Gumdrop
SelectTasksDesc=It takes the place of the Windows taskbar while it runs.
SelectTasksLabel2=
ButtonNext=&Install

[Tasks]
Name: notifications; Description: "Show notifications from other apps in the pill. Windows asks for an administrator once."

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "gumdrop.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"
Source: "..\README.md"; DestDir: "{app}"
Source: "{#Licenses}\*"; DestDir: "{app}\licenses"
Source: "..\examples\*"; DestDir: "{app}\examples"; Flags: recursesubdirs
Source: "Gumdrop.msix"; DestDir: "{app}\package"
Source: "gumdrop.cer"; DestDir: "{app}\package"
Source: "register.ps1"; DestDir: "{app}\package"
Source: "agents.ps1"; DestDir: "{app}\package"

[Icons]
Name: "{userprograms}\Gumdrop"; Filename: "{app}\gumdrop.exe"

[Registry]
; Gumdrop writes this itself. Here only so that it goes away with the app.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Gumdrop"; Flags: uninsdeletevalue

[Run]
; The package never changes, so an update leaves it alone.
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\package\register.ps1"""; Flags: runhidden; Tasks: notifications; Check: not Updating and Trust; StatusMsg: "Turning on notifications..."
Filename: "{app}\gumdrop.exe"; Description: "Start Gumdrop"; Flags: nowait postinstall skipifsilent
Filename: "{app}\gumdrop.exe"; Flags: nowait; Check: WizardSilent

[UninstallRun]
Filename: "{sys}\certutil.exe"; Parameters: "-delstore TrustedPeople {#Print}"; Verb: runas; Flags: shellexec waituntilterminated runhidden; Check: Trusted; RunOnceId: "trust"
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -Command ""Get-AppxPackage Gumdrop | Remove-AppxPackage"""; Flags: runhidden; RunOnceId: "package"

[Code]
var Asked, Closed, Done: Boolean;

function Trusted: Boolean;
begin
  Result := RegKeyExists(HKLM64, 'SOFTWARE\Microsoft\SystemCertificates\TrustedPeople\Certificates\{#Print}');
end;
{ Asked here and not by the script, so the question comes to the front. After a no, everything but the notifications still works. }
function Trust: Boolean;
var Code: Integer;
begin
  if not Trusted and not Asked then begin
    Asked := True;
    ShellExec('runas', ExpandConstant('{sys}\certutil.exe'), '-addstore TrustedPeople "' + ExpandConstant('{app}\package\gumdrop.cer') + '"', '', SW_HIDE, ewWaitUntilTerminated, Code);
  end;
  Result := Trusted;
end;
{ Gumdrop updates itself without questions, and then the notifications are already the way they were chosen. }
function Updating: Boolean;
begin
  Result := WizardSilent and Closed;
end;

{ The bar has no window to close. Its second process gives the Windows taskbar back, and holds the file a moment longer. }
procedure CloseBar;
var Bar: HWND; I: Integer;
begin
  Bar := FindWindowByClassName('BarControl');
  if Bar = 0 then exit;
  Closed := True;
  PostMessage(Bar, $800E, 0, 0); { MSG_QUIT in main.rs }
  for I := 1 to 100 do if FindWindowByClassName('BarControl') <> 0 then begin
    if I = 30 then PostMessage(Bar, $12, 0, 0); { WM_QUIT, for 0.5.0 and older }
    Sleep(100);
  end;
  Sleep(1000);
end;
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseBar;
  Result := '';
end;
procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then Done := True;
end;
{ When it did not work out, the bar that was closed comes back. }
procedure DeinitializeSetup;
var Code: Integer;
begin
  if Closed and not Done then Exec(ExpandConstant('{localappdata}\Programs\Gumdrop\gumdrop.exe'), '', '', SW_SHOWNORMAL, ewNoWait, Code);
end;
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then CloseBar;
end;
