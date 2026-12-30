; Robocopy codes 0 through 7 describe successful copies or differences.
!macro CompanionIOCopyBackup SOURCE DESTINATION OPTIONS
  nsExec::Exec '"$SYSDIR\robocopy.exe" "${SOURCE}" "${DESTINATION}" ${OPTIONS} /R:1 /W:1 /NJH /NJS /NFL /NDL /NP'
  Pop $3
  StrCmp $3 "error" backup_failed
  StrCmp $3 "timeout" backup_failed
  IntCmp $3 8 backup_failed 0 backup_failed

  nsExec::Exec '"$SYSDIR\robocopy.exe" "${SOURCE}" "${DESTINATION}" ${OPTIONS} /L /R:0 /W:0 /NJH /NJS /NFL /NDL /NP'
  Pop $3
  StrCmp $3 "0" 0 backup_failed
!macroend

!macro NSIS_HOOK_PREINSTALL
  IfFileExists "$INSTDIR\${MAINBINARYNAME}.exe" 0 backup_done

  ; Stop the installed processes before reading their data. Tauri checks again before copying.
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"

  ReadEnvStr $0 "LOCALAPPDATA"
  StrCmp $0 "" 0 +2
  StrCpy $0 "$LOCALAPPDATA"
  StrCpy $1 "$0\CompanionIO-UpgradeBackups"
  ClearErrors
  CreateDirectory "$1"
  IfErrors backup_failed
  GetTempFileName $2 "$1"
  IfErrors backup_failed
  Delete "$2"
  CreateDirectory "$2"
  IfErrors backup_failed

  !insertmacro CompanionIOCopyBackup "$INSTDIR" "$2\App" '${MAINBINARYNAME}.exe uninstall.exe LICENSE.txt'
  IfFileExists "$0\CompanionIO\*.*" 0 backup_regex
  !insertmacro CompanionIOCopyBackup "$0\CompanionIO" "$2\CompanionIO" '/E /XJ'
backup_regex:
  IfFileExists "$0\PoEOverlay\*.*" 0 backup_profile
  !insertmacro CompanionIOCopyBackup "$0\PoEOverlay" "$2\PoEOverlay" '/E /XJ'
backup_profile:
  IfFileExists "$0\com.perfectlayer.poeoverlay.settings\settings-webview\*.*" 0 backup_complete
  !insertmacro CompanionIOCopyBackup "$0\com.perfectlayer.poeoverlay.settings\settings-webview" "$2\settings-webview" '/E /XJ'
backup_complete:
  ClearErrors
  FileOpen $3 "$2\COMPLETE" w
  IfErrors backup_failed
  FileClose $3
  DetailPrint "CompanionIO upgrade backup: $2"
  Goto backup_done
backup_failed:
  DetailPrint "Could not verify the CompanionIO upgrade backup. Installation stopped."
  IfSilent +2
  MessageBox MB_ICONSTOP "CompanionIO could not complete its upgrade backup. Setup has stopped before replacing the app."
  SetErrorLevel 1
  Quit
backup_done:
!macroend
