; Instalador do Kalkan-RS para Windows, só para o usuário atual (sem administrador).
; É o motor: `pacote.ps1` o coloca dentro da janela (`setup/`), que o roda sem interface. As páginas daqui
; só aparecem se o PC não conseguir desenhar a janela.
;   makensis -DVERSION=0.9.0 -DSRC=C:\...\dist -DOUT=C:\...\setup.exe kalkan-rs.nsi
; SRC é a pasta com os executáveis (e o remover.exe), os assets e os documentos.
; Silencioso: /S  (opções: /AUTOSTART ou /NOAUTOSTART, /DESKTOP ou /NODESKTOP, /D=pasta)
; Remover: uninstall.exe /S  (guarda temas e ajustes; /APAGARDADOS apaga)
Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma
!include MUI2.nsh
!include FileFunc.nsh
!include LogicLib.nsh

!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Kalkan-RS"
!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"

Name "Kalkan-RS"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Kalkan-RS"
InstallDirRegKey HKCU "${UNKEY}" "InstallLocation"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Kalkan-RS"
VIAddVersionKey "FileDescription" "Instalador do Kalkan-RS"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT"

Var Autostart
Var AtalhoDesk
Var Upgrade
Var ChkAuto
Var ChkDesk

!define MUI_ICON "..\..\studio\icons\icon.ico"
!define MUI_UNICON "..\..\studio\icons\icon.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "side.bmp"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION Abrir
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
Page custom OpcoesMostrar OpcoesLer
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"
!insertmacro MUI_LANGUAGE "English"

LangString TOpt ${LANG_PORTUGUESEBR} "Opções"
LangString TOpt ${LANG_ENGLISH} "Options"
LangString TOptSub ${LANG_PORTUGUESEBR} "Você pode mudar isso depois, no menu da bandeja ou em Ajustes."
LangString TOptSub ${LANG_ENGLISH} "You can change this later in the tray menu or in Ajustes (settings)."
LangString TAuto ${LANG_PORTUGUESEBR} "Iniciar com o Windows (recomendado)"
LangString TAuto ${LANG_ENGLISH} "Start with Windows (recommended)"
LangString TAutoSub ${LANG_PORTUGUESEBR} "O display do water cooler só mostra os seus temas com o programa aberto."
LangString TAutoSub ${LANG_ENGLISH} "The cooler display only shows your themes while the program is running."
LangString TDesk ${LANG_PORTUGUESEBR} "Criar atalho na área de trabalho"
LangString TDesk ${LANG_ENGLISH} "Create a desktop shortcut"
LangString TStudio ${LANG_PORTUGUESEBR} "O Kalkan Studio está aberto. Salve o seu tema, feche o Studio e tente de novo."
LangString TStudio ${LANG_ENGLISH} "Kalkan Studio is open. Save your theme, close Studio and try again."
LangString TOutro ${LANG_PORTUGUESEBR} "O Kalkan-RS já está aberto a partir de outra pasta. Só uma cópia pode usar o display. Fechar a outra agora?"
LangString TOutro ${LANG_ENGLISH} "Kalkan-RS is already running from another folder. Only one copy can use the display. Close the other one now?"
LangString TPreso ${LANG_PORTUGUESEBR} "Não foi possível fechar o Kalkan-RS. Feche pelo menu da bandeja e tente de novo."
LangString TPreso ${LANG_ENGLISH} "Kalkan-RS could not be closed. Quit it from the tray menu and try again."
LangString TDados ${LANG_PORTUGUESEBR} "Apagar também os seus temas e ajustes? Isso não pode ser desfeito."
LangString TDados ${LANG_ENGLISH} "Also delete your themes and settings? This cannot be undone."

