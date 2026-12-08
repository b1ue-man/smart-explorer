# Vier-Augen-Prüfung der Umsetzung (Tor 2), Runde 4 – Bereich R2

Bereich R2: Arbeitsaufträge und Abgleich. Dazu gehören:
- Anlegen, Beitreten, Mitglieder, Austritt und Aufräumen;
- Start Work mit Einfrieren und Paarmarken;
- Submit Work, Konflikte und `resolve`;
- Mitgliedsanfragen und Antworten;
- Projekt-Takt und Projektläufe im Dienst.

Meilensteine: M4, M5.

- **Datum:** 2026-12-08.
- **Kandidat:** `main` bei `1d10cb500344515bbfa6abe923f89add05078a17` (lokal, nicht gepusht). `git rev-parse HEAD` gab während der ganzen Prüfung diesen Stand aus. `git status --short` zeigte nur die unversionierten Protokolle der Runde 4 (`vier-augen-umsetzung-review-r1-runde4.md` bis `-r4-runde4.md`), keine Änderung an versionierten Dateien.
- **Kandidat der Runde 3:** `413c155691cf7b2df3b16dbe829353f96a85fe11`.
- **Geprüft:**
  - `git diff 413c1556..1d10cb50` für jede Datei des Bereichs R2, die der Auftrag nennt: `P/tick.rs`, `P/member_open.rs`, `P/member_open_tests.rs`, `P/pair_gate.rs`, `P/member_reply.rs`, `P/shared_files.rs`, `P/freeze.rs`, `P/submit.rs`, `P/tick_member_tests.rs`, `P/tick_tests.rs`, `P/submit_flow_tests.rs`, `D/project_tick_tests.rs`, `D/job_project.rs`;
  - die Commits `54ba88dc`, `0f5d7e21`, `8337dc56` (Code) und `d9df352f`, `1d10cb50` (Doku);
  - unveränderter Code, von dem ein Befund abhängt: `D/project_tick.rs` (Takt- und Lauf-Faden), `D/job_project_run.rs` (`run_locked`), `P/requests.rs` (`run_pairs`, `execute`, `runs_text`), `P/member_state.rs` (`record_seen`), `P/resolve.rs:319`, `D/embedded.rs`, `D/run_loop.rs:121`, `D/ipc_open_client.rs`, `D/ipc_host.rs` (`open_share`), `M/project.rs:61`, `mobile/.../sync_run_project.rs:41`.
- **Prüfer:** unabhängiger Prüfer, Subagent auf Modell Claude Opus 5.5 (`claude-opus-5-5`), delegierte Prüfung.
- **Arbeitsweise:**
  - Das MCP-Werkzeug `skill_message` stand in dieser Umgebung nicht zur Verfügung: Die Werkzeugsuche nach „skill_message“ und nach „+arbeitsweise skill“ fand kein Werkzeug.
  - Den Lader `adapter.mjs read` habe ich nicht ausgeführt, weil der Auftrag ihn ohne eigene Lauf-ID verbietet.
  - Grundlage sind daher nur der Auftrag `/tmp/aw/t2r4/full_a.md` und `AGENTS.md`.
- **Mittel:** nur lesende Befehle: Read, `sed`, `grep`, `cat`, `wc`, `git diff`, `git show`, `git log`, `git grep`, `git rev-parse`, `git ls-files`, dazu Python-Auswertungen über die Standardeingabe (`python3 -I -`), die nur Quelltext und Doku lesen. Keine Datei außer diesem Protokoll und dem Protokoll von R4 wurde angelegt. Nicht verwendet: `cargo`, `rustc`, Tests, Installationen, Commits, Pushes, Agenten.
- **Belege des Hauptagenten** (zitiert, nicht wiederholt):
  - `cargo check --workspace --all-targets` endete mit Exit 0 und 0 Fehlern unter Linux und für `x86_64-pc-windows-gnu` bei `0f5d7e21` und erneut bei `1d10cb50`; `cargo check -p smart_explorer_engine --tests` unter Linux bei `8337dc56` (2026-12-08);
  - `python3 native/test-register.py` meldet 7356 Tests, jeder registriert;
  - rustfmt wurde auf jede geänderte Rust-Datei angewandt.
- **Kein Test ist gelaufen.** Die entfernte Suite `.github/workflows/project-sync-task.yml` lief nicht, weil der Kandidat nicht gepusht werden kann. Jede Aussage über Verhalten stammt aus dem Lesen des Codes.
- **Kürzel:**
  - `P/` = `native/crates/engine/src/project/os/shared/`
  - `D/` = `native/crates/engine/src/daemon/os/shared/`
  - `M/` = `native/crates/mobile/src/mobile/os/shared/domains/`
  - `R nnnn` = Zeile nnnn in `docs/tests/register.tsv`
  - `PS:nnn` = Zeile nnn in `docs/oberflaechen/project-sync.md`, `FS:nnn` = Zeile nnn in `docs/plaene/2026-12-08-project-sync/fortschritt.md`
  - Zeilenangaben gelten für `1d10cb50`.

## Urteil

Urteil: revisions

Offen im Bereich R2 nach dieser Runde: P0 = 0, P1 = 1, P2 = 4.
- P1: R24-B-01.
- P2: R24-N-01, R24-N-02, R24-N-03, R24-N-04.

Begründung:
- R23-B-01 (P1) ist im beschriebenen Fehlerfall behoben: Ein nicht erreichbares Mitglied kostet einen Takt-Durchgang höchstens 3 s für das Öffnen und 3 s für das Lesen, danach 30 s nichts; aufgelöst werden nur Paare eines gültig gelesenen Mitglieds. R23-B-02 (P1), R23-N-01 und R23-N-02 sind behoben.
- **R24-B-01 (P1)** ist neu und folgt aus der Behebung von R23-B-01: Die Sperre „ein Öffnen je Gerät und Ort“ in `member_open.rs` gilt für den ganzen Prozess, nicht nur für den Takt. Fällt die Mitgliedslesung eines Laufs zeitlich mit dem Öffnen desselben Mitglieds durch den Takt zusammen, gilt das erreichbare Mitglied als „nicht lesbar – übersprungen“. Das trifft die Abgaben und Lösungen der Mitglieder im Lauf-Faden des Dienstes, die Hintergrundläufe der Projekt-Setups und auf Android jede Abgabe und jeden Lauf der App, weil dort der Dienst im App-Prozess läuft. Eine Abgabe eines erreichbaren Mitglieds endet dann zufällig als nicht abgeglichen.

