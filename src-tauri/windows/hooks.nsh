; Questkeep registers itself for questkeep:// links in HKCU at every start (src/protocol.rs);
; the uninstaller removes that key again.
;
; The command line (qk) is installed as $INSTDIR\bin\qk.exe by release builds
; (tauri.cli-windows.conf.json). Only that folder goes on the user's PATH, so questkeep.exe and
; uninstall.exe don't become commands. The PATH value is read unexpanded and written back as
; REG_EXPAND_SZ, so entries like %USERPROFILE%\bin stay as they are. Setting and clearing a
; dummy variable through .NET broadcasts the change; new terminals see it.
;
; The install folder reaches PowerShell through the QK_INSTDIR environment variable, never
; spliced into the command (a folder name with a quote would end the string), and a failure is
; reported in the install log and, unless the install is silent, in a message (review finding L28).

!define QK_PATH_PS `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command`
!define QK_PATH_READ `$$ErrorActionPreference = 'Stop'; $$k = 'HKCU:\Environment'; $$d = Join-Path $$env:QK_INSTDIR 'bin'; $$p = (Get-Item $$k).GetValue('Path', '', 'DoNotExpandEnvironmentNames')`
!define QK_PATH_NOTIFY `[Environment]::SetEnvironmentVariable('QuestkeepPathChanged', '1', 'User'); [Environment]::SetEnvironmentVariable('QuestkeepPathChanged', $$null, 'User')`

; Runs a PATH command with QK_INSTDIR set and reports a non-zero exit code.
!macro QK_PATH_RUN COMMAND WHAT
  Push $0
  System::Call 'Kernel32::SetEnvironmentVariable(t "QK_INSTDIR", t "$INSTDIR")'
  nsExec::Exec `${QK_PATH_PS} "${COMMAND}"`
  Pop $0
  System::Call 'Kernel32::SetEnvironmentVariable(t "QK_INSTDIR", p 0)'
  StrCmp $0 "0" +4
    DetailPrint "Could not ${WHAT} the user's PATH (exit code $0)."
    IfSilent +2
      MessageBox MB_OK|MB_ICONEXCLAMATION "Questkeep could not ${WHAT} your PATH, so the qk command may not work in new terminals. You can add $INSTDIR\bin to PATH yourself."
  Pop $0
!macroend

!macro NSIS_HOOK_POSTINSTALL
  IfFileExists "$INSTDIR\bin\qk.exe" 0 qk_path_done
    !insertmacro QK_PATH_RUN `${QK_PATH_READ}; $$parts = @($$p -split ';' | Where-Object { $$_ }); if ($$parts -notcontains $$d) { Set-ItemProperty $$k -Name Path -Value ((@($$parts) + $$d) -join ';') -Type ExpandString; ${QK_PATH_NOTIFY} }` "add the qk folder to"
  qk_path_done:
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegKey HKCU "Software\Classes\questkeep"
  !insertmacro QK_PATH_RUN `${QK_PATH_READ}; $$parts = @($$p -split ';' | Where-Object { $$_ }); if ($$parts -contains $$d) { Set-ItemProperty $$k -Name Path -Value ((@($$parts | Where-Object { $$_ -ne $$d })) -join ';') -Type ExpandString; ${QK_PATH_NOTIFY} }` "remove the qk folder from"
!macroend
