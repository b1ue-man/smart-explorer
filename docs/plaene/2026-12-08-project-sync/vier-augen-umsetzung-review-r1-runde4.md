# Project Sync – Vier-Augen-Prüfung, Tor 2 (Umsetzungsprüfung), Bereich R1, Runde 4

Urteil: approved

Offene Befunde des Bereichs R1: P0 = 0, P1 = 0, P2 = 4 (R14-N-01, R14-N-02, R14-N-03, R14-N-04). Von den 6 Befunden,
die Runde 3 in diesem Bereich offen ließ (R12-N-07, R13-B-01, R13-N-01, R13-N-02, R13-N-03, R13-N-04), sind 5 behoben
(R12-N-07, R13-N-01, R13-N-02, R13-N-03, R13-N-04); R13-B-01 ist als Abweichung A-53 dokumentiert (Bewertung in
Abschnitt 1 und R14-N-02). Defekte (`R14-B-..`) habe ich nicht gefunden.

## 0. Rahmen

- Rolle: unabhängiger Prüfer des Bereichs R1 (Engine-Kern, Projektdateien und Signaturen, Store, Cache, Sicht
  `project://`, Host-Tor und Freigabeprüfung, Mitgliedsstatus; Meilensteine M1, M2, M3), delegiert vom Hauptagenten.
  Derselbe Prüfer prüft in dieser Runde auch R3 (eigenes Protokoll `vier-augen-umsetzung-review-r3-runde4.md`).
- Arbeitsweise: Das MCP-Werkzeug `skill_message` gibt es in dieser Umgebung nicht (Werkzeugsuche nach
  `skill_message` ohne Treffer). Den Lader `adapter.mjs read` habe ich auftragsgemäß nicht ausgeführt, weil keine
  eigene Lauf-ID vorliegt.
- Kandidat: `main` bei `1d10cb500344515bbfa6abe923f89add05078a17` (lokal, nicht gepusht). Kandidat der Runde 3:
  `413c155691cf7b2df3b16dbe829353f96a85fe11`. Code-Commits dazwischen: `05cdf149`, `54ba88dc`, `0f5d7e21`, `8337dc56`;
  Dokumentation: `4c6a6992`, `d9df352f`, `1d10cb50`.
- Belege des Hauptagenten (zitiert, nicht wiederholt): `cargo check --workspace --all-targets` mit Exit 0 und 0 Fehlern
  unter Linux und für `x86_64-pc-windows-gnu` bei `0f5d7e21` und bei `1d10cb50`, `cargo check -p smart_explorer_engine
  --tests` unter Linux bei `8337dc56` (alle 2026-12-08); `python3 native/test-register.py` meldet 7356 Tests, jeder
  registriert; rustfmt auf jede geänderte Rust-Datei angewandt. Kein Test ist gelaufen (Remote-Suite
  `.github/workflows/project-sync-task.yml` nicht gelaufen, Kandidat nicht pushbar).
- Vorgehen: nur Lesen am Kandidaten (`git diff`, `git show`, `git log`, `git grep`, Dateien lesen). Zusätzlich drei
  statische Textvergleiche mit `python3 -I` (Skripte unter `/tmp/aw/t2r4/check/`, außerhalb des Repositorys): sie
  ordnen die Zeilen der geänderten Code-Dateien von `413c1556` auf `1d10cb50` zu (`difflib`) und vergleichen damit die
  Zeilenangaben in `docs/oberflaechen/project-sync.md`. Kein Build, kein Compiler, kein Test.
- Zeilenangaben gelten für `1d10cb50`. Pfade ohne Präfix liegen unter `native/crates/`.

## 1. Befunde der Runde 3