## 1. Befunde der Runde 3 und von Runde 3 offen gelassene Befunde

| Befund | Ergebnis | Beleg bei `1d10cb50` | Test (Zeile in `docs/tests/register.tsv`) | Bewertung |
|---|---|---|---|---|
| R23-B-01 (P1) – Neubildung der Paarkennung öffnete je Setup das Share-Ziel; ein nicht erreichbares Mitglied hielt jeden Durchgang um Minuten auf | **behoben** im beschriebenen Fehlerfall und in der Doku; die Testforderung Nr. 5 ist nicht erfüllt (R24-N-02); die Behebung führt R24-B-01 ein; die Grenze „3 s je Mitglied“ gilt nicht für das Auflösen nach dem Lesen (R24-N-04) | Keine Neubildung mehr vor der Mitgliederschleife; `relocate_member` nur nach gültigem Lesen (`P/tick.rs:123-126` `continue` bei `Err`) und nur bei `slow \|\| active \|\| read.seen.frozen` (`:135-142`), nur für die Setups dieses Mitglieds (`:185-190`), Schreiben nur bei `relocation_due` (`:191-203`). Öffnen des Mitgliedsorts höchstens `READ_LIMIT` = 3 s (`P/pair_gate.rs:91`, `P/member_state.rs:26`) auf eigenem Faden (`P/member_open.rs:42-67`); ein noch laufendes Öffnen desselben Schlüssels antwortet sofort `STILL_OPENING` (`:47-49`); danach 30 s Überspringen (`P/pair_gate.rs:83-85`, `:120-125`). Mitgliedsseite (Eigenbefund `8337dc56`): `P/member_reply.rs:41-65` (`poll_within`), `P/tick.rs:346`, `:399-407`. Kommentare berichtigt: `P/freeze.rs:40-45`, `P/tick.rs:172-177`. | R 7356 `P/member_open_tests.rs:8` (Zeitgrenze und Schlüssel, ohne Takt); R 7357 `P/tick_member_tests.rs:15` (Mitgliedsseite); R 7346 `P/tick_tests.rs:146` (Testkörper unverändert, nur die Zeile geändert) | Fehlerfall der Runde 3 (etwa 135 s je Durchgang, Lebenszeichen alle etwa 28 min) tritt nicht mehr ein: je nicht erreichbarem Mitglied höchstens 6 s in einem von etwa sechs Durchgängen. Lebenszeichen, Anfragen und Bestätigungen anderer Mitglieder laufen weiter. Doku: A-39 (`PS:384`, `FS:178-183`), A-48 (`PS:393`, `FS:214-231`), C9-7 (`PS:327`), Zeilen „Takt auf dem Hauptgerät“ (`PS:141`) und „Takt auf einem Mitglied“ (`PS:142`) nennen 3 s Öffnen und 3 s Lesen und die Neubildung nur nach gültigem Lesen. Nicht erfüllt: Nr. 5 der geforderten Änderung, ein Takt-Test des Hauptgeräts mit einem nicht zu öffnenden Mitglied neben einem zweiten, dessen Anfrage und Bestätigung der Durchgang bearbeitet (R24-N-02). |
| R23-B-02 (P1, Grenze zu R4) – Brückentest der unterbrochenen Abgabe setzte das alte Verhalten voraus | **behoben** | `M/project_tests.rs:243-309`: der Test hält die Projektsperre (`:253`), prüft während des Wartens `phase == "active"` und `submit_interrupted == false` (`:259-261`), bricht ab (`:262-264`), prüft danach wieder `active` ohne `submit_interrupted` (`:265-267`), stellt die unterbrochene Abgabe ohne Sperrhalter her (`:269-278`) und prüft `status`, `list` und das Fortsetzen (`:279-309`). | R 7307 (Zeile nachgeführt, Suite `crates-task`) | Nr. 1 bis 3 der geforderten Änderung sind erfüllt. Einschränkung: Der Test stellt nicht sicher, dass die Abgabe beim Abbruch schon auf die Sperre wartet (R44-N-02 im Protokoll von R4). |
| R23-N-01 (P2) – `answer_waiting` schrieb in jedem Durchgang neu, ohne Nachprüfung der Quittung | **behoben** | `P/tick.rs:297-309`: unter der Speichersperre neu gelesen; beantwortet wird nur, wenn dieselbe Anfrage noch die erste offene ist und nicht schon dieselbe Antwort `waiting` mit gleichem Text steht; geschrieben über `update_reply_locked` (`:310-326`). Kommentar `:264-269` stimmt. | R 7349 `D/project_tick_tests.rs:107`: zweiter Aufruf lässt die Arbeitsdatei gleich (`:157-162`) | Die Prüfung der gleichen Arbeitsdatei deckt „nicht neu geschrieben“, weil `update_reply_locked` zuerst die Arbeitsdatei mit neuer Folgenummer speichert (Kommentar `:155-156`). Sperrreihenfolge: nur die Speichersperre, keine Projektsperre. |
| R23-N-02 (P2) – Fehler der Neubildung brach jeden Durchgang ab | **behoben** | `P/tick.rs:90-100` (Fehler beim Entfernen grundloser Marken wird Notiz), `:135-142` (Fehler von `relocate_member` wird Notiz, die Schleife läuft weiter); Notizen kommen einmal je Änderung ins Protokoll (`D/project_tick.rs:141-146`) | kein eigener Test | Wie verlangt. Ein dauerhafter Fehler bleibt eine Notiz; Anfragen und Antworten der Mitglieder laufen weiter. |

Von Runde 3 offen gelassene Befunde des Bereichs außer den vier oben: keine.

## 2. Neue Befunde

### R24-B-01 (P1) – Die Öffnungssperre je Gerät und Ort gilt für den ganzen Prozess: ein Lauf, dessen Mitgliedslesung mit dem Öffnen durch den Takt zusammenfällt, gilt als „nicht lesbar – übersprungen“

