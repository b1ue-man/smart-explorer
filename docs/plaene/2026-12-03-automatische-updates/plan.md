# Plan 2026-12-03: se in Claude Desktop, automatische Updates

## Auftrag (Nutzer, 2026-12-03)

- „se funzt immer noch nicht in claude desktop auf meinem laptop“; „bei claude code in der cli muss ich btw immer
  reconnecten, dann funzt es. claude desktop immer noch nicht. finde die ursache, finde heraus warum das update das
  nicht auf die reihe bringt und fixe es.“ In Claude Desktop zeigt `/mcp` se als nicht verbunden.
- „ich hör auf damit die selbstinstallation zu verlangen. das klappt offensichtlich nicht gescheit, niemand anderes
  macht das glaube ich so. wenn doch hast ne vorlage wie du es machen kannst, check es. aber updates müssen
  automatisch bei den installationen landen das ist außer frage.“

Ergebnisse:

1. se verbindet sich im eingebauten Claude Code von Claude Desktop (MSIX) und im Terminal-Claude-Code ohne Reconnect.
2. Updates landen ohne Zutun bei jeder Installation: ohne geöffnetes Hauptfenster und ohne Klick.
3. Selbsteintragung von se in Agenten wird nicht mehr verlangt. Geprüft wird nur, ob es dafür eine etablierte
   Vorlage gibt; nur dann wird sie genutzt.

## Befunde am Gerät (2026-12-03, nur lesend)

- Claude Desktop 18.19841 (MSIX, Familie `Claude_pzs8sxrjxfjjc`) startet sein eingebautes Claude Code 2.1.334 aus
  `Claude-Data\…\claude-code\2.1.334\…\claude.exe` als Kind des NodeService-Prozesses. Diese Prozesse haben **keine**
  Paketkennung (`GetPackageFamilyName` 15700), ihre Schreibzugriffe auf `%LOCALAPPDATA%` landen aber im
  `LocalCache` des Pakets (MCP-Logs unter `Packages\Claude_pzs8sxrjxfjjc\LocalCache\Local\claude-cli-nodejs`).
- Log der Desktop-Sitzung um 09:03:44 UTC mit 0.5.216: `se-mcp-launcher: runtime_ancestor_replace_grant:
  \\?\C:\Users\…\AppData\Local (mask=0x001f01ff, …, trustee=S-1-15-3-3557520199-…-3692855932)`, dann
  `CONNECTION_CLOSED`. Die SID ist die Fähigkeitsform der AppContainer-SID von `claude_pzs8sxrjxfjjc`.
- Ursache: D18 (v0.5.215) vertraut der Paket-SID nur, wenn der Starter selbst eine Paketkennung hat
  (`GetCurrentPackageFamilyName`). Im eingebauten Claude Code hat er keine, sieht aber die virtualisierte Zugriffsliste.
  Die Prüfung von D18 lief über `Invoke-CommandInDesktopPackage` mit Paketkennung und war deshalb kein Beleg.
- Warum das Update es nicht behob: 0.5.216 kam um 07:42 UTC an und enthielt D18, aber D18 deckt diesen Fall nicht ab.
  Dazu sucht Windows nur beim Start des Hauptfensters nach Updates (TODO `UPDATE-AUTOSTART-PRUEFUNG`); 0.5.216
  (veröffentlicht 2026-12-01) lag deshalb erst 2026-12-03 auf dem Gerät.
- Reconnect im Terminal: Claude Code schreibt einen gescheiterten Start in `~/.claude/mcp-needs-auth-cache.json`
  (Eintrag `plugin:smart-explorer:se` um 09:03:44 aus der Desktop-Sitzung) und überspringt se danach 15 Minuten in
  jeder Sitzung („Skipping connection (recent failure cached; retries automatically in 15 min …)“, Claude Code
  2.1.334). Die Terminal-Sitzung von 08:56:48 versuchte se erst beim Reconnect um 09:03:04 und verband dann in
  1,4 s. Welcher Fehlstart vor 08:53 den Eintrag setzte, steht in den gelesenen Logs nicht.

