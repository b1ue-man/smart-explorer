# Project Sync – Vier-Augen-Prüfung, Tor 1 (Planprüfung), Runde 2

Stand: 2026-12-08. Prüfgegenstand: `plan.md` (Fassung 2, 422 Zeilen), `auftrag.md`, das Protokoll der Runde 1
`vier-augen-plan-review.md` (alle in diesem Ordner), `docs/refs/project-sync-vorbilder-2026-12-08.md`, `AGENTS.md`,
`docs/oberflaechen/INDEX.md`, das Modul `native/crates/engine/src/project/` (alle 14 Dateien, unverändert seit
Runde 1) und die vom Plan zitierten Bestandsstellen. Quellstand: `main` bei `9856e813` plus die ungespeicherten
Änderungen laut `git status`. `plan.md:N` = Zeile N der Datei `plan.md`; Pfade im Code relativ zu
`native/crates/`. Der Prüfer hat nur diese Datei geschrieben, keinen Produktcode geändert, nichts gebaut, nichts
getestet.

Verfahren: Ein Werkzeug `skill_message` gibt es in dieser Umgebung nicht (Werkzeugsuche „skill_message“ ohne
Treffer). Laut Auftrag wurde deshalb kein anderer Lader ausgeführt. Angewendete Standards: Konkretheit,
Belegpflicht mit Datei:Zeile, Kennzeichnung von Annahmen.

**Urteil: revisions**

Zählung: P0 = 0, P1 = 4 (B2-01 bis B2-04), P2 = 19 (B2-05 bis B2-20, N2-01 bis N2-03).

## 1. Stand der Befunde aus Runde 1