**Grundlage:**
- Plan C4 „Lauf eines Mitgliedspaars“, Schritte 1–2 (`plan.md:553-561`): kein Lauf nur bei „nicht gültig gelesen (Zeitgrenze, Übertragungsfehler, ungültige Signatur, kleinere Folgenummer, Datei fehlt …)“; ein Öffnen eines anderen Fadens ist dort kein Grund.
- Plan C5 „Mitglied X“: das Hauptgerät gleicht bei der Abgabeanfrage jedes Paar von X einmal ab.
- Plan C9 (`plan.md:948-956`): Takt-Faden und Lauf-Faden laufen nebeneinander, „damit Lebenszeichen und Zustandslesen nie hinter einem Abgleich warten“.
- Doku: `PS:141` und `PS:327` beschreiben „ein Mitglied, dessen Öffnen noch läuft, wird nicht ein zweites Mal geöffnet“ als Verhalten des Takts; `PS:269` (C4-23) nennt die Gründe für „nicht lesbar“.

**Beleg:**
1. `P/member_open.rs:19` hält die laufenden Öffnungen in einer prozessweiten Menge. `within` (`:42-67`) antwortet sofort `Err(STILL_OPENING)`, solange ein anderes Öffnen mit demselben Schlüssel läuft (`:47-49`). Der Schlüssel ist Gerät und Ort (`:36-38`). Die Sperre gilt vom Start bis zum Ende des Öffnens (`:53-58`), also auch bei einem erfolgreichen Öffnen eines erreichbaren Mitglieds.
2. `read_member` öffnet über diese Sperre (`P/pair_gate.rs:91`) und macht aus jedem Fehler `Fresh::Unreadable` (`:95`). Danach:
   - `record_seen` trägt „ungültige Projektdatei …/.se-project/state (X): Verbindungsaufbau läuft noch“ in `refused` ein (`P/member_state.rs:238-240`), das `status` zeigt;
   - mit `remember` merkt es X 30 s als nicht lesbar (`P/pair_gate.rs:120-122`);
   - es endet mit „Zustand von X nicht lesbar – übersprungen“ (`:123-125`).
3. Denselben Schlüssel öffnen im selben Prozess nebeneinander:
   - der Takt-Faden für jedes Mitglied in jedem Durchgang (`P/tick.rs:123`, alle 5 s, `D/project_tick.rs:131-163`);
   - der Lauf-Faden bei jeder Abgabe- und Lösungsanfrage eines Mitglieds: `D/project_tick.rs:267-283` → `requests::execute` → `run_pairs` (`P/requests.rs:231-236`, `:42-68`) → `run_locked` → `member_gate` vor dem Lauf (`D/job_project_run.rs:54`) und `read_member` nach dem Lauf (`:182`), je Paar;
   - die Hintergrundläufe der Projekt-Setups im Aufseher desselben Dienstes (`run_from_daemon` → `run_project_job` → `member_gate`);
   - `resolve` beim Prüfen „eingefroren“ (`P/resolve.rs:319`).
   - Auf Android läuft der Dienst samt Takt als Faden des App-Prozesses (`D/embedded.rs:1-5`, `D/run_loop.rs:121`). Dort teilen sich auch „Abgeben“ und „Konflikt lösen“ der Seite „Projekte“ (`M/project.rs:61`, `submit_as(…, Runner::Android, …)`) und jeder Android-Lauf eines Projekt-Setups (`mobile/src/mobile/os/shared/domains/sync_run_project.rs:41`) die Menge mit dem Takt.
4. Folgen eines Zusammentreffens:
   - Für das Paar: `Gate::Unreadable` → `RunKind::Unreadable` (`D/job_project_run.rs:61-65`).
   - In der Antwort: `runs_text` setzt dafür `ok = false` (`P/requests.rs:139-142`). Die Abgabeanfrage wird mit diesem Ergebnis quittiert (`:250-263`), weil `waiting` nur bei Abbruch gilt (`:103-115`).
   - Auf dem Mitglied: `follow` beendet `Submitted` mit diesem Ergebnis (`P/member_reply.rs:147-151`).
   - Im Dienst (`Runner::Daemon`, `remember` wahr, `D/job_project_run.rs:53`): Der Merker gilt danach 30 s. Jedes weitere Paar derselben Abgabe endet ohne Öffnen als „übersprungen“ (`P/pair_gate.rs:83-85`).
   - Umgekehrt merkt der Takt X für 30 s als nicht lesbar, wenn er auf das Öffnen des Laufs trifft. In dieser Zeit liest er weder Anfragen noch Bestätigungen von X.
5. Die Tests sehen das nicht: Alle Tests öffnen lokale Ordner, deren Öffnen Mikrosekunden dauert. Der einzige Test der Sperre (`P/member_open_tests.rs:22-25`) prüft `STILL_OPENING` als gewolltes Verhalten.

**Fehlerfall:**
1. **Ausgangslage.** Hauptgerät H (Windows, Dienst läuft), Mitglied X erreichbar über `share://direct/…`, Arbeitsordner `src`, `docs`, `tests`.
2. **Abgabe.** X ruft `project submit` auf. Der Takt von H liest X und reiht die Anfrage ein. Der Lauf-Faden führt sie aus: Paar `src` läuft. Während des Laufs öffnet der nächste Takt-Durchgang den Ort von X. Die Lesung nach dem Lauf von `src` (`D/job_project_run.rs:182`) fällt in dieses Öffnen und bekommt `STILL_OPENING`. Damit ist X für 30 s gemerkt. `docs` und `tests` enden ohne Öffnen als „Zustand von X nicht lesbar – übersprungen“.
3. **Ergebnis.** Ergebnis `ok: false`, Text „docs: Zustand von X nicht lesbar – übersprungen; tests: …“. Die Anfrage ist quittiert, X ist `Idle`. `project status` auf H nennt „ungültige Projektdatei …: Verbindungsaufbau läuft noch“. Ein Agent auf X hält H oder X für nicht erreichbar. Er wiederholt die Abgabe oder sucht einen Netzfehler, den es nicht gibt.
4. **Android-Hauptgerät.** „Abgeben“ in der App lässt die Paare überspringen, deren `member_gate` in ein Öffnen des Takts fällt. Der eigene Auftrag endet trotzdem (`finish_hub`, `P/submit.rs:141`, `:241-271`) mit `ok: false`.
5. **Häufigkeit (Annahme, nicht gemessen).** Ein Öffnen eines erreichbaren Share-Orts dauert mindestens die lokale IPC zum Worker, `reload_now`/`Refresh` im Worker und ein `list_dir("/")` beim Gerät (`D/ipc_host.rs:371-401`); das schätze ich auf 10 bis 300 ms. Je Öffnen eines Laufs ist die Wahrscheinlichkeit eines Zusammentreffens dann etwa (Dauer Takt-Öffnen + Dauer Lauf-Öffnen) / 5 s, also etwa 0,4 % bis 12 %. Eine Abgabe mit drei Arbeitsordnern öffnet sechsmal.
6. **Kein Datenverlust:** Übersprungene Paare schreiben nichts. Ohne Auftrag gleichen die Hintergrundläufe sie später ab.

