# Vier-Augen-Prüfung der Umsetzung (Tor 2), Runde 5 – Bereich R2

Bereich R2: Arbeitsaufträge und Abgleich. Dazu gehören:
- Anlegen, Beitreten, Mitglieder, Austritt und Aufräumen;
- Start Work mit Einfrieren und Paarmarken;
- Submit Work, Konflikte und `resolve`;
- Mitgliedsanfragen und Antworten;
- Projekt-Takt und Projektläufe im Dienst.

Meilensteine: M4, M5. Grenzaufgabe dieser Runde: die Änderungen seit Runde 4 in den Bereichen R1, R3 und R4 auf neue
P0/P1 prüfen.

- **Datum:** 2026-12-08.
- **Kandidat:** `main` bei `a547e14be047b5087e3bd895864466436c98a9b3` (lokal, nicht gepusht). `git rev-parse HEAD` gab
  diesen Stand aus. `git status --short` war vor dem Schreiben dieses Protokolls leer. `git diff a3f89ba8..a547e14b --
  native/` ist leer: der Code bei `a3f89ba8` gleicht dem Code des Kandidaten.
- **Kandidat der Runde 4:** `1d10cb500344515bbfa6abe923f89add05078a17`.
- **Geprüft:** `git diff 1d10cb50..a547e14b` (21 Dateien) mit den Code-Commits `ff461c52` (R24-B-01), `7f2c10d0`
  (Befunde aus R1, R3, R4), `a3f89ba8` (R24-N-01) und dem Doku-Commit `a547e14b`; dazu unveränderter Code, von dem
  ein Befund abhängt (Liste in Abschnitt 9).
- **Prüfer:** unabhängiger Prüfer, Subagent auf Modell Claude Opus 5.5 (`claude-opus-5-5`), delegierte Prüfung.
- **Arbeitsweise:**
  - Das MCP-Werkzeug `skill_message` stand nicht zur Verfügung: die Werkzeugsuche nach „skill_message“ fand kein
    Werkzeug.
  - Der Aufruf des Skills `arbeitsweise` über das Skill-Werkzeug wurde abgewiesen („Skill execution blocked by
    permission rules“).
  - Den Lader `adapter.mjs read` habe ich nicht ausgeführt, weil der Auftrag ihn ohne eigene Lauf-ID verbietet.
  - Grundlage sind daher nur der Auftrag `/tmp/aw/t2r5/full.md` und `AGENTS.md`.
- **Mittel:** nur lesende Befehle: Read, `sed`, `grep`, `cat`, `wc`, `od`, `git diff`, `git show`, `git log`,
  `git grep`, `git rev-parse`, `git status`; dazu Python-Auswertungen über die Standardeingabe (`python3 -I -`), die
  nur `docs/oberflaechen/project-sync.md` lesen. Angelegt habe ich nur dieses Protokoll. Nicht verwendet: `cargo`,
  `rustc`, Tests, Installationen, Commits, Pushes, Agenten.
- **Belege des Hauptagenten** (zitiert, nicht wiederholt):
  - `cargo check -p smart_explorer_engine --tests` unter Linux nach jedem Code-Commit bestanden;
  - `cargo check --workspace --all-targets` unter Linux und für `x86_64-pc-windows-gnu` bei `a547e14b` mit Exit 0 und
    0 Fehlern (2026-12-08);
  - `python3 native/test-register.py` meldet 7358 Tests, jeder registriert;
  - rustfmt auf jede geänderte Rust-Datei angewandt;
  - Zeilenangaben in `docs/oberflaechen/project-sync.md` per Skript auf `a3f89ba8` abgebildet; jede Angabe mit
    Symbolnamen zeigt auf dieses Symbol.
- **Kein Test ist gelaufen.** Die entfernte Suite `.github/workflows/project-sync-task.yml` lief nicht, weil der
  Kandidat nicht gepusht werden kann. Jede Aussage über Verhalten stammt aus dem Lesen des Codes.
- **Kürzel:**
  - `P/` = `native/crates/engine/src/project/os/shared/`
  - `D/` = `native/crates/engine/src/daemon/os/shared/`
  - `M/` = `native/crates/mobile/src/mobile/os/shared/domains/`
  - `T/` = `native/crates/transfer/src/bisync/os/shared/`
  - `R nnnn` = Zeile nnnn in `docs/tests/register.tsv`
  - `PS:nnn` = Zeile in `docs/oberflaechen/project-sync.md`; `FS:nnn` = Zeile in
    `docs/plaene/2026-12-08-project-sync/fortschritt.md`; `PL:nnn` = Zeile in `.../plan.md`; `SZ:nnn` = Zeile in
    `.../suite-zuordnung.md`
  - Zeilenangaben gelten für `a547e14b`.

## Urteil

Urteil: approved

R1/R3/R4: keine neuen P0/P1

Offen im Bereich R2 nach dieser Runde: P0 = 0, P1 = 0, P2 = 5.
- P2: R24-N-02 (aus Runde 4, teilweise behoben), R25-N-01, R25-N-02, R25-N-03, R25-N-04.

Begründung:
- **R24-B-01 (P1) ist behoben.** Nur der Takt öffnet ein Mitglied über `member_open` (`P/pair_gate.rs:115`). Läufe,
  `resolve` und die Lesung nach einem Lauf öffnen den Ort selbst über `open_location` (`:118`), wie bei `413c1556`.
  Kein Lauf nimmt damit einen Eintrag in der prozessweiten Menge `OPENING` (`P/member_open.rs:19`). Ein Lauf bekommt
  deshalb nie `STILL_OPENING` aus `member_open`, und ein Takt bekommt es nie wegen eines Laufs. Der Fehlerfall der
  Runde 4 tritt nicht mehr ein: Abgabe eines erreichbaren Mitglieds scheitert, weil sich zwei Öffnungen zufällig
  überlappen (Dauer je Öffnen 10 bis 300 ms, Annahme der Runde 4, nicht gemessen). Den Fall prüft der neue Test
  R 7359.
- **R24-N-01** ist im Code behoben (`P/tick.rs:207-217`), aber ohne Test (R25-N-02). **R24-N-03** ist für das Öffnen
  durch einen Lauf behoben. **R24-N-04** ist als Grenze dokumentiert. **R24-N-02** ist teilweise behoben.
- **Neue Befunde, alle P2:**
  - R25-N-01: Der 30-s-Merker des Dienstes ist zwischen Takt und Läufen geteilt. Dadurch wirkt die 3-s-Grenze des
    Öffnens im Takt weiter auf Läufe mit `Runner::Daemon`. Die Doku sagt „nie unlesbar“. Plan C4 Schritt 1 sieht den
    gemeinsamen Merker vor; ein Verstoß gegen den Plan ist es deshalb nicht.
  - R25-N-02: Test zu R24-N-01 fehlt.
  - R25-N-03: Zeilendrift und ein unvollständiger Kommentar.
  - R25-N-04: Seltene Verschränkung: `relocate_member` setzt Marken nach der Lesung des Durchgangs statt nach dem
    gespeicherten Zustand.
  - Keiner der vier bricht eine Planforderung, verliert oder legt Daten offen.