| Befund (Schwere R3) | Ergebnis | Beleg bei `1d10cb50` | Test (Zeile in `docs/tests/register.tsv`) | Bewertung |
|---|---|---|---|---|
| R12-N-07 (P2) Link-Test des Vorfilters besteht unter Windows ohne Link-Recht ohne Kernaussage | behoben (`0f5d7e21`) | `engine/src/share/core/fs_guard_gate_task_tests.rs:404` (`#[ignore = "needs the right to create directory links (Windows: SeCreateSymbolicLinkPrivilege); Suite project-sync-task"]`), `:412-414` (ohne Link `panic!`, kein stilles Bestehen mehr); Stufe `ignored` der Suite `native/test-project-sync-task.py:266-271` (Docstring nennt das Link-Recht), Funktionsjob auf `ubuntu-24.04` und `windows-2025` (`.github/workflows/project-sync-task.yml:97-102`) | `project_sync_task_host_prefilter_keeps_a_linked_work_folder` (Zeile 7282, Spalte Suite `project-sync-task`) | Behoben nach der zweiten verlangten Variante; die Regel aus `AGENTS.md` „test register“ (`#[ignore = "<need>; Suite <name>"]`, kein stilles Bestehen) ist erfüllt. `suite-zuordnung.md:470-472` zählt den Test unter den 9 ignorierten (nachgezählt: 9 `#[ignore]`-Tests mit Präfix `project_sync_task_`). Annahme, nicht geprüft: der Windows-Läufer `windows-2025` hat das Recht, Links anzulegen; dieselbe Annahme trifft `engine/src/mount/os/windows/optimization_runtime_tests.rs:240-241` („needs runner symlink privilege; no skip permitted“). |
| R13-B-01 (P2) `start` tritt während einer wartenden Abgabe einem Auftrag bei, den diese beendet | als Abweichung dokumentiert: A-53 | `docs/plaene/2026-12-08-project-sync/fortschritt.md:269-278`; `docs/oberflaechen/project-sync.md:398` (A-53), `:117` (Zeile `submit` auf dem Hauptgerät: „Während des Wartens auf die Sperre bleibt der Zustand `Active`; ein `start` in dieser Zeit tritt dem Auftrag bei, den die Abgabe danach beendet (A-53)“); Code unverändert (`engine/src/project/os/shared/submit.rs:93-102`, `Submitting` nur `:197`) | kein Test (Grenze) | Der Weg „dokumentieren“ war in Runde 3 zugelassen. Begründung trägt nur teilweise, Wirkung ist für den Ausgang `Conflicts` falsch beschrieben, die Abhilfe für Agenten ist nicht ausführbar und steht weder in der Werkzeugbeschreibung noch im Skill, die Runde 3 dafür genannt hatte: R14-N-02. Kein Datenverlust erkannt (Annahme der Runde 3 unverändert, im Crate `transfer` nicht nachgelesen). |
| R13-N-01 (P2) `begin_hub` meldet Fehler nach `Submitting` als „abgelehnt“, nennt eine unterbrochene Abgabe „läuft gerade“ | behoben (`54ba88dc`) | `engine/src/project/os/shared/submit.rs:190-202` (`begin_hub` gibt `Result<(), Stop>`; Store-Sperre `:191`, Lesen `:192`, Speichern `:198-200`, Marken `:201` → `Stop::Failed`), `:103` (`begin_hub(..)?`), `:151-155` (`Failed` → „<Fehler> – Abgabe erneut aufrufen (`project submit`)“), `:174` (`SUBMIT_LEFT_OVER` „Eine unterbrochene Abgabe liegt vor – `project status` setzt sie fort …“), `:220-223`; die Aussage „nur `begin_hub` speichert `Submitting`“ stimmt: `git grep` findet die einzige Zuweisung `submit.rs:197` | `project_sync_task_hub_submit_checks_its_order_under_the_project_lock` (`engine/src/project/os/shared/submit_flow_tests.rs:414-420` `refusal`, Aufrufe `:437`, `:441`, `:470`; Zeile 7341) | Behoben wie empfohlen. Der Test prüft, dass die drei nicht mehr passenden Zustände `Stop::Refused` sind; die Zweige `Stop::Failed` und `SUBMIT_LEFT_OVER` prüft kein Test (R14-N-04). Der Kommentar an `Stop::Failed` (`submit.rs:180`) ist seitdem zu eng (R14-N-01 c). |
| R13-N-02 (P2) `src` faltet nach Plattform, die Paare falten immer; Status und Paar vergleichen verschieden | behoben (`0f5d7e21`) | `engine/src/project/core/rules.rs:183-185` (`in_src` immer mit `to_lowercase`, Parameter `fold` entfernt), `:225-233` (`from_setup` übersetzt die Listen mit `true` wie das Paar); Aufrufer `engine/src/project/os/shared/jobs.rs:84-90`, `engine/src/project/os/shared/ambiguous.rs:59`, `:88-90` (Build-Name ohne Groß/Klein); Paar faltet weiter: `storage/src/vfs/core/core.rs:312-314` (Vorgabe `false`), überschrieben nur von Hüllen, die an `inner` weitergeben (`storage/src/vfs/core/cache.rs:344-346`, `engine/src/share/core/fs_guard_backend.rs:319-321`), und von Backends, die kein verwaltetes Paar nutzt (nachgesehen mit `git grep "fn case_sensitive_paths"`); `transfer/src/bisync/core/keys.rs:158-162`; C3-6 `docs/oberflaechen/project-sync.md:234` | `project_rules_keep_sources_named_like_build_output_inside_src` (`engine/src/project/core/rules_tests.rs:49-60`; Zeile 7180) | Behoben nach der ersten Empfehlung. Beide Szenarien der Runde 3 sind erledigt: (a) ein Linux- oder Android-Hauptgerät behandelt `Src` als `src`; (b) `status` nennt `Src/tools/bin` nicht mehr als ausgeschlossen, weil `excludes` jetzt wie das Paar faltet. Der Kommentar `rules.rs:105-107` („so the view and the sync agree“) stimmt jetzt. Reste: veralteter Modulkommentar `rules.rs:11-14` und Zeilenangabe in C3-6 (R14-N-01), Folge der Faltung für eingebaute Namen (R14-N-03), `ambiguous` ohne Test für einen Namen in anderer Schreibweise (R14-N-04). |
| R13-N-03 (P2) Laufmeldung rät bei unlesbarem Eintrag zu `project cleanup`; ohne lesbares Projekt nennt keine Oberfläche den Eintrag | behoben für Lauf und `find` (`0f5d7e21`); `list` als Grenze in A-44 genannt | `engine/src/daemon/os/shared/job_project.rs:327-344` (neuer Zweig `:329-336`: Datei vorhanden, aber unlesbar → `Skipped` mit dem Text von A-44; fehlende Datei weiter `:337-343`), `engine/src/project/os/shared/store.rs:333-336` (`has_record_file`), `:360-368` (`unreadable_entry`, aus `cleanup.rs` verschoben; Aufruf `cleanup.rs:199`), `:143-150` (`find` hängt jeden unlesbaren Eintrag an „Kein Projekt `<Name>` …“), Export `engine/src/project/mod.rs:87-89`; `list_in` (`engine/src/project/os/shared/service.rs:90-113`) zeigt weiter nur lesbare Einträge, A-44 sagt das (`fortschritt.md:200-201`, `project-sync.md:389`) | `project_sync_task_status_names_an_unreadable_project_entry_unprotected` (`engine/src/project/os/shared/cleanup_tests.rs:217-240`; Zeile 7343) | Das Szenario der Runde 3 ist erledigt: `se project status <Name>` nennt den Eintrag, die Laufmeldung rät nicht mehr zuerst zu `cleanup`, sondern nennt „Soll das Projekt bleiben, den Eintrag vor `project cleanup` reparieren“. Der Lauf ändert nur den Text, die Art bleibt `Skipped`; der Dienst schreibt ihn einmal je Übergang (`job_project.rs:267-270` `note_once`). Die Grenze `list` steht ohne Begründung in A-44 (R14-N-01 e). |
| R13-N-04 (P2) vier Ungenauigkeiten zu A-22, A-44, A-47, `cleanup` | behoben (`0f5d7e21`, `d9df352f`) | (a) „in `status` und `add_member`“: `project-sync.md:354` (A-22), `:392` (A-47), `fortschritt.md:111-112`, `:210-213`; (b) „zuerst unter ihren Aufräum-Funden (in `status` nach den übrigen Warnungen, in `se project cleanup` nach den entfernten Setups und Marken)“: `project-sync.md:389`, `fortschritt.md:196-201`, nachgeprüft an `service.rs:236-237` und `cli/src/cli/project_cli_output.rs:172-174`; (c) Zeile `cleanup` nennt Job-Zustände ohne Setup: `project-sync.md:132`; (d) Test prüft den Rat: `cleanup_tests.rs:196-200` | Zeile 7343 | Alle vier Punkte behoben. |

