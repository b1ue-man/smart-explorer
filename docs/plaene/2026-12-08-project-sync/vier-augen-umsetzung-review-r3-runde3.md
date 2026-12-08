# Tor 2 – Umsetzungsprüfung Bereich R3 (Agenten-Oberflächen), Runde 3

Datum: 2026-12-08. Prüfer: unabhängiger Prüfer (delegierte Vier-Augen-Prüfung, Bereich R3 von R1–R4, Runde 3).
Kandidat: `main` bei `413c155691cf7b2df3b16dbe829353f96a85fe11` (lokal, nicht gepusht). Kandidat der Runde 2:
`3837426b140fb1fcad2de7adbbc297a1a0631cc5`. Geprüft sind `git diff 3837426b..413c1556` und die Commits `fffcc202`,
`472cc7b6`, `0c6cf452`, `23dd38b9`, `733d5434`, `413c1556`, soweit sie Dateien des Bereichs R3 oder die Behebung der
R3-Befunde der Runde 2 berühren. Alle `Datei:Zeile`-Angaben gelten für `413c1556`. Pfade ohne Präfix liegen unter
`native/crates/cli/src/cli/`; `engine/…` steht für `native/crates/engine/src/…`.

Bereich R3: MCP-Werkzeug `project`, Schreibprüfung, Hooks (PreToolUse, PostToolUse, Stop mit Sitzungsvermerken),
CLI `se project` (M6, M7, M8). Geändert in dieser Runde: `hook_project_places.rs` (neu, ausgelagert aus
`hook_project.rs`), `hook_project.rs`, `hook_project_stop.rs`, `hook_project_tests.rs`, `mcp/project_tool.rs`,
`mcp/project_tool_tests.rs`, `plugin/assets/SKILL.md`; Engine-Seite der Vermerke `engine/project/core/work.rs`,
`engine/project/core/work_sessions.rs` (neu), Aufrufer in `engine/project/os/shared/start.rs` und `submit.rs`,
`engine/project/os/shared/session_marks_tests.rs` (neu), `member_reply_tests.rs`; Referenz
`docs/refs/project-sync-vorbilder-2026-12-08.md`; Doku `docs/oberflaechen/project-sync.md` (4.5 Nr. 7, C6-10, K-15,
A-28) und `fortschritt.md`.

Arbeitsweise: Das Werkzeug `skill_message` des Arbeitsweise-MCP war in dieser Umgebung nicht aufrufbar (Werkzeugsuche
nach `skill_message` ohne Treffer). Den Lader `adapter.mjs read` habe ich auftragsgemäß nicht ohne eigene Lauf-ID
ausgeführt. Die Prüfung folgt deshalb nur dem Auftrag und `AGENTS.md`.

Grundlage, nicht wiederholt (Angaben des Hauptagenten, 2026-12-08): `cargo check --workspace --all-targets` bei
`0c6cf452` ohne Fehler für Linux und `x86_64-pc-windows-gnu`; die Commits nach `0c6cf452` ändern nur Dokumentation
(gegengeprüft: `git diff --stat 0c6cf452..413c1556 -- native android` ist leer); `python3 native/test-register.py`
meldet 7353 registrierte Tests; rustfmt auf jede geänderte Rust-Datei angewendet. Kein Test lief (Remote-Suite
`.github/workflows/project-sync-task.yml` nicht gelaufen, Kandidat nicht pushbar). Das Verhalten ist aus dem Quelltext
beurteilt. Ich habe nichts gebaut und nichts ausgeführt außer lesenden `git`-, `grep`-, `sed`-, `wc`- und
`cat`-Befehlen und einer Längenmessung der Werkzeugbeschreibung mit `python3 -I` (Textauszug, kein Compiler).

## Urteil

**Urteil: approved**

Offen im Bereich R3 nach Runde 3: P0 = 0, P1 = 0, P2 = 3 (R33-N-01, R33-N-02, R33-N-03). Alle sechs R3-Befunde,
die Runde 2 offen ließ (Rest von R3-N-02, R32-N-01 bis R32-N-05), sind behoben; bei R32-N-02 bleibt ein bewusst
gewählter, in C6-10 dokumentierter Rest (Abschnitt 2). Defekte der Stufe P0 oder P1 (`R33-B-..`) habe ich nicht
gefunden.

## 1. Befunde der Runde 2 und der von Runde 2 offen gelassene Rest der Runde 1