- **Grenzprüfung R1, R3, R4** (Abschnitt 7): Code-Änderungen in `store.rs`, `job_project.rs`, `rules.rs`, `submit.rs`,
  `submit_hub_check_tests.rs` und `ambiguous_tests.rs`. Doku-Änderungen: A-20, A-44, A-53, C3-6, C6-10, die
  Fortschrittstabelle der Runde 4, der Nachtrag in `suite-zuordnung.md` und die Zeile PROJECT-SYNC in
  `docs/TODO.md`. Kein neuer P0/P1. 37 Zeilenangaben ohne Symbolnamen in `project-sync.md` stimmen.

## 1. Befunde der Runde 4 im Bereich R2

| Befund | Ergebnis | Beleg bei `a547e14b` | Test (Zeile in `docs/tests/register.tsv`) | Bewertung |
|---|---|---|---|---|
| R24-B-01 (P1) – Öffnungssperre je Gerät und Ort galt prozessweit; ein Lauf, dessen Mitgliedslesung mit dem Öffnen durch den Takt zusammenfiel, galt als „nicht lesbar – übersprungen“ | **behoben** | Nr. 1 (Variante „nur der Takt nutzt die Sperre; Läufe öffnen wie bis `413c1556` selbst“, ohne eigene Zeitgrenze): `P/pair_gate.rs:42-55` (`Reader`), `:112-119` (`Reader::Tick` → `member_open::open_within` `:115`; `Reader::Run` → `open_location` `:118`, gleich `read_member` bei `413c1556`), `:174` (`member_gate` liest als `Run`), `P/tick.rs:123-127` (`Reader::Tick`), `D/job_project_run.rs:182-183` (Lesung nach dem Lauf als `Run`), `P/resolve.rs:319-322` (`Run { remember: false }`). Aufrufer von `member_open` sind nur noch `P/pair_gate.rs:115`, `P/member_reply.rs:50` (`poll_within`, Takt des Mitglieds) und `P/tick.rs:413` (`watch_heartbeat`); `git grep` findet keinen Lauf-Weg dorthin. Nr. 2: Ein Lauf hält keinen Eintrag in `OPENING` (`P/member_open.rs:19`, `:47-58`), also gibt `open_within` dem Takt wegen eines Laufs nie `STILL_OPENING`. Nr. 4: `PS:141`, `PS:327`, C4-23 `PS:269`, dazu `PS:145`. | R 7359 `P/pair_gate_reader_tests.rs:19` (neu); R 7324 `P/tick_tests.rs:251` (Aufruf auf `Reader` umgestellt, `:277-282`) | Nr. 1, 2 und 4 erfüllt. Nr. 3 erfüllt für den ersten Teil: zwei Paare laufen, beide Dateien kommen an, kein Merker, X übernimmt `ok`. Der zweite Teil („X gilt für den Takt nach einem gleichzeitigen Öffnen durch einen Lauf nicht 30 s als nicht lesbar“) ist ohne Test, aber durch den Aufbau gesichert: `Reader::Run` berührt `OPENING` nicht. Rest: Der 30-s-Merker bleibt zwischen Takt und Läufen geteilt (R25-N-01). |
| R24-N-01 (P2) – Marke `member-<X>` unter neuer Kennung erst im nächsten Durchgang; Bestätigung schon vorher | **behoben** (Code), ohne Test | `P/tick.rs:136-146`: `relocate_member` läuft vor `confirm_member`. `:207` speichert die neuen Kennungen. Ist X eingefroren (`:208-210`), setzt `:211-217` die Marken `member-<X>` unter `work.lock_ids` mit `freeze::align_member_marks`. Das geschieht unter derselben Speichersperre (`:198`), vor der Bestätigung `:144-146`. `align_member_marks` mit allen Setups ist richtig: `member_lock_ids` filtert auf `device_id` (`P/freeze.rs:135-144`, `:155-156`), wie in `read_member` (`P/pair_gate.rs:141`). Bezeichnung (`label_of(device_id)`, sonst Geräte-ID), Ziel (`seen.goal`) und `since` (`now_ms()`) gleichen `P/pair_gate.rs:100-104`, `:138-140`. Doku: A-48 `PS:393`, `FS:229-231`; Takt-Zeile `PS:141`. | kein Test (`SZ:489` nennt das) | Wie verlangt. Test fehlt: R25-N-02. Neue Nebenwirkung in einer seltenen Verschränkung: R25-N-04. |
| R24-N-02 (P2) – Tests zu R23-B-01 auf der Seite des Hauptgeräts fehlten | **offen** (teilweise behoben) | Registerzeile des Kennungstests (jetzt R 7347) nennt: „dass ein nicht gelesenes Mitglied keine Neubildung bekommt, prüft dieser Test nicht“. Neuer Test R 7359 deckt „Lauf neben einem Öffnen des Takts“. `FS:426` nennt den Stand „teilweise“. | R 7347 `P/tick_tests.rs:146` (Test unverändert); R 7359 | Offen bleibt: Takt-Test des Hauptgeräts mit einem nicht zu öffnenden Mitglied neben einem lesbaren. Der Durchgang muss für das zweite Anfrage und Bestätigung bearbeiten und für das erste keine Neubildung machen. Die Registerzeile behauptet nicht mehr, als der Test prüft. Einstufung bleibt P2. |
| R24-N-03 (P2) – Verbindungsaufbau zählte in jedem Projektlauf zur 3-s-Grenze | **behoben** für das Öffnen durch einen Lauf | `P/pair_gate.rs:116-118`: `Reader::Run` öffnet über `open_location` ohne Zeitgrenze; das Lesen bleibt bei `READ_LIMIT` (`:121-123`, `P/member_state.rs:26`). Doku: C4-23 `PS:269` („Die 3 s gelten für das Lesen; den Ort von X öffnet ein Lauf selbst und wartet so lange wie die Verbindung“), `PS:145`, C9-7 `PS:327`, `FS:427`. Planprüfung: C4 Schritt 1 (`PL:557-559`) nennt „`open_read` …, Zeitgrenze 3 s“; die Grenze für das Lesen allein ist damit vereinbar. C9 (`PL:967-968`) verlangt „Zeitgrenze 3 s je Mitglied“ nur für den Takt, und dort gilt sie weiter. | R 7359 (deckt nur, dass ein Lauf selbst öffnet; der Ort ist lokal, das Warten selbst prüft kein Test) | Für Läufe außerhalb des Dienstes (`Runner::Cli`, Desktop, `Runner::Android`) ist der Zustand von `413c1556` wiederhergestellt. Im Dienst kann ein Fehlschlag des Takts an seiner 3-s-Grenze Läufe weiter 30 s ohne Öffnen überspringen lassen: R25-N-01. |
| R24-N-04 (P2) – Auflösen der Paare eines gelesenen Mitglieds ohne Zeitgrenze, C9-7 sagte „höchstens 3 s … und 3 s“ | **als Grenze dokumentiert** (A-48 und C9-7) | C9-7 `PS:327`: „das Auflösen der Kennungen eines eben gültig gelesenen Mitglieds hat keine eigene Zeitgrenze (Tor 2 R24-N-04)“. Takt-Zeile `PS:141`: „dieses Auflösen hat keine eigene Zeitgrenze, es folgt nur auf ein gültiges Lesen im selben Durchgang“. A-48 `FS:231` und `PS:393`: „das Auflösen öffnet den Ort des Mitglieds, bei einem nicht erreichbaren Gerät bis 45 s“. Code unverändert: Auflösen `P/tick.rs:194` vor der Speichersperre `:198`, nur nach gültigem Lesen (`:123-127`). | – (Doku) | Begründung tragfähig: Das Auflösen kostet nur Zeit, wenn das Mitglied zwischen Lesen und Auflösen wegfällt. Die Wirkung steht in A-48: bis 45 s je Setup in diesem einen Durchgang. Die geforderte Änderung („oder C9-7 nennt die Ausnahme“) ist erfüllt. |

