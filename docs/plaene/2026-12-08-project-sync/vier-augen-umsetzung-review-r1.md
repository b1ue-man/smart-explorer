# Project Sync – Vier-Augen-Prüfung, Tor 2 (Umsetzungsprüfung), Bereich R1

Stand: 2026-12-08. Prüfer: unabhängiger Prüfagent (delegierte Prüfung, keine Änderung an Produktcode).

**Urteil: revisions**

Grund: ein offener P1-Befund (R1-B-01). Kein P0-Befund. 15 P2-Befunde und -Hinweise.

## 0. Rahmen

- Kandidat: `main`, Commits `9856e813..35732f0c4ba01b0a1c2b179d599e8a33ced30b0b` (lokal, nicht gepusht).
- Bereich R1: Engine-Kern (`engine/src/project/core/`), Projektdateien und Signaturen, Speicher (`store`), Lesecache,
  Sicht `project://`, Host-Tor des Share-Hosts und Freigabeprüfung, Mitgliedsstatus; Meilensteine M1, M2, M3;
  Statuswarnungen W-1 bis W-8, soweit sie in diesen Dateien liegen.
- Prüfgrundlage: `auftrag.md`, `plan.md` (Fassung 8), `vier-augen-plan-review-7.md` §2 und §7, `fortschritt.md`,
  `docs/oberflaechen/project-sync.md`, `AGENTS.md`.
- Arbeitsweise: Das MCP-Werkzeug `skill_message` war in dieser Umgebung nicht vorhanden (ToolSearch ohne Treffer). Der
  Lader `adapter.mjs read` wurde laut Auftrag nicht ausgeführt (keine eigene Lauf-ID). Die Prüfung folgt deshalb nur
  diesem Auftrag und `AGENTS.md`.
- Übernommene Belege des Hauptagenten (nicht wiederholt): `cargo check --workspace --all-targets` Linux und
  `x86_64-pc-windows-gnu` ohne Fehler; die sechs gemeldeten Warnungen bestehen unverändert bei `9856e813`;
  `python3 native/test-register.py` meldet 7276 registrierte Tests; rustfmt auf jede geänderte Rust-Datei angewendet.
  Kein Test lief. Alle Verhaltensaussagen unten stammen aus dem Lesen des Codes; Zeilenangaben gelten für den
  Kandidaten.
- Eigene Prüfmittel: nur lesend (`git diff`, `git show`, `git log`, `grep`, `wc`, `sed`, `cat`). Keine Builds, keine
  Tests.

## 1. Befunde

Schweregrade: P0 = Datenverlust oder Sicherheitsbruch; P1 = Planabweichung mit falschem Verhalten im Normalfall;
P2 = Randfall, Aufwand, Dokumentation oder Testabdeckung.

### Defekte

**R1-B-01 (P1) – Mehrdeutige Build-Namen direkt unter einem Arbeitsordner `src` (oder unter einem Arbeitsordner in
einem Ordner `src`) werden vom Abgleich ausgeschlossen, obwohl sie in einem Ordner namens `src` liegen.**
- Planabschnitt: C3 „Eingebaute Ausschlüsse“ („mehrdeutige Build-Ausgaben `target`, `build`, `bin`, `obj`, `dist` **nur
  außerhalb eines Ordners namens `src`** … `native/src/bin/se.rs` bleibt gesynct“, Tor-1-Befund B-04); M1-Abnahme
  „`native/src/bin/se.rs` nicht ausgeschlossen“.
- Beleg: Der eingebaute Wiedereinschluss ist `!**/src/**/<name>` (`engine/src/project/core/rules.rs:163`). Jedes
  verwaltete Setup hat den Arbeitsordner als Wurzel (`engine/src/project/os/shared/jobs.rs:83-92`, Seite A
  `folder_location(&record.root, folder)`), die Regeln entscheiden also über den Pfad relativ zum Arbeitsordner
  (bestätigt durch `engine/src/project/os/shared/ambiguous.rs:9-10` und den Test
  `engine/src/project/os/shared/ambiguous_tests.rs:56-59`: „in the work folder `src` the top `bin` is left out“). Der
  relative Pfad `bin` enthält kein `src`, also trifft `**/bin` (Ausschluss) und `!**/src/**/bin` nicht. Der M1-Test
  `engine/src/project/core/rules_tests.rs:20-21` prüft `native/src/bin/se.rs` nur relativ zur Projektwurzel, also nur
  für den Arbeitsordner `.`.
- Fehlerszenario: Projekt mit Arbeitsordner `src` (der vom Nutzer beschriebene „Skript-Ordner“) oder `native/src`.
  Datei `src/bin/tool.rs` (Rust-Binärziel) bzw. `src/build/…`, `src/dist/…` auf dem Hauptgerät → wird nie auf ein
  Mitglied übertragen; Änderungen an beiden Seiten laufen auseinander, `submit` meldet keinen Konflikt. Einziger
  Hinweis ist die Zeile `src/bin – mit `!/bin` einschließen` in `status.ambiguous`. Kein Datenverlust, aber der
  Abgleich der Quelltexte, den T3 und B-04 verlangen, findet im typischen Aufbau nicht statt.
- Verlangte Änderung: Die Bedingung „liegt in einem Ordner namens `src`“ auf den projektrelativen Pfad anwenden. Zum
  Beispiel erzeugt `jobs::wanted` je Arbeitsordner die Regeln, und für einen Arbeitsordner, dessen projektrelativer Pfad
  einen Bestandteil `src` hat, wird der eingebaute Wiedereinschluss zu `!<name>` und `!**/<name>` (weiterhin vor den
  Projektregeln in `keep`, damit Projektregeln gewinnen). `ambiguous::search` muss dieselben Regeln je Arbeitsordner
  verwenden. Testfälle: Arbeitsordner `src` → `bin/x.rs` nicht ausgeschlossen; Arbeitsordner `native/src` → `bin`
  nicht ausgeschlossen; Arbeitsordner `native` → `target` ausgeschlossen, `src/bin` nicht. Den Test
  `ambiguous_tests.rs:56-59` entsprechend umkehren. Falls die Planung dieses Verhalten bewusst will, ist es als
  Abweichung `A-..` mit Folge für Nutzer und Agenten zu dokumentieren und der C3-Satz zu berichtigen.

**R1-B-02 (P2) – `status.overlapping` übersieht Nutzer-Setups in einem Unterordner, wenn der Arbeitsordner `.` ist.**
- Planabschnitt: C4 „Grenzen“ („`status` warnt bei gespeicherten Setups ohne `project`, deren lokaler Ort in einem
  Arbeitsordner liegt oder einen enthält“).
