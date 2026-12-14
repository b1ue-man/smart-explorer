# Tor 1 – unabhängige Vieraugenprüfung: Projektordner-Schutz

## Nachprüfung · Revision 4 · 2026-12-14

**Tor 1: FREIGEGEBEN.** Revision 4 schließt die drei verbliebenen Planbefunde aus Revision 3. Der Widerspruch bei `SeOnly` ist beseitigt. Die Bindung an das tatsächliche Elternverzeichnis und die Bestätigung einer konkreten Schutzänderung sind einschließlich ihrer Gegenproben festgelegt. **Kein offener Tor-1-Befund für diesen Prüfstand.** Das Urteil gilt für den Plan, nicht für die Implementierung, eine Benutzerfreigabe zur Schutzabsenkung oder eine Veröffentlichung.

**Prüfstand:** Quellbasis `7bb76475`. Beide vorgegebenen SHA-256 lokal bestätigt; die Planzeilen beziehen sich auf genau diese Fassung.

- [Plan, Revision 4](plan.md): `11c27228472ae5dc0a3827d97143ed6db3afce012a65f424dc622336cc45df62`
- [AGY-Vertragsauszug](../../refs/agy-hooks-contract-2026-12-14.md): `815d99525a6b1175651c30d2e33adeffe81638e90cecb535931c08481d866d43`

### Entscheidung je Restbefund

| Befund | Status im Plan | Plan R4, Zeilen | Entscheidender Nachweis |
|---|---|---|---|
| R2-D · P0 | Geschlossen | 42–45, 152–165, 205–208, 250, 275, 277 | Nicht leere ausführbare Host-Fortsetzungen werden bereits ab `SeOnly` bei unbelegtem freien Prozesskontext verweigert. Der Abnahmefall isoliert `SeOnly` bei Masken-Off und unterscheidet Abfrage, Abbruch, leere Eingabe und freie Einmalaufrufe. |
| R2-C · P1 | Geschlossen | 129–141, 253–256, 275 | Aktuelle Policy und Elternidentität werden am endgültigen lokalen Namen gebunden und vor dem Eingriff erneut geprüft. Bei Move gilt das auch für die Quellentfernung. Austausch trotz gleicher Pfadschreibweise muss abbrechen, das unveränderte freie Geschwister bleibt zulässig. |
| R2-F · P1 | Geschlossen | 84–93, 176, 194, 259, 272 | Altzustandsvergleich unter Lock und Bestätigung von Aktion, alter Bindung und konkretem Ziel sind getrennt. Geänderter Altzustand, bloßer Altwert-Fingerprint und Bestätigung für ein anderes Ziel reichen nicht. Die gemeinsame Agentensperre nennt die neuen Schutzbefehle ausdrücklich. |

### Gegenprüfung am Bestand und Maßstab für Tor 2

- **Host und SE getrennt halten:** Der AGY-Auszug Z. 141, 190 beschreibt Agenten-cwd und Eingabefelder, nicht das verifizierte Arbeitsverzeichnis des laufenden Tasks. `hook_policy.rs:82–96` zählt Codex `write_stdin` zu den Shell-Werkzeugen. Z. 205 erfasst nun dieses Werkzeug, `send_command_input` und `manage_task(send_input)`. Die abweichende SE-Sitzungsregel aus Z. 152–165 gilt nicht für Host-Eingaben. Konfigurierte MCP-Tools bleiben im Projektteil ohne Veto; die nachgelagerte Maskenentscheidung bleibt eigenständig.
- **Verzeichniszugriff:** `agent.rs:4,100–108,238–240` belegt die vorhandene Nutzung von `ConfinedDirectory::open_root` und `identity()`. `agent_apply.rs:148–185` zeigt Schreiben, Umbenennen und Entfernen relativ zum geöffneten Verzeichnis. An diesem Muster ist der spätere Diff zu messen: Der Eingriff muss das geprüfte Verzeichnis verwenden, nicht nur nach dem Vergleich erneut einen ungebundenen Pfad öffnen. Entscheidend sind die nachgelagerten Operationen in `transfer_tools.rs:58–106`, `replace_tool.rs:283–300,330–366` und `replace_tool_journal.rs:106–121` sowie die Trennung von Patch-Vorplanung und Veröffentlichung in `patch_tool.rs:250–278`. Die Identitätsprüfung ersetzt weder Patch-Vorplanung noch die zweite `project://`-Schranke.
- **Bestätigung und Berechtigung:** `--confirm-change` bindet die ausdrückliche Bestätigung im bereits berechtigten Verwaltungsweg an genau einen Änderungswunsch. Ein ungeschlüsselter Hash ist **kein eigenständiger Nachweis der Identität oder menschlicher Zustimmung** und darf keine Rechte verleihen. Maßgeblich sind die Anwendungsgrenze (Z. 14–16), der autorisierte Verwaltungsweg, die getrennte Prüfung unter Lock und die Sperre der Agenteneingänge. Tor 2 prüft deshalb auch die eindeutige Kodierung der drei Werte und die Ablehnung eines nicht autorisierten Auftrags trotz passendem Vergleichswert. Die vorhandenen Eintrittspunkte `hook_harden.rs:138–160`, `shell_tool_guard.rs:109–154` und `cli_tool.rs:29–48,73–84` belegen den Integrationsbedarf, nicht schon die neue Durchsetzung.

**Weitere Präzisierungen bestätigt:** Die Aktionsmenge folgt den tatsächlichen Definitionen mit acht separaten Sichtaktionen (Z. 166–177; `project_tool_args.rs:11–42`, `project_cli.rs:344–425`). Der klassische Merge ohne einschlägige Schutzwurzel bleibt bei `Off` erhalten (Z. 41, 145, 272). AGY-`config.json` ist nur vorsorglich geschützt, kein Installationsnachweis (Z. 123; AGY-Auszug Z. 9). Die Suite verlangt Nachweise je gefordertem Test- und Rechtefall statt nur eines Gesamtzählers (Z. 263–266); ein Registereintrag allein wäre kein Ausführungsbeleg (`native/test-register.py:154–162`).

**Gelesen, gezielt auszugsweise:** `AGENTS.md`, Plan, AGY-Vertragsauszug, dieses Protokoll und `native/test-register.py`; unter `native/crates/cli/src/cli/`: `hook_policy.rs`, `hook_harden.rs`, `hook_elevate.rs`, `elevated.rs`, `project_cli.rs` und `mcp/{cli_tool,file_tools,patch_tool,project_tool_args,replace_tool,replace_tool_journal,shell_tool_guard,transfer_tools}.rs`; unter `native/crates/engine/src/project/os/shared/`: `agent.rs`, `agent_apply.rs`, `agent_plan.rs`.

**Einzige Änderung:** `docs/plaene/2026-12-14-projektordner-schutz/vier-augen-plan-review.md`. Keine Builds, Tests, Commits, Pushes oder Änderungen an Plan, Referenz oder Quelltext. Die nachfolgenden Urteile sind historische Prüfstände; ihr gemeinsamer vorheriger SHA-256 einschließlich Dokumenttitel ist `4b91353d5aee3a48ccc7cf938501c88f553437a52f4955a89c816940efe0077d`.

---

## Nachprüfung · Revision 3 · 2026-12-14

**Tor 1: ABGELEHNT.** Sieben der zehn Restbefunde sind auf Planebene geschlossen. **R2-D bleibt ein Planblocker:** Der Plan untersagt Host-Shells mit Projektbezug bereits in `SeOnly`, nimmt bei nicht belegbarem Ausführungskontext aber gerade die nachgereichte Host-Eingabe von der Projektprüfung aus. Bei R2-C und R2-F fehlen noch zwei präzise Festlegungen. Die folgenden Bewertungen gelten nur für Revision 3; die beiden früheren Prüfungen bleiben darunter unverändert erhalten.

**Prüfstand:** Quellbasis `7bb76475`. Beide vorgegebenen SHA-256 lokal bestätigt:

- [Plan, Revision 3](plan.md): `69bde7f8d8fbe5bc70ea6ae0a49cb31d4b6f9081f5e2768d139afa7f63647474`
- [AGY-Vertragsauszug](../../refs/agy-hooks-contract-2026-12-14.md): `815d99525a6b1175651c30d2e33adeffe81638e90cecb535931c08481d866d43`

### Abgleich der zehn Restbefunde

„Geschlossen“ bewertet den Entwurf, nicht die noch ausstehende Implementierung oder deren Laufzeitverhalten. Die Zeilen in Spalte 3 beziehen sich auf die oben identifizierte Planfassung.

| ID | Status | Plan R3, Zeilen | Abgleich mit den Quellen |
|---|---|---|---|
| R2-A | Geschlossen | 17, 48–51, 63–82, 140–149, 270 | Konto und Projekt-ID werden zusätzlich zur Wurzel geprüft. Fremde, ungebundene und widersprüchliche Systemeinträge gewähren keine Sicht. Generation, Lease, ursprüngliche Verzeichnisidentität und beide Autorisierungen passen zu `agent_route.rs:95–115`, `agent.rs:31–40,83–108` und `agent_plan.rs:354–374`. |
| R2-B | Geschlossen | 109–124, 236, 272 | Alle sechs echten Sync-Tails, frei benannte Overrides, Managed-Verzeichnisse und Launcher berücksichtigt. Bestandsliste und zusätzlicher Projektschutz bleiben getrennt (`guarded.rs:29–74`, `masks/os/windows.rs:47–54`, `hook_managed.rs:67–86`). |
| R2-C | Teilweise · P1 | 94–107, 128–139, 253, 273 | Tatsächliche Konfliktziele, erneute Prüfung im Worker, Quelle bei Move, Undo, Patch und zweite lokale Backend-Schranke sind vorgesehen. Die Bindung des geprüften Elternverzeichnisses bis zum Eingriff ist noch nicht spezifiziert. |
| R2-D | Teilweise · **P0** | 39–45, 150–163, 203, 248, 273, 275 | Die Portentscheidung ist jetzt richtig zwischen Auswahl und Übergabe angesiedelt. Der Rest betrifft **Host-Fortsetzungen**, nicht die inzwischen geklärte Auswahl des SE-Ports. |
| R2-E | Geschlossen | 164–175, 192, 252–254, 273 | Gemeinsame typisierte Prüfung für die beiden MCP-Eingänge, projektbezogenes Leave, Rules/RemoveMember, CLI-stdin und legitime Sync-Fortsetzung. Maßstab sind die Aktionen in `project_tool_args.rs:11–35` und `project_cli.rs:344–425`, nicht die pauschale Zahl „17“. Die acht Sichtaktionen sind separat zu behandeln. |
| R2-F | Teilweise · P1 | 55–61, 84–92, 257, 270–271 | Windows-P0 geschlossen: DACL-Positivliste, Schutzstatus, Vertrauenskette und keine automatische Reparatur des Altverzeichnisses, anders als beim bisherigen `ensure_data_dir` (`exec_account_files.rs:175–218`). Der Fingerprint sichert den alten Zustand, nicht die Zustimmung zum Zielzustand. |
| R2-G | Geschlossen | 177–193, 274 | Erfolg, Fehler und unbedingte Fortsetzung beim Verzeichniswechsel, Archivrichtung, `ScriptPath` und `Script` sowie die Grenzen des statischen Modells sind beschrieben. Freie Gegenfälle bleiben vorgesehen. |
| R2-H | Geschlossen | 195–215, 244–249, 270, 275 | Antwortformen, Fehlerfall, Ereignisgruppierung und Profil stimmen mit dem AGY-Auszug 9–25, 111–124 und 179–194 überein. Kein Vertrauen in einfach getrennte MCP-Namen, aber auch kein Projektveto. Claude-Plugin und Managed-Drop-in werden getrennt ausgewiesen. |
| R2-I | Geschlossen | 94–107, 219–228, 236–245 | Alle vier Resolver und beide Sichtbarkeitsebenen für Elevation sind benannt. `catalog.rs:91–231` enthält tatsächlich 32 Tool-Einträge einschließlich der zwei Transferwerkzeuge; `UPFRONT` allein wäre unvollständig. |
| R2-J | Geschlossen | 21, 49, 221–228, 259–285 | Die fünf Zustände entsprechen `policy.rs:164–203`. Ein Remote-Einstieg, isolierte Vertrauensanker, Rechtefälle, betroffene Bestandsmodule, GUI/Mobile und Android sind eingeplant. Die knappen Dateien `jobs.rs` (476) und `shell_registry.rs` (469) erhalten ein eigenes Hilfsmodul. |