| Befund | Ergebnis | Beleg bei `413c1556` | Test und Registerzeile (`docs/tests/register.tsv`) |
|---|---|---|---|
| R3-N-02 Rest (P2) Satz zu langen Aufrufen für Agenten | **behoben** | Werkzeugbeschreibung `mcp/project_tool.rs:51-52` („`start`, `submit` und `resolve` können länger als 60 s dauern; nach einer Zeitüberschreitung des Aufrufs erst `status` lesen, nicht wiederholen.“); Skill `plugin/assets/SKILL.md:37` (dazu: der abgebrochene Aufruf kann gewirkt haben oder noch laufen). Länge der Beschreibung 1 902 Byte (gemessen), Grenze 2 048 (`mcp/project_tool_tests.rs:59`). `fortschritt.md:269` nennt R3-N-02 jetzt richtig „nur teilweise behoben … Rest in Runde 2“, `:339` den Rest. | `mcp/project_tool_tests.rs:24`, Nadeln `:74-76` für Beschreibung und Skill (Zeile 7254) |
| R32-N-01 (P2) `submit` ohne laufenden Auftrag wird von seinen Konflikten nicht festgehalten | **behoben** (mit der in Abschnitt 2 Nr. 1 beurteilten Abweichung vom Vorschlag der Runde 2) | Hook: `hook_project.rs:222` (`"submit" => Mark::Submit`), `:284-286`, `:309` (Vermerk = `order_key()`, sonst offen −1: in `Idle` −1, in `Conflicts` die Konfliktnummer K). Engine: `engine/project/core/work_sessions.rs:97-110` (`bind_submitting`: in `Conflicts` alle Vermerke mit K → N, dann offene Vermerke wie `bind_starting`); Hauptgerät `engine/project/os/shared/submit.rs:200-206` (unter Projekt- und Store-Sperre, vor `Submitting{N}` `:214`), Mitglied `:322-330` (unter der Store-Sperre in `publish_own`, `member_state.rs:88`). Konflikte der Abgabe tragen N (`submit.rs:239`, `member_reply.rs:151`). Fehlerfall der Runde 2 nachgespielt: `Conflicts` K=7, Sitzung A Vermerk 7, `submit` → `bind_submitting(N)` A → N → `Conflicts` mit N → Stop hält A. `submit` aus `Idle` → A −1 → gebunden an N → `Submitting{N}` hält A, auch wenn die Abgabe danach unterbricht. | `hook_project_tests.rs:148`, Fall `:232-248` (Zeile 7256); Engine `engine/project/os/shared/session_marks_tests.rs:138` `project_sync_task_submit_keys_its_conflicts_and_binds_its_sessions`, Fall `:176-197` (Hauptgerät aus `Conflicts`), `:210-227` (Mitglied aus `Idle`) (Zeile 7352). Lücke: R33-N-02. |
| R32-N-02 (P2) offener Startvermerk von jedem Start gebunden, ohne Altersprüfung | **behoben im verlangten Mindestumfang**; Rest als Grenze C6-10 dokumentiert (keine A-Nummer) | Altersprüfung beim Binden: `work_sessions.rs:52-54` (`SessionMark::is_open`: −1 und jünger als `STARTING_MAX_MS`), `:80-88` (`bind_starting` verwirft ältere offene Vermerke statt sie zu binden); dieselbe Frist im Stop-Hook über `is_open` (`hook_project_stop.rs:154-161`); eine Konstante statt zwei (`work_sessions.rs:19`, die alte Kopie in `hook_project_stop.rs` ist entfernt). Die Frist bleibt 1 h mit Begründung im Code (`work_sessions.rs:14-18`: der Hook vermerkt vor der Berechtigungsabfrage des Hosts) und in `docs/oberflaechen/project-sync.md:302` (C6-10: Bindung bis 1 h durch jeden Start oder jede Abgabe auf dem Gerät, Desktop, Android, CLI oder andere Sitzung; Folge: zu Unrecht festgehalten, frei mit `wait` oder nach 8 Blockaden). Nicht umgesetzt: Bindung nur durch den Start der eigenen Sitzung (Vorschlag der Runde 2, „z. B.“). | `session_marks_tests.rs:73` `project_sync_task_start_binds_only_open_session_marks` (veralteter Vermerk `s-stale`/`m-stale` verworfen `:94`, `:124`) (Zeile 7351); Mitglied-Abgabe `session_marks_tests.rs:212-227` (Zeile 7352). |
| R32-N-03 (P2) Doku, Fortschritt, Kommentar | **behoben** | (1) 4.5 Nr. 7 `docs/oberflaechen/project-sync.md:160` und C6-10 `:302` beschreiben Auftragsnummer im Vermerk, offenen Vermerk −1, Binden durch Start und Abgabe, Konfliktnummer, Entfernen früherer Vermerke, Frist und Folge (Restungenauigkeit: R33-N-03). (2) A-28 `fortschritt.md:128-130` mit `--clear`. (3) `fortschritt.md:269`. (4) `hook_project_stop.rs:15-18` nennt die Codex-Ausführung beider Dateien als Annahme mit Verweis auf Referenz §8. (5) Referenz `docs/refs/project-sync-vorbilder-2026-12-08.md:622` jetzt „## 8.“; keine weitere Fundstelle verweist auf das alte zweite §7 (Suche im Kandidaten). | – (Dokumentation) |
| R32-N-04 (P2) Maskensperre lässt lokale `member_folder`/`hub_folder` aus | **behoben** | `mcp/project_tool.rs:86-89` (`add_member` mit `member_folder` gilt als Aktion mit lokalem Ort), `:120-129` (`join`: Projektordner wie bisher, `hub_folder` mit `Reach::LookTree`; `add_member`: `member_folder` mit `Reach::Tree`), `:156-163` (`guard_other_device`: nur ohne `://` und absolut, also genau der Fall `Spot::Local` in `engine/project/os/shared/members_place.rs:49-50`). Doku K-15 `docs/oberflaechen/project-sync.md:414`. | `mcp/project_tool_tests.rs:210`, Fall `:265-296` (Zeile 7285) |
| R32-N-05 (P2) Engine-Aufrufe ohne Test | **behoben** | Alle Aufrufstellen laufen jetzt durch Engine-Tests: `start.rs:219` (Hauptgerät neu und beitretend, `session_marks_tests.rs:89`, `:103`), `:336` (Mitglied beitretend, `:130`), `:356` (Mitglied neu, `:119`), `submit.rs:204` (`:184`), `:239` (`:165`), `:327` (`:221`), `pair_gate.rs:286` (`:201-208`). Registerzeile 7278 auf `member_reply::follow` eingegrenzt, mit Verweis auf `session_marks_tests.rs`. | Zeilen 7351, 7352, 7278 |

