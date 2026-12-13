; [Diubah oleh Gemini - 2026-12-10] Installer Windows NSIS untuk MacBook Notch v2.0.0 (Pure Native Rust, 0 WebView2, Per-User)
Unicode true
!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "2.0.0"
!endif
!ifndef STAGE_DIR
  !define STAGE_DIR "..\dist\MacBook-Notch-v2.0.0-win64"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "..\dist\MacBook-Notch-2.0.0-x64-setup.exe"
!endif

Name "MacBook Notch ${VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\MacBook Notch"
InstallDirRegKey HKCU "Software\MacBookNotch" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\macbook-notch.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Jalankan MacBook Notch sekarang"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${STAGE_DIR}\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Indonesian"
!insertmacro MUI_LANGUAGE "English"

Section "MacBook Notch (Utama)" SecMain
  SectionIn RO
  ; Hentikan proses lama & watchdog banner jika masih aktif sebelum menimpa biner
  nsExec::ExecToStack 'taskkill /F /IM macbook-notch.exe'
  Pop $0
  Pop $1
  Sleep 450
  nsExec::ExecToStack 'taskkill /F /IM macbook-notch-guard.exe'
  Pop $0
  Pop $1
  Sleep 200

  SetOutPath "$INSTDIR"
  File "${STAGE_DIR}\macbook-notch.exe"
  File "${STAGE_DIR}\macbook-notch-guard.exe"
  File "${STAGE_DIR}\LICENSE"
  File "${STAGE_DIR}\README.md"

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Pintasan Start Menu & Desktop
  CreateDirectory "$SMPROGRAMS\MacBook Notch"
  CreateShortCut "$SMPROGRAMS\MacBook Notch\MacBook Notch.lnk" "$INSTDIR\macbook-notch.exe"
  CreateShortCut "$SMPROGRAMS\MacBook Notch\Uninstall MacBook Notch.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortCut "$DESKTOP\MacBook Notch.lnk" "$INSTDIR\macbook-notch.exe"

  ; Entri Add/Remove Programs (HKCU per-user)
  WriteRegStr HKCU "Software\MacBookNotch" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MacBookNotch" "DisplayName" "MacBook Notch"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MacBookNotch" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MacBookNotch" "Publisher" "FenomanSKY"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MacBookNotch" "DisplayIcon" "$INSTDIR\macbook-notch.exe,0"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MacBookNotch" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MacBookNotch" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MacBookNotch" "NoRepair" 1
SectionEnd

Section "Uninstall"
  nsExec::ExecToStack 'taskkill /F /IM macbook-notch.exe'
  Pop $0
  Pop $1
  Sleep 450
  ; Pastikan banner notifikasi Windows dipulihkan sebelum menghapus biner
  nsExec::ExecToStack '"$INSTDIR\macbook-notch-guard.exe" restore-banners'
  Pop $0
  Pop $1
  nsExec::ExecToStack 'taskkill /F /IM macbook-notch-guard.exe'
  Pop $0
  Pop $1
  Sleep 200

  Delete "$INSTDIR\macbook-notch.exe"
  Delete "$INSTDIR\macbook-notch-guard.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$DESKTOP\MacBook Notch.lnk"
  Delete "$SMPROGRAMS\MacBook Notch\MacBook Notch.lnk"
  Delete "$SMPROGRAMS\MacBook Notch\Uninstall MacBook Notch.lnk"
  RMDir "$SMPROGRAMS\MacBook Notch"

  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "MacBookNotch"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MacBookNotch"
  DeleteRegKey HKCU "Software\MacBookNotch"
SectionEnd