| Befund | Stand | Grund |
|---|---|---|
| B-01 zwei Basen | behoben | C1 `plan.md:97-100`: ein Hauptgerät führt alle Paare, je Paar ein Setup mit einer Basis. Der in Runde 1 verlangte Suite-Fall fehlt in M4 (B2-16). |
| B-02 kein geräteübergreifender Ausschluss | teilweise | Nur noch ein Läufer (Hauptgerät), Marke in der Paarsperre, Bestätigung durch den Takt (`plan.md:192-206`). Die Garantie hängt an der nicht festgelegten Reihenfolge Marke/Dateisperre in `PairLock::acquire` und an der Fehlerart der Ablehnung (B2-01). |
| B-03 Gate-Stellen | behoben | Einfrieren in `PairLock` statt Einzelstellen. Geprüft: alle Nehmer der Paarsperre in Produktion (`gui/src/app/os/shared/sync_manual_run.rs:68`, `sync_versions_task.rs:73`, `mobile/…/domains/sync_versions.rs:103`, `sync_merge_recovery.rs:37`, `transfer/src/bisync/os/shared/resolve.rs:111`, `recorded_paths.rs:25`, `merge_resume.rs:17`, `merge_recorded.rs:72`, `preview.rs:70,279`, `orchestration.rs:194`, `transfer/src/sync/os/shared/sync_run.rs:20`) gehen über `PairLock::acquire`/`acquire_wait`. |
| B-04 mehrdeutige Ausschlüsse | teilweise | `**/src/**/<name>`-Wiedereinschluss (`plan.md:169-172`) schützt `native/src/bin`. Quellordner `bin/`, `build/`, `dist/` außerhalb von `src` (z. B. `bin/` an der Wurzel eines npm- oder Rails-Projekts) bleiben still ausgeschlossen; die verlangte Nennung der ausgeschlossenen Ordner in `status` fehlt in `ProjectStatus` (`plan.md:396-397`). Siehe B2-10. |
| B-05 Beitritt ohne Zustimmung | behoben | `add_member` auf dem Hauptgerät, Geräte-ID aus `DirectContact.remote_device_id` bzw. Raumort (`plan.md:113-117`); Beitritt schreibt nur in den eigenen Ordner. |
| B-06 schreibbare Freigabe | teilweise | C8 (`plan.md:284-293`) legt kein automatisches Anlegen fest, behauptet aber „allen anderen Kontakten bleibt es lesend“. Das gilt im Bestand nicht: Räume schreiben raumweit, Direktkontakte mit Schreibrecht ebenfalls (B2-04); Lesebereich nicht festgelegt (B2-11). |
| B-07 `project.json` | behoben | Nur das Hauptgerät ändert, Mitglieder lesen und kopieren; `.se-project` nie gesynct, Arbeitsordner nicht darin (`plan.md:101-106`). |
| B-08 `SubagentStop` | behoben | Nicht installiert, nicht beantwortet (`plan.md:256-257`). Testfall fehlt in M7 (B2-16). Gleiche Fehlerklasse bei fremden Hauptsitzungen: B2-15. |
| B-09 Cache-Aufräumen | teilweise | Takt im Hintergrunddienst (`plan.md:143-148`, C9). Android läuft über den eingebetteten Desktop-Worker (`mobile/src/mobile/os/shared/domains/background.rs:1-2`), damit gedeckt. Offen: Verhalten ohne laufenden Dienst (B2-20) und der verlangte Suite-Fall „Ablauf ohne lesenden Prozess“ (B2-16). |
| B-10 Prüfkriterien | teilweise | Abnahmesignal je Meilenstein vorhanden (`plan.md:409-422`); einzelne verlangte Fälle und Dateinamen fehlen (B2-16). |
| B-11 Windows-Schreibweise, Verknüpfungen | behoben | Kanonisch aufgelöst, komponentenweise, Plattformadapter (`plan.md:225-227`). Testfall für Verknüpfungen fehlt in M2 (B2-16). |
| B-12 `rules.rs` ≠ Plan | behoben | Liste und Semantik festgelegt (`plan.md:160-185`), Angleichung in M1. Neuer Widerspruch in der Ebenenfolge: B2-10. |
| B-13 „weicht ab“ | behoben | Regel, Grenze ohne Hash und Transport `devices`/`differs` festgelegt (`plan.md:134-139`); entspricht `core/merge.rs:28-37`. |
| B-14 `copy`-Quelle, Umgehungen | behoben | `copy` nur Ziel, `move` beide; Grenzen genannt (`plan.md:219-229`). |
| B-15 `resolve` | teilweise | Lösen auf dem Hauptgerät über `resolve_recorded` nach frischem Lauf mit Signaturvergleich, Aufbewahrung 30 Tage, Zustand aus aufgezeichneten Konflikten (`plan.md:244-252`). Der beschriebene Weg „zusammengeführte Fassung lokal schreiben und mit `this` lösen“ scheitert am eigenen Signaturvergleich; `both` hat in `resolve_recorded` keinen Weg (B2-02). |
| B-16 Hook-Widersprüche | teilweise | `Stop` vor der Maskensperre, `onFailure` nicht `block`, `wait`-Regel festgelegt (`plan.md:255-268`). Der Satz zur Zuordnung über den MCP-Arbeitsort ist unvollständig (`plan.md:258-260`), die PreToolUse-Projektprüfung liegt laut Plan nicht vor dem Frühausgang (B2-14, B2-15). |
| B-17 Stage-Name | teilweise | Zufallskennung festgelegt (`plan.md:147-148`); das Ersetzen einer geöffneten `.data`-Datei unter Windows ist weiter nicht behandelt (B2-16). |
| B-18 Schreibsemantik `project://` | behoben | Schreiben nur im eigenen Ordner, `@anderes Gerät` nur lesbar, `@this/@name`, Ablehnung als Endpunkt/Laufwerk (`plan.md:125-127`, `:140-142`). |
| B-19 Gerät verlässt Projekt | behoben | `remove_member`, `leave` mit `left: true` (`plan.md:118-120`). Austritt bzw. Verlust des Hauptgeräts ist neu offen (B2-08). |
| B-20 Dateien | teilweise | M4/M5/M6 deutlich genauer. Fehlend: `gui/src/app/core/sync_core.rs:225` (`WalkFilter`-Literal), Datei der Serveranweisungen (M6 „nach `rg …`“), Task-Suite-Einstieg (M11), Entfernen-Wege verwalteter Setups, Pfade mit `…` (B2-16). |
| B-21 Unterbrechung | behoben | Als Entscheidung mit Nutzerwortlaut gekennzeichnet: Schreiben ohne Auftrag wird ausgeführt und mit Hinweis beantwortet (`plan.md:212-216`). |
| B-22 lokale Pfade | behoben | Transparente Sicht in CLI/MCP (`plan.md:128-133`). Neue Folgebefunde: B2-03 (Maskenschutz), B2-13 (Ursprung, Kosten). |
| N-01 Matrix | teilweise | Zeilen ergänzt (`plan.md:356-378`). Es fehlen: Maskenschutz der MCP-Werkzeuge bei Projektsicht, Konfliktfenster während des Einfrierens, gleichzeitige Paarläufe auf dem Hauptgerät, sich überschneidende Nutzer-Setups (B2-03, B2-09, B2-18). |
| N-02 Share-Ereignisse | behoben | Abfrage alle 60 s (`plan.md:154-156`). |
| N-03 `.git` | behoben | Folgen beschrieben (`plan.md:173-176`). |
| N-04 Modul vor Tor 1, `allow` | teilweise | Tabelle `plan.md:350` sagt „entfallen in M4“; die M4-Dateiliste (`plan.md:414`) enthält `engine/src/project/mod.rs` nicht (B2-16). |
| N-05 veralteter Satz | behoben | Satz entfernt; neu: Verweis „U1–U14“ obwohl U15 existiert (N2-01). |
| N-06 Vertrag | teilweise | Vertrag D deutlich erweitert (`plan.md:394-407`); fehlend siehe B2-19. |
| N-07 T9-Folgen | behoben | Als Folge dokumentiert (`plan.md:189-191`); Gegenmaßnahme im Hook-Text siehe B2-15. |
| N-08 `cfg!(windows)` in `os/shared` | behoben | Pfadvergleich in `os/windows.rs`/`os/linux_os.rs` (`plan.md:225-227`, M2). |

