; Smart Explorer — per-user NSIS installer. The optional Dokany driver section
; requests UAC separately; installing/updating the app itself remains per-user.
;
; Build (Linux/WSL/macOS cross or Windows):
;   Use native/publish-release-local.ps1; it supplies all embedded SHA-256 values.
; The wrapper supplies the app, updater, CLI and launcher source paths together
; with their exact hashes; independent unverified makensis invocations are invalid.
; Silent install:  "Smart Explorer Setup x.y.z.exe" /S
; Silent install with Dokany: ... /S /INSTALLDOKANY=1
; Silent install with se Desktop: ... /S /DESKTOP=1
;
; What it sets up so the app "just works":
;   * installs Smart Explorer.exe (per-user, %LOCALAPPDATA%\Programs)
;   * makes the bundled se.exe available from new terminals via the user PATH
;   * points auto-update at the GitHub release feed (update_source.txt) on first install
;   * registers the "In Smart Explorer öffnen" right-click verb (HKCU, reversible)
;   * firewall rules for se.exe and Smart Explorer.exe (TCP and UDP, every network
;     profile) through the verified helper, with the UAC confirmation
;   * Start-menu + desktop shortcuts, Add/Remove Programs entry

!ifndef VERSION
  !define VERSION "0.5.3"
!endif
!ifndef EXE_SRC
  ; Default = the gnu cross-compile output (what CI / publish-feed.sh produce).
  !define EXE_SRC "target/x86_64-pc-windows-gnu/release/smart_explorer.exe"
!endif
!ifndef UPDATER_SRC
  ; Default = the gnu cross-compile output (what CI / publish-feed.sh produce).
  !define UPDATER_SRC "target/x86_64-pc-windows-gnu/release/smart_explorer_updater.exe"
!endif
!ifndef CLI_SRC
  ; Default = the gnu cross-compile output (what CI / publish-feed.sh produce).
  !define CLI_SRC "target/x86_64-pc-windows-gnu/release/se.exe"
!endif
!ifndef LAUNCHER_SRC
  !define LAUNCHER_SRC "target/x86_64-pc-windows-gnu/release/se-mcp-launcher.exe"
!endif
; The stable release wrapper supplies the hashes of the exact embedded bytes.
!ifndef EXE_SHA256
  !error "EXE_SHA256 required; use publish-release-local.ps1"
!endif
!ifndef UPDATER_SHA256
  !error "UPDATER_SHA256 required; use publish-release-local.ps1"
!endif
!ifndef CLI_SHA256
  !error "CLI_SHA256 required; use publish-release-local.ps1"
!endif
!ifndef LAUNCHER_SHA256
  !error "LAUNCHER_SHA256 required; use publish-release-local.ps1"
!endif
!ifndef INSTALLER_OUT
  !define INSTALLER_OUT "../release-native/Smart Explorer Setup ${VERSION}.exe"
!endif
!include "${__FILEDIR__}\dokany-runtime.nsh"
!ifndef DOKANY_MSI_SRC
  !define DOKANY_MSI_SRC "${__FILEDIR__}\target\installer-dependencies\${DOKANY_VERSION}\${DOKANY_MSI_FILENAME}"
!endif
; Plan 2026-11-17 P8: the pinned FFmpeg runtime of the screen viewer
; (fetch-ffmpeg-runtime.ps1 checks every file against ffmpeg-runtime.nsh).
!include "${__FILEDIR__}\ffmpeg-runtime.nsh"
!ifndef FFMPEG_DIR
  !define FFMPEG_DIR "${__FILEDIR__}\target\installer-dependencies\ffmpeg-${FFMPEG_RELEASE}\files"
!endif
; Plan 2026-11-17 P5: the pinned virtual display driver; the elevated step of
; the updater program downloads, checks, signs and installs it (never embedded).
!include "${__FILEDIR__}\vdd-driver.nsh"

!include "FileFunc.nsh"
!include "Sections.nsh"