- Beleg: `engine/src/project/os/shared/service.rs:303-306` vergleicht mit `policy::within(&rel, folder, fold)` und dem
  ungewandelten Arbeitsordner. `validate_work_folders` speichert den ganzen Ordner als `"."`
  (`engine/src/project/core/policy.rs:264-268`); `within` behandelt nur die leere Zeichenkette als „ganzer Ordner“
  (`policy.rs:118`).
- Fehlerszenario: Arbeitsordner `.`, Nutzer-Setup mit Quelle `<projekt>/docs` → `rel = "docs"`; `within("docs", ".")`
  und `within(".", "docs")` sind beide falsch → keine Warnung. Nur ein Setup genau auf der Projektwurzel oder darüber
  wird gemeldet.
- Verlangte Änderung: den Arbeitsordner vorher normalisieren (`policy::normalize(folder)`, wie `path_facts` über
  `folder_key`), Testfall „Arbeitsordner `.`, Setup auf `docs` → gemeldet“.

**R1-B-03 (P2) – Der Cache-Feger kann eine gerade abgerufene Datendatei löschen, bevor ihre Beschreibung geschrieben
ist.**
- Planabschnitt: C2 „Zeitcache“ (eine nicht mehr genannte Datendatei entfernt das Aufräumen).
- Beleg: `engine/src/project/os/shared/cache.rs:131` benennt die Stufe in `<key>.<nonce>.data` um, erst danach schreibt
  `:142` die Beschreibung. `sweep_dir` löscht jede Datendatei, die keine gültige Beschreibung nennt (`cache.rs:222-225`),
  ohne Altersgrenze (Stufen haben eine, `:227-236`). Der Feger läuft in jedem lesenden Prozess minütlich
  (`cache.rs:255-267`) und im Projekt-Takt.
- Fehlerszenario: Faden A hat `.data` umbenannt; der Feger (Faden B oder anderer Prozess) liest das Verzeichnis, findet
  keine Beschreibung und löscht die Datei; A schreibt die Beschreibung, `open_private_file(&data)` (`:143`) scheitert
  mit `NotFound` → der Lesevorgang des Agenten scheitert, die Beschreibung verweist auf eine fehlende Datei (der nächste
  Lesevorgang holt neu). Kein Datenverlust.
- Verlangte Änderung: die Datendatei vor dem Umbenennen öffnen und diesen Griff zurückgeben, oder nicht genannte
  Datendateien erst nach einer Altersgrenze (wie Stufen, `SWEEP_EVERY`) entfernen.

**R1-B-04 (P2) – Ein verkürzter Abruf wird als gültiger Cache-Eintrag mit der Größe der Quelle gespeichert.**
- Planabschnitt: C2 „Zeitcache“ („Wiederverwendung nur bei gleicher Größe und Zeit der Quelle“).
- Beleg: `cache.rs:128` `io::copy` prüft die Anzahl der Bytes nicht gegen `remote.size`; `:135` speichert
  `size: remote.size`.
- Fehlerszenario: Ein Share-Lesestrom endet vorzeitig ohne Fehler (Annahme, Share-Client nicht gelesen: ein
  abgebrochener Strom meldet sich nicht in jedem Fall als Fehler) → jeder weitere Lesevorgang bis zum Ablauf (Vorgabe
  15 min) liefert die verkürzte Datei.
- Verlangte Änderung: kopierte Bytes mit `remote.size` vergleichen; bei Abweichung Stufe verwerfen und Fehler melden.