## 2. Neue Befunde

### P1

**B2-01 (P1) – Einfrier-Marke in `PairLock`: Reihenfolge, Fehlerart und Umgehungsweg nicht festgelegt.**
Planabschnitt: C4 „Einfrieren über die Paarsperre“ (`plan.md:192-209`), M4.
Beleg: `transfer/src/bisync/os/shared/pair_lock.rs:31-48` (`acquire` = `try_lock` auf eine Datei),
`:52-83` (`acquire_wait` wiederholt nur bei `WouldBlock`), `orchestration.rs:194-205` (`WouldBlock` → `Outcome.busy`,
jede andere Art → Fehler „Paarsperre“). Der Plan behauptet „Damit kann kein Lauf in einen bestätigt eingefrorenen
Ordner schreiben“ (`plan.md:206`). Prüft `acquire` die Marke **vor** dem `try_lock`, gilt: Lauf prüft Marke (keine)
→ Takt setzt Marke → Takt nimmt und gibt die Sperre frei (Lauf hält sie noch nicht) → Takt schreibt die Bestätigung
→ Lauf nimmt die Sperre und schreibt in den bestätigt eingefrorenen Ordner. Ebenso offen: welche `io::ErrorKind`
die Ablehnung trägt (bei `WouldBlock` wartet `acquire_wait` bis `lock_wait` und der Lauf endet als „busy“ statt als
`FailureKind::Unreachable` wie `plan.md:207-208` verlangt; bei anderer Art endet er als Fehler „Paarsperre“) und wie
der Takt „ohne Markenprüfung“ nimmt (keine Funktion im Vertrag D, `plan.md:407`).
Verlangte Änderung: In C4 festlegen: (1) `acquire` prüft die Marke **nach** erfolgreichem `try_lock` und gibt die
Sperre bei Marke sofort frei; (2) eigene Fehlerart bzw. eigener Fehlertyp „eingefroren“, den `acquire_wait` nicht
wiederholt, und die Zuordnung in `orchestration.rs`, `daemon/os/shared/job.rs`, Desktop und Android; (3) eine
benannte Funktion `PairLock::acquire_ignoring_freeze` (oder gleichwertig) nur für das Projektmodul. Suite-Fall:
Marke wird zwischen Markenprüfung und Sperre gesetzt (über Testeinhängepunkt) → Lauf schreibt nicht.

**B2-02 (P1) – Konfliktlösung: lokal zusammengeführte Fassung kann nicht gelöst werden; `both` ohne Weg.**
Planabschnitt: C5 „Lösen“ (`plan.md:244-252`), Vertrag D `resolve(p, path, Keep)`.
Beleg: `plan.md:248-250` („löst nur Pfade, deren aktuelle Signaturen beiden Signaturen der Anfrage gleichen; sonst
‚geändert seit der Abgabe – erneut abgeben‘ … Eine zusammengeführte Fassung schreibt der Agent lokal und löst mit
`this`“). Schreibt der Agent die zusammengeführte Fassung, ändert sich die Signatur seiner Seite; der vorgeschaltete
frische Lauf zeichnet den Konflikt mit der neuen Signatur auf; die Anfrage trägt die Signaturen aus dem
`SubmitReport` → Ablehnung „erneut abgeben“ → erneutes `submit` → derselbe Konflikt → Schleife. Der Hauptweg aus T7
(„er muss die Konflikte lösen“) endet damit nie für zusammengeführte Fassungen. Zweitens: `resolve_recorded`
kennt nur `keep_a: bool` und eine Varianten-ID (`transfer/src/bisync/os/shared/resolve.rs:99-110`); „beide
behalten“ läuft im Bestand über `merge_recorded_for_key` mit `MergeChoice` (`merge_recorded.rs:1`, `:20`, `:56`).
Drittens: in der Sternform ist die Gegenseite eines Mitglieds immer der Ordner des Hauptgeräts, auch wenn die
Fassung von einem dritten Gerät stammt; `keep = <gerät>` ist für Mitglieder mehrdeutig.
Verlangte Änderung: Signaturregel je `keep` festlegen, z. B. die Anfrage trägt für die eigene Seite die zum
Anfragezeitpunkt gemessene aktuelle Signatur und für die Gegenseite die Signatur aus dem Konfliktdatensatz; das
Hauptgerät löst, wenn beide den frisch aufgezeichneten gleichen. `both` über `merge_recorded_for_key` (Datei und
Funktion in M4 nennen). `keep`-Werte für Mitglieder als `this | hub | both` (Hauptgerät: `this | <mitglied> | both`)
festlegen. Suite-Fälle: Konflikt → Agent schreibt zusammengeführte Fassung → `resolve this` gelingt; `both` legt
die Konfliktkopie an; geänderte Gegenseite → Ablehnung.

