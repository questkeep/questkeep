; Questkeep registers itself for questkeep:// links in HKCU at every start (src/protocol.rs);
; the uninstaller removes that key again.
;
; The command line (qk) is installed as $INSTDIR\bin\qk.exe by release builds
; (tauri.cli-windows.conf.json). Only that folder goes on the user's PATH, so questkeep.exe and
; uninstall.exe don't become commands. The PATH value is read unexpanded and written back as
; REG_EXPAND_SZ, so entries like %USERPROFILE%\bin stay as they are. Setting and clearing a
; dummy variable through .NET broadcasts the change; new terminals see it.

!define QK_PATH_PS `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command`
!define QK_PATH_READ `$$k = 'HKCU:\Environment'; $$d = '$INSTDIR\bin'; $$p = (Get-Item $$k).GetValue('Path', '', 'DoNotExpandEnvironmentNames')`
!define QK_PATH_NOTIFY `[Environment]::SetEnvironmentVariable('QuestkeepPathChanged', '1', 'User'); [Environment]::SetEnvironmentVariable('QuestkeepPathChanged', $$null, 'User')`

!macro NSIS_HOOK_POSTINSTALL
  IfFileExists "$INSTDIR\bin\qk.exe" 0 +2
    nsExec::Exec `${QK_PATH_PS} "${QK_PATH_READ}; $$parts = @($$p -split ';' | Where-Object { $$_ }); if ($$parts -notcontains $$d) { Set-ItemProperty $$k -Name Path -Value ((@($$parts) + $$d) -join ';') -Type ExpandString; ${QK_PATH_NOTIFY} }"`
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegKey HKCU "Software\Classes\questkeep"
  nsExec::Exec `${QK_PATH_PS} "${QK_PATH_READ}; $$parts = @($$p -split ';' | Where-Object { $$_ }); if ($$parts -contains $$d) { Set-ItemProperty $$k -Name Path -Value ((@($$parts | Where-Object { $$_ -ne $$d })) -join ';') -Type ExpandString; ${QK_PATH_NOTIFY} }"`
!macroend