## D18b: Starter vertraut dem Paket seines gepackten Vorfahren

- `native/crates/engine/src/mcp_launcher/os/windows/package.rs` (neu, aus `security.rs` herausgelöst):
  `own_package_capability` nimmt die eigene Paketkennung, sonst die Paketfamilie des nächsten Vorfahrprozesses mit
  Paketkennung (Toolhelp-Snapshot, `GetPackageFamilyName`). Ein Elternprozess, der nicht älter ist als sein Kind,
  ist ein Prozess mit wiederverwendeter PID und beendet die Suche.
- Erwartetes Ergebnis: Der Starter beantwortet im eingebauten Claude Code von Claude Desktop `initialize`; ein
  Prozess ohne gepackten Vorfahren vertraut weiterhin keiner Paket-SID.
- Test: `mcp_launcher_task_packaged_host_grant_is_trusted_only_for_its_own_package` (Ableitung der beobachteten SID aus
  `Claude_pzs8sxrjxfjjc`, Vorfahrensuche mit wiederverwendeter PID, fehlendem und unlesbarem Elternprozess).
- Prüfung am echten Gerät: Nach dem Update das Log der Desktop-Sitzung lesen (Pfad in `docs/GOTCHAS.md`).

## Recherche (abgerufen 2026-12-03)

- Chromium-Updater (Windows, Nutzerinstallation): geplanter Task stündlich und bei Anmeldung (`--wake`), Prüfabstand
  4,5 h; läuft Chrome, legt das Setup `new_chrome.exe` ab und tauscht beim nächsten Start ohne Klick
  (`chrome/updater/win/setup/setup_util.cc` 696-740, `chrome/installer/setup/install_worker.cc` 322-345,
  `chrome/browser/first_run/upgrade_util_win.cc` 536-560).
- Firefox Background Update Agent: geplanter Task je Nutzer (`\Mozilla\Firefox Background Update …`), alle 7 h; er
  endet mit Code 21, wenn Firefox läuft, lädt sonst herunter, stellt bereit und installiert ohne Oberfläche und Klick
  (`toolkit/mozapps/update/BackgroundUpdate.sys.mjs` 82-91, 352-390; `BackgroundTask_backgroundupdate.sys.mjs` 424-455).
- VS Code: prüft beim Start und dann alle 60 min (`abstractUpdateService.ts` 478); mit Hintergrundupdates unter
  Windows installiert das Setup still, sobald die App beendet wird (`updateService.win32.ts` 400-447, 619-625).
- Velopack 1.2.161: ohne ausdrückliches Anwenden wird ein geladenes Update beim nächsten Start angewendet.
- Android (`PackageInstaller.SessionParams.setRequireUserAction`, AOSP `computeUserActionRequirement`): ab API 31 ohne
  Nutzeraktion, wenn „Unbekannte Apps installieren“ für die App erlaubt ist, sie `UPDATE_PACKAGES_WITHOUT_USER_ACTION`
  erklärt, sich selbst aktualisiert (`isSelfUpdate`) und das Ziel-SDK reicht; 30-s-Sperre je App. API 34:
  `InstallConstraints.GENTLE_UPDATE` verschiebt die Installation, solange die App benutzt wird. Ohne erfüllte
  Bedingungen meldet die Sitzung `STATUS_PENDING_USER_ACTION`; der Start der Bestätigung braucht dann eine Aktivität oder
  einen Benachrichtigungs-Tap. Beispiele: Neo Store 1.3.3 (`SessionInstaller.kt`, `InstallWorker.kt` mit WorkManager),
  F-Droid 1.23.2 (`SessionInstallManager.java` 124-139).
