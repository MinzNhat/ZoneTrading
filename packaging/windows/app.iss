; ZoneTrading for users (Inno Setup 6), compiled by packaging/build_release.py: the trade app
; and ZoneTrading Connector in one file.
;
; It is built once. Core adds a note behind it for each host (zonetrading_core.desktop.app_packages):
; 512 bytes with the host's address and what to install ("app" for both programs,
; "connector" for the connector alone), then the mark ZTHOSTNOTE01.

#define AppName "ZoneTrading"
#define AppExe "zonetrading.exe"
#define LinkName "ZoneTrading Connector"
#define LinkExe "connector\zonetrading-connector.exe"

[Setup]
AppId={{7E0F5B3C-4A5D-4C0E-8E57-2D9A6B1C7F10}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=ZoneTrading
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDir}
OutputBaseFilename=ZoneTradingSetup
SetupIconFile={#Icon}
UninstallDisplayIcon={app}\{#LinkExe}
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
Type: filesandordirs; Name: "{app}\resources"; Check: WantsApp
Type: filesandordirs; Name: "{app}\connector"

[Files]
Source: "{#SourceDir}\app\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs; Check: WantsApp
Source: "{#SourceDir}\connector\*"; DestDir: "{app}\connector"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#CoreDir}\*"; DestDir: "{app}\connector\core"; Excludes: "\_internal\cloudflared"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"; Check: WantsApp
Name: "{group}\{#LinkName}"; Filename: "{app}\{#LinkExe}"
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon; Check: WantsApp
Name: "{userdesktop}\{#LinkName}"; Filename: "{app}\{#LinkExe}"; Tasks: desktopicon; Check: not WantsApp

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent; Check: WantsApp
Filename: "{app}\{#LinkExe}"; Description: "{cm:LaunchProgram,{#LinkName}}"; Flags: nowait postinstall skipifsilent; Check: not WantsApp

[UninstallDelete]
Type: files; Name: "{app}\host.txt"
Type: files; Name: "{app}\lang.txt"
Type: files; Name: "{app}\connector\lang.txt"

[Code]
const
  Mark = 'ZTHOSTNOTE01';
  NoteSize = 512;

var
  Host, Part: String;

procedure ReadNote;
var
  Source: TFileStream;
  Tail: AnsiString;
  Text: String;
  Cut: Integer;
begin
  Source := TFileStream.Create(ExpandConstant('{srcexe}'), fmOpenRead or fmShareDenyNone);
  try
    Source.Seek(Source.Size - NoteSize - Length(Mark), soFromBeginning);
    SetLength(Tail, NoteSize + Length(Mark));
    Source.ReadBuffer(Tail, NoteSize + Length(Mark));
  finally
    Source.Free;
  end;
  Text := String(Tail);
  if Copy(Text, NoteSize + 1, Length(Mark)) <> Mark then
    Exit;
  Cut := Pos(#10, Text);
  Host := Copy(Text, 1, Cut - 1);
  Text := Copy(Text, Cut + 1, NoteSize);
  Part := Copy(Text, 1, Pos(#10, Text) - 1);
end;

function InitializeSetup: Boolean;
begin
  ReadNote;
  Result := True;
end;

function WantsApp: Boolean;
begin
  Result := Part <> 'connector';
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Lang: String;
begin
  if CurStep = ssPostInstall then
  begin
    if Host <> '' then
      SaveStringToFile(ExpandConstant('{app}\host.txt'), Host + #13#10, False);
    Lang := ExpandConstant('{language}') + #13#10;
    if WantsApp then
      SaveStringToFile(ExpandConstant('{app}\lang.txt'), Lang, False);
    SaveStringToFile(ExpandConstant('{app}\connector\lang.txt'), Lang, False);
  end;
end;