## 2. Die zwei beibehaltenen Entscheidungen

1. **`submit` in `Conflicts` vermerkt die Konfliktnummer K (nicht −1), die Abgabe bindet alle K-Vermerke an N.**
   Tragfähig und dokumentiert.
   - Gegenüber −1 ist K robuster: ein Start aus anderer Quelle während der Abgabe bindet nur −1-Vermerke
     (`work_sessions.rs:80-88`), ein K-Vermerk wird davon nicht übernommen; scheitert die Abgabe vor dem
     Zustandswechsel, hält die Sitzung weiter über die offenen Konflikte, an denen sie sich beteiligt hat (wie ein
     `resolve`-Vermerk seit Runde 1, `hook_project.rs:310`).
   - Das Umbinden der Vermerke anderer Sitzungen von K auf N (`work_sessions.rs:102-108`) erhält deren Festhalten,
     solange dieselben Konflikte offen bleiben; ohne das Umbinden hätte die Abgabe einer Sitzung (oder des Fensters)
     alle übrigen an K beteiligten Sitzungen frei gegeben, obwohl die Konflikte weiter bestehen. Fremde Sitzungen
     werden dadurch nicht neu erfasst: umgebunden wird nur, wer schon über K festgehalten wurde.
   - Kosten: eine abgelehnte oder gescheiterte `submit`-Anfrage in `Conflicts` hält die Sitzung bis zur Lösung der
     Konflikte, `wait` oder 8 Blockaden. Das steht in 4.5 Nr. 7 (`project-sync.md:160`: „Scheitert die Abgabe vor dem
     Zustandswechsel, gilt ein Vermerk mit Konfliktnummer weiter“). Eine ausdrückliche Begründung der Wahl K statt
     −1 steht nirgends; für Nutzer und Agenten genügt die beschriebene Wirkung.
   - Kein Test unterscheidet K von −1 (R33-N-02).