**Einstufung P1:**
- Die Abgabe eines erreichbaren Mitglieds, Kern des Nutzerauftrags und von Plan C5, scheitert zufällig, ohne dass ein Grund aus Plan C4 Schritt 2 vorliegt.
- Die Meldungen „nicht lesbar – übersprungen“ und „ungültige Projektdatei …“ sind dann falsch, und Agenten handeln danach.
- Die Behebung von R23-B-01 hat den Fehler eingeführt.

**Geforderte Änderung:**
1. Ein Lauf darf ein laufendes Öffnen desselben Schlüssels nicht als „nicht lesbar“ werten. Eine der drei Möglichkeiten reicht:
   - nur der Takt nutzt die Sperre; Läufe öffnen wie bis `413c1556` selbst, mit eigener Zeitgrenze;
   - ein Lauf wartet höchstens `READ_LIMIT` auf das Ergebnis des laufenden Öffnens und öffnet danach selbst;
   - `STILL_OPENING` gilt nur im Takt als „übersprungen“ und setzt keinen 30-s-Merker.
2. Der Takt-Durchgang darf ein Mitglied nicht 30 s merken, nur weil ein Lauf es gerade öffnet.
3. Test: Ein Öffnen von X mit demselben Schlüssel bleibt hängen (wie `P/tick_member_tests.rs:23-29`). `requests::execute` einer Abgabeanfrage von X mit zwei Paaren gleicht dann beide ab (`ok: true`). Ebenso gilt X für den Takt nach einem gleichzeitigen Öffnen durch einen Lauf nicht 30 s als nicht lesbar.
4. `PS:141`, `PS:327` und C4-23 (`PS:269`) nennen das tatsächliche Verhalten.

### R24-N-01 (P2) – Nach einem Kennungswechsel setzt der Takt die Marke `member-<X>` unter der neuen Kennung erst im nächsten Durchgang; eine noch offene Bestätigung gibt er schon vorher

**Grundlage:** Plan C4 Schritt 3 (`plan.md:565-568`): erst Marke `member-<X>`, dann Bestätigung; A-48 (`PS:393`, `FS:214-231`).

**Beleg:**
- `read_member` gleicht die Marken von X mit `work.lock_ids` an, wie sie vor der Neubildung stehen (`P/pair_gate.rs:103-113`).
- Erst danach übernimmt `relocate_member` die neuen Kennungen (`P/tick.rs:135-142`, `:178-204`).
- Hat X für diesen Auftrag noch keine Bestätigung (`P/tick.rs:216-222`), prüft `confirm_member` im selben Durchgang die Paarsperren unter den neuen Kennungen (`:143-145`, `:224`) und antwortet `confirmed`. Ist X schon bestätigt, antwortet es nichts Neues; die fehlende Marke bleibt.
- Die Marke unter der neuen Kennung setzt erst die Lesung im nächsten Durchgang.
- Bei `413c1556` lief die Neubildung vor der Mitgliederschleife; die Marke stand im selben Durchgang.

**Fehlerfall:** X arbeitet (`Active`). Der Ort von X ist ein UNC-Pfad (A-39), und seine Paarkennung wechselt. Im Durchgang n übernimmt H die neue Kennung; ist die Bestätigung von X noch offen, bestätigt H sie unter der neuen Kennung, ohne Marke dort. Bis zum Durchgang n+1, also mindestens 5 s, gibt es auf H unter der neuen Kennung keine Marke `member-<X>`. Diese Schreiber auf H halten dann nicht an: Konfliktfenster, Versionswiederherstellung, „Datei synchronisieren“ und ein Nutzer-Setup mit denselben Wurzeln. Bei einem Share-Ort lehnt der Host von X solche Schreibanfragen selbst ab.

**Einstufung P2:** Der Fall verlangt einen Kennungswechsel während eines Auftrags von X und einen Ort ohne Host-Tor. Das Fenster dauert einen Durchgang. Die Läufe selbst prüfen X vor jedem Lauf und setzen die Marke dabei (`D/job_project_run.rs:54`).

**Geforderte Änderung:** Hat `relocate_member` Kennungen von X geändert und ist X eingefroren, die Marken von X im selben Durchgang unter den neuen Kennungen setzen, vor `confirm_member` (`align_member_marks` mit den neuen `lock_ids`). Oder A-48 nennt diese Verzögerung für die Marken `member-<X>`.

### R24-N-02 (P2) – Tests zu R23-B-01 fehlen auf der Seite des Hauptgeräts

**Beleg:**
- Nr. 5 der geforderten Änderung zu R23-B-01 verlangte einen Takt-Test des Hauptgeräts: Ein nicht zu öffnendes Mitglied verzögert einen Durchgang nicht, und derselbe Durchgang bearbeitet Anfrage und Bestätigung eines zweiten Mitglieds. Ein solcher Test fehlt. `git diff 413c1556..1d10cb50 -- P/tick_tests.rs` ändert nur die Sichtbarkeit von `publish_beat`.
- R 7346 wurde auf „eines in diesem Durchgang gültig gelesenen Mitglieds“ umgeschrieben. Der Testkörper `P/tick_tests.rs:146-201` ist aber unverändert und prüft nur den positiven Fall. Dass ein nicht gelesenes Mitglied nicht aufgelöst wird, prüft kein Test.
- Kein Test prüft, dass ein Lauf vom Öffnen des Takts unberührt bleibt (R24-B-01, geforderte Änderung Nr. 3).

**Geforderte Änderung:** Den Test aus Nr. 5 der Runde 3 ergänzen, zum Beispiel mit einem über `member_open::within` gehaltenen Schlüssel des einen Mitglieds wie in `P/tick_member_tests.rs:23-29`. Dazu den Test aus R24-B-01 Nr. 3.