Zeilen des Bereichs in der Tabelle „Tor-2-Nacharbeit Runde 3“ (`fortschritt.md:392-397`): Ergebnis und Commit stimmen
für R12-N-07, R13-B-01, R13-N-01, R13-N-02, R13-N-03 und R13-N-04 mit dem Code überein. Prüfauftrag zu `8337dc56` für
diesen Bereich: `read_signed_within` (`engine/src/project/os/shared/shared_files.rs:112-118`) liefert über
`read_in_time` (`:123-145`) dieselben vier Ergebnisse wie vorher (Datei, Lesefehler als Text, „keine Antwort binnen
<n> s“, „Lesefaden ohne Ergebnis beendet“; Fehler beim Starten des Fadens „Lesefaden nicht startbar: …“), Signatur
unverändert. `read_checked` (`:275-290`) ruft `checked` (`:296-309`) mit `read_signed(..)`; `checked` bildet einen
Lesefehler wie vorher auf `Checked::Refused(<Text>)` ab und gibt sonst an `check` weiter. Beide behalten ihr Verhalten.

## 2. Neue Befunde

### Defekte

Keine (`R14-B-..` nicht vergeben).

### Hinweise

**R14-N-01 (P2) – Oberflächendokument, Fortschritt und Code-Kommentare nach den Behebungen in sechs Punkten
ungenau.**
- Planabschnitt: `AGENTS.md` „documentation hygiene“; Nachfolge von R13-N-04.
- Beleg:
  - (a) `docs/oberflaechen/project-sync.md:145` (Zeile „Läufe verwalteter Setups im Dienst“) nennt nur „Projekt fehlt →
    `Skipped` „Projekt nicht mehr auf diesem Gerät – Setup verwaist (`project cleanup`)““ mit dem Beleg
    `job_project.rs` `:329-334`. Seit `0f5d7e21` stehen dort der neue Zweig für einen unlesbaren Eintrag
    (`job_project.rs:329-336`); der Text für ein fehlendes Projekt steht in `:337-343`. Der neue Fall (`Skipped` mit dem
    Text von A-44) fehlt in der Zeile; nur A-44 (`:389`) nennt ihn.
  - (b) Zeilenangaben ohne Symbolnamen sind nicht mitgeführt worden (die Angaben mit Symbolnamen stimmen; die Aussage
    „Zeilenangaben per Skript auf `8337dc56` geprüft“ gilt nur für diese): `project-sync.md:234` (C3-6) `rules.rs`
    `:190-198` → jetzt `:186-194`; `:132` (Zeile `cleanup`) `cleanup.rs` `:266-270`, `:426` → `:258-262`, `:418`;
    `:118` (`submit` auf einem Mitglied) `submit.rs` `:351`, `:362` → `:372`, `:383`; `:27` (Verwaltetes Sync-Setup)
    `jobs.rs` `:101-107`, `:139` → `:100-106`, `:138`; `:241` (C3-13) `ambiguous.rs` `:72-75` → `:71-74`; `:16` und
    `:406` (K-5) `store.rs:198` (`save_locked`) → `:202` (Zeile 198 ist der Aufruf in `save`); `:92` `store.rs:284-285`
    → `:288-289` (`lock_within`).
  - (c) Code-Kommentare: `engine/src/project/core/rules.rs:11-14` sagt weiter „a folder named `src` (any letter case
    where the platform compares names without it)“; seit `0f5d7e21` gilt jede Schreibweise auf jeder Plattform
    (`:183-185`). `engine/src/project/os/shared/submit.rs:180` beschreibt `Stop::Failed` als „After `Submitting` was saved
    or while saving it“; seit `54ba88dc` sind auch Sperr- und Lesefehler vor dem Speichern `Failed` (`:191-192`).
  - (d) `fortschritt.md:374`: die Zeile „Eigenbefund nach Runde 3 (Mitgliedsseite von R23-B-01)“ steht auch in der
    Tabelle „Tor-2-Nacharbeit Runde 2“; `1d10cb50` hat sie dort und an `:401` eingefügt.
  - (e) A-44 (`fortschritt.md:200-201`, `project-sync.md:389`): „`project list` zeigt unlesbare Einträge nicht“ steht
    ohne Begründung. Annahme zur Begründung: `list_in` gibt `Vec<ProjectSummary>` zurück (`service.rs:90-113`); ein
    Hinweis verlangte eine Änderung der Ausgabe von CLI, MCP und Android `project.list`.
  - (f) `engine/src/daemon/os/shared/job_project.rs:333` bildet den Dateinamen mit eigenem `".conf"`, statt die Endung
    des Stores (`store.rs:25` `RECORD_SUFFIX`, privat) zu nutzen; ändert sich die Endung, nennt der Text eine falsche
    Datei.