2. **Der offene Startvermerk behält die Frist von 1 h.** Tragfähig und dokumentiert.
   - Die Frist zählt ab dem Vermerk im PreToolUse-Hook, der vor der Berechtigungsabfrage läuft (Claude Code:
     „Permission denials fire `PreToolUse`“, Context7 `/websites/code_claude`, in Runde 2 abgerufen). Eine kurze Frist
     würde einen spät erlaubten eigenen Start nicht mehr binden; die Sitzung könnte dann ohne `submit` enden, und der
     Auftrag bliebe aktiv. Die Engine bindet beim Start früh (Hauptgerät `start.rs:195-219` unter der Store-Sperre vor
     dem Warten auf Halter; Mitglied `:353-356`), die Startdauer verlängert die nötige Frist also nicht.
   - Der verbleibende Fall (Bindung durch einen fremden Start bis 1 h) ist mit Ursache, Frist, Folge und Ausweg in
     C6-10 genannt. Die Begründung „vor der Berechtigungsabfrage“ gilt für Codex nur als Annahme (Abschnitt 8,
     Frage 4).
   - Nicht genannt ist die Gegenseite der Frist: wird ein eigener `start` erst nach mehr als 1 h erlaubt, verwirft der
     Start den Vermerk (`work_sessions.rs:81-82`) und die Sitzung wird von ihrem eigenen Auftrag nicht festgehalten.
     Das ist die bewusste Kehrseite; kein eigener Befund.

## 3. Neue Befunde

Defekte (`R33-B-..`): keine.

### R33-N-01 (P2) – Ein Start während des Wartens einer Abgabe aus `Idle` auf die Projektsperre bindet die Sitzung der Abgabe an einen fremden Auftrag

- Planstelle: C6 „Beteiligte Sitzungen“ (`plan.md:865-869`: „So werden fremde Sitzungen nie über Vermutungen
  festgehalten.“, „Ein Auftrag, der über CLI/Desktop/Android gestartet wurde, hält erst die Sitzungen fest, die danach
  in Arbeitsordnern schreiben.“); Grenze C6-10 (`docs/oberflaechen/project-sync.md:302`); Folge der Behebung von
  R32-N-01.
- Beleg:
  - `submit` in `Idle` vermerkt die Sitzung offen (−1) im PreToolUse-Hook (`hook_project.rs:309`).
  - Das Hauptgerät liest den Zustand vor dem Warten auf die Projektsperre (`engine/project/os/shared/submit.rs:93-97`)
    und wartet bis `RUN_WAIT` = 600 s (`engine/project/os/shared/requests.rs:21`, `submit.rs:98-101`); die Sperre halten auch der Takt
    (`engine/daemon/os/shared/project_tick.rs:267`) und `resolve` (`engine/project/os/shared/resolve.rs:116`).
  - `start` des Hauptgeräts nimmt nur die Store-Sperre, nicht die Projektsperre (`engine/project/os/shared/start.rs:195`), ist in `Idle`
    erlaubt (`engine/project/core/policy.rs:216-223`) und bindet jeden offenen Vermerk (`start.rs:219`,
    `work_sessions.rs:80-88`), auch den der wartenden Abgabe.
  - Danach lehnt `begin_hub` die Abgabe ab (`submit.rs:192-196`: „Während des Wartens auf die Projektsperre wurde der
    Auftrag „…“ begonnen – nicht abgegeben“); der Vermerk bleibt an den fremden Auftrag gebunden.
  - Vor Runde 3 vermerkte der Hook `submit` in `Idle` mit 0 (`git show 3837426b:native/crates/cli/src/cli/hook_project.rs`,
    `Mark::Action` mit `order_key().unwrap_or(0)`); ein Start band ihn nicht.
- Fehlerfall (Zustand → falsches Ergebnis): Hauptgerät `Idle`, ein Takt-Lauf hält die Projektsperre. Sitzung A ruft
  `project submit` (Vermerk −1) und wartet. Der Nutzer startet im Desktop-Fenster einen Auftrag → `bind_starting`
  bindet A an dessen Nummer M. A erhält die Ablehnung; beim Stop hält der Hook A mit „Arbeitsauftrag „…“ ist aktiv und
  diese Sitzung arbeitet daran – erst `project submit` …“, obwohl A den Auftrag weder gestartet hat noch an ihm
  schreibt. Frei mit `wait` oder nach 8 Blockaden; kein Datenverlust. C6-10 nennt als Ursache nur Aufrufe, die „nie
  liefen“, nicht diesen gelaufenen und abgelehnten Aufruf. In `Conflicts` tritt der Fall nicht auf (Vermerk K, den ein
  Start nicht bindet, Abschnitt 2 Nr. 1); auf dem Mitglied nicht (Bindung sofort unter der Store-Sperre,
  `submit.rs:322-330`).
