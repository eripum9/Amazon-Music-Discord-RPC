Unicode true
ManifestDPIAware true
RequestExecutionLevel user

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "nsDialogs.nsh"
!include "LogicLib.nsh"

!ifndef APP_VERSION
  !error "APP_VERSION must be provided by build-native.ps1"
!endif
!ifndef APP_VERSION_NUM
  !error "APP_VERSION_NUM must be provided by build-native.ps1"
!endif
!ifndef OUTPUT_FILE
  !error "OUTPUT_FILE must be provided by build-native.ps1"
!endif
!ifndef APP_EXE_PATH
  !error "APP_EXE_PATH must be provided by build-native.ps1"
!endif
!ifndef APP_ICON_PATH
  !error "APP_ICON_PATH must be provided by build-native.ps1"
!endif

!define PRODUCT "Amazon Music RPC v6 Native"
!define APP_EXE "amazon-music-rpc-v6.exe"
!define STARTUP_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define STARTUP_VALUE "AmazonMusicRPCv6"
!define V6_PROFILE "$APPDATA\dev.eripum9.amazonmusicrpc.v6"
Var Migration
Var MigrateBox
Var MigrationFlag
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Amazon Music RPC v6 Native"

Name "${PRODUCT} ${APP_VERSION}"
OutFile "${OUTPUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\${PRODUCT}"
InstallDirRegKey HKCU "${UNINSTALL_KEY}" "InstallLocation"
Icon "${APP_ICON_PATH}"
UninstallIcon "${APP_ICON_PATH}"
ShowInstDetails show
ShowUninstDetails show
VIProductVersion "${APP_VERSION_NUM}"
VIAddVersionKey "ProductName" "${PRODUCT}"
VIAddVersionKey "FileDescription" "${PRODUCT} Installer"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "CompanyName" "PumpgunStudios"
VIAddVersionKey "LegalCopyright" "Copyright (c) eripum9"

!define MUI_ABORTWARNING
!define MUI_ICON "${APP_ICON_PATH}"
!define MUI_UNICON "${APP_ICON_PATH}"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
Page custom MigrationPage MigrationLeave
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch Amazon Music RPC v6"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  StrCpy $Migration 0
  StrCpy $MigrationFlag ""
  IfFileExists "${V6_PROFILE}\startup-v5.pending" resume 0
  IfFileExists "${V6_PROFILE}\migrated-v5" done 0
  IfFileExists "$APPDATA\AmazonMusicRPC\config.json" 0 done
  IfSilent silent interactive
  silent:
    ${GetParameters} $0
    ClearErrors
    ${GetOptions} $0 "/MIGRATEV5" $1
    IfErrors done resume
  interactive:
    StrCpy $Migration 1
    IfFileExists "${V6_PROFILE}\*.*" existing 0
    IfFileExists "${V6_PROFILE}.v5-swap\*.*" existing done
  existing:
    StrCpy $Migration 2
    StrCpy $MigrationFlag "--replace-preview"
    Goto done
  resume:
    StrCpy $Migration 3
  done:
FunctionEnd

Function MigrationPage
  ${If} $Migration == 0
  ${OrIf} $Migration == 3
    Abort
  ${EndIf}
  !insertmacro MUI_HEADER_TEXT "Bring your settings to v6" "Amazon Music RPC found a v5 profile for this Windows account."
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  ${NSD_CreateCheckbox} 0 0 100% 16u "Copy v5 settings and scrobbling accounts to v6"
  Pop $MigrateBox
  ${NSD_CreateLabel} 0 22u 100% 53u "Includes privacy preferences, Discord settings, song corrections, album art and saved Last.fm and ListenBrainz credentials. Credentials stay protected by Windows. If v5 starts at sign-in, v6 will take its place."
  Pop $0
  ${If} $Migration == 2
    ${NSD_CreateLabel} 0 78u 100% 37u "You already have a v6 profile. Leave this unchecked to keep it. Checking it replaces v6 settings and accounts with v5 and keeps a local backup of your previous v6 profile."
    Pop $0
  ${Else}
    ${NSD_Check} $MigrateBox
  ${EndIf}
  ${NSD_CreateLabel} 0 119u 100% 27u "Quit v5 from the tray before copying. Its installation and profile will remain available for rollback."
  Pop $0
  nsDialogs::Show