- Fehlerszenario: Ein Agent oder Prüfer folgt der Zeile `:145` zu `job_project.rs:329-334` und liest dort den Zweig für
  unlesbare Einträge statt der Meldung „Setup verwaist“; die Angaben unter (b) zeigen jeweils Nachbarcode. Kein
  Verhalten betroffen.
- Verlangte Änderung: (a) Zeile `:145` um „Projekteintrag unlesbar → `Skipped` mit dem Text von A-44“ ergänzen, Belege
  `:329-336` und `:337-343`; (b) die genannten Angaben nachführen und das Prüfskript auch Bereiche ohne Symbolnamen
  prüfen lassen; (c) beide Kommentare berichtigen; (d) die Zeile aus der Tabelle der Runde 2 entfernen; (e) die
  Begründung in A-44 nennen; (f) Endung aus dem Store beziehen (zum Beispiel eine öffentliche Funktion
  `ProjectStore::record_file_name(id)`).

**R14-N-02 (P2) – A-53: Wirkung für den Ausgang `Conflicts` falsch, Abhilfe nicht ausführbar und nicht dort, wo
Agenten lesen; Begründung übersieht eine Sperre ohne Aufräumweg.**
- Planabschnitt: C4 „Arbeitszustände“; A-53; R13-B-01 (verlangte Änderung für den Weg „dokumentieren“: „Werkzeugbeschreibung
  und Skill raten, nach `start` den Zustand mit `status` zu lesen“).
- Beleg:
  - Wirkung: A-53 (`project-sync.md:398`, `fortschritt.md:274-276`) sagt: „ihr nächstes Schreiben in einem Arbeitsordner
    bringt den Hinweis „Project Sync: Kein Arbeitsauftrag aktiv …“; bleiben Konflikte, hält der Stop-Hook die Sitzung bis
    `project resolve`“. Die Schreibprüfung gibt den Hinweis nur in `Idle` und `Submitted`
    (`engine/src/project/core/policy.rs:199-201`); in `Conflicts` erlaubt sie ohne Hinweis (`:198`).
  - Abhilfe: „nach `start` den Zustand mit `project status` lesen, wenn eine Abgabe eines anderen Agenten läuft“.
    Während des Wartens bleibt der Zustand `Active` (`submit.rs:93-102`; `Submitting` erst `:197` unter der Sperre), und
    `status` hat kein Feld für eine wartende Abgabe (`ProjectStatus`, `service.rs:51-83`; `submit_interrupted` betrifft
    nur `Submitting`). Der beitretende Agent kann den Fall also nicht erkennen. Werkzeugbeschreibung
    (`cli/src/cli/mcp/project_tool.rs:43-52`) und Skill (`cli/src/cli/plugin/assets/SKILL.md:30-37`) sind seit
    `413c1556` unverändert und nennen den Fall nicht.
  - Begründung: „ein eigener Vermerk „Abgabe angefordert“ in der Arbeitsdatei bräuchte einen eigenen Aufräumweg für
    jedes Prozessende“. Eine Dateisperre wie die Projektsperre (`engine/src/project/os/shared/run_lock.rs:46-53`,
    `File::try_lock`) gibt das Betriebssystem mit dem Prozess frei; `service.rs:284-293` (`interrupted`) erkennt eine
    beendete Abgabe schon so. Eine Absichtssperre der wartenden Abgabe, die `start_hub` mit `try_lock` prüft, bräuchte
    keinen Aufräumweg. Die Begründung trägt deshalb nur für einen Vermerk in der Arbeitsdatei.
  - `fortschritt.md:278` „Die Sitzung der wartenden Abgabe bindet ein solcher Start nicht (R33-N-01, Vermerk −2)“: Im
    Fall von A-53 ist der Zustand `Active`; der Hook vermerkt `submit` dann mit der laufenden Nummer
    (`cli/src/cli/hook_project.rs:310`, `order_key()`), nicht mit −2. Der Satz beschreibt den Fall `Idle` aus R33-N-01.
