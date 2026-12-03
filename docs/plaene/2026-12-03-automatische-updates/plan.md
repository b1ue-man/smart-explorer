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
