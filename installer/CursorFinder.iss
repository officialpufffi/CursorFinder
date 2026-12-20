#ifndef AppVersion
  #error AppVersion is required
#endif
#ifndef AppExe
  #error AppExe is required
#endif
#ifndef OutputPath
  #error OutputPath is required
#endif
#ifndef PackageName
  #define PackageName "CursorFinder-" + AppVersion
#endif
#ifndef TargetArch
  #define TargetArch "x64compatible"
#endif

[Setup]
AppId={{AA17C490-4E25-44B7-99F4-A9CE485F4E66}
AppName=CursorFinder
AppVersion={#AppVersion}
AppPublisher=officialpufffi
AppPublisherURL=https://github.com/officialpufffi/CursorFinder
AppSupportURL=https://github.com/officialpufffi/CursorFinder/issues
DefaultDirName={localappdata}\Programs\CursorFinder
DefaultGroupName=CursorFinder
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed={#TargetArch}
ArchitecturesInstallIn64BitMode={#TargetArch}
AppMutex=Local\CursorFinder.SingleInstance
SetupMutex=Local\CursorFinder.Setup
OutputDir={#OutputPath}
OutputBaseFilename={#PackageName}-Setup
UninstallDisplayIcon={app}\CursorFinder.exe
SetupIconFile=..\assets\icons\app.ico
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
ChangesAssociations=no
UsePreviousAppDir=yes
UsePreviousTasks=yes
VersionInfoVersion={#AppVersion}.0

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:AdditionalIcons}"; GroupDescription: "{cm:Shortcuts}"; Flags: unchecked

[CustomMessages]
english.AdditionalIcons=Create a desktop shortcut
english.Shortcuts=Shortcuts:
german.AdditionalIcons=Desktop-Verknüpfung erstellen
german.Shortcuts=Verknüpfungen:
#include "VersionMessages.iss"

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; DestName: "CursorFinder.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD_PARTY_LICENSES.html"; DestDir: "{app}"; Flags: ignoreversion
Source: "release-helper.ps1"; Flags: dontcopy
Source: "handoff.ps1"; Flags: dontcopy

[Icons]
Name: "{userprograms}\CursorFinder"; Filename: "{app}\CursorFinder.exe"; Parameters: "--show-settings"
Name: "{userdesktop}\CursorFinder"; Filename: "{app}\CursorFinder.exe"; Parameters: "--show-settings"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "CursorFinder"; ValueData: """{app}\CursorFinder.exe"" --autostart"; Check: EnableStartupByDefault
Root: HKCU; Subkey: "Software\CursorFinder"; ValueType: string; ValueName: "InstallPath"; ValueData: "{app}"; Flags: uninsdeletevalue uninsdeletekeyifempty

[Run]
Filename: "{app}\CursorFinder.exe"; Parameters: "--show-settings"; Description: "{cm:LaunchProgram,CursorFinder}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\CursorFinder.exe.update.log"
Type: files; Name: "{app}\CursorFinder.exe.update-error"

[Code]
#include "CloseRunningApp.iss"
#include "VersionSelection.iss"

function EnableStartupByDefault: Boolean;
begin
  Result := not RegValueExists(HKCU, 'Software\CursorFinder', 'InstallPath');
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Command, Expected: String;
begin
  if CurUninstallStep = usUninstall then
  begin
    Expected := '"' + ExpandConstant('{app}\CursorFinder.exe') + '"';
    if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'CursorFinder', Command) then
      if Pos(Lowercase(Expected), Lowercase(Command)) = 1 then
        RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'CursorFinder');
  end;
end;
