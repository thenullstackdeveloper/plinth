; What the installer does besides copying the files.
; It never deletes a file it no longer brings, so the templates Plinth stopped
; bringing would stay in the menu. The user's own are in another folder.
!macro NSIS_HOOK_PREINSTALL
  Delete "$INSTDIR\templates\wow-demo.yaml"
  Delete "$INSTDIR\templates\wow-default-keys.yaml"
!macroend

; The installer takes the language of Windows without asking. The uninstaller asks for it
; when nobody wrote which one it was, as after an installation without windows (`/S`).
!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr HKCU "${MANUPRODUCTKEY}" "Installer Language" $LANGUAGE
!macroend
