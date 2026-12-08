# Project Sync – Vier-Augen-Prüfung, Tor 1 (Planprüfung), Runde 3

Stand: 2026-12-08. Prüfgegenstand: `plan.md` (Fassung 3, 636 Zeilen), `auftrag.md`, die Protokolle
`vier-augen-plan-review.md` (Runde 1) und `vier-augen-plan-review-2.md` (Runde 2) (alle in diesem Ordner),
`docs/refs/project-sync-vorbilder-2026-12-08.md`, `AGENTS.md`, `docs/oberflaechen/INDEX.md` (Zeilen 1–40), das Modul
`native/crates/engine/src/project/` (`mod.rs`, `core/mod.rs`, `os/mod.rs`, `os/shared/store.rs:1-60`,
`core/types.rs:90-170`, Liste der öffentlichen Elemente aller 14 Dateien) und die vom Plan zitierten Bestandsstellen.
Quellstand: `main` bei `9856e813` plus die ungespeicherten Änderungen laut `git status` (`docs/refs/INDEX.md` und
`native/crates/engine/src/lib.rs` geändert; `docs/plaene/2026-12-08-project-sync/`,
`docs/refs/project-sync-vorbilder-2026-12-08.md` und `native/crates/engine/src/project/` neu). `plan.md:N` = Zeile N
der Datei `plan.md`; Pfade im Code relativ zu `native/crates/`. Der Prüfer hat nur diese Datei geschrieben, keinen
Produktcode und keinen Plan geändert, nichts gebaut, nichts getestet, keinen Commit angelegt.

Verfahren: Ein Werkzeug `skill_message` gibt es in dieser Umgebung nicht; laut Auftrag wurde kein Lader der
„Arbeitsweise“ ausgeführt. Angewendete Standards: Konkretheit, Belegpflicht mit Datei:Zeile, Kennzeichnung von
Annahmen. Externe Dienste wurden nicht aufgerufen; deshalb sind die Aussagen des Plans, die auf Context7 beruhen
(`plan.md:331-335`, U21 `plan.md:488`), **nicht** geprüft. Abweichung vom Lesebereich, offen benannt: eine Suche
`grep "WalkFilter {"` lief über ganz `native/crates/` (genutzt nur für die von M5 zitierten Stellen), eine Suche
`grep "const INPUT_BYTES"` über `gui/src/app/` (einziger Treffer die zitierte Datei `sync_merge_task.rs`).

**Urteil: revisions**

Zählung: P0 = 0, P1 = 2 (B3-01, B3-02), P2 = 17 (B3-03 bis B3-17, N3-01, N3-02).

## 1. Stand der Befunde aus Runde 2

| Befund | Stand | Grund und Beleg |
|---|---|---|
| B2-01 Marke/Sperre, Fehlerart | behoben | `plan.md:266-283`: Prüfung nach `try_lock`, `io::Error::other(FrozenPair)`, `acquire_ignoring_freeze_wait`, `Outcome.frozen`. Am Code geprüft: `acquire_wait` wiederholt nur bei `WouldBlock` (`transfer/src/bisync/os/shared/pair_lock.rs:66-69`), eine Ablehnung der Art `Other` kehrt also sofort zurück; der Lauf hält die Sperre von `orchestration.rs:194` bis zum Ende von `run_at_inner` (`:173`), „ein Lauf, der sie vorher nahm, wird abgewartet“ trifft zu. Suite-Fall in M4 (`plan.md:628`). Folgebefunde: B3-03 (Klassifikation), B3-09 (Kennung der Marke), N3-02. |
| B2-02 zusammengeführte Fassung, `both`, `keep` | teilweise | Signaturregel „nur die verlierende Seite“ (`plan.md:375-383`) beseitigt die Schleife; `this`/`other`/`both` mit `device` festgelegt (`plan.md:362-371`). `both` ist am Code falsch festgelegt („ohne Inhalt“, `plan.md:370-371`) → B3-01 (P1). |
| B2-03 Maskenschutz Projektsicht | behoben | `plan.md:172-178`. `mask_layer_guard::guard` (`cli/src/cli/mcp/mask_layer_guard.rs:48-51`) ist die eine Entscheidung für alle Aufrufe (`file_tools.rs:57,96,110,240,257`, `file_write.rs:26,55`, `patch_tool.rs:90`, `replace_tool.rs:286`, `replace_tool_journal.rs:93`, `transfer_tools.rs:56-57`, `root_tool.rs:32`, `grep_tool.rs:149`, `search_tool.rs:116`); `local_path` deckt damit Lesen und Schreiben. Matrix `plan.md:567`, Suite-Fall M3 `plan.md:627`. Folgebefund für den Weg über den Abgleich: B3-15. |
| B2-04 Schreibrecht, gefälschte Anfragen | behoben | Nur Direktkontakte (`plan.md:102-106`), signierte Dateien mit Folgenummer (`plan.md:117-126`), Warnung zu weiteren Schreibern (`plan.md:429-437`), Suite-Fälle M4. Schlüsselpaar geprüft: `ShareIdentity.public_key` = Knoten-ID = öffentlicher iroh-Schlüssel (`engine/src/share/core/identity.rs:353-354`), `DirectContact.remote_public_key` wird mit `identity.public_key` belegt (`engine/src/share/core/direct_reciprocal.rs:310`, `:336`), `verify_iroh_signature` parst genau diese Form (`engine/src/share/core/crypto.rs:184-197`). Folgebefund: B3-08. |
| B2-05 Takt in der Hauptschleife | behoben | Eigener Faden `project_tick.rs` (`plan.md:449-451`). Folgebefund (Takt blockiert sich selbst, Pause): B3-06. |
| B2-06 Lesen nach der Sperre | behoben | Zustand vor dem Lauf im Job-Faden plus Marke plus Bestätigung durch den Takt (`plan.md:290-296`). Folgebefund zur Begründung des unbestätigten Zustands: B3-02. |
| B2-07 Warten ohne Grenze | behoben | `start` wartet höchstens 120 s (Hauptgerät) bzw. 60 s (Mitglied) (`plan.md:284-298`). Das Warten des Takts auf einen Halter hat keine Grenze → B3-06. |
| B2-08 Hauptgerät einziger Knoten | behoben | `dissolve` und dokumentierte Grenze (`plan.md:143-151`). |
| B2-09 gleichzeitige Paarläufe | teilweise | Projektsperre (`plan.md:343-349`). Die genannte Wartezeit „`lock_wait` des Setups“ gibt es nicht, und Konfliktlösung, Zusammenführung, Versionswiederherstellung und Vorschau nehmen die Projektsperre nicht → B3-05. |
| B2-10 Ebenenfolge, Statusliste | behoben | `plan.md:237-252`; Suite-Fall `src/gen/build/` in M1 (`plan.md:625`). |
| B2-11 Lesebereich | behoben | Leserliste mit Hinweis (`plan.md:438-443`). |
| B2-12 Fundort `member.json` | behoben | `member_folder` als Argument, sonst Suche mit Fundliste (`plan.md:134-139`). |
| B2-13 Ursprung, Kosten, Erreichbarkeit | behoben | Je Befehl festgelegt (`plan.md:160-171`), 3 s / 30 s (`plan.md:185-186`). Ursprung geprüft: `cli/src/cli/mod.rs:458-459`, `:483-484`, `cli/src/cli/mcp/transfer_tools.rs:52-54`. |
| B2-14 Hook-Ablauf | behoben | Ablauf Stop → PostToolUse → PreToolUse vor dem Frühausgang (`plan.md:318-335`), passend zu `cli/src/cli/hook.rs:70-72`, `:79-80`, `:105-120`. Offene Einzelheiten: B3-11, B3-12. Codex-PostToolUse aus Context7 nicht geprüft (externer Dienst). |
| B2-15 fremde Sitzungen | behoben | Beteiligte Sitzungen, Zähler und `wait` je `session_id` (`plan.md:390-405`); bestehende Typen halten die Sitzungen je Auftrag (`engine/src/project/core/types.rs:96-107`, `:137-152`). Lücken (se-Schreibwerkzeuge, Projektzuordnung): B3-12. |
| B2-16 Abnahmesignale und Dateien | behoben | Punkte 1–10 stehen in D: Fall B-01, `SubagentStop`, Cache ohne Leser, abweichende Geräte-ID, Verknüpfung, offene `.data`, `sync_core.rs:225`, Entfernen-Weg `persistence.rs:289`, `project/mod.rs`, Entfernen von `JoinRequest`/`MEMBERS_DIR`/`write_join_request`/`read_join_requests`, `catalog.rs`, Suite-Einstieg, volle Pfade (`plan.md:625-635`). Ausnahme: der in `plan.md:289` angekündigte „Suite-Fall in M4“ fehlt in M4 → B3-02. |
| B2-17 Grenze, unbestätigt | behoben | `plan.md:286-287`, `:301-305`. |
| B2-18 Gründe in der Marke | behoben | Eine Datei je Grund, `create_new`/`remove_file` (`plan.md:260-265`). |
| B2-19 Vertrag D | behoben | `plan.md:596-621` (Ereignisse, `StopInput`, `FrozenPair`, Ausschlussliste, `StartReport`, Übergabe als „nicht im Vertrag“). |
| B2-20 Abhängigkeit vom Dienst | behoben | `plan.md:459-462`, `:197-201`; `is_running` ist ein Herzschlag-Alter (`engine/src/daemon/os/shared/state.rs:236-243`). |
| N2-01 Verweis U1–U14 | behoben | `plan.md:93` nennt U1–U21. |
| N2-02 gerätebezogene Host-Einstellungen | behoben | `.claude/settings.local.json` eingebaut ausgeschlossen, Folge dokumentiert (`plan.md:226-228`). Folgebefund: B3-15. |
| N2-03 Konfliktfenster beim Einfrieren | behoben | Matrixzeile `plan.md:560`, Meldungstext `plan.md:280-281`. |