; Executável em uso não abre para escrita. Só existe uma instância do serviço, então
; se o desta pasta está em uso, é ele que o taskkill fecha.
!macro FecharProgramas un
Function ${un}Fechar
  studio:
  ${If} ${FileExists} "$INSTDIR\kalkan-studio.exe"
    ClearErrors
    FileOpen $0 "$INSTDIR\kalkan-studio.exe" a
    ${If} ${Errors}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(TStudio)" /SD IDCANCEL IDRETRY studio
      SetErrorLevel 2
      Quit
    ${EndIf}
    FileClose $0
  ${EndIf}
  ${If} ${FileExists} "$INSTDIR\kalkan-rs.exe"
    StrCpy $1 0
    servico:
    ClearErrors
    FileOpen $0 "$INSTDIR\kalkan-rs.exe" a
    ${If} ${Errors}
      ${If} $1 > 20
        MessageBox MB_OK|MB_ICONSTOP "$(TPreso)" /SD IDOK
        SetErrorLevel 2
        Quit
      ${EndIf}
      nsExec::Exec 'taskkill /F /IM kalkan-rs.exe'
      Pop $0
      Sleep 250
      IntOp $1 $1 + 1
      Goto servico
    ${EndIf}
    FileClose $0
  ${EndIf}
FunctionEnd
!macroend
!insertmacro FecharProgramas ""
!insertmacro FecharProgramas "un."

Function .onInit
  StrCpy $Autostart 1
  StrCpy $AtalhoDesk 1
  StrCpy $Upgrade 0
  ReadRegStr $0 HKCU "${UNKEY}" "InstallLocation"
  ${If} $0 != ""
    ; Atualização: respeita o que a pessoa já tinha escolhido.
    StrCpy $Upgrade 1
    ReadRegStr $0 HKCU "${RUNKEY}" "Kalkan-RS"
    ${If} $0 == ""
      StrCpy $Autostart 0
    ${EndIf}
    ${IfNot} ${FileExists} "$DESKTOP\Kalkan Studio.lnk"
      StrCpy $AtalhoDesk 0
    ${EndIf}
  ${EndIf}
  ${GetParameters} $1
  ClearErrors
  ${GetOptions} $1 "/AUTOSTART" $0
  ${IfNot} ${Errors}
    StrCpy $Autostart 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $1 "/DESKTOP" $0
  ${IfNot} ${Errors}
    StrCpy $AtalhoDesk 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $1 "/NOAUTOSTART" $0
  ${IfNot} ${Errors}
    StrCpy $Autostart 0
  ${EndIf}
  ClearErrors
  ${GetOptions} $1 "/NODESKTOP" $0
  ${IfNot} ${Errors}
    StrCpy $AtalhoDesk 0
  ${EndIf}
FunctionEnd

Function OpcoesMostrar
  !insertmacro MUI_HEADER_TEXT "$(TOpt)" "$(TOptSub)"
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateCheckbox} 0 8u 100% 12u "$(TAuto)"
  Pop $ChkAuto
  ${NSD_CreateLabel} 12u 21u 280u 18u "$(TAutoSub)"
  Pop $0
  ${NSD_CreateCheckbox} 0 48u 100% 12u "$(TDesk)"
  Pop $ChkDesk
  ${NSD_SetState} $ChkAuto $Autostart
  ${NSD_SetState} $ChkDesk $AtalhoDesk
  nsDialogs::Show
FunctionEnd

Function OpcoesLer
  ${NSD_GetState} $ChkAuto $Autostart
  ${NSD_GetState} $ChkDesk $AtalhoDesk
FunctionEnd

