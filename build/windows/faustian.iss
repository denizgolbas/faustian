; Faustian's Windows installer (Inno Setup 6): per user, no administrator rights, into
; %LOCALAPPDATA%\Programs\Faustian, with a Start menu entry, the `faustian` command on the user's
; PATH and an uninstaller. Built by installer.ps1, which passes:
;   /DAppDir=<the built folder>  /DAppVersion=<version>  /DArch=x64|arm64  /DOutDir=<dist>  /DOutName=<file name>
; Settings, chats and accounts live in the user's profile (.faustian, .faustian-editor) and are not
; touched by installing, updating or uninstalling.

#ifndef Arch
  #define Arch "x64"
#endif

[Setup]
; One id per architecture, so an x64 and an ARM install are told apart. Never change these.
#if Arch == "arm64"
AppId={{0E217018-4E84-4761-8884-716EE737198D}
ArchitecturesAllowed=arm64
#else
AppId={{81BC9877-C6D8-4146-AACE-6796C4183BAC}
ArchitecturesAllowed=x64compatible
#endif
ArchitecturesInstallIn64BitMode=x64compatible arm64
AppName=Faustian
AppVersion={#AppVersion}
AppVerName=Faustian {#AppVersion}
AppPublisher=Faustian
AppPublisherURL=https://github.com/denizgolbas/faustian
AppSupportURL=https://github.com/denizgolbas/faustian/issues
DefaultDirName={localappdata}\Programs\Faustian
DefaultGroupName=Faustian
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
OutputDir={#OutDir}
OutputBaseFilename={#OutName}
SetupIconFile=..\..\assets\icon.ico
UninstallDisplayIcon={app}\Faustian.exe
UninstallDisplayName=Faustian
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; The editor holds this mutex while it runs (product.json win32MutexName), so setup can close it.
AppMutex=faustian
CloseApplications=yes
RestartApplications=no
ChangesEnvironment=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"

[CustomMessages]
english.AddToPath=Add the faustian command to PATH (a new terminal finds it)
turkish.AddToPath=faustian komutunu PATH'e ekle (yeni bir terminal onu bulur)
english.OtherTasks=Other:
turkish.OtherTasks=Diğer:

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "addtopath"; Description: "{cm:AddToPath}"; GroupDescription: "{cm:OtherTasks}"

[InstallDelete]
; An update replaces the whole app: files an older build had and this one does not must go.
Type: filesandordirs; Name: "{app}\resources"
Type: filesandordirs; Name: "{app}\locales"

[Files]
Source: "{#AppDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
; The id matches product.json's win32AppUserModelId: taskbar pinning and notifications use it.
Name: "{autoprograms}\Faustian"; Filename: "{app}\Faustian.exe"; AppUserModelID: "Faustian.Faustian"
Name: "{autodesktop}\Faustian"; Filename: "{app}\Faustian.exe"; Tasks: desktopicon; AppUserModelID: "Faustian.Faustian"

[Run]
Filename: "{app}\Faustian.exe"; Description: "{cm:LaunchProgram,Faustian}"; Flags: nowait postinstall skipifsilent

[Registry]
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}\bin"; Tasks: addtopath; Check: NeedsAddPath(ExpandConstant('{app}\bin'))

[Code]
function PathHas(Path, Dir: string): Boolean;
begin
  Result := Pos(';' + Uppercase(Dir) + ';', ';' + Uppercase(Path) + ';') > 0;
end;

function NeedsAddPath(Dir: string): Boolean;
var
  Path: string;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Path) then
    Path := '';
  Result := not PathHas(Path, Dir);
end;

{ Uninstalling takes the bin folder off the user's PATH again. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Path, Dir: string;
  At: Integer;
begin
  if CurUninstallStep <> usPostUninstall then
    exit;
  if not RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Path) then
    exit;
  Dir := ExpandConstant('{app}\bin');
  Path := ';' + Path + ';';
  At := Pos(';' + Uppercase(Dir) + ';', Uppercase(Path));
  if At = 0 then
    exit;
  Delete(Path, At, Length(Dir) + 1);
  Path := Copy(Path, 2, Length(Path) - 2);
  RegWriteExpandStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Path);
end;