### Noch erforderliche Planänderungen

**R2-D · P0 – Host-Eingabe ist kein SE-Werkzeug.** Laut Z. 42 dürfen SE-Werkzeuge in `SeOnly` ohne Sicht arbeiten, **Host**-Shells mit Projektbezug dagegen nie. Z. 203 verlangt für die unbelegbaren AGY- und Codex-Fortsetzungen in diesem Modus nur die Prüfung der Steuerdateien. Eine gewöhnliche Projektdatei ist keine Steuerdatei. Das Agenten-cwd belegt laut AGY-Auszug 141, 190 nicht das Arbeitsverzeichnis des laufenden Prozesses. Codex `write_stdin` gehört ebenfalls zur Host-Shell-Klasse (`hook_policy.rs:82–96`).

- **Korrektur:** Für nicht leere, ausführbare Host-Fortsetzungen ab `SeOnly` denselben Projekt- und Steuerdateischutz wie für den ersten Host-Aufruf verlangen. Nur bei belegtem Ausführungskontext und freiem Ziel zulassen; andernfalls gezielt diese Fortsetzung verweigern. Keine pauschale Sperre neuer freier Shell-Aufrufe und keine Änderung der MCP-Default-Allow-Regel.
- **Abnahme in Z. 275:** Mit ausschließlich `SeOnly` und Masken-Off AGY `send_command_input`, `manage_task(send_input)` und Codex `write_stdin` bei unbekanntem Prozesskontext gegenprüfen. Status, Abbruch, leere Eingabe und nachgewiesen freie Arbeit bleiben möglich. Der gesonderte SE-Portvertrag in Z. 150–163 bleibt erhalten: tatsächlich ausgewählter Port, effektives `request.cwd` relativ zum verifizierten Stand, Umgebung und stdin unter demselben Lock bis zur Ergebnisübernahme (`shell_tool.rs:222–233`, `exec_session_job.rs:149–176`).

**R2-C · P1 – Verzeichnisidentität statt nur erneutem Pfadvergleich.** `transfer_tools.rs:58–106` übergibt die Operation im Worker an nachgelagerte Funktionen. Die Zielauswahl umfasst laut `catalog.rs:157–158,248–253` auch erst dort festgelegte Namen. `replace_tool.rs:283–300,330–366` und `replace_tool_journal.rs:106–121` trennen Vorprüfung und spätere Auflösung. Der neue Vertrag verlangt aktuelle Policy und effektive Namen, benennt aber noch nicht, wie Backend und geprüftes Elternverzeichnis bis zum Eingriff gebunden bleiben.

- **Korrektur/Abnahme in Z. 128–139, 253, 273:** Die Prüfung dort verankern, wo der endgültige lokale Name feststeht. Über einen gebundenen Verzeichniszugriff oder eine gleichwertige Identitätsprüfung sicherstellen, dass genau dort veröffentlicht, umbenannt oder entfernt wird. Bei Austausch des Elternverzeichnisses trotz identischer Pfadschreibweise nicht auf die alte Entscheidung vertrauen. Vor Quellentfernung erneut prüfen. Gegenfall: unverändertes freies Geschwister. Die vorhandene Patch-Vorplanung und die separate `project://`-Schranke erhalten (`patch_tool.rs:250–278`, `backend.rs:253–275`).

**R2-F · P1 – Zustandsvergleich und Autorisierung trennen.** Z. 89–91 lassen per „UND/ODER“ im nicht interaktiven Pfad einen Fingerprint ausschließlich der **alten** Bindung genügen. Z. 257 nennt dagegen Bestätigung **plus** Fingerprint. Mehrere verschiedene Änderungswünsche haben denselben Altwert. Der Fingerprint ist damit ein Vergleichswert, kein eigenständiger Nachweis für eine bestimmte genehmigte Änderung.

- **Korrektur/Abnahme in Z. 87–92, 192, 257, 270:** Den zulässigen Verwaltungsweg eindeutig festlegen. Bestätigung bzw. autorisierten Auftrag an Aktion, alte Bindung und konkreten Zielzustand koppeln. Den Altwert unter Lock separat prüfen. Fehlt im nicht interaktiven Pfad eine solche Autorisierung, keine Abschwächung. Bei identischem Ausgangszustand darf die Zustimmung für Ziel A nicht für Ziel B gelten. Die Beschränkung für Agenten auch in der gemeinsamen Shell-Admin-Klassifikation ausdrücklich auf die neuen Schutzbefehle beziehen; die bestehende Funktion kennt diese noch nicht (`shell_tool_guard.rs:109–154`).

### Abgrenzung und Arbeitsumfang

Für Tor 2 gilt die Matrix als Auslegungsmaßstab: Bei `Off` ohne einschlägige Schutzwurzel muss der klassische Merge erhalten bleiben (Z. 41 gegenüber 146). Die zusätzliche AGY-Datei `config.json` in Z. 122 ist im vorgelegten Auszug nicht als Hook-Datei belegt; als vorsorglich geschützten Pfad kennzeichnen, nicht als Installationsnachweis. Ein positiver Gesamtzähler allein belegt nicht jeden geforderten Rechtefall. Diese Hinweise bilden keine zusätzlichen Planblocker.

**Erneut gelesen, ganz oder gezielt auszugsweise** (Pfade jeweils relativ zum genannten Präfix):

- `AGENTS.md`, der oben verlinkte Plan, der AGY-Vertragsauszug, dieses Protokoll, `native/test-register.py` und `.github/workflows/{agent-views-task,project-sync-task}.yml`.
- `native/crates/cli/src/cli/`: `hook.rs`, `hook_policy.rs`, `hook_project.rs`, `hook_install.rs`, `hook_managed.rs`, `hook_elevate.rs`, `hook_paths_resolve.rs`, `project_cli.rs`.
- `native/crates/cli/src/cli/mcp/`: `agent_tool.rs`, `agent_route.rs`, `catalog.rs`, `cli_tool.rs`, `exec_session_job.rs`, `exec_tool.rs`, `job_view.rs`, `jobs.rs`, `mask_layer_guard.rs`, `patch_tool.rs`, `project_guard.rs`, `project_tool.rs`, `project_tool_args.rs`, `replace_tool.rs`, `replace_tool_journal.rs`, `server.rs`, `shell_registry.rs`, `shell_tool.rs`, `shell_tool_guard.rs`, `transfer_tools.rs`.
- `native/crates/engine/src/`: `masks/os/{shared/guarded,windows}.rs`, `project/core/policy.rs`, `project/os/ghost/launch.rs`, `project/os/shared/{agent,agent_plan,agent_apply,backend,members,service,store,work}.rs`, `share/os/linux_os/exec_binary_copy.rs`, `share/os/windows/{exec_account_files,exec_account_security}.rs`.

**Einzige Änderung:** `docs/plaene/2026-12-14-projektordner-schutz/vier-augen-plan-review.md`. Statische Nachprüfung ohne Builds, Tests, Commits, Pushes, externe Recherche oder Änderung anderer Dateien. Die folgenden Abschnitte dokumentieren ausschließlich die Vorrunden.

---

## Nachprüfung · Revision 2 · 2026-12-14

**Tor 1: ABGELEHNT.** Die Änderungen klären insbesondere die AGY-Antworten, den Vorrang des Projektschutzes vor den bisherigen Fehlerpfaden und den Erhalt laufender Sichten. Für die Freigabe fehlt aber die Bindung der Entscheidung an **die tatsächlich ausführende Sitzung, das tatsächlich geänderte Ziel und das zur Veröffentlichung berechtigte Projekt**. Je nach Eintrittspunkt sieht der Plan für dieselbe Operation noch unterschiedliche Prüfungen vor. Das Urteil gilt für den Plan, nicht für eine ausgeführte Implementierung.

**Prüfstand:** Quellbasis `7bb76475`; beide vorgegebenen SHA-256 lokal bestätigt. Alle nachfolgenden Planzeilen beziehen sich **nur** auf diese Revision.

- [Plan, Revision 2](plan.md): `17c6e92d1d36e99b018a0e3ea35c188662ebc3729b0f263b495357a1b599479d`
- [AGY-Vertragsauszug](../../refs/agy-hooks-contract-2026-12-14.md): `815d99525a6b1175651c30d2e33adeffe81638e90cecb535931c08481d866d43`. Maßstab ist dieser freigegebene Auszug, kein unabhängiger Zugriff auf die Originalinstallation.

### Status aller 18 Erstbefunde

„Geschlossen“ bedeutet **im Plan ausreichend spezifiziert**, nicht implementiert oder getestet. Die IDs verweisen auf die unveränderte Erstprüfung weiter unten. Die Stufe bewertet den **Rest**, nicht automatisch den Erstbefund.

| ID | Status | Plan R2, Zeilen | Bewertung / verbleibende Anforderung |
|---|---|---|---|
| T1-01 | Teilweise · P0 | 13–17, 241–244, 305–312 | Anwendungsgrenze, getrennte Stores, Profile und Diagnose geklärt. Die Zusage „Projektkonto“ ist beim Öffnen/Publizieren noch nicht an die Systemregistrierung gebunden. → R2-A |
| T1-02 | Teilweise · P0 | 128–145, 297–303 | Gemeinsame Integritätsprüfung ab SeOnly ist richtig; tatsächliche Profil-, Override- und Managed-Pfade sowie alternative CLI-Einstiege fehlen. → R2-B, R2-E |
| T1-03 | Teilweise · P0 | 149–158, 297–298, 324 | Entry/Tree, Patch-Mengen und lokale `project://`-Fehler geklärt. Zielwahl bei Konflikten und erneute Prüfung im Worker fehlen. → R2-C |
| T1-04 | Teilweise · P0 | 178–196, 230, 301–303, 325 | JobScope und Fortsetzungen adressiert, aber Vorabklassifikation, tatsächlicher Port, Umgebungszustand und spätere Eingabe bleiben getrennt. → R2-D, R2-E |
| T1-05 | Teilweise · P0 | 159–177, 299–300, 326 | Richtige Trennung von Vorschau, Veröffentlichung, Ghost und Snapshot. Wurzelgleichheit allein reicht nicht; Projektaktionen nicht durchgängig klassifiziert. → R2-A, R2-E |
| T1-06 | Teilweise · P0 | 74–80, 83, 267, 327 | Linux-Reader mit Elternprüfung, Nichtblockieren, Linkzahl und Limit plausibel. Windows-Prüfumfang und Reihenfolge der Verzeichnisbehandlung unvollständig. → R2-F |
| T1-07 | Geschlossen | 56–66, 284, 289–293, 328 | Schutz vor `guarded`/`no_projects`/Masken-Off, defekter Schutzspeicher getrennt von defektem Arbeitszustand; keine Wiederholungsfreigabe. Zustandsnamen und Fehler-Fixtures in R2-J beachten. |
| T1-08 | Teilweise · P1 | 82–90, 308–311, 322 | Stabiler Lock und frisches Lesen vorgesehen. Altmodus allein sichert Ersetzung derselben Bindung und Teilerfolg nicht ab. → R2-F |
| T1-09 | Teilweise · P1 | 107–124, 266–271 | Link vor `..`, fehlende Kinder, beide Wurzelformen und Windows-Varianten berücksichtigt. Bindung bis zum Eingriff und Ablösung weiterer Resolver fehlen. → R2-C, R2-I |
| T1-10 | Teilweise · P1 | 198–222, 329 | Dialekte, argv, Budget, Globs, Umleitungen und befehlslokales `-C` konkretisiert. Fehlgeschlagene Verzeichniswechsel und Grenzen der statischen Analyse festlegen. → R2-G |
| T1-11 | Geschlossen | 231–233, 241–244, 330 | Eigener Skill-Adapter vor Toolfilter, stderr/Exit 2, bestehende globale Maskensperre bleibt wirksam. Plugin-Abdeckung im Status nicht mit einem Managed-Eintrag verwechseln (R2-H). |
| T1-12 | Teilweise · P1 | 224–244, 281–293, 330 | AGY-Protojson und Gruppierung belegt. Ausführungskontext, effektiver Profilpfad und bisherige Claude-/Codex-Verträge nicht lückenlos abgenommen. → R2-D, R2-H |
| T1-13 | Teilweise · P1 | 34–37, 234–240, 290, 330 | MCP-Default-Allow im Projektteil ausdrücklich richtig. Einzelner Trenner ist auch nach einem Bindestrich-Slug kein Herkunftsnachweis. → R2-H |
| T1-14 | Geschlossen | 67–70, 268, 274, 326 | Nur `protection` aus strukturellem Vergleich nehmen, alte Indizes laden und aktuelle Policy prüfen. Lease, Verzeichnisidentität und Konfliktlogik bleiben erhalten. |
| T1-15 | Teilweise · P1 | 74, 124, 221–222, 266–285, 311 | Gemeinsamer Patchparser, Katalogabgleich und Engine-Schicht sinnvoll. Resolver-Duplikate und Sichtbarkeit des Elevation-Helfers konkret auflösen. → R2-I |
| T1-16 | Geschlossen | 128–134, 266, 323 | Entscheidung für unveränderte Sync-/Ghost-Ausschlüsse und getrennte Verbraucher ist richtig. Dafür die reale Bestandsliste verwenden, nicht die falsche Abschrift in Z. 129 (R2-B). |
| T1-17 | Teilweise · P1 | 314–337 | Eine gezielte Remote-Suite und Register vorgesehen. Isolierte Vertrauenskette, bestehende Integrationen und Grenzfälle konkret zuordnen. → R2-J |
| T1-18 | Geschlossen | 80, 248–258, 272–276, 310–312 | Plattformgrenzen, Extraktion, Hilfe und Off-Ausgabe geplant. Weitere knappe Budgets und Android-Nachweis in Tor 2 kontrollieren. |