**B2-03 (P1) – Transparente Projektsicht hebt den Maskenschutz der MCP-Werkzeuge auf.**
Planabschnitt: C2 „Transparenz“ (`plan.md:128-133`), Matrix „VFS-Scheme“ (`plan.md:368`: `is_local()` falsch),
Matrix „MCP-Schreibwerkzeuge“ (`plan.md:371`).
Beleg: `cli/src/cli/mcp/mask_layer_guard.rs:49-51` (`if set.is_empty() || !target.backend.is_local() { return Ok(()) }`);
`engine/src/masks/os/shared/guarded.rs:29-38` (`HOST_SETTING_TAILS`: `.claude/settings.json`,
`.claude/settings.local.json`, `.codex/config.toml`, `.codex/hooks.json` u. a. werden „wherever they appear“
geschützt, also gerade in Projektordnern). Wird ein lokaler Pfad im Projektordner als `project://` mit
nicht lokalem Backend aufgelöst, lässt `guard` jede Schreib- und Lesesperre durch. Ein Agent kann dann über
MCP `write` in `<projekt>/.claude/settings.json` `disableAllHooks` setzen und damit Maskensperre **und** den
geplanten Stop-Hook (T8) abschalten; mit Arbeitsordner `.` überträgt der Abgleich diese Datei auf alle Geräte.
Verlangte Änderung: Für Projektziele prüft `mask_layer_guard::guard` den aufgelösten lokalen Pfad des eigenen
Ordners (z. B. `Resolved` trägt bei `Scheme::Project` den lokalen Pfad, oder `guard` fragt das Projekt-Backend
nach dem effektiven lokalen Pfad); Matrixzeile „Maskenschutz bei Projektsicht“; Suite-Fall: aktive Maskenliste,
`write <lokaler Projektpfad>/.claude/settings.json` über MCP → abgelehnt wie ohne Projekt.

**B2-04 (P1) – C8 sichert das Schreibrecht nicht auf das Hauptgerät; fremde Schreiber können Anfragen fälschen.**
Planabschnitt: C8 (`plan.md:284-293`), C1 Mitglieder aus Räumen (`plan.md:113-115`), C4/C5 Anfragen in
`.se-project/state/<X>.json` (`plan.md:199-204`, `:236-238`, `:246-247`).
Beleg: `engine/src/share/core/session_authorize.rs:147-155` (`may_write`: Direkt = `grant.write` je Gerät, Raum =
`room.policy.members_may_write` für **alle** Raummitglieder); `engine/src/share/core/export_config.rs:75-85`
(neue Direkt-Freigaben sind `ReadWrite`, „writing between one's own accepted devices is the purpose of Direct
Share“). Die Aussage „allen anderen Kontakten bleibt es lesend (bestehende Rechte, unverändert)“ (`plan.md:288-289`)
trifft weder für Räume noch für Direktkontakte mit Schreibrecht zu. Jeder solche Schreiber kann in der
Zustandsdatei von X eine Abgabe- oder Lösungsanfrage (`keep=this`) ablegen, die das Hauptgerät ausführt, und in
`.git/hooks` von X schreiben.
Verlangte Änderung: Festlegen und in `join`/`add_member`/`status` prüfen: das effektive Schreibrecht auf die
Freigabe des Mitglieds (Freigabezugriff, `grant.write`, Sichtbarkeit über `device_folders`
(`export_config.rs:114-118`)) hat nur das Hauptgerät; sonst Ablehnung bzw. Warnung mit Liste der Geräte.
Raumgeräte als Mitglied oder Hauptgerät entweder ausschließen oder nur mit ausdrücklicher Wahl und genanntem
Risiko („alle Raummitglieder können schreiben“). Matrixzeile „Share-Freigaben/-Rechte“ entsprechend. Suite-Fall:
zweiter Direktkontakt mit Schreibrecht → `add_member` meldet ihn.

### P2

**B2-05 (P2) – Projekt-Takt blockiert die Hauptschleife des Dienstes.** C9 (`plan.md:295-299`), M4
(„Takt-Aufruf … `job_supervisor.rs` `poll`“). Beleg: `engine/src/daemon/os/shared/run_loop.rs:148`, `:275`,
`:480-481` (`poll_jobs` läuft in der Hauptschleife). Der Takt liest alle 5 s die Zustandsdateien aller Mitglieder
über Share und führt Abgabe- und Lösungsanfragen (ganze Abgleiche) aus; ein nicht erreichbares Mitglied oder ein
langer Lauf hält damit Auslöser und Überwachung aller Sync-Setups an. Änderung: eigener Faden für den Takt,
Zeitgrenze je Mitglied, Abgleiche über `JobSupervisor` einreihen statt im Takt ausführen; Datei nennen.

