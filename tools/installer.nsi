; [Diubah oleh Gemini - 2026-12-13] Installer Windows NSIS 1-Biner untuk Lumen / Lumen Notch (Pure Native Rust, 0 WebView2, 0 Helper Background, Per-User)
Unicode true
!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "3.0.0"
!endif
!ifndef APP_NAME
  !define APP_NAME "Lumen Notch"
!endif
!ifndef REG_KEY
  !define REG_KEY "LumenNotch"
!endif
!ifndef EXE_NAME
  !define EXE_NAME "lumen-notch.exe"
!endif
!ifndef STAGE_DIR
  !define STAGE_DIR "..\dist\Lumen-Notch-v3.0.0-win64"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "..\dist\Lumen-Notch-3.0.0-x64-setup.exe"
!endif

Name "${APP_NAME} ${VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "Software\${REG_KEY}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE_NAME}"
!define MUI_FINISHPAGE_RUN_TEXT "Jalankan ${APP_NAME} sekarang"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${STAGE_DIR}\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Indonesian"
!insertmacro MUI_LANGUAGE "English"

Section "${APP_NAME} (Utama)" SecMain
  SectionIn RO
  ; Hentikan proses lama (Lumen maupun warisan MacBook Notch) secara bersih sebelum menimpa biner
  nsExec::ExecToStack 'taskkill /F /IM ${EXE_NAME}'
  Pop $0
  Pop $1
  nsExec::ExecToStack 'taskkill /F /IM lumen.exe'
  Pop $0
  Pop $1
  nsExec::ExecToStack 'taskkill /F /IM lumen-notch.exe'
  Pop $0
  Pop $1
  nsExec::ExecToStack 'taskkill /F /IM macbook-notch.exe'
  Pop $0
  Pop $1
  nsExec::ExecToStack 'taskkill /F /IM macbook-notch-guard.exe'
  Pop $0
  Pop $1
  Sleep 450

  SetOutPath "$INSTDIR"
  File "${STAGE_DIR}\${EXE_NAME}"
  File "${STAGE_DIR}\LICENSE"
  File "${STAGE_DIR}\README.md"

  ; Pastikan sisa banner notifikasi Windows dari versi lama dipulihkan seketika
  nsExec::ExecToStack '"$INSTDIR\${EXE_NAME}" --restore-banners'
  Pop $0
  Pop $1

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Pintasan Start Menu & Desktop
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${EXE_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${EXE_NAME}"

  ; Entri Add/Remove Programs (HKCU per-user)
  WriteRegStr HKCU "Software\${REG_KEY}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${REG_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${REG_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${REG_KEY}" "Publisher" "FenomanSKY"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${REG_KEY}" "DisplayIcon" "$INSTDIR\${EXE_NAME},0"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${REG_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${REG_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${REG_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  nsExec::ExecToStack 'taskkill /F /IM ${EXE_NAME}'
  Pop $0
  Pop $1
  Sleep 400
  ; Pulihkan banner notifikasi Windows & Taskbar sebelum menghapus biner tunggal
  nsExec::ExecToStack '"$INSTDIR\${EXE_NAME}" --recover-session'
  Pop $0
  Pop $1

  Delete "$INSTDIR\${EXE_NAME}"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$DESKTOP\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Lumen"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "MacBookNotch"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\RunOnce" "LumenSafeRecovery"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${REG_KEY}"
  DeleteRegKey HKCU "Software\${REG_KEY}"
SectionEnd