### Restbefunde und Abnahmesignale für den Plan

#### R2-A · P0 · Projektkonto und Merge-Berechtigung (T1-01, T1-05)

`mcp/agent_tool.rs:56–76,105–128` prüft den Record des **aktuellen** Stores und die Sicht gegen diesen Record. `project/os/ghost/launch.rs:27–39,234–245` prüft die Prozessidentität beim Ghost-Start, nicht beim Snapshot-Merge. `agent_plan.rs:131–140,354–374` prüft die Projektdefinition, die ursprüngliche Verzeichnisidentität und ruft die Autorisierung sowohl im Vorlauf als auch direkt vor jeder Veröffentlichung auf. Das sind die richtigen Einhängepunkte; `agent_apply.rs:65–105` mit Backup und Bestandsprüfung erhalten.

Plan 160–166 transportiert die Projekt-ID, vergleicht aber nur den Pfad mit der innersten geschützten Wurzel. Die System-ID ist optional (107, 309), ein berechtigtes Konto nicht spezifiziert. Ein bereits vorhandener Record eines anderen Projekts am selben Pfad wird durch das Verbot neuer Überlappungen nicht ausgeschlossen. **Festlegen:** Welche verifizierte Identität darf für einen Systemeintrag öffnen, fortsetzen und publizieren? Vorhandene Projekt-ID, berechtigtes Konto bzw. gleichwertig verifizierte Zuordnung, Root-Identität, aktive Lease und Generation gemeinsam prüfen. Bei ungebundenem Eintrag keine implizite Publikationsfreigabe allein wegen Pfadgleichheit. Gleiche Wurzel mit widersprüchlicher Zuordnung nicht durch ein Modus-Maximum „heilen“. Kein Zugriff auf fremde private Stores.

**Abnahme:** Gleiches Verzeichnis, abweichende ID bzw. anderes Konto; zusätzlich gleiches Projekt mit legitimer aktiver Sicht, nur systemweit registrierte Wurzel ohne Zuordnung, verschachteltes Projekt und Bindungswechsel zwischen Vorprüfung und Publikation. Nur die belegte passende Sicht erfüllt die Sichtpflicht. `view_status` verleiht keine Berechtigung. Der Moduswechsel allein bleibt wie in T1-14 zulässig (`agent.rs:90–108,301–325`).

#### R2-B · P0 · Steuerdateien aus den echten Adaptern ableiten (T1-02, T1-16)

`masks/os/shared/guarded.rs:29–45` enthält **`.claude.json` und `.codex/requirements.toml`**, aber **nicht `.mcp.json`**. Plan 129 beschreibt den alten Bestand falsch, 133 lässt `.claude.json` aus. `CLAUDE_CONFIG_DIR` fehlt in 140, obwohl `guarded.rs:47–74` und `hook_paths.rs:111–137` es berücksichtigen. `masks/os/windows.rs:47–54` und `hook_managed.rs:67–86` verwenden auch `%ProgramFiles%\ClaudeCode` und `%ProgramData%\OpenAI\Codex`, nicht lediglich die Pfade aus Plan 139.

**Korrektur/Abnahme:** Bestehendes `host_setting_tails()` unverändert für Sync und Ghost verwenden. Den projektspezifischen Katalog aus den echten Pfadquellen ergänzen, einschließlich aktueller Overrides, Workspace-Dateien, Managed-Ordner und effektiver Launcher. Frei benannte Profilordner dürfen keine Standard-Endung voraussetzen. Bei Masken-Off ab SeOnly über Host, lokale SE-Werkzeuge und Merge prüfen, auch bei Ersetzung über Eltern. Gegenprobe: normale Profildateien, Skills, AGY-Artefakte, unabhängige Geschwister und alte Off-Baselines unverändert.

#### R2-C · P0 · Wirkliches Ziel bis zur Änderung binden (T1-03, T1-09)

`mcp/transfer_tools.rs:35–67,76–106` trennt Vorprüfung und Worker. `catalog.rs:157–158,248–253` beschreibt neben „in Ordner kopieren“ auch tatsächlich gewählte Zielnamen, `keep-both`, `update` und verschiedene Linksemantiken für Copy und Move. `TransferTarget { recursive, source_name }` ist dafür keine vollständige Zielbindung. `replace_tool.rs:291–300,330–366` prüft die reguläre Ersetzung vor dem Worker; nur Undo erhält schon einen frischen Guard und löst später auf (`replace_tool_journal.rs:106–121`). Ein im Voraus geprüftes Pfadwort oder ein später veralteter Snapshot reicht nicht.

**Korrektur/Abnahme:** Vor dem Start die gesamte bekannte Wirkungsmenge prüfen; im Worker aktuelle Policy, tatsächlich gewählten Zielnamen, Backend und gebundenes Elternverzeichnis vor Eingriff bzw. Quellentfernung erneut validieren. Unbekannte lokale Abbildung nie freigeben. Für Undo die aufgelösten Journalziele, für Move auch die tatsächliche Quelle berücksichtigen. Geänderte Bindung oder Verschärfung zwischen Einreihen und Ausführen darf keinen ungeprüften Eingriff auslösen. Keine pauschale Sperre freier Geschwister nur wegen eines anderen geschützten Kindes. Bestehende Patch-Vorplanung (`patch_tool.rs:93–105,143–175,250–278`) und die zweite Schranke für `project://` (`backend.rs:168,253–275,388–425`) weiterverwenden; Schutz nicht mit den klassischen Arbeitsregeln in `work.rs:23–28,39–63` verwechseln.

#### R2-D · P0 · Prüfung und Ausführung müssen dieselbe Sitzung meinen (T1-04, T1-12)

`mcp/exec_tool.rs:103–145,168–186` ermittelt `here` aus getrennten Namensabfragen; der Standardwert `Some(false)` ist **kein Beweis für Remote-Ausführung**. Der tatsächliche Port wird erst im Worker ermittelt (`exec_session_job.rs:63–78,85–110`), der Auftrag samt cwd, env und stdin erst danach übergeben (128–157). `shell_registry.rs:51–118,121–162,371–398` kennt wiederverwendbare Namen, Fremdports ohne eigenen Zielschlüssel und Anzeigenamen. Eine selbst geöffnete Sitzung kann außerdem teilbar sein. `catalog.rs:164` dokumentiert fortbestehende Umgebung, Variablen und Funktionen. Ein Mutex über das zuletzt gemeldete cwd löst weder Zielwechsel noch diese Zustandsfrage.

**Korrektur:** Vor dem Öffnen lokale Startparameter prüfen; direkt am verbindlich ausgewählten Port vor der Übergabe Ziel, Port-Generation, tatsächliches Arbeitsverzeichnis, relevante Umgebung, Eingabe und aktuelle Schutzlage in derselben Ausführungsreihenfolge prüfen. Kein pauschales Remote-Vertrauen in `here` oder `entry.target`. Fehlt bei lokal möglicher Ausführung der Nachweis, nur diese Fortsetzung ablehnen bzw. einen prüfbaren Einzelaufruf nutzen; auch SeOnly muss Steuerdateien schützen. `JobScope` aus der tatsächlichen Startentscheidung bilden, nicht aus einer früheren Vermutung. `job_view.rs:119–139` ist der Eintritt für nachgereichte Daten; `jobs.rs:323–375` und `shell_tool_local.rs:95–138` liefern Erzeugung und Start. Ghost-Ausnahme nur für nachweislich isolierten, unveränderten Kontext; keine Erweiterung der Sicht-Zulassung (`agent_route.rs:212–254`).

Dasselbe gilt für Host-Fortsetzungen: Der AGY-Auszug 141, 190 nennt **Agenten-cwd**, `TaskId` und mehrere Eingabeformen, nicht das verifizierte Arbeitsverzeichnis des laufenden Prozesses. Plan 230 prüft nur `Input` und Agentenbasis. `send_command_input` auch mit `input`/`CommandLine` und Codex `write_stdin.chars` samt Session behandeln (`hook_policy.rs:85–96`). Unbelegte ausführbare lokale Fortsetzungen nicht als neue Einmalbefehle bewerten.

**Abnahme:** Gleichnamige Neueröffnung, noch öffnende Sitzung, konkurrierende Aufträge, fremde Teilnahme, geerbte Umgebung, Fehler ohne cwd, Wechsel von Sicht oder Policy, vor Aktivierung gestarteter Job und fremdes Task-cwd. Status, Abbruch, leeres EOF und nachgewiesen entfernte Arbeit bleiben vom Projektveto frei. Keine neue globale Shell-Sperre.

#### R2-E · P0 · Dieselben Regeln für Projektaktion und CLI-Weiterleitung (T1-02, T1-04, T1-05)

`mcp/cli_tool.rs:29–84` startet das Programm separat mit `args` **und** optionalem `stdin`. `mask_layer_guard.rs:169–204` ist kein allgemeiner Projektschutz. `project_cli.rs:350–425` ruft die Projektoperationen unabhängig von `mcp/project_tool.rs:107–142,182–233` auf. Deshalb deckt `cli_refusal(protection, &arguments)` mit der Aufzählung aus Plan 193–196 die in 170–177 allein für das Projekttool beschriebenen Prüfungen nicht ab. Auch `Rules` und `RemoveMember` fehlen in jener Zuordnung (`project_tool_args.rs:12–25`). `status` kann legitime Synchronisation fortsetzen, ist nicht allgemein nebenwirkungsfrei (`service.rs:142–184`).

