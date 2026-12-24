; Inno Setup script. Built by .github/workflows/ci.yml:
;   ISCC.exe /DAppVersion=0.1.0 installer\BSRenameStudio.iss
; scripts/package.ps1 -Sign adds /DSign and defines the sign tool "srs".
#ifndef AppVersion
  #error Pass /DAppVersion=x.y.z
#endif
#define AppExe "BSRenameStudio.exe"

[Setup]
; Never change AppId: Windows uses it to recognise upgrades.
AppId={{7C1B4E0A-6E0B-4C0E-9B52-3B0C4B1D9A61}
AppName=BS Rename Studio
AppVersion={#AppVersion}
AppPublisher=tuannm711
AppPublisherURL=https://github.com/tuannm711/BS-Rename-Studio
VersionInfoVersion={#AppVersion}
; Per-user install, no administrator rights.
PrivilegesRequired=lowest
DefaultDirName={autopf}\BS Rename Studio
DefaultGroupName=BS Rename Studio
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
ChangesAssociations=yes
ChangesEnvironment=yes
; With "checkedonce" below: an upgrade leaves the Explorer menu, the desktop icon
; and PATH as the user has them.
UsePreviousTasks=no
CloseApplications=yes
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\crates\srs-app\assets\app.ico
UninstallDisplayIcon={app}\{#AppExe}
OutputDir=..\target\installer
OutputBaseFilename=BSRenameStudio-{#AppVersion}-setup
#ifdef Sign
SignTool=srs $f
#endif

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "vi"; MessagesFile: "Vietnamese.isl"

[CustomMessages]
en.ExplorerMenu=Add “Rename with BS Rename Studio” to the right-click menu of files and folders
vi.ExplorerMenu=Thêm “Đổi tên bằng BS Rename Studio” vào menu chuột phải của file và thư mục
en.AddToPath=Add the command line program “srs” to PATH
vi.AddToPath=Thêm chương trình dòng lệnh “srs” vào PATH

[Tasks]
Name: explorermenu; Description: "{cm:ExplorerMenu}"; Flags: checkedonce
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked
Name: addtopath; Description: "{cm:AddToPath}"; Flags: unchecked

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\srs.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\THIRD-PARTY-LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
; Up to v0.1.0 the app was called Smart Rename Studio. An update stays in the folder it is in.
Type: files; Name: "{app}\SmartRenameStudio.exe"
Type: files; Name: "{autoprograms}\Smart Rename Studio.lnk"
Type: files; Name: "{autodesktop}\Smart Rename Studio.lnk"

[Icons]
Name: "{autoprograms}\BS Rename Studio"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\BS Rename Studio"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon
Name: "{autodesktop}\BS Rename Studio"; Filename: "{app}\{#AppExe}"; Check: HadOldDesktopIcon

[Registry]
; .srsw workspaces open with the app. The class keeps its first name: nobody sees it,
; and a new one would leave the old one behind.
Root: HKA; Subkey: "Software\Classes\.srsw"; ValueType: string; ValueData: "SmartRenameStudio.Workspace"; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKA; Subkey: "Software\Classes\SmartRenameStudio.Workspace"; ValueType: string; ValueData: "BS Rename Studio workspace"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\SmartRenameStudio.Workspace\DefaultIcon"; ValueType: string; ValueData: "{app}\{#AppExe},0"
Root: HKA; Subkey: "Software\Classes\SmartRenameStudio.Workspace\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExe}"" ""%1"""

[Run]
; An entry in the Explorer menu made under the old name; does nothing otherwise.
Filename: "{app}\{#AppExe}"; Parameters: "--refresh-menu"
Filename: "{app}\{#AppExe}"; Parameters: "--register-menu {language}"; Tasks: explorermenu
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,BS Rename Studio}"; Flags: nowait postinstall skipifsilent
; The app updates itself with /SILENT /RELAUNCH=1 (crates/srs-app/src/update.rs).
Filename: "{app}\{#AppExe}"; Parameters: "--after-update"; Flags: nowait; Check: Relaunch

; There is deliberately no [UninstallDelete]: %APPDATA%\SmartRename holds the
; journals needed to undo past runs, so uninstalling must leave it alone.

[UninstallRun]
; Also when the menu was switched on later, in Settings.
Filename: "{app}\{#AppExe}"; Parameters: "--unregister-menu"; RunOnceId: "ExplorerMenu"

[Code]
var
  OldDesktopIcon: Boolean;

{ Asked before [InstallDelete] removes it. }
function InitializeSetup: Boolean;
begin
  OldDesktopIcon := FileExists(ExpandConstant('{autodesktop}\Smart Rename Studio.lnk'));
  Result := True;
end;

function HadOldDesktopIcon: Boolean;
begin
  Result := OldDesktopIcon;
end;

function Relaunch: Boolean;
begin
  Result := ExpandConstant('{param:RELAUNCH|0}') = '1';
end;

{ Take the program folder out of the user's PATH, and put it at the end if wanted. }
procedure SetPath(Wanted: Boolean);
var
  Old, Rest, Item, New: String;
  P: Integer;
begin
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', Old) then
    Old := '';
  Rest := Old;
  New := '';
  while Rest <> '' do
  begin
    P := Pos(';', Rest);
    if P = 0 then
      P := Length(Rest) + 1;
    Item := Copy(Rest, 1, P - 1);
    Delete(Rest, 1, P);
    if (Item <> '') and (CompareText(RemoveBackslashUnlessRoot(Item), ExpandConstant('{app}')) <> 0) then
    begin
      if New <> '' then
        New := New + ';';
      New := New + Item;
    end;
  end;
  if Wanted then
  begin
    if New <> '' then
      New := New + ';';
    New := New + ExpandConstant('{app}');
  end;
  if Wanted or (Pos(Lowercase(ExpandConstant('{app}')), Lowercase(Old)) > 0) then
    RegWriteExpandStringValue(HKCU, 'Environment', 'Path', New);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then
    SetPath(True);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    SetPath(False);
end;