**B2-06 (P2) – „Mitgliedszustand nach der Sperre lesen“ ist an der genannten Stelle nicht möglich.** C4
(`plan.md:200-202`), M4 (`daemon/os/shared/job.rs` „Mitgliedszustand nach Sperre“). Beleg: die Sperre nimmt
`bisync::run` intern (`orchestration.rs:193-194`); `job.rs:22-29`/`attempt` hält sie nicht. Eine Prüfung in
`transfer` bräuchte einen Port (`AGENTS.md` „native Rust architecture“, `declare_port!`) oder einen Rückruf in
`RunRequest`. Änderung: Mechanismus und Datei festlegen oder die Aussage streichen (mit B2-01 genügt Marke plus
Bestätigung durch den Takt).

**B2-07 (P2) – `start` wartet ohne Grenze.** C4 (`plan.md:197-198`, `:199-206`). Das Hauptgerät wartet je Paar
auf das Ende eines laufenden Laufs (ein großer Abgleich kann Stunden dauern), das Mitglied wartet auf die
Bestätigung ohne genannte Höchstzeit (für `submit` sind 10 min genannt, `plan.md:239`). Ein MCP-Aufruf hängt so
unbestimmt. Änderung: Höchstzeit, danach Rückgabe „eingefroren, Bestätigung ausstehend“ und Abbruchmöglichkeit
des laufenden Laufs über `JobSupervisor::cancel_jobs`.

**B2-08 (P2) – Hauptgerät als einziger Knoten: keine Übergabe, Austritt/Verlust undefiniert.** C1
(`plan.md:97-100`, `:105`), C7. Fällt das Hauptgerät dauerhaft aus, können Mitglieder weder abgleichen noch
`project.json` ändern noch Konflikte lösen („nur auf dem Hauptgerät“); `leave` auf dem Hauptgerät ist nicht
beschrieben; bei drei Geräten tauschen X und Y nur über das Hauptgerät aus, ein Arbeitsauftrag auf dem Hauptgerät
hält alle Paare an. Änderung: Aktion „Hauptgerät übergeben/übernehmen“ (mit Neuaufbau der Basen) oder
dokumentierte Grenze in C1, Doku und Skill; Verhalten von `leave` auf dem Hauptgerät festlegen.

**B2-09 (P2) – Gleichzeitige Paarläufe schreiben in denselben Ordner des Hauptgeräts.** C1/C3, Matrix. Beleg:
`engine/src/daemon/os/shared/job_supervisor.rs:15` (`MAX_PARALLEL_JOBS = 4`), `pair_lock.rs:92-104` (Sperre je
Paar; Hub↔X und Hub↔Y schließen sich nicht aus). Die Prüfung vor dem Überschreiben
(`transfer/src/bisync/os/shared/apply_guard.rs:7-20`, `ExpectedFile`) verhindert vermutlich Verlust (Annahme, nicht
bis zum Ende verfolgt), erzeugt aber Fehlläufe und unvollständige Abgabeberichte. Änderung: Läufe eines Projekts
auf dem Hauptgerät nacheinander (Projektsperre) oder begründen; Matrixzeile.

**B2-10 (P2) – Ebenenfolge der Regeln widerspricht sich; Restfall von B-04.** C3 (`plan.md:160`, `:169-172`,
`:177-181`). „Eingebaute Liste als unterste Ebene, darüber die Projektregeln“ gegen „auf jeder Ebene gilt
Wiedereinschluss vor Ausschluss“: der eingebaute Wiedereinschluss `**/src/**/build` schlägt eine Projektregel
`src/gen/build/`; der Nutzer kann ihn nicht ausschließen. Außerdem fehlt in `ProjectStatus` (`plan.md:396-397`)
die Liste der durch mehrdeutige Namen ausgeschlossenen Ordner je Arbeitsordner (Runde 1 B-04). Änderung: Vorrang
der Projektregeln vor eingebauten Regeln festlegen; `status` nennt ausgeschlossene Ordner mit mehrdeutigem Namen;
Suite-Fall Projektregel schließt `src/x/build` aus.

**B2-11 (P2) – Lesebereich der Freigaben nicht festgelegt.** C8 (`plan.md:290`). Beleg:
`export_config.rs:56` (`DIRECT_EXPORT_SCOPE`), `:114-118` (`device_folders`: ohne Eintrag sieht ein Direktgerät
jede Freigabe). Die lesende Freigabe des Hauptgeräts zeigt jedem Direktkontakt den ganzen Projektordner
(`.env`, `.git`, Ziele und Konfliktlisten aller Mitglieder in `.se-project/state/hub/`). Änderung: Sichtbarkeit
auf die Mitglieder beschränken (`device_folders`) oder Warnung in `join`/`add_member`/`status` mit Liste der
weiteren Leser.