- Fehlerszenario: Hauptgerät `Active { seq: 5 }`, ein Lauf hält die Projektsperre. Agent A ruft `project submit` und
  wartet. Agent B ruft `project start` → „Auftrag läuft bereits – beigetreten“, Vermerk 5. Die Abgabe endet mit
  Konflikten → `Conflicts` mit Konfliktnummer 5. B schreibt weiter in einen Arbeitsordner: erlaubt, ohne Hinweis
  (`policy.rs:198`), entgegen A-53. B erfährt das Ende des Auftrags erst beim Stop (Vermerk 5 = Konfliktnummer → Text
  „Offene Konflikte …“). Liest B nach dem Beitritt `status`, sieht er `Active` und nichts von der wartenden Abgabe. Kein
  Datenverlust erkannt.
- Verlangte Änderung: Entweder eine Absichtssperre der wartenden Abgabe einführen (Datei-Sperre je Projekt, die
  `submit_hub` vor dem Warten nimmt und `start_hub` mit `try_lock` prüft; belegt → Ablehnung wie in `Submitting`), oder
  A-53 berichtigen: Wirkung je Ausgang (`Idle`: Hinweis beim Schreiben; `Conflicts`: kein Hinweis, Stop-Hook hält mit
  dem Konflikttext), die nicht ausführbare Abhilfe streichen oder durch eine erkennbare ersetzen und dann in
  Werkzeugbeschreibung und Skill aufnehmen, die Begründung um die Dateisperre ergänzen oder neu begründen, den Satz in
  `fortschritt.md:278` auf den Fall `Idle` beschränken.

**R14-N-03 (P2) – Folge der Faltung für die eingebauten Ausschlüsse ist nicht genannt: `Pods` schließt auch `pods`
aus, `status` nennt solche Ordner nicht.**
- Planabschnitt: C3 „Eingebaute Ausschlüsse“, „Sichtbarkeit“; Nutzerauftrag („standardmässig ausgeschlossen … aber
  manuell eingeschlossen werden kann“); C3-6.
- Beleg: `engine/src/project/core/rules.rs:36-83` (`DEFAULT_EXCLUDES`) enthält genau fünf Einträge mit Großbuchstaben:
  `Pods` (`:49`), `.externalNativeBuild` (`:70`), `DerivedData` (`:71`), `.DS_Store` (`:79`), `Thumbs.db` (`:80`). Das
  Paar übersetzt `ignore` ohne Groß/Klein (`engine/src/daemon/os/shared/job.rs:232-233`,
  `transfer/src/bisync/core/keys.rs:158-162`), seit `0f5d7e21` auch `ProjectRules` (`rules.rs:232`). `ambiguous` meldet
  nur die fünf mehrdeutigen Build-Namen (`ambiguous.rs:89-90`). C3-6 (`project-sync.md:234`) nennt die Faltung nur für
  `src` und `Bin`. Nicht in dieser Runde eingeführt: die Paare falteten schon vorher; die Runde macht Sicht und Status
  dem Paar gleich und schreibt die Regel in C3-6.
- Fehlerszenario: Arbeitsordner `deploy` mit `deploy/k8s/pods/web.yaml` (Kubernetes-Manifeste). Auf jedem Hauptgerät
  und jeder Plattform gleicht das Paar `pods` nicht ab; `status` nennt den Ordner nicht. Die Dateien bleiben auf ihrem
  Gerät, nichts wird gelöscht; das andere Gerät hat sie erst nach der Regel `!pods`. Annahme: von den fünf gefalteten
  Formen (`pods`, `.externalnativebuild`, `deriveddata`, `.ds_store`, `thumbs.db`) ist nur `pods` ein üblicher Name für
  Quellordner.
- Verlangte Änderung: In C3 (C3-6 oder einem eigenen Punkt) nennen, dass jeder eingebaute Ausschluss ohne Groß/Klein
  gilt, mit `pods` als Folge und `!pods` als Rücknahme; alternativ `ambiguous` auch Ordner melden lassen, die ein
  eingebauter Ausschluss nur in anderer Schreibweise trifft.

**R14-N-04 (P2) – Die geänderten Zweige von R13-N-01 und R13-N-02 sind ohne Test.**
- Planabschnitt: `AGENTS.md` „test register“ (jede Behebung mit Test in der einen Suite); R13-N-01, R13-N-02.
- Beleg:
  - R13-N-01: `begin_hub` liefert `Stop::Failed` bei Fehlern von Store-Sperre, Lesen, Speichern und Entfernen der
    Marken (`submit.rs:191`, `:192`, `:198-200`, `:201`) und `SUBMIT_LEFT_OVER` bei `Submitting` unter der Sperre
    (`:223`). `git grep` nach `SUBMIT_LEFT_OVER` und „unterbrochene Abgabe liegt“ findet keinen Test;
    `submit_flow_tests.rs:417` nutzt `Stop::Failed` nur, um den Test scheitern zu lassen.
  - R13-N-02: `ambiguous.rs:89` (Build-Name ohne Groß/Klein) prüft kein Test; `engine/src/project/os/shared/ambiguous_tests.rs`
    ist seit `413c1556` unverändert und enthält keinen Ordnernamen in anderer Schreibweise.
- Fehlerszenario: Ein späterer Umbau, der `SUBMIT_LEFT_OVER` wieder zu „Ein anderer Vorgang gibt gerade ab“ macht, der
  einen Fehler von `clear_hub_marks` wieder als `Refused` ohne „– Abgabe erneut aufrufen“ meldet oder `ambiguous.rs:89`
  wieder ohne `to_lowercase` vergleicht, ließe die Suite grün. Die Registerzeilen 7341 und 7180 behaupten diese Fälle
  nicht; sie sind also ehrlich, aber die Behebungen sind unbelegt.