### R24-N-03 (P2) – Der Verbindungsaufbau zählt jetzt in jedem Projektlauf zur 3-s-Grenze; das ist eine Verhaltensänderung, die die Doku nur für den Takt nennt

**Grundlage:**
- Plan C4 Schritt 1 (`plan.md:557-559`): „Zustand von X lesen: direkt über `open_read` des Share-Orts, Zeitgrenze 3 s“. Die neue Grenze entspricht diesem Schritt, wenn man das Öffnen des Orts zum Lesen zählt. Ein Verstoß gegen den Plan ist sie deshalb nicht.
- `AGENTS.md` „preserve existing behavior“: Eine Änderung bestehenden Verhaltens ist zu nennen.

**Beleg:** `read_member` ist der gemeinsame Weg von Takt und Läufen (`P/pair_gate.rs:71-131`). Es öffnet jetzt für alle Aufrufer höchstens 3 s (`:91`). Bei `413c1556` öffnete es ohne Grenze; begrenzt war nur das Lesen danach. Betroffen sind:
- `project submit` des Hauptgeräts über CLI, MCP, Desktop und Android;
- Anfragen der Mitglieder im Dienst;
- Hintergrundläufe;
- Desktop „Jetzt“ und Android-Läufe eines Projekt-Setups.

Die Doku nennt die Grenze des Öffnens nur für den Takt (`PS:141`, `PS:327`), die Zeile R23-B-01 der Tabelle der Runde 3 (`FS:385`) ebenfalls. C4-23 (`PS:269`) sagt „(3 s, Übertragungsfehler, …)“, ohne den Verbindungsaufbau zu nennen.

**Fehlerfall (Annahme, nicht gemessen):** Ein erreichbares Mitglied, dessen Share-Verbindung länger als 3 s zum Aufbau braucht, etwa ein erster Aufbau über ein Relay, wird in einem Lauf als „Zustand von X nicht lesbar – übersprungen“ gemeldet. Bei `413c1556` lief das Paar. Das Öffnen läuft im Hintergrund weiter (`P/member_open.rs:53-58`), ein späterer Versuch kann also gelingen; im Dienst frühestens nach 30 s (`P/pair_gate.rs:83-85`). Das sagt die Doku dem Nutzer nicht.

**Geforderte Änderung:** C4-23 nennt, dass der Verbindungsaufbau zu den 3 s zählt, mit Folge und Abhilfe („erneut abgeben, sobald `project status` das Mitglied ohne Fehler zeigt“). Oder der Lauf bekommt für das Öffnen eine eigene, längere Grenze.

### R24-N-04 (P2) – Das Auflösen der Paare eines gelesenen Mitglieds hat keine Zeitgrenze; C9-7 sagt „höchstens 3 s … und 3 s“

**Beleg:**
- `relocate_member` löst während eines Auftrags in jedem Durchgang jedes Setup des Mitglieds über `connect::resolve_endpoint` auf (`P/tick.rs:190` → `P/freeze.rs:46-61` → `jobs::lock_id`).
- Das öffnet den Share-Ort erneut, ohne Zeitgrenze und ohne die Sperre aus `member_open.rs`; bei einem nicht erreichbaren Gerät dauert es bis 45 s (`D/ipc_host.rs:376-401`).
- Nr. 3 der geforderten Änderung zu R23-B-01 („in jedem Fall höchstens 3 s je Mitglied“) gilt damit nur für das Lesen.
- A-48 nennt die 45 s und begründet „deshalb nur nach gültigem Lesen“ (`PS:393`). C9-7 (`PS:327`) sagt dagegen „je Mitglied wartet ein Durchgang höchstens 3 s auf das Öffnen seines Orts und 3 s auf das Lesen“.

**Fehlerfall:** Ein Mitglied mit zwei Arbeitsordnern geht zwischen gültigem Lesen und Auflösen vom Netz (Deckel zu). Der Durchgang hängt einmal bis etwa 90 s, mit allen Folgen aus R23-B-01 für diesen einen Durchgang. Im nächsten Durchgang scheitert das Lesen nach 3 s.

**Einstufung P2:** Der Fall braucht einen Abbruch genau zwischen Lesen und Auflösen und kostet einen Durchgang.

**Geforderte Änderung:** Das Auflösen je Setup mit derselben Grenze begrenzen und die Neubildung bei Überschreiten auf den nächsten Durchgang verschieben. Oder C9-7 nennt die Ausnahme.

## 3. Abweichungen und Doku im Bereich R2 (vom Auftrag genannt)

| Abweichung / Stelle | Begründung tragfähig? | Folge für Nutzer und Agenten genannt? | Anmerkung |
|---|---|---|---|
| A-39 (`FS:178-183`, `PS:384`) | ja | ja | „nächster Durchgang, alle 5 s; je Mitglied höchstens 3 s für das Öffnen und 3 s für das Lesen“ stimmt für den Takt. |
| A-48 (`FS:214-231`, `PS:393`) | ja | ja für die Marke `hub` | Neubildung nur für gültig gelesene Mitglieder, bei eigenem Auftrag oder arbeitendem Mitglied in jedem Durchgang, sonst im 60-s-Schritt: stimmt mit `P/tick.rs:135-142` überein. „Die Arbeitsdatei wird nur bei geänderter Kennung geschrieben“ stimmt jetzt (`:191-193`; der 60-s-Schritt schreibt sie nicht mehr). Für die Marke `member-<X>` gilt ein Durchgang mehr (R24-N-01). |
| A-52 (`FS:258-268`, `PS:397`) | ja | ja | Bedingung (2) „der Takt kann die Zustandsdatei lesen“ ist durch R24-B-01 auch dann verletzt, wenn ein Lauf X gerade öffnet; nach der Behebung von R24-B-01 stimmt sie wieder. |
| A-53 (`FS:269-279`, `PS:398`) | ja: `Submitting` vor dem Warten würde jede laufende Abgabe für `status` als unterbrochen zeigen (R12-N-01) | ja: Beitritt, Arbeit ohne Auftrag danach, Hinweis aus `policy.rs`, Stop-Hook bei Konflikten, Abhilfe | Die Annahme „kein Datenverlust“ ist als Annahme gekennzeichnet. Code: `check_hub` nimmt `Active` mit derselben Folgenummer (`P/submit.rs:210-214`). Ein `start` in dieser Zeit tritt bei. |
| C9-7 (`PS:327`) | – | ja | „höchstens 3 s … und 3 s“ gilt nicht für das Auflösen nach dem Lesen (R24-N-04). |
| Zeile „Takt auf dem Hauptgerät“ (`PS:141`) | – | ja | Inhalt stimmt. Die Sperre „nicht ein zweites Mal geöffnet“ gilt prozessweit (R24-B-01). Zeilenangaben stimmen (`tick.rs:77`, `:90-100`, `:101-119`, `:120-160`, `:161-168`, `:178`, `:208`; `member_open.rs:23`; `freeze.rs:373`, `:401`; `member_state.rs:26`; `pair_gate.rs:23`). |
| Zeile „Takt auf einem Mitglied“ (`PS:142`) | – | ja | Inhalt stimmt mit `P/tick.rs:330-352`, `:394-428` und `P/member_reply.rs:34-65` überein. Die Angabe `tick.rs:299-302` zeigt in `answer_waiting`; gemeint ist die Freigabeprüfung `:340-344` (Zeilendrift, aufgeführt in R44-N-03 im Protokoll von R4). |
| Zeilen der Tabelle „Tor-2-Nacharbeit Runde 3“ zu R23-B-01, R23-B-02, R23-N-01, R23-N-02 (`FS:385-388`) | – | – | Stimmen mit dem Code überein. Die Zeile zu R23-B-01 nennt die Wirkung der Sperre auf Läufe nicht (R24-B-01). |