!define APP_NAME "Smart Explorer"
!define EXE_NAME "Smart Explorer.exe"
!define UPDATER_EXE_NAME "Smart Explorer Updater.exe"
!define CLI_EXE_NAME "se.exe"
!define LAUNCHER_EXE_NAME "se-mcp-launcher.exe"
!define VERB "OpenInSmartExplorer"
!define VERB_LABEL "In Smart Explorer öffnen"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\SmartExplorer"

Unicode true
Name "${APP_NAME} ${VERSION}"
OutFile "${INSTALLER_OUT}"
Icon "${__FILEDIR__}\assets\smart-explorer-icon.ico"
UninstallIcon "${__FILEDIR__}\assets\smart-explorer-icon.ico"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Smart Explorer"
SetCompressor /SOLID lzma
ShowInstDetails nevershow
ShowUninstDetails nevershow

Var DokanyRuntimeReady
Var DokanyNeedsReboot

; Liability notice the user must accept before installing.
LicenseText "Bitte lesen und akzeptieren Sie die folgenden Hinweise."
LicenseData "${__FILEDIR__}\..\DISCLAIMER.txt"
LicenseForceSelection checkbox "Ich habe die Hinweise gelesen und akzeptiere sie"

Page license
Page components
Page directory
Page instfiles