## 2. Neue Befunde

### P1

**B3-01 (P1) – `resolve both`: Originalinhalte fehlen, Größengrenze nicht festgelegt.**
Planabschnitt: C5 „Lösen“ (`plan.md:368-371`), U19 (`plan.md:486`), M4 (`plan.md:628` „`resolve both` legt die
Konfliktkopie an“).
Beleg: `plan.md:370-371` legt fest „`OriginalContent` mit den Signaturen des frisch aufgezeichneten Konflikts und ohne
Inhalt, wie `gui/src/app/os/shared/sync_merge_task.rs:149-167`“. Der zitierte Aufruf übergibt Inhalte
(`bytes: session.original_a.as_deref()`, `sync_merge_task.rs:159-166`), geladen über `original()`
(`sync_merge_task.rs:11-36`, Aufruf `:78-88`) mit der Grenze `INPUT_BYTES` = 16 MiB (`sync_merge_task.rs:10`, `:20-21`).
`merge_recorded_for_key` verlangt sie: `checked_original` lehnt eine Signatur ohne Inhalt ab („original
text/signature presence differs“, `transfer/src/bisync/os/shared/merge_precheck.rs:23-27`), `KeepBoth { keep_a }` nimmt
den Inhalt der behaltenen Seite und bricht ohne ihn ab („keep-both source is absent“,
`transfer/src/bisync/os/shared/merge_recorded.rs:113-120`). Android geht denselben Weg (`sync.mergeKeepBoth`,
`mobile/src/mobile/os/shared/domains/mod.rs:216`). Folge: `resolve both` scheitert bei jedem Konflikt, in dem die
Datei auf mindestens einer Seite vorhanden ist; außerdem liest der Weg beide Dateien vollständig in den Speicher, und
der Plan legt keine Größengrenze fest. Damit ist der in Runde 2 als P1 verlangte Weg für `both` (B2-02) nicht
umsetzbar festgelegt.
Verlangte Änderung: C5: `both` lädt beide Fassungen (`bisync::recorded_original_paths_for_key` und Lesen wie
`sync_merge_task.rs:78-88`) bis zu einer festgelegten Grenze (16 MiB wie `INPUT_BYTES` oder begründet anders) und lehnt
darüber mit „Datei zu groß für ‚beide behalten‘ – `this` oder `other` wählen“ ab; die ladende Datei in M4 nennen;
Suite-Fälle: `both` mit beidseitig vorhandener Datei legt die Konfliktkopie an; `both` über der Grenze → diese
Ablehnung.

