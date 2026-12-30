; What the installer and the uninstaller do besides what Tauri has them do.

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

; Whether the box was ticked, whatever is done with it.
Var AskedToDelete

; A newer installer can run this uninstaller to replace this version, with its windows and
; without `/UPDATE`: then nothing of the user is deleted, whatever is ticked. It runs it where it
; is; Windows runs `uninstall.exe` too, which goes on in a copy of itself with another name.
!macro NSIS_HOOK_PREUNINSTALL
  StrCpy $AskedToDelete $DeleteAppDataCheckboxState
  ${If} $EXEFILE == "uninstall.exe"
    StrCpy $DeleteAppDataCheckboxState 0
  ${EndIf}
!macroend

; With `Delete the application data` ticked, Tauri deletes the folders with the identifier of the
; app. The preferences and the user's templates are in this other one. If they are still there, as
; after an update or with a file another program has open, it says so.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $AskedToDelete = 1
    SetShellVarContext current
    ${If} $APPDATA != ""
      ${If} $DeleteAppDataCheckboxState = 1
      ${AndIf} $UpdateMode <> 1
        Push "$APPDATA\plinth"
        Call un.DeleteTree
      ${EndIf}
      ${If} ${FileExists} "$APPDATA\plinth"
        !insertmacro SAY_DATA_IS_KEPT "$APPDATA\plinth"
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

; A macro, and not a `LangString`, because the languages are not known yet where this file is read.
; This file starts with a byte order mark: without it NSIS does not read these letters as UTF-8.
!macro SAY_DATA_IS_KEPT folder
  Push $0
  Push $1
  StrCpy $0 "Your preferences and templates are still in this folder:"
  StrCpy $1 "Delete it if you don't want to keep them."
  ${If} $LANGUAGE = ${LANG_SPANISH}
    StrCpy $0 "Tus preferencias y plantillas siguen en esta carpeta:"
    StrCpy $1 "Bórrala si no quieres conservarlas."
  ${EndIf}
  ${If} $LANGUAGE = ${LANG_PORTUGUESEBR}
    StrCpy $0 "Suas preferências e seus modelos continuam nesta pasta:"
    StrCpy $1 "Exclua-a se não quiser mantê-los."
  ${EndIf}
  ${If} $LANGUAGE = ${LANG_FRENCH}
    StrCpy $0 "Vos préférences et vos modèles sont toujours dans ce dossier :"
    StrCpy $1 "Supprimez-le si vous ne voulez pas les garder."
  ${EndIf}
  ${If} $LANGUAGE = ${LANG_GERMAN}
    StrCpy $0 "Deine Einstellungen und Vorlagen sind noch in diesem Ordner:"
    StrCpy $1 "Lösche ihn, wenn du sie nicht behalten willst."
  ${EndIf}
  ${If} $LANGUAGE = ${LANG_POLISH}
    StrCpy $0 "Twoje ustawienia i szablony są nadal w tym folderze:"
    StrCpy $1 "Usuń go, jeśli nie chcesz ich zachować."
  ${EndIf}
  ${If} $LANGUAGE = ${LANG_RUSSIAN}
    StrCpy $0 "Твои настройки и шаблоны остались в этой папке:"
    StrCpy $1 "Удали её, если они тебе не нужны."
  ${EndIf}
  ${If} $LANGUAGE = ${LANG_SIMPCHINESE}
    StrCpy $0 "你的偏好设置和模板仍在此文件夹中："
    StrCpy $1 "如果不想保留，请删除该文件夹。"
  ${EndIf}
  ${If} $LANGUAGE = ${LANG_JAPANESE}
    StrCpy $0 "設定とテンプレートはまだこのフォルダーにあります："
    StrCpy $1 "残す必要がなければ、フォルダーを削除してください。"
  ${EndIf}
  ${If} $LANGUAGE = ${LANG_KOREAN}
    StrCpy $0 "설정과 템플릿이 아직 이 폴더에 있어요:"
    StrCpy $1 "남겨 두지 않으려면 폴더를 삭제하세요."
  ${EndIf}
  MessageBox MB_OK|MB_ICONINFORMATION "$0$\r$\n${folder}$\r$\n$\r$\n$1"
  Pop $1
  Pop $0
!macroend

; Deletes the file or the folder on the stack, with all it has. `RMDir /r` would go into a link to
; a folder and delete what is there: of a link, this deletes only the link.
Function un.DeleteTree
  Exch $R0 ; the path
  Push $R1 ; whether it is a folder, and then the search in it
  Push $R2 ; whether it is a link, and then each name found
  Push $R3 ; its attributes
  System::Call 'kernel32::GetFileAttributesW(w R0) i .R3'
  ${If} $R3 <> -1
    IntOp $R1 $R3 & 0x10  ; FILE_ATTRIBUTE_DIRECTORY
    IntOp $R2 $R3 & 0x400 ; FILE_ATTRIBUTE_REPARSE_POINT
    ${If} $R1 = 0
      Delete "$R0"
    ${ElseIf} $R2 <> 0
      System::Call 'kernel32::RemoveDirectoryW(w R0)'
    ${Else}
      FindFirst $R1 $R2 "$R0\*"
      ${DoWhile} $R2 != ""
        ${If} $R2 != "."
        ${AndIf} $R2 != ".."
          Push "$R0\$R2"
          Call un.DeleteTree
        ${EndIf}
        FindNext $R1 $R2
      ${Loop}
      FindClose $R1
      RMDir "$R0"
    ${EndIf}
  ${EndIf}
  Pop $R3
  Pop $R2
  Pop $R1
  Pop $R0
FunctionEnd