- Selbsteintragung in Agenten: Keine der geprüften Lösungen trägt sich still bei der Installation ein. Docker Desktop
  (MCP Toolkit, „Connect“ je Client), JetBrains (Settings › Tools › MCP Server › „Auto-Configure“ je Client), add-mcp
  (`npx add-mcp … -a <agent>`), Figma (Eintrag von Hand), Claude Desktop Extensions (`.mcpb` per Doppelklick und
  „Install“). Still wirkt nur `managed-settings.json` eines Administrators (Claude Code). se hat den etablierten Weg
  bereits: `se plugin install|uninstall` und die Einstellungsseite der KI-Plugins je Host
  (`native/crates/gui/src/app/core/settings_ai_plugin.rs`). Es wird keine weitere Selbsteintragung gebaut; bestehende
  Einträge hält das Update weiter aktuell (D19).
- MSIX: Laut Microsoft starten Kindprozesse eines gepackten Programms standardmäßig außerhalb des Pakets
  (`PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY`, `…_BREAKAWAY_ENABLE_PROCESS_TREE`); libuv setzt keine solche Richtlinie.
  Der Befund am Gerät (ohne Kennung, aber virtualisiert) ist nicht dokumentiert; eine API, die einem Prozess ohne
  Kennung sein Paket nennt, gibt es nicht. D18b nimmt deshalb das Paket des nächsten Vorfahren mit Kennung.

## Entscheidungen

- E1 Auslöser: Jeder dauerhaft laufende se-Prozess prüft, ob eine automatische Prüfung fällig ist (Hintergrunddienst,
  `se`-Worker einer Terminal-Installation, Desktop-Leiste, `se mcp`, Hauptfenster). Fällig ist sie beim Start und danach
  stündlich; eine Prüfung ist ein Abruf von `version.txt`. Kein zusätzlicher geplanter Task: Hintergrunddienst und
  Desktop-Leiste starten bei der Anmeldung, und ohne laufenden se-Prozess prüft der nächste Start. Die Schalter
  „Beim Start nach Updates suchen“ (jetzt: automatisch nach Updates suchen) und der Rollback-Pin gelten weiter.
- E2 Ablauf: Der Auslöser startet `se update --background` (eine Sperre, eine Zeitmarke). Es prüft den Feed, lädt und
  bestätigt die Dateien wie bisher (Signatur, SHA-256). Ein unsignierter Feed, der eine Zustimmung je Version braucht,
  wird nicht automatisch installiert; das Hauptfenster fragt wie bisher.
- E3 Installieren ohne Klick: wenn kein Hauptfenster offen ist und nichts läuft. Der Hintergrunddienst startet die
  Installation nur, wenn bei ihm kein Sync-Auftrag und kein Shell-/Exec-Auftrag läuft (`--apply`). Läuft kein
  Hintergrunddienst, installiert `se update --background` selbst; ein laufender MCP-Aufruf verschiebt die Installation
  (`operations.lock`). Der Helfer startet danach Hintergrunddienst und Desktop-Leiste neu, kein Fenster
  (`--install-mode background`, App-Start `--updated --resume-background`). Ist das Hauptfenster offen, zeigt es
  „Update bereit“ wie bisher; schließt der Nutzer das Fenster, wird ohne Klick installiert (wie VS Code).
- E4 Terminal-Installation: derselbe Ablauf über den bestehenden Austausch von `se` mit Worker-Übergabe.
- E5 Android: periodische Prüfung mit WorkManager, Download wie bisher, Installation über eine
  `PackageInstaller`-Sitzung mit `USER_ACTION_NOT_REQUIRED` (API 31+), `UPDATE_PACKAGES_WITHOUT_USER_ACTION`, ab
  API 34 `GENTLE_UPDATE`; braucht Android eine Bestätigung (API 30, fehlende Erlaubnis), führt eine Benachrichtigung
  dorthin. Nach dem Austausch startet `MY_PACKAGE_REPLACED` den Hintergrunddienst wie nach einem Neustart.

## Meilensteine