**B3-02 (P1) – Unbestätigtes Einfrieren: Begründung „ohne Schreibvorgang“ falsch, Schutz unvollständig.**
Planabschnitt: C4 „Hauptgerät startet“ (`plan.md:284-289`), „Mitglied X startet“ (`plan.md:290-300`), C9
(`plan.md:452-455`), M4 (`plan.md:628`).
Beleg: `plan.md:298-300`: „Ohne Lauf des Hauptgeräts schreibt niemand in den Ordner von X …, daher ist der
unbestätigte Zustand ohne Schreibvorgang des Hauptgeräts.“ Der unbestätigte Zustand entsteht auch bei erreichbarem
Hauptgerät, wenn beim Schreiben von `frozen: true` ein Lauf des Paars bereits läuft: Der Lauf hält die Paarsperre bis
zu seinem Ende (`transfer/src/bisync/os/shared/orchestration.rs:194`, `lock` lebt bis zum Ende von `run_at_inner`,
`:173`); der Takt bestätigt erst „nach Marke und abgewartetem Halter“ (`plan.md:295-296`). Dauert der Lauf länger als
60 s, meldet `start` „Hauptgerät <Name> antwortet nicht“ (`plan.md:296-298`), während derselbe Lauf weiter in die
Arbeitsordner von X schreibt. Dasselbe gilt für einen Lauf, den der Job-Faden vor dem Lesen von `frozen: true`
begonnen hat (Zustand wird vor `bisync::run` gelesen, `plan.md:293-295`; Aufruf
`engine/src/daemon/os/shared/job.rs:217`). Der als Annahme genannte Schutz durch `apply_guard` (`plan.md:288-289`;
`ExpectedFile`, `transfer/src/bisync/os/shared/apply_guard.rs:7-20`) deckt nur Dateien, die der Agent **vor** dem
Schreibvorgang des Laufs geändert hat. Er deckt nicht: Agent liest Datei F, der Lauf ersetzt F durch die Fassung der
Gegenseite, der Agent schreibt F aus dem gelesenen alten Stand. Beim `submit` ist dann nur die Seite des Agenten
geändert, und die Fassung der Gegenseite wird ohne Konfliktmeldung überschrieben (nur über die Versionen des Setups
wiederherstellbar). Derselbe Fall gilt im 120-s-Fenster des Hauptgeräts (`plan.md:285-289`). Der in `plan.md:289`
angekündigte „Suite-Fall in M4“ steht nicht in der M4-Abnahme (`plan.md:628`).
Verlangte Änderung: (1) `plan.md:298-300` ersetzen: „unbestätigt“ heißt, ein vor dem Einfrieren begonnener Lauf kann bis
zu seinem Ende in die Arbeitsordner schreiben. (2) Solange ein Paar des Geräts unbestätigt ist, lehnen
`project_guard::check` und `hook_project::pre_tool_use` Schreiben in die betroffenen Arbeitsordner ab mit „Einfrieren
noch nicht bestätigt – `project status` abwarten, danach betroffene Dateien neu lesen“ (oder eine gleichwertige Regel
mit Begründung). (3) Das Hauptgerät schreibt nach dem Setzen der Marke sofort eine signierte Zwischenmeldung „Marke
gesetzt, Lauf <Setup> läuft noch“, damit `start` auf X die richtige Ursache nennt. (4) M4-Suite-Fälle: `start` auf X
während eines laufenden Paarlaufs → `unconfirmed` mit Ursache „Lauf läuft“; Schreiben in den Arbeitsordner bis zur
Bestätigung abgelehnt; nach Ende des Laufs bestätigt und Schreiben erlaubt.

### P2

**B3-03 (P2) – `Outcome.frozen` außerhalb der einen Laufklassifikation.**
Planabschnitt: C4 „Zuordnung der Ablehnung“ (`plan.md:275-281`), Vertrag D (`plan.md:617-618`), M4 (`plan.md:628`).
Beleg: `classify_run` ist die eine Einordnung eines Laufs für Hintergrunddienst, Desktop-Fenster und Android
(`transfer/src/syncjobs/os/shared/job_state_classify.rs:1-4`); sie kennt `canceled`/`busy`, `blocked`, `stopped` und
Fehler und liefert sonst `Success` mit Status „ok“ (`:28-70`). Ein Ergebnis, das nur `frozen` trägt, zählt dort als
`Success`. Der Plan ordnet `frozen` nur in `job.rs` `attempt` zu; der Desktop klassifiziert selbst und schreibt das
Ergebnis (`gui/src/app/os/shared/sync_manual_run.rs:113-135`, `:314-315`). Android schreibt über `attempt::record`
(`mobile/src/mobile/os/shared/domains/sync_run.rs:137-143`; Weg bis `classify_run` nicht verfolgt, Annahme).
`job_state_classify.rs` fehlt in der M4-Dateiliste.
Verlangte Änderung: `frozen` in `classify_run` einordnen (Vorschlag: `Failed` mit `FailureKind::Unreachable` und der
Meldung, oder ein eigener Status „eingefroren“ ohne Zählung als Fehlschlag, mit Begründung); `job.rs` nutzt diese
Einordnung; `transfer/src/syncjobs/os/shared/job_state_classify.rs` in M4; Suite-Fall: `classify_run` mit `frozen`
ergibt nicht `Success`.

**B3-04 (P2) – Ablehnung von Bearbeiten und Ein/Aus verwalteter Setups an der falschen Stelle.**
Planabschnitt: C3 „Schutz verwalteter Setups“ (`plan.md:210-215`), Matrix (`plan.md:562`), M4.
Beleg: `SyncJob::validate` („Validate every persisted setting before it is allowed to influence a schedule, endpoint
lookup, command, or synchronization run“, `transfer/src/syncjobs/core/validation.rs:15-25`) läuft beim Schreiben jedes
Jobs (`transfer/src/syncjobs/os/shared/persistence.rs:165-167` `write_job`, auch aus `upsert` `:273-281`) und vor
Läufen (`gui/src/app/os/shared/sync_manual_run.rs:229`, `:273`). Eine Regel „`project` gesetzt → ablehnen“ in
`validation.rs` würde `save_managed` und jeden Lauf der Projekt-Setups ablehnen; `validate(&self)` kann „Nutzer
speichert“ und „Projekt speichert“ nicht unterscheiden.
Verlangte Änderung: Ort festlegen: Prüfung im Speicherweg der Oberflächen (`upsert`, `persistence.rs:273`) durch
Vergleich mit dem gespeicherten Job (vorher oder nachher `project` gesetzt → ablehnen); `save_managed` schreibt ohne
diese Prüfung; die Funktion für Ein/Aus in CLI (`se sync enable|disable`), Desktop und Android benennen; Suite-Fall:
verwaltetes Setup läuft weiterhin im Hintergrund und über den Desktop-Weg, Bearbeiten über `upsert` abgelehnt.

