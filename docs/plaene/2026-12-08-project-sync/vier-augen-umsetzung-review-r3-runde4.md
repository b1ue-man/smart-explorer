# Project Sync – Vier-Augen-Prüfung, Tor 2 (Umsetzungsprüfung), Bereich R3, Runde 4

Urteil: approved

Offene Befunde des Bereichs R3: P0 = 0, P1 = 0, P2 = 2 (R34-N-01, R34-N-02). Die drei Befunde, die Runde 3 in diesem
Bereich offen ließ (R33-N-01, R33-N-02, R33-N-03), sind behoben. Defekte (`R34-B-..`) habe ich nicht gefunden.

## 0. Rahmen

- Rolle: unabhängiger Prüfer des Bereichs R3 (Host-Hooks, Sitzungsvermerke und Stop-Hook, Bindung der Vermerke durch
  `start` und `submit`; Plan C6, Meilenstein M7), delegiert vom Hauptagenten. Derselbe Prüfer prüft in dieser Runde auch
  R1 (`vier-augen-umsetzung-review-r1-runde4.md`); Arbeitsweise, Kandidat, Belege des Hauptagenten und Vorgehen stehen
  dort in Abschnitt 0 und gelten hier unverändert.
- Kandidat: `main` bei `1d10cb500344515bbfa6abe923f89add05078a17`; Kandidat der Runde 3 `413c1556`. Im Bereich geändert
  haben `54ba88dc` (eigener Abgabevermerk −2, Auslagerung der Hook-Fälle nach `hook_project_marks_tests.rs`),
  `0f5d7e21` (Engine-Fälle für −2) und die Doku-Commits `d9df352f`, `1d10cb50`.
- Belege des Hauptagenten (zitiert): `cargo check --workspace --all-targets` mit Exit 0 unter Linux und für
  `x86_64-pc-windows-gnu` bei `0f5d7e21` und `1d10cb50`; `python3 native/test-register.py` meldet 7356 Tests, jeder
  registriert; rustfmt angewandt. Kein Test ist gelaufen.
- Zeilenangaben gelten für `1d10cb50`. Pfade ohne Präfix liegen unter `native/crates/`.

## 1. Befunde der Runde 3

| Befund (Schwere R3) | Ergebnis | Beleg bei `1d10cb50` | Test (Zeile in `docs/tests/register.tsv`) | Bewertung |
|---|---|---|---|---|
| R33-N-01 (P2) Ein Start während des Wartens einer Abgabe aus `Idle` bindet die Sitzung der Abgabe an einen fremden Auftrag | behoben (`54ba88dc`, Engine-Fälle `0f5d7e21`) | `engine/src/project/core/work_sessions.rs:18` (`SUBMITTING_ORDER` = −2), `:59-61` (`waits` nimmt −1 und −2), `:65-67` (`is_open`), `:94-96` (`bind_starting` bindet nur −1), `:106-119` (`bind_submitting` bindet K-Vermerke in `Conflicts`, dann −1 und −2), `:123-131` (`bind_open` verwirft beide Arten nach 1 h); Hook `cli/src/cli/hook_project.rs:310` (`Mark::Submit` → `order_key().unwrap_or(SUBMITTING_ORDER)`); Stop `cli/src/cli/hook_project_stop.rs:124-131` (eigener Vermerk ≤ 0 und nicht gehalten → entfernt), `:155-161` (`prune` behält offene Vermerke über `is_open`); Export `engine/src/project/mod.rs:68`, `engine/src/project/core/work.rs:13` | Hook: `project_sync_task_hook_submit_marks_wait_for_their_submit` (`cli/src/cli/hook_project_marks_tests.rs:41-55`; Zeile 7355); Engine: `project_sync_task_start_binds_only_open_session_marks` (`engine/src/project/os/shared/session_marks_tests.rs:89-90`, `:101-104`; Zeile 7351), `project_sync_task_submit_keys_its_conflicts_and_binds_its_sessions` (`:221-238`; Zeile 7352) | Behoben nach der ersten verlangten Variante. Fehlerfall der Runde 3 nachgespielt: `Idle`, Sitzung A `submit` → −2; Desktop-Start → `bind_starting(M)` lässt −2 stehen; `begin_hub` lehnt ab (`submit.rs:215-219`); Stop von A: nicht gehalten, Vermerk −2 ≤ 0 → entfernt, Stop frei. C6-10 (`docs/oberflaechen/project-sync.md:302`) und 4.5 Nr. 7 (`:160`) nennen −2, wer ihn bindet und wann er geht. Rest: Zeile der Fortschrittstabelle nennt den Engine-Commit nicht (R34-N-02). |
| R33-N-02 (P2) Kein Test unterscheidet den `submit`-Vermerk in `Conflicts` (Konfliktnummer) von einem offenen Vermerk | behoben (`54ba88dc`) | `cli/src/cli/hook_project_marks_tests.rs:31-39`: nach `f.action("s-again", "submit")` in `Conflicts` gilt Vermerk = `conflict_order` (`:35`), und ein Stop mit eigener Zugnummer hält die Sitzung mit dem Konflikttext (`:36`), vor dem Zustandswechsel; nach `Submitting{20}` → `Conflicts` hält er wieder (`:39`). Die Fälle sind aus `hook_project_tests.rs` ausgelagert (`mod marks` an `:12-13`); `hook_project_tests.rs` hat jetzt 477 Zeilen (vorher 491). | Zeile 7355; Zeile 7256 verweist auf die neue Datei | Behoben wie verlangt. Gegenprobe: vermerkte `hook_project.rs:310` in `Conflicts` −2, schlüge `:35` fehl (−2 ≠ K) und `:36` ebenso (Vermerk −2 hält nicht). |
| R33-N-03 (P2) 4.5 Nr. 7 beschreibt den Vermerk von `start` ungenau | behoben (`d9df352f`) | `docs/oberflaechen/project-sync.md:160`: „`project start` vermerkt die Sitzung ohne laufenden Auftrag offen (−1), sonst mit der Nummer des laufenden Auftrags“; Code `hook_project.rs:309` (`order_seq().unwrap_or(STARTING_ORDER)`) | – (Dokumentation) | Wortgleich mit der verlangten Änderung; stimmt mit dem Code überein. |