## 4. Prüfung der Änderungen seit `413c1556` im Bereich R2

| Gegenstand | Beleg | Ergebnis |
|---|---|---|
| `hub_tick` | `P/tick.rs:77-170` | Reihenfolge: (1) grundlose Marken im 60-s-Schritt, Fehler als Notiz (`:90-100`); (2) Lebenszeichen (`:101-119`); (3) Mitglieder lesen, `left`, Neubildung, `confirm_member`, Anfragen einreihen (`:122-160`); (4) eigene Paare bestätigen (`:161-168`). Die eigene Bestätigung steht jetzt hinter der Schleife, damit eine im Durchgang zurückgesetzte Kennung im selben Durchgang bestätigt wird. Folge für die Marken `member-<X>`: R24-N-01. |
| `relocate_member` | `P/tick.rs:178-204` | Nur die Setups des Mitglieds (`:185-189`), Auflösen ohne Sperre (`:190`), Schreiben unter der Speichersperre nur bei `relocation_due` (`:191-203`). Keine Projektsperre. Kosten: R24-N-04. |
| `answer_waiting` | `P/tick.rs:270-328` | R23-N-01 behoben (Abschnitt 1). Nur die Speichersperre. |
| `member_tick`, `watch_heartbeat` | `P/tick.rs:330-352`, `:394-428` | `poll_within` und das Lebenszeichen öffnen und lesen je höchstens 3 s. Ein früheres Öffnen desselben Orts lässt den Durchgang nicht warten. Ein `Refused` beim Lesen der Antwort wird wie vorher in `refused` eingetragen (`P/member_reply.rs:77-84`). Eine Zeitüberschreitung wird dort nicht eingetragen. |
| `member_open` | `P/member_open.rs:1-93` | Ein Faden je Öffnen. Die Sperre wird auch bei Panik freigegeben (`Drop`, `:82-89`). Ein Öffnen nach Ablauf der Grenze läuft weiter, die Sperre verhindert ein zweites. Die Zahl der Fäden ist daher je Schlüssel auf einen begrenzt. Spawn-Fehler geben die Sperre frei, weil der Abschluss mit der Sperre verworfen wird. `unwrap_or_else(PoisonError::into_inner)` statt `unwrap`. Wirkung auf Läufe: R24-B-01. |
| `pair_gate::read_member` | `P/pair_gate.rs:71-131` | Öffnen über `open_within` (`:91`). Sonst unverändert. Wirkung: R24-B-01, R24-N-03. |
| `member_reply::poll` / `poll_within` | `P/member_reply.rs:34-89` | `poll` (für `status`, `wait_for` `:191`) öffnet und liest ohne Grenze wie vorher. `poll_within` nur im Takt. Das Lesen entspricht `answers::read_reply` (gleicher Pfad `reply_path(hub_root, own_id)`, Art `HubReply`, `P/answers.rs:137-154`). |
| `shared_files::read_in_time`, `checked` (Grenze zu R1) | `P/shared_files.rs:112-144`, `:275-308` | `read_signed_within` liefert dasselbe wie vorher (`:117`). `checked` ist der Rumpf von `read_checked`. Ort-, Signatur- und Folgenummernprüfung (`check`) sind unverändert. Vertrag zu R1 unverändert. |
| `freeze.rs` | `P/freeze.rs:40-45` | Nur der Kommentar zu `current_lock_ids`. Er stimmt: Weitere Aufrufer sind `start` (`P/start.rs:182`) und `cleanup` (`P/cleanup.rs:329`), beide nicht der Takt. |
| `submit.rs` | `P/submit.rs:87-238` | `begin_hub` liefert `Stop`: Zustand passt nicht → `Refused` ohne Änderung, Lesen/Speichern/Marken → `Failed` mit „– Abgabe erneut aufrufen“ (`:145-156`, `:190-202`). `SUBMIT_LEFT_OVER` (`:174`, `:223`) nur, wenn unter der gehaltenen Projektsperre `Submitting` mit anderer oder ohne erwartete Folgenummer steht; dann hat eine frühere Abgabe die Sperre ohne Endzustand verlassen. Die gleiche Folgenummer setzt fort (`:210-214`). Sperrreihenfolge: Projektsperre (`:98`), darin Speichersperre (`:191`). Die Sitzungsvermerke (`bind_submitting`, `SUBMITTING_ORDER`) gehören zu R3 und sind hier nicht bewertet. |
| `job_project.rs` | `D/job_project.rs:326-342` | Ein vorhandener, unlesbarer Eintrag endet `Skipped` mit dem Text aus `unreadable_entry` statt „Setup verwaist“. Im Dienst schreibt `note_once` den Text einmal in den Zustand des Setups (`:265-271`). Desktop und Android zeigen „Sync nicht gestartet: <Text>“ (A-20). Der Dateiname `"{project_id}.conf"` entspricht `RECORD_SUFFIX` (`P/store.rs:25`). Die Endung steht dort ein zweites Mal als Literal. |
| Takt-Test des Dienstes | `D/project_tick_tests.rs:151-162` | R23-N-01, Abschnitt 1. |