**Korrektur/Abnahme:** Gleiche typisierte Aktions-/Wirkungsprüfung vor der jeweiligen Nebenwirkung für MCP-Projekttool und vermittelte CLI, einschließlich Projektselektor, lokaler Mitglieds-/Arbeitsordner, Konfliktziel, `project://`, `create --protect`, Ausführung über stdin und Sitzungsbezug. `Rules`/`RemoveMember` ausdrücklich als zulässige interne Aktion oder schutzrelevante Änderung klassifizieren. Lokales `leave` projektbezogen entscheiden, nicht wegen eines anderen geschützten Projekts global sperren. Verwaltung, echte Hilfe/Abfrage und autorisierte Sync-Fortsetzung trennen. Dieselben gesperrten und erlaubten Fälle über beide Eingänge prüfen; keine Umdeutung fremder Gerätepfade. Dies ist eine Prüfung **im SE-Server**, kein Veto des Projekthooks gegen konfigurierte MCP-Tools.

#### R2-F · P0 Windows-Vertrauen / P1 Änderungsbestätigung (T1-06, T1-08)

Plan 79 benennt nur `ACCESS_ALLOWED_ACE` für die Rechteprüfung. Die Behandlung weiterer erlaubender bzw. unbekannter ACE-Formen und der Schutzstatus der gesamten DACL bleiben offen. `share/os/windows/exec_account_security.rs:168–215` liefert DACL-Zugriff auf einen Descriptor und eine **Owner**-Abfrage; daraus folgt keine Prüfung aller zulässigen Einträge eines Dateihandles. `exec_account_files.rs:175–218` setzt bei einem vorhandenen Verzeichnis nach Eigentümerprüfung aktiv die DACL neu. Das ist keine neutrale Prüfung vor dem Lock oder dem ersten strikten Lesen.

**Korrektur/Abnahme:** Existierenden Ordner **vor** Nutzung oder Veränderung streng verifizieren, nur tatsächlich fehlende Objekte unter vertrauenswürdigem Elternverzeichnis anlegen. Lock, Ordner und Datei jeweils passend absichern; DACL-Schutz und alle zulässigen ACE-Formen positiv definieren, nicht sicher bewertbare Formen ablehnen. Vorhandene unsichere Struktur auch bei fehlendem Blatt nicht automatisch sanieren. Fälle: abweichende ACE-Form, vererbte/ungeschützte DACL, unsicheres Lockobjekt, korrektes `CONFIG_SDDL`, manipuliertes Verzeichnis ohne Blatt; getrennt Lesen, Schreiben und Entfernen prüfen. Den bestehenden Kontodienst nicht umdeuten.

Plan 85–90 definiert auch eine ID-/Wurzelersetzung als Abschwächung. `--confirm-weaken <OLD_MODE>` erkennt keine inzwischen geänderte Bindung **bei gleichem Modus**. Zustimmung bzw. autorisierten Verwaltungsweg an vorherige vollständige Bindung und konkreten Änderungswunsch koppeln, unter Lock erneut abgleichen; ein Altwert ist allein kein Nachweis menschlicher Bestätigung. Zustand nach fehlgeschlagenem Rücklesen oder nach nur einem von zwei erfolgreichen Schreibvorgängen nicht als garantiert unverändert ausgeben. **Abnahme:** Paralleländerung derselben Bindung bei gleichem Modus, Ablehnung, Teilpublikation und Wiederholung ohne Verlust einer strengeren Regel.

#### R2-G · P1 · Shellzustand und Analysegrenze (T1-10)

Plan 205 ersetzt die möglichen Arbeitsverzeichnisse bei einem Wechsel bedingungslos; 208 nennt nur Verzweigungen. Bei Fortsetzung nach einem fehlgeschlagenen Wechsel gilt weiterhin das bisherige Verzeichnis. **Korrektur/Abnahme:** Erfolg und Fehlschlag nach Dialekt und Kontrollfluss unterscheiden, reine Erfolgsfortsetzung nicht überblockieren. Bei Archiven und Transfers Lesequelle von Extraktions-/Schreibziel unterscheiden (218–219). `run_workflow.ScriptPath` neben `Script` einbeziehen (AGY-Auszug 190). Den Unterschied zwischen erkennbarem Pfad, unaufgelöstem relevantem Ziel und beliebig dynamischem Programminhalt benennen. Keine Vollständigkeitszusage für statische Analyse beliebiger Programme. Die freien Gegenfälle aus 329 beibehalten.

#### R2-H · P1 · Provider-Identität, Installation und Antwortformen (T1-11 bis T1-13)

**Bestätigt gegen den Auszug** (9–25, 111–124, 141–194): AGY Pre/Post gruppiert, Stop flach; Unix `sh -c`, Windows `cmd /c`. Pre ausschließlich `decision: allow` bzw. `decision: deny` mit `reason`, Post und sonstige dort genannte Ereignisse `{}`, Stop `allow` bzw. `continue` mit Grund; jeweils Exit 0, keine unbekannten Felder. Bei Benutzer-/Workspace-Hooks sind Timeout, fehlerhaftes JSON und Fehlerexit laut Auszug **keine wirksame Sperre**. Das gilt auch für die geplanten Fehlerantworten bei fehlerhaftem Pre-Input: bei nicht mehr erkennbarem Event einen sicheren, pro Host definierten Fallback festlegen (`hook.rs:111–124`). Ein fehlender Hook ist nicht als durchgesetzter Schutz zu melden.

- **Profil:** Belegt ist `~/.gemini/config/hooks.json`, nicht die Vorrangregel für `AGY_HOME` in Plan 243. Nur belegte Pfade als wirksam melden. Aktivierung, deaktivierten Eintrag, Fremdeinträge, erneute Installation und Entfernung prüfen. Bei Claude die Plugin-Abdeckung für Skill-Shell gesondert ausweisen (`hook_install.rs:215–231` gegenüber `hook_managed.rs:5–19,36`; tatsächlicher Drop-in `90-smart-explorer.json`).
- **Herkunft:** Der Vertrag 193 garantiert keine eindeutige Trennung von Server und Tool bei einfachem Unterstrich. `smart-explorer` + `job_status` und `smart-explorer_job` + `status` haben dieselbe Verkettung; beide Toolnamen stehen in `catalog.rs:77,93`. Eine Katalogprüfung löst das nicht. Ohne eindeutige Herkunft für Masken und Notizen als fremd behandeln, auch bei unbekannter `Arguments`-Form; **kein Projektveto**. Für eindeutig vermittelte Aufrufe die echten Argumente prüfen. Keine Ausweitung von `AGY_SAFE`.
- **Regression:** Den Status-/Abbruchfall von Eingaben unterscheiden. Erfolgsmarken direkter und vermittelter SE-Aufrufe pro Provider zuordnen, nicht aus der AGY-ID einen Claude-Job ableiten (`hook_project.rs:109–116,166–180,228–249`). In M6 die bisherigen Claude-/Codex-Deny-/Stop-Hüllen, SubagentStop, Claude-Job-Post, `notebook_path`, `cmd/workdir`, argv, Patch-Formen sowie AGY-Pfad- und Eingabealiase explizit mitführen.

#### R2-I · P1 · Wiederverwendung bis zur aufrufbaren Schnittstelle (T1-09, T1-15)

Plan 124 nennt nur Hook und Store als delegierende Resolver. Auch `masks/os/shared/guarded.rs:198–236` und `mcp/mask_layer_guard.rs:110–164` haben eigene Pfad-/Vorfahrenlogik. **Korrektur:** Gemeinsame Mechanik in einem erreichbaren Engine-OS-Baustein, bisherige Masken-Semantik als eigener Adapter; keine Abhängigkeit der Engine von der CLI einführen. Bei der Elevation reicht `pub(in crate::cli) mod hook_elevate` (284) nicht: `hook_elevate.rs:12` lässt `run_elevated_program` auf den Elternbereich von `hook_elevate` beschränkt (`hook.rs:23–24`). Einen schmalen Wrapper bzw. eine tatsächlich erreichbare Funktion für 311 einplanen. Katalogzugriff analog über einen erreichbaren Export; `catalog.rs:52–83` ist nur `UPFRONT`, nicht das Gesamtverzeichnis. **Abnahme:** Eine Quelle je Mechanik, gleiche Pfadfälle mit unterschiedlichen Masken-/Projektentscheidungen und Kataloggleichheit gegen `tools()`.

#### R2-J · P1 · Nachweismatrix für die eine Remote-Suite (T1-07, T1-17, T1-18)

- Plan 32/60 nennt `Blocked` statt `Submitted`. `project/core/policy.rs:164–203` behandelt `Idle`, `Active`, `Submitting`, `Submitted` und `Conflicts`. Alle fünf mit den vier Stufen und echten Eingängen abdecken. Abnahmefälle R2-A bis R2-I in dieselbe Matrix aufnehmen, nicht als weitere Suite.
- Zuordnung für getrennte Konten und isolierte Homes, bestehende Masken-/Sync-/Agentensicht-Fälle, GUI-/Mobile-Konstruktoren und Android-Gates ergänzen. Ein anderer `expected_uid` allein macht eine temporäre Elternkette nicht vertrauenswürdig (`share/os/linux_os/exec_binary_copy.rs:53–69`); abgegrenzten Testanker oder isolierten privilegierten Runner spezifizieren. Keine produktiven Pfade oder Konten verwenden.
- `native/test-register.py:141–162` gleicht Zeilen und Workflow-Namen ab, nicht den Nachweis, dass jeder Fall gestartet wurde. Rechteabhängige Fälle gemäß `AGENTS.md:148–157` markieren und gezielt starten; bestehende Fälle erweitern. Ein eingecheckter Einstieg für den exakten SHA, Job-Timeout mindestens 30 Minuten, echte Ghost-Voraussetzungen (vgl. `agent-views-task.yml:21–26,66–86` und `project-sync-task.yml:32–42,74–79,137–142,200–205`). Keine zweite lokale Funktionsprüfung. Plan 335: Umgebungszuweisung vor die Priorisierungsprogramme setzen und einen konkreten externen Zielordner verwenden, nur im Rahmen der Hauptagenten-Ausnahme.
- Zusätzliche knappe Dateien: `mcp/jobs.rs` 476 und `mcp/shell_registry.rs` 469 Zeilen. Vor Überschreiten extrahieren. Android-Adapter in `share/mod.rs:328–336` nicht mit Linux-Imports belasten. In Tor 2 Grenzen `< 500` Zeilen und `< 50 KiB` sowie OS-freies Modul-`core/` anhand des tatsächlichen Diffs prüfen.

### Abschluss und Umfang der Nachprüfung

**Entscheidung:** Keine Freigabe für Revision 2. Zur erneuten Vorlage die benannten P0-Verträge korrigieren und die P1-Anforderungen mit ihren Abnahmesignalen einplanen. Dafür ist kein vorgezogener Build oder Testlauf erforderlich. Insbesondere bleiben konfigurierte MCP-Tools im Projekthook standardmäßig erlaubt, bestehende Maskenregeln eigenständig und normale nachweislich freie Shell-Arbeit zulässig. Keine Aussage über grüne Tests oder tatsächliche Provider-Ausführung.

**Lesefläche:** Auf der unten aufgeführten Erstprüfung aufbauend Plan, dieses Protokoll und einschlägige Bestandsstellen erneut geprüft. Zusätzlich ganz oder gezielt auszugsweise:

- `docs/refs/agy-hooks-contract-2026-12-14.md`, `native/test-register.py`, `.github/workflows/agent-views-task.yml`, `.github/workflows/project-sync-task.yml`.
- `native/crates/cli/src/cli/mcp/`: `exec_tool.rs`, `cli_tool.rs`, `sessions_tool.rs`, `job_view.rs`, `jobs.rs`, `shell_registry.rs`, `exec_session_job.rs`, `shell_tool_local.rs`, `transfer_tools.rs`, `patch_tool.rs`, `replace_tool.rs`, `replace_tool_journal.rs`, `file_tools.rs`, `mask_layer_guard.rs`, `catalog.rs`, `session.rs`.
- `native/crates/engine/src/project/os/shared/`: `agent_plan.rs`, `agent_apply.rs`, `backend.rs`. `native/crates/engine/src/share/`: `mod.rs`, `os/windows/exec_account_security.rs`.