**B3-05 (P2) – Projektsperre: Wartezeit ohne Grundlage, Einzeldatei-Wege außerhalb der Sperre.**
Planabschnitt: C5 „Projektsperre“ (`plan.md:343-349`).
Beleg: (1) „Warten höchstens `lock_wait` des Setups“ (`plan.md:348`): `SyncJob` hat kein solches Feld
(`transfer/src/syncjobs/core/types.rs:68-174`); `lock_wait` gehört zu `RunSettings`
(`transfer/src/bisync/core/run_types.rs:252-254`, „zero reports `Outcome::busy` at once“), `RunSettings::for_job` lässt
es auf 0 (`:259-264`). Für `submit`, `resolve` und den Takt ist damit keine Wartezeit festgelegt. (2) Konfliktlösung
(`transfer/src/bisync/os/shared/resolve.rs:111`), Zusammenführung (`merge_recorded.rs:72`), Versionswiederherstellung
und Vorschau (U11, `plan.md:478`) nehmen nur die Paarsperre; für Projekt-Paare schreiben sie weiter gleichzeitig mit
einem Lauf eines anderen Paars in den Ordner des Hauptgeräts, also genau der Fall, den die Projektsperre ausschließen
soll (`plan.md:348-349`).
Verlangte Änderung: Wartezeit je Nehmer als Zahl festlegen und das Ergebnis bei „besetzt“ (`submit` meldet je Paar
„besetzt – erneut abgeben“ oder wartet bis N s); für die Einzeldatei-Wege entweder die Projektsperre für `prj-`-Paare
(über einen Port, weil `transfer` das Projektmodul nicht kennen darf, `AGENTS.md` „native Rust architecture“) oder eine
Begründung, warum Einzeldatei-Schreiben neben einem Lauf unbedenklich ist; Matrixzeile.

**B3-06 (P2) – Projekt-Takt: blockiert sich selbst, umgeht Pause, Abbruch und Laufkennzeichen.**
Planabschnitt: C9 (`plan.md:449-462`), C4 (`plan.md:295-296`), C5 (`plan.md:350-356`).
Beleg: (1) Der eine Takt-Faden bestätigt „nach abgewartetem Halter“ ohne Höchstzeit (`plan.md:295-296`) und führt
Abgabe- und Lösungsanfragen als ganze Läufe aus (`plan.md:454-455`); währenddessen entfallen Lebenszeichen (60 s,
`plan.md:456`) und das 5-s-Lesen der Mitgliedszustände; Mitglieder melden nach 3 min „ohne Lebenszeichen“
(`plan.md:461-462`), andere Mitglieder erhalten keine Bestätigung binnen 60 s. (2) Die Hauptschleife startet Läufe nur
bei `sync_enabled && permit_mutation` (`engine/src/daemon/os/shared/run_loop.rs:147-152`, `:274-276`;
`permit_mutation` = „Jobs may run (no pause; every control was readable)“, `state.rs:151-152`) und bricht Läufe beim
Abschalten ab (`cancel_and_join`, `run_loop.rs:142-144`, `:149-151`); für den Takt-Faden ist beides nicht festgelegt.
(3) Läufe außerhalb des `JobSupervisor` (Takt; `submit` auf dem Hauptgerät über „eine Variante von
`daemon::job::run_for`“, `plan.md:351-352`, ausgeführt im aufrufenden Prozess): `run_for` lässt einen zweiten Lauf mit
Läufer `Daemon` zu (`engine/src/daemon/os/shared/job.rs:31-38`) und überschreibt dessen `RunMark`; `apply_attempt`
löscht die Marke nur bei gleichem Läufer und Startzeitpunkt (`transfer/src/syncjobs/os/shared/job_state_policy.rs:36-42`).
Die Oberflächen zeigen den Job dann als nicht laufend, während ein Lauf schreibt.
Verlangte Änderung: Lebenszeichen und Zustandslesen unabhängig von laufenden Abgleichen (eigener Zeitgeber oder
Abgleiche in eigenem Faden); Höchstzeit für das Warten auf einen Halter, danach Bestätigung im nächsten Durchgang;
Takt-Läufe nur bei `sync_enabled && permit_mutation` und mit Abbruch beim Anhalten des Dienstes (oder Begründung, warum
eine Abgabe wie ein manueller Lauf gilt); Prozess und Läuferkennung der `submit`-Läufe festlegen (`Runner::Cli` oder
neuer Wert, `transfer/src/syncjobs/os/shared/job_state.rs:310-322`); Matrixzeile „Pause und Laufzustand“; Suite-Fall:
pausierter Dienst führt keine Abgabe aus (oder dokumentierte Ausnahme).

**B3-07 (P2) – Serveranweisungen: kein Platz für `project`.**
Planabschnitt: C7 (`plan.md:412-415`), M6 (`plan.md:630` „Serveranweisungen nennen `project`“).
Beleg: `cli/src/cli/mcp/catalog.rs:15-16` („Claude Code shows at most 2 048“); die Tests verlangen
`INSTRUCTIONS.len() <= 2_048` (`cli/src/cli/mcp/catalog_tests.rs:51`) und `< 2_048` (`:321`). Eigene Auswertung des
Literals ab `catalog.rs:17` (Python, Zeilenfortsetzungen entfernt): rund 2 039 Byte; der Wert ist nicht durch den
Test bestätigt. Ein Satz zu `project` passt ohne Kürzung nicht.
Verlangte Änderung: festlegen, welcher Text in `INSTRUCTIONS` gekürzt wird, oder dass die Projektanleitung nur in der
Werkzeugbeschreibung von `project` und in `SKILL.md` steht und `INSTRUCTIONS` nur das Wort `project` in der
Werkzeugliste ergänzt; M6-Abnahme entsprechend.

**B3-08 (P2) – Signierte Projektdateien: Bereichskennung, Dateiart, Folgenummern, `project.json`.**
Planabschnitt: C1 „Signierte Projektdateien“ (`plan.md:117-126`), „Auflösen“ (`plan.md:143-146`), C8
(`plan.md:426-446`).
Beleg: (1) Bestehende Signaturen mit demselben Schlüssel stellen eine Bereichskennung voran
(`smart-explorer/direct/tracked-v1`, `engine/src/share/core/direct_transcript.rs:9`;
`smart-explorer/lan-advisory/v2\0`, `engine/src/share/core/lan_privacy.rs:156`); der Plan signiert die kanonische
JSON-Form ohne Kennung und ohne Dateiart. Ein anderer Schreiber in der Freigabe von X kann eine gültig signierte
Datei einer Art an den Ort einer anderen Art legen (`member.json` an `state/<X>.json`); ob die Folgenummernprüfung das
abfängt, hängt von nicht festgelegten Zählerständen ab. (2) Wo X seine eigene Folgenummer dauerhaft hält und was nach
Verlust von `<id>.work.json` oder nach `remove_member` und erneutem `add_member` gilt, ist nicht festgelegt; ein
zurückgesetzter Zähler würde jede weitere Anfrage als Wiederholung verwerfen (`plan.md:123-125`). (3) `project.json`
steht nicht in der Liste der signierten Dateien (`plan.md:117-120`), obwohl Mitglieder danach handeln (`dissolved` →
Geräteteil löschen, `plan.md:144-145`; Arbeitsordner und Regeln); C8 prüft weitere Schreiber nur für die Freigabe
des Mitglieds (`plan.md:429-437`), nicht für den Ordner des Hauptgeräts.
Verlangte Änderung: signierte Form = Kennung `smart-explorer/project-file/v1\0` + Dateiart + Empfänger-Geräte-ID +
kanonisches JSON; Regel für Folgenummern (streng steigend aus `issued_ms`, oder Rücksetzen bei `add_member` mit
Statuseintrag); `project.json` vom Hauptgerät signiert und vom Mitglied geprüft; C8-Schreiberprüfung auch für den
Ordner des Hauptgeräts; Suite-Fall: Datei einer Art am Ort einer anderen Art → verworfen.

