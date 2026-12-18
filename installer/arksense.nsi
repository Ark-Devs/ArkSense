; ArkSense installer (NSIS 3). Build from the repository root with:
;   makensis -DVERSION=0.5.0 -DBUILD=<folder with arksense.exe and WebView2Loader.dll> installer/arksense.nsi
;
; What it does, like a game installer checking for DirectX:
; * installs ArkSense to Program Files with the signed PawnIO modules;
; * checks for Microsoft's WebView2 runtime and downloads it if missing;
; * optionally installs the PawnIO driver (fans and CPU/board sensors);
; * optionally downloads the official OpenRGB build that ArkSense runs hidden;
; * optionally turns on Start with Windows.

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"

!ifndef VERSION
  !define VERSION "0.0.0"
!endif
!ifndef BUILD
  !define BUILD "build"
!endif

Name "ArkSense ${VERSION}"
OutFile "..\dist\ArkSense-${VERSION}-setup.exe"
InstallDir "$PROGRAMFILES64\ArkSense"
InstallDirRegKey HKLM "Software\ArkSense" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
BrandingText "ArkSense ${VERSION}"

!define MUI_ICON "..\crates\arklight-app\icons\icon.ico"
!define MUI_UNICON "..\crates\arklight-app\icons\icon.ico"
!define MUI_ABORTWARNING
!define MUI_COMPONENTSPAGE_SMALLDESC
!define MUI_FINISHPAGE_RUN "$INSTDIR\arksense.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open ArkSense"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\ArkSense"
!define WEBVIEW2_GUID "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "ArkSense needs 64-bit Windows 10 or 11."
    Abort
  ${EndIf}
  SetRegView 64
FunctionEnd

; Microsoft's documented check: a version under EdgeUpdate\Clients.
Function HasWebView2
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_GUID}" "pv"
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_GUID}" "pv"
  ${EndIf}
  ${If} $0 == "0.0.0.0"
    StrCpy $0 ""
  ${EndIf}
FunctionEnd

Section "ArkSense" SecMain
  SectionIn RO
  ExecWait 'taskkill /IM arksense.exe /F' $1
  SetOutPath "$INSTDIR"
  File "${BUILD}\arksense.exe"
  File "${BUILD}\WebView2Loader.dll"
  File "..\README.md"
  File "..\CREDITS.md"
  SetOutPath "$INSTDIR\third-party"
  File "..\third-party\*.*"
  SetOutPath "$INSTDIR\modules"
  File "payload\modules\LpcIO.bin"
  File "payload\modules\IntelMSR.bin"
  File "payload\modules\SmbusI801.bin"
  File "payload\modules\SmbusPIIX4.bin"
  File "payload\modules\SmbusNCT6793.bin"
  File "payload\modules\SmbusIntelSkylakeIMC.bin"
  File "payload\modules\COPYING"
  File "payload\modules\README.txt"
  SetOutPath "$INSTDIR\redist"
  File "payload\redist\PawnIO_setup.exe"
  File "payload\redist\PawnIO-COPYING.txt"
  File "payload\redist\README.txt"
  SetOutPath "$INSTDIR"

  DetailPrint "Checking for Microsoft WebView2 (draws ArkSense's window)..."
  Call HasWebView2
  ${If} $0 == ""
    DetailPrint "WebView2 is missing. Downloading Microsoft's installer..."
    nsExec::ExecToLog '"$SYSDIR\curl.exe" -L --fail --silent --show-error -o "$TEMP\MicrosoftEdgeWebview2Setup.exe" "https://go.microsoft.com/fwlink/p/?LinkId=2124703"'
    Pop $1
    ${If} $1 == "0"
      ExecWait '"$TEMP\MicrosoftEdgeWebview2Setup.exe" /silent /install' $1
      Delete "$TEMP\MicrosoftEdgeWebview2Setup.exe"
      DetailPrint "WebView2 installer finished with code $1."
    ${Else}
      MessageBox MB_ICONEXCLAMATION "WebView2 couldn't be downloaded. ArkSense's window needs it. Install it later from https://developer.microsoft.com/microsoft-edge/webview2/"
    ${EndIf}
  ${Else}
    DetailPrint "WebView2 $0 is already installed."
  ${EndIf}

  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKLM "Software\ArkSense" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayName" "ArkSense"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINST_KEY}" "Publisher" "Ark-Devs"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\arksense.exe"
  WriteRegStr HKLM "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoRepair" 1
  CreateShortcut "$SMPROGRAMS\ArkSense.lnk" "$INSTDIR\arksense.exe"
SectionEnd

Section "PawnIO driver (fan control and sensors)" SecPawn
  DetailPrint "Installing the PawnIO driver..."
  nsExec::ExecToLog '"$INSTDIR\arksense.exe" --install-component pawnio'
  Pop $1
  ${If} $1 == "3010"
    DetailPrint "PawnIO is installed. Restart Windows to finish."
    SetRebootFlag true
  ${ElseIf} $1 != "0"
    DetailPrint "PawnIO didn't install (code $1). You can try again from ArkSense: Settings, Setup."
  ${EndIf}
SectionEnd

Section "OpenRGB (RAM and other brands, downloaded)" SecOpenRgb
  DetailPrint "Downloading OpenRGB 1.1 from codeberg.org and checking it..."
  nsExec::ExecToLog '"$INSTDIR\arksense.exe" --install-component openrgb'
  Pop $1
  ${If} $1 != "0"
    DetailPrint "OpenRGB wasn't downloaded. You can try again from ArkSense: Settings, Setup."
  ${EndIf}
SectionEnd

Section "Start with Windows" SecBoot
  nsExec::ExecToLog '"$INSTDIR\arksense.exe" --autostart on'
  Pop $1
SectionEnd

Section "Desktop shortcut" SecDesk
  CreateShortcut "$DESKTOP\ArkSense.lnk" "$INSTDIR\arksense.exe"
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} "ArkSense itself. Also installs Microsoft WebView2 if this PC doesn't have it."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecPawn} "Signed driver for fan control and the CPU, voltage and board sensors. Skipped if it's already installed."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecOpenRgb} "Downloads the official OpenRGB 1.1 (about 30 MB) and checks it. ArkSense runs it hidden for RAM and other brands."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecBoot} "Opens ArkSense in the tray when you log on and puts your lighting back."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesk} "Adds an ArkSense icon to the desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  SetRegView 64
  ExecWait 'taskkill /IM arksense.exe /F' $1
  nsExec::ExecToLog '"$INSTDIR\arksense.exe" --autostart off'
  Pop $1
  Delete "$INSTDIR\arksense.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\CREDITS.md"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /r "$INSTDIR\third-party"
  RMDir /r "$INSTDIR\modules"
  RMDir /r "$INSTDIR\redist"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\ArkSense.lnk"
  Delete "$DESKTOP\ArkSense.lnk"
  DeleteRegKey HKLM "${UNINST_KEY}"
  DeleteRegKey HKLM "Software\ArkSense"
  ; Left in place on purpose: the PawnIO driver (other apps may use it; remove
  ; it from Windows' installed apps) and your settings in %APPDATA%\ArkSense.
SectionEnd