Section "Smart Explorer (erforderlich)" SEC_MAIN
  SectionIn RO
  SetOutPath "$INSTDIR"

  ; Extract immutable candidate bytes outside the installation. The verified
  ; helper owns the existing update transaction, admission/drain, rollback and
  ; MCP generation switch. Compatible running MCP generations keep their image.
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "/oname=${EXE_NAME}" "${EXE_SRC}"
  File "/oname=${UPDATER_EXE_NAME}" "${UPDATER_SRC}"
  File "/oname=${CLI_EXE_NAME}" "${CLI_SRC}"
  File "/oname=${LAUNCHER_EXE_NAME}" "${LAUNCHER_SRC}"
  ; Firewall (user orders 2026-11-25): the helper sets up the program-bound
  ; inbound TCP and UDP rules of se.exe and Smart Explorer.exe in every network
  ; profile, Public included, and replaces the rule of versions up to 0.5.204.
  ; An interactive setup asks for the UAC confirmation now; a silent one never
  ; waits on a prompt, there the first start of se asks.
  StrCpy $2 ""
  IfSilent +2
    StrCpy $2 " --setup-firewall"
  ClearErrors
  ExecWait '"$PLUGINSDIR\${UPDATER_EXE_NAME}" --install-bundle --root "$INSTDIR" --app-staged "${EXE_NAME}" --app-sha256 "${EXE_SHA256}" --cli-staged "${CLI_EXE_NAME}" --cli-sha256 "${CLI_SHA256}" --launcher-staged "${LAUNCHER_EXE_NAME}" --launcher-sha256 "${LAUNCHER_SHA256}" --helper-sha256 "${UPDATER_SHA256}" --version "${VERSION}" --no-gui-start$2' $1
  IfErrors bundle_failed
  IntCmp $1 0 bundle_installed
  bundle_failed:
    MessageBox MB_OK|MB_ICONSTOP "Smart Explorer wurde nicht installiert (Exitcode $1).$\r$\nDer genaue Grund steht im Update-Protokoll:$\r$\n$APPDATA\smart_explorer\updater.log" /SD IDOK
    ; A silent setup ends with the code instead of waiting on a dialog.
    SetErrorLevel 2
    Abort
  bundle_installed:
  SetOutPath "$INSTDIR"

  ; Use the Rust helper instead of NSIS string operations: normal NSIS builds
  ; can truncate a long PATH. The helper preserves the raw registry value type,
  ; adds exactly one component, records ownership, and broadcasts the change.
  nsExec::ExecToStack '"$INSTDIR\${CLI_EXE_NAME}" --install-cli-path'
  Pop $1
  Pop $2
  StrCmp $1 "0" cli_path_done
  cli_path_failed:
    MessageBox MB_OK|MB_ICONEXCLAMATION "se.exe wurde installiert, aber der Benutzer-PATH konnte nicht aktualisiert werden.$\r$\nTerminal-Aufruf: $INSTDIR\${CLI_EXE_NAME}" /SD IDOK
  cli_path_done:

  ; Administrative opt-in only: the normal per-user setup never executes this script.
  File "${__FILEDIR__}\install-login-service.ps1"
  File "${__FILEDIR__}\..\LICENSE"
  SetOutPath "$INSTDIR\licenses\Dokany"
  File "/oname=NOTICE.txt" "${__FILEDIR__}\..\third-party\dokany\NOTICE.txt"
  File "/oname=LICENSE-GPL-3.0.txt" "${__FILEDIR__}\..\third-party\dokany\LICENSE-GPL-3.0.txt"
  File "/oname=LICENSE-LGPL-3.0.txt" "${__FILEDIR__}\..\third-party\dokany\LICENSE-LGPL-3.0.txt"
  File "/oname=LICENSE-MIT.txt" "${__FILEDIR__}\..\third-party\dokany\LICENSE-MIT.txt"
  SetOutPath "$INSTDIR\licenses\Rust-Crates"
  File "${__FILEDIR__}\..\third-party\rust-crates\THIRD-PARTY-LICENSES.txt"
  SetOutPath "$INSTDIR\licenses\OpenH264"
  File "${__FILEDIR__}\..\third-party\openh264\BINARY_LICENSE.txt"
  ; FFmpeg (LGPL v3), loaded at run time by the screen viewer from $INSTDIR\ffmpeg.
  ; Unchanged pinned DLLs are not rewritten, so a running viewer that holds
  ; them loaded does not stop an update of the same FFmpeg pin.
  SetOutPath "$INSTDIR\ffmpeg"
  SetOverwrite ifdiff
  File "${FFMPEG_DIR}\${FFMPEG_AVUTIL_DLL}"
  File "${FFMPEG_DIR}\${FFMPEG_SWRESAMPLE_DLL}"
  File "${FFMPEG_DIR}\${FFMPEG_AVCODEC_DLL}"
  SetOverwrite on
  SetOutPath "$INSTDIR\licenses\FFmpeg"
  File "/oname=NOTICE.txt" "${__FILEDIR__}\..\third-party\ffmpeg\NOTICE.txt"
  File "/oname=LICENSE-LGPL-3.0.txt" "${FFMPEG_DIR}\LICENSE.txt"
  File "/oname=LICENSE-GPL-3.0.txt" "${__FILEDIR__}\..\third-party\dokany\LICENSE-GPL-3.0.txt"
  SetOutPath "$INSTDIR\licenses\Virtual-Display-Driver"
  File "/oname=LICENSE-MIT.txt" "${__FILEDIR__}\..\third-party\virtual-display-driver\LICENSE-MIT.txt"
  SetOutPath "$INSTDIR"

  ; Default update feed (HTTPS) — keep an existing (possibly customized) one.
  ; update_source.txt ships the release feed URL (releases/latest/download), so
  ; a fresh install auto-updates from the GitHub releases with no configuration;
  ; an older raw-feed entry is read as the same release feed by the updater.
  IfFileExists "$INSTDIR\update_source.txt" +2 0
    File "${__FILEDIR__}\update_source.txt"

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; ── Right-click verb "In Smart Explorer öffnen" (per-user HKCU, reversible) ──
  ; Mirrors shell_register.rs: folders + drives use %1 (clicked item); the folder
  ; background uses %V (the open folder's own path). HKCU\Software\Classes is
  ; merged over the system classes with user priority.
  WriteRegStr HKCU "Software\Classes\Directory\shell\${VERB}" "MUIVerb" "${VERB_LABEL}"
  WriteRegStr HKCU "Software\Classes\Directory\shell\${VERB}" "Icon" '"$INSTDIR\${EXE_NAME}",0'
  WriteRegStr HKCU "Software\Classes\Directory\shell\${VERB}\command" "" '"$INSTDIR\${EXE_NAME}" "%1"'
  WriteRegStr HKCU "Software\Classes\Drive\shell\${VERB}" "MUIVerb" "${VERB_LABEL}"
  WriteRegStr HKCU "Software\Classes\Drive\shell\${VERB}" "Icon" '"$INSTDIR\${EXE_NAME}",0'
  WriteRegStr HKCU "Software\Classes\Drive\shell\${VERB}\command" "" '"$INSTDIR\${EXE_NAME}" "%1"'
  WriteRegStr HKCU "Software\Classes\Directory\Background\shell\${VERB}" "MUIVerb" "${VERB_LABEL}"
  WriteRegStr HKCU "Software\Classes\Directory\Background\shell\${VERB}" "Icon" '"$INSTDIR\${EXE_NAME}",0'
  WriteRegStr HKCU "Software\Classes\Directory\Background\shell\${VERB}\command" "" '"$INSTDIR\${EXE_NAME}" "%V"'

  ; Shortcuts
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${EXE_NAME}"
  CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${EXE_NAME}"

  ; Add/Remove Programs entry (per-user)
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "Silas"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${EXE_NAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1

  ; A running se Desktop restarts on the freshly installed programs; without
  ; an enabled se Desktop the command does nothing.
  nsExec::ExecToStack '"$INSTDIR\se.exe" desktop restart'
  Pop $1
  Pop $2
SectionEnd

; S5 C8: optional, off by default; silent installs select it with /DESKTOP=1.
Section /o "se Desktop (optional)" SEC_DESKTOP
  nsExec::ExecToStack '"$INSTDIR\se.exe" desktop enable --json'
  Pop $0
  Pop $2
  StrCmp $0 "0" desktop_enable_done
    DetailPrint "se Desktop konnte nicht eingeschaltet werden (Exitcode $0); später: se desktop enable"
    IfSilent desktop_enable_done 0
    MessageBox MB_OK|MB_ICONEXCLAMATION "se Desktop konnte nicht eingeschaltet werden (Exitcode $0).$\r$\nSmart Explorer wurde installiert; se Desktop lässt sich später mit 'se desktop enable' oder in den Einstellungen einschalten." /SD IDOK
  desktop_enable_done:
SectionEnd

Section "Dokany ${DOKANY_VERSION} / DLL-API ${DOKANY_API_VERSION} / Treiberprotokoll ${DOKANY_DRIVER_PROTOCOL_VERSION} für Remote-Laufwerke (UAC erforderlich)" SEC_DOKANY
  ; A runtime may have been installed while this installer was open. Recheck
  ; with Smart Explorer's exact library-API/driver-protocol probe before elevating.
  Call CheckDokanyRuntime
  StrCmp $DokanyRuntimeReady "1" dokany_done

  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "/oname=${DOKANY_MSI_FILENAME}" "${DOKANY_MSI_SRC}"

  ; Use the same Rust path as the GUI and portable CLI. It revalidates the
  ; pinned size/SHA-256 and Authenticode signature, keeps a no-write/no-delete
  ; handle open across elevation, and elevates only System32\msiexec.exe.
  nsExec::ExecToStack '"$INSTDIR\${CLI_EXE_NAME}" drive install-runtime --msi "$PLUGINSDIR\${DOKANY_MSI_FILENAME}"'
  Pop $0
  Pop $1
  StrCmp $0 "0" dokany_verify
  StrCmp $0 "3010" dokany_reboot
  StrCmp $0 "1641" dokany_restart_initiated
  StrCmp $0 "1223" dokany_cancelled
  StrCmp $0 "1602" dokany_cancelled

  IfSilent dokany_abort 0
  MessageBox MB_OK|MB_ICONEXCLAMATION "Dokany konnte nicht installiert werden (MSI-Exitcode $0). Smart Explorer wurde installiert, Remote-Laufwerke bleiben jedoch bis zu einer erfolgreichen Dokany-Installation deaktiviert." /SD IDOK
  Goto dokany_done

  dokany_cancelled:
    IfSilent dokany_abort 0
    MessageBox MB_OK|MB_ICONEXCLAMATION "Die Dokany-UAC-Abfrage wurde abgebrochen. Smart Explorer wurde installiert; Remote-Laufwerke benötigen weiterhin Dokany ${DOKANY_VERSION}." /SD IDOK
    Goto dokany_done

  dokany_abort:
    SetErrorLevel 1
    Abort

  dokany_reboot:
    StrCpy $DokanyNeedsReboot "1"
    SetRebootFlag true
    Call CheckDokanyRuntime
    IfSilent dokany_done 0
    StrCmp $DokanyRuntimeReady "1" 0 +3
      MessageBox MB_OK|MB_ICONINFORMATION "Dokany ${DOKANY_VERSION} wurde installiert. Windows Installer meldet, dass ein Neustart erforderlich ist." /SD IDOK
      Goto dokany_done
    MessageBox MB_OK|MB_ICONINFORMATION "Dokany ${DOKANY_VERSION} wurde installiert, ist aber erst nach einem Windows-Neustart verfügbar." /SD IDOK
    Goto dokany_done

  dokany_restart_initiated:
    StrCpy $DokanyNeedsReboot "1"
    SetRebootFlag true
    Goto dokany_done

  dokany_verify:
    Call CheckDokanyRuntime
    StrCmp $DokanyRuntimeReady "1" dokany_done
    IfSilent dokany_abort 0
    MessageBox MB_OK|MB_ICONEXCLAMATION "Dokany meldete eine erfolgreiche Installation, aber Smart Explorer konnte DLL-API ${DOKANY_API_VERSION} / Treiberprotokoll ${DOKANY_DRIVER_PROTOCOL_VERSION} anschließend nicht bestätigen. Remote-Laufwerke bleiben deaktiviert; bitte Windows neu starten oder Dokany erneut installieren." /SD IDOK

  dokany_done:
SectionEnd

; Plan 2026-11-17 P5: virtual display for remote use without a monitor. The
; updater program asks for UAC only when the pinned driver is not installed,
; its files changed or its device does not work; an unchanged driver is
; neither signed nor installed again. Silent installs select it with /INSTALLVDD=1.
Section "Virtueller Bildschirm ${VDD_RELEASE} für Fernzugriff (UAC erforderlich)" SEC_VDD
  ExecWait '"$INSTDIR\${UPDATER_EXE_NAME}" --display-driver install' $0
  StrCmp $0 "0" vdd_done
  StrCmp $0 "1223" 0 vdd_failed
    DetailPrint "Virtueller Bildschirm: UAC-Abfrage abgebrochen"
    Goto vdd_done
  vdd_failed:
    DetailPrint "Virtueller Bildschirm: Treiber nicht installiert (Exitcode $0, Grund in %ProgramData%\SmartExplorer-VirtualDisplay\last-run.txt)"
    IfSilent vdd_done 0
    MessageBox MB_OK|MB_ICONEXCLAMATION "Der virtuelle Bildschirm konnte nicht eingerichtet werden (Exitcode $0).$\r$\nSmart Explorer wurde installiert; der Grund steht in %ProgramData%\SmartExplorer-VirtualDisplay\last-run.txt." /SD IDOK
  vdd_done:
SectionEnd

Function CheckDokanyRuntime
  StrCpy $DokanyRuntimeReady "0"
  IfFileExists "$INSTDIR\${CLI_EXE_NAME}" 0 check_dokany_done
  nsExec::ExecToStack '"$INSTDIR\${CLI_EXE_NAME}" drive runtime'
  Pop $0
  Pop $1
  StrCmp $0 "0" 0 check_dokany_done
  StrCpy $DokanyRuntimeReady "1"
  check_dokany_done:
FunctionEnd

Function .onInit
  StrCpy $DokanyNeedsReboot "0"
  ; /DESKTOP=1 selects the optional se Desktop section (pattern of /INSTALLDOKANY=1).
  ${GetParameters} $0
  StrCpy $1 ""
  ${GetOptions} $0 "/DESKTOP=" $1
  StrCmp $1 "1" 0 desktop_option_done
    !insertmacro SelectSection ${SEC_DESKTOP}
  desktop_option_done:
  ; A silent install raises no UAC prompt for the display driver without /INSTALLVDD=1.
  IfSilent 0 vdd_option_done
    StrCpy $1 ""
    ${GetOptions} $0 "/INSTALLVDD=" $1
    StrCmp $1 "1" vdd_option_done
    !insertmacro UnselectSection ${SEC_VDD}
  vdd_option_done:
  Call CheckDokanyRuntime
  StrCmp $DokanyRuntimeReady "1" dokany_already_ready

  ; Component sections are selected by default for an interactive setup. A
  ; silent app install must never introduce a hidden UAC prompt unless the
  ; caller explicitly opted in with /INSTALLDOKANY=1.
  IfSilent dokany_silent dokany_init_done
  dokany_silent:
    ${GetParameters} $0
    StrCpy $1 ""
    ${GetOptions} $0 "/INSTALLDOKANY=" $1
    StrCmp $1 "1" dokany_init_done
    !insertmacro UnselectSection ${SEC_DOKANY}
    Goto dokany_init_done

  dokany_already_ready:
    !insertmacro UnselectSection ${SEC_DOKANY}
    SectionSetText ${SEC_DOKANY} "Dokany ${DOKANY_VERSION} / DLL-API ${DOKANY_API_VERSION} / Treiberprotokoll ${DOKANY_DRIVER_PROTOCOL_VERSION} (bereits passend installiert)"
  dokany_init_done:
FunctionEnd

; Launch the app after a normal (non-silent) install
Function .onInstSuccess
  StrCmp $DokanyNeedsReboot "1" launch_done
  IfSilent launch_done 0
    Exec '"$INSTDIR\${EXE_NAME}"'
  launch_done:
FunctionEnd

Section "Uninstall"
  ; Exact installation paths, actual process identities and independent runtime
  ; lifetime/operation locks protect active owners and separate installations.
  ; No profile directory or unknown user file receives recursive delete rights.
  ClearErrors
  nsExec::ExecToStack '"$INSTDIR\${CLI_EXE_NAME}" plugin retire-installation'
  Pop $1
  Pop $2
  StrCmp $1 "0" mcp_removed
  mcp_remove_failed:
    MessageBox MB_OK|MB_ICONSTOP "Die MCP-Programmbestandteile konnten nicht sicher entfernt werden (Exitcode $1).$\r$\nBitte Smart Explorer, seine Hintergrundprozesse und die MCP-Sitzungen dieser Installation regulär schließen und die Deinstallation erneut ausführen. Bei einem offenen Update zuerst dessen Wiederherstellung abschließen.$\r$\nDiagnose: $INSTDIR\${CLI_EXE_NAME} plugin retire-installation" /SD IDOK
    Abort
  mcp_removed:

  ; S5 C8: se Desktop removes its own traces (autostart, navigation pane,
  ; jump list entries) before --unregister; a failure is reported, not fatal.
  nsExec::ExecToStack '"$INSTDIR\se.exe" desktop remove'
  Pop $1
  Pop $2
  StrCmp $1 "0" desktop_removed
    DetailPrint "se desktop remove endete mit Exitcode $1; die Autostart-Werte werden unten direkt entfernt."
  desktop_removed:

  ; Undo shell integration via the app's own (reversible) restore BEFORE the
  ; exe is deleted, so folder-opening can't be left pointing at a missing file.
  nsExec::ExecToStack '"$INSTDIR\${EXE_NAME}" --unregister'
  Pop $1
  Pop $2
  Sleep 600
  ; Remove only the exact PATH component that this installer recorded as its
  ; own, leaving user-added and similarly named entries untouched.
  nsExec::ExecToStack '"$INSTDIR\${CLI_EXE_NAME}" --lan-uplink-cleanup'
  Pop $1
  Pop $2
  StrCmp $1 "0" lan_uplink_removed
  lan_uplink_remove_failed:
    MessageBox MB_OK|MB_ICONSTOP "Die Uplink-Installation konnte nicht sicher entfernt werden. Die Deinstallation wurde beendet, bevor se.exe geloescht wurde.$\r$\nBitte erneut versuchen: $INSTDIR\${CLI_EXE_NAME} --lan-uplink-cleanup" /SD IDOK
    Abort
  lan_uplink_removed:
  nsExec::ExecToStack '"$INSTDIR\${CLI_EXE_NAME}" --uninstall-cli-path'
  Pop $1
  Pop $2
  StrCmp $1 "0" cli_path_removed
  cli_path_remove_failed:
    MessageBox MB_OK|MB_ICONSTOP "Der Smart-Explorer-Eintrag konnte nicht sicher aus dem Benutzer-PATH entfernt werden. Die Deinstallation wurde beendet, bevor se.exe gelöscht wurde.$\r$\nBitte erneut versuchen oder ausführen: $INSTDIR\${CLI_EXE_NAME} --uninstall-cli-path" /SD IDOK
    Abort
  cli_path_removed:
  ; PRM-M7: remove the Windows account service and its program copy while se.exe
  ; still exists; se.exe asks for administrator rights itself (UAC, runas). Only a
  ; machine with the service is asked; a silent uninstall never raises a hidden
  ; UAC prompt and only names the command.
  nsExec::ExecToStack 'sc.exe query SmartExplorerExecAccounts'
  Pop $0
  Pop $2
  StrCmp $0 "0" 0 exec_accounts_done
  IfSilent exec_accounts_silent 0
  StrCpy $3 ""
  MessageBox MB_YESNO|MB_DEFBUTTON2|MB_ICONQUESTION "Auch das Fernzugriffskonto se-remote mit seinem Profilordner löschen?" /SD IDNO IDNO exec_accounts_remove
    StrCpy $3 " --delete-remote-account"
  exec_accounts_remove:
  nsExec::ExecToStack '"$INSTDIR\se.exe" share exec accounts remove$3'
  Pop $1
  Pop $2
  StrCmp $1 "0" exec_accounts_done
    DetailPrint "Kontodienst SmartExplorerExecAccounts und Ordner $PROGRAMFILES64\Smart Explorer\exec-accounts wurden nicht entfernt. Als Administrator ausführen: se share exec accounts remove"
    Goto exec_accounts_done
  exec_accounts_silent:
    DetailPrint "Kontodienst SmartExplorerExecAccounts bleibt (stille Deinstallation ohne UAC-Abfrage). Als Administrator ausführen: se share exec accounts remove"
  exec_accounts_done:

  ; Login starts this installation created through the app (U06): the sync
  ; daemon, the drives and se Desktop. The names are this app's own.
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "SmartExplorerSync"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "SmartExplorerDrives"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "SmartExplorerDesktop"

  ; Fallback: remove our uniquely-named context-menu verb keys directly (always
  ; safe — we fully own these).
  DeleteRegKey HKCU "Software\Classes\Directory\shell\${VERB}"
  DeleteRegKey HKCU "Software\Classes\Drive\shell\${VERB}"
  DeleteRegKey HKCU "Software\Classes\Directory\Background\shell\${VERB}"
  ; The firewall rules se set up for this installation: TCP and UDP of se.exe
  ; and Smart Explorer.exe, and the rule of versions up to 0.5.204, each only
  ; for this folder's programs (another installation keeps its own). Removing
  ; them needs administrator rights; Windows asks for the UAC confirmation only
  ; while one exists, and the uninstall does not wait for the answer. A silent
  ; uninstall never raises a hidden UAC prompt and only logs a DetailPrint note.
  StrCpy $0 "$INSTDIR"
  System::Call 'kernel32::SetEnvironmentVariableW(w "SE_UNINST_DIR", w r0)'
  nsExec::ExecToStack `"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "$$p = $$env:SE_UNINST_DIR; if (-not $$p) { exit 1 }; $$p = $$p.TrimEnd('\', '/') + '\'; if (Get-NetFirewallRule -DisplayName 'Smart Explorer*' -ErrorAction SilentlyContinue | Get-NetFirewallApplicationFilter | Where-Object { $$_.Program -and $$_.Program.StartsWith($$p, [System.StringComparison]::OrdinalIgnoreCase) }) { exit 0 } else { exit 1 }"`
  Pop $0
  Pop $2
  System::Call 'kernel32::SetEnvironmentVariableW(w "SE_UNINST_DIR", p 0)'
  StrCmp $0 "0" 0 firewall_rules_done
  IfSilent firewall_rules_silent 0
    ExecShell "runas" "$SYSDIR\cmd.exe" `/c netsh advfirewall firewall delete rule name="Smart Explorer Peer TCP (se.exe)" program="$INSTDIR\${CLI_EXE_NAME}" & netsh advfirewall firewall delete rule name="Smart Explorer Peer UDP (se.exe)" program="$INSTDIR\${CLI_EXE_NAME}" & netsh advfirewall firewall delete rule name="Smart Explorer Peer TCP (Smart Explorer.exe)" program="$INSTDIR\${EXE_NAME}" & netsh advfirewall firewall delete rule name="Smart Explorer Peer UDP (Smart Explorer.exe)" program="$INSTDIR\${EXE_NAME}" & netsh advfirewall firewall delete rule name="Smart Explorer Share Peer Listener" program="$INSTDIR\${CLI_EXE_NAME}" & netsh advfirewall firewall delete rule name="Smart Explorer Share Peer Listener" program="$INSTDIR\${EXE_NAME}"` SW_HIDE
    Goto firewall_rules_done
  firewall_rules_silent:
    DetailPrint "Firewall-Regeln für $INSTDIR bleiben (stille Deinstallation ohne UAC-Abfrage). Als Administrator in der Windows-Firewall entfernen (Regeln 'Smart Explorer*')."
  firewall_rules_done:

  ClearErrors
  Delete "$INSTDIR\${EXE_NAME}"
  Delete "$INSTDIR\${UPDATER_EXE_NAME}"
  IfErrors program_remove_failed
  Delete "$INSTDIR\${CLI_EXE_NAME}"
  IfErrors program_remove_failed
  Goto programs_removed
  program_remove_failed:
    MessageBox MB_OK|MB_ICONSTOP "Die Programmdateien konnten nicht vollständig entfernt werden. Bitte die Prozesse dieser Installation regulär schließen und die Deinstallation erneut ausführen. Der Deinstallationseintrag bleibt erhalten." /SD IDOK
    Abort
  programs_removed:
  Delete "$INSTDIR\install-login-service.ps1"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\licenses\Dokany\NOTICE.txt"
  Delete "$INSTDIR\licenses\Dokany\LICENSE-GPL-3.0.txt"
  Delete "$INSTDIR\licenses\Dokany\LICENSE-LGPL-3.0.txt"
  Delete "$INSTDIR\licenses\Dokany\LICENSE-MIT.txt"
  RMDir "$INSTDIR\licenses\Dokany"
  Delete "$INSTDIR\licenses\Rust-Crates\THIRD-PARTY-LICENSES.txt"
  RMDir "$INSTDIR\licenses\Rust-Crates"
  Delete "$INSTDIR\licenses\OpenH264\BINARY_LICENSE.txt"
  RMDir "$INSTDIR\licenses\OpenH264"
  Delete "$INSTDIR\ffmpeg\${FFMPEG_AVUTIL_DLL}"
  Delete "$INSTDIR\ffmpeg\${FFMPEG_SWRESAMPLE_DLL}"
  Delete "$INSTDIR\ffmpeg\${FFMPEG_AVCODEC_DLL}"
  RMDir "$INSTDIR\ffmpeg"
  Delete "$INSTDIR\licenses\FFmpeg\NOTICE.txt"
  Delete "$INSTDIR\licenses\FFmpeg\LICENSE-LGPL-3.0.txt"
  Delete "$INSTDIR\licenses\FFmpeg\LICENSE-GPL-3.0.txt"
  RMDir "$INSTDIR\licenses\FFmpeg"
  Delete "$INSTDIR\licenses\Virtual-Display-Driver\LICENSE-MIT.txt"
  RMDir "$INSTDIR\licenses\Virtual-Display-Driver"
  RMDir "$INSTDIR\licenses"
  Delete "$INSTDIR\Smart Explorer_old.exe"
  Delete "$INSTDIR\Smart Explorer_update_pending.exe"
  Delete "$INSTDIR\update_source.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  DeleteRegKey HKCU "${UNINST_KEY}"
SectionEnd
