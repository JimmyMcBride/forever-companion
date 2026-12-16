; Leave upgrades and unrelated startup entries intact. Match the command
; saved by tauri-plugin-autostart / auto-launch for this exact installation.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    Push $0
    ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Forever Companion"
    ${If} $0 == "$INSTDIR\${MAINBINARYNAME}.exe --background"
    ${OrIf} $0 == '"$INSTDIR\${MAINBINARYNAME}.exe" --background'
      DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Forever Companion"
      DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Forever Companion"
    ${EndIf}
    Pop $0
  ${EndIf}
!macroend
