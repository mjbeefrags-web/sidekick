; Someone who ticks "Delete the application data" expects the API key to go too. It isn't a file, so the
; standard uninstaller doesn't know about it. Without the tick it stays, because installing a newer
; version by hand can uninstall the old one first.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    ; 1 is CRED_TYPE_GENERIC. The name is the one in sidekick-core's platform/windows.rs.
    System::Call 'advapi32::CredDeleteW(w "${PRODUCTNAME}/anthropic-api-key", i 1, i 0) i'
  ${EndIf}
!macroend