- Verlangte Änderung: Den offenen Vermerk von `submit` von dem des Starts trennen, z. B. eine eigene Marke
  (etwa −2), die nur `bind_submitting` bindet, `bind_starting` nicht (`is_open` und `prune` nehmen beide Werte); dazu
  ein Fall in `session_marks_tests.rs` („offener `submit`-Vermerk, `start_in` → bleibt offen; `submit_in` → gebunden“)
  und die Registerzeile 7351 oder 7352. Alternativ den Fall in C6-10 und 4.5 Nr. 7 nennen.

### R33-N-02 (P2) – Kein Test unterscheidet den Vermerk von `submit` in `Conflicts` (Konfliktnummer) von einem offenen Vermerk

- Planstelle: Abschnitt 2 Nr. 1 (beibehaltene Entscheidung), 4.5 Nr. 7 („Scheitert die Abgabe vor dem
  Zustandswechsel, gilt ein Vermerk mit Konfliktnummer weiter“); `AGENTS.md` „test register“.
- Beleg: Der Hook-Fall `hook_project_tests.rs:239-244` setzt nach `f.action("s-again", "submit")` sofort
  `Submitting{20}`; die Nachbildung der Engine bindet dann K-Vermerke und offene Vermerke gleich
  (`hook_project_tests.rs:55-60` → `work_sessions.rs:97-110`). Würde `hook_project.rs:309` in `Conflicts` −1 vermerken,
  bestünde der Fall unverändert. Der Engine-Test fügt den K-Vermerk selbst ein (`session_marks_tests.rs:161`), prüft
  also das Umbinden, nicht die Wahl des Hooks.
- Fehlerfall: Ändert jemand `hook_project.rs:309` so, dass `submit` auch in `Conflicts` offen (−1) vermerkt (der Vorschlag der Runde 2), hält eine
  abgelehnte `submit`-Anfrage in `Conflicts` die Sitzung nicht mehr, und ein fremder Start bindet sie (R33-N-01 dann
  auch in `Conflicts`) – kein Test schlägt fehl.
- Verlangte Änderung: In `hook_project_tests.rs:241-242` zwischen `action` und `Submitting` prüfen, dass der Vermerk
  von `s-again` gleich `conflict_order` ist und ein Stop (eigene Zugnummer, damit `replay` nicht greift) die Sitzung
  hält; Registerzeile 7256 ergänzen. Die Datei hat 491 Zeilen; der Zusatz braucht vorher eine Auslagerung (Grenze 500).

### R33-N-03 (P2) – 4.5 Nr. 7 beschreibt den Vermerk von `start` ungenau

- Planstelle: R32-N-03 Nr. 1, `AGENTS.md` „documentation hygiene“.
- Beleg: `docs/oberflaechen/project-sync.md:160`: „`project start` vermerkt die Sitzung offen (−1)“. Der Hook vermerkt
  `start` nur ohne laufenden Auftrag offen; in `Active` und `Submitting` trägt der Vermerk die laufende Nummer
  (`hook_project.rs:308`, `work.state.order_seq().unwrap_or(STARTING_ORDER)`).
- Fehlerfall: Ein Leser erwartet, dass ein beitretender `start` während eines Auftrags einen offenen Vermerk mit
  1-h-Frist anlegt, den der nächste Start bindet; tatsächlich hält er sofort.
- Verlangte Änderung: „`project start` vermerkt die Sitzung ohne laufenden Auftrag offen (−1), sonst mit der Nummer des
  laufenden Auftrags“.

## 4. Prüfung der geänderten Stellen auf Rückschritte