**B2-12 (P2) – Fundort von `member.json` widersprüchlich.** C1 Schritt 2 (`plan.md:116`: „Freigabewurzeln und eine
Ebene darunter“) gegen C8 (`plan.md:287`: „eine Freigabe, die seinen Projektordner enthält“, beliebig tief).
Liegt der Ordner tiefer, scheitert `add_member`. Änderung: `add_member` nimmt den Share-Ort des Mitgliedsordners
als Argument (der Nutzer wählt ihn im Ordnerwähler) oder Suchtiefe und Fehlermeldung festlegen.

**B2-13 (P2) – Transparente Sicht: Ursprung, Kosten, Erreichbarkeit.** C2 (`plan.md:128-133`), M3. Beleg:
`cli/src/cli/mod.rs:458-459`, `:483-484` (`se cp/get/put/mv` lösen mit `OperationOrigin::Job` auf),
`cli/src/cli/mcp/transfer_tools.rs:52-54` (MCP `copy`/`move` ebenso). Der Plan unterscheidet nach „Nutzeraktion“
gegen „Ursprung Job“; damit zeigt `ls` eine nur entfernte Datei, die `cp`/`copy` nicht findet. Rekursives
`grep`/`search`/`ls --recursive` über die Sicht liest alle entfernten Dateien (auch Build-Ausgaben anderer
Geräte) in den Cache. Jede Liste fragt jedes Gerät; ein nicht erreichbares Gerät verzögert jeden Aufruf.
Änderung: je Befehl festlegen, ob er die Sicht nutzt; rekursive Inhaltslesungen auf lokale Dateien begrenzen
oder ausdrücklich verlangen; Zeitgrenze und kurzlebige Erreichbarkeitsmerkung je Gerät; Matrixzeile.

**B2-14 (P2) – Hook-Ablauf für PreToolUse/PostToolUse unvollständig.** C4 „Stellen“ (`plan.md:221-224`), C6, M7.
Beleg: `cli/src/cli/hook.rs:70` (`post_tool_use` behandelt **jedes** `PostToolUse` als Job-Hook und kehrt zurück,
`:105-120`), `:79-80` (bei ausgeschalteter Maskensperre `Decision::Allow` vor jeder Prüfung);
`hook_install.rs:165-175` (PostToolUse nur für se-`shell`/`exec`, asynchron). Der Plan legt nur `Stop` vor die
Maskensperre; die PreToolUse-Projektprüfung und der neue PostToolUse-Hinweis brauchen dieselbe Reihenfolge, eine
eigene PostToolUse-Gruppe (Matcher `Write|Edit|NotebookEdit`, synchron) und eine Unterscheidung vom Job-Hook.
Codex-PostToolUse mit `decision:block` ist in der Referenz nicht belegt (§2.1 nennt nur das Ereignis). Änderung:
Ablauf in `hook::run` festlegen, Gruppe in `claude_hooks`/`codex_hooks.rs`, Codex-Verhalten als offene Annahme
kennzeichnen; Suite-Fälle.

**B2-15 (P2) – Stop-Hook schickt fremde Sitzungen zu `submit`; Zuordnungssatz unvollständig.** C6
(`plan.md:258-263`), C4 (`plan.md:189-191`). Eine Sitzung im Projektordner, die den Auftrag nicht gestartet hat
(z. B. der Nutzer fragt dort etwas), erhält „erst `submit`“ und gibt dem Text folgend den unfertigen Auftrag eines
anderen Agenten ab – dieselbe Fehlerklasse wie B-08. Der Satz „gleicht `cwd` diesem (Annahme …)“ hat keine Folge.
Zähler `stop_blocks` und `wait` gelten je Projekt, nicht je Sitzung. Änderung: `reason` sagt ausdrücklich „nur die
Sitzung, die den Auftrag gestartet hat oder ihm beigetreten ist, gibt ab; sonst `project wait`“; Zuordnungsregel
vollständig formulieren; Zähler/`wait` je `session_id` aus der Hook-Eingabe.