Zeilen des Bereichs in der Tabelle „Tor-2-Nacharbeit Runde 3“ (`docs/plaene/2026-12-08-project-sync/fortschritt.md:398-400`):
Ergebnis stimmt für alle drei; Commit-Angabe zu R33-N-01 unvollständig (R34-N-02).

## 2. Neue Befunde

### Defekte

Keine (`R34-B-..` nicht vergeben).

### Hinweise

**R34-N-01 (P2) – Ein `start` in `Conflicts`, der vor dem Zustandswechsel scheitert, gibt die Sitzung frei, obwohl ihre
Konflikte offen bleiben.**
- Planabschnitt: C6 „Beteiligte Sitzungen“ (Stop-Hook hält beteiligte Sitzungen bis zum Lösen der Konflikte); 4.5 Nr. 7
  („Scheitert die Abgabe vor dem Zustandswechsel, gilt ein Vermerk mit Konfliktnummer weiter“); C6-10; Nachbar von
  R33-N-02 (dort für `submit` verlangt und behoben).
- Beleg:
  - Der Hook vermerkt `start` mit `work.state.order_seq().unwrap_or(STARTING_ORDER)` (`cli/src/cli/hook_project.rs:309`);
    in `Conflicts` ist `order_seq()` `None` (`engine/src/project/core/work.rs:101-106`), der Vermerk wird also −1 und
    überschreibt einen vorhandenen Vermerk K (Konfliktnummer) derselben Sitzung (`hook_project.rs:313-314`).
  - `start` ist in `Conflicts` erlaubt (`engine/src/project/core/policy.rs:216-223`). Zwischen Hook und dem Speichern
    von `Active` liegen diese Fehlerstellen des Hauptgeräts: `validate_order_text` (`engine/src/project/os/shared/start.rs:91-92`),
    `env.find` (`:93`), `stale_gate` und `STALE_GATE` (`:94-96`), `jobs::wanted` (`:181`), Store-Sperre und Lesen
    (`:195-196`), Speichern (`:220`); dazu eine abgelehnte Berechtigungsabfrage des Hosts (der Hook vermerkt davor,
    C6-10). Auf dem Mitglied entsprechend `start.rs:324-338`.
  - Beim nächsten Stop ist der Vermerk −1 nicht gehalten (`work_sessions.rs` `holds` verlangt `order > 0`) und wird
    entfernt (`hook_project_stop.rs:124-131`); der Stop ist frei.
  - Vor `54ba88dc` galt dasselbe (Runde 3 nennt für `start` denselben Ausdruck an `hook_project.rs:308`); neu ist, dass
    `submit` genau diesen Fall jetzt abdeckt (R33-N-02) und `start` nicht. C6-10 (`project-sync.md:302`) nennt als
    Folge eines offenen Vermerks ohne Wirkung nur „Die Sitzung wird zu Unrecht festgehalten“, nicht das Gegenteil.