1. D18b Starter (erledigt, `40850b94`).
2. Helfer: `--install-mode background` (`smart_explorer_updater/args.rs`, `mcp.rs`, `failure.rs`); App-Start und
   Rückfall ohne Fenster. Erwartet: nach dem Austausch laufen Hintergrunddienst und Desktop-Leiste der neuen Version,
   kein Fenster; bei einem Fehler die alte Version ebenso.
3. App: `--resume-background` bestätigt den Start, startet Hintergrunddienst (wenn eingeschaltet) und Desktop-Leiste
   (wenn eingeschaltet) und endet.
4. Engine: `updater/os/shared/auto.rs` mit Fälligkeit, Zeitmarke, Sperre, Fensterkennung und Start von
   `se update --background`.
5. CLI: `se update --background [--apply]`.
6. Auslöser: Hintergrunddienst/Worker (mit Leerlaufprüfung), `se mcp`, Desktop-Leiste, Hauptfenster (stündliche
   Prüfung, Installieren beim Schließen).
7. Android (E5).
8. Doku: README, RELEASING, TODO, GOTCHAS, Testregister.
9. Suite (`crates-task`, `ai-plugin-task`, `android-task`) und Release.

## Nachträge während der Umsetzung (2026-12-03)

- E3 ergänzt: Als „läuft gerade“ zählen beim Worker auch Bildschirmsitzungen und Übertragungsaufträge
  (`daemon/os/shared/auto_update.rs`, `Activity`), und `se update --background` wartet zusätzlich, solange eine
  interaktive `se shell`-Sitzung offen ist (Eintrag mit Eigner `se shell` in `<App-Daten>/shell-sessions/`). Sitzungen
  von `se mcp` halten das Update nicht auf; der nächste Aufruf des Agenten öffnet eine neue.
- Eingehängte Laufwerke halten das Update nicht auf, weil sie dauerhaft eingehängt sein können; der Hintergrunddienst
  hängt sie nach dem Update wieder ein wie nach einem Update von Hand. Ein Programm, das in den wenigen Sekunden des
  Austauschs eine Datei auf einem solchen Laufwerk liest, bekommt einen Fehler.

## Ergebnis

- Veröffentlicht als v0.5.217 am 2026-12-03 (Release-Lauf 47110331788, Release-Commit `2126d608`) aus `5d2c914a`.
- Suiten auf `5d2c914a`: `crates-task` 47095100917 grün (der End-zu-End-Test der Code-Erneuerung scheiterte einmal bei
  `host-sees-e2-target-62` und war im zweiten Versuch des Jobs grün), `ai-plugin-task` 47095122710 grün, `android-task`
  47095127646 Hostjob grün, Gerätejob rot mit den fünf älteren Gruppen aus TODO `ANDROID-TASK-GERAET`.
- Auf dem Weg behoben: der Wettlauf „Direct repair is active“ bei `se share grants exec enable` direkt nach dem Annehmen
  (zweites Auftreten nach 2026-11-29; `daemon/os/shared/direct_repair_wait.rs`) und die Zählung des Android-Hostjobs.
- D18b am echten Gerät belegt (2026-12-03, 16:25 UTC): Zwei Sitzungen im Claude-Desktop-Fenster starteten se mit dem
  Starter aus 0.5.217; das Log jeder Sitzung zeigt „Successfully connected (transport: stdio)“ nach rund 2 s und kein
  `runtime_ancestor_replace_grant` mehr. Der einzige abgelehnte Start lief mitten im Update noch mit dem Starter aus
  0.5.216.
- Die stündliche Prüfung läuft am echten Windows-Gerät: `updater.log` zeigt nach dem Update im Abstand von einer Stunde
  „auto: 0.5.217 is current“. Den Einbau einer neuen Version auf diesem Weg zeigt erst das nächste Release.
- Installationen mit 0.5.216 oder älter holen 0.5.217 noch auf dem alten Weg (Hauptfenster,
  „Jetzt neu starten“); erst ab 0.5.217 kommen Updates automatisch.
