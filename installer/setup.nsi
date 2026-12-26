Unicode true
Target amd64-unicode
!include MUI2.nsh
!include LogicLib.nsh
!include FileFunc.nsh
!define NAME "Autoren-Suite"
!define REG "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
Name "${NAME}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
InstallDirRegKey HKCU "${REG}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "${NAME} ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1031 "ProductName" "${NAME}"
VIAddVersionKey /LANG=1031 "FileDescription" "${NAME} Installation"
VIAddVersionKey /LANG=1031 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1031 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1031 "LegalCopyright" ""
!define MUI_ICON "../app/src-tauri/icons/icon.ico"
!define MUI_UNICON "../app/src-tauri/icons/icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\Autoren-Suite.exe"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "German"
!insertmacro MUI_LANGUAGE "English"
LangString RUNNING ${LANG_GERMAN} "Die Autoren-Suite ist noch geöffnet. Bitte schließen und dann auf Wiederholen klicken."
LangString RUNNING ${LANG_ENGLISH} "Autoren-Suite is still open. Please close it, then click Retry."
LangString NOWV ${LANG_GERMAN} "Auf diesem Rechner fehlt die Microsoft-Komponente WebView2. Soll die Download-Seite von Microsoft geöffnet werden?"
LangString NOWV ${LANG_ENGLISH} "The Microsoft component WebView2 is missing on this computer. Open Microsoft's download page?"
Section
  StrCpy $3 0
  SetOutPath "$INSTDIR"
  retry:
  ClearErrors
  ${If} ${FileExists} "$INSTDIR\Autoren-Suite.exe"
    FileOpen $0 "$INSTDIR\Autoren-Suite.exe" a
    ${If} ${Errors}
      ; Beim Update schließt sich das Programm gerade erst: bis zu 60 Sekunden warten
      ${If} ${Silent}
      ${AndIf} $3 < 120
        IntOp $3 $3 + 1
        Sleep 500
        Goto retry
      ${EndIf}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(RUNNING)" /SD IDCANCEL IDRETRY retry
      Abort
    ${EndIf}
    FileClose $0
  ${EndIf}
  File "/oname=Autoren-Suite.exe" "${EXE}"
  File "${DLL}"
  File /r "${LIZ}"
  File /r "${SPR}"
  ; Die Vorlesestimme ist groß. In Updates fehlt sie, dann bleibt die vorhandene liegen.
  !ifdef STIMME
    File /r "${STIMME}"
  !endif
  File /r /x "*.zip" "../erweiterung"
  RMDir /r "$INSTDIR\Browser-Erweiterung"
  Rename "$INSTDIR\erweiterung" "$INSTDIR\Browser-Erweiterung"
  ; Diesen Installer aufheben, damit man zur Vorversion zurück kann
  CreateDirectory "$INSTDIR\Installer"
  ReadRegStr $4 HKCU "${REG}" "DisplayVersion"
  ${If} $4 != "${VERSION}"
  ${AndIf} ${FileExists} "$INSTDIR\Installer\aktuell.exe"
    Delete "$INSTDIR\Installer\vorher.exe"
    Rename "$INSTDIR\Installer\aktuell.exe" "$INSTDIR\Installer\vorher.exe"
  ${EndIf}
  CopyFiles /SILENT "$EXEPATH" "$INSTDIR\Installer\aktuell.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\Autoren-Suite.exe"
  WriteUninstaller "$INSTDIR\Entfernen.exe"
  WriteRegStr HKCU "${REG}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${REG}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${REG}" "DisplayIcon" "$INSTDIR\Autoren-Suite.exe"
  WriteRegStr HKCU "${REG}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${REG}" "UninstallString" '"$INSTDIR\Entfernen.exe"'
  WriteRegDWORD HKCU "${REG}" "NoModify" 1
  WriteRegDWORD HKCU "${REG}" "NoRepair" 1
  ReadRegStr $1 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${If} $1 == ""
    ReadRegStr $1 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ${EndIf}
  ${If} $1 == ""
    MessageBox MB_YESNO|MB_ICONINFORMATION "$(NOWV)" /SD IDNO IDNO +2
    ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/"
  ${EndIf}
SectionEnd
; Nach einem Update aus dem Programm heraus wieder öffnen
Function .onInstSuccess
  ${If} ${Silent}
    ${GetParameters} $5
    ClearErrors
    ${GetOptions} $5 "/R" $6
    ${IfNot} ${Errors}
      Exec '"$INSTDIR\Autoren-Suite.exe"'
    ${EndIf}
  ${EndIf}
FunctionEnd
; Projekte, Einstellungen und Sicherungen bleiben beim Entfernen immer liegen
Section "Uninstall"
  Delete "$INSTDIR\Autoren-Suite.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  RMDir /r "$INSTDIR\Lizenzen"
  RMDir /r "$INSTDIR\Sprachdaten"
  RMDir /r "$INSTDIR\Stimme"
  RMDir /r "$INSTDIR\Installer"
  RMDir /r "$INSTDIR\Browser-Erweiterung"
  Delete "$INSTDIR\Entfernen.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  DeleteRegKey HKCU "${REG}"
SectionEnd
