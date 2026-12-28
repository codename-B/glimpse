; glimpse Inno Setup installer script
; Installs the glimpse COM shell extension for 3D model thumbnails
; in Windows Explorer.
;
; Build:
;   cargo build --release
;   "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer\glimpse.iss

#define MyAppName "glimpse"
#define MyAppVersion "0.5.0"
#define MyAppPublisher "glimpse Contributors"
#define MyAppURL "https://github.com/codename-B/glimpse"
#define MyAppDescription "3D model thumbnail previews in Windows Explorer"
#define MyCLSID "{{A4C82A78-4C33-4420-83C4-F77C8C80514D}"
#define MyThumbGUID "{{E357FCCD-A995-4576-B01F-234630154E96}"

[Setup]
AppId={#MyCLSID}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
UninstallDisplayName={#MyAppName} Thumbnail Provider
OutputDir=..\target\installer
OutputBaseFilename=glimpse-setup
Compression=lzma2
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64compatible
ArchitecturesAllowed=x64compatible
MinVersion=6.1sp1
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ChangesAssociations=yes
DisableProgramGroupPage=yes
DisableDirPage=yes
LicenseFile=..\LICENSE

[Files]
Source: "..\target\release\glimpse.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\release\glimpse-cli.exe"; DestDir: "{app}"; Flags: ignoreversion; Tasks: install_cli

; ---------------------------------------------------------------------------
; Tasks -- extension selection checkboxes
; ---------------------------------------------------------------------------
[Tasks]
Name: "ext_gltf";    Description: "Register .gltf (glTF 3D Model)";         GroupDescription: "File extensions to handle:"; Flags: checkedonce
Name: "ext_glb";     Description: "Register .glb (GLB 3D Model)";           GroupDescription: "File extensions to handle:"; Flags: checkedonce
Name: "ext_bbmodel"; Description: "Register .bbmodel (Blockbench 3D Model)"; GroupDescription: "File extensions to handle:"; Flags: checkedonce
Name: "ext_blockymodel"; Description: "Register .blockymodel (Hytale 3D Model)"; GroupDescription: "File extensions to handle:"; Flags: checkedonce
Name: "ext_stl";     Description: "Register .stl (STL 3D Model)";           GroupDescription: "File extensions to handle:"; Flags: checkedonce
Name: "ext_3mf";     Description: "Register .3mf (3MF 3D Model)";           GroupDescription: "File extensions to handle:"; Flags: checkedonce
Name: "ext_json";    Description: "Register .json (Vintage Story models)";  GroupDescription: "File extensions to handle:"; Flags: checkedonce
Name: "install_cli"; Description: "Install glimpse-cli.exe (command-line tool)"; GroupDescription: "Additional components:"

; ---------------------------------------------------------------------------
; Registry -- COM registration (always) + per-extension (conditional)
; ---------------------------------------------------------------------------
[Registry]

; --- COM InprocServer32 (always) ---
Root: HKA; Subkey: "SOFTWARE\Classes\CLSID\{#MyCLSID}"; ValueType: string; ValueName: ""; ValueData: "glimpse Thumbnail Provider"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\CLSID\{#MyCLSID}\InprocServer32"; ValueType: string; ValueName: ""; ValueData: "{app}\glimpse.dll"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\CLSID\{#MyCLSID}\InprocServer32"; ValueType: string; ValueName: "ThreadingModel"; ValueData: "Both"

; Force Explorer to use IInitializeWithFile instead of IInitializeWithStream.
; This is required for formats (like Vintage Story) that need to resolve external
; textures from the file system. Without this, VS models appear greyscale.
Root: HKA; Subkey: "SOFTWARE\Classes\CLSID\{#MyCLSID}"; ValueType: dword; ValueName: "DisableProcessIsolation"; ValueData: "1"

; --- Shell Extensions Approved (always) ---
Root: HKLM; Subkey: "SOFTWARE\Microsoft\Windows\CurrentVersion\Shell Extensions\Approved"; ValueType: string; ValueName: "{#MyCLSID}"; ValueData: "glimpse Thumbnail Provider"; Flags: uninsdeletevalue; Check: IsAdminInstallMode

; --- .gltf ---
Root: HKA; Subkey: "SOFTWARE\Classes\.gltf"; ValueType: string; ValueName: ""; ValueData: "gltffile"; Tasks: ext_gltf
Root: HKA; Subkey: "SOFTWARE\Classes\.gltf"; ValueType: string; ValueName: "Content Type"; ValueData: "model/gltf+json"; Tasks: ext_gltf
Root: HKA; Subkey: "SOFTWARE\Classes\.gltf"; ValueType: string; ValueName: "PerceivedType"; ValueData: "document"; Tasks: ext_gltf
Root: HKA; Subkey: "SOFTWARE\Classes\.gltf\ShellEx\{#MyThumbGUID}"; ValueType: string; ValueName: ""; ValueData: "{#MyCLSID}"; Tasks: ext_gltf; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\gltffile"; ValueType: string; ValueName: ""; ValueData: "glTF 3D Model"; Tasks: ext_gltf; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\gltffile\ShellEx\{#MyThumbGUID}"; ValueType: string; ValueName: ""; ValueData: "{#MyCLSID}"; Tasks: ext_gltf; Flags: uninsdeletekey

; --- .glb ---
Root: HKA; Subkey: "SOFTWARE\Classes\.glb"; ValueType: string; ValueName: ""; ValueData: "glbfile"; Tasks: ext_glb
Root: HKA; Subkey: "SOFTWARE\Classes\.glb"; ValueType: string; ValueName: "Content Type"; ValueData: "model/gltf-binary"; Tasks: ext_glb
Root: HKA; Subkey: "SOFTWARE\Classes\.glb"; ValueType: string; ValueName: "PerceivedType"; ValueData: "document"; Tasks: ext_glb
Root: HKA; Subkey: "SOFTWARE\Classes\.glb\ShellEx\{#MyThumbGUID}"; ValueType: string; ValueName: ""; ValueData: "{#MyCLSID}"; Tasks: ext_glb; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\glbfile"; ValueType: string; ValueName: ""; ValueData: "GLB 3D Model"; Tasks: ext_glb; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\glbfile\ShellEx\{#MyThumbGUID}"; ValueType: string; ValueName: ""; ValueData: "{#MyCLSID}"; Tasks: ext_glb; Flags: uninsdeletekey

; --- .bbmodel ---
Root: HKA; Subkey: "SOFTWARE\Classes\.bbmodel"; ValueType: string; ValueName: ""; ValueData: "bbmodelfile"; Tasks: ext_bbmodel
Root: HKA; Subkey: "SOFTWARE\Classes\.bbmodel"; ValueType: string; ValueName: "Content Type"; ValueData: "application/json"; Tasks: ext_bbmodel
Root: HKA; Subkey: "SOFTWARE\Classes\.bbmodel"; ValueType: string; ValueName: "PerceivedType"; ValueData: "document"; Tasks: ext_bbmodel
Root: HKA; Subkey: "SOFTWARE\Classes\.bbmodel\ShellEx\{#MyThumbGUID}"; ValueType: string; ValueName: ""; ValueData: "{#MyCLSID}"; Tasks: ext_bbmodel; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\bbmodelfile"; ValueType: string; ValueName: ""; ValueData: "Blockbench 3D Model"; Tasks: ext_bbmodel; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\bbmodelfile\ShellEx\{#MyThumbGUID}"; ValueType: string; ValueName: ""; ValueData: "{#MyCLSID}"; Tasks: ext_bbmodel; Flags: uninsdeletekey

; --- .blockymodel (keep existing association) ---
Root: HKA; Subkey: "SOFTWARE\Classes\.blockymodel\ShellEx\{#MyThumbGUID}"; ValueType: string; ValueName: ""; ValueData: "{#MyCLSID}"; Tasks: ext_blockymodel; Flags: uninsdeletekey

; --- .stl (keep existing association) ---
Root: HKA; Subkey: "SOFTWARE\Classes\.stl\ShellEx\{#MyThumbGUID}"; ValueType: string; ValueName: ""; ValueData: "{#MyCLSID}"; Tasks: ext_stl; Flags: uninsdeletekey

; --- .3mf (keep existing association) ---
Root: HKA; Subkey: "SOFTWARE\Classes\.3mf\ShellEx\{#MyThumbGUID}"; ValueType: string; ValueName: ""; ValueData: "{#MyCLSID}"; Tasks: ext_3mf; Flags: uninsdeletekey

; --- .json (Vintage Story -- do NOT override file type association) ---
Root: HKA; Subkey: "SOFTWARE\Classes\.json\ShellEx\{#MyThumbGUID}"; ValueType: string; ValueName: ""; ValueData: "{#MyCLSID}"; Tasks: ext_json; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\jsonfile\ShellEx\{#MyThumbGUID}"; ValueType: string; ValueName: ""; ValueData: "{#MyCLSID}"; Tasks: ext_json; Flags: uninsdeletevalue

; ---------------------------------------------------------------------------
; Clean up install directory on uninstall
; ---------------------------------------------------------------------------
[UninstallDelete]
Type: filesandordirs; Name: "{app}"

; ---------------------------------------------------------------------------
; Pascal Script
; ---------------------------------------------------------------------------
[Code]

var
  ExplorerNeedsRestart: Boolean;

function DllPath: String;
begin
  Result := ExpandConstant('{app}\glimpse.dll');
end;

procedure KillExplorer;
var
  ResultCode: Integer;
begin
  Exec('taskkill.exe', '/F /IM explorer.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(500);
end;

// We can't delete a DLL that's in use, but we can rename it.
procedure MoveLoadedDllAside;
begin
  DelTree(ExpandConstant('{app}\*.old'), False, True, False);
  if FileExists(DllPath) and not DeleteFile(DllPath) then
  begin
    RenameFile(DllPath, DllPath + '.' + GetDateTimeString('yyyymmddhhnnss', #0, #0) + '.old');
    ExplorerNeedsRestart := True;
  end;
end;

// Register the thumbnail handler on an existing file-type class if one
// exists for the given extension.
procedure RegisterOnExistingClass(Extension: String);
var
  ClassName: String;
begin
  if RegQueryStringValue(HKEY_CLASSES_ROOT, Extension, '', ClassName) and (ClassName <> '') then
    RegWriteStringValue(
      HKA,
      'SOFTWARE\Classes\' + ClassName + '\ShellEx\{E357FCCD-A995-4576-B01F-234630154E96}',
      '',
      '{A4C82A78-4C33-4420-83C4-F77C8C80514D}');
end;

procedure UnregisterFromExistingClass(Extension: String);
var
  ClassName: String;
begin
  if RegQueryStringValue(HKEY_CLASSES_ROOT, Extension, '', ClassName) and (ClassName <> '') then
    RegDeleteKeyIncludingSubkeys(
      HKA,
      'SOFTWARE\Classes\' + ClassName + '\ShellEx\{E357FCCD-A995-4576-B01F-234630154E96}');
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  ResultCode: Integer;
begin
  if CurStep = ssInstall then
    MoveLoadedDllAside;

  if CurStep = ssPostInstall then
  begin
    // e.g. .bbmodel may already belong to Blockbench
    if WizardIsTaskSelected('ext_gltf') then
      RegisterOnExistingClass('.gltf');
    if WizardIsTaskSelected('ext_glb') then
      RegisterOnExistingClass('.glb');
    if WizardIsTaskSelected('ext_bbmodel') then
      RegisterOnExistingClass('.bbmodel');
    if WizardIsTaskSelected('ext_blockymodel') then
      RegisterOnExistingClass('.blockymodel');
    if WizardIsTaskSelected('ext_stl') then
      RegisterOnExistingClass('.stl');
    if WizardIsTaskSelected('ext_3mf') then
      RegisterOnExistingClass('.3mf');
    if WizardIsTaskSelected('ext_json') then
      RegisterOnExistingClass('.json');

    if ExplorerNeedsRestart and
       (SuppressibleMsgBox('The previous version of glimpse is still loaded.' + #13#10 + #13#10 +
                           'Restart Windows Explorer now to switch to the new version?',
                           mbConfirmation, MB_YESNO, IDNO) = IDYES) then
    begin
      KillExplorer;
      ExecAsOriginalUser(ExpandConstant('{win}\explorer.exe'), '', '', SW_SHOWNORMAL, ewNoWait, ResultCode);
    end;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    UnregisterFromExistingClass('.gltf');
    UnregisterFromExistingClass('.glb');
    UnregisterFromExistingClass('.bbmodel');
    UnregisterFromExistingClass('.blockymodel');
    UnregisterFromExistingClass('.stl');
    UnregisterFromExistingClass('.3mf');
    UnregisterFromExistingClass('.json');

    if FileExists(DllPath) and not DeleteFile(DllPath) and
       (SuppressibleMsgBox('Windows Explorer is still using glimpse.' + #13#10 + #13#10 +
                           'Restart Explorer now so its files can be removed?',
                           mbConfirmation, MB_YESNO, IDNO) = IDYES) then
    begin
      KillExplorer;
      ExplorerNeedsRestart := True;
    end;
  end;

  if (CurUninstallStep = usPostUninstall) and ExplorerNeedsRestart then
    Exec(ExpandConstant('{win}\explorer.exe'), '', '', SW_SHOWNORMAL, ewNoWait, ResultCode);
end;