Von Runde 4 offen gelassene Befunde des Bereichs R2 außer diesen fünf: keine. R4-N-08 (Graph-Auffrischung) gehört
zu R4 und ist dort offen (`FS:439`).

## 2. Neue Befunde

### R25-N-01 (P2) – Der 30-s-Merker ist zwischen Takt und Läufen des Dienstes geteilt. Ein Fehlschlag des Takts an seiner 3-s-Öffnungsgrenze lässt Läufe mit `Runner::Daemon` 30 s ohne Öffnen überspringen. Die Doku sagt „nie unlesbar“.

**Grundlage:**
- Plan C4 „Lauf eines Mitgliedspaars“, Schritt 1 (`PL:557-559`): „Im Dienstprozess wird ein Gerät nach einem
  Fehlschlag 30 s nicht erneut gelesen“. Ein gemeinsamer Merker von Takt und Läufen im Dienst entspricht dem Plan.
- C9 (`PL:967-968`): „Zeitgrenze 3 s je Mitglied, nicht erreichbare 30 s überspringen“ für den Takt.
- Doku, die mehr zusagt:
  - C4-23 `PS:269`: „Ein laufendes Öffnen des Takts macht X für einen Lauf deshalb nie unlesbar“;
  - `PS:145`: „der Lauf öffnet den Ort von X selbst und wartet so lange wie die Verbindung“;
  - `FS:424`: „ein laufendes Öffnen des Takts macht ein Mitglied für einen Lauf nie unlesbar und setzt keinen
    30-s-Merker“;
  - `FS:427`: „Läufe öffnen wieder ohne Zeitgrenze“;
  - Kommentar `P/pair_gate.rs:50-54`: „so a running open of the tick never makes the member unreadable for it“.

**Beleg:**
1. Der Merker `UNREADABLE` gilt je Prozess und ist nach Geräte-ID geschlüsselt (`P/pair_gate.rs:27`, `:63-78`).
   `Reader::remembers` ist wahr für `Tick` und für `Run { remember: true }` (`:57-61`). Beide prüfen den Merker vor
   jedem Öffnen (`:105-107`) und setzen ihn nach jedem unlesbaren Ergebnis (`:145-151`).
2. Der Takt öffnet über `member_open::open_within` mit `READ_LIMIT` = 3 s (`:115`). Dauert das Öffnen länger, kommt
   „keine Antwort binnen 3000 ms“ (`P/member_open.rs:60-64`). Das ergibt `Fresh::Unreadable` (`P/pair_gate.rs:124`)
   und setzt den Merker (`:149-150`). Das Öffnen läuft im Hintergrund weiter (`P/member_open.rs:53-58`). Ein späterer
   Durchgang, der nach Ablauf der 30 s auf dieses noch laufende Öffnen trifft, bekommt `STILL_OPENING` (`:47-49`) und
   setzt den Merker erneut.
3. `remember` ist wahr für jeden Lauf mit `Runner::Daemon` (`D/job_project_run.rs:53`). Das sind Hintergrundläufe der
   Projekt-Setups (`D/job_project.rs:258`) und Anfragen der Mitglieder im Lauf-Faden (`D/project_tick.rs:278`). Ihr
   `member_gate` endet bei gesetztem Merker ohne Öffnen mit `Gate::Unreadable("Zustand von X nicht lesbar –
   übersprungen")` (`P/pair_gate.rs:105-107`, `:174-178`; `D/job_project_run.rs:61-65`).
4. Der neue Test hält das Öffnen des Takts direkt über `member_open::within` (`P/pair_gate_reader_tests.rs:39-46`),
   nicht über eine Lesung des Takts. Den Merker setzt er deshalb nie. Im Dienst setzt die Lesung des Takts, die dieses
   hängende Öffnen gestartet hat, den Merker nach 3 s. Danach überspringt ein Lauf mit `Runner::Daemon` X, statt
   selbst zu öffnen. Der Kommentar „Then an open of X's location by the tick hangs, like a Share connection attempt“
   (`:37-38`) beschreibt also einen Zustand, der im Dienst ab der vierten Sekunde den Merker gesetzt hätte.

**Fehlerfall A – Hintergrundlauf.**
- Annahme, nicht gemessen: Der erste Verbindungsaufbau des Hintergrund-Workers des Hauptgeräts H zum erreichbaren
  Mitglied X dauert 6 s, zum Beispiel über ein Relay nach einem Neustart des Dienstes.
- t = 0: Der Takt öffnet X.
- t = 3: Grenze überschritten. `status` nennt „ungültige Projektdatei …: keine Antwort binnen 3000 ms“
  (`P/member_state.rs:238-240`). Merker gesetzt bis t = 33.
- t = 6: Die Verbindung steht.
- t = 10: Ein Auslöser startet den Hintergrundlauf des Paars `src`. Er endet ohne Öffnen mit „Zustand von X nicht
  lesbar – übersprungen“ (`RunKind::Unreadable`).
- Bei `413c1556` hätte der Takt bis t = 6 gewartet und X gültig gelesen. Kein Merker, und das Paar wäre gelaufen.
- Der Lauf folgt mit dem nächsten Auslöser nach t = 33.

**Fehlerfall B – Abgabeanfrage mit drei Arbeitsordnern.**
- Der Takt liest X gültig und reiht die Anfrage ein. Der Merker ist gelöscht (`:149-150`). Paar `src` läuft.
- Annahme, nicht gemessen: Während des Laufs bricht die Share-Verbindung zu X kurz ab, und der Neuaufbau dauert 5 s.
- Ein Takt-Durchgang in dieser Zeit setzt den Merker nach 3 s.
- `docs` und `tests` enden ohne Öffnen mit „nicht lesbar – übersprungen“. Das Ergebnis der Abgabe ist `ok: false`.
- Ein Lauf ohne den Merker hätte nach 5 s geöffnet und beide Paare abgeglichen.

**Kein Datenverlust:** Übersprungene Paare schreiben nichts. Ein Agent auf X, der neu abgibt, bekommt einen Lauf erst
nach einem gültigen Lesen durch den Takt, das den Merker löscht.

**Einstufung P2:**
- Plan C4 Schritt 1 sieht den gemeinsamen 30-s-Merker im Dienst vor.
- Beide Fälle verlangen ein Öffnen von mehr als 3 s, also eine tatsächlich langsame oder unterbrochene Verbindung.
- Die Meldung „nicht lesbar“ ist dann nicht grundlos. Ein Agent, der ihr folgt (erneut abgeben), handelt richtig.
- Falsch ist das Wort „nie“ in C4-23 und `FS:424`, und `PS:145` nennt den Merker für Läufe nicht.

