; NSIS installer hooks:
; 1. Option A modular install page (NOJ Web Test / NOJ API Test -> modules.json)
; 2. Register $INSTDIR in per-user PATH so bundled noj-cli.exe is immediately
;    available in PowerShell, CMD, and Git Bash after install, and remove it on
;    uninstall. Uses .NET [Environment] via PowerShell to avoid NSIS's 1024-char
;    string limit and automatically broadcast WM_SETTINGCHANGE.

!include "nsDialogs.nsh"

Var NojModulesDialog
Var NojModulesLabel
Var NojWebCheckbox
Var NojApiCheckbox
Var NojModuleWeb
Var NojModuleApi
Var NojModulesLoaded

; Stack: [needle, haystack] -> top of stack is "1" if found, else "0".
Function NojStrContains
  Exch $R1 ; needle
  Exch
  Exch $R0 ; haystack
  Push $R2
  Push $R3
  Push $R4
  Push $R5

  StrLen $R2 $R1
  StrLen $R3 $R0
  StrCpy $R4 0

  noj_str_loop:
    IntOp $R5 $R4 + $R2
    IntCmp $R5 $R3 0 0 noj_str_not_found
    StrCpy $R5 $R0 $R2 $R4
    StrCmp $R5 $R1 noj_str_found
    IntOp $R4 $R4 + 1
    Goto noj_str_loop

  noj_str_found:
    StrCpy $R0 "1"
    Goto noj_str_done

  noj_str_not_found:
    StrCpy $R0 "0"

  noj_str_done:
    Pop $R5
    Pop $R4
    Pop $R3
    Pop $R2
    Pop $R1
    Exch $R0
FunctionEnd

; Pre-populate $NojModuleWeb and $NojModuleApi from existing $INSTDIR\modules.json
; if present; otherwise default both to 1.
Function NojLoadExistingModules
  Push $R0
  Push $R1
  Push $R2

  StrCpy $NojModuleWeb "1"
  StrCpy $NojModuleApi "1"

  IfFileExists "$INSTDIR\modules.json" 0 noj_load_done
    ClearErrors
    FileOpen $R0 "$INSTDIR\modules.json" r
    ${IfNot} ${Errors}
      StrCpy $R1 ""
      noj_read_loop:
        FileRead $R0 $R2
        IfErrors noj_read_done
        StrCpy $R1 "$R1$R2"
        Goto noj_read_loop
      noj_read_done:
      FileClose $R0

      Push $R1
      Push '"web":false'
      Call NojStrContains
      Pop $R2
      ${If} $R2 == "1"
        StrCpy $NojModuleWeb "0"
      ${Else}
        Push $R1
        Push '"web": false'
        Call NojStrContains
        Pop $R2
        ${If} $R2 == "1"
          StrCpy $NojModuleWeb "0"
        ${EndIf}
      ${EndIf}

      Push $R1
      Push '"api":false'
      Call NojStrContains
      Pop $R2
      ${If} $R2 == "1"
        StrCpy $NojModuleApi "0"
      ${Else}
        Push $R1
        Push '"api": false'
        Call NojStrContains
        Pop $R2
        ${If} $R2 == "1"
          StrCpy $NojModuleApi "0"
        ${EndIf}
      ${EndIf}

      ; Never carry forward an invalid all-disabled manifest.
      ${If} $NojModuleWeb == "0"
      ${AndIf} $NojModuleApi == "0"
        StrCpy $NojModuleWeb "1"
        StrCpy $NojModuleApi "1"
      ${EndIf}
    ${EndIf}

  noj_load_done:
  StrCpy $NojModulesLoaded "1"
  Pop $R2
  Pop $R1
  Pop $R0
FunctionEnd

Function NojModulesPageCreate
  ${If} $NojModulesLoaded != "1"
    Call NojLoadExistingModules
  ${EndIf}

  ; Silent, passive (/P), and auto-update (/UPDATE) runs skip the custom page
  ; and preserve existing modules.json (or default {web:true, api:true}).
  ${If} ${Silent}
  ${OrIf} $PassiveMode == 1
  ${OrIf} $UpdateMode == 1
    Abort
  ${EndIf}

  !insertmacro MUI_HEADER_TEXT "Choose Nodra - NOJ Test Modules" "Select which modules to enable for this installation."
  nsDialogs::Create 1018
  Pop $NojModulesDialog
  ${If} $NojModulesDialog == error
    Abort
  ${EndIf}

  ${NSD_CreateLabel} 0 0 100% 24u "Choose Nodra - NOJ Test Modules. You can change enabled modules later in Settings."
  Pop $NojModulesLabel

  ${NSD_CreateCheckbox} 8u 32u 100% 12u "NOJ Web Test"
  Pop $NojWebCheckbox
  ${If} $NojModuleWeb == 1
    ${NSD_Check} $NojWebCheckbox
  ${EndIf}

  ${NSD_CreateCheckbox} 8u 50u 100% 12u "NOJ API Test"
  Pop $NojApiCheckbox
  ${If} $NojModuleApi == 1
    ${NSD_Check} $NojApiCheckbox
  ${EndIf}

  nsDialogs::Show
