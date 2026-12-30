; Whoever deletes the mail and settings with the app also deletes the key of the vault, see src/secrets.rs.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    System::Call 'advapi32::CredDeleteW(w "vault.app.parcel.mail", i 1, i 0)'
  ${EndIf}
!macroend