- Fehlerfall: Hauptgerät `Conflicts` mit K = 12; Sitzung A hat geschrieben und wird festgehalten (Vermerk 12). A ruft
  `project start` mit einem Ziel, das `validate_order_text` ablehnt (oder der Nutzer lehnt die Berechtigungsabfrage ab).
  Hook: A → −1. `start` scheitert, der Zustand bleibt `Conflicts` mit K = 12. Nächster Stop von A: Vermerk −1 nicht
  gehalten → entfernt → Stop frei, obwohl A an den offenen Konflikten gearbeitet hat. Kein Datenverlust: die Konflikte
  bleiben im Zustand und in `status`.
- Verlangte Änderung: Entweder in `Conflicts` einen Vermerk K bei `start` erhalten (zum Beispiel: der Hook überschreibt
  einen Vermerk, der gleich `order_key()` ist, bei `Mark::Start` nicht mit −1, und ein Start, der den Auftrag M
  beginnt, bindet die Sitzung über ihren nächsten Vermerk; die Entscheidung, ob die Sitzung sofort an M hängt, ist dann
  zu dokumentieren), oder den Fall in 4.5 Nr. 7 und C6-10 nennen („Scheitert ein `start` in `Conflicts`, geht der
  Vermerk der Sitzung beim eigenen Stop; die Konflikte halten sie dann nicht mehr“). In beiden Fällen ein Fall in
  `hook_project_marks_tests.rs` und Zeile 7355 ergänzen.