| Bereich | Ergebnis | Beleg |
|---|---|---|
| Auslagerung `hook_project_places.rs` | verhaltensgleich | Vergleich der Fassung `3837426b` mit `hook_project_places.rs:17-153`: nur `pub(super)` an `in_work_folder`, `host_places`, `se_targets`, `se_places` und ein Zeilenumbruch; `PATCH_HEADERS`, `own_spelling`, `text`, `patch_paths` unverändert. |
| PreToolUse/PostToolUse, Masken-Hook, Job-Hook, Installation | unverändert bis auf `Mark::Submit` | `hook_project.rs:219-224`, `:307-316`; `hook.rs`, `hook_install.rs`, `hook_managed.rs`, `plugin/codex_hooks.rs` nicht im Diff. |
| Stop-Hook | verhaltensgleich | `prune` (`hook_project_stop.rs:154-161`) nutzt `is_open` mit derselben Frist und Bedingung wie die entfernte lokale Prüfung. |
| Persistierte Bedeutung des Arbeitszustands | verträglich | `SessionMark` nur verschoben (`work_sessions.rs:22-47`, gleiche Felder und `serde`-Vorgaben); −1 jetzt auch aus `submit`; kein neues Feld. Annahme wie in Runde 2: kein veröffentlichtes Release enthält Project Sync. |
| MCP `project` ohne aktive Maskenliste | unverändert | `mcp/project_tool.rs:108-110`; neu ist nur, dass `add_member` mit `member_folder` die Maskenliste liest (`:71-74`, `:86-89`); ein unlesbarer Maskenspeicher ließe schon `prepare` scheitern (Runde 2, Abschnitt 4). |
| MCP `project` mit aktiver Maskenliste | bewusst strenger | Ablehnung nur für lokale absolute `hub_folder`/`member_folder` an geschützten Orten (`:156-163`); Share-Orte und fehlendes `member_folder` wie bisher. |
| Bestehende Sync-Setups, bisync-Walk und Baseline, Wiederholungen, Backups, Konfliktkopien | nicht berührt | Die R3-Teile in `start.rs`, `submit.rs` schreiben nur `WorkFile.sessions`; `submit.rs` sonst Bereich R1/R4 (`472cc7b6`). |
| Abbruch | unverändert | `mcp/project_tool.rs:67-77`, `project_cli.rs` nicht im Diff. |
| Nebenläufigkeit, Sperrreihenfolge | in Ordnung | Projektsperre vor Store-Sperre: `submit.rs:98-103` → `begin_hub` `:183`; `finish_hub` `:226` (`update_work`) unter der Projektsperre. Nur Store-Sperre: Hook `hook_project.rs:330` (5 s), Stop `hook_project_stop.rs:74`, Start `start.rs:195`, `:324`, Mitglied-Abgabe `member_state.rs:88`. Keine Stelle nimmt die Projektsperre unter der Store-Sperre. Rennen zwischen Start und wartender Abgabe: R33-N-01. |
| Windows/Linux/Android | in Ordnung | Kein `cfg` in den neuen Engine-Teilen; `guard_other_device` nutzt `Path::is_absolute` wie `members_place.rs:49`, also dieselbe Plattformregel. Android hat weder Hook noch CLI; seine Starts und Abgaben binden offene Vermerke des Geräts (C6-10 nennt Android). |

## 5. Projektregeln der geänderten Dateien

- Schichten: `work_sessions.rs` nutzt nur `super::{WorkFile, WorkState}` und `serde`; `session_marks_tests.rs`,
  `start.rs`, `submit.rs` nennen kein Modul von `cli` oder `gui` (Suche nach `crate::cli`, `crate::gui`,
  `smart_explorer_cli`, `smart_explorer_gui`: keine Treffer). `hook_project.rs` greift abwärts auf `crate::project`.
- `core/`: `engine/project/core/work_sessions.rs` und `work.rs` ohne `cfg`, `std::os`, `windows` (Suche ohne Treffer).
- `unwrap`/`expect`/`panic!` in Produktionspfaden: keine in `hook_project.rs`, `hook_project_places.rs`,
  `hook_project_stop.rs`, `mcp/project_tool.rs`, `work_sessions.rs`, `work.rs`, `start.rs`, `submit.rs` (Suche ohne
  Treffer). `expect`/`panic!` stehen nur in Tests (`project_tool_tests.rs:289`, `session_marks_tests.rs:223`).
- Größen (`wc -l`, `wc -c`): `hook_project.rs` 362 Z./13 023 B, `hook_project_places.rs` 153/5 300,
  `hook_project_stop.rs` 269/10 518, `hook_project_tests.rs` 491/18 963, `mcp/project_tool.rs` 240/10 454,
  `mcp/project_tool_tests.rs` 302/11 573, `engine/project/core/work.rs` 370/12 756, `work_sessions.rs` 147/5 887,
  `start.rs` 410/15 232, `submit.rs` 381/13 640, `session_marks_tests.rs` 229/8 720, `member_reply_tests.rs` 66/2 394 –
  alle unter 500 Zeilen und 50 KiB. `hook_project_tests.rs` steht 9 Zeilen vor der Grenze (Folge für R33-N-02).