FunctionEnd

Function NojModulesPageLeave
  ${NSD_GetState} $NojWebCheckbox $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $NojModuleWeb "1"
  ${Else}
    StrCpy $NojModuleWeb "0"
  ${EndIf}

  ${NSD_GetState} $NojApiCheckbox $1
  ${If} $1 == ${BST_CHECKED}
    StrCpy $NojModuleApi "1"
  ${Else}
    StrCpy $NojModuleApi "0"
  ${EndIf}

  ${If} $NojModuleWeb == 0
  ${AndIf} $NojModuleApi == 0
    MessageBox MB_OK|MB_ICONEXCLAMATION "Select at least one module to install."
    Abort
  ${EndIf}
FunctionEnd

Page custom NojModulesPageCreate NojModulesPageLeave

!macro NSIS_HOOK_POSTINSTALL
  ${If} $NojModulesLoaded != "1"
    Call NojLoadExistingModules
  ${EndIf}

  ${If} $NojModuleWeb == 1
    StrCpy $R1 "true"
  ${Else}
    StrCpy $R1 "false"
  ${EndIf}
  ${If} $NojModuleApi == 1
    StrCpy $R2 "true"
  ${Else}
    StrCpy $R2 "false"
  ${EndIf}

  ClearErrors
  FileOpen $R0 "$INSTDIR\modules.json" w
  ${IfNot} ${Errors}
    FileWrite $R0 '{"web":$R1,"api":$R2}$\n'
    FileClose $R0
  ${EndIf}

  System::Call 'Kernel32::SetEnvironmentVariable(t "NOJ_INSTDIR", t "$INSTDIR")'
  nsExec::ExecToLog `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -Command "$$d=$$env:NOJ_INSTDIR.TrimEnd('\');$$p=[Environment]::GetEnvironmentVariable('Path','User');$$a=@();if($$p){$$a=$$p.Split(';',[StringSplitOptions]::RemoveEmptyEntries)};if(-not($$a|Where-Object{$$_.TrimEnd('\') -ieq $$d})){$$a+=$$d;[Environment]::SetEnvironmentVariable('Path',($$a -join ';'),'User')}"`
  ; Video recording needs ffmpeg on PATH. Ask only when NOJ Web Test is enabled
  ; on an interactive first-hand install: never during silent, passive (/P) or
  ; auto-update (/UPDATE) runs.
  ${If} $NojModuleWeb == 1
  ${AndIfNot} ${Silent}
  ${AndIf} $PassiveMode <> 1
  ${AndIf} $UpdateMode <> 1
    nsExec::Exec 'cmd.exe /c where ffmpeg'
    Pop $0
    ${If} $0 != 0
      MessageBox MB_YESNO|MB_ICONQUESTION "FFmpeg was not found. It is required to record test videos.$\n$\nInstall FFmpeg now with winget (downloads from the internet)?" IDNO noj_ffmpeg_done
      ClearErrors
      ExecWait 'winget install --id Gyan.FFmpeg -e' $0
      ${If} ${Errors}
      ${OrIf} $0 != 0
        MessageBox MB_OK|MB_ICONEXCLAMATION "FFmpeg was not installed. Get it from https://ffmpeg.org/download.html and add its bin folder to PATH."
      ${EndIf}
      noj_ffmpeg_done:
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$INSTDIR\modules.json"
  System::Call 'Kernel32::SetEnvironmentVariable(t "NOJ_INSTDIR", t "$INSTDIR")'
  nsExec::ExecToLog `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -Command "$$d=$$env:NOJ_INSTDIR.TrimEnd('\');$$p=[Environment]::GetEnvironmentVariable('Path','User');if($$p){$$a=$$p.Split(';',[StringSplitOptions]::RemoveEmptyEntries)|Where-Object{$$_.TrimEnd('\') -ine $$d};[Environment]::SetEnvironmentVariable('Path',($$a -join ';'),'User')}"`
!macroend