**Einzige Änderung:** `docs/plaene/2026-12-14-projektordner-schutz/vier-augen-plan-review.md`. Keine Änderungen an Plan, Referenz oder Quelltext; keine Builds, Tests, Commits, Pushes oder externen Recherchen.

---

## Erstprüfung · Revision 1 (historisch)

Die folgenden Befunde und Zeilenangaben gelten nur für den früheren Planstand. Für Revision 2 gilt ausschließlich das oben stehende Urteil.

**Urteil: ABGELEHNT** – für den geprüften Entwurf, nicht für das Vorhaben. Stand: 2026-12-14, Quellbasis `7bb76475`, [Plan](plan.md) (unversionierter Arbeitsstand, SHA-256 `19d5fab9a6739a6772f9297eb07658e68f43c983dfa8e19f93dfa11c8f9c82d0`). Zeilenangaben beziehen sich auf diesen Stand.

Der Plan trifft die richtige Grundentscheidung: Schutz vor der klassischen Schreibregel prüfen, lokale und systemweite Vorgaben kombinieren, Masken nicht lockern und konfigurierte MCP-Tools im **Projekthook** standardmäßig passieren lassen. Noch fehlt eine durchgehende Entscheidung am **wirklichen Schreibziel**. Insbesondere können nach dem Entwurf die Steuerdateien außerhalb der Projektwurzel, lokale Folgebefehle und Baumoperationen außerhalb der Prüfung liegen. Die Windows-Lesefunktion liefert nicht den versprochenen ACL-Nachweis. Außerdem würde die geplante Änderung am Projekt-Datensatz bestehende Ghost-Sichten beeinträchtigen.

**Maßstab und Vorgehen.** Statisches Plan-Review, kein Implementierungs- oder Laufzeitnachweis. Zuerst Abgleich der Aussagen L1–L6 und der bestehenden Verträge, danach Gegenprüfung über die Kette Provider → Routing → Pfad/Prozess → SE-Backend → Sicht/Veröffentlichung sowie über die Rückrichtung Konfiguration → Vertrauensprüfung → wirksame Policy. Zu jedem Befund folgen Korrektur und überprüfbares Ergebnis. P0 = Planblocker, P1 = verbindliche Auflage, P2 = Verbesserung, P3 = Hinweis. Keine Behauptung, dass ein nicht eingesehener Handler tatsächlich ungeschützt ist.

## Planblocker

### T1-01 · P0 · Systemliste ist weder Hook-Installation noch Sicherheitsgrenze gegen root

**Fundstelle:** Plan 11, 35–36, 76–82, 170, 209, 217, 230–232; `hook_harden.rs:18–38,57–67,91–116`, `hook_install.rs:5–21,32–40,121–142`, `hook_managed.rs:298–326`, `plugin/config.rs:7–43`; `project/os/shared/store.rs:53–57,118–155`, `core/support_dirs.rs:176–216`, `core/creds/os/private_storage_unix.rs:146–165`, `mcp/agent_tool.rs:56–60`, `project/os/ghost/launch.rs:27–39`.

Ein fester Systempfad löst die **Sichtbarkeit** unabhängig vom privaten Store, sofern die Liste veröffentlicht ist und der Hook tatsächlich startet. Alte Einträge bleiben per Default Off. Ein ausgegebenes AGY-Fragment erreicht ein isoliertes HOME nicht automatisch. Die Host-Erkennung betrachtet das aktuelle Profil bzw. bestehende Systemdateien. Der Claude-Handler lässt bei fehlendem Programm durch; der Bestand beschreibt Codex-Hookfehler als fail-open. Ein absoluter Dateiname und `is_file` belegen keine vertrauenswürdige Installation. Root/Admin kann selbst eine root-/Admin-eigene Liste ändern oder entfernen; der Plan unterscheidet eine gelöschte Liste nicht von einer Erstinstallation. Auch ein unverändert erlaubter fremder MCP-Server mit Hostrechten ist eine eigene Vertrauensgrenze. Ein Shell-Block ist keine OS-Isolation.

**Korrektur/Abnahme:** Konkreten Aktivierungspfad für Bestandsprojekte, System-Publikation, vertrauenswürdiges stabiles `se` und Installation/Erkennung **im effektiven Profil aller drei Hosts** spezifizieren. Ausgaben je Host trennen: lokal konfiguriert, systemweit bestätigt, Hook eingetragen, tatsächliche Ausführung unbekannt/fehlend. Kein Erfolgsstatus für unvollständiges Setup. Keine privaten Daten fremder Konten öffnen. Die Registry verleiht weder Projektmitgliedschaft noch eine Sicht: `view_open` benötigt einen lokalen Record, der Linux-Ghost-Starter lehnt UID/GID 0 ab. Den zulässigen Weg über das Projektkonto benennen. Nur bei tatsächlich aufgerufenen Hooks/SE-Guards verbindlich verweigern; keine Zusage gegen privilegierte Manipulation, freie Prozesse oder fremde MCP-Implementierungen. Keine Aufweichung der MCP-Vorgabe als Ersatz.

### T1-02 · P0 · Manipulationsschutz fehlt bei regulären SE-Dateioperationen

**Fundstelle:** Plan 58–64, 165–168, 214, 222–226; `mcp/server.rs:115–151,266–301,317–330`, `mcp/project_guard.rs:84–130,155–170`, `mcp/shell_tool_guard.rs:55–90`, `hook_paths.rs:71–107`, `masks/os/shared/guarded.rs:47–93`.

M4 beschränkt die Dateiprüfung auf Projektwurzeln ab GhostOnly. Eine Hook-Konfiguration, das Projektverzeichnis im App-Datenordner, das Programm oder die Systemliste liegen normalerweise **außerhalb**. Der MCP-Aufruf passiert zu Recht den Hook. Ein reiner Shell-Schutz oder eine Ergänzung der Maskenpfade greift dann ohne Masken nicht. Auch SeOnly muss seine Steuerdaten schützen.

**Korrektur/Abnahme:** Eine gemeinsame, vom Maskenstatus unabhängige Integritätsprüfung bei aktivem Projektschutz für Host-Writes, lokale SE-Dateitools, Shells und Merge-Ziele. Nach Demaskierung und Auflösung, vor jeder Änderung, auch für Quelllöschung, Umbenennung, Ersetzen über Eltern und neue Kinder. Systemdatei samt absicherndem Verzeichnis, betroffene Projekt-/Sichtmetadaten, Installation einschließlich Launcher, tatsächliche Host-Konfigurationen inkl. Overrides und Einstellungen im Workspace berücksichtigen. Isoliertes HOME darf die bekannten Steuerpfade nicht unsichtbar machen. Interne autorisierte Store-Schreibvorgänge von beliebigen Dateioperationen trennen. Gegenprobe: normale Dateien, Skill-/Arbeitsartefakte und AGY-`brain` bleiben zugänglich, kein pauschales Sperren von HOME oder App-Daten durch Projektschutz.

### T1-03 · P0 · Eine Pfad-Mitgliedschaft schützt keinen ganzen Zielbaum

**Fundstelle:** Plan 56, 158–161, 222–226, 239; `mcp/project_guard.rs:4–17,78–107,155–170`, `mcp/targets.rs:42–66,92–115,170–201`, `project/os/shared/store.rs:157–176`, `project/os/shared/work.rs:38–53`, `project/core/policy.rs:125–149`.

`containing_all` findet nur Projekte **um** das Ziel. `Change::Tree` wird erst im gefundenen Projekt ausgewertet. Der Vorfahr einer geschützten Wurzel kann daher vor dem ersten Treffer ausscheiden. `check_transfer` sieht das Ziel immer als `Entry`; ein Ordnertransfer kann weitere Zielpfade erreichen. `check_view` für `local_path` ist heute nur eine Notizfunktion ohne Fehlerkanal. Ein `project://`-Backend ist keine isolierte Agentensicht.

**Korrektur/Abnahme:** Typisierte Reichweite: Einzelpfad, erfasster Teilbaum, tatsächliche Zielmenge. Bei Baumänderungen Überlappung in **beiden** Richtungen prüfen, bei bloßer Einzeldatei keinen ganzen unbeteiligten Elternordner sperren. `write/edit/mkdir` prüfen das reale Ziel, `remove/replace` auch Teilbaum und spätere Undo-/Job-Ziele, `copy` das effektive Ziel samt Kindnamen, `move` zusätzlich Quelle und Entfernung, `apply_patch` sämtliche Add/Update/Delete/Move-Ziele. Alle bekannten Ziele vor der ersten Nebenwirkung prüfen, bei späterer Ausführung erneut binden. Für lokale `project://`-Schreibziele fehlende lokale Abbildung als Fehler behandeln, nicht als Erlaubnis. Echte Fremdgeräte und lokale UNC-/Laufwerksidentität nicht per Stringvergleich gleichsetzen. Im Review ist die Guard-Übergabe, nicht die Vollständigkeit aller Tool-Implementierungen belegt.

### T1-04 · P0 · Sitzungszustand und spätere Eingaben sind eigene Ausführungspfade

**Fundstelle:** Plan 121, 138–155, 163, 224–226; `mcp/server.rs:227–249,376–397`, `mcp/shell_tool.rs:72–145,167–183,196–235,255–294`, `mcp/shell_tool_guard.rs:11–25,46–63`, `mcp/agent_route.rs:212–254`, `hook_policy.rs:82–96`.

`shell` und `exec` starten getrennt und bekommen nicht den Guard der Dateitools. Der bestehende Kommentar nennt ausdrücklich auch lokale bzw. fremdprozessübergreifend erreichbare Sitzungen für `exec`. Ein Folgeaufruf ohne explizites cwd behält das Verzeichnis der laufenden Shell; Root oder Server-cwd sind dann keine belastbaren Ersatzwerte. `job_input` wird separat weitergeleitet und ist sogar unter einem Binding zugelassen. `se` hat einen eigenen CLI-Dispatcher. Dessen tatsächliche Einschränkungen und die von `exec`/Attach sind außerhalb der Lesefläche.

**Korrektur/Abnahme:** Für `shell`, `exec`, `se`, `sessions`/Attach und `job_input` den Eintritt in **lokale** Ausführung bzw. erlaubte Unterbefehle nachweisen. Beim Start und bei jeder weiteren Eingabe tatsächliches Zielgerät, Session-/Job-ID, Generation, Sicht, cwd, Umgebung und aktuelle Policy binden. Nicht aus dem Namen, vorigen Request oder einem offenen Fenster ableiten. Unbelegbare lokale ausführbare Fortsetzungen bei wirksamem Schutz gezielt verweigern oder auf prüfbare Einmalaufrufe verweisen; reine Status-/Abbruch-/Leereingaben und echte Remote-Arbeit erhalten. Auch vor Aktivierung gestartete Sessions, Hintergrundjobs, stdin, gleichnamige neue Sessions und Wechsel der Sicht abdecken. Kein allgemeines Verbot normaler externer Shell-Befehle.

### T1-05 · P0 · Eine beliebige Sicht und `project leave` als einzige Sperre reichen nicht

**Fundstelle:** Plan 51–56, 63–64, 180, 222–225; `mcp/agent_tool.rs:56–60,105–128`, `mcp/agent_route.rs:41–92,190–254`, `mcp/server.rs:331–347`, `mcp/project_tool_args.rs:12–35`, `mcp/project_tool.rs:69–93,107–143,182–233`, `project/os/shared/members.rs:55–97,175–196,210–242,325–344,423–469`, `project/os/shared/service.rs:142–198,330–339`, `project_cli.rs:344–385`.

