; Inno Setup script. Built by .github/workflows/ci.yml:
;   ISCC.exe /DAppVersion=0.1.0 installer\SmartRenameStudio.iss
#ifndef AppVersion
  #error Pass /DAppVersion=x.y.z
#endif
#define AppExe "SmartRenameStudio.exe"

[Setup]
; Never change AppId: Windows uses it to recognise upgrades.
AppId={{7C1B4E0A-6E0B-4C0E-9B52-3B0C4B1D9A61}
AppName=Smart Rename Studio
AppVersion={#AppVersion}
AppPublisher=tuannm711
AppPublisherURL=https://github.com/tuannm711/SmartRenameStudio
VersionInfoVersion={#AppVersion}
; Per-user install, no administrator rights.
PrivilegesRequired=lowest
DefaultDirName={autopf}\Smart Rename Studio
DefaultGroupName=Smart Rename Studio
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
ChangesAssociations=yes
CloseApplications=yes
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\crates\srs-app\assets\app.ico
UninstallDisplayIcon={app}\{#AppExe}
OutputDir=..\target\installer
OutputBaseFilename=SmartRenameStudio-{#AppVersion}-setup

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Smart Rename Studio"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\Smart Rename Studio"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
; .srsw workspaces open with the app
Root: HKA; Subkey: "Software\Classes\.srsw"; ValueType: string; ValueData: "SmartRenameStudio.Workspace"; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKA; Subkey: "Software\Classes\SmartRenameStudio.Workspace"; ValueType: string; ValueData: "Smart Rename Studio workspace"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\SmartRenameStudio.Workspace\DefaultIcon"; ValueType: string; ValueData: "{app}\{#AppExe},0"
Root: HKA; Subkey: "Software\Classes\SmartRenameStudio.Workspace\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExe}"" ""%1"""

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,Smart Rename Studio}"; Flags: nowait postinstall skipifsilent

; There is deliberately no [UninstallDelete]: %APPDATA%\SmartRename holds the
; journals needed to undo past runs, so uninstalling must leave it alone.