- Testregister: jeder neue oder geänderte Test `project_sync_task_*` des Bereichs hat genau eine Zeile (7254, 7256,
  7278, 7285, 7351, 7352; je `grep -c` = 1). Keiner trägt `#[ignore]`; sie brauchen keine Umgebung einer eigenen Suite
  über die der übrigen `test_pair`-Tests hinaus (App-Datenordner, Aufräumen mit `cleanup`).

## 6. Neue und geänderte Tests gegen ihre Registerzeile

| Test | Zeile | Prüft der Test, was die Zeile sagt? |
|---|---|---|
| `mcp/project_tool_tests.rs:24` `project_sync_task_tools_list_offers_project_with_the_guide` (geändert) | 7254 | ja für den neuen Teil: beide Nadeln „länger als 60 s“ und „erst `status` lesen, nicht wiederholen“ in Beschreibung und Skill (`:74-76`; beide Texte enthalten sie, `project_tool.rs:51-52`, `SKILL.md:37`). Unverändert teilweise wie in Runde 2: von den Grenzen des Einfrierens prüft er in der Beschreibung nur den Shell-Satz (`:93`). |
| `hook_project_tests.rs:148` `project_sync_task_hook_stop_holds_only_taking_part_sessions` (geändert) | 7256 | ja: aus `Conflicts` hält die Konfliktmenge der eigenen Abgabe (`:239-244`), aus `Idle` die laufende Abgabe (`:245-248`); nachgespielt mit den Nummern K = 2, N = 20 und 30. Die Engine bleibt im Testaufbau nachgebildet (`:50-69`); ihre Aufrufe prüfen 7351/7352. Die Wahl K statt −1 prüft er nicht (R33-N-02; die Zeile behauptet sie nicht). Die älteren Fälle `:197-216` gelten mit `Mark::Submit` weiter (Vermerk in `Active` = laufende Nummer). |
| `engine/project/os/shared/member_reply_tests.rs:37` `project_sync_task_member_conflicts_keep_the_submitted_order` (geändert) | 7278 | ja: nur `follow` (Konfliktnummer 5, beibehalten, eigene Nummer aus `Idle`, kein Vermerk hält); der entfernte direkte Aufruf von `bind_starting` ist durch 7351 ersetzt. |
| `mcp/project_tool_tests.rs:210` `project_sync_task_mask_lock_checks_the_folders_and_files_project_names` (geändert) | 7285 | ja: `member_folder` innen und umfassend abgelehnt, auch mit Leerzeichen (`:275-278`); eigener Ordner, `share://direct/…` und fehlender Ort erlaubt (`:279-285`); `hub_folder` an einem Ort der Leseliste abgelehnt, ein freier Ort erlaubt (`:286-296`). „Share-Orte nicht“ prüft er nur für `add_member`. |
| `engine/project/os/shared/session_marks_tests.rs:73` `project_sync_task_start_binds_only_open_session_marks` (neu) | 7351 | ja: Hauptgerät neu (`:89-96`) und beitretend (`:98-108`), Mitglied neu (`:111-124`) und beitretend (`:125-133`) über `start_in`; veralteter offener Vermerk verworfen, Vermerk eines früheren Auftrags (4) unverändert und nicht haltend. |
| `engine/project/os/shared/session_marks_tests.rs:138` `project_sync_task_submit_keys_its_conflicts_and_binds_its_sessions` (neu) | 7352 | ja: Abgabe mit Konflikten → `conflict_order` = Auftragsnummer, hält nur deren Sitzung (`:155-174`); Abgabe aus `Conflicts` → neue Nummer, offener und K-Vermerk gebunden, fremder Vermerk 4 unverändert (`:179-197`); `record_conflicts` aus `Idle` → eigene Nummer, hält keinen (`:201-208`); Mitglied aus `Idle` → offener Vermerk gebunden, veralteter verworfen (`:213-227`). Dass die zweite Abgabe denselben Konflikt wieder meldet, setzt dasselbe voraus wie `resolve_tests.rs:369` (Abgabe in `Conflicts` behält den Konflikt). |

## 7. Beobachtung außerhalb des Bereichs R3 (ohne Befundnummer, für den Eigner von `472cc7b6`)