**B3-09 (P2) – Kennung der Marke (`lock_id`) nicht hergeleitet.**
Planabschnitt: C4 „Einfrier-Marken“ (`plan.md:260-271`).
Beleg: Die Marke heißt `<lock_id>.<grund>`; der Lauf sperrt `pair_lock_id(a, root_a, b, root_b)` aus
`state_identity()` beider Backends (`transfer/src/bisync/os/shared/pair_lock.rs:94-106`), für Share-Orte aus
Beziehungsart, Beziehung und Knoten-ID (`engine/src/share/core/backend.rs:123-127`). Der Plan sagt nicht, wie das
Projektmodul diese Kennung bildet. Ändert sich eine Backend-Identität, nimmt der Lauf die bisherigen Kennungen mit
`PairLock::acquire` dazu (`transfer/src/bisync/os/shared/backend_identity_migration.rs:86-92`); trifft er dort eine
Marke, endet er als Fehler „Backend-Identität“ (`orchestration.rs:207-216`), nicht als `frozen`.
Verlangte Änderung: festlegen: das Projektmodul löst beide Seiten wie der Lauf auf (`connect::resolve_endpoint`,
`engine/src/daemon/os/shared/job.rs:152-179`) und bildet `pair_lock_id`; der Takt bildet sie in jedem Durchgang neu
und setzt die Marke unter einer geänderten Kennung nach; `FrozenPair` aus der Identitätsmigration wird ebenfalls als
`frozen` gemeldet; Test mit zwei lokalen Ordnern: Kennung des Projektmoduls gleich Kennung des Laufs.

**B3-10 (P2) – Sicherheitsstopps in `submit` nicht behandelt.**
Planabschnitt: C3 (`plan.md:204-209`), C5 „Rückgabe“ (`plan.md:359-361`).
Beleg: Projekt-Setups sind gewöhnliche Setups; deren Vorgaben enthalten den Massenlösch-Stopp (`max_delete_pct: 50`,
`max_delete_min: 25`, `transfer/src/syncjobs/core/types.rs:223-225`); ein Lauf hält außerdem bei erkanntem
Laufwerkswechsel an (`replicas.blocked`, `orchestration.rs:223-226`). Beides wird `Blocked` und wartet auf Bestätigung
(`job_state_classify.rs:31-44`). `SubmitReport` hat dafür kein Feld; das Werkzeug `project` bietet keine Bestätigung;
C3 lehnt Bearbeiten verwalteter Setups ab, ohne die Bestätigung eines Stopps zu regeln.
Verlangte Änderung: `SubmitReport` nennt je Paar einen Stopp mit Meldung; Bestätigungsweg festlegen (Aktion von
`project` oder Bestätigung im Fenster „Sync-Setups“, ausdrücklich erlaubt für verwaltete Setups); Suite-Fall: Abgabe
mit Löschung über der Grenze → Stopp im Bericht, nach Bestätigung übertragen.

**B3-11 (P2) – Hook-Installation: Codex-Hash und -Schlüssel, verwaltete Installation.**
Planabschnitt: C4 „Stellen Host-Hooks“ (`plan.md:327-330`), C6 „Installation“ (`plan.md:407-409`), M7 (`plan.md:631`).
Beleg: `codex_trust_hash` setzt fest `event_name: "pre_tool_use"` und `matcher: CODEX_MATCHER` = `*`
(`cli/src/cli/hook_install.rs:217-238`, `:214`); `codex_state_key` setzt fest `pre_tool_use` (`:259-261`). Für
`[[hooks.Stop]]` (ohne Matcher, Referenz Z. 240 und Z. 268) und `[[hooks.PostToolUse]]` (Matcher `apply_patch`)
brauchen beide Ereignis und Matcher als Parameter; wie Codex den Hash einer Gruppe ohne Matcher bildet, belegt die
Referenz nicht. Die verwaltete Installation (`cli/src/cli/hook_managed.rs:125-128` Claude nur `PreToolUse`; `:139-162`
Codex nur `PreToolUse` in `requirements.toml`) erwähnt der Plan nicht; dort fehlen `Stop` und die PostToolUse-Gruppe.
Verlangte Änderung: Hash- und Schlüsselbildung mit Ereignis und Matcher festlegen und die Hashbildung für eine Gruppe
ohne Matcher am Codex-Quelltext belegen (oder als offene Annahme mit Suite-Fall „Codex führt die Gruppe nach
Vertrauen aus“); Entscheidung, ob `hook_managed.rs` `Stop` und die PostToolUse-Gruppe erhält (dann Datei in M7),
sonst dokumentierte Grenze.

**B3-12 (P2) – Projektprüfung im Hook: Fehlerverhalten, Werkzeugliste, Beteiligung, Codex-Ausgabe.**
Planabschnitt: C4 „Stellen Host-Hooks“ (`plan.md:318-330`), C6 „Beteiligte Sitzungen“ (`plan.md:390-395`), C6 Fehler
(`plan.md:406`), M7.
Beleg: (1) Der Claude-Handler (`cli/src/cli/hook_install.rs:113-134`) trägt `onFailure: "block"`; der Plan nimmt ihn
auch für die neue PostToolUse-Gruppe (`plan.md:328-329`). Heute kann `se hook` bei ausgeschalteter Maskensperre nicht
an einer Prüfung scheitern (`Decision::Allow` ohne Auswertung, `cli/src/cli/hook.rs:79-80`); mit der Projektprüfung vor
dem Frühausgang läuft bei jedem Werkzeugaufruf jeder Sitzung Projektcode, und ein Abbruch sperrt jedes Werkzeug. Das
Fehlerverhalten ist nur für `Stop` festgelegt (`plan.md:406`). (2) Schreibwerkzeuge laut Plan: `Write`, `Edit`,
`NotebookEdit` (`plan.md:327-329`); die bestehende Maskenprüfung behandelt zusätzlich `MultiEdit`
(`cli/src/cli/hook_policy.rs:121`), die Referenz nennt dessen Rolle offen und den Zusatz unschädlich (Referenz
Z. 185-187). (3) Beteiligung entsteht nur über `project`-Aufrufe oder Host-Schreibwerkzeuge (`plan.md:391-394`); eine
Sitzung, die über die se-Werkzeuge `write`, `edit`, `apply_patch`, `replace`, `mkdir`, `remove`, `copy` oder `move` in
Arbeitsordnern schreibt, ohne selbst `start` gerufen zu haben, wird nicht festgehalten – das ist der Hauptweg des
Features (T10 „hauptsächlich für MCP“). (4) Wie `pre_tool_use` einen `project`-Aufruf einem Projekt zuordnet (Feld im
Werkzeugschema oder Arbeitsziel des MCP-Prozesses, das der Hook nicht kennt), ist nicht festgelegt. (5) Codex erwartet
bei `Stop` und Exit 0 JSON (Referenz Z. 245); „keine Ausgabe“ (`plan.md:406`, M7 `plan.md:631`) ist für Codex nicht
belegt.
Verlangte Änderung: Der Projektteil des Hooks scheitert nie (Fehler → keine Entscheidung, Meldung auf stderr),
Suite-Fall „unlesbarer Projektzustand → Werkzeug erlaubt“; `MultiEdit` in Matcher und Prüfung; se-Schreibwerkzeuge in
Arbeitsordnern bei aktivem Auftrag machen die Sitzung beteiligt (Erkennung wie `hook_policy.rs`); das Werkzeug `project`
verlangt den Projektnamen im Aufruf (oder eine festgelegte Ableitung aus `cwd`); Codex-`Stop` gibt bei „erlaubt“ `{}`
aus, oder die Gültigkeit leerer Ausgabe wird belegt.