**Geforderte Änderung:** Eine der beiden Möglichkeiten:
1. **Doku.** C4-23 (`PS:269`), Zeile „Läufe verwalteter Setups im Dienst“ (`PS:145`), C9-7 (`PS:327`), `FS:424`,
   `FS:427` und der Kommentar `P/pair_gate.rs:50-54` nennen:
   - Im Dienstprozess (`Runner::Daemon`: Lauf-Faden und Hintergrundläufe) lässt jeder Fehlschlag einer Lesung von X
     Läufe X bis 30 s ohne Öffnen überspringen, auch ein Fehlschlag des Takts an seiner 3-s-Grenze für das Öffnen und
     „Verbindungsaufbau läuft noch“ (Plan C4 Schritt 1).
   - Dazu Wirkung und Abhilfe: erneut abgeben; die Anfrage läuft nach dem nächsten gültigen Lesen durch den Takt.
2. **Code.** Fehlschläge aus der Öffnungsgrenze des Takts (Zeitüberschreitung und `STILL_OPENING` von `member_open`)
   setzen den Merker nicht für Läufe. Das braucht einen Test (Lesung des Takts läuft in die Grenze, danach öffnet ein
   Lauf mit `Runner::Daemon` dasselbe Mitglied und läuft) und einen Eintrag als Abweichung, weil Plan C4 Schritt 1
   den Merker für den ganzen Dienstprozess festlegt.

### R25-N-02 (P2) – R24-N-01 ist ohne Test

**Grundlage:** `AGENTS.md`, „mandatory workflow“ Nr. 7: Die eine Suite bildet jeden Meilenstein auf sein erwartetes
Ergebnis ab. Dazu die geforderte Änderung zu R24-N-01.

**Beleg:**
- Seit `1d10cb50` ändern sich diese Testdateien: `P/pair_gate_reader_tests.rs` (neu), `P/submit_hub_check_tests.rs`
  (neu), `P/ambiguous_tests.rs` und `P/tick_tests.rs`. In `tick_tests.rs` ändert sich nur der Parameter `Reader`
  (`:277-282`).
- Kein Test liest im Takt ein eingefrorenes Mitglied, dessen Paarkennung wechselt, und prüft danach die Marke
  `member-<X>` unter der neuen Kennung.
- `SZ:489` nennt das selbst: „Ohne eigenen Test: R24-N-01“.

**Fehlerfall:**
- Eine spätere Änderung entfernt `P/tick.rs:208-217` oder stellt `relocate_member` hinter `confirm_member` (`:144-146`).
  Die Suite bleibt grün.
- Danach fehlt nach einem Kennungswechsel eines arbeitenden Mitglieds mit lokalem oder UNC-Ort (A-39) die Marke
  `member-<X>` wieder einen Durchgang lang.
- In dieser Zeit halten diese Schreiber auf dem Hauptgerät nicht an: Konfliktfenster, Versionswiederherstellung,
  „Datei synchronisieren“ und ein Nutzer-Setup mit denselben Wurzeln.

**Geforderte Änderung:**
- Ein Test in `P/tick_tests.rs` nach dem Muster von `project_sync_task_tick_takes_a_changed_lock_id_in_every_pass`
  (`:146-201`):
  - Das Mitglied `dev-x` ist eingefroren (`start_in` auf dem Mitglied).
  - In `lock_ids` des Hauptgeräts steht eine alte Kennung.
  - Nach einem `background_tick(&pair.hub, false, false)` gilt
    `freeze::has_mark(<aktuelle Kennung>, &jobs::member_reason("dev-x"))`, und die Antwort für den Auftrag von X ist
    im selben Durchgang `confirmed`.
- Dazu eine Zeile in `docs/tests/register.tsv`.

### R25-N-03 (P2) – Zeilendrift im Fortschritt und in der Suite-Zuordnung; Kommentar zu `Stop::Failed` unvollständig

**Beleg:**
- (a) `FS:426` („Registerzeile 7346 nennt jetzt …“) und `SZ:469-471` („R 7346“). Die Zeile von
  `project_sync_task_tick_takes_a_changed_lock_id_in_every_pass` steht bei `a547e14b` in Zeile 7347. Grund: `7f2c10d0`
  hat davor die Zeile 7342 (`project_sync_task_hub_submit_names_an_interrupted_submit_under_the_lock`) eingefügt.
- (b) `P/submit.rs:180-181` beschreibt `Stop::Failed` als „Taking the store lock, reading or saving the state, or
  removing the marks failed; `Submitting` may already be saved“. Das sind nur die Ursachen in `begin_hub`
  (`:192-202`). `Stop::Failed` entsteht auch hier, jeweils mit schon gespeichertem `Submitting`:
  - Fehler von `run_pairs` (`:105`);
  - Lesen der Arbeitsdatei für wartende Anfragen (`:113`);
  - `requests::execute` (`:125`);
  - `finish_hub` (`:141`).
  Der Kommentar bei `:147-150` beschreibt das richtig.

**Fehlerfall:** Ein Prüfer folgt „Registerzeile 7346“ und liest die Zeile 7346. Ein Entwickler schließt aus dem
Kommentar bei `:180-181`, dass `Stop::Failed` nur vor dem Lauf entsteht. Kein Verhalten betroffen.

**Geforderte Änderung:** (a) beide Angaben auf R 7347 setzen; (b) den Kommentar um die Fehler nach dem Speichern von
`Submitting` ergänzen (Läufe, wartende Anfragen, Abschluss).

### R25-N-04 (P2) – `relocate_member` setzt die Marken `member-<X>` nach dem Zustand aus der Lesung des Durchgangs, nicht nach dem unter der Sperre gespeicherten

**Grundlage:**
- Plan C4 „Reihenfolge Zustand → Marken“: Der gespeicherte Zustand entscheidet die Marke.
- Kommentar `P/pair_gate.rs:136-137`: „The stored state decides the mark: a stale read never removes a fresher mark“.

**Beleg:**
- `hub_tick` liest X (`P/tick.rs:123-127`) und gibt `read.seen` an `relocate_member` (`:137`).
- `relocate_member` löst zuerst die Endpunkte auf (`:194`, ohne Sperre; bei einem Share-Ort bis 45 s, A-48). Erst
  dann nimmt es die Speichersperre (`:198`) und liest die Arbeitsdatei neu (`:199`).
- Die Marken setzt es aber nach `seen.frozen` und `seen.goal` aus der Lesung davor (`:208-217`), nicht nach dem
  gespeicherten Zustand von X in der eben gelesenen Arbeitsdatei.
- Bis `1d10cb50` setzte `relocate_member` keine Marke `member-<X>`. Der Weg ist mit `a3f89ba8` neu.

**Fehlerfall (seltene Verschränkung):**
1. Der Takt liest X eingefroren (Folgenummer n).
2. Während `relocate_member` die neue Kennung B auflöst, gibt X ab und schreibt Folgenummer n+1 mit
   `frozen: false`.
3. Ein anderer Weg auf H ruft in dieser Zeit `read_member` für X auf. Möglich sind:
   - `member_gate` oder die Lesung nach dem Lauf in `run_locked` (Abgabe des Hauptgeräts über CLI, MCP, Desktop
     oder Android; Desktop „Jetzt“; Android-Lauf eines Projekt-Setups; Lauf-Faden; Hintergrundlauf);
   - `resolve` über `refused_if_frozen`.

   Diese Lesung speichert n+1 und entfernt die Marken `member-<X>` unter den gespeicherten Kennungen
   (`P/pair_gate.rs:127-142`).
4. Danach setzt `relocate_member` die Marke `member-<X>` unter B (`P/tick.rs:217`), obwohl der gespeicherte Zustand
   „nicht eingefroren“ sagt.