**R1-B-05 (P2) – Unter Windows lehnt die Sicht `..` nur zwischen `/` ab; `..\` mit Rückstrich verlässt beim Lesen den
eigenen Projektordner.**
- Planabschnitt: C2 („`..` wird abgelehnt“, Oberflächendokument Zeile 24), `AGENTS.md` „Recursive … never … out of
  the authorized root“ sinngemäß für Pfadgrenzen.
- Beleg: `engine/src/project/core/locator.rs:75` und `engine/src/project/os/shared/backend.rs:305-320` (`clean`)
  zerlegen nur an `/`. `backend.rs:192-194` hängt den Rest an `record.root` und übergibt ihn an das `LocalBackend` der
  eigenen Wurzel (`backend.rs:162`). Annahme (nicht gelesen): `LocalBackend` öffnet den übergebenen absoluten Pfad, ohne
  ihn auf seine Wurzel zu begrenzen. Schreiben ist nur zufällig geschützt: `policy::normalize` zerlegt auch an `\`
  (`policy.rs:88`) und ein Aufstieg über die Wurzel wird zu `project_data` → Ablehnung mit der irreführenden Meldung über
  `.se-project`.
- Fehlerszenario: `se cat project://demo/..\..\Users\x\geheim.txt` unter Windows liest eine Datei außerhalb des
  Projektordners über die Projektsicht. Es ist keine Rechteausweitung (dasselbe Konto liest die Datei auch lokal), aber
  die zugesagte Grenze der Sicht hält nicht; der Maskenschutz bekommt `local_path` mit `..\` (`backend.rs:185-190`).
- Verlangte Änderung: in `locator::parse` und `backend::clean` an `/` und `\` zerlegen (oder `\` ablehnen) und `..`
  in beiden Formen ablehnen; Testfall mit `..\`.

**R1-B-06 (P2) – Nachprüfungen nach einer abgeschlossenen Operation enthalten jetzt das Host-Tor; eine bereits
ausgeführte Änderung wird dem anderen Gerät als „Eingefroren“ gemeldet.**
- Planabschnitt: C4 „Schutz im Share-Host“, „Nebenläufigkeit im Share-Host“; Matrix „Share-Host … Ergebnis wie
  bisher“.
- Beleg: Nach der eigentlichen Operation rufen diese Stellen erneut `self.write(…)`, das jetzt das Tor enthält:
  `engine/src/share/core/fs_guard_extensions.rs:34` (`create_dir_exclusive`), `:46` (`rename_reserved_directory`),
  `:96` (`replace_staged_reversible`), `:133` (`confirm_namespace`); `engine/src/share/core/fs_guard_backend.rs:243`
  (`server_copy_to_stage`), `:406` (`put_batch`). Vor dem Kandidaten prüften sie nur Sitzung und Rechte (Widerruf
  beendet die Übertragung).
- Fehlerszenario: Das Hauptgerät schreibt per `put_batch` 256 neue Dateien in den Arbeitsordner von X; während der
  Übertragung speichert X mit `start` den Zustand `Active`. Die Dateien sind veröffentlicht, die Nachprüfung
  `fs_guard_backend.rs:406` liest `Active` und meldet `FsErrorKind::Frozen` → der Client wertet das ganze Paket als
  gescheitert und kennt die veröffentlichten Namen nicht (bei belegtem Namen „name (2).ext“, `storage/src/vfs/core/
  batch.rs:28-30`). Folge: Lauf endet „eingefroren“, nach `submit` sieht der nächste Lauf die Dateien als neu auf X
  (bei Nummernnamen als zusätzliche Datei, die zum Hauptgerät zurück übertragen wird). Kein Datenverlust.
- Verlangte Änderung: Nachprüfungen über `write_ungated` (Sitzung, Rechte, private und Systempfade ohne Tor); das Tor
  wirkt vor der Operation und hält die Sperre bis zu ihrem Ende, das genügt für die Zusage „jede vorher zugelassene
  Operation ist beendet“.

**R1-B-07 (P2) – `put_batch` hält je Eintrag einen eigenen Dateigriff der Host-Sperre.**
- Planabschnitt: C4 „Nebenläufigkeit im Share-Host“ (Halter je Operation).
- Beleg: `fs_guard_backend.rs:399` sammelt einen `Hold` je Eintrag; jeder `HostWriteHold` öffnet je berührtem Projekt
  eine eigene Datei (`engine/src/project/os/shared/host_gate.rs:134-137`, `:187-198`). Ein Paket hat bis zu 256
  Dateien (`engine/src/share/core/batch_wire.rs:20`).
- Fehlerszenario: Gewöhnlicher Abgleich des Hauptgeräts in einen Arbeitsordner von X (Zustand `Idle`) mit mehreren
  gleichzeitigen Paketen → je Paket bis zu 256 offene Griffe im Dienst von X, zusätzlich je Eintrag ein `read_dir`,
  Öffnen, `flock`, Lesen von `<id>.work.json` und Ordneridentitäten. Unter Linux hebt der Share-Host die weiche Grenze
  auf die harte an (`engine/src/share/os/linux_os/proc_net_tcp.rs:466-482`); unter Android gilt die harte Grenze des
  Systems (Annahme: 32 768). Ein Erschöpfen ergibt „Projektzustand nicht lesbar“ (`host_gate.rs:190`) und
  `PermissionDenied` für das ganze Paket.
- Verlangte Änderung: Halter je Operation zusammenfassen (ein Griff je Projekt für alle Einträge), etwa indem
  `all_held` die Projekte vereinigt oder das Tor einmal mit allen Pfaden prüft.

**R1-B-08 (P2) – Signaturprüfung nutzt den ersten angenommenen Direktkontakt mit der Geräte-ID; die zugesagte
Statusmeldung weiterer Kontakte fehlt.**
- Planabschnitt: C1 „Signierte Projektdateien“ (Leser prüft mit dem Schlüssel seines Direktkontakts).
- Beleg: `engine/src/project/os/shared/share_keys.rs:96-101` (`find` = erster Treffer). Der Kommentar
  `share_keys.rs:74` sagt „the first is used, `status` names the others“; `contacts_of` hat keinen Aufrufer
  (`grep contacts_of(` im Workspace: nur die Definitionen `share_keys.rs:75`, `env.rs:57`). Die Geräte-ID ist eine
  zufällige UUID der Identität (`engine/src/share/core/identity.rs:87-88`) und bleibt bei einer Identitätsreparatur
  erhalten (`identity_repair.rs:220-228`), der Schlüssel nicht.
- Fehlerszenario: Mitglied X wurde neu gekoppelt (neuer Schlüssel, gleiche Geräte-ID); der alte, noch angenommene
  Kontakt steht zuerst → jede Datei von X wird als „Signatur ungültig“ verworfen; Läufe der Paare von X starten nie
  (Zustand „nicht lesbar“), `status` nennt nur verworfene Dateien, nicht die Ursache.
- Verlangte Änderung: entweder alle angenommenen Kontakte mit dieser Geräte-ID prüfen und `status` bei mehr als einem
  warnen (mit Namen), oder mindestens die Warnung in `status`/`connection` umsetzen und den Kommentar berichtigen.

**R1-B-09 (P2) – Abnahmefälle von B7-02 und N7-02 fehlen in der Suite.**
- Planabschnitt: Tor-1-Auflagen B7-02 (Suite-Fälle „Bereichsupload über `start` hinweg → Zieldatei unverändert, Stufe
  entfernt“, „Fähigkeitsabfrage während `Active` → unveränderte Fähigkeiten“), N7-02 (Drahtweg über
  `CopyPastePeerFixture`).
- Beleg: `engine/src/share/core/fs_guard_gate_task_tests.rs` enthält drei Tests (`:122`, `:161`, `:181`); keiner ruft
  `write_range`/`finish` der Bereichsstufen oder `staged_write_capabilities`/`probe_staged_write_capabilities`/
  `mount_path_capabilities`. Der Drahtweg wird über `response()` und `into_io` direkt geprüft (`:181-207`), nicht über
  einen Share-Host im Prozess. `engine/src/project/os/shared/host_gate_tests.rs` prüft das Tor ohne Share-Host.
- Folge: Die Umsetzung (`server_stage_ranges.rs:380`, `:388`; `fs_host_policy.rs:161`) ist im Code richtig, aber
  ohne Abnahmesignal in der einen Suite.
- Verlangte Änderung: die beiden B7-02-Fälle als `project_sync_task_*`-Tests ergänzen (Bereichsstufe: Bereich
  annehmen, Zustand `Active` setzen, nächster Block abgelehnt, Abschluss abgelehnt, Zieldatei unverändert; Fähigkeiten
  vor und während `Active` gleich), Zeilen in `docs/tests/register.tsv`.

**R1-B-10 (P2) – Das Oberflächendokument widerspricht dem Code und ist nicht eingecheckt.**
- Planabschnitt: `AGENTS.md` „documentation hygiene“; Auftrag (b) „Wirkung dokumentiert“.
- Beleg: `docs/oberflaechen/project-sync.md` ist im Arbeitsbaum unversioniert (`git status`: `?? docs/oberflaechen/
  project-sync.md`), also nicht Teil des Kandidaten. Inhaltlich: C3-13/W-1 (Zeile 236, 354) beschreibt „bis 4 Ebenen …
  ohne Eintragsgrenze, ohne Abbruchmeldung und ohne Hinweistext“, der Code sucht bis Tiefe 6 mit 10 000 Einträgen,
  Abbruchmeldung und Hinweis (`ambiguous.rs:16-19`, `:67-71`, `:86-90`; A-32). W-6 (Zeile 359) sagt, `status` prüfe
  keinen Kontakt; `connection.rs:169-229` tut es (A-36). C4-5 (Zeile 246) sagt, ob der Walk Stufennamen überspringt, sei
  nicht nachgelesen; `storage/src/vfs/core/staging_names.rs:28-34` (`is_staging_name`) belegt, dass der Walk sie als
  eigene Dateien meldet. Zeilenverweise wie `service.rs:317` (`ambiguous`), `:362` (`overlapping`) stimmen nicht mehr
  (heute `service.rs:194`, `:291`).
- Verlangte Änderung: W-1, W-6, W-7 und C4-5 an den Code angleichen, Zeilenverweise erneuern, Datei mit dem
  Kandidaten committen.

### Hinweise

**R1-N-01 (P2) – Das Host-Tor berechnet bei jedem Schreiben in eine lokale Freigabe die Ordneridentitäten aller
Vorfahren, sobald irgendein Projekt registriert ist.**
- Planabschnitt: C4 „Kosten ohne Projekt“ (nennt nur den Fall ohne Projekt).
- Beleg: `host_gate.rs:132` baut `Target::new` vor jeder Projektprüfung; `:356` ruft `directory_key` für jeden
  Vorfahren des wirksamen Pfads; `touches` ruft `directory_key` je Arbeitsordner (`:388`). Der Schutzgang beim Löschen
  eines Ordners ruft das Tor je Kind (`engine/src/share/os/shared/fs_host_destructive.rs:39`).
- Folge: Ein Gerät mit einem Projekt zahlt bei jeder Schreibanfrage in jede Freigabe (auch weit außerhalb des Projekts)
  etwa Tiefe-plus-Arbeitsordner Verzeichnisöffnungen; beim rekursiven Löschen eines großen Baums je Eintrag.
- Empfehlung: Vorfilter über die Schreibweise (aufgelöster Projektordner ist Präfix des wirksamen Pfads oder umgekehrt)
  vor dem Identitätsvergleich; Identitäten der Arbeitsordner im zwischengespeicherten Projekteintrag halten.

**R1-N-02 (P2) – Zwei Fälle, in denen das Tor offen bleibt.**
- Planabschnitt: B7-03 („`None` → Vergleich mit dem angegebenen Pfad; bei Mehrdeutigkeit Ablehnung“), B7-03 Nr. 5.
- Beleg: (1) `host_gate.rs:360` `normalize(path)` liefert `None` bei einem Aufstieg über die Wurzel; `spelled_within`
  (`:423-428`) ergibt dann `false` → zugelassen statt abgelehnt. Erreichbar nur, wenn kein Vorfahre des Pfads
  auflösbar ist (`fs_host_policy.rs` `effective`), unter Unix praktisch nie. (2) Ein unlesbarer Projekteintrag
  (`<id>.conf`) landet in `ProjectLoad.broken` (`store.rs:106-109`) und wird vom Tor nicht berücksichtigt
  (`host_gate.rs:237`): dessen Arbeitsordner sind dann ungeschützt, auch bei `Active`.
- Empfehlung: (1) `None` als „berührt“ werten; (2) bei kaputtem Eintrag Schreiben unterhalb seines (aus der Datei nicht
  lesbaren) Ordners nicht zulassen ist nicht möglich – mindestens in `status` und Dienstprotokoll melden, dass ein
  Projekt ungeschützt ist.

**R1-N-03 (P2) – `connect/core/location_project.rs` ruft eine Funktion aus `project/os/shared/`.**
- Planabschnitt: `AGENTS.md` „native Rust architecture“ (core/os-Grenze).
- Beleg: `engine/src/connect/core/location_project.rs:14-19` ruft `crate::project::view_path`, definiert in
  `engine/src/project/os/shared/view.rs:86-97`. Die Funktion ist rein (keine E/A, kein Plattformcode); verletzt ist nur
  die Schichtung core → os/shared.
- Empfehlung: `view_path` nach `engine/src/project/core/locator.rs` verschieben (Methode von `ProjectLocator`).

**R1-N-04 (P2) – Die Grenze B7-01 steht im Oberflächendokument, im Skill nur verkürzt.**
- Planabschnitt: Tor-1-Auflage B7-01 („Als Grenze in Doku und Skill aufnehmen“).
- Beleg: `docs/oberflaechen/project-sync.md:242` (C4-1) nennt Share-Exec, Bildschirmfernsteuerung und fremde Zugänge.
  `native/crates/cli/src/cli/plugin/assets/SKILL.md:37` sagt nur „Shell-Befehle (`shell`, `exec`) prüft Project Sync
  nicht“; dass ein `exec` mit entferntem Ziel in den Arbeitsordner eines eingefrorenen Geräts schreiben kann, steht dort
  nicht.
- Empfehlung: einen Satz ergänzen („`exec` auf einem anderen Gerät ändert dessen Arbeitsordner auch während dessen
  Auftrag“).

**R1-N-05 (P2) – Ein abschließender `/` einer Projektregel bedeutet nicht „nur Ordner“.**
- Planabschnitt: C3 „Projektregeln in gitignore-Form“.
- Beleg: `engine/src/project/core/rules.rs:127` entfernt den abschließenden `/`; die Regel `build/` schließt damit auch
  eine Datei `build` aus. In gitignore trifft `build/` nur Ordner. Nicht als Abweichung in `fortschritt.md` oder im
  Oberflächendokument genannt (A-02 behandelt nur `*`).
- Empfehlung: als Abweichung dokumentieren oder Ordnerregeln über die bestehende Ordnerform von `KeepRules`
  (`transfer/src/bisync/core/keep.rs:5`, `:93` „trailing `/`“) abbilden.

**R1-N-06 (P2) – A-22: Das Hauptgerät meldet nicht, wenn ein Mitglied seine Freigabe nicht lesen kann.**
- Planabschnitt: C8 („`status` prüft auf dem jeweiligen Gerät und nennt genau, was fehlt“).
- Beleg: `engine/src/project/os/shared/share_check.rs:160-189` (`check_hub_in`) prüft nur das Vorhandensein einer
  Direkt-Freigabe, nicht Grant und Sicht der Mitglieder. Die Abweichung ist dokumentiert (A-22,
  `docs/oberflaechen/project-sync.md:347`).
- Folge: Fehlt einem Mitglied der Zugang, sieht nur das Mitglied „Antwort des Hauptgeräts: <Fehler>“
  (`service.rs:144-146`); das Hauptgerät zeigt das Mitglied als „verbunden“.
- Empfehlung: in `check_hub_in` je Mitglied `sees_any` und Grant-Zustand prüfen (dieselben Hilfen wie `hub_gaps`).

## 2. Prüfung (a): Vollständigkeit des Bereichs

### Planabschnitte und Meilensteine

| Planstelle | Umsetzung (Beleg) | Ergebnis |
|---|---|---|
| C1 Projektdateien, `member.json`, signiertes `project.json`, Antwortdatei | Arten `engine/src/project/core/files.rs:12-40`; Hülle und Bytefolge `core/signed.rs:57-128` (Kennung, Art, Empfänger, kanonisches JSON ohne `signature`); Prüfung Ort/Signatur `os/shared/signed_io.rs:50-72`; Folgenummern `core/work.rs:260-278`, `os/shared/shared_files.rs:233-262`; Antwortdatei aus der Kopie im Arbeitszustand `os/shared/answers.rs:28-55` (A-08); Lesegrenze 1 MiB `shared_files.rs:26`, `:93-103` | vollständig |
| C1 Orte der anderen Mitglieder (B3-14) | `SharedMember` mit Freigabe und Pfad `core/types.rs:37-48`; Ort über eigenen Kontakt `os/shared/view.rs:159-200`; „nicht verbunden: <Grund>“ `os/shared/connection.rs:169-229` | vollständig (Grenze A-36 dokumentiert) |
| C2 Ort `project://`, `@this`, `@`-Ordner | `core/locator.rs:54-83`; `os/shared/backend.rs:224-249` | vollständig; Windows-`..\` siehe R1-B-05 |
| C2 Transparenz je Befehl (A-21) | `os/shared/view.rs:71-83`; Aufrufer nur `cli/src/cli/target.rs:169-171`, `:238-248` und `cli/src/cli/mcp/targets.rs:77-79` (`Access::View`) | vollständig |
| C2 Liste, `devices`, `differs`, Toleranz 2 s | `core/merge.rs:20-86`; `os/shared/backend_read.rs:110-152` | vollständig |
| C2 Erreichbarkeit 3 s / 30 s | `backend_read.rs:27-29`, `:265-334`, `:371-398` | vollständig |
| C2 Schreiben nur im eigenen Ordner, `@anderes` nur lesbar | `backend.rs:253-276`, `:365-448` | vollständig |
| C2 `project://` als Sync-Endpunkt, Spiegel, Laufwerk abgelehnt | `connect/core/location.rs:188-199`, `location_project.rs:9`; `mount/os/shared/host_session.rs:220-228`; `daemon/os/shared/mount_client_host.rs:229` | vollständig |
| C2 Maskenschutz (B2-03) | `cli/src/cli/mcp/mask_layer_guard.rs:54-61` (`local_path`), `view.rs:53-64` | vollständig |
| C2 Zeitcache, neue Datendatei je Abruf, Feger | `os/shared/cache.rs:97-164`, `:196-268` | vollständig bis auf R1-B-03, R1-B-04 |
| C3 Regeln, eingebaute und feste Ausschlüsse, Ebenen-Semantik | `core/rules.rs:32-79`, `:150-192`, `:215-223`; `masks::host_setting_tails` `masks/os/shared/guarded.rs:40-45` | Abweichung von C3 bei Arbeitsordner unter `src` (R1-B-01) |
| C3 Arbeitsordner ohne Verschachtelung (B4-13) | `core/policy.rs:243-285` | vollständig |
| C3 Sichtbarkeit mehrdeutiger Ordner (W-1, A-32) | `os/shared/ambiguous.rs:16-122` | vollständig (Tiefe 6, 10 000 Einträge, Abbruch, Regel je Eintrag) |
| C4 „Schreibregeln“ | `core/policy.rs:153-237`; lokale Fakten `os/shared/work.rs:56-109` | vollständig (alle Zustände: `Active` außerhalb abgelehnt, Hauptgerät `pending` abgelehnt, ohne `host_quiet` abgelehnt, `Submitting` abgelehnt, `Submitted` wie `Idle`, `.se-project` abgelehnt, Lesen frei) |
| C4 Schutz im Share-Host, Host-Sperre, `host_quiet` | `os/shared/host_gate.rs:90-198`; `share/os/shared/fs_host_policy.rs:110-188`; `share/core/fs_guard_backend.rs:51-70`, `:107-118`; `share/core/fs_guard_io.rs:26-32`; `share/core/server_stage_ranges.rs:380`, `:388` | vollständig; R1-B-06, R1-B-07, R1-N-01, R1-N-02 |
| C4 Fassung des Dienstes (`host-gate.json`) | `daemon/os/shared/state.rs:221-226`; `host_gate.rs:143-145`, `:173-182`, `:303-314` | vollständig |
| C8 Freigaben | `os/shared/share_check.rs:59-189`; Takt-Notiz `:70-108` (A-34) | vollständig mit dokumentierter Abweichung A-22 (R1-N-06) |
| M1 | Kern wie oben; Tests `core/policy_tests.rs`, `core/rules_tests.rs`, Tests in `core/locator.rs`, `core/merge.rs`, `core/signed.rs` | Abnahmefall `native/src/bin/se.rs` nur für Arbeitsordner `.` belegt (R1-B-01) |
| M2 | `os/shared/store.rs`, `cache.rs`, `shared_files.rs`, `signed_io.rs`, `member_reply.rs`, `answers.rs` | vollständig |
| M3 | `os/shared/backend.rs`, `backend_read.rs`, `view.rs`; `connect/os/shared/resolution.rs:59-76`; `storage/src/vfs/core/scheme.rs:15-19` | vollständig |
| U-Register U28 | alle Wege zu `TargetPolicy::write` haben jetzt einen `Hold` oder verwerfen ihn (`fs.rs:301`, `:322`; `fs_host_destructive.rs:39`) | vollständig |

### Tor-1-Auflagen (Teile in R1)

| Auflage | Beleg | Ergebnis |
|---|---|---|
| B7-01 Grenze Share-Exec | Doku `docs/oberflaechen/project-sync.md:242`; Skill nur verkürzt | erfüllt bis auf R1-N-04 |
| B7-02 (a) alle Wege | `fs.rs:301`, `:322`; `fs_host_destructive.rs:39`; `server_stage_ranges.rs:380`, `:388`; `GuardedBackend` | erfüllt |
| B7-02 (b) Tor je Block | `server_stage_ranges.rs:374-391` | erfüllt; Suite-Fall fehlt (R1-B-09) |
| B7-02 (c) Ordner, der einen Arbeitsordner enthält | `fs_host_policy.rs:124` (`Change::Tree`); `host_gate.rs:400-413` | erfüllt |
| B7-02 (d) Fähigkeitsabfragen ohne Tor | `fs_guard_backend.rs:288`, `:300`, `:308` (`write_ungated`) | erfüllt; Suite-Fall fehlt (R1-B-09) |
| B7-02 (e) Stufenreste | Grenze dokumentiert (`project-sync.md:246`); Walk überspringt Stufennamen (`staging_names.rs:28-34`) | erfüllt; Doku unvollständig (R1-B-10) |
| B7-02 (f) Meldung ohne Gerät/Ordner | `project/os/shared/start.rs:108-112`; `policy.rs:190-195` | erfüllt |
| B7-02 (g) Sperrreihenfolge | `start.rs:139-153` wartet ohne Store-Sperre; Host liest ohne Store-Sperre `host_gate.rs:191-193` | erfüllt |
| B7-02 (h) Abfrageabstand 100 ms | `host_gate.rs:51`, `:155-168` | erfüllt |
| B7-03 Identitätsvergleich | `host_gate.rs:350-414`; `fs_host_policy.rs:183-188` (`directory_key`) | erfüllt |
| B7-03 `None` | `host_gate.rs:359-362`, `:394-396`, `:408-410` | erfüllt; Mehrdeutigkeit nicht abgelehnt (R1-N-02) |
| B7-03 verschachtelte Projekte | `host_gate.rs:134-136` (jedes Projekt), `store.rs:156-172` | erfüllt |
| B7-03 unlesbarer Zustand | `host_gate.rs:191-193`, `:260-268` | erfüllt |
| B7-03 Zwischenspeicher an Namen und Zeit | `store.rs:69-85`; `host_gate.rs:219-244` | erfüllt |
| N7-01 ein Schreibort, Toleranz, Prüfung in `start`/`status`/`write_check` | `state.rs:225`; `host_gate.rs:303-314`; `start.rs:94`, `service.rs:138`, `work.rs:69` | erfüllt |
| N7-02 Host-Fälle prüfbar | `host_gate.rs:430-468` (`hook_thread`), `check_remote_write_in`; `fs_guard_gate_task_tests.rs` | teilweise (R1-B-09) |
| N7-03 Nr. 2 `status` ohne Mitgliederlesen | `service.rs:1-4`, `:141-151` (Hauptgerät liest keine Mitgliedszustände) | erfüllt |
| N7-03 Nr. 7 Hauptgerät verlangt `host_quiet` | `policy.rs:181-195` (gilt für Hauptgerät und Mitglied) | erfüllt |

## 3. Prüfung (b): Abweichungen

| Abw. | Begründet? | Wirkung dokumentiert? |
|---|---|---|
| A-01 `keep` als geordnete Regelliste | ja: zwei getrennte Listen können den Vorrang der Projektregeln nicht ausdrücken; Duplikat in `ignore` nur für ältere Fassungen und entscheidet nie (`rules.rs:178-186`) | ja (`fortschritt.md`, `project-sync.md:28`) |
| A-02 `*` trifft `/` | ja: Sicht, Status und Abgleich entscheiden mit einem Regelwerk (`rules.rs:191-206`) | ja (`project-sync.md:334`) |
| A-07 höchstens 1000 Regeln, 1024 Byte | ja (Setup fasst je 4096 Zeilen) | ja (`project-sync.md:28`, `:338`) |
| A-08 Antwortdatei aus der Kopie im Arbeitszustand | ja: eine fremd veränderte Datei kann keinen Teil verdrängen (`answers.rs:28-55`) | ja (`fortschritt.md`); für Nutzer ohne Wirkung |
| A-16 Ankündigung in `write_heartbeat` | ja: ein Schreibort, folgt jedem Herzschlag; das Schreiben vor `ShareHost::new` ist unschädlich, weil die Fassung das Tor enthält | ja (`project-sync.md:144`) |
| A-21 Sicht nur für `ls`/`stat`/`cat`, `list`/`stat`/`read` | ja, entspricht C2 „Transparenz je Befehl“ | ja (`project-sync.md:210`) |
| A-22 Freigabeprüfung des Hauptgeräts | teilweise: die Leserregel entspricht C8 „diese Freigabe“; das Fehlen der Mitgliedsprüfung ist eine Lücke (R1-N-06) | ja (`project-sync.md:347`) |
| A-32 mehrdeutige Namen relativ zum Arbeitsordner | für den Status ja (er muss wie das Setup entscheiden); legt aber R1-B-01 offen, das A-32 nicht behebt | in `fortschritt.md` ja; Oberflächendokument noch mit altem Stand (R1-B-10) |
| A-33 (Statusseite) verwaiste Setups und grundlose Marken in `warnings` | ja; `status` öffnet keine Share-Verbindung (`service.rs:196-201`, `cleanup.rs:120-148`) | ja (`project-sync.md:123`) |
| A-34 (Prüfseite) Takt wiederholt C8, nur Änderungen ins Protokoll | ja (`share_check.rs:70-108`) | ja (`fortschritt.md`) |
| A-36 „nicht verbunden: <Grund>“ aus lokalen Fakten | ja: N7-03 Nr. 2 schließt Share-Abfragen in `status` aus (`connection.rs:1-16`) | in `fortschritt.md` ja; Oberflächendokument W-6 veraltet (R1-B-10) |
| A-37 kein Erkennen älterer Prozesse, Text `STALE_GATE` | ja: ältere Prozesse sind ohne IPC nicht erkennbar; Text nennt alle Prozesse (`policy.rs:16`) | ja (`project-sync.md:84`, `:327`) |

## 4. Prüfung (c): Zerstörungsfreiheits-Matrix für die berührten Zeilen

| Matrixzeile | Bestehendes Verhalten im Code erhalten? | Beleg |
|---|---|---|
| Ortsauflösung (`project://` war ungültig) | ja: neue Variante `EndpointSpec::Project` nur für das Schema `project`; andere Formen unverändert; `local_endpoint_path` liefert `None` | `connect/core/location.rs:34-41`, `:95`; `local_endpoint.rs:11-12` |
| Sync-Endpunkte | ja: `project://` abgelehnt wie Tresororte; derselbe Weg über den Port für `vfs`/`syncjobs` | `location.rs:196-198`, `:208-220` |
| CLI/MCP-Auflösung | ja: ohne registriertes Projekt liefert `view_for_local` `None` (`store.rs:156-172` auf leerer Liste); Jobs lösen über `connect::resolve_endpoint` ohne Sicht auf | `view.rs:71-83` |
| MCP-Maskenschutz | ja: lokale Ziele wie bisher; Projektziele mit `local_path` wie lokale; nur Fassungen anderer Geräte wie nicht lokale Backends | `mask_layer_guard.rs:54-72` |
| VFS-Scheme | ja: `Scheme::Project` am Ende angehängt, `is_local()` der Sicht falsch (Standard), alle Zweige behandelt (Übersetzung Linux und Windows laut Hauptagent) | `storage/src/vfs/core/scheme.rs:15-19`; `transfer/src/transfer/os/shared/flow_registry.rs:123`; `engine/bottleneck.rs:86`; `gui/src/app/core/error_report.rs:63` |
| Mount/Laufwerk | ja: Sicht als Laufwerk abgelehnt, Tresorzweige unverändert | `host_session.rs:220-228`; `mount_client_host.rs:229` |
| Share-Host | Rechte-, Sitzungs-, private und Systempfadprüfung unverändert vor dem Tor (`fs_host_policy.rs:150-175`); ohne Projekt nur `read_dir` (`host_gate.rs:127-130`); Fähigkeiten unverändert (`write_ungated`). Geändert gegenüber vorher: Nachprüfungen nach abgeschlossener Operation melden jetzt auch „Eingefroren“ (R1-B-06); je Eintrag ein Griff (R1-B-07) | wie genannt |
| Share-Freigaben/-Rechte | ja: nur gelesen (`share_check.rs:59-62`, `:112-115`, keine schreibenden Aufrufe) | `share_check.rs` |
| Share-Kontakte | ja: nur gelesen (`share_keys.rs:173-190`) | – |
| Maskensperre und gesyncte Host-Einstellungen | ja: `HOST_SETTING_TAILS` unverändert, nur zusätzlich lesbar; im Setup `fixed` vor allen Regeln | `masks/os/shared/guarded.rs:40-45`; `rules.rs:158-161`; Test `rules_tests.rs:75-76` |
| Projektdateien zwischen Geräten | ja: Signatur, Art, Projekt, Absender, Empfänger, Folgenummer; kleinere Folgenummer verworfen | `signed.rs:88-117`; `shared_files.rs:248-261` |
| Lesecache | geöffnete Datei wird nie ersetzt: ja (`cache.rs:121-131` neue Datei je Abruf); Abruffehler durch Feger möglich (R1-B-03) | – |
| Ausgeschlossene Inhalte | ja für die Sicht (liest, schreibt nicht); Abgleich siehe Bereich R? (Walk nicht in R1) | – |
| Bestehende Sync-Setups und ihre gespeicherte Bedeutung | in R1 unberührt: R1 ändert kein `SyncJob`-Feld; `status.overlapping` liest nur (R1-B-02) | `service.rs:291-314` |
| bisync-Walk und Basis | in R1 nur indirekt: die Regeln aus `rules.rs` gehen als `ignore`/`keep`/`fixed` in das Setup; R1-B-01 lässt Dateien aus (keine Basiseinträge, keine Löschung), Basis selbst nicht in R1 | – |
| Wiederholungen | Schreibanfragen nach Ablehnung bleiben wiederholbar (Ablehnung ohne Teiländerung, `host_gate.rs:134-137` vor der Operation); Ausnahme R1-B-06 (Meldung nach Ausführung) | – |
| Abbruch | `ask` der Sicht wartet höchstens 3 s und lässt Fäden auslaufen (`backend_read.rs:310-333`); `wait_quiet` höchstens die Frist (`host_gate.rs:155-168`); Bereichsstufen brechen je Block ab | – |
| Rechte | Tor ergänzt nur Ablehnungen; keine Freigabe wird erweitert | `fs_host_policy.rs:150-158` |
| Sicherungen und Konfliktkopien | in R1 nicht berührt (Lösen, Zusammenführen liegen außerhalb R1) | – |
| Windows/Linux/Android | Pfadvergleich: Plattformadapter `project/os/windows.rs:5-7`, `linux_os.rs:6-8`; Host-Tor über Ordneridentität; Windows-`..\` in der Sicht offen (R1-B-05) | – |

## 5. Prüfung (d): Datenverlust-, Sicherheits- und Nebenläufigkeitsrisiken

- **Datenverlust:** Kein Weg in R1 löscht oder überschreibt Nutzerdateien. Die Sicht schreibt nur im eigenen Ordner
  nach `write_check_in` (`backend.rs:253-276`). Das Tor lehnt vor der Operation ab. R1-B-01 lässt Quelltexte unter
  `src/bin` usw. aus dem Abgleich (Auseinanderlaufen, keine Löschung).
- **Sicherheit:** Signierte Projektdateien binden Bereich, Art und Empfänger (`signed.rs:63-80`); Leser prüfen Absender
  gegen den erwarteten Absender des Ortes (`signed.rs:88-117`); Lesegrenze 1 MiB; Gerätenamen als Dateinamen bereinigt
  (`shared_files.rs:46-59`). Schwächen: Schlüsselauswahl „erster Kontakt“ (R1-B-08); Windows-`..\` in der Sicht
  (R1-B-05); das Tor bleibt offen bei kaputtem Projekteintrag (R1-N-02). Die Ablehnung nennt jedem schreibenden Gerät
  Projektname, Gerätename und Ziel (`host_gate.rs:248-257`); das verlangt der Plan wörtlich.
- **Nebenläufigkeit:** Host-Sperre: geteilt vor dem Lesen des Zustands (`host_gate.rs:187-198`), exklusiv nur als
  nicht wartende Probe, sofort freigegeben (`:204-212`) – kein Verklemmen, auch nicht beim geschachtelten Nehmen im
  Schutzgang (`fs_host_destructive.rs:39`, geteilt + geteilt). `GuardedWriter` gibt den Halter erst nach `inner` frei
  (`fs_guard_io.rs:26-32`, Reihenfolge der Felder). Store: Prozess-Mutex plus Dateisperre, Frist 5 s für Hook und
  Schreibprüfung (`store.rs:285-327`); Zustandsdateien werden atomar ersetzt und vom Host ohne Store-Sperre gelesen.
  Restrisiken: R1-B-03 (Cache-Feger), R1-B-06 (Nachprüfung), R1-B-07 (Griffe).

## 6. Prüfung (e): Vertrags- und Regelbelege

- **Schichtung:** `grep 'crate::project'` in `native/crates/core`, `storage`, `transfer`: keine Treffer. Das Projektmodul
  nutzt nur `transfer` (`bisync`, `syncjobs`), `storage` (`vfs`) und Module derselben Engine-Crate (`share`, `daemon`,
  `masks`, `connect`). `storage/src/vfs/core/scheme.rs` fügt nur eine Variante hinzu. Kein Verstoß.
- **`core/` ohne Plattformcode:** `grep 'cfg(windows|cfg(unix|target_os|std::os::|std::fs|cfg!('` in
  `engine/src/project/core/*.rs` und `connect/core/location_project.rs`: keine Treffer. Hinweis R1-N-03 (core ruft
  os/shared-Funktion).
- **`unwrap`/`expect`/`panic!`:** In den Produktionsteilen der R1-Dateien keine Treffer; alle Treffer liegen in
  `#[cfg(test)]`-Modulen (`locator.rs:91-99`, `signed.rs:170-201`, `calls.rs:96-98`, `cache.rs:284-362`).
  Indexzugriffe mit Invariante: `backend.rs:197` (Quellindex ≥ 1 aus `source_of`/`ask_all`), `policy.rs:122` (Länge
  vorher geprüft).
- **Dateigrößen (`wc -l`, alle unter 500 Zeilen und 50 KiB):** neu in `project/`: größte `host_gate.rs` 472 Zeilen /
  17 409 Byte, `backend.rs` 466 / 16 004, `share_check.rs` 433 / 17 514, `store.rs` 425 / 15 863, `work.rs` (core) 406 /
  13 892. Geändert: `share/core/fs_guard_backend.rs` 482 (vorher 471), `share/os/shared/fs_host_policy.rs` 412 (378),
  `share/core/server_stage_ranges.rs` 443 (430), `connect/core/location.rs` 491 (469), `share/core/fs.rs` 479 (474),
  `share/core/wire.rs` 403 (400), `mount/os/shared/host_session.rs` 482 (473); neu `share/core/fs_guard_hold.rs` 24,
  `share/core/fs_guard_gate_task_tests.rs` 208, `connect/core/location_project.rs` 63.
- **Testregister:** 57 Testfunktionen in den R1-Dateien (davon 26 mit `project_sync_task_`); jede hat eine Zeile in
  `docs/tests/register.tsv` (Abgleich per Skript, 0 fehlend), Suite-Spalte `crates-task`. Die Aufgabensuite
  `native/test-project-sync-task.py:46-48` führt zusätzlich jeden Test der Module `project::`, `share::`, `connect::`,
  `masks::` aus, also auch die Tests ohne Präfix.

## 7. Gelesene Dateien

- Planung: `docs/plaene/2026-12-08-project-sync/auftrag.md`, `plan.md` (C1–C4 „Schreibregeln“/Share-Host, C8,
  U28, Matrix, M1–M4), `vier-augen-plan-review-7.md` (§2, §7), `fortschritt.md`; `docs/oberflaechen/project-sync.md`
  (gezielte Stellen).
- Engine `project`: `mod.rs`, `core/{mod,files,locator,merge,policy,rules,signed,types,work}.rs`,
  `core/rules_tests.rs` (Testnamen und Fälle), `os/{mod,linux_os,windows}.rs`,
  `os/shared/{store,host_gate,signed_io,share_keys,shared_files,env,connection,calls,backend,backend_read,cache,view,work,service,member_reply,ambiguous,share_check,answers}.rs`,
  `os/shared/ambiguous_tests.rs`, `os/shared/host_gate_tests.rs` (Testnamen), Ausschnitte `jobs.rs:60-130`,
  `start.rs:85-160`, `cleanup.rs:120-180`.
- Engine `share`: Diff `9856e813..35732f0c` von `core/{fs,fs_error,fs_guard_backend,fs_guard_extensions,fs_guard_hold,fs_guard_io,server_stage_ranges,wire}.rs`,
  `os/shared/{fs_host_destructive,fs_host_policy}.rs`, `mod.rs`; `core/fs_guard_gate_task_tests.rs:120-208`;
  Ausschnitte `core/server_stage_ranges.rs:150-200`, `:395-440`, `core/identity.rs:84-92`,
  `core/batch_wire.rs:20-25`, `core/peer_transfer.rs:110-135`, `os/linux_os/proc_net_tcp.rs:430-500`.
- Engine sonst: Diff `connect/`, `masks/`, `mount/os/shared/host_session.rs`; `daemon/os/shared/state.rs:43-52`,
  `:221-246`.
- Weitere: `storage/src/vfs/core/scheme.rs` (Diff), `storage/src/vfs/core/core.rs` (Methodenliste `Backend`),
  `storage/src/vfs/core/batch.rs:1-30`, `storage/src/vfs/core/staging_names.rs:1-40`,
  `cli/src/cli/mcp/mask_layer_guard.rs` (Diff), `cli/src/cli/plugin/assets/SKILL.md` (Diff),
  `native/test-project-sync-task.py:1-60`, `:170-260`, `docs/tests/register.tsv` (Abgleich),
  `core/src/support_dirs.rs:38-49`.

## 8. Offene Fragen

1. R1-B-01: Ist der Ausschluss von `bin`, `build`, `target`, `obj`, `dist` direkt unter einem Arbeitsordner `src` von der
   Planung gewollt? Der Plantext C3 sagt nein; der Test `ambiguous_tests.rs:56-59` sagt ja. Entscheidung der Planung
   nötig.
2. R1-B-05: Begrenzt `LocalBackend` absolute Pfade auf seine Wurzel? Nicht gelesen; davon hängt ab, ob `..\` unter
   Windows tatsächlich außerhalb des Projektordners liest.
3. R1-B-04: Meldet der Share-Lesestrom ein vorzeitiges Ende immer als Fehler? Nicht gelesen.
4. Grenze zu anderen Bereichen: Walk, `KeepRules`, Paarsperre, Marken, Submit/Resolve, Hooks und Oberflächen wurden nur
   an ihren Verträgen zu R1 geprüft (Regellisten aus `rules.rs`, `FrozenPair` aus dem Host-Tor, `write_check_*`).