- Verlangte Änderung: In `submit_flow_tests.rs` einen Fall `Submitting { seq: <andere> }` unter `begin_hub` mit
  erwartetem `Stop::Refused` und Text „unterbrochene Abgabe“; einen Fall mit scheiterndem `set_work_file_locked` oder
  `clear_hub_marks` (zum Beispiel unlesbarer Markenordner wie in A-42) mit erwartetem `Stop::Failed`; in
  `ambiguous_tests.rs` einen Ordner `Bin` mit erwarteter Meldung; Registerzeilen 7341 und 7276 ergänzen.

## 3. Abweichungen des Bereichs

| Abweichung | Stand in Runde 4 | Bewertung |
|---|---|---|
| A-22 (Leser nur bei Freigaben mit dem ganzen Projektordner) | „in `status` und `add_member`“ (`project-sync.md:354`, `fortschritt.md:111-112`) | Begründung tragfähig, Wirkung genannt; Ort jetzt richtig (`check_hub` nur aus `status` und `add_member`). |
| A-44 (unlesbarer Projekteintrag) | Laufzeitsignal in `status`, `cleanup`, Lauf eines Setups und `find`; `list` ausgenommen (`project-sync.md:389`, `fortschritt.md:196-201`) | Begründung (Ordner aus kaputter Datei nicht bestimmbar) tragfähig; Wirkung für Nutzer und Agenten genannt, Reihenfolge richtig beschrieben. `list` ohne Begründung: R14-N-01 (e). |
| A-47 (Zugang der Mitglieder) | behoben, Ort „in `status` und `add_member`“ (`project-sync.md:392`, `fortschritt.md:210-213`) | Stimmt mit `share_check.rs` `member_gaps` überein (in dieser Runde unverändert). |
| A-53 (Start während einer wartenden Abgabe) | neu (`project-sync.md:398`, `:117`; `fortschritt.md:269-278`) | Begründung trägt nur gegen einen Vermerk in der Arbeitsdatei, nicht gegen eine Dateisperre; Wirkung für `Conflicts` falsch; Abhilfe nicht ausführbar und nicht in Werkzeugbeschreibung oder Skill: R14-N-02. |
| C3-6 (mehrdeutige Build-Namen) | ergänzt um die Faltung auf jeder Plattform (`project-sync.md:234`) | Aussage stimmt mit `rules.rs:183-185`, `:232` überein; Zeilenangabe `:190-198` veraltet (R14-N-01 b); Folge für eingebaute Namen fehlt (R14-N-03). |

## 4. Neue und geänderte Tests gegen ihre Registerzeile

| Test | Zeile | Prüft er, was die Zeile behauptet? |
|---|---|---|
| `project_rules_keep_sources_named_like_build_output_inside_src` | 7180 | Ja: `Src` und `native/SRC` gelten als `src` (`rules_tests.rs:53-54`), `node_modules` bleibt ausgeschlossen (`:55`), unter `.` wird `Bin` ausgeschlossen, `SRC/tools/Bin` nicht, `Web/Node_Modules` wird ausgeschlossen (`:56-59`). „wie die Paare“ ist eine Entwurfsaussage, der Test vergleicht nicht mit einem Paar. |
| `project_sync_task_status_names_an_unreadable_project_entry_unprotected` | 7343 | Ja: erster Aufräum-Fund mit „Arbeitsordner sind ungeschützt“ und „den Eintrag vor `project cleanup` reparieren“ (`cleanup_tests.rs:196-200`), Lauf `Skipped` mit dem Text des Eintrags (`:217-234`), `find("Unbekannt")` nennt ihn (`:235-239`), `cleanup` behält den Hinweis und entfernt die Setups (`:241-250`). |
| `project_sync_task_hub_submit_checks_its_order_under_the_project_lock` | 7341 | Ja für den neuen Teil: die drei Ablehnungen sind `Stop::Refused` (`submit_flow_tests.rs:414-420`, `:437`, `:441`, `:470`). `Failed` und `SUBMIT_LEFT_OVER` behauptet die Zeile nicht (R14-N-04). |
| `project_sync_task_host_prefilter_keeps_a_linked_work_folder` | 7282 | Ja: ohne Link scheitert er (`fs_guard_gate_task_tests.rs:412-414`), sonst prüft er Schreiben durch den Link, am Ziel und daneben; `#[ignore]` mit Bedarf und Suite (`:404`), Spalte Suite `project-sync-task`. |
| `project_managed_setups_follow_work_folders_members_and_rules` | 7221 | Test unverändert; `decides` (`jobs.rs:296-305`) übersetzt jetzt wie das Paar ohne Groß/Klein. Für die geprüften Pfade in Kleinbuchstaben gleichwertig; die Zeile stimmt weiter. |

## 5. Projektregeln für die geänderten Dateien

- Schichtung: `job_project.rs` (Modul `daemon` im Crate `engine`) ruft `crate::project::unreadable_entry` im selben
  Crate; `cleanup_tests.rs` ruft `crate::daemon::job_project::run_project_job_in` im selben Crate. Kein Verweis auf
  `cli` oder `gui` in den geänderten Engine-Dateien (`git grep` nach `crate::cli`, `crate::gui`, `smart_explorer_cli`,
  `smart_explorer_gui` ohne Treffer).