5. Folgen:
   - Schreiber unter B lehnen mit „Eingefroren: … Gerät X arbeitet“ ab.
   - Ein Lauf, der die Marke nach seinem Mitgliedstor findet, endet als `Frozen` (`D/job_project_run.rs:74-79`).
6. Das dauert bis zum nächsten gültigen Lesen von X: im nächsten Durchgang nach 5 s, bei einem danach nicht
   erreichbaren X länger.
7. `status` nennt die Marke, `project cleanup` entfernt sie („Mitglied nicht eingefroren“, `P/cleanup.rs:463-466`).

**Einstufung P2:**
- Der Fall verlangt drei gleichzeitige Ereignisse:
  - einen Kennungswechsel während des Auftrags von X;
  - die Abgabe von X während der Auflösung;
  - eine Lesung von X über einen der Wege aus Schritt 3 in dieser Zeit.
- Die Wirkung ist eine überzählige Sperre, kein Schreiben. Sie heilt mit dem nächsten gültigen Lesen.

**Geforderte Änderung:** Den Zustand für die Marken unter der Speichersperre aus der Arbeitsdatei nehmen. Das ist der
Eintrag von X in `work.members`, den `record_seen` pflegt. Für ihn `align_member_marks` aufrufen: `Some(info)` bei
`frozen`, sonst `None`. Oder den Fall in A-48 nennen.

## 3. Prüfung der Änderungen seit `1d10cb50` im Bereich R2

| Gegenstand | Beleg | Ergebnis |
|---|---|---|
| `pair_gate::Reader` | `P/pair_gate.rs:42-61` | Zwei Fälle: `Tick` (über `member_open`, merkt sich Fehlschläge) und `Run { remember }`. `remembers` ist privat. Öffentlich ist nur der Typ, den `tick.rs`, `D/job_project_run.rs` und `resolve.rs` brauchen. |
| `read_member` | `P/pair_gate.rs:92-160` | Merker vor dem Öffnen (`:105-107`). Öffnen je `Reader` (`:112-119`). Lesen mit `READ_LIMIT` (`:121-123`). Aufzeichnen und Marken unter der Speichersperre (`:127-144`). Merker nur bei `remembers` (`:149-151`). Geöffnet wird vor der Speichersperre, wie vorher. Wirkung des geteilten Merkers: R25-N-01. |
| `member_gate` | `P/pair_gate.rs:165-195` | Liest als `Run { remember }` (`:174`). Die Folge `Run`/`Frozen`/`Unreadable`/`Left` ist unverändert. |
| `hub_tick` | `P/tick.rs:122-161` | Liest als `Tick` (`:123-127`). Aufruf von `relocate_member` mit `&read.seen` (`:137`). Reihenfolge `relocate_member` (`:136-143`) vor `confirm_member` (`:144-146`) vor dem Einreihen (`:147-160`). |
| `relocate_member` | `P/tick.rs:181-218` | Auflösen ohne Sperre (`:194`). Früher Ausstieg ohne Änderung (`:195-197`). Speichersperre (`:198`). `relocate_locked` und Speichern (`:206-207`). Bei eingefrorenem Mitglied `align_member_marks` mit allen Setups und den gespeicherten `lock_ids` (`:208-217`). Sperrreihenfolge: nur Speichersperre, darin Markendateien. `T/freeze_marks.rs:59-77` legt eine Datei mit `create_new` an und nimmt keine weitere Sperre. Projektsperre wird hier nie genommen. Die alten Marken `member-<X>` unter der verlassenen Kennung bleiben liegen. Das tat schon `read_member` vor dieser Runde (Abschnitt 8 Nr. 3). Neu: R25-N-04. |
| `run_locked`, Lesung nach dem Lauf | `D/job_project_run.rs:181-187` | `Reader::Run { remember }`. Ein Fehlschlag bleibt ohne Antwort (Plan C4 Schritt 5, `PL:571`). |
| `resolve::refused_if_frozen` | `P/resolve.rs:311-329` | `Run { remember: false }`. Öffnet ohne Grenze wie bei `413c1556`. Läuft nur nach einer gescheiterten Lösung, um den Text zu bestimmen (`:305`). |
| `member_open` | `P/member_open.rs:1-93` | Seit `1d10cb50` unverändert (`git diff --stat` ohne Treffer). Nur noch vom Takt genutzt (Abschnitt 1, R24-B-01). |
| Test zu R24-B-01 | `P/pair_gate_reader_tests.rs:19-92` | Abschnitt 4. |
| `tick_tests.rs` | `P/tick_tests.rs:277-282` | Nur der Parameter: `Reader::Tick` für „mit Gedächtnis“, `Reader::Run { remember: false }` für „ohne“. Aussage des Tests unverändert. |

## 4. Neue und geänderte Tests gegen ihre Registerzeile

Jeder Test hat genau eine Zeile, gezählt mit `grep -c -P "\t<Name>\t"`. Die Datei der Zeile stimmt mit dem Fundort aus
`git grep "fn <Name>("` überein.