**B3-13 (P2) – Dateigrößenregel aus `AGENTS.md` nicht eingeplant.**
Planabschnitt: D (`plan.md:625-635`).
Beleg: `AGENTS.md` „native Rust architecture“: neue oder wesentlich bearbeitete Rust-Dateien unter 500 Zeilen und
50 KiB; in übergroße Dateien kein nennenswerter neuer Code ohne vorherige Auslagerung oder benannte Ausnahme. Stand
(`wc -l`): `engine/src/daemon/os/shared/job.rs` 499, `mobile/src/mobile/os/shared/domains/sync_run.rs` 499,
`gui/src/app/core/state.rs` 499, `gui/src/app/core/init.rs` 498, `gui/src/app/os/shared/sync_manual_run.rs` 484,
`engine/src/daemon/os/shared/run_loop.rs` 484, `gui/src/app/core/frame_keyboard.rs` 480,
`engine/src/connect/core/location.rs` 469, `cli/src/cli/mod.rs` 549 (schon übergroß). M3, M4, M8 und M9 fügen dort
Code hinzu (Projektsperre, Zustandsprüfung, `frozen`-Zuordnung, Fadenstart, Fensterzustand, Ortsvariante,
Befehlszweig), ohne Auslagerung oder Ausnahme zu nennen.
Verlangte Änderung: je Datei die neue Untermodul-Datei nennen (Vorschlag `engine/src/daemon/os/shared/job_project.rs`
für den Projektteil von `job.rs`) oder die Ausnahme mit Grund festhalten.

**B3-14 (P2) – Projektsicht auf Mitgliedern bei drei und mehr Geräten nicht festgelegt.**
Planabschnitt: C1 (`plan.md:107-116`, `:128-133`), C2 „Liste“ (`plan.md:179-186`).
Beleg: Der Geräteteil soll „Share-Orte der anderen Geräte“ halten (`plan.md:113`); der Beitritt liefert nur den Ort des
Hauptgeräts (`plan.md:128-133`). `project.json` trägt die Orte der Mitgliedsordner aus Sicht des Hauptgeräts
(`plan.md:107-108`) in der Form `share://direct/<kontakt>/…`; `<kontakt>` bezeichnet einen Kontakteintrag des Geräts,
das den Ort öffnet (`PeerOpenTarget::from_endpoint`, `engine/src/share/core/types.rs:197-200`; `DirectContact.id`,
`engine/src/share/core/direct_relation.rs:107`). Annahme (nicht bis zur Vergabe der Kennung verfolgt): die Kennung
eines Kontakteintrags ist je Gerät verschieden. Für Mitglied X ist damit nicht festgelegt, wie es den Ordner von
Mitglied Y erreicht; T2 („Immer alle verbundenen Stände“) gilt auf X dann nur für das eigene Gerät und das
Hauptgerät.
Verlangte Änderung: Regel festlegen (X liest Y nur, wenn X einen angenommenen Direktkontakt mit der Geräte-ID von Y
führt; Ort über die `member.json`-Suche wie bei `add_member` oder Angabe), sonst Y in der Rückgabe als „nicht
verbunden“ mit Grund; Grenze in Doku und Skill; Suite-Fall mit drei lokalen Ordnern.

**B3-15 (P2) – Maskensperre eines Geräts gegen gesyncte Host-Einstellungen.**
Planabschnitt: C3 (`plan.md:226-228`), Matrix (`plan.md:553-580`).
Beleg: Mit aktiver Maskenliste schützt ein Gerät `.claude/settings.json`, `.codex/config.toml` und `.codex/hooks.json`
an jedem Ort vor seinen Agenten (Beleg aus Runde 2: `engine/src/masks/os/shared/guarded.rs:29-38`,
`vier-augen-plan-review-2.md:98-100`; in dieser Runde nicht erneut gelesen, außerhalb des Lesebereichs). Der Plan
synct `.claude/settings.json` und `.codex/` (`plan.md:227-228`). Ein Agent auf einem Gerät ohne Maskenliste kann diese
Dateien in einem Arbeitsordner ändern; der Abgleich des Hauptgeräts schreibt sie in den Ordner eines Geräts mit
aktiver Maskenliste, an dessen Schutz vorbei. Dokumentiert ist nur „Projekt-Hooks wirken auf allen Geräten“, nicht die
Umgehung der Sperre.
Verlangte Änderung: Matrixzeile „Maskensperre und gesyncte Host-Einstellungen“ mit Entscheidung und Begründung:
eingebaute Ausnahme der geschützten Host-Einstellungen, oder Warnung in `status`/`add_member` plus dokumentierte
Grenze.