`check_local_from_view(path, Entry)` allein trägt keine autorisierte Projektgrenze. Gerade bei verschachtelten Projekten oder abweichender Registrierung im isolierten Profil ist „es gibt eine Sicht“ nicht gleich „diese Sicht darf hier veröffentlichen“. Der Callback wird an `reconcile` für Status und Merge übergeben. Die anderen Projektaktionen durchlaufen nicht den Datei-Guard. `create` kann den Ordner schon vor `refuse_taken` anlegen und veröffentlicht vor dem Speichern. `refuse_taken` vergleicht im eigenen Store auf Gleichheit, nicht auf systemweite Überlappung. Das als lesend bezeichnete `status` kann auf dem Hub eine unterbrochene Abgabe fortsetzen, beim Mitglied Zustand nachschreiben. Selbst `status_view` schaltet nur die Wiederaufnahme aus.

**Korrektur/Abnahme:** Merge-Autorisierung intern an die geprüfte aktive Lease, Projekt-ID, Root-Identität, Generation, Veröffentlichungsabsicht und jeden konkreten Pfad binden. Nur die Sichtpflicht der passenden Wurzel erfüllen, keine pauschale Ausnahme für fremde/verschachtelte Schutzbereiche. Bei überlappenden Registrierungen die zulässige Sicht eindeutig definieren. Masken, Steuerdateien, `.se-project`, alle WorkStates, Konflikte, Backup-/Abbruchlogik weiter prüfen. Snapshot ist keine Sandbox; nur im erfolgreich aufgebauten Ghost-Namespace gilt die Umleitung der beiden gebundenen Pfade. Für `create/join`, lokale Mitgliedsordner, `folders/rules/cache`, `leave`, `cleanup`, `status/start/submit/resolve` vor Nebenwirkungen ausdrücklich legitime Sync-Aktionen von frei wählbaren Hostzielen unterscheiden. CLI mit Namen/ID/Präfix mitdenken. Keine Unterbrechung regulärer Abgabe, kein Erstellen eines Ersatzprojekts als Freigabe, keine Löschung der lokalen Schutzgrundlage durch bloßes Verlassen.

### T1-06 · P0 · Der wiederverwendete Windows-Reader prüft die DACL nicht

**Fundstelle:** Plan 72–81, 192–198, 237; `share/os/windows/exec_account_config.rs:197–201,231–248`, `exec_account_files.rs:40–43,98–169,175–218,222–263`; `share/os/linux_os/exec_binary_copy.rs:29–89,94–102,300–319`, `exec_helper_config.rs:212–225`; `core/creds/os/private_storage_unix.rs:123–154`.

Windows: Known Folder, Reparse-Prüfung, Eigentümer, Linkzahl und Leselimit sind vorhanden. `CONFIG_SDDL` gilt beim Schreiben, `trusted_dir` und `read_trusted` prüfen **keine** vorhandene DACL. Ein korrekter Owner schließt fremde Schreib- oder Löschrechte nicht aus. `remove_file` selbst prüft nichts. Linux: `opened_trusted` prüft Eltern, Typ, Owner und Schreibbits, aber weder Linkzahl noch Leselimit. Es öffnet vor der Typprüfung ohne Nichtblockierungsflag; eine Spezialdatei kann die Entscheidung verzögern. Das separate frühe `symlink_metadata(path)` aus `exec_helper_config::load` ist kein Vorbild für „fehlt“ bei einem manipulierten Elternpfad.

**Korrektur/Abnahme:** Gemeinsame Trusted-Adapter um einen engen, projektgeeigneten Prüfmodus erweitern. Unter Windows auf den geprüften Handles Ordner- und Datei-DACL einschließlich Schutz/Vererbung und Änderungs-, Austausch-, Lösch- sowie Besitzer-/ACL-Rechten verifizieren. Vor Löschung dieselbe Vertrauenskette prüfen. Unter Linux kein blockierendes Öffnen von Spezialdateien, `nlink == 1` am geöffneten Handle, Leselimit 1 MiB plus Prüfbyte, Lesbarkeit für Zielkonten sicherstellen. Auf beiden Systemen nur nach vertrauenswürdig geprüfter existierender Elternkette echtes Fehlen als Absent behandeln. Defekte Links, falsche Rechte auch bei fehlendem Blatt, Zugriffsfehler, ungültiges Dokument oder unbekanntes Schema → Unreadable. Nicht beim Lesen reparieren. Getrennte Negativfälle für beide OS, auch richtiger Eigentümer mit schreibbarer DACL. Bestehende Kontodienst-Dateien nicht umdeuten.

### T1-07 · P0 · Die neue Schutzentscheidung darf nicht im alten Fehlerpfad verschwinden

**Fundstelle:** Plan 76–81, 179, 208, 214–215; `hook.rs:92–149,155–180,235–265`, `hook_project.rs:43–48,79–119,341–346`, `project/os/shared/store.rs:87–114,160–175`, `mcp/project_guard.rs:132–153`, `masks/os/shared/store_lock.rs:38–55`, `hook_project_tests.rs:352–376,452–477`.

`guarded` wandelt Fehler und Panik in „keine Entscheidung“ um; `no_projects` zählt nur lesbare Einträge. `containing_all` liefert bei Ladefehler eine leere Liste. Bei Masken-Off lässt `decide_input` ohne Projektverweigerung sofort durch. Ein lesbares JSON mit fehlendem Werkzeug, widersprüchlichen Feldern oder unvollständigem Patch ist nicht gleich einem geprüften harmlosen Aufruf.

**Korrektur/Abnahme:** Systemzustand und lokalen Ladezustand separat erfassen; vor `guarded`, `no_projects`, Tool-/Masken-Early-Exits entscheiden. Defekte `.conf`, `load.broken` und Fehler bei wirksamer Pfadermittlung nicht als Off behandeln. Für unbekannte Schutzstufe ausdrücklich auch den möglichen Strict-Lesefall regeln; nicht stillschweigend Strict aufheben. Unprüfbare relevante Pre-Eingaben inklusive Übergröße/fehlender Pflichtfelder verweigern. Sichere Fremd-MCP-Aufrufe bleiben von der Projektentscheidung unbehelligt, Masken gelten weiter. Ein defekter **WorkState** unter nachgewiesenem Off bleibt der bisherige Fehlerfall; ein defekter **Schutzspeicher** ist etwas anderes. In keinem WorkState, einschließlich Submitting, darf sich eine Schreibverweigerung durch Wiederholung, `wait` oder Stop-Zähler ändern.

## Verbindliche Auflagen

### T1-08 · P1 · Änderungen der Systemliste serialisieren, Abschwächungen bestätigen

**Fundstelle:** Plan 56, 98, 198, 230–232; `project/os/shared/store.rs:194–220,278–330`, `project/os/shared/members.rs:331–341`, `hook_harden.rs:138–160`, `hook_elevate.rs:1–29`, `elevated.rs:22–29`, `share/os/linux_os/exec_binary_copy.rs:94–102`, `share/os/windows/exec_account_files.rs:222–263`.

Atomischer Austausch verhindert Teilinhalte, nicht den Verlust paralleler Änderungen aus unterschiedlichen Profilen. Der private Store-Lock serialisiert keine Systemdatei. Elevation oder ein bereits privilegierter Aufrufer belegen keine konkrete menschliche Bestätigung.

**Korrektur/Abnahme:** Geschützte, stabile systemweite Schreibsperre über Lesen–Validieren–Ändern–Publizieren–Rücklesen, nicht auf dem ersetzten Dateiobjekt. Privilegierter Teil prüft Nachricht, festen Zielpfad und bisherige/gewünschte Wirkung selbst. Absenkung, Entfernen, Ersetzen oder Verschieben einer Bindung nie stillschweigend, auch nicht über `add`, direkten Helfer oder schon privilegierten Prozess. Zustimmung an konkrete Änderung koppeln und nach Sperrerwerb erneut vergleichen. Lokalen Record unter Lock frisch lesen, nur das Schutzfeld ändern. Kein automatisches Abschwächen eines strengeren Systemeintrags. Bei Ablehnung/Teilfehler vorhandenen Schutz erhalten, lokalen und effektiven Stand, ausstehenden Schritt und Wiederholbarkeit klar anzeigen; beschädigte Registry nie mit leerer überschreiben. Paralleländerungen an verschiedenen Wurzeln bleiben erhalten.

### T1-09 · P1 · Pfadidentität und Wiederverwendung müssen in dieselbe Schicht

**Fundstelle:** Plan 98, 104–108, 139–155, 195–198, 205–207; `hook_paths_resolve.rs:18–62,93–183,213–220`, `project/os/shared/store.rs:383–445`, `masks/os/shared/guarded.rs:198–236,294–310`, `masks/os/windows.rs:25–45`, `project/os/{linux_os.rs:1–9,windows.rs:1–8}`, `project/mod.rs:88–97`; `AGENTS.md:186–191,206–209,214–215`.

Mindestens drei Varianten für „tiefster existierender Vorfahr“ existieren bereits. Der CLI-Resolver liefert lexikalische und aufgelöste Formen; `resolve_existing` liefert am Ende auch den unverifizierten Eingabepfad. Das ist keine Fehlerklassifikation. Der vorhandene Linktest deckt neue Kinder unter einem **auflösbaren** Link ab, nicht ein fehlendes Linkziel. `plain` streift auch unbekannte Verbatim-Präfixe ab; `masks` hat bereits eine typisierte Disk-/UNC-Variante. Die Engine darf keine CLI-Helfer importieren.