Section
  Call Fechar
  SetOutPath "$INSTDIR"
  SetOverwrite on
  File "${SRC}\kalkan-rs.exe"
  File "${SRC}\kalkan-studio.exe"
  File "${SRC}\remover.exe"
  File "${SRC}\README.md"
  File "${SRC}\README.pt-BR.md"
  File "${SRC}\LICENSE"
  File "${SRC}\CHANGELOG.md"
  File "${SRC}\config.example.toml"
  ; Temas que a pessoa já tem (e pode ter editado) não são substituídos.
  SetOverwrite off
  File /r "${SRC}\assets"
  SetOverwrite on

  CreateDirectory "$SMPROGRAMS\Kalkan-RS"
  CreateShortcut "$SMPROGRAMS\Kalkan-RS\Kalkan-RS.lnk" "$INSTDIR\kalkan-rs.exe"
  CreateShortcut "$SMPROGRAMS\Kalkan-RS\Kalkan Studio.lnk" "$INSTDIR\kalkan-studio.exe"
  ${If} $AtalhoDesk = 1
    CreateShortcut "$DESKTOP\Kalkan Studio.lnk" "$INSTDIR\kalkan-studio.exe"
  ${Else}
    Delete "$DESKTOP\Kalkan Studio.lnk"
  ${EndIf}

  ; O próprio programa grava a escolha no config.toml e na inicialização do Windows.
  ${If} $Autostart = 1
    nsExec::Exec '"$INSTDIR\kalkan-rs.exe" --autostart on'
  ${Else}
    nsExec::Exec '"$INSTDIR\kalkan-rs.exe" --autostart off'
  ${EndIf}
  Pop $0

  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "Kalkan-RS"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNKEY}" "Publisher" "Dark Hub"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\kalkan-rs.exe"
  WriteRegStr HKCU "${UNKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNKEY}" "URLInfoAbout" "https://github.com/Pokeralho/kalkan-rs"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\remover.exe"'
  WriteRegStr HKCU "${UNKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNKEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNKEY}" "EstimatedSize" "$0"
SectionEnd

Function Abrir
  ; Outra cópia aberta (a do zip, por exemplo) segura o display.
  System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "Global\KalkanRS-SingleInstance") p .r0'
  ${If} $0 P<> 0
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_YESNO|MB_ICONQUESTION "$(TOutro)" /SD IDNO IDYES fechar
    Return
    fechar:
    nsExec::Exec 'taskkill /F /IM kalkan-rs.exe'
    Pop $0
    Sleep 800
  ${EndIf}
  SetOutPath "$INSTDIR"
  Exec '"$INSTDIR\kalkan-rs.exe"'
  ${If} $Upgrade = 0
    Exec '"$INSTDIR\kalkan-studio.exe"'
  ${EndIf}
FunctionEnd

Section Uninstall
  Call un.Fechar
  ; Só tira da inicialização se a entrada for desta instalação.
  ReadRegStr $0 HKCU "${RUNKEY}" "Kalkan-RS"
  ${If} $0 == '"$INSTDIR\kalkan-rs.exe"'
    DeleteRegValue HKCU "${RUNKEY}" "Kalkan-RS"
  ${EndIf}
  Delete "$DESKTOP\Kalkan Studio.lnk"
  Delete "$SMPROGRAMS\Kalkan-RS\Kalkan-RS.lnk"
  Delete "$SMPROGRAMS\Kalkan-RS\Kalkan Studio.lnk"
  RMDir "$SMPROGRAMS\Kalkan-RS"
  Delete "$INSTDIR\kalkan-rs.exe"
  Delete "$INSTDIR\kalkan-studio.exe"
  Delete "$INSTDIR\remover.exe"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\README.pt-BR.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\CHANGELOG.md"
  Delete "$INSTDIR\config.example.toml"
  Delete "$INSTDIR\kalkan-rs.log"
  Delete "$INSTDIR\status.json"
  Delete "$INSTDIR\uninstall.exe"
  ${GetParameters} $1
  ClearErrors
  ${GetOptions} $1 "/APAGARDADOS" $0
  IfErrors 0 apagar
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "$(TDados)" /SD IDNO IDNO manter
  apagar:
  RMDir /r "$INSTDIR\assets"
  Delete "$INSTDIR\config.toml"
  manter:
  ; Sem /r: a pasta só sai se estiver vazia.
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNKEY}"
SectionEnd