**R34-N-02 (P2) – Zeilenangabe, Commit-Angabe und eine Testlücke im Bereich.**
- Planabschnitt: `AGENTS.md` „documentation hygiene“ und „test register“.
- Beleg:
  - (a) `docs/oberflaechen/project-sync.md:23` (Zeile „Warten (`wait`)“) nennt `cli/hook_project.rs` `:317-319`
    (`free_next_stop`); die Zuweisung steht in `:318-320` (`if how == Mark::Wait { entry.free_next_stop = true; }`).
    Die Zeile `:185` derselben Datei nennt richtig `:318-320`.
  - (b) `fortschritt.md:398` nennt für R33-N-01 nur `54ba88dc` und den Doku-Commit; die Engine-Fälle für −2
    (`session_marks_tests.rs:89-90`, `:101-104`, `:221-238`) kamen mit `0f5d7e21` („R33-N-01: engine tests for the
    submit's open mark“).
  - (c) Den Weg des Hauptgeräts, auf dem `check_hub` einen Vermerk −2 bindet (`submit.rs:224-230`), prüft kein
    Engine-Test: der Fall aus `Conflicts` (`session_marks_tests.rs:186-205`) legt einen Vermerk `STARTING_ORDER` an
    (`:190`); −2 bindet in der Engine nur der Fall des Mitglieds (`:226`). Der Hook-Test bindet −2 über die Nachbildung
    der Engine im Testaufbau (`hook_project_tests.rs:53-73`), nicht über `submit_in`. Beide Wege rufen dieselbe
    Funktion `bind_submitting`; die Registerzeile 7352 behauptet für das Hauptgerät nur „offene Vermerke“.
- Fehlerfall: (a), (b) führen Leser an Nachbarcode bzw. an einen unvollständigen Commit. (c) Ein Umbau, der in
  `check_hub` statt `bind_submitting` wieder `bind_starting` ruft, ließe −2 auf dem Hauptgerät ungebunden; die Abgabe
  aus `Idle` hielte ihre Sitzung dann nicht (Stop frei während `Submitting`), und kein Test schlüge fehl.
- Verlangte Änderung: (a) `:23` auf `:318-320`; (b) `0f5d7e21` in die Zeile aufnehmen; (c) in
  `session_marks_tests.rs:190` den Vermerk `s-submit` mit `SUBMITTING_ORDER` anlegen (oder einen zweiten Vermerk
  dazunehmen) und Zeile 7352 nennen lassen, dass die Abgabe des Hauptgeräts auch den offenen Abgabevermerk bindet.

## 3. Neue und geänderte Tests gegen ihre Registerzeile

| Test | Zeile | Prüft er, was die Zeile behauptet? |
|---|---|---|
| `project_sync_task_hook_submit_marks_wait_for_their_submit` (`cli/src/cli/hook_project_marks_tests.rs:25`, neu) | 7355 | Ja, jede Teilaussage: `submit` in `Conflicts` vermerkt die Konfliktnummer (`:35`); die Konflikte halten die Sitzung vor dem Zustandswechsel (`:36`); die Abgabe bindet sie, die verbleibenden Konflikte halten wieder (`:37-39`); `submit` in `Idle` vermerkt `SUBMITTING_ORDER` (`:46`, `:48`); ein Start bindet ihn nicht (`:50-52`); der Stop der Sitzung entfernt ihn (`:54-55`); eine Abgabe aus `Idle` bindet ihn und hält (`:59-63`). Das Binden selbst kommt aus der Nachbildung `set_state` (`hook_project_tests.rs:53-73`), die `bind_submitting` und `bind_starting` der Engine ruft; das sagt auch der Modulkommentar (`:1-3`). |
| `project_sync_task_hook_stop_holds_only_taking_part_sessions` (`hook_project_tests.rs:151`, geändert) | 7256 | Ja: die Fälle für `submit` ohne laufenden Auftrag sind entfernt und in 7355 übernommen (Diff `413c1556..1d10cb50`: −18 Zeilen, Verweis an ihrer Stelle); die Zeile sagt das. Die übrigen Aussagen (nur teilnehmende Sitzungen, frühere Aufträge, Konflikte eines Hintergrundlaufs, getrimmter Name) prüfen unveränderte Fälle. |
| `project_sync_task_start_binds_only_open_session_marks` (`engine/src/project/os/shared/session_marks_tests.rs:74`, geändert) | 7351 | Ja: neben den bisherigen Fällen bleibt ein frischer Abgabevermerk nach `start_in` −2 und hält nicht (`:89`, `:101-103`), ein über 1 h alter geht (`:90`, `:104`). |
| `project_sync_task_submit_keys_its_conflicts_and_binds_its_sessions` (`session_marks_tests.rs:146`, geändert) | 7352 | Ja für die Behauptung: die Abgabe des Mitglieds aus `Idle` bindet `m-submit` (−2) und `m-start` (−1) an ihre Nummer und verwirft `m-stale` (−2, alt) (`:221-238`). Hauptgerät mit −2: R34-N-02 (c). |

## 4. Projektregeln für die geänderten Dateien

- Größe (Zeilen / Byte): `cli/src/cli/hook_project_tests.rs` 477 / 18 357, `cli/src/cli/hook_project.rs` 363 / 13 070,
  `cli/src/cli/hook_project_stop.rs` 269, `engine/src/project/os/shared/session_marks_tests.rs` 240 / 9 333,
  `engine/src/project/core/work_sessions.rs` 168 / 6 947, `cli/src/cli/hook_project_marks_tests.rs` 64 / 2 648 – alle
  unter 500 Zeilen und 50 KiB.
- Schichtung: `cli` nutzt `project::SUBMITTING_ORDER` aus `engine` (Richtung `cli` → `engine`, erlaubt); die Engine nennt
  kein Modul aus `cli`.
- `core/` ohne Plattformcode: `work_sessions.rs` ohne `cfg`, `std::os` oder Plattform-Crates.
- `unwrap`/`expect`/`panic!`: keine neue Stelle in Produktionscode (`hook_project.rs`, `work_sessions.rs`); `unwrap` nur
  in `hook_project_marks_tests.rs` und `session_marks_tests.rs`.
- Register: Die neue Datei hat ihre Zeile 7355; Zeilen 7256, 7351, 7352 sind nachgeführt (Beleg des Hauptagenten:
  `test-register.py` ohne Lücke).

## 5. Regressionen, Datenverlust, Sicherheit, Nebenläufigkeit

- Gespeicherte Bedeutung: `SessionMark.order` kennt einen neuen Wert −2; Felder und `serde`-Vorgaben unverändert
  (`work_sessions.rs:28-54`). Ein Programm ohne −2 behandelt ihn als Vermerk ≤ 0 (nicht gehalten, von `prune` als nicht
  offen entfernt). Annahme wie in Runde 3: kein veröffentlichtes Release enthält Project Sync, und Plugin-Hook und
  verwalteter Hook rufen dasselbe installierte `se`.
- Verhalten außerhalb von `submit` in `Idle`: `Mark::Start`, `Mark::Action`, `Mark::Write`, `Mark::Wait` wählen ihre
  Nummer wie in `413c1556` (`hook_project.rs:309`, `:311`); `bind_starting` behält das Verwerfen alter Vermerke und
  verwirft jetzt auch alte −2 (`bind_open`, `:123-131`), wie C6-10 sagt.
- Stop-Hook: `prune` und `stop_decision` unverändert; `is_open` deckt beide offenen Arten mit derselben Frist ab.
- Datenverlust: keiner; die Vermerke steuern nur, ob ein Stop gehalten wird.
- Sicherheit: keine neue Eingabe; der Vermerk entsteht aus der Aktion des eigenen Hosts.
- Nebenläufigkeit: Der Hook schreibt Vermerke nur unter der Store-Sperre (höchstens 5 s, `hook_project.rs:39`,
  `update_locked`); die Abgabe bindet unter der Store-Sperre in `begin_hub` (Projektsperre davor, `submit.rs:98-103`,
  `:191`) bzw. auf dem Mitglied in `publish_own` (`submit.rs:348`). Der Hook vermerkt vor dem Aufruf, die Bindung kommt
  danach; ein Vermerk kann also nicht nach seiner Bindung entstehen. Zwei Sitzungen, die nacheinander `submit` aus `Idle`
  rufen, werden beide an die Nummer der ersten Abgabe gebunden, die die Sperre bekommt; die zweite erhält danach die
  Ablehnung und bleibt mit der Nummer der ersten vermerkt. Das entspricht dem Verhalten mit −1 in Runde 3 und dem Sinn
  „wer abgeben wollte, nimmt teil“; kein Befund.
- Zusammenhang mit A-53 (Bereich R1, R14-N-02): In `Active` vermerkt `submit` die laufende Nummer (`hook_project.rs:310`,
  `order_key()`); der Satz „Vermerk −2“ in `fortschritt.md:278` betrifft nur den Fall `Idle`.

## 6. Gelesene Dateien

- `/tmp/aw/t2r4/full_b.md` (Auftrag)
- `docs/plaene/2026-12-08-project-sync/vier-augen-umsetzung-review-r3-runde3.md` (ganz)
- `docs/plaene/2026-12-08-project-sync/fortschritt.md` (Zeilen 269-278, 360-402)
- `docs/oberflaechen/project-sync.md` (Zeilen 23, 95, 147-162, 182-188, 262-263, 294-302)
- `docs/tests/register.tsv` (Zeilen 7256, 7351, 7352, 7355; Diff `413c1556..1d10cb50`)
- `native/crates/cli/src/cli/hook_project.rs` (Zeilen 30-120, 195-325)
- `native/crates/cli/src/cli/hook_project_stop.rs` (Zeilen 25-165, 185-235)
- `native/crates/cli/src/cli/hook_project_marks_tests.rs` (ganz)
- `native/crates/cli/src/cli/hook_project_tests.rs` (Zeilen 1-75, Diff `413c1556..1d10cb50`, Testköpfe)
- `native/crates/engine/src/project/core/work_sessions.rs` (Zeilen 1-168)
- `native/crates/engine/src/project/core/work.rs` (Zeilen 1-20, 95-115)
- `native/crates/engine/src/project/core/policy.rs` (Zeilen 180-240)
- `native/crates/engine/src/project/os/shared/session_marks_tests.rs` (Zeilen 1-20, 74-140, 146-240; Diff von `0f5d7e21`)
- `native/crates/engine/src/project/os/shared/start.rs` (Zeilen 72-130, 172-232, 309-366)
- `native/crates/engine/src/project/os/shared/submit.rs` (Zeilen 90-240, 317-360)
- `native/crates/engine/src/project/mod.rs` (Diff)
- Git: `git log 413c1556..1d10cb50` für die Dateien des Bereichs, `git show 0f5d7e21` und `git show 54ba88dc` für diese
  Dateien.

Geschrieben: nur diese Datei und das Protokoll des Bereichs R1.

## 7. Offene Fragen

1. Soll ein Start in `Conflicts` die Sitzung sofort an den neuen Auftrag binden, auch wenn sie vorher von den Konflikten
   gehalten wurde, oder soll ihr Vermerk K bis zum Erfolg des Starts gelten? Davon hängt die Wahl in R34-N-01 ab; der Plan
   (C6) regelt den Fall nicht ausdrücklich.
2. Rufen Plugin-Hook und verwalteter Hook immer dasselbe installierte `se` (Annahme in Abschnitt 5)? Nicht geprüft; bei
   verschiedenen Fassungen entfernte eine ältere einen Vermerk −2 beim Stop einer anderen Sitzung.