`submit.rs:103` bildet jeden Fehler von `begin_hub` auf `Stop::Refused` ab („Nothing changed“, `:173-174`). Scheitert
aber `freeze::clear_hub_marks` (`:216`), ist `Submitting{N}` schon gespeichert (`:215`); der Aufrufer erhält den
Fehlertext ohne „– Abgabe erneut aufrufen (`project submit`)“ (`:147` statt `:150-153`). Für den Bereich R3 ohne
Folge: die Vermerke sind an N gebunden, `Submitting` hält die Sitzung mit „Ergebnis mit `project status` abwarten“,
und `status` zeigt die unterbrochene Abgabe (A-49).

## 8. Externe Verträge und offene Fragen

Externe Verträge (Code gegen `docs/refs/project-sync-vorbilder-2026-12-08.md`): unverändert gegenüber Runde 2
Abschnitt 8; der Kommentar `hook_project_stop.rs:15-18` stimmt jetzt mit Referenz `:647-651` überein (Annahme).

Offene Fragen:

1. Beendet die Ablehnung einer Berechtigungsabfrage in Claude Code den Zug ohne `Stop`? Weiter offen (Referenz
   `:111-112` belegt nur Unterbrechung und API-Fehler); davon hängt ab, wie oft der in C6-10 dokumentierte Rest eintritt.
2. Sendet Codex bei Ablauf von `tool_timeout_sec` eine MCP-Abbruchmeldung? Weiter offen (Referenz `:652-654`).
3. Führt Codex Hooks aus `config.toml` und `requirements.toml` gemeinsam aus? Weiter Annahme (Referenz `:647-651`).
4. Läuft der PreToolUse-Hook von Codex für ein MCP-Werkzeug vor einer Freigabeabfrage? Die Begründung der 1-h-Frist
   (`work_sessions.rs:17-18`, C6-10) ist für Claude Code belegt, für Codex nicht nachgelesen.

## 9. Gelesene Dateien

- Auftrag `/tmp/aw/t2r3/full_r3.md`.
- Planung: `docs/plaene/2026-12-08-project-sync/vier-augen-umsetzung-review-r3-runde2.md` (ganz),
  `fortschritt.md` (`:100-140`, `:260-359`, Suchen), `plan.md` (`:838-876`), `suite-zuordnung.md` (`:279-320`,
  `:437-452`, Suchen).
- Doku und Referenz: `docs/oberflaechen/project-sync.md` (Kopf `:1-8`, 4.5 `:147-162`, C6 `:291-302`, A-24 bis A-28
  `:356-360`, K-15 `:414`, Ablagen `:432-433`, Suchen nach Codezeilen), `docs/refs/project-sync-vorbilder-2026-12-08.md`
  (Überschriften, `:622-660`), `docs/superpowers/plans/2026-09-25-android-apk/api.md` (Suche §4.17, Sitzungen),
  `docs/tests/register.tsv` (Zeilen 7254, 7256, 7278, 7285, 7351, 7352; Diff).
- Code R3 (unter `native/crates/cli/src/cli/`): `hook_project.rs` (ganz), `hook_project_places.rs` (`:1-40`, Vergleich
  mit `3837426b`), `hook_project_stop.rs` (ganz), `hook_project_tests.rs` (`:1-248`, `:325-365`, Suchen),
  `mcp/project_tool.rs` (ganz), `mcp/project_tool_tests.rs` (`:20-100`, Diff), `mcp/mask_layer_guard.rs` (`:36-100`),
  `project_cli.rs` (`:158-182`, `:412-422`), `plugin/assets/SKILL.md` (Diff).
- Engine: `project/core/work.rs` (Diff, `:86-125`, `:246-260`), `project/core/work_sessions.rs` (ganz),
  `project/core/policy.rs` (`:216-230`), `project/os/shared/start.rs` (`:120-407`), `submit.rs` (ganz),
  `session_marks_tests.rs` (ganz), `member_reply.rs` (`:60-160`), `member_reply_tests.rs` (ganz), `pair_gate.rs`
  (`:240-290`), `members_place.rs` (`:1-80`), `member_state.rs` (`:80-97`), `test_pair.rs` (`:1-140`),
  `resolve_tests.rs` (`:130-200`, `:340-400`), `service.rs` (Diff); Suchen nach `with_project_lock`, `RUN_WAIT`,
  `bind_starting`, `bind_submitting`, `key_conflicts`, `conflict_order`, `STARTING_ORDER`, `STARTING_MAX_MS`.
- Git: `git log --oneline 3837426b..413c1556`, `git diff --stat`, `git show 0c6cf452` (Nachricht).
