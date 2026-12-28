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

; Inno Setup brings no Chinese, so the few texts that this short setup shows are here.
[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "zh"; MessagesFile: "compiler:Default.isl"

[LangOptions]
zh.LanguageName=简体中文
zh.LanguageID=$0804
zh.LanguageCodePage=936
zh.DialogFontName=Microsoft YaHei UI
zh.WelcomeFontName=Microsoft YaHei UI

[Messages]
SelectTasksLabel2=
en.WizardSelectTasks=Install Gumdrop
en.SelectTasksDesc=It takes the place of the Windows taskbar while it runs.
en.ButtonNext=&Install
it.WizardSelectTasks=Installa Gumdrop
it.SelectTasksDesc=Prende il posto della barra di Windows mentre è in funzione.
it.ButtonNext=&Installa
fr.WizardSelectTasks=Installer Gumdrop
fr.SelectTasksDesc=Il prend la place de la barre des tâches de Windows quand il tourne.
fr.ButtonNext=&Installer
zh.WizardSelectTasks=安装 Gumdrop
zh.SelectTasksDesc=运行时会取代 Windows 任务栏。
zh.ButtonNext=安装(&I)
zh.SetupWindowTitle=安装 - %1
zh.ButtonCancel=取消
zh.ButtonFinish=完成(&F)
zh.ButtonYes=是(&Y)
zh.ButtonNo=否(&N)
zh.WizardInstalling=正在安装
zh.InstallingLabel=正在将 [name] 安装到您的电脑，请稍候。
zh.StatusExtractFiles=正在解压文件...
zh.FinishedHeadingLabel=[name] 安装完成
zh.FinishedLabel=[name] 已安装到您的电脑。
zh.FinishedLabelNoIcons=[name] 已安装到您的电脑。
zh.ClickFinish=点击“完成”退出安装。
zh.ExitSetupTitle=退出安装
zh.ExitSetupMessage=安装尚未完成。现在退出将不会安装。%n%n退出安装吗？
zh.ConfirmUninstall=确定要删除 %1 吗？
zh.UninstallStatusLabel=正在从您的电脑中删除 %1，请稍候。
zh.UninstalledAll=%1 已从您的电脑中删除。

[CustomMessages]
en.Notes=Show notifications from other apps in the pill. Windows asks for an administrator once.
it.Notes=Mostra le notifiche delle altre app nella pillola. Windows chiede una volta un amministratore.
fr.Notes=Afficher les notifications des autres applis dans la pilule. Windows demande une fois un administrateur.
zh.Notes=在胶囊中显示其他应用的通知。Windows 会请求一次管理员权限。
en.Start=Start Gumdrop
it.Start=Avvia Gumdrop
fr.Start=Lancer Gumdrop
zh.Start=启动 Gumdrop

[Tasks]
Name: notifications; Description: "{cm:Notes}"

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
; A look that a friend sent opens in Gumdrop.
Root: HKCU; Subkey: "Software\Classes\.gumdrop"; ValueType: string; ValueData: "Gumdrop.Look"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Gumdrop.Look"; ValueType: string; ValueData: "Gumdrop look"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Gumdrop.Look\DefaultIcon"; ValueType: string; ValueData: "{app}\gumdrop.exe,0"
Root: HKCU; Subkey: "Software\Classes\Gumdrop.Look\shell\open\command"; ValueType: string; ValueData: """{app}\gumdrop.exe"" ""%1"""

[Run]
; The package never changes, so an update leaves it alone.
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\package\register.ps1"""; Flags: runhidden; Tasks: notifications; Check: not Updating and Trust; StatusMsg: "Turning on notifications..."
Filename: "{app}\gumdrop.exe"; Description: "{cm:Start}"; Flags: nowait postinstall skipifsilent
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
  Result := WizardSilent and (Closed or (ExpandConstant('{param:UPDATE|no}') = 'yes'));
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
