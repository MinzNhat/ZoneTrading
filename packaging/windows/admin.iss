; ZoneTrading Admin installer (Inno Setup 6), compiled by packaging/build_release.py.
; Separate from ZoneTrading Server: own id, folder and data (%APPDATA%\ZoneTrading Admin,
; which stays when the program is removed).

#define AppName "ZoneTrading Admin"
#define AppExe "zt-admin.exe"

[Setup]
AppId={{C2C8B0B4-5D0E-4D0B-9A55-6B7C2E1F9A34}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=ZoneTrading
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDir}
OutputBaseFilename=ZoneTradingAdmin-Setup-{#AppVersion}
SetupIconFile={#Icon}
UninstallDisplayIcon={app}\{#AppExe}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
RestartApplications=no

[Languages]
Name: "vi"; MessagesFile: "compiler:Default.isl,{#SourcePath}\Vietnamese.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"

[InstallDelete]
; Files of an older version must not stay beside the new ones.
Type: filesandordirs; Name: "{app}\web"
Type: filesandordirs; Name: "{app}\core"
Type: filesandordirs; Name: "{app}\apps"
Type: filesandordirs; Name: "{app}\resources"

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\{#AppExe}"; Flags: nowait skipifnotsilent

[UninstallDelete]
Type: files; Name: "{app}\lang.txt"

[Code]
procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    SaveStringToFile(ExpandConstant('{app}\lang.txt'), ExpandConstant('{language}') + #13#10, False);
end;