FunctionEnd

Function MigrationLeave
  ${NSD_GetState} $MigrateBox $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $Migration 3
  ${Else}
    StrCpy $Migration 0
  ${EndIf}
FunctionEnd

Function MigrateProfile
  retry:
    DetailPrint "Checking the v5 profile and saved credentials..."
    ClearErrors
    ExecWait '"$INSTDIR\${APP_EXE}" --migrate-v5 $MigrationFlag' $0
    IfErrors failed
    ${Switch} $0
      ${Case} 0
        DetailPrint "v5 migration complete."
        Return
      ${Case} 21
        StrCpy $1 "Last.fm"
        Goto reconnect
      ${Case} 22
        StrCpy $1 "ListenBrainz"
        Goto reconnect
      ${Case} 23
        StrCpy $1 "Last.fm and ListenBrainz"
        Goto reconnect
      ${Case} 10
        StrCpy $1 "Close v5 and v6, including their settings windows. Choose Quit from the tray menu, then retry."
        ${Break}
      ${Case} 11
        StrCpy $1 "Could not read the v5 settings. Check the original config.json and retry."
        ${Break}
      ${Case} 12
        StrCpy $1 "Could not read or verify a saved credential. Retry under the original Windows account. Your v5 profile is unchanged."
        ${Break}
      ${Case} 14
        StrCpy $1 "An existing v6 profile was found. Run setup interactively to choose whether to replace it."
        ${Break}
      ${Case} 15
        StrCpy $1 "Check the AmazonMusicRPC Windows startup entry and retry. Setup will not remove an unrecognized entry."
        ${Break}
      ${Case} 16
        StrCpy $1 "Could not create the metadata shortcut. Check the Start menu folder and retry."
        ${Break}
      ${Default}
        failed:
        StrCpy $1 "Could not migrate the profile. Check free space and access to your AppData folder, then retry."
    ${EndSwitch}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$1" /SD IDCANCEL IDRETRY retry
    SetErrorLevel 1
    Abort "Migration incomplete. Run setup again to retry."
  reconnect:
    DetailPrint "Settings copied. Reconnect $1 in Scrobbling."
    MessageBox MB_OK|MB_ICONINFORMATION "Settings copied. No usable saved credentials were found for $1. Reconnect in Settings > Scrobbling." /SD IDOK
FunctionEnd

Section "Install" SEC_INSTALL
  SetShellVarContext current
  IfFileExists "$INSTDIR\${APP_EXE}" 0 +3
    Exec '"$INSTDIR\${APP_EXE}" --quit'
    Sleep 1200
  SetOutPath "$INSTDIR"
  File "${APP_EXE_PATH}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Amazon Music RPC v6 Native"
  CreateShortcut "$SMPROGRAMS\Amazon Music RPC v6 Native\Amazon Music RPC v6 Native.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortcut "$DESKTOP\Amazon Music RPC v6 Native.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "PumpgunStudios"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" '"$INSTDIR\${APP_EXE}",0'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  ${If} $Migration == 3
    Call MigrateProfile
  ${EndIf}
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  IfFileExists "$INSTDIR\${APP_EXE}" 0 +3
    Exec '"$INSTDIR\${APP_EXE}" --quit'
    Sleep 1200

  ; This is the v6 value used by the app. Do not touch other startup entries.
  DeleteRegValue HKCU "${STARTUP_KEY}" "${STARTUP_VALUE}"
  Delete "$SMPROGRAMS\Amazon Music RPC v6 Native\Amazon Music RPC v6 Native.lnk"
  RMDir "$SMPROGRAMS\Amazon Music RPC v6 Native"
  Delete "$DESKTOP\Amazon Music RPC v6 Native.lnk"

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
