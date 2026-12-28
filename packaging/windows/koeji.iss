; build.ps1 supplies the validated ZIP contents and the workspace version.
[Setup]
AppId={{7C3D9E4A-2B18-4F6C-9A5E-8D4B1F2E6C30}
AppName=Koeji
AppVersion={#AppVersion}
AppPublisher=Koeji contributors
AppPublisherURL=https://github.com/Pranab-kr/koeji
AppUpdatesURL=https://github.com/Pranab-kr/koeji/releases
VersionInfoVersion={#NumericVersion}
VersionInfoDescription=Koeji Setup
PrivilegesRequired=lowest
DefaultDirName={autopf}\Koeji
DisableProgramGroupPage=yes
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\..\crates\ui\icon.ico
UninstallDisplayIcon={app}\koeji.exe
UninstallDisplayName=Koeji
ChangesAssociations=yes
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Payload}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\Koeji"; Filename: "{app}\koeji.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\Koeji"; Filename: "{app}\koeji.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\Koeji"
Type: filesandordirs; Name: "{app}\local"

[Run]
Filename: "{app}\koeji.exe"; Description: "{cm:LaunchProgram,Koeji}"; Flags: nowait postinstall skipifsilent

[Code]
procedure QuitRunningKoeji;
var
  AppExe: string;
  ResultCode: Integer;
  Attempt: Integer;
begin
  AppExe := ExpandConstant('{app}\koeji.exe');
  if not FileExists(AppExe) then
    Exit;
  if Exec(AppExe, 'quit', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) and (ResultCode = 0) then
  begin
    for Attempt := 1 to 15 do
    begin
      Sleep(200);
      if (not Exec(AppExe, 'status', '', SW_HIDE, ewWaitUntilTerminated, ResultCode)) or (ResultCode <> 0) then
        break;
    end;
    Sleep(200);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  QuitRunningKoeji;
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    QuitRunningKoeji;
end;
