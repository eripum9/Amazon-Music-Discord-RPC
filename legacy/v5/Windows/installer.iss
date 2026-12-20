#define MyAppName "Amazon Music RPC"
#define MyAppVersion "5.1.0"
#define MyAppPublisher "PumpgunStudios"
#define MyAppExeName "AmazonMusicRPC.exe"
#define MyAppId "{8F2B3A1E-4C5D-6E7F-8A9B-0C1D2E3F4A5B}"
#define BuiltExe AddBackslash(SourcePath) + "dist\" + MyAppExeName
#if GetFileVersionString(BuiltExe) != MyAppVersion || GetVersionNumbersString(BuiltExe) != MyAppVersion + ".0"
  #error "Built executable version does not match MyAppVersion; rebuild the executable first."
#endif

[Setup]
AppId={# "{" + MyAppId}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
OutputDir=installer_output
OutputBaseFilename=AmazonMusicRPC_Setup
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
Compression=lzma2/max
SolidCompression=yes
LZMANumBlockThreads=2
LZMABlockSize=32768
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
PrivilegesRequired=lowest
CloseApplications=no
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Additional shortcuts:"
Name: "startupentry"; Description: "Start with &Windows"; GroupDescription: "Startup:"

[Files]
Source: "dist\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion; BeforeInstall: KillRunningApp
Source: "icon.png"; DestDir: "{app}"; Flags: ignoreversion
Source: "icon.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\icon.ico"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\icon.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "AmazonMusicRPC"; ValueData: """{app}\{#MyAppExeName}"" --startup"; Flags: uninsdeletevalue; Tasks: startupentry

[Run]
Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\{#MyAppExeName}"; Parameters: "--uninstall-cleanup"; Flags: runhidden waituntilterminated; RunOnceId: "RemoveCredentialsAndIntegrations"
Filename: "taskkill"; Parameters: "/F /IM {#MyAppExeName}"; Flags: runhidden; RunOnceId: "KillApp"

[UninstallDelete]
Type: files; Name: "{userprograms}\{#MyAppName}\Amazon Music Metadata.lnk"
Type: files; Name: "{userprograms}\{#MyAppName}\Amazon Music Beta Metadata.lnk"
Type: files; Name: "{commonprograms}\{#MyAppName}\Amazon Music Metadata.lnk"
Type: files; Name: "{commonprograms}\{#MyAppName}\Amazon Music Beta Metadata.lnk"
Type: files; Name: "{userappdata}\AmazonMusicRPC\*"
Type: dirifempty; Name: "{userappdata}\AmazonMusicRPC"
Type: dirifempty; Name: "{userprograms}\{#MyAppName}"
Type: dirifempty; Name: "{commonprograms}\{#MyAppName}"

[Code]
procedure CurStepChanged(CurStep: TSetupStep);
var
  RegKey, InstalledVersion: string;
  VersionMS, VersionLS: Cardinal;
begin
  if CurStep = ssPostInstall then
  begin
    RegKey := 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#MyAppId}_is1';
    if not RegKeyExists(HKEY_CURRENT_USER, RegKey) then
      RaiseException('The uninstall registry entry was not created.');
    if not GetVersionNumbers(ExpandConstant('{app}\{#MyAppExeName}'), VersionMS, VersionLS) then
      RaiseException('Installed executable version could not be read.');
    if not GetVersionNumbersString(ExpandConstant('{app}\{#MyAppExeName}'), InstalledVersion) or
       (InstalledVersion <> '{#MyAppVersion}.0') then
      RaiseException('Installed executable version does not match the installer.');
    if not RegWriteStringValue(HKEY_CURRENT_USER, RegKey, 'DisplayVersion', '{#MyAppVersion}') or
       not RegWriteDWordValue(HKEY_CURRENT_USER, RegKey, 'MajorVersion', VersionMS shr 16) or
       not RegWriteDWordValue(HKEY_CURRENT_USER, RegKey, 'MinorVersion', VersionMS and $FFFF) or
       not RegWriteDWordValue(HKEY_CURRENT_USER, RegKey, 'VersionMajor', VersionMS shr 16) or
       not RegWriteDWordValue(HKEY_CURRENT_USER, RegKey, 'VersionMinor', VersionMS and $FFFF) then
      RaiseException('Could not update the uninstall version.');
  end;
end;

procedure KillRunningApp;
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /T /IM "{#MyAppExeName}"', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(800);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  RegKey: string;
begin
  if CurUninstallStep = usUninstall then
  begin
    RegKey := 'Software\Microsoft\Windows\CurrentVersion\Run';
    RegDeleteValue(HKEY_CURRENT_USER, RegKey, 'AmazonMusicRPC');
  end;
end;
