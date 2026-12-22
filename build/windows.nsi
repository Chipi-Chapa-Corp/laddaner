Unicode true
!include "MUI2.nsh"
!include "x64.nsh"

Name "Laddaner"
!ifndef OUTPUT_FILE
  !define OUTPUT_FILE "..\dist\laddaner-windows-x64-setup.exe"
!endif
OutFile "${OUTPUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\Laddaner"
InstallDirRegKey HKCU "Software\Laddaner" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "icon.ico"
!define MUI_UNICON "icon.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "Laddaner requires 64-bit Windows."
    Abort
  ${EndIf}
  SetRegView 64
FunctionEnd

Section "Laddaner"
  SetOutPath "$INSTDIR"
  File /r "${PAYLOAD_DIR}\*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\Laddaner.lnk" "$INSTDIR\laddaner.exe"
  CreateShortcut "$SMPROGRAMS\Laddaner.lnk" "$INSTDIR\laddaner.exe"
  WriteRegStr HKCU "Software\Laddaner" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Laddaner" "DisplayName" "Laddaner"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Laddaner" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Laddaner" "Publisher" "Chipi Chapa Corp"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Laddaner" "DisplayIcon" "$INSTDIR\laddaner.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Laddaner" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Laddaner" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Laddaner" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Laddaner" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetRegView 64
  !include "${UNINSTALL_FILES}"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$DESKTOP\Laddaner.lnk"
  Delete "$SMPROGRAMS\Laddaner.lnk"
  DeleteRegKey HKCU "Software\Laddaner"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Laddaner"
SectionEnd