**B3-16 (P2) – Verwaiste verwaltete Setups und Marken ohne Ausweg.**
Planabschnitt: C3 „Schutz verwalteter Setups“ (`plan.md:210-215`), C4 „Einfrier-Marken“ (`plan.md:265`).
Beleg: Entfernen und Bearbeiten verwalteter Setups lehnt die eine Entfernfunktion bzw. der Speicherweg ab
(`plan.md:211-215`, `transfer/src/syncjobs/os/shared/persistence.rs:289`); Marken löscht nur das Projektmodul des
Hauptgeräts (`plan.md:265`). Ein unlesbarer Projekteintrag wird nur als „broken“ gemeldet
(`engine/src/project/os/shared/store.rs:7-9`). Ist `<AD>/projects/<id>.conf` unlesbar oder fehlt, gibt es keinen Weg,
die Setups `prj-…` und ihre Marken zu entfernen; eine liegengebliebene Marke `hub` friert die Paare dauerhaft ein.
Verlangte Änderung: `remove` erlaubt verwaltete Setups, deren Projekt auf diesem Gerät nicht lesbar ist (mit
Meldung), und `status` bzw. `se project` bietet „verwaiste Setups und Marken entfernen“; Suite-Fall.

**B3-17 (P2) – Abgabe eines Mitglieds: Rückgabe, Zustand und spätere Konflikte außerhalb des Normalfalls.**
Planabschnitt: C5 „Mitglied X“ (`plan.md:354-358`), „Rückgabe“ (`plan.md:359-361`), C6 (`plan.md:396`), Vertrag D
(`plan.md:598-602`).
Beleg: (1) Hat das Hauptgerät einen aktiven Auftrag (Marke `hub` auf allen Paaren, `plan.md:284`), endet der Lauf der
Abgabe von X als eingefroren; Rückgabe und Zustand legt der Plan nur für die Abgabe des Hauptgeräts fest
(„übersprungen“, `plan.md:352-353`). (2) Nach „Abgabe angenommen, Ergebnis folgt“ (`plan.md:357-358`) ist der Zustand
auf X nicht festgelegt (`WorkState` kennt `Idle`, `Active`, `Conflicts`, `engine/src/project/core/types.rs:137-152`);
bei `Active` hält der Stop-Hook die Sitzung bis zum Ergebnis fest (`plan.md:396`). (3) Konflikte aus Hintergrundläufen
des Paars (beidseitige Änderung ohne Auftrag) zeichnet nur das Hauptgerät auf; ein Weg zu `status` „offene Konflikte“
des Mitglieds (`plan.md:599-601`) ist nur für Abgabeergebnisse festgelegt.
Verlangte Änderung: Rückgabe und Zustand für (1) und (2) festlegen (Vorschlag: `submit` meldet „Hauptgerät arbeitet –
Abgabe läuft, sobald es abgibt“, Zustand mit Vermerk „abgegeben, wartet“, Stop erlaubt); das Hauptgerät schreibt nach
jedem Lauf eines Paars die offenen Konflikte signiert nach `.se-project/state/hub/<X>.json`, X setzt daraus
`Conflicts`; Suite-Fälle.

**N3-01 (P2) – Falsche Datei für `Outcome.frozen`.** M4 nennt `transfer/src/bisync/core/types.rs` (`Outcome.frozen`)
(`plan.md:628`); `Outcome` steht in `transfer/src/bisync/os/shared/orchestration.rs:16-39` (Export
`transfer/src/bisync/mod.rs:291`). Änderung: Datei korrigieren.

**N3-02 (P2) – Reichweite der Marke ungenau beschrieben.** Matrix „Marke nur für `prj-`-Paare“ (`plan.md:559`) und C4
„Nutzer-Setups … werden nicht eingefroren“ (`plan.md:302-303`). Die Marke hängt an `pair_lock_id` der beiden Wurzeln
(`pair_lock.rs:94-106`), nicht an der Job-Kennung; ein Nutzer-Setup mit denselben beiden Wurzeln hat dieselbe Kennung
und wird mit eingefroren. Änderung: beide Sätze präzisieren.

## 3. Prüfung (a): T1–T10 gegen C1–C9

| T | Entscheidung | Ergebnis | Grund |
|---|---|---|---|
| T1 | C1, C8 | erfüllt mit Befund | Ordner auf mehreren Geräten, Verbindung über Direktkontakte, Abgleich nur benannter Arbeitsordner (ohne Arbeitsordner nichts gesynct). Signaturdetails B3-08, verwaiste Setups B3-16. |
| T2 | C2 | teilweise | Vereinigung mit „gleich einmal“, transparente Sicht je Befehl, Maskenschutz. Auf Mitgliedern mit drei und mehr Geräten ist die Erreichbarkeit der übrigen Mitglieder nicht festgelegt (B3-14). |
| T3 | C3 | erfüllt mit Befund | Eingebaute Ausschlüsse, `!`-Wiedereinschluss, Vorrang der Projektregeln, Sichtbarkeit mehrdeutiger Ordner. Gesyncte Host-Einstellungen gegen Maskensperre: B3-15. |
| T4 | C4 | teilweise | Ziel und Grund Pflicht, bestätigtes Einfrieren korrekt begründet (Marke nach `try_lock`). Unbestätigte Fenster falsch begründet (B3-02, P1); Kennung der Marke B3-09. |
| T5 | C2, C9 | erfüllt mit Befund | Feste Lebensdauer, Aufräumen auch ohne Leser. Takt kann durch lange Läufe stehen (B3-06). |
| T6 | C4 | erfüllt mit Befund | MCP-Schreibstellen (U5 geprüft) und Host-Dateiwerkzeuge. `MultiEdit` und Fehlerverhalten: B3-12. |
| T7 | C5, C4 | teilweise | `submit` mit Konfliktrückgabe, Lösen `this`/`other` mit tragfähiger Signaturregel, Schreiben ohne Auftrag mit Hinweis. `both` nicht umsetzbar festgelegt (B3-01, P1); Sicherheitsstopps B3-10; Abgabe eines Mitglieds außerhalb des Normalfalls B3-17. |
| T8 | C6 | erfüllt mit Befund | Stop-Hook mit beteiligten Sitzungen, Zähler, `wait`, kein `SubagentStop`. Beteiligung über se-Schreibwerkzeuge, Projektzuordnung, Codex-Ausgabe: B3-12; Codex-Hash: B3-11. |
| T9 | C4 | erfüllt | Ein Auftrag je Projekt und Gerät, Beitritt durch zweites `start`, kein Checkout, kein Ghost-Dateisystem; Folgen dokumentiert (`plan.md:256-259`). |
| T10 | C7 | erfüllt mit Befund | Alle Oberflächen mit begründeten Ausnahmen. Serveranweisungen B3-07; einheitliche Laufeinordnung B3-03. |

## 4. Prüfung (b): Zerstörungsfreiheits-Matrix

