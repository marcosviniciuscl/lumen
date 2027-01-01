; O launcher vigia o Lumen e o reabre se ele fechar: sai antes, senão o instalador fecharia o Lumen
; e ele voltaria no meio da troca (com o arquivo do launcher preso).
!macro LUMEN_CLOSE_LAUNCHER
  nsis_tauri_utils::KillProcessCurrentUser "lumen-launcher.exe"
  Pop $R0
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro LUMEN_CLOSE_LAUNCHER
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro LUMEN_CLOSE_LAUNCHER
!macroend

; A versão de antes e o que a atualização baixou (bin/lumen-launcher/update.rs).
!macro NSIS_HOOK_POSTUNINSTALL
  RMDir /r "$INSTDIR.anterior"
  RMDir /r "$INSTDIR.falhou"
  RMDir /r "$LOCALAPPDATA\app.lumen.desktop\atualizacao"
!macroend