**Korrektur/Abnahme:** Eine Engine-OS-Quelle für absolute Basis, lexikalische und tatsächliche Komponenten, Prüfung beider Wurzelformen, Reichweite und Fehlerstatus; bisherige Schnittstellen als dünne Adapter. Nicht vor Linkauflösung `..` wegkürzen. Relative Linkziele ab Link-Eltern behandeln, fehlende Kinder vom nicht auflösbaren Link, Schleifen und Rechtefehlern unterscheiden; unklare relevante Schreibziele nicht als frei einstufen. Registrierung an eine stabile, kanonische Wurzel binden, Umleitung/Austausch nicht stillschweigend als Freigabe behandeln. Bei SE-Operationen vorhandene Verzeichnisbindung bis zum Eingriff erhalten; statischer Hook allein verhindert keine Rennen oder beliebige Hardlink-Aliasse. Windows: normale und `\\?\`-Disk-/UNC-Formen, Laufwerk, case-insensitive Komponenten, Junctions, nicht existenter Rest, Punkt/Leerzeichen und unklare Gerätepfade berücksichtigen. Keine Gleichsetzung von Präfix-Geschwistern oder verschiedenen Backends; Unix-Literalnamen nicht mit Shell-Normalisierung vergleichen.

### T1-10 · P1 · Shellmodell: Wirkung statt bloßer Texttreffer

**Fundstelle:** Plan 136–170, 200; `masks/os/shared/guarded.rs:7–9,15–27,165–193,244–272,312–357`, `hook_paths.rs:288–316`, `hook_paths_resolve.rs:18–38`, `mcp/shell_tool_guard.rs:93–154`, `mcp/shell_tool.rs:44–56`.

`forms` kennt nur feste Variablen; `contains_bounded` ist ein ergänzender Textfilter. Ein Glob mit festem Kind **nach** dem Platzhalter trifft nicht zwingend einen Präfix der Projektwurzel. Umgekehrt sperrt ein beliebiger Texttreffer auch bloße Erwähnungen. Eine anwachsende Menge aller früheren Verzeichnisse führt zu Scheintreffern nach befehlslokalem `-C`; bei stiller Begrenzung auf 32 gehen mögliche Ziele verloren. Die Liste destruktiver Kommandos deckt die rekursive Suche über Eltern in Strict nicht ab.

**Korrektur/Abnahme:** Dialekte und literales argv trennen. Relative `workdir/cwd/Cwd` vom verlässlichen Ausgangsverzeichnis auflösen; echtes `cd/pushd/popd`, Subshells, Zweige und wiederholtes/befehlslokales `git/tar/make -C` unterscheiden. Vererbte und übergebene Variablen, Zuweisungen, `~`, `$VAR`, `${VAR}`, `%VAR%`, `$env:VAR`, zusammenhängende Quotes, `>`, `>>`, `<>`, Dateideskriptoren, angehängte Optionen und Datei-URLs mitprüfen. Glob gegen mögliche **Schnittmenge** aus Pfadkomponenten und geschütztem Teilbaum prüfen, auch bei festem Suffix oder Link-Präfix. Literale Pfade in `python -c`, `node -e`, verschachtelten Shells und Workflow-Skripten auch relativ bewerten. Baumziel, reine Quelle, implizites Arbeitsverzeichnis und rekursive Strict-Lesereichweite unterscheiden. Sichtbare Grenzen für undurchsichtige Skripte und dynamische Berechnung benennen. Begrenztes Analysebudget; bei Überlauf keine Teilentscheidung als „sicher“ behandeln. Positivfälle: ADB, fremdes Git-Repo, harmlose Elternauflistung, freier Nachbar mit ähnlichem Namen, `/tmp/*.log`, `df -h /`, Wechsel zurück in freie Verzeichnisse. Keine globale Shell-Sperre.

### T1-11 · P1 · Skill-Shell und verwaltete Hooks: Routing und Auslieferung getrennt prüfen

**Fundstelle:** Plan 208, 214–218; `hook.rs:92–108,267–288`, `hook_project.rs:98–110`, `hook_tests.rs:300–306,344–369`, `hook_install.rs:215–232`, `hook_managed.rs:5–23,128–144,319–338`, `hook_harden.rs:35–66,91–101`, `hook_managed_tests.rs:256–308`.

`PreSkillShellCommand` hat im vorhandenen Test **oben** `command`, keinen Toolnamen. `Route::Pre` genügt nicht: der klassische Teil verlangt `PreToolUse`. Der Plugin-Hook registriert das Event, das Managed-Dokument absichtlich nicht. Ohne Masken soll auch die globale Skill-Sperre ausbleiben. Zudem setzt `deny_paths` heute immer App-Daten hinzu; eine Aktualisierung aus einem anderen Profil könnte das komplette Claude-Dokument mit dessen Maskenzustand ersetzen.

**Korrektur/Abnahme:** Eigener Ereignisadapter vor dem Toolfilter, Verweigerung per stderr/Exit 2, außerhalb des Projekts erlaubt; bei Masken weiter global verweigert. Kompatible Registrierung bzw. erforderliches Plugin und fehlende Abdeckung explizit ausweisen; alte Managed-Verträge nicht pauschal ändern. Keine zusätzlichen Masken-Denys bei reinem Projektschutz, keine Entfernung bestehender Schutzregeln fremder Profile. Strict nicht für IDE-/Kontexteinbettungen zusagen, zu denen kein Hook kommt. Deinstallation/Refresh und fehlende Maskenschlüssel ausdrücklich berücksichtigen.

### T1-12 · P1 · Provider- und Protojson-Vertrag ist im Scope nicht nachgewiesen

**Fundstelle:** Plan 111–132, 204–210, 216, 238; `hook.rs:92–149,182–232`, `hook_policy.rs:12–17,85–138`, `hook_paths.rs:238–285,318–355`, `hook_project.rs:110–117,166–180,228–270,348–356`, `hook_project_stop.rs:49–78,190–224`, `hook_install.rs:32–40,49–89,166–178,234–267,310–345`, `plugin/config.rs:22–43`.

Die genannte externe AGY-Spezifikation und echte Nachrichten liegen nicht in der erlaubten Lesefläche. Der Bestand kennt nur Claude und Codex. Deshalb sind weder AGY-Feldnamen noch die Gültigkeit von `allow` beim Stop oder `{}` bei sonstigen Events unabhängig bestätigt. Ein Vergleich mit selbst erzeugtem JSON belegt keine Provider-Kompatibilität. M2 nennt kein konkretes `hooks.json`-Beispiel.

**Korrektur/Abnahme:** Versionierte, bereinigte Original-Fixtures bzw. Schema-Beleg durch den Hauptagenten. Einmal vor Routing normalisieren, Host und originale Vertrauens-/Ereignisfelder bewahren. Pro Event vollständige Antwort **ohne Zusatzfelder**, Exitcode und stdout/stderr prüfen:

| Vertrag des Entwurfs, noch zu belegen | Erwartete Abgrenzung |
|---|---|
| AGY `hookEventName`, `toolCall.{name,args,id}`, `conversationId`, `transcriptPath`, `error`, `terminationReason` | Pre: nur `decision: allow` oder `decision: deny` mit Grund. Post: `{}`, kein Claude-Block, kein Job-Warten, kein Erfolg bei Fehler. Stop: `allow` bzw. `continue` mit Grund; Abbruch, Fehler, Limits vor Replay/Verbrauch von Marken. Weitere Events einzeln belegen. |
| AGY `run_command.CommandLine/Cwd`, `Path/TargetFile/AbsolutePath`, Suchfelder, `run_workflow.ScriptPath/Script`, `send_command_input`, `manage_task(Action=send_input, Input)` | Eingaben an den wirklichen Ausführungskontext binden; reine Abfrage nicht als Befehl behandeln. Keine Annahme, dass `workspacePaths[0]` oder Hook-Prozess-cwd das Befehls-cwd ist. Fehlende, mehrdeutige oder widersprüchliche Felder gezielt behandeln. |
| AGY `agy_hooks` | Gruppierte Pre-/Post-Einträge, flaches Stop-Array, zulässige Felder/Matcher und tatsächliche `sh -c`-/`cmd /c`-Ausführung belegen. Stabilen CLI-Pfad über `hook_program` verwenden, nicht den Nur-MCP-Launcher. Quoting für Leerzeichen, Apostroph und Windows-Sonderzeichen wiederverwenden. |
| Claude/Codex | `file_path/notebook_path`, `command`, `cmd/workdir`, argv, `write_stdin.chars` samt Session, Patch als Text/Array mit allen vier Headern abdecken. Bestehende Deny-Hülle, Claude-Job-Post, stiller Claude-Stop, Codex-Stop `{}`, Trust-Hashes und SubagentStop erhalten. |

Die AGY-ID ist nicht automatisch ein im SE-Server ankommender Claude-Call-Marker. Zuordnung für direkte und vermittelte SE-Aufrufe sowie Stop-Replay pro Provider/Sitzung festlegen. Keine fremden Marken konsumieren.

### T1-13 · P1 · „MCP erlaubt“ und „vertrauenswürdiger SE-Server“ sind zwei Entscheidungen

**Fundstelle:** Plan 28–30, 57, 123–125, 181, 204; `hook_policy.rs:27–38,123–138,216–296`, `hook_paths.rs:214–235,381–397`, `hook_servers.rs:18–64`, `hook_tests.rs:127–156,179–242,318–337`, `hook_paths_tests.rs:199–218,487–496`.

Eine endliche Toolliste beseitigt bei einteiligen AGY-Namen keine mehrdeutige Trennung von Server und Tool. Das Paar `smart_explorer` / `job_status` und ein längerer Servername mit Tool `status` können gleich aussehen. `se_tool` liefert bislang nur den Namen. Bei `call_mcp_tool` liegen Server, Name und eigentliche Argumente auf unterschiedlichen Ebenen. Die bestehenden Ressourcen- und Allowlist-Regeln sind keine Projekt-Allowlist.

**Korrektur/Abnahme:** Alle konfigurierten MCP- und Ressourcenformen im Projektteil **ohne Veto** weitergeben, auch unter Strict oder unlesbarer Schutzliste, unabhängig vom Argumenttext. Danach weiter klassische SE-Notizen und unveränderte Maskenentscheidung; keine frühe Gesamterlaubnis. Für Masken/Notizen nur eindeutige Herkunft akzeptieren, Claude-`source` erhalten, AGY-Aliasse und `ServerName/ToolName/Arguments` einschließlich tatsächlichem Argumenttyp prüfen. Bei unklarer Zuordnung als fremd behandeln, in Rules die wirklichen Argumente prüfen, in Unknown bestehende Erlaubnisliste anwenden. Delegation, Workflows und geplante Prozesse nicht ohne Nachweis eigener nachgelagerter Prüfung als safe einstufen.

### T1-14 · P1 · Bestehende Ghost-Sichten würden einen Moduswechsel nicht überstehen

**Fundstelle:** Plan 179–182, 194, 199, 224; `project/core/types.rs:149–169`, `project/os/shared/agent.rs:21–29,90–108,130–146,264–272,291–340,350–372`, `project_ghost.rs:22–46`, `project/os/ghost/launch.rs:234–276`.

`Index` speichert den gesamten `ProjectRecord`. `check_record` verlangt vollständige Gleichheit. Ein alter Index deserialisiert zu Off; nach lokaler Aktivierung unterscheiden sich die Records. Die Sicht kann weiter gelistet werden, während Ghost-Resume und der nächste Ghost-Befehl abgelehnt werden. Serde-Defaults allein lösen dies nicht.

**Korrektur/Abnahme:** Veränderliche Policy von der strukturellen Sichtidentität trennen oder eine sichere Migration vorsehen. Keine Lockerung von Projektdefinition, Root-/Mount-Identität, Lease oder Merge-Prüfungen. Neueste Schutzregeln bei Befehl und Merge anwenden. Alte offene sowie getrennte Ghost- und Snapshot-Sichten mit unpublizierten Änderungen, Moduswechsel in beide Richtungen, `view-run`, Resume und Konfliktfall abdecken; kein Verlust und kein alter Berechtigungsstand.

### T1-15 · P1 · Wiederverwendung nur mit erreichbaren, kleinen Schnittstellen

**Fundstelle:** Plan 100–109, 191–209, 230; `hook.rs:23–42`, `hook_elevate.rs:12–16`, `hook_paths.rs:14–18,150–186,246–285,318–355`, `hook_project_places.rs:9–15,32–120,126–153`, `share/os/linux_os/exec.rs:5–6`, `share/os/windows/exec.rs:6–11`, `masks/mod.rs:60–65`, `project/mod.rs:18–21,88–100`, `mcp/shell_tool_guard.rs:109–155,204–245`.

`pub(super)` im verschachtelten Resolver reicht nicht für Geschwister unter `hook_project`. `Target` und seine Felder sind privat. Auch der Elevationshelfer ist nur innerhalb von `hook` erreichbar. Die Trusted-Dateimodule sind private Kinder von `exec`; lediglich Blattfunktionen zu öffnen genügt nicht. Die darüberliegenden Share-Exporte waren nicht Teil der Prüfung.

**Korrektur/Abnahme:** Schmale Re-Exporte oder typisierte Funktionen am gemeinsamen Vorfahren statt ganze Modulbäume zu öffnen. Ein einziger Patchparser mit unveränderten rohen Pfadnamen, getrennt von SE-`target`-Basis und Locator-Auflösung; kein globales Anwenden des heuristischen `local_path` auf Pflichtpfade. Eine zentrale Befehls-/Admin-Klassifikation für Host und MCP; bisher auch `plugin retire-installation`, Optionen, `.exe` und Leseausnahmen erhalten. Tails, Installationspfade, Plattform-Fakten und Quoting teilen, nicht die strengeren Maskenregeln in den Projektschutz kopieren. Keine zweite Liste aller SE-Tools ohne Abgleich mit dem autoritativen Katalog. Engine stellt die API bereit, CLI adaptiert Provider, niemals umgekehrt.

### T1-16 · P1 · Globale Tails ändern auch ungeschützte Sync-Projekte

**Fundstelle:** Plan 62, 105, 168, 178–180, 191; `masks/os/shared/guarded.rs:29–45,165–193`, `hook_paths_resolve.rs:185–211`, `project/core/rules.rs:150–182`, `project/os/shared/members.rs:308–310`, `project/os/ghost/mod.rs:62–80`, `hook_paths_tests.rs:441–496`.

Eine Änderung an `HOST_SETTING_TAILS` landet direkt in festen Sync-Ausschlüssen und Ghost-Deny, auch bei Off. Die Planlisten weichen bereits bei `.gemini/config/config.json` und den Varianten von `.agent(s)`/ `_agent(s)` voneinander ab. Der Hook sperrt heute auch die Komponente `.codex`; Masken schützen weitere tatsächliche Profilpfade. Ein pauschaler gemeinsamer Stringvergleich würde entweder diese Regeln verlieren oder normale Artefakte unnötig ausschließen.

**Korrektur/Abnahme:** Einen klassifizierten Katalog mit expliziten Verbrauchern verwenden. Änderungen an festen Excludes als eigene Kompatibilitätsentscheidung benennen, nicht als unverändertes Off verkaufen. Für neue und bestehende Setups, eingebettete Arbeitsordner, alte Baselines und Ghost belegen, dass ausgelassene Dateien nicht als Löschung gelten. Keine Muster als Literale oder umgekehrt behandeln; fremde Arbeitsartefakte nicht pauschal sperren.

### T1-17 · P1 · M6 braucht eine nachprüfbare, isolierte Abdeckungsmatrix

**Fundstelle:** Plan 178–183, 234–244; `AGENTS.md:30–56,76–85,119–131,148–157,177–180,204–218`; `hook_tests.rs:43–56`, `hook_project_tests.rs:238–315,352–477`, `hook_managed_tests.rs:9–45,256–308,384–425`, `mcp/agent_route.rs:261–284`.

Die geplanten Happy Paths und die Nennung eines Workflows belegen noch keine Abdeckung. M6 nennt u. a. Linux-Trust-Fälle, aber keine Windows-DACL-, Parallelitäts-, Wiederaufnahme- oder vollständigen Dispatch-Fälle. „Bleiben grün“ ist eine Erwartung, kein Befund.

**Korrektur/Abnahme:** Die Abnahmesignale T1-01 bis T1-16 einer einzigen eingecheckten, gezielten Remote-Suite zuordnen. Reale Dispatcher mit Fehler- und Gegenfällen einschließen: alle Modi × WorkStates einschließlich Submitting, lokal/systemweit/verschachtelt, Masken Off/Rules/Unknown, manipulierte und fehlende Speicher, getrennte Konten/isolierte Homes, Eingabe- und Sitzungsfortsetzungen, vollständige Transfer-/Patch-Ziele, Provider- und CLI-Konfiguration, bestehende Sichtdaten, GUI-/Mobile-Konstruktoren und Android-Gates. Keine Produktionspfade oder produktiven Konten ändern; OS-Fixtures bzw. eng injizierte Adapter und isolierte privilegierte Runner. Benötigte Rechte im Register/Suite ausweisen, kein stilles Überspringen. Gleiche Verhaltensfälle als Tabellenzeilen ergänzen. Lokale Vorprüfung im Plan auf die explizite Hauptagenten-Ausnahme begrenzen, keine lokalen funktionalen Testläufe als zweites Gate; Remote-Suite nach Push, Tor 2 und einmalige terminale Veröffentlichung bleiben Hauptagentenaufgabe.

## Verbesserungen

### T1-18 · P2 · Dateibudget, Plattformkanten und sichtbare Rückmeldung

**Fundstelle:** Plan 182–183, 191–199, 230–240; `AGENTS.md:186–215`, `project/os/mod.rs:6–17`, `project/os/shared/agent.rs:130–135`, `project/os/shared/service.rs:21–34,50–72,93–118,243–275`, `project_cli_output.rs:38–75`, `mcp/project_tool.rs:36–57`, `mcp/shell_tool.rs:39–55`.

Statische Größenmessung: `members.rs` und Linux-`exec.rs` je 499 Zeilen, `mcp/server.rs` 498, `hook_paths_tests.rs` 497, `hook_project_tests.rs` 477, `hook_managed_tests.rs` 474, Windows-`exec.rs` 471, `hook_install.rs` 452, `project_cli.rs` 448, `hook_paths.rs` 427. Alle inspizierten Rust-Dateien liegen derzeit unter 50 KiB. Schon eine Nettozeile in `members.rs` verletzt „unter 500“. Nicht-Windows wählt auch auf Android `linux_os.rs`; Ghost hat einen eigenen Stub.

**Korrektur/Abnahme:** Vor Erweiterung an der Grenze eine zusammenhängende Verantwortung extrahieren. Linux-Imports und Trusted-Funktionen ebenso wie deren Aufrufer auf Linux begrenzen, Android ohne Desktop-Elevation und ohne simulierten Erfolg von Systemänderungen. OS-Details nicht in `core/` oder `os/shared`; reine Parser erhalten Dialekt und Vergleichsregeln als Daten. CLI/MCP-Hilfen zur bisher behaupteten ungeprüften Shell und Idle-Erlaubnis aktualisieren. Lokalen, systemweiten und effektiven Modus unterscheiden; `ProjectSummary/Status` sind derzeit Ausgabestrukturen, nicht die persistierte Quelle. Keine unnötige Änderung am Off-Ausgabeformat.

## Konkrete Abnahmefälle für die Überarbeitung

Sollentscheidungen, nicht ausgeführt. Fiktive Fixture: `P = /arbeit/CreativeToolsHub`, `N = /arbeit/CreativeToolsHub-notes` frei, `L` relativer Link auf P, Host außerhalb, GhostOnly, keine Masken, sofern nicht anders angegeben.

| Prüfpunkt | Verweigern | Erhalten |
|---|---|---|
| Pfad und Shell (T1-09/10) | Neues Kind unter L; L als cwd oder workdir; Pfadwechsel zum Elternordner und relatives Ziel unter P; benachbarte Quote-Teile `Creative''ToolsHub`; Glob `Creative*/src/a`; Ziel P nach `-C` oder Umleitung | Gleichartige Ziele in N; freies Arbeitsverzeichnis nach einem befehlslokalen `-C`; reine Auflistung von `/arbeit` |
| Reichweite (T1-03/10) | Löschen oder Verschieben von `/arbeit`, rekursiver Ersatz über P, Transfer mit tatsächlich betroffenem Kind in P; in Strict zusätzlich rekursive Host-Suche über `/arbeit` | Schreiben eines unabhängigen Geschwisters unter `/arbeit`; nichtrekursive Elternabfrage; Host-Lesen in P unter GhostOnly |
| Policy (T1-02/05/07/13) | Dieselbe direkte Änderung in Idle vor und nach Stop/Wait, über lokales SE-Ziel und entsprechende lokale `project://`-Adresse; Änderung der Steuerdateien auch bei SeOnly | Konfigurierter MCP-Aufruf im Hook, auch mit P als Argument; serverseitig Änderung in korrekt gebundener Sicht und regelkonformer Merge |
| Prozesskontext (T1-04/11/12) | Spätere schreibende Eingabe mit geschütztem tatsächlichem Session-cwd trotz freiem Request-cwd; Skill-/Workflow-Ziel in P | Status, Abbruch, verifizierbar freie Sitzung; wirklich fremdes Gerät mit gleichem Pfadtext |
| Isolation und Bestand (T1-01/06/08/14/16) | Still verlorener Systemeintrag, als Absent behandelter manipulierter Elternordner, über fremde Sicht veröffentlichte Änderung | Systementscheidung bei leerem privatem Store, unveränderte private Zugriffsrechte, Erhalt unveröffentlichter Arbeiten und unabhängiger Maskenregeln |