Vorhanden und ausreichend: bisync-Walk, Host-Walk, Paarsperre (mit N3-02), Konfliktfenster/Zusammenführung/
Versionswiederherstellung während des Einfrierens, Sync-Setup-Datei und ältere Fassung, Entfernen verwalteter Setups,
Sync-Läufe parallel, überschneidende Nutzer-Setups, Ortsauflösung, CLI/MCP-Auflösung, MCP-Maskenschutz, VFS-Scheme,
Mount/Ordnerwähler, Daemon-Hauptschleife, MCP-Schreibwerkzeuge, Hooks (Ereignisse), Share-Freigaben, Projektdateien,
Dateien der Nutzer, ausgeschlossene Inhalte, Lesecache, Android, ältere se-Fassung, Plattformen.

Fehlende oder falsche Zeilen für berührtes Bestandsverhalten:
- Einheitliche Laufeinordnung `classify_run` für alle Läufer (B3-03).
- Validierung beim Laden, Speichern und vor Läufen (`SyncJob::validate`); die Zeile „Bearbeiten und Entfernen
  verwalteter Setups“ (`plan.md:562`) nennt dafür die falsche Stelle (B3-04).
- Einzeldatei-Wege (Konfliktlösung, Zusammenführung, Versionswiederherstellung, Vorschau) neben Projektläufen auf dem
  Hauptgerät (B3-05).
- Pause und Abschalten des Hintergrunddienstes sowie Laufzustand (`RunMark`) bei Läufen außerhalb des `JobSupervisor`
  (B3-06).
- Längengrenze der MCP-Serveranweisungen mit ihren Tests (B3-07).
- Sicherheitsstopps (Massenlöschung, Laufwerkswechsel) verwalteter Setups (B3-10).
- Verwaltete Hook-Installation (`hook_managed.rs`) (B3-11).
- Fehlerverhalten von `se hook` bei ausgeschalteter Maskensperre unter `onFailure: "block"` (B3-12).
- Maskensperre gegen gesyncte Host-Einstellungen (B3-15).

## 5. Prüfung (c): Datenverlust-, Sicherheits- und Nebenläufigkeitsrisiken

Prüfung der neuen Mechanismen:
- **Einfrier-Marke nach `try_lock` (C4):** korrekt. Fall 1: Lauf nimmt die Sperre nach dem Setzen der Marke → sieht sie
  und gibt frei. Fall 2: Lauf nahm die Sperre und prüfte vor dem Setzen → hält die Sperre bis zum Ende, das
  Hauptgerät wartet mit `acquire_ignoring_freeze_wait`. Marken und Sperrdateien liegen auf demselben Gerät
  (`<sync-daten>`), die Sichtbarkeit der angelegten Markendatei ist damit gegeben. Offen: Kennung (B3-09), Einordnung
  (B3-03), Reichweite (N3-02).
- **Signierte Projektdateien (C1):** Schlüsselpaar passt (siehe B2-04). Offen: Bereichskennung, Dateiart,
  Folgenummern, `project.json` (B3-08).
- **Signaturregel „nur die verlierende Seite“ (C5):** korrekt für `this` und `other`: die überschriebene Seite muss
  unverändert sein, die gewinnende darf eine zusammengeführte Fassung tragen; beide Signaturen misst das Hauptgerät
  auf demselben Weg. Bei `both` prüft `merge_recorded_for_key` selbst (`merge_recorded.rs:81-85`,
  `merge_precheck.rs:23-29`), der Weg ist aber falsch festgelegt (B3-01).
- **Projektsperre (C5):** Reihenfolge Projektsperre → Paarsperre überall, wo beide genommen werden; das Hauptgerät beim
  `start` nimmt nur die Paarsperre; die Einzeldatei-Wege nehmen nur die Paarsperre. Damit ist keine Verklemmung
  erkennbar. Offen: Wartezeit, Einzeldatei-Wege (B3-05).
- **Takt im eigenen Faden (C9):** Hauptschleife entkoppelt; der Takt selbst blockiert, umgeht Pause und Abbruch,
  verfälscht den Laufzustand (B3-06).
- **Beteiligte Sitzungen (C6):** fremde Sitzungen werden nicht mehr festgehalten; Beteiligung über se-Werkzeuge und
  Projektzuordnung offen (B3-12).
- **Hook-Ablauf (C4):** Reihenfolge stimmt mit `hook.rs:64-99` überein; Fehlerverhalten, `MultiEdit`, Codex-Hash und
  verwaltete Installation offen (B3-11, B3-12).
- **Maskenschutz über `Resolved.local_path` (C2):** schließt B2-03 für alle Werkzeugaufrufe; der Weg über den Abgleich
  bleibt offen (B3-15).

Datenverlust: stilles Überschreiben einer eingegangenen Fassung im unbestätigten Fenster (B3-02, P1); gleichzeitige
Einzeldatei-Schreibvorgänge im Ordner des Hauptgeräts (B3-05; Schutz durch `apply_guard` als Annahme des Plans).
Sicherheit: Signaturdetails (B3-08), Maskensperre gegen Abgleich (B3-15), Verfügbarkeit aller Werkzeuge bei Fehler im
Hook (B3-12 Punkt 1). Nebenläufigkeit: B3-05, B3-06, B3-09, B3-03.

## 6. Prüfung (d): Meilensteine M1–M12 und Vertrag D

- Genaue Dateien: M1, M2, M3, M5, M6, M8, M10, M11, M12 benannt. Fehlend oder falsch: M4
  `transfer/src/syncjobs/os/shared/job_state_classify.rs` (B3-03), `orchestration.rs` statt `bisync/core/types.rs`
  (N3-01), Ort der Ablehnung im Speicherweg (B3-04), ladende Datei für `both` (B3-01); M7 Entscheidung zu
  `cli/src/cli/hook_managed.rs` (B3-11); M3, M4, M8, M9 Auslagerungsdateien nach der Größenregel (B3-13). Die
  Kotlin-Dateien aus M10 liegen außerhalb des Lesebereichs und sind nicht geprüft.
- Prüfbare Abnahmesignale: für jeden Meilenstein vorhanden. Fehlende Fälle: B3-01, B3-02 (auch der in `plan.md:289`
  angekündigte Fall), B3-03, B3-04, B3-06, B3-08, B3-09, B3-10, B3-12, B3-14, B3-16, B3-17.
- Vertrag D: es fehlen die Ursache bei `unconfirmed` in `StartReport` (B3-02), Stopps in `SubmitReport` (B3-10), der
  Zustand „abgegeben, wartet“ eines Mitglieds (B3-17) und der Projektname als Pflichtfeld des MCP-Werkzeugs `project`
  (B3-12).

## 7. Bedingung für „approved“

B3-01 und B3-02 sind im Plan behoben (Entscheidung, Dateien, Suite-Fälle). Die P2-Befunde B3-03 bis B3-17, N3-01 und
N3-02 werden eingearbeitet oder als Auflagen mit Grund benannt (Auflage = vor Tor 2 umzusetzen oder als Grenze zu
dokumentieren).