**B2-16 (P2) – Fehlende Abnahmesignale und Dateien in M1–M12.** D (`plan.md:409-422`). Fehlend:
(1) M4 Suite-Fall aus Runde 1 B-01 (Änderung auf X übertragen, danach Änderung und Löschung auf dem Hauptgerät,
erneuter Lauf → kein Konflikt, keine Wiederherstellung); (2) M7 `SubagentStop`-Eingabe → keine Ausgabe; (3) M4
Cache-Eintrag nach Ablauf durch den Takt ohne lesenden Prozess entfernt; (4) M4 `add_member` mit abweichender
Geräte-ID abgelehnt, C8-Fehlbericht, Raum-/Fremdschreiber-Fall (B2-04); (5) M2 Verknüpfung im Arbeitsordner und
Windows-Ersetzen einer geöffneten `.data` (Runde 1 B-17); (6) M5 `gui/src/app/core/sync_core.rs:225` fehlt in der
Liste der `WalkFilter`-Stellen; (7) M4 Entfernen-Sperre verwalteter Setups: `cli/src/cli/sync_jobs.rs`,
`gui/src/app/core/menus_sync_jobs.rs`, `mobile/src/mobile/os/shared/domains/sync_jobs.rs:178` nicht genannt
(`validation.rs` deckt nur Speichern); (8) M4 `engine/src/project/mod.rs` (Entfernen der `allow`, N-04); (9) M1/M2:
Entfernen des verworfenen Beitrittswegs `JoinRequest`, `write_join_request`, `read_join_requests`, `MEMBERS_DIR`
(`project/mod.rs:29-37`, `core/types.rs:14`, `:200`) ist nicht eingeplant; (10) M6 Datei der Serveranweisungen
(statt „nach `rg …`“), M11 Name des Task-Suite-Einstiegs, M10 und U6/U7/U11/U15 Pfade mit `…`.
Änderung: Punkte in die Tabelle D aufnehmen.

**B2-17 (P2) – Marke wirkt nur auf Projekt-Setups; unbestätigtes Einfrieren als „eingefroren“ gemeldet.** C4
(`plan.md:192-196`, `:205-206`). Beleg: `pair_lock_id` aus Backend-Identität und Wurzel (`pair_lock.rs:92-104`);
ein Nutzer-Setup auf einen Unterordner des Arbeitsordners, ein Ad-hoc-Abgleich (`gui/src/app/core/sync_core.rs:205-235`)
oder `se cp` in den Arbeitsordner werden nicht eingefroren. „eingefroren; Hauptgerät nicht erreichbar“ meldet
einen Zustand ohne Bestätigung. Änderung: Grenze in T4-Doku, `status` warnt bei überschneidenden Setups, Meldung
„Einfrieren unbestätigt“.

**B2-18 (P2) – Gründe in der Marke ohne Schreibschutz.** C5 (`plan.md:233-235`: „Eine Marke trägt ihre Gründe“).
Takt (Mitglied) und `submit`/`start` (Hauptgerät) ändern dieselbe Markendatei aus verschiedenen Prozessen. Änderung:
Aktualisierung unter einer Sperre mit atomarem Ersetzen festlegen (Muster `ProjectStore`-Sperre `store.rs:19`).

**B2-19 (P2) – Vertrag D unvollständig.** `plan.md:394-407`. Fehlend: Ereignis für Desktop/Android bei
Zustandswechsel (Muster `mobile/…/domains/sync_jobs.rs:30` `{"type":"jobs"}`); `StopInput` ohne `session_id`,
`stop_hook_active`, `hook_event_name` (Referenz §1.3, §2.2); Fehlertyp „eingefroren“ (B2-01); Liste
ausgeschlossener Ordner in `ProjectStatus` (B2-10); Übergabe/Austritt des Hauptgeräts (B2-08); Ergebnis von `start`
mit Bestätigungszustand (B2-07, B2-17).

**B2-20 (P2) – Abhängigkeit vom Hintergrunddienst nicht behandelt.** C2/C9 (`plan.md:143-148`, `:295-299`). Läuft
auf dem Hauptgerät kein Dienst, gleicht nichts ab, Anfragen bleiben liegen, Marken werden nicht gesetzt; läuft auf
einem Gerät kein Dienst, bleiben Cache-Dateien bis zum nächsten Projektzugriff (T5). Änderung: `status`,
`add_member`, `start` und `submit` melden einen fehlenden Dienst; Grenze in Doku.

**N2-01 (P2) – Verweis veraltet.** `plan.md:93` nennt „U1–U14“, das Register reicht bis U15 (`plan.md:319`).

**N2-02 (P2) – Gerätebezogene Host-Einstellungen im Abgleich.** C3 (`plan.md:158`, `:160-168`). Mit Arbeitsordner
`.` werden `.claude/settings.local.json` und `.codex/` übertragen (keine eingebaute Ausnahme); Hook-Einstellungen
eines Geräts wirken so auf allen. Änderung: in die eingebaute Liste aufnehmen oder als Folge dokumentieren.

**N2-03 (P2) – Matrix: Konfliktfenster während des Einfrierens.** Matrix (`plan.md:356-378`). Die bestehenden
Konfliktfenster (`gui/src/app/core/bisync_conflicts.rs:164`, Android `sync_conflicts.rs`) und die
Versionswiederherstellung lehnen Projekt-Paare während eines Auftrags künftig ab (Meldung der Paarsperre). Das
ist eine Verhaltensänderung bestehender Oberflächen ohne Matrixzeile. Änderung: Zeile mit Meldungstext und Test.

## 3. Prüfung (a): T1–T10 gegen C1–C9