- `core/` ohne Plattformcode: `engine/src/project/core/rules.rs` und `rules_tests.rs` ohne `cfg(` außer `cfg(test)`,
  ohne `cfg!`, `std::os`, `windows_sys`, `winreg`, `target_os` (Suche ohne Treffer). Der Parameter `fold` ist entfallen;
  die Plattformwahl lebt nur noch in `engine/src/project/os/{windows,linux_os}.rs` für andere Aufrufer.
- `unwrap`/`expect`/`panic!`: In den Diffs der Produktionsdateien `rules.rs`, `jobs.rs`, `ambiguous.rs`, `store.rs`,
  `cleanup.rs`, `job_project.rs`, `submit.rs`, `shared_files.rs`, `project/mod.rs`, `project/os/mod.rs` keine neue
  Stelle. Neue `panic!` nur in Tests (`submit_flow_tests.rs:417-418`, `fs_guard_gate_task_tests.rs:413`).
- Größe (Zeilen / Byte): `cleanup.rs` 484 / 18 115, `submit_flow_tests.rs` 477 / 18 405, `store.rs` 444 / 16 911,
  `job_project.rs` 438 / 14 950, `fs_guard_gate_task_tests.rs` 423 / 16 338, `submit.rs` 402 / 14 813, `jobs.rs`
  321 / 12 874, `shared_files.rs` 312 / 10 400, `rules.rs` 259 / 9 416, `cleanup_tests.rs` 253 / 9 440,
  `rules_tests.rs` 156 / 5 945, `ambiguous.rs` 128 / 4 924, `project/mod.rs` 93 / 4 579, `project/os/mod.rs` 79 / 2 101 –
  alle unter 500 Zeilen und 50 KiB.
- Register: Jeder neue oder geänderte Test aus Abschnitt 4 hat genau eine Zeile (7180, 7221, 7282, 7341, 7343); dazu der
  Beleg des Hauptagenten (`test-register.py`).

## 6. Regressionen, Datenverlust, Sicherheit, Nebenläufigkeit

- Bestehende Setups und ihre gespeicherte Bedeutung: Nutzer-Setups unberührt. Verwaltete Setups `prj-…` eines
  Linux- oder Android-Hauptgeräts mit einem Arbeitsordner, dessen Pfad einen Teil `Src`/`SRC` hat, bekommen beim
  nächsten `apply` die Rücknahmen `!<name>`, `!**/<name>` statt `!**/src/**/<name>`; Build-Namen darunter werden dann
  abgeglichen (verlangt von C3). Neu einbezogene Pfade haben keinen Eintrag in der Basislinie; nach dem Ablauf neuer
  Einträge wird nichts gelöscht (Annahme wie in Runde 3, Frage 4: beidseitig vorhandene, verschiedene Fassungen enden als
  Konflikt nach `ConflictMode::FileLevel`, im Crate `transfer` nicht nachgelesen).
- Bisync-Walk und Basislinie: im Bereich keine Änderung am Crate `transfer`.
- Wiederholungen und Abbruch: Ein Fehler in `begin_hub` vor dem Speichern lässt den Zustand unverändert; danach bleibt
  `Submitting` und wird von `submit` oder `status` fortgesetzt (`submit.rs:151-155`, `service.rs:284-296`). Abbruch beim
  Warten unverändert (`with_project_lock` ohne Sperre, Zustand `Active`).
- Rechte, Sicherungen, Konfliktkopien: nicht berührt.
- Plattformen: `in_src` und die Listen falten jetzt auf Windows, Linux und Android gleich. `has_record_file` nutzt
  `Path::exists`; ist der Ordner `<AD>/projects` selbst nicht lesbar, liefert `exists` `false`, und der Lauf meldet wie
  vorher „Setup verwaist“ (unverändert gegenüber `413c1556`).
- Datenverlust: in den geänderten Pfaden nicht gefunden.
- Sicherheit: `has_record_file` und `read_record` bilden den Pfad aus `job.project` gleich (`store.rs:333-340`); kein
  neuer Pfadweg. Der Text von `find` nennt nur Dateinamen und Lesefehler der eigenen Projektliste.
- Nebenläufigkeit: Sperrreihenfolge Projektsperre → Store-Sperre unverändert (`submit.rs:98-103` → `begin_hub` `:191`;
  `finish_hub` `:247` über `update_work`). `run_project_job_in` liest den Eintrag ohne Sperre vor der Projektsperre
  (`job_project.rs:327-344`), `find` ohne Sperre. Kein Weg wartet mit gehaltener Store-Sperre auf die Projektsperre.

Beobachtung an der Grenze zu R2 (ohne Befundnummer, für den Eigner von `8337dc56`): `read_in_time`
(`shared_files.rs:123-145`) lässt einen nicht fertigen Lesefaden weiterlaufen; anders als das Öffnen
(`member_open.rs:42-49`, Anspruch je Gerät und Ort) begrenzt nichts die Zahl solcher Fäden. Hängt das Lesen der
Antwortdatei des Hauptgeräts länger als ein Takt (5 s), startet jeder weitere Durchgang einen weiteren Faden. Wie lange
ein Lesen über den Share-Client höchstens hängt, habe ich nicht nachgelesen.

## 7. Gelesene Dateien