| Zeile | Test (Datei:Zeile) | Prüft der Test, was die Zeile behauptet? |
|---|---|---|
| R 7359 (neu) | `P/pair_gate_reader_tests.rs:19` | ja. Abdeckung der Behauptungen der Zeile: (1) Abgabeanfrage mit `src` und `docs` unter `Runner::Daemon` (`:50-69`); (2) beide Dateien abgeglichen (`:70-73`); (3) kein 30-s-Merker (`:74`); (4) X übernimmt ein Ergebnis `ok` und ist `Idle` (`:75-81`); (5) nur `member_open` antwortet „Verbindungsaufbau läuft noch“ (`:83-89`). Grenze: Der Test hält das Öffnen über `member_open::within`, nicht über eine Lesung des Takts (R25-N-01, Beleg Nr. 4). |
| R 7342 (neu, Grenze R1) | `P/submit_hub_check_tests.rs:8` | ja: `check_hub` mit `Submitting { seq: 7 }` ergibt bei `None` und bei `Some(8)` `SUBMIT_LEFT_OVER`, bei `Some(7)` `Ok(7)` ohne Zustandsänderung. Die Abbildung auf `Stop::Refused` (`P/submit.rs:194-197`) prüft er nicht; die Zeile behauptet sie nicht. |
| R 7276 (geändert, Grenze R1) | `P/ambiguous_tests.rs:19` | ja: `web/Bin` wird im Arbeitsordner `web` mit „mit `!“ genannt (`:77-92`). Der Vergleich ohne Groß/Klein steht in `P/ambiguous.rs:89` und in `ProjectRules::from_setup` (`rules.rs:228-233`, `compile_lists(…, true)`). Der Grenzfall „nach 3 Einträgen“ (`:94-98`) bleibt gültig. |
| R 7324 (Test angepasst, Zeile unverändert) | `P/tick_tests.rs:251` | ja: „mit Gedächtnis übersprungen“ über `Reader::Tick`, „ohne Gedächtnis gelesen“ über `Reader::Run { remember: false }`. `Run { remember: true }` prüft er nicht (R25-N-01). |
| R 7347 (Zeile in Runde 4 geändert) | `P/tick_tests.rs:146` | ja für den positiven Fall. Die Zeile nennt jetzt selbst, dass der Fall eines nicht gelesenen Mitglieds fehlt (R24-N-02). |

Kein Test ist gelaufen (siehe Kopf). „ja“ heißt nur, dass die Zusicherungen im Testcode die Behauptung der Zeile
abdecken.

## 5. Regressionen, Datenverlust, Sicherheit, Nebenläufigkeit

- **Bestehende Sync-Setups und ihre gespeicherte Bedeutung:** unverändert. `git diff 1d10cb50..a547e14b --stat`
  zeigt keine Datei in `transfer`, `storage`, `core`, `gui`, `cli`, `mobile` oder `native/src`.
- **Laufdauer bei nicht erreichbarem Mitglied:** Läufe außerhalb des Takts warten beim Öffnen wieder bis zum
  Aufgeben des Workers (bis 45 s, `D/ipc_host.rs:376-401`), wie bei `413c1556`. Das gilt je Paar ohne Merker:
  `project submit` über CLI/MCP, Desktop „Jetzt“, Android. Im Dienst gilt es einmal je Gerät, danach greift der Merker.
  Das ist die mit R24-N-03 verlangte Wiederherstellung; `PS:145` und C4-23 `PS:269` nennen sie.
- **Abbruch:** Das Öffnen in einem Lauf ist wie bei `413c1556` nicht abbrechbar. Das Beenden des Dienstes wartet
  dafür höchstens bis zum Aufgeben des Workers.
- **Wiederholungen:** Ein im Dienst gemerktes Gerät bleibt 30 s übersprungen, für Takt und Läufe gemeinsam
  (R25-N-01).
- **Datenverlust:** keiner gefunden. Übersprungene Paare schreiben nichts. R25-N-04 setzt eine überzählige Marke,
  schreibt aber keine Datei.
- **Sicherheit:** keine Änderung an Signaturen, Freigaben oder Host-Tor. `Reader::Run` öffnet über denselben Weg
  (`open_location` → `connect::resolve_endpoint`, `P/env.rs:107-109`) wie bei `413c1556`. Signatur, Folgenummer und
  Ortsprüfung beim Lesen sind unverändert (`member_state::read_fresh`).
- **Nebenläufigkeit, Sperrreihenfolge (Projektsperre vor Speichersperre):**
  - `run_locked` und `resolve` lesen unter der Projektsperre. `read_member` nimmt darin die Speichersperre
    (`P/pair_gate.rs:128`).
  - `relocate_member` (`P/tick.rs:198`), `answer_waiting` (`:311`) und der 60-s-Schritt (`:92`) nehmen nur die
    Speichersperre.
  - Geöffnet wird immer vor der Speichersperre (`P/pair_gate.rs:112-125` vor `:128`; `P/tick.rs:194` vor `:198`).
  - Eine umgekehrte Reihenfolge habe ich nicht gefunden.
  - Der Hintergrund-Worker bearbeitet jede IPC-Verbindung auf einem eigenen Faden (`D/ipc_listener.rs:174-181`). Ein
    langes Öffnen eines Laufs hält das Öffnen des Takts deshalb nicht in einer Warteschlange auf.
- **Windows/Linux/Android:** `project/core` ändert sich nur im Kommentar von `rules.rs`. Kein `cfg`, kein
  `std::os`, keine Plattform-Crate kam hinzu. Android:
  - „Abgeben“ und „Konflikt lösen“ laufen als `Runner::Android` (`M/project.rs:61`), ebenso die Läufe eines
    Projekt-Setups (`M/sync_run_project.rs:24`). Sie lesen ohne Merker und ohne `member_open`; R24-B-01 betrifft sie
    nicht mehr.
  - Der eingebettete Dienst im App-Prozess verhält sich wie der Desktop-Dienst, R25-N-01 eingeschlossen.

## 6. Projektregeln

- **Schichten:** Kein Verweis nach oben.
  - `pair_gate.rs` nutzt `super::env::open_location` (`P/env.rs`).
  - Der neue Test nutzt `crate::daemon::job_project::with_project_lock` in derselben Crate `engine`, wie
    `P/submit.rs:98`.
  - `D/job_project.rs` nutzt `crate::project::ProjectStore::record_file_name` in derselben Crate.
- **`core/` frei von Plattformcode:** eingehalten. Die einzige Änderung in `project/core/` ist der Kommentar
  `rules.rs:11-14`.
- **Kein `unwrap`/`expect`/`panic!` in Produktionspfaden:** Kein hinzugefügtes Vorkommen. Geprüft mit `git diff
  1d10cb50..a547e14b -- native/ ':!*_tests.rs'` und einer Suche nach `unwrap()`, `expect(`, `panic!`,
  `unreachable!`, `todo!` und `unimplemented!` in den hinzugefügten Zeilen, ohne Treffer.
- **Dateigröße unter 500 Zeilen und 50 KiB:** eingehalten für jede geänderte Rust-Datei:

  | Datei | Zeilen | Bytes |
  |---|---|---|
  | `P/tick_tests.rs` | 474 | 19450 |
  | `P/tick.rs` | 450 | 15488 |
  | `P/store.rs` | 449 | 17071 |
  | `D/job_project.rs` | 438 | 14981 |
  | `P/submit.rs` | 406 | 14978 |
  | `P/pair_gate.rs` | 383 | 13686 |
  | `P/resolve.rs` | 336 | 11639 |
  | `D/job_project_run.rs` | 332 | 11974 |
  | `native/crates/engine/src/project/core/rules.rs` | 259 | 9428 |
  | `P/ambiguous_tests.rs` | 99 | 3124 |
  | `P/pair_gate_reader_tests.rs` | 92 | 3524 |
  | `P/submit_hub_check_tests.rs` | 22 | 879 |

- **Register:** Jeder neue oder geänderte Test `project_sync_task_*` hat genau eine Zeile, deren Behauptung sein
  Körper prüft (Abschnitt 4). `submit_hub_check_tests.rs` prüft einen anderen Zweig von `check_hub` als
  `project_sync_task_hub_submit_checks_its_order_under_the_project_lock`. Das ist kein doppelter Test im Sinn von
  `AGENTS.md` „test register“.

## 7. Grenzprüfung R1, R3, R4

### 7.1 Code

| Änderung | Beleg | Ergebnis |
|---|---|---|
| `ProjectStore::record_file_name` (R14-N-01 f) | `P/store.rs:338-345` | `format!("{id}{RECORD_SUFFIX}")`; `record_path` nutzt es. Kein neuer P0/P1. |
| Aufrufer in `run_project_job_in` | `D/job_project.rs:332-336` | Text über `unreadable_entry(&file, &error)` unverändert, Dateiname jetzt aus dem Store. Kein neuer P0/P1. |
| Kommentar `rules.rs` (R14-N-01 c) | `native/crates/engine/src/project/core/rules.rs:11-14` | Stimmt mit `:183-185` überein: `to_lowercase() == "src"` auf jeder Plattform. |
| Kommentar `Stop::Failed` (R14-N-01 c) | `P/submit.rs:180-181` | unvollständig, R25-N-03 (b). |
| Test `submit_hub_check_tests.rs` (R14-N-04) | `P/submit_hub_check_tests.rs:8-22`, Einbindung `P/submit.rs:398-400` | Abschnitt 4. Die Zweige `Stop::Failed` bleiben ohne Test, wie `FS:432` und `SZ:489-490` sagen. |
| Fall `web/Bin` (R14-N-04) | `P/ambiguous_tests.rs:77-92` | Abschnitt 4. |

### 7.2 Doku

| Stelle | Ergebnis |
|---|---|
| A-20 (`FS:98-109`, `PS:352`) | „das Protokoll des Dienstes nennt die Ursache nicht (der Nachhollauf protokolliert nur die Zahl der Läufe), sie zeigt erst ein Desktop-„Jetzt“ oder ein Android-Lauf“. Das stimmt mit dem Beleg von R44-N-01 im Protokoll von R4 (Runde 4) und mit `D/job_project.rs:156-161` (`lock_text`: „Projektsperre: <Fehler>“) überein. Kein neuer P0/P1. |
| A-44 (`FS:198-205`, `PS:389`) | Begründung für `list` als Umfangsentscheidung genannt. Kein neuer P0/P1. |
| A-53 (`FS:276-292`, `PS:398`) | Wirkung je Ausgang (`Idle`: Hinweis; `Conflicts`: kein Hinweis, Stop-Hook hält), nicht erkennbar für die beigetretene Sitzung, keine Abhilfe, Dateisperre als nicht umgesetzte Lösung, Vermerk −2 auf `Idle` beschränkt. Das stimmt mit R14-N-02 überein. Kein neuer P0/P1. |
| C3-6 (`PS:234`) | Faltung jedes eingebauten Ausschlusses mit den fünf Namen mit Großbuchstaben (`rules.rs:49`, `:70`, `:71`, `:79`, `:80`), Rücknahme `!pods`. `status` nennt nur die fünf mehrdeutigen Namen (`P/ambiguous.rs:89`). Kein neuer P0/P1. |
| C6-10 (`PS:302`) | R34-N-01 als „nicht behoben“ genannt, mit Wirkung („die Sitzung ist frei, obwohl die Konflikte offen sind“). Kein neuer P0/P1. |
| Tabelle „Tor-2-Nacharbeit Runde 4“ (`FS:417-439`) | Zeilen R2: R24-B-01 mit dem Wort „nie“ und „setzt keinen 30-s-Merker“ (R25-N-01); R24-N-02 mit Zeile 7346 (R25-N-03 a). Zeilen R1, R3, R4 stimmen mit den Commits überein. Die doppelte Zeile der Tabelle der Runde 2 ist entfernt (R14-N-01 d). |
| `suite-zuordnung.md`, Nachtrag Runde 4 (`SZ:481-491`) | Neue und geänderte Tests stimmen mit Abschnitt 4 überein. „Ohne eigenen Test“ nennt R24-N-01 und `Stop::Failed`, ehrlich. Drift „R 7346“ in `SZ:470`: R25-N-03 (a). |
| `docs/TODO.md:52`, Zeile PROJECT-SYNC | Nennt Runde 4 (R1, R3, R4 `approved`, R2 `revisions` wegen R24-B-01), Nacharbeit `ff461c52`, `7f2c10d0`, `a3f89ba8`, offen Runde 5, Push, Remote-Suite, Release. Stimmt. |

### 7.3 Stichprobe: Zeilenangaben ohne Symbolnamen in `project-sync.md`

Ein Python-Skript hat 531 Angaben der Form `` `datei:zeile` `` oder `` `:zeile` `` ohne folgenden Symbolnamen in
Klammern gefunden. Geprüft habe ich 37 davon, Inhalt der Zeile gegen die Aussage der Doku:

| Doku | Angabe | Code an der Stelle | Ergebnis |
|---|---|---|---|
| `PS:141` | `P/tick.rs:90-100` | 60-s-Schritt: grundlose Marken `hub` entfernen, Fehler als Notiz | stimmt |
| `PS:141` | `P/tick.rs:101-119` | Lebenszeichen, `project.json` nur wenn sie fehlt | stimmt |
| `PS:141` | `P/tick.rs:120-161` | Schleife über Mitglieder: Lesen, `left`, Umzug, Bestätigung, Einreihen | stimmt |
| `PS:141` | `P/tick.rs:162-169` | eigene Paare bestätigen | stimmt |
| `PS:142` | `P/tick.rs:354-359` | Freigabeprüfung C8 im langsamen Schritt | stimmt |
| `PS:145` | `D/job_project.rs:332-336` | unlesbarer Eintrag → `Skipped` mit Text aus `unreadable_entry` | stimmt |
| `PS:145` | `D/job_project.rs:337-343` | Projekt fehlt → „Setup verwaist (`project cleanup`)“ | stimmt |
| `PS:145` | `D/job_project_run.rs:25` | „nur das Hauptgerät gleicht ab“ | stimmt |
| `PS:145` | `D/job_project_run.rs:32-36` | eigener Auftrag → `Frozen` | stimmt |
| `PS:145` | `D/job_project_run.rs:54-72` | Ergebnis von `member_gate` | stimmt |
| `PS:145` | `D/job_project_run.rs:93-98` | „Setup läuft bereits“ | stimmt |
| `PS:145` | `D/job_project_run.rs:181-196` | Lesung nach dem Lauf, Konflikte aufzeichnen | stimmt |
| `PS:145`, `PS:269` | `P/pair_gate.rs:106` | „nicht lesbar – übersprungen“ aus dem Merker | stimmt |
| `PS:145`, `PS:269` | `P/pair_gate.rs:115` | Takt öffnet über `member_open::open_within` | stimmt |
| `PS:145`, `PS:269` | `P/pair_gate.rs:118` | Lauf öffnet über `open_location` | stimmt |
| `PS:145`, `PS:269` | `P/pair_gate.rs:153` | „nicht lesbar – übersprungen“ nach unlesbarem Lesen | stimmt |
| `PS:117` | `P/pair_gate.rs:191-193` | „eingefroren: Gerät … arbeitet (Ziel …)“ (bei `1d10cb50` stand dort `:160`, eine Zeile daneben; jetzt berichtigt) | stimmt |
| `PS:61` | `P/pair_gate.rs:304-319` | Zustand aus Konflikten nur aus `Idle`/`Conflicts` | stimmt |
| `PS:327` | `D/project_tick.rs:16-17` | `TICK` = 5 s, `SLOW_EVERY` = 12 | stimmt |
| `PS:327` | `P/tick.rs:70-73` | Cache- und Notiz-Aufräumen im langsamen Schritt | stimmt |
| `PS:329` | `D/project_tick.rs:141-145` | Notizen einmal je Änderung ins Protokoll | stimmt |
| `PS:107` | `P/tick.rs:129` | `remove_member` nach `left` | stimmt |
| `PS:33` | `P/tick.rs:113` | `publish_heartbeat` | stimmt |
| `PS:118` | `P/submit.rs:373`, `:384` | `wait_for`; „Abgabe angenommen, Ergebnis folgt“ | stimmt |
| `PS:275` | `P/submit.rs:153` | „– Abgabe erneut aufrufen (`project submit`)“ | stimmt |
| `PS:276` | `P/submit.rs:22-23` | `MEMBER_WAIT` 600 s, `MEMBER_POLL` 2 s | stimmt |
| `PS:411` | `P/submit.rs:225-231` | `Idle`/`Conflicts` ohne erwarteten Auftrag: neue Nummer, Sitzungen gebunden | stimmt |
| `PS:119` | `P/requests.rs:190-199` | Anfrage wartet bei pausiertem Dienst oder arbeitendem Hauptgerät | stimmt |
| `PS:58` | `P/member_reply.rs:147-155` | `Submitted` endet bei Ergebnis zur eigenen Anfrage | stimmt |
| `PS:59` | `P/member_reply.rs:156-171` | `Idle`/`Conflicts`, `waiting_for_hub` aus dem Lösungsergebnis | stimmt |
| `PS:121` | `P/resolve.rs:241-242` | Lösungsanfrage eines Mitglieds bei arbeitendem Hauptgerät → `HUB_WORKING` | stimmt |
| `PS:27` | `P/jobs.rs:100-106`, `:138` | Felder des verwalteten Setups; `enabled` bleibt | stimmt |
| `PS:234` | `rules.rs:186-194` | Rücknahme der mehrdeutigen Build-Namen in und außerhalb von `src` | stimmt |
| `PS:30` | `rules.rs:179-182` | feste Ausschlüsse vor allen Regeln | stimmt |
| `PS:92` | `P/store.rs:288-289` | `lock_within` mit 5 s | stimmt |
| `PS:132` | `P/cleanup.rs:258-262`, `:418` | `all_known`; Hinweis statt Entfernen bei unbestimmten Kennungen | stimmt |
| `PS:241` | `P/ambiguous.rs:71-74`; `P/service.rs:232-233` | Abbruchtext der Suche; `status` übernimmt ihn | stimmt |

Ergebnis: Alle 37 geprüften Angaben zeigen auf den beschriebenen Code. Die übrigen 494 Angaben habe ich nicht
geprüft.

## 8. Offene Fragen und Annahmen

1. **Annahme R25-N-01:** Ob ein erster Verbindungsaufbau oder ein Neuaufbau zu einem erreichbaren Gerät länger als
   3 s dauert, ist nicht gemessen. Davon hängt ab, wie oft der Fall eintritt, nicht ob.
2. **Annahme zur Plattform** (aus Runde 4 übernommen): Auf dem Desktop läuft der Takt nur im Dienstprozess
   `--sync-daemon`. Grundlage: `D/embedded.rs:1-5` nennt den eingebetteten Dienst nur für Android.
3. **Außerhalb der Änderungen dieser Runde, nicht bewertet:**
   - Marken `member-<X>` unter einer verlassenen Paarkennung entfernt weder `read_member` noch `relocate_member`; beide
     gleichen nur unter den aktuellen `lock_ids` an (`P/freeze.rs:149-164`).
   - So bleiben sie nach der Abgabe von X liegen, bis `status` sie nennt und `project cleanup` sie entfernt („kein Paar
     dieses Mitglieds“, `P/cleanup.rs:465`). Kehrt die Kennung zurück, entfernt sie der nächste Durchgang.
   - Das war schon vor dieser Runde so: `read_member` setzte die Marke unter der alten Kennung vor dem Umzug.
   - Ob ein Nutzer-Setup mit den alten Wurzeln dadurch bis `cleanup` angehalten wird, habe ich nicht geprüft.
4. **Aus Runde 4 offen, nicht bewertet:** ob ein Android-Hauptgerät ohne „Zugriff auf alle Dateien“ die Antwortdatei in
   einen Projektordner im gemeinsamen Speicher schreiben kann (`P/tick.rs:305-340`).

## 9. Gelesene und geschriebene Dateien

- **Auftrag:** `/tmp/aw/t2r5/full.md`.
- **Planung und Doku:**
  - Unter `docs/plaene/2026-12-08-project-sync/`:
    - `vier-augen-umsetzung-review-r2-runde4.md` (ganz);
    - `vier-augen-umsetzung-review-r1-runde4.md` (Zeilen 5-8, 37-40, 59-180, 186, 292);
    - `vier-augen-umsetzung-review-r3-runde4.md` (Zeilen 5-13, 41-49, 164-167);
    - `vier-augen-umsetzung-review-r4-runde4.md` (Zeilen 42-81, 218-220);
    - `fortschritt.md` (Diff `1d10cb50..a547e14b`, Zeilen 218-240, Suchtreffer 98, 198, 276, 417-439);
    - `plan.md` (Zeilen 540-600, 948-972, Suchtreffer 205-206);
    - `suite-zuordnung.md` (Diff, Suchtreffer 411, 437, 453, 469-470, 481, 489).
  - `docs/oberflaechen/project-sync.md`:
    - Zeilen 117, 141, 142, 145, 234, 260-269, 302, 327, 352, 384, 389, 393, 398;
    - Zusammenhang der Angaben in 27, 30, 33, 58, 59, 61, 92, 107, 118, 119, 121, 132, 241, 262, 329, 411;
    - maschinelle Liste der Angaben ohne Symbolnamen;
    - Zeile 117 auch bei `1d10cb50`.
  - `docs/TODO.md` (Diff).
  - `docs/tests/register.tsv` (Diff, Zeilen 7276, 7324, 7342, 7347, 7357, 7358, 7359).
  - `AGENTS.md` (im Kontext).
- **Engine, `P/`:**
  - Ganz gelesen: `pair_gate.rs`, `tick.rs`, `member_open.rs`, `freeze.rs`, `pair_gate_reader_tests.rs`,
    `submit_hub_check_tests.rs`, `ambiguous_tests.rs`.
  - Ausschnitte:
    - `submit.rs` (85-240, Suchtreffer `Stop::Failed`, 398-403);
    - `member_reply.rs` (25-95, 180-204);
    - `resolve.rs` (295-336);
    - `ambiguous.rs` (76-120, Suchtreffer);
    - `store.rs` (Diff, Suchtreffer `RECORD_SUFFIX`, 288-289, 375);
    - `cleanup.rs` (40-130, 196, 258-262, 418, 458-468);
    - `member_state.rs` (Suchtreffer `record_seen` 238-240, `READ_LIMIT` 26);
    - `tick_tests.rs` (1-30, 140-205, 230-290);
    - `jobs.rs` (100-106, 138, Suchtreffer `member_reason`);
    - `requests.rs` (190-199, Suchtreffer `runner`);
    - `service.rs` (232-233);
    - `env.rs` (`open_location`, 107-109);
    - `members.rs` (Suchtreffer `member_reason`).
  - `native/crates/engine/src/project/core/rules.rs`: 1-40, 84-87, 150-259, Suchtreffer.
  - Stand `413c1556`: `pair_gate.rs` (60-100). Stand `1d10cb50`: `pair_gate.rs` (160-166).
- **Engine, `D/`:**
  - `job_project_run.rs` (1-240);
  - `job_project.rs` (150-165, 200-215, 250-262, 330-343);
  - `project_tick.rs` (100-300);
  - `ipc_host.rs` (330-420);
  - `ipc_listener.rs`, `ipc_open_client.rs`, `catch_up.rs`, `run_loop.rs`, `job.rs` (je Suchtreffer).
- **Transfer:** `T/freeze_marks.rs` (55-80, Suchtreffer).
- **Mobile und Desktop (Grenze):**
  - `M/project.rs` und `M/sync_run_project.rs` (Suchtreffer `Runner::Android`);
  - `native/crates/gui/src/app/os/shared/sync_manual_project.rs` und `sync_manual_run.rs` (Suchtreffer „Sync nicht
    gestartet“).
- **Geschriebene Datei:** nur dieses Protokoll,
  `docs/plaene/2026-12-08-project-sync/vier-augen-umsetzung-review-r2-runde5.md`.