## 5. Neue und geänderte Tests gegen ihre Registerzeile

Jeder neue oder geänderte Test `project_sync_task_*` des Bereichs hat genau eine Zeile. Gezählt habe ich mit `grep -c -P "\t<Name>\t"` je Name; die Datei der Zeile stimmt mit dem Fundort aus `git grep` überein.

| Zeile | Test (Datei:Zeile) | Prüft der Test, was die Zeile behauptet? |
|---|---|---|
| R 7356 (neu) | `P/member_open_tests.rs:8` | ja: Zeitgrenze mit Text „keine Antwort binnen 100 ms“, Wartezeit unter 5 s, zweites Öffnen desselben Schlüssels `STILL_OPENING`, anderer Schlüssel sofort, nach dem Ende wieder möglich, Fehler des Öffnens als Antwort. Die Klammer „(Mitglied auf dem Hauptgerät, Hauptgerät auf dem Mitglied)“ prüft der Test nicht über `read_member`/`poll_within`, nur `within` allein. |
| R 7357 (neu) | `P/tick_member_tests.rs:15` | ja: bei gehaltenem Schlüssel antwortet `poll_within` `Unreadable(STILL_OPENING)`, `watch_heartbeat` liest nicht, ein ganzer `background_tick` des Mitglieds dauert unter 2 s, `hub_beat_seq` bleibt 0; danach liest das Mitglied Lebenszeichen und Antwort. Die Zeitgrenze von 3 s selbst prüft er nicht, nur das Nicht-Warten bei laufendem Öffnen. |
| R 7346 (Zeile geändert, Test unverändert) | `P/tick_tests.rs:146` | teilweise: Der positive Fall stimmt. Die neue Einschränkung „gültig gelesen“ prüft der Test nicht (R24-N-02). |
| R 7349 (geändert) | `D/project_tick_tests.rs:107` | ja (Abschnitt 1, R23-N-01) |
| R 7341 (geändert) | `P/submit_flow_tests.rs:427` | ja: Helfer `refusal` (`:413-420`) lässt den Test bei `Stop::Failed` oder Erfolg scheitern. Die drei Ablehnungen sind `Stop::Refused`. |
| R 7307 (geändert, Grenze zu R4) | `M/project_tests.rs:243` | ja, mit der Einschränkung aus R44-N-02 (Protokoll R4) |

Kein Test ist gelaufen (siehe Kopf). „ja“ heißt nur, dass die Zusicherungen im Testcode die Behauptung der Zeile abdecken.

## 6. Regressionen, Datenverlust, Sicherheit, Nebenläufigkeit

- **Bestehende Sync-Setups und ihre gespeicherte Bedeutung:** unverändert. `transfer`, `storage`, `core` und `native/src` sind seit `413c1556` unverändert (`git diff --stat` ohne Treffer dort).
- **bisync-Lauf und Basis:** unverändert. Kein geänderter Weg schreibt die Sync-Basis.
- **Wiederholungen:**
  - Ein „nicht lesbar“ aus R24-B-01 gilt im Dienst 30 s und hält in dieser Zeit alle Paare des Mitglieds an.
  - Im Takt endet ein Fehler der Neubildung nicht mehr den Durchgang (R23-N-02).
- **Abbruch:** unverändert. Der Takt hält das Beenden des Dienstes je nicht erreichbarem Mitglied höchstens 3 s plus 3 s auf, bei R24-N-04 einmal länger.
- **Rechte:** unverändert.
- **Sicherungen und Konfliktkopien:** kein geänderter Weg.
- **Datenverlust:** kein neuer Weg gefunden, der eine Datei ohne Sicherung überschreibt oder löscht.
  - R24-B-01 überspringt Paare, schreibt aber nichts.
  - R24-N-01 öffnet für einen Durchgang ein Fenster für Schreiber des Hauptgeräts in den Ordner eines arbeitenden Mitglieds mit lokalem oder UNC-Ort. Die Versionierung des Setups sichert die überschriebene Fassung (A-39).
- **Sicherheit:** keine Änderung an Signaturen, Freigaben oder Host-Tor. `checked` prüft wie `read_checked`.
- **Nebenläufigkeit, Sperrreihenfolge:** Projektsperre vor Speichersperre in `submit_hub` (`P/submit.rs:98`, `:191`) und im Lauf-Faden (`D/project_tick.rs:267-283`). Ohne Projektsperre und nur mit der Speichersperre arbeiten:
  - `relocate_member` (`P/tick.rs:194`);
  - `answer_waiting` (`:297`);
  - der 60-s-Schritt (`:92`);
  - `read_member` (`P/pair_gate.rs:99`).

  Geöffnet und gelesen wird immer vor der Speichersperre (`P/pair_gate.rs:91` vor `:99`, `P/member_reply.rs:49-65` vor `take_over` `:106`, `P/tick.rs:399-407` vor `update_work` `:420`). Die Menge in `member_open.rs` wird nur kurz und ohne andere Sperre gehalten. Keine umgekehrte Reihenfolge gefunden. Neue Wechselwirkung zwischen Fäden: R24-B-01.
- **Windows/Linux/Android:** `project/core` bekommt kein `cfg`, kein `std::os` und keine Plattform-Crate (`git diff 413c1556..1d10cb50 -- native/crates/engine/src/project/core/` ändert nur `work.rs` und `work_sessions.rs` ohne solche Zeilen). Android: R24-B-01 betrifft dort auch die App-Aktionen, weil der Dienst im App-Prozess läuft.

## 7. Projektregeln