Planung, Register, Dokumente:
- `/tmp/aw/t2r4/full_b.md` (Auftrag)
- `docs/plaene/2026-12-08-project-sync/vier-augen-umsetzung-review-r1-runde3.md` (ganz)
- `docs/plaene/2026-12-08-project-sync/fortschritt.md` (Zeilen 100-410)
- `docs/plaene/2026-12-08-project-sync/plan.md` (Zeilen 480-492; Suche nach `Submitting`)
- `docs/plaene/2026-12-08-project-sync/vier-augen-plan-review-7.md` (§7, Zeilen 551-568)
- `docs/plaene/2026-12-08-project-sync/auftrag.md` (ganz)
- `docs/plaene/2026-12-08-project-sync/suite-zuordnung.md` (Zeilen 453-477)
- `docs/oberflaechen/project-sync.md` (Zeilen 1-64, 111-162, 227-244, 289-303, 338-400 auszugsweise: 354, 389, 392,
  398; Zeilenangaben zu den geänderten Dateien per Skript geprüft)
- `docs/superpowers/plans/2026-09-25-android-apk/api.md` (Suche; §4.17 Zeilen 768-773)
- `docs/tests/register.tsv` (Diff `413c1556..1d10cb50`; Zeilen 7180, 7221, 7276, 7282, 7341, 7343)
- `docs/TODO.md` (Diff)
- `AGENTS.md` (im Kontext)

Code am Kandidaten (Diffs `413c1556..1d10cb50` und Dateien), unter `native/crates/engine/src/`:
- `project/core/rules.rs` (ganz), `project/core/rules_tests.rs` (Diff, Zeilen 30-60), `project/core/policy.rs`
  (Zeilen 180-230), `project/core/work.rs` (Zeilen 101-111)
- `project/mod.rs` (Diff), `project/os/mod.rs` (Diff), `project/os/linux_os.rs`, `project/os/windows.rs` (Köpfe)
- `project/os/shared/`: `ambiguous.rs` (ganz), `jobs.rs` (Diff, Zeilen 99-108, 137-140), `store.rs` (Diff, Zeilen 20-30,
  95-216, 278-290), `cleanup.rs` (Diff, Zeilen 258-270, 416-428, Funktionsköpfe), `cleanup_tests.rs` (Zeilen 165-253),
  `submit.rs` (Zeilen 55-280, 325-402), `submit_flow_tests.rs` (Zeilen 1-40, 410-477), `shared_files.rs` (Zeilen
  95-150, 260-312), `service.rs` (Zeilen 80-120, 236-237, 284-296), `start.rs` (Zeilen 83-130, 172-232), `run_lock.rs`
  (Suche `try_lock`), `member_open.rs` (ganz, Grenze zu R2), `member_reply.rs` (Diff, Grenze zu R2)
- `daemon/os/shared/job_project.rs` (Zeilen 225-360)
- `share/core/fs_guard_gate_task_tests.rs` (Diff, Zeilen 396-414), `share/os/windows/fs_path_adapter.rs` (Zeilen
  105-116), `share/os/linux_os/fs_path_adapter.rs` (Zeilen 44-50), `share/core/fs_guard_backend.rs` (Zeilen 310-322),
  `share/core/tests.rs` (Zeilen 190-202), `mount/os/windows/optimization_runtime_tests.rs` (Zeilen 236-246)

Code am Kandidaten, weitere Orte:
- `native/crates/storage/src/vfs/core/core.rs` (Zeilen 305-316), `native/crates/storage/src/vfs/core/cache.rs`
  (Zeilen 335-350)
- `native/crates/transfer/src/bisync/core/keys.rs` (Zeilen 150-165), `native/crates/transfer/src/bisync/os/shared/orchestration.rs`
  (Zeilen 84-96), `native/crates/transfer/src/syncjobs/core/validation.rs` (Zeilen 30-60)
- `native/crates/cli/src/cli/project_cli_output.rs` (Suche, Zeilen 162-196), `native/crates/cli/src/cli/mcp/project_tool.rs`
  (Suche nach `start`), `native/crates/cli/src/cli/plugin/assets/SKILL.md` (Suche), `native/crates/cli/src/cli/hook_project.rs`
  (Zeilen 292-321)
- `native/test-project-sync-task.py` (Diff, Zeilen 266-271), `.github/workflows/project-sync-task.yml` (Zeilen 1-110)
- Suchen am Kandidaten: `fn case_sensitive_paths`, Zuweisungen von `WorkState::Submitting`, Aufrufer von
  `ProjectStore::find`, „Kein Projekt“, `fold_case`, `#[ignore` vor `project_sync_task_`-Tests, „erneut aufrufen“.

Geschrieben: nur diese Datei und das Protokoll des Bereichs R3; dazu die drei Prüfskripte unter `/tmp/aw/t2r4/check/`
(außerhalb des Repositorys, Abschnitt 0).

## 8. Offene Fragen

1. Hat der Windows-Läufer `windows-2025` der Suite das Recht, Verzeichnis-Links anzulegen? Annahme ja (gleiche Annahme in
   `optimization_runtime_tests.rs:240-241`); sonst scheitert der Test aus Zeile 7282 dort, statt zu bestehen.
2. Enden beidseitig verschiedene Fassungen in Pfaden, die R13-N-02 auf Linux- und Android-Hauptgeräten neu einbezieht,
   als Konflikt statt als Überschreiben? Annahme ja (`ConflictMode::FileLevel`); im Crate `transfer` nicht nachgelesen.
3. Gibt `File::try_lock` auf Android für eine zweite Sperrdatei je Projekt dasselbe Verhalten wie für die Projektsperre?
   Davon hängt der Vorschlag in R14-N-02 ab; nicht geprüft.
4. Wie lange hängt ein Lesen über den Share-Client höchstens (Beobachtung an der Grenze zu R2, Abschnitt 6)?