## Abgrenzung und Entscheidung für die Überarbeitung

- **Belegt:** L1–L4 und L6 im Kern. L5 nur differenziert: direkte lokale Idle-Schreibvorgänge können erlaubt sein; `.se-project` ist bereits geschützt, `project://` delegiert an das Backend, und bestehende Masken-/Sichtbeschränkungen bleiben relevant. Nicht jeder Aufruf ist automatisch erlaubt.
- **Unverändert verbindlich:** Ein geschützter Host-Schreibzugriff bleibt hart verweigert; der einmal freie Stop ist keine Schreibfreigabe. SeOnly ist nach Plan ausdrücklich **keine** Sichtpflicht für SE. Für die Anforderung „nur über offene Sicht“ muss das konkrete Projekt mindestens GhostOnly erhalten. Konfigurierte fremde MCP-Tools bleiben im Projekthook auch mit einem Projektpfad standardmäßig erlaubt. Keine neue globale Shell-Sperre.
- **Offene Nachweise des Hauptagenten:** Provider-Schema und tatsächlicher Installationsweg pro Profil; interne Grenzen der nicht zugewiesenen MCP-/Job-/Transfer-Handler, Backend- und Merge-Implementierungen; Auswahl der Remote-Suite und Plattformübersetzung. Keine externe Recherche, Graphabfrage oder Lektüre außerhalb der ausdrücklich zugewiesenen Dateien. Keine Builds, Tests, Commits, Pushes oder Veröffentlichungen. Damit insbesondere kein Nachweis grüner GUI-/Mobile-/Agentensicht-Suiten.
- **Für eine neue Tor-1-Entscheidung:** P0 durch durchgängige Zustands-, Ziel- und Autorisierungsverträge schließen, P1 mit konkreten Zuständigkeiten und Abnahmesignalen einplanen. Dieses Urteil betrifft allein den oben identifizierten Entwurf.

## Gelesene Dateien und Schreibumfang

Gezielt ganz oder auszugsweise eingesehen; Präfix jeweils vor jeden genannten Dateinamen setzen:

- Repository: `AGENTS.md`, `docs/plaene/2026-12-14-projektordner-schutz/plan.md`.
- `native/crates/cli/src/cli/`: `hook.rs`, `hook_policy.rs`, `hook_paths.rs`, `hook_paths_resolve.rs`, `hook_project.rs`, `hook_project_places.rs`, `hook_project_stop.rs`, `hook_install.rs`, `hook_managed.rs`, `hook_harden.rs`, `hook_elevate.rs`, `hook_servers.rs`, `hook_tests.rs`, `hook_paths_tests.rs`, `hook_project_tests.rs`, `hook_managed_tests.rs`, `project_cli.rs`, `project_cli_output.rs`, `project_ghost.rs`, `elevated.rs`, `plugin/config.rs`.
- `native/crates/cli/src/cli/mcp/`: `project_guard.rs`, `project_tool.rs`, `project_tool_args.rs`, `agent_route.rs`, `agent_tool.rs`, `shell_tool.rs`, `shell_tool_guard.rs`, `targets.rs`, `server.rs`.
- `native/crates/engine/src/project/`: `mod.rs`, `core/types.rs`, `core/policy.rs`, `core/rules.rs`, `os/mod.rs`, `os/linux_os.rs`, `os/windows.rs`, `os/shared/store.rs`, `os/shared/work.rs`, `os/shared/members.rs`, `os/shared/service.rs`, `os/shared/agent.rs`, `os/ghost/mod.rs`, `os/ghost/launch.rs`.
- `native/crates/engine/src/masks/`: `mod.rs`, `core/lock_rules.rs`, `os/shared/guarded.rs`, `os/shared/store_lock.rs`, `os/linux_os.rs`, `os/windows.rs`.
- `native/crates/engine/src/share/os/`: `linux_os/exec_binary_copy.rs`, `linux_os/exec_helper_config.rs`, `linux_os/exec.rs`, `windows/exec_account_files.rs`, `windows/exec_account_config.rs`, `windows/exec.rs`.
- `native/crates/core/src/`: `creds/os/private_storage_unix.rs`, `support_dirs.rs`.

**Einzige neu erstellte Datei:** `docs/plaene/2026-12-14-projektordner-schutz/vier-augen-plan-review.md`. Plan und Quelltext wurden nicht geändert.