| T | Entscheidung | Ergebnis | Grund |
|---|---|---|---|
| T1 | C1, C8 | erfüllt mit Befund | Verbindbar, zunächst nur Arbeitsordner gesynct, Beitritt mit Zustimmung. Rechte- und Lesebereich: B2-04, B2-11; Hauptgerät ohne Übergabe: B2-08. |
| T2 | C2 | erfüllt mit Befund | Vereinigung, gleiche Dateien einmal, transparente Sicht lokaler Pfade. Maskenschutz: B2-03; Ursprung/Kosten: B2-13. |
| T3 | C3 | erfüllt mit Befund | Eindeutige Abhängigkeitsordner ausgeschlossen, `!`-Wiedereinschluss, Build-Ausgaben lokal und sichtbar. Ebenenfolge und Statusliste: B2-10. |
| T4 | C4 | teilweise | Ziel/Grund Pflicht, Einfrieren über Paarsperre. Garantie hängt an B2-01; Grenzen B2-07, B2-17. |
| T5 | C2, C9 | erfüllt mit Befund | Feste Lebensdauer, Aufräumen im Dienst. Ohne Dienst: B2-20. |
| T6 | C4 | erfüllt mit Befund | MCP- und Host-Dateiwerkzeuge geprüft, Grenzen dokumentiert. Hook-Reihenfolge: B2-14. |
| T7 | C5, C4 | teilweise | Submit mit Konfliktrückgabe, Schreiben ohne Auftrag mit Hinweis. Lösen zusammengeführter Fassungen und `both`: B2-02. |
| T8 | C6 | erfüllt mit Befund | `Stop` mit eigenem Zähler, kein `SubagentStop`. Fremde Sitzungen: B2-15. |
| T9 | C4 | erfüllt | Ein Auftrag je Projekt und Gerät, kein Checkout, kein Ghost-FS; Folgen dokumentiert. |
| T10 | C7 | erfüllt mit Befund | Alle Oberflächen mit begründeten Ausnahmen; Abnahmelücken B2-16, Vertrag B2-19. |

## 4. Prüfung (b): Zerstörungsfreiheits-Matrix

Vorhanden und ausreichend: bisync-Walk, Host-Walk, Paarsperre (ohne Marke unverändert), Sync-Setup-Datei und
ältere Fassung, Bearbeiten verwalteter Setups, Ortsauflösung, VFS-Scheme, Mount/Ordnerwähler, Daemon-IPC,
Hooks, ausgeschlossene Inhalte, Android als Mitglied, Plattformen. Fehlend: Maskenschutz der MCP-Werkzeuge bei
Projektsicht (B2-03), Share-Rechte mit tatsächlicher Schreibregel (B2-04), Konfliktfenster und
Versionswiederherstellung während des Einfrierens (N2-03), gleichzeitige Paarläufe auf dem Hauptgerät (B2-09),
überschneidende Nutzer-Setups und Ad-hoc-Abgleiche (B2-17), Entfernen verwalteter Setups (B2-16 Punkt 7),
bestehender PostToolUse-Job-Hook (B2-14).

## 5. Prüfung (c): Datenverlust-, Sicherheits- und Nebenläufigkeitsrisiken

- Datenverlust: falsche Konflikte und zurückgeholte Löschungen aus Runde 1 sind durch das Hauptgerät beseitigt.
  Verbleibend: Lauf in einen bestätigt eingefrorenen Ordner bei ungeklärter Markenreihenfolge (B2-01);
  Konflikte zusammengeführter Fassungen nicht lösbar (B2-02).
- Sicherheit: Abschalten der Agenten-Hooks über die Projektsicht (B2-03); fremde Schreiber in der Freigabe eines
  Mitglieds fälschen Anfragen und schreiben in `.git/hooks` (B2-04); Lesebereich (B2-11); Host-Einstellungen
  im Abgleich (N2-02).
- Nebenläufigkeit: Marke/Sperre (B2-01), Takt in der Hauptschleife (B2-05), unbegrenztes Warten (B2-07),
  gleichzeitige Paarläufe (B2-09), Markengründe (B2-18), fremde Sitzungen und Stop-Hook (B2-15).

## 6. Prüfung (d): Meilensteine M1–M12 und Vertrag D

- Genaue Dateien: M1, M2, M3, M7, M8, M9, M12 vollständig benannt. Lücken in M4, M5, M6, M10, M11 (B2-16 Punkte
  6–10) und für die Stellen aus B2-05, B2-06.
- Prüfbare Ergebnisse: für jeden Meilenstein vorhanden; fehlende Einzelfälle in B2-16 Punkte 1–5 sowie die
  Suite-Fälle aus B2-01 bis B2-04, B2-10, B2-14.
- Vertrag D: trägt Rolle, Mitglieder, Einfrieren, Anfragen, Cache, Sicht und Takt; fehlend siehe B2-19.

## 7. Bedingung für „approved“

B2-01 bis B2-04 sind im Plan behoben (Entscheidung, Dateien, Suite-Fall). P2-Befunde werden umgesetzt oder mit
Grund als Grenze dokumentiert.