- **Schichten:** `member_open.rs` nutzt `super::env::open_location` und `crate::vfs::BackendHandle` (Crate `storage`, tiefer). `D/job_project.rs` nutzt `crate::project::unreadable_entry` in derselben Crate `engine`. Kein Verweis nach oben.
- **`core/` frei von Plattformcode:** eingehalten (Abschnitt 6). `member_open.rs` liegt unter `os/shared` und nutzt nur `std::thread`, `std::sync`, `std::time`.
- **Kein `unwrap`/`expect`/`panic!` in Produktionspfaden:** Keine hinzugefügte Zeile einer Produktionsdatei enthält eines (geprüft je Datei über `git diff 413c1556..1d10cb50` ohne `_tests.rs`).
- **Dateigröße unter 500 Zeilen und 50 KiB:** eingehalten. Die größten geänderten Dateien des Bereichs:

  | Datei | Zeilen | Bytes |
  |---|---|---|
  | `P/submit_flow_tests.rs` | 477 | 18405 |
  | `P/tick_tests.rs` | 472 | 19389 |
  | `P/freeze.rs` | 440 | 17245 |
  | `D/job_project.rs` | 438 | 14950 |
  | `P/tick.rs` | 436 | 14892 |
  | `P/submit.rs` | 402 | 14813 |
  | `P/pair_gate.rs` | 349 | 12338 |
  | `P/shared_files.rs` | 312 | 10400 |
  | `D/project_tick_tests.rs` | 277 | 11290 |
  | `P/member_reply.rs` | 204 | 7489 |
  | `P/member_open.rs` | 93 | 3322 |
  | `P/tick_member_tests.rs` | 59 | 2638 |
  | `P/member_open_tests.rs` | 49 | 1912 |

- **Register:** Jeder neue oder geänderte Test `project_sync_task_*` des Bereichs hat genau eine Zeile (Abschnitt 5). R 7346 behauptet mehr, als der Test prüft (R24-N-02).

## 8. Offene Fragen

1. **Annahme R24-B-01 Nr. 5:** Die Dauer eines Öffnens eines erreichbaren Share-Orts ist nicht gemessen. Davon hängt die Häufigkeit ab, nicht das Auftreten.
2. **Annahme R24-N-03:** Ob ein erster Verbindungsaufbau zu einem erreichbaren Gerät regelmäßig länger als 3 s dauert, ist nicht gemessen.
3. **Annahme zur Plattform:** Auf dem Desktop läuft der Takt nur im Dienstprozess `--sync-daemon`; das Desktop-Fenster beherbergt den Dienst nicht. Grundlage: `D/embedded.rs:1-5` nennt den eingebetteten Dienst nur für Android.
4. **Außerhalb der Änderungen dieser Runde, nicht bewertet:** Ob ein Android-Hauptgerät ohne „Zugriff auf alle Dateien“ die Antwortdatei in einen Projektordner im gemeinsamen Speicher schreiben kann. `answer_waiting` schreibt sie über `own_backend` in `record.root` (`P/tick.rs:291-296`, `:310-326`), gerade wenn dieser Zugriff fehlt (`D/project_tick.rs:257-265`). Davon hängt ab, ob A-23 „antwortet `waiting` mit …“ auf einem echten Gerät eintritt. Den Android-Speicherzugriff kann ich aus dem Code nicht beurteilen.

## 9. Gelesene Dateien

- **Auftrag:** `/tmp/aw/t2r4/full_a.md`.
- **Planung und Doku:**
  - unter `docs/plaene/2026-12-08-project-sync/`:
    - `vier-augen-umsetzung-review-r2-runde3.md` (ganz);
    - `vier-augen-umsetzung-review-r4-runde3.md` (ganz);
    - `fortschritt.md` (Zeilen 95-145, 170-280, 330-410);
    - `plan.md` (Zeilen 200-210, 320-335, 550-580, 945-980 und Suchtreffer zu „3 s“, „Zeitgrenze“, „30 s“);
    - `suite-zuordnung.md` (Zeilen 52-62, 453-476, Suchtreffer Zeile 208);
    - `auftrag.md` (Anfang, zur Einordnung von Submit).
  - `docs/oberflaechen/project-sync.md`: Zeilen 3, 117, 141, 142, 145, 218, 269, 327, 352, 355, 361, 384, 393, 397, 398; maschinelle Prüfung aller Zeilenangaben mit Symbolnamen (Abschnitt 8 im Protokoll von R4).
  - `docs/tests/register.tsv`: `git diff 413c1556..1d10cb50` und die Zeilen 7282, 7304, 7307, 7341, 7346, 7349, 7353, 7356, 7357.
  - `AGENTS.md` (im Kontext).
  - Nicht gelesen: `vier-augen-plan-review-7.md`, `docs/superpowers/plans/2026-09-25-android-apk/api.md`.
- **Engine, `P/`:**
  - ganz gelesen: `tick.rs`, `member_open.rs`, `member_open_tests.rs`, `tick_member_tests.rs`, `pair_gate.rs`, `member_reply.rs`, `submit.rs`, `requests.rs` (Zeilen 1-270), `freeze.rs`;
  - Ausschnitte: `shared_files.rs` (1-200 und Diff), `tick_tests.rs` (130-240), `submit_flow_tests.rs` (Diff), `member_state.rs` (`record_seen`, `READ_LIMIT`), `answers.rs` (`read_reply`), `resolve.rs` (305-330), `env.rs` (`open_location`), `service.rs` (180-215), `store.rs` (`has_record_file`, `unreadable_entry`, `RECORD_SUFFIX`), `jobs.rs` (95-142, 181-213);
  - außerhalb von `P/`: `native/crates/engine/src/project/core/work.rs` (`is_active`, `push_refused`), `project/os/mod.rs` (Diff), `project/mod.rs` (Diff).
- **Engine, `D/`:**
  - ganz gelesen: `project_tick.rs`;
  - Ausschnitte: `job_project_run.rs` (1-240), `job_project.rs` (120-357), `job_supervisor.rs` (190-240), `ipc_open_client.rs` (1-140), `ipc_host.rs` (340-420), `embedded.rs` (1-30), `run_loop.rs` (100-160, 255-410), `catch_up.rs` (140-345), `live.rs` (195-240), `job.rs` (15-60, 265-295), `host_state.rs` (`access_missing`, `register_storage_run`);
  - Tests: `project_tick_tests.rs` (Diff).
- **Mobile:** `M/project_tests.rs` (100-150, 230-310), `M/project.rs` (Suchtreffer `Runner::Android`), `M/sync_run_project.rs` (Suchtreffer).
- **Desktop (Grenze):** `native/crates/gui/src/app/core/projects_jobs.rs` (Suchtreffer `submit_as`).
- **Geschriebene Dateien:** dieses Protokoll und `vier-augen-umsetzung-review-r4-runde4.md`.
