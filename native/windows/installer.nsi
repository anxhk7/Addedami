Unicode true
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma
AllowSkipFiles off

!include "MUI2.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"

Var UpdateMode

; The smoke test has its own directory, shortcut and Installed apps entry.
!ifdef TEST_ID
    !define SUFFIX " Test ${TEST_ID}"
!else
    !define SUFFIX ""
!endif
!define PRODUCT "Addedami Native Preview${SUFFIX}"
!define PROGRAMS "$LOCALAPPDATA\Programs\${PRODUCT}"
!define SHORTCUT "$SMPROGRAMS\${PRODUCT}.lnk"
!define REGKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AddedamiNativePreview${SUFFIX}"
!define ICON_FILE "..\..\src\assets\icons\Addedami-DD.ico"

Name "${PRODUCT}"
OutFile "${OUTPUT}"
InstallDir "${PROGRAMS}"
BrandingText "Addedami"
VIProductVersion "${FILE_VERSION}"
VIAddVersionKey /LANG=1033 "ProductName" "${PRODUCT}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "FileDescription" "${PRODUCT} Setup"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "LegalCopyright" "Copyright (c) 2026 Angelo Kodra"

!define MUI_ICON "${ICON_FILE}"
!define MUI_UNICON "${ICON_FILE}"
!define MUI_WELCOMEPAGE_TEXT "Install the emulator library for your Windows account. Close any running copy of the native preview first.$\r$\n$\r$\nThis preview runs alongside Addedami 0.3.0 and keeps its own library."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\addedami.exe"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!insertmacro MUI_PAGE_FINISH
!define MUI_UNCONFIRMPAGE_TEXT_TOP "Remove ${PRODUCT} and its Start menu shortcut? Your library, artwork and games will be kept."
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!macro StopWith message
    MessageBox MB_OK|MB_ICONSTOP "${message}" /SD IDOK
    !ifndef __UNINSTALL__
        ${If} $UpdateMode == "1"
        ${AndIf} ${FileExists} "$INSTDIR\addedami.exe"
            Exec '"$INSTDIR\addedami.exe"'
        ${EndIf}
    !endif
    SetErrorLevel 1
    Abort
!macroend

Function .onInit
    StrCpy $UpdateMode "0"
    ${GetParameters} $R0
    ClearErrors
    ${GetOptions} $R0 "/update" $R1
    ${IfNot} ${Errors}
        StrCpy $UpdateMode "1"
    ${EndIf}
    ClearErrors
    SetShellVarContext current
    SetRegView 64
    ; Even /D must not redirect installation into the stable app or a profile.
    StrCpy $INSTDIR "${PROGRAMS}"
    ${IfNot} ${RunningX64}
        !insertmacro StopWith "This preview requires 64-bit Windows."
    ${EndIf}
    ReadRegStr $0 HKCU "${REGKEY}" "InstallLocation"
    ${If} $0 != "$INSTDIR"
        ${If} $0 != ""
        ${OrIf} ${FileExists} "$INSTDIR\*.*"
        ${OrIf} ${FileExists} "${SHORTCUT}"
            !insertmacro StopWith "The preview location or shortcut is already in use. Check $INSTDIR before installing."
        ${EndIf}
    ${ElseIf} ${FileExists} "$INSTDIR\addedami.exe"
        StrCpy $2 0
        ${Do}
            ClearErrors
            FileOpen $1 "$INSTDIR\addedami.exe" a
            ${IfNot} ${Errors}
                FileClose $1
                ${ExitDo}
            ${EndIf}
            ${If} $UpdateMode != "1"
            ${OrIf} $2 >= 120
                !insertmacro StopWith "Close the native preview and try again."
            ${EndIf}
            IntOp $2 $2 + 1
            Sleep 250
        ${Loop}
    ${EndIf}
FunctionEnd

Section "Install"
    ClearErrors
    SetOutPath "$INSTDIR"
    SetOverwrite on
    File "/oname=addedami.exe" "${PAYLOAD}"
    File "/oname=LICENSE.txt" "..\..\LICENSE"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "${SHORTCUT}" "$INSTDIR\addedami.exe" "" "$INSTDIR\addedami.exe" 0
    WriteRegStr HKCU "${REGKEY}" "DisplayName" "${PRODUCT}"
    WriteRegStr HKCU "${REGKEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${REGKEY}" "Publisher" "Angelo Kodra"
    WriteRegStr HKCU "${REGKEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${REGKEY}" "DisplayIcon" '"$INSTDIR\addedami.exe",0'
    WriteRegStr HKCU "${REGKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKCU "${REGKEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
    WriteRegDWORD HKCU "${REGKEY}" "NoModify" 1
    WriteRegDWORD HKCU "${REGKEY}" "NoRepair" 1
    ${If} ${Errors}
        !insertmacro StopWith "Setup could not finish. Run the installer again to repair the preview."
    ${EndIf}
    ${If} $UpdateMode == "1"
        Exec '"$INSTDIR\addedami.exe"'
    ${EndIf}
SectionEnd

Function un.onInit
    SetShellVarContext current
    SetRegView 64
    ReadRegStr $0 HKCU "${REGKEY}" "InstallLocation"
    ${If} $INSTDIR != "${PROGRAMS}"
    ${OrIf} $0 != "$INSTDIR"
        !insertmacro StopWith "Run the uninstaller from the installed preview folder."
    ${EndIf}
FunctionEnd

Section "Uninstall"
    SetOutPath "$TEMP"
    ClearErrors
    Delete "$INSTDIR\addedami.exe"
    ${If} ${Errors}
        !insertmacro StopWith "Close the native preview and try again."
    ${EndIf}
    Delete "${SHORTCUT}"
    Delete "$INSTDIR\LICENSE.txt"
    ${If} ${Errors}
        !insertmacro StopWith "A preview file could not be removed. Close any open files and try again."
    ${EndIf}
    Delete "$INSTDIR\Uninstall.exe"
    DeleteRegKey HKCU "${REGKEY}"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Addedami"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Addedami"
    ; Keep unrelated files and never remove either application's data directory.
    RMDir "$INSTDIR"
SectionEnd
