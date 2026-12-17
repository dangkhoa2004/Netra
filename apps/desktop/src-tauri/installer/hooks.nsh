; Netra NSIS hooks.
; The collector runs independently of the window, so stop it (over its own
; IPC, no process killing) before files are replaced or removed.

!macro NSIS_HOOK_PREINSTALL
  IfFileExists "$INSTDIR\netra-collector.exe" 0 +3
    nsExec::Exec '"$INSTDIR\netra-collector.exe" stop'
    Sleep 2000
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  IfFileExists "$INSTDIR\netra-collector.exe" 0 +3
    nsExec::Exec '"$INSTDIR\netra-collector.exe" stop'
    Sleep 2000
  ; Remove Netra's own launch-at-sign-in entry (written by Settings → General).
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Netra"
  ; Recorded data in %LOCALAPPDATA%\Netra is intentionally kept.
!macroend
