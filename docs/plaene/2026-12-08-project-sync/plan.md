# Project Sync – Plan

Stand: 2026-12-08, Planungstiefe 3 (neues Feature), Modus kreativ. Arbeitsweise `programmierung`.
Quelle aller Nutzerzitate: Nutzernachricht vom 2026-12-08 (Spracheingabe, wörtlich in
`auftrag.md` im selben Ordner).

## A — Erstplan aus dem Nutzerauftrag

### Ziel (wörtlich)
„Das ist eine Idee für eine etwas neuere Funktion, hauptsächlich für MCP, aber zur Vollständigkeit. Überall
ein und baut es überall gleich ein. Und zwar Ich nenn's Project Sync.“ – „Die Hauptidee ist, dass man eben auf
an einem Projekt auf unterschiedlichen Geräten arbeiten kann, nicht unbedingt gleichzeitig, aber ohne dass man
dann manuell immer daran denken muss, okay, ich muss jetzt ja die Dateien neu synchronisieren usw. dass die dann
auf den anderen Kreten auch aktuell sind.“

### Aufgaben-Register (Ergebnisanforderungen mit Nutzerwortlaut)
| Nr. | Anforderung | Wortlaut |
|---|---|---|
| T1 | Project-Sync-Ordner auf zwei oder mehr Geräten, verbindbar, aber zunächst nicht gesynct | „Zwei oder mehr Geräten. einen Projektordner anlegen kann, der gesunkt wird. Aber eben auch irgendwie nicht“; „Man hat mehrere Ordner, die man miteinander synken kann. Aber erst mal werden sie nicht gesinnt.“ |
| T2 | Agent sieht über SE-Werkzeuge (List, Read-File) jede Datei aller verbundenen Stände, auch nicht lokale; gleiche Dateien nicht doppelt | „sieht er erst mal jede Datei, auch wenn sie noch nicht lokal ist“; „Immer alle verbundenen Stände abfragt. aber dann eben auch Gleisdateien nicht doppelbringt … wenn sie gleich sind“ |
| T3 | Aktive Arbeitsordner (Code, Doku) designierbar: dauerhaft gesynct, standardmäßig komplett lokal; Builds/Outputs/Debug bleiben lokal, aber sichtbar; Zusatzinstallationen standardmäßig ausgeschlossen, manuell einschließbar wie Gitignore | „das muss dann auch extra sichergestellt sein, dass das standardmässig ausgeschlossen ist. Um. aber manuell eingeschlossen werden kann. Also wie ein Standard-Git Ignore eben“; „Dann wird der eben standardmässig komplett lokal geholt“; „ich würde die nicht Skriptordner nennen, sondern aktive Arbeitsordner, die dauerhaft gesüngt werden, weil ja da auch sowas wie Dokumentation mit dabei ist“ |
| T4 | Start Work: Ziel und Grund angeben; lokaler Stand der Arbeitsordner wird eingefroren; Listen zeigt weiter alles | „Wenn er die Arbeit startet, muss er angeben, was er programmiert, also was sein Ziel ist zum Programmieren, warum er das programmiert“; „In dem Moment wird der lokale Stand der Skriptordner eingefroren. Alle anderen Sachen funktionieren immer noch ganz wie vorher“ |
| T5 | Gelesene, nicht lokale Dateien nur zeitlich begrenzt zwischenspeichern (fixe Zeit) | „dass die Sachen dann nicht dauerhaft gecached werden … nach einiger Zeit wieder verworfen, aber auch nicht fort, falls das sie mehrfach lesen muss. Und auch nicht erst beim nächsten Neustart, sondern nach Nach einer fixen Zeit“ |
| T6 | Während aktivem Arbeitsauftrag kein Schreiben in anderen Dateien des Projektordners | „solange dieser Dieser Arbeitsauftrag aber aktiv ist. Darf er in anderen Dateien in dem Projektordner Erst mal nichts schreiben“ |
| T7 | Submit Work synct; Konflikte gehen an den Agenten zurück; Schreiben im Arbeitsordner ohne Auftrag möglich (Konfliktlösung), aber mit Unterbrechung und Hinweis | „Mit Beendigung des Arbeitsauftrags werden die Dateien wieder gesüngt … Die Konflikte. ihn zurückgegeben und er muss die Konflikte lösen“; „dass er Noch einmal ein Unterbrechungskrypt mit dem Hinweis … Das ist ein Arbeitsauftrag im Normalfall zu. Aktiv zu sein hat, ausser er löst gerade Konflikte“ |
| T8 | Hook: Agent wird wieder angestoßen, wenn er mit aktivem Arbeitsauftrag stoppt | „Dafür muss es einen Hockzucker extra geben, der neben den Anweisungen noch zusätzlich sicherstellt, dass, wenn der Agent stoppt mit seiner Arbeit, und noch ein Arbeitsauftrag aktiv ist. dass der Agent wieder angestoßen wird. Er darf nichts stoppen, solange ein Arbeitsauftrag aktiv ist. Er muss den Arbeitsauftrag beenden.“ |
| T9 | Mehrere Agenten am selben Ort: keine Trennung, kein zusätzliches Checkout/Check-in, kein Ghost-Dateisystem (Ghost-FS später) | „wir machen da keine Trennung, das muss ganz normal lokal gehandelt werden, wie es auch bisher ansonsten gehandelt wurde“; „kein zusätzliches Checkout, Check-in, kein zusätzliches Ghost-File-System“; „Jetzt eine Überlegung für später, jetzt hat erst mal die Projektordner.“ |
| T10 | Hauptsächlich MCP, aber überall gleich eingebaut | „hauptsächlich für MCP, aber zur Vollständigkeit. Überall ein und baut es überall gleich ein.“ |

### Grenzen und Autorisierung
- Autorisiert: Entwurf und Einbau (T10 „baut es überall gleich ein“). Projektregeln (`AGENTS.md`): keine lokalen
  Builds außer `cargo check` und gezielten Testbuilds mit `nice -n 15 ionice -c3` in `/var/tmp/se-local-*`; eine
  Task-Suite remote; danach genau ein Release über `.github/workflows/release.yml`.
- Ausdrücklich nicht jetzt: Ghost-Dateisystem (T9), getrennte Checkouts je Agent am selben Ort (T9).

### Promptwissen (noch nicht am Bestand geprüft)
- Eigene Folgerung (nicht Nutzerwortlaut): „Geräte“ meint die über Smart Explorer verbundenen Geräte
  (Share-Direktkontakte und Räume); „Remote“ im Satz „wie wenn der Pfad auf den Remote gelegt ist“ meint das
  MCP-Arbeitsziel (`root`) auf einem entfernten Ort.
- Eigene Folgerung: „Bild“ in „Macht sein Bild“ ist eine Transkription von „Build“.
- Eigene Folgerung: „Fünf“ in „beim Fünf. würde es standardmässig das Grip wieder hochladen“ ist nicht eindeutig
  rekonstruierbar (Annahme: „beim Sync würde es standardmäßig das Skript wieder hochladen“); der Satz endet mit
  „So weit, so klar“ und beschreibt das Normalverhalten eines Abgleichs.

### Fehlende Angaben
- Durch Bestand klärbar: wie Geräte heute verbunden sind (Share), welcher Abgleich (bisync) Konflikte wie meldet,
  wie MCP-Werkzeuge Pfade auflösen und schreiben, welche Hook-Ereignisse installiert werden, welche Oberflächen
  Sync zeigen.
- Nur vom Nutzer klärbar: keine, die den nächsten Schritt verhindert (Entscheidungen werden in C begründet und
  als solche gekennzeichnet).

### Grundfunktion aus dem Zweck
Ein Projekt existiert als Ordner auf mehreren Geräten. Smart Explorer muss daraus **eine** Arbeitssicht machen:
lokale Dateien plus die Dateien der anderen Geräte, gleiche Inhalte einmal; Arbeitsordner werden ohne Zutun
abgeglichen, außer während eines aktiven Arbeitsauftrags, an dessen Ende der Abgleich mit Konfliktrückgabe läuft.

## Kreative Schleife – Stand

- **Ziel:** T1–T10 als ein Funktionsentwurf, der auf dem Bestand aufsetzt; offene Frage: Architektur der
  zusammengeführten Sicht, des Einfrierens/Submit und der Schreibsperre.
- **Kriterien:** je T1–T10 erfüllt/offen; zusätzlich Projektverträge aus `AGENTS.md` („preserve existing
  behavior“: Backend- und Verbindungsidentität, keine Löschung aus Teilscan, Rücknehmbarkeit von Sync).
- **Möglichkeiten:** offen (nach Bestand B und Vorbildern).
- **Aktiver Stand:** B1–B11 belegt; Entwurf C1–C9.
- **Nächster Schritt:** Umsetzung M1–M12 (Tor 1 Runde 7 `approved`, 0 P0/P1; die 8 P2-Auflagen sind als
  Fassung 8 eingearbeitet, Tabelle „Tor-1-Befunde Runde 7“). Fortschritt: `fortschritt.md` im selben Ordner.
- **Schleifenstatus:** beendet mit „ausarbeiten“ (Entwurf C1–C7 belegt durch B1–B11); Risiko-Rating 7/10 →
  Vier-Augen-Verfahren, Tor 1 vor weiterem Produktcode (M1/M2 entstanden während der kreativen Schleife).

## B — Zweitplan aus Bestand

Quellstand: `main` bei `9856e813` (v0.5.220), gelesen 2026-12-08. Belegter Bestand, getrennt von Annahmen.

| Nr. | Baustein | Belegter Bestand (Datei) | Bedeutung für Project Sync |
|---|---|---|---|
| B1 | Gemeinsame Ortsauflösung | `engine/src/connect/core/location.rs` `EndpointSpec` (Local, Saved, Drive, Peer, Vault, VaultStore), `connect/os/shared/resolution.rs` `resolve_endpoint`/`resolve_endpoint_for`; CLI und MCP lösen über `cli/src/cli/target.rs::resolve_with` → `connect::resolve_endpoint_for` | Ein neuer Ort `project://<projekt>/<pfad>` an dieser einen Stelle wirkt in CLI, MCP, Desktop-Adresszeile und Sync-Endpunkten (AGENTS.md „New backends … through the shared location/resolution boundary“). |
| B2 | Geschichtetes Backend als Vorbild | `engine/src/vault/` (Ort `vault://`, Liste `vault/os/shared/registry_store.rs` mit `<AD>/vaults/<id>.conf`, Backend über aufgelösten Orten `vault/os/shared/backend*.rs`, `Scheme::Vault` in `storage/src/vfs/core/scheme.rs`) | Gleiche Bauart für die zusammengeführte Projektsicht: Projektliste in `<AD>/projects/`, Backend über lokalem Ordner und Share-Orten der Geräte. |
| B3 | VFS-Vertrag | `storage/src/vfs/core/core.rs` Trait `Backend` (Pflicht: `scheme`, `root_display`, `list_dir`, `stat`, `open_read`, `open_write`, `rename`, `remove_file`, `remove_dir`, `mkdir_all`; viele Vorgaben) | Das Projekt-Backend implementiert die Pflichtmethoden und leitet Schreiben an den lokalen Ordner weiter. |
| B4 | Geräteverbindung | `engine/src/share/core/types.rs` `PeerOpenTarget` (`share://direct/<kontakt>`, `share://room/<raum>/<gerät>`); Freigaben `share/core/export_config.rs` `SharedRoot { label, path, access: ReadOnly|ReadWrite }` (neu angelegte Freigaben lesend); Kontakt `share/core/direct_relation.rs` `DirectContact { id, remote_device_id, … }` | Die Ordner der anderen Geräte sind Share-Orte unter einer Freigabe. Für den Abgleich muss die Freigabe des Projektordners schreibbar sein (bewusste Nutzerhandlung). Geräte-ID (`remote_device_id`) ist die geräteübergreifend gleiche Kennung. |
| B5 | Zwei-Wege-Abgleich | `transfer/src/bisync/os/shared/orchestration.rs` `run(a, root_a, b, root_b, opts, cancel, filter) -> Outcome { conflicts, errors, deferred, busy, … }`; `bisync/core/types.rs` `ConflictMode::FileLevel` („a file changed on BOTH sides is a conflict, surfaced for the user; nothing is silently overwritten“); gleiche Dateien ohne Eintrag werden durch Inhaltsvergleich zusammengeführt (`bisync/core/compare.rs` FS1); Paarsperre `bisync/os/shared/pair_lock.rs` | Submit Work = Abgleich je Arbeitsordner und Gerät im strengen Modus; Konflikte kommen als `Outcome.conflicts` zurück. |
| B6 | Filter | `bisync/os/shared/snapshot.rs` `WalkFilter { ignore: &GlobSet, host_ignore, … }`, einzige Prüfung `WalkFilter::ignored`; 15 Konstruktionsstellen; Muster je Job `syncjobs/core/validation.rs` `JobIgnore` (globset, keine Negation) | Standardausschlüsse passen als GlobSet; das manuelle Wiedereinschließen („!“) braucht eine Ergänzung an `ignored`. |
| B7 | Sync-Jobs | `transfer/src/syncjobs/` (Jobs `sync/jobs/*.conf`, Sonderart Tresor-Job `syncjobs/core/vault_job.rs`), Hintergrundlauf `engine/src/daemon/os/shared/job.rs`, Echtzeit `transfer/src/watch/` | Dauerhafter Abgleich der Arbeitsordner als verwaltete Projekt-Jobs (Vorbild Tresor-Job), Einfrieren = Jobs ruhen. Einzelheiten: Oberflächen-Bestand (Hilfsauftrag, Abschnitt B10). |
| B8 | MCP-Schicht | `cli/src/cli/mcp/` : Arbeitsziel `root_tool.rs`, Auflösung `targets.rs` (`Targets::resolve` → `Resolved { target, spec }`), Werkzeuge `file_tools.rs`, `file_write.rs`, `patch_tool.rs`, `replace_tool*.rs`, `transfer_tools.rs`; gemeinsame Prüfstelle `mask_layer_guard.rs` `Reach::{Entry, Tree, Look, LookTree}` an jedem Schreibwerkzeug | Die Schreibsperre des Projekts sitzt an derselben Prüfstelle; `root set project://…` macht die zusammengeführte Sicht zum Arbeitsziel. |
| B9 | Hooks | `cli/src/cli/hook.rs` (`se hook claude|codex`: PreToolUse, PreSkillShellCommand; PostToolUse der Jobs), Definition `hook_install.rs::claude_hooks` (Ereignisse `PreToolUse`, `PreSkillShellCommand`, `PostToolUse`), Codex `plugin/codex_hooks.rs` (`[[hooks.PreToolUse]]` mit Vertrauens-Hash `hook_install::codex_trust_hash`), Plugin-Skill `plugin/assets/SKILL.md` | Stop-Hook und Schreibsperre für die eigenen Dateiwerkzeuge des Hosts kommen in denselben Befehl und dieselbe Installation. |
| B10 | Oberflächen der Sync-Setups (Hilfsauftrag Oberflächen-Bestand, 2026-12-08) | CLI `cli/src/cli/sync_jobs.rs` (`se sync list/show/add/edit/remove/enable/disable/log/compare`, kein Lauf-Befehl, `:48-73`); Desktop `gui/src/app/core/menus_sync_jobs.rs` (Fenster „Sync-Setups“ `:45-272`, Öffner `menus_sync.rs:139-163`, Konfliktfenster `bisync_conflict_ui.rs:9-60`, Zeichenaufrufe `frame_layout.rs:97-112`); Android `android/app/src/main/java/app/smartexplorer/android/ui/sync/` (`SyncScreen.kt:63-175`, `SyncPage` `SyncViewModel.kt:25-37`, `ConflictSession.kt`), Brücke `mobile/src/mobile/os/shared/domains/mod.rs:144-218` (`sync.*`, Ereignis `{"type":"jobs"}` `sync_jobs.rs:29-31`); Hintergrund `engine/src/daemon/os/shared/job_supervisor.rs` (`reload` `:57-60` lädt alle Jobs aus `sync/jobs/`), Lauf `job.rs:12-29`; Speicher `transfer/src/syncjobs/os/shared/persistence_codec.rs` (unbekannte Schlüssel werden ignoriert `:127`, `ignore=` je Muster `:66-69`) | Projekt-Jobs als gewöhnliche Sync-Setups mit Projektkennung erscheinen ohne eigene Konfliktoberfläche auf allen Oberflächen (Konflikte, Protokoll, Versionen); der Projektbereich kommt als eigenes Fenster/eigene Seite neben die Sync-Setups. |
| B11 | Externe Verträge und Vorbilder (`docs/refs/project-sync-vorbilder-2026-12-08.md`) | Claude Code 2.1.339: `Stop` ohne Matcher, Eingabe mit `cwd`, `session_id`, `stop_hook_active`; Fortsetzen mit `{"decision":"block","reason":…}`; eingebaute Grenze 8 Fortsetzungen ohne Werkzeugaufruf (§1.3); `PreToolUse`-Ablehnung `hookSpecificOutput.permissionDecision:"deny"` für `Write`, `Edit`, `NotebookEdit` (§1.6). Codex 0.174.0: `[[hooks.Stop]]`, gleiche Ausgabe, `reason` wird neuer Prompt, **keine** eingebaute Grenze, läuft erst nach Vertrauen (§2.2, §2.3). Git: Wiedereinschluss unter ausgeschlossenem Ordner unmöglich (§5.1); Standardliste mit Fundstellen (§4); mehrdeutige Namen `build/`, `dist/`, `out/`, `bin/`, `target`, `debug`, `env/`, `vendor/` (§4); Unison verliert ignorierte Inhalte beim Umbenennen (§3.5) | C3 Ausschlusssemantik, C6 Hookvertrag, Matrix-Zeile „ausgeschlossene Inhalte“. |

Lücken (neu zu bauen): Projektmodell und -speicher; Ort `project://`; zusammengeführtes Backend mit Varianten und
Zeitcache; Standard-Ausschlussliste mit Wiedereinschluss; verwaltete Projekt-Jobs mit Einfrieren und Freigabe-Zustand
für andere Geräte; MCP-Werkzeug `project` und Schreibsperre; Stop-Hook; CLI, Desktop, Android; Doku.

## C — Entscheidungsplan (Fassung 8 nach Tor 1, Protokolle `vier-augen-plan-review.md` bis `vier-augen-plan-review-7.md`)

Jede Entscheidung ist eine eigene Folgerung (nicht Nutzerwortlaut) mit Begründung. Belege: B1–B11, U1–U29,
Referenzdatei `docs/refs/project-sync-vorbilder-2026-12-08.md` (§-Angaben). Pfade im Code relativ zu
`native/crates/`.

### C1 Projekt, Hauptgerät, Mitglieder (T1; Tor 1 B-01, B-05, B-07, B-19, B2-04, B2-08, B2-12)
- **Hauptgerät:** Jedes Projekt hat genau ein Hauptgerät (das Gerät, auf dem es angelegt wurde). Es führt **alle**
  Abgleiche des Projekts (Stern: Hauptgerät ↔ jedes andere Gerät). Je Paar gibt es damit genau ein Sync-Setup mit
  genau einer Basis auf dem Hauptgerät (B-01). Änderungen von Gerät X erreichen Gerät Y über das Hauptgerät (zwei
  Läufe).
- **Nur Direktkontakte (B2-04):** Hauptgerät und Mitglied müssen einander als angenommene Share-Direktkontakte
  führen (`DirectContact` mit `remote_device_id` und `remote_public_key`, `engine/src/share/core/direct_relation.rs:
  106-131`). Raumgeräte werden als Mitglied und als Hauptgerät abgelehnt: „Project Sync verbindet nur
  Direktkontakte; in einem Raum dürfen alle Raummitglieder schreiben, sobald der Raum Schreiben erlaubt“ (Beleg
  `engine/src/share/core/session_authorize.rs:147-155`). Grenze dokumentiert.
- **Gemeinsame Festlegung** `.se-project/project.json` (ID, Name, Hauptgerät-ID, Arbeitsordner, Regeln,
  Cache-Dauer, Mitgliederliste mit Geräte-ID, Bezeichnung und Share-Ort des Mitgliedsordners, Versionszähler,
  `dissolved`) wird **nur auf dem Hauptgerät** geändert. Die anderen Geräte lesen sie über die Freigabe des
  Hauptgeräts und legen eine Kopie in ihren Geräteteil (für Offline-Status und Prüfungen); Änderungsaktionen auf
  anderen Geräten antworten mit „nur auf dem Hauptgerät <Name>“ (B-07). `.se-project` ist immer vom Abgleich
  ausgeschlossen; ein Arbeitsordner darf nicht `.se-project` sein und nicht darin liegen.
- **Geräteteil** `<AD>/projects/<id>.conf` (eigener Ordner, Rolle, Share-Orte der anderen Geräte, Kopie von
  `project.json`) und `<AD>/projects/<id>.work.json` (Arbeitsauftrag, beteiligte Sitzungen mit Zählern, letzte
  verarbeitete Folgenummern, letzte Ergebnisse), beide unter der Sperre von `ProjectStore`
  (`engine/src/project/os/shared/store.rs:19`).
- **Signierte Projektdateien (B2-04, B3-08):** Jede Datei, die ein Gerät für ein anderes unter `.se-project/`
  ablegt, ist signiert: `project.json` (Hauptgerät), `member.json` und `state/<X>.json` (Mitglied X),
  `state/hub/<X>.json` und `state/hub/heartbeat.json` (Hauptgerät). Inhalt: Projekt-ID, Absender-Geräte-ID,
  Folgenummer `seq`, `issued_ms`, Nutzdaten, Signatur. Signiert wird die Bytefolge
  `smart-explorer/project-file/v1\0<dateiart>\0<empfänger-geräte-id>\0<kanonisches JSON ohne Signaturfeld>`
  (Bereichskennung wie `engine/src/share/core/direct_transcript.rs:9` und `lan_privacy.rs:156`; Dateiart =
  `project`, `member`, `member-state`, `hub-reply`, `heartbeat`; Empfänger = Geräte-ID des Lesers, bei `project`
  und `heartbeat` `*`), Ed25519 mit dem Share-Schlüssel des Absenders (`ShareIdentity.iroh_secret`, Helfer
  `engine/src/share/core/crypto.rs:180` `iroh_signature`). Der Leser prüft mit dem Schlüssel aus seinem
  Direktkontakt (`DirectContact.remote_public_key`, `crypto.rs:184` `verify_iroh_signature`), die erwartete
  Dateiart für den Ort (eine Datei einer Art am Ort einer anderen Art scheitert an der Signatur), gleiche
  Projekt-ID und Absender-ID und `seq` größer als die zuletzt verarbeitete (Wiederholungsschutz). Jedes
  verworfene Dokument erscheint in `status` als „ungültige Projektdatei <Ort>: <Grund>“.
  **Folgenummern:** der Absender vergibt `seq = max(jetzt_ms, letzte_seq + 1)` (dauerhaft in `<id>.work.json`);
  geht der Geräteteil verloren, ist die nächste Nummer trotzdem größer als alle früheren, solange die Uhr nicht
  zurückgestellt wurde (Grenze dokumentiert). Der Leser speichert je Absender und Dateiart die zuletzt
  verarbeitete Nummer; `add_member` (auch erneut nach `remove_member`) setzt sie für dieses Mitglied auf die
  Folgenummer der gerade geprüften `member.json` (B6-04 Nr. 2, eine Regel für C1 und C5). Folgenummern gleich
  der zuletzt verarbeiteten gelten als unverändert (letzter gültiger Inhalt, keine Meldung), kleinere werden
  verworfen (B5-08). Ein anderer Schreiber in einer Freigabe kann damit weder `project.json` noch
  Abgabe-, Lösungs- oder Einfrieranfragen noch Bestätigungen fälschen oder wiederholen.
- **Beitritt mit Zustimmung und belegter Identität (B-05, B2-12):**
  1. Gerät X: `join(hub_contact, hub_folder, own_folder)` (`hub_folder` = Share-Ort des Projektordners des
     Hauptgeräts, `share://direct/<kontakt>/<freigabe>/<pfad>`) liest `project.json` über die Freigabe des
     Hauptgeräts, verlangt, dass `hub_contact.remote_device_id` der Hauptgerät-ID gleicht, legt seinen Ordner an
     (oder übernimmt einen vorhandenen), schreibt signiertes `.se-project/member.json` (Projekt-ID, eigene
     Geräte-ID, Bezeichnung, se-Fassung) **in seinen eigenen Ordner**, danach eine frische Zustandsdatei
     `.se-project/state/<X>.json` (`frozen: false`, keine Anfragen, `left` fehlt) mit größerer Folgenummer als
     `member.json` (B6-04 Nr. 2: eine liegengebliebene Datei mit `left: true` aus einem früheren `leave` wird so
     ersetzt), und prüft die Freigaben (C8). Es schreibt nichts in fremde Ordner.
  2. Hauptgerät: `add_member(p, contact, member_folder)` mit dem Direktkontakt des Mitglieds (ausdrückliche
     Zustimmung) und dem Share-Ort des Mitgliedsordners (im Ordnerwähler gewählt bzw. vom Agenten angegeben).
     Ohne `member_folder` sucht `add_member` `member.json` in den Freigabewurzeln dieses Kontakts und eine Ebene
     darunter; kein oder mehr als ein Fund → Meldung mit der Fundliste und „Ort des Projektordners angeben“.
     Verlangt gleiche Projekt-ID, Geräte-ID gleich `DirectContact.remote_device_id` und gültige Signatur mit
     `DirectContact.remote_public_key`; legt das Mitglied und seine Sync-Setups an.
  - `remove_member` (Hauptgerät) entfernt Mitglied, Setups und Marken; `leave` (Mitglied) löscht den Geräteteil
    und schreibt signiert `left: true` in die eigene Zustandsdatei; das Hauptgerät entfernt das Paar beim
    nächsten Takt; die Freigaben entfernt der Nutzer selbst (Hinweis in der Rückgabe) (B-19).
  - **Auflösen (B2-08):** `leave` auf dem Hauptgerät ist `dissolve`: entfernt alle Projekt-Setups (deren
    Zustand und Versionen bleiben wie bei `se sync remove`) und alle Marken und setzt `dissolved: true` in
    `project.json`; jedes Mitglied liest das beim nächsten Takt und löscht seinen Geräteteil. Alle Ordner
    bleiben unverändert.
  - **Grenze (B2-08, dokumentiert in Doku und Skill):** keine Übergabe des Hauptgeräts in diesem Batch. Fällt
    es dauerhaft aus, gleicht kein Paar mehr ab und Konflikte sind nicht lösbar; Weg: `leave` auf jedem
    Mitglied, `create` auf dem Gerät mit dem gewünschten Stand, erneuter Beitritt der anderen (neue Basen; der
    erste Lauf führt gleiche Dateien zusammen und meldet abweichende als Konflikt). Bei drei und mehr Geräten
    tauschen Mitglieder nur über das Hauptgerät aus; ein Auftrag auf dem Hauptgerät hält alle Paare an.
- **Orte der anderen Mitglieder (B3-14):** `project.json` trägt je Mitglied Geräte-ID, Freigabename und Pfad in
  der Freigabe (nicht den Share-Ort mit Kontaktkennung, die je Gerät verschieden ist,
  `engine/src/share/core/direct_relation.rs:107`). Ein Gerät öffnet den Ordner eines anderen Mitglieds Y über
  seinen eigenen angenommenen Direktkontakt mit `remote_device_id` = Geräte-ID von Y
  (`share://direct/<eigene kontaktkennung>/<freigabe>/<pfad>`); fehlt der Kontakt oder sieht das Gerät die
  Freigabe nicht, erscheint Y in Sicht und `status` als „nicht verbunden: <Grund>“. Grenze in Doku und Skill.
- Verworfen: Läufer je Paar mit kleinerer Geräte-ID und zweitem Setup auf dem anderen Gerät (zwei Basen, B-01);
  Beitrittsdatei im fremden Ordner (verlangt Schreibrecht beim Hauptgerät, selbst erklärte Identität, B-05);
  Räume als Verbindung (raumweites Schreibrecht, B2-04).

### C2 Zusammengeführte Sicht (T2) und Zeitcache (T5; Tor 1 B-09, B-13, B-17, B-18, B-22, B2-03, B2-13, B2-20)
- Ort `project://<projekt>/<pfad>`; `project://<projekt>/@<gerät>/<pfad>` liest nur die Fassung eines Geräts
  (`@this` = dieses Gerät). Ein echter oberster Ordner, der mit `@` beginnt, ist über `@this/@name` erreichbar
  (B-18).
- **Transparenz je Befehl (B-22, B2-13):** In CLI und MCP (Auflösung für Nutzeraktionen
  `cli/src/cli/target.rs::resolve_with`) wird ein lokaler Pfad innerhalb eines registrierten Projektordners
  **nur für Metadaten- und Einzeldatei-Lesen** als Projektsicht geöffnet: CLI `se ls` (auch rekursiv),
  `se stat`, `se cat`; MCP `list`, `stat`, `read`. Alle anderen Befehle bleiben lokal: Inhaltssuche (`se grep`,
  `se search`, MCP `grep`/`search`) liest nur lokale Dateien (sonst würde sie jede entfernte Datei, auch
  Build-Ausgaben anderer Geräte, in den Cache holen); Kopieren/Verschieben (`se cp/get/put/mv`, MCP `copy`/
  `move`; sie lösen mit `OperationOrigin::Job` auf, `cli/src/cli/mod.rs:458-459`, `:483-484`,
  `cli/src/cli/mcp/transfer_tools.rs:52-54`) und alle Schreibbefehle arbeiten auf dem lokalen Ordner. Eine nur
  entfernte Datei kopiert man ausdrücklich über `project://<projekt>/<pfad>` als Quelle; Suche über alle Geräte
  ausdrücklich über `project://` als Ziel. Die Auflösung für Sync-Jobs (`connect::resolve_endpoint`, Ursprung Job)
  bleibt unverändert lokal. Desktop und Android öffnen die Sicht ausdrücklich über „Projekt öffnen“ (Grund:
  lokale Dateiansicht mit Vorschau/Umbenennen/Papierkorb bleibt unverändert; Grenze dokumentiert).
- **Maskenschutz (B2-03):** `Resolved` (`cli/src/cli/mcp/targets.rs:42`) trägt für Projektziele den
  aufgelösten lokalen Pfad im eigenen Ordner (`local_path: Option<String>`; gesetzt für transparente Sicht und
  für `project://`-Pfade ohne `@<anderes gerät>`). `mask_layer_guard::guard`
  (`cli/src/cli/mcp/mask_layer_guard.rs:48-51`) prüft bei aktiver Maskenliste diesen lokalen Pfad mit
  `guard_local` genauso wie ein lokales Ziel; nur Pfade ohne lokalen Pfad (Fassung eines anderen Geräts) fallen
  unter die bisherige Regel für nicht lokale Backends. Damit ist `<projekt>/.claude/settings.json` über die
  Sicht genauso geschützt wie ohne Projekt.
- **Liste:** Vereinigung der eigenen Einträge und der Einträge jedes erreichbaren Geräts. Gleich = beide Ordner;
  oder gleicher MD5, wenn beide liefern; sonst gleiche Größe und Zeit ±2 s. Ein Eintrag je Name; die angezeigte
  Fassung ist die eigene, sonst die neueste. Die Rückgabe trägt je Eintrag die Geräte, auf denen er liegt, und
  „Fassungen unterscheiden sich“ nur bei abweichender Größe oder abweichendem MD5 oder Zeitabstand > 2 s
  (Grenze: ohne Hash zählt bloß abweichende Zeit als Unterschied; dokumentiert) (B-13). Transport: VFS-Eintrag
  plus Zusatzfelder `devices`/`differs` in MCP- und CLI-JSON.
- **Erreichbarkeit (B2-13):** jede Geräteabfrage hat eine Zeitgrenze von 3 s; ein Gerät, das nicht antwortet,
  wird 30 s lang übersprungen (Merkliste im Prozess); die Rückgabe nennt `unreachable: [Geräte]`.
- Schreiben, Löschen, Umbenennen über `project://` wirken nur im eigenen Ordner (mit Projektprüfung C4);
  `@<anderes gerät>`-Pfade sind nur lesbar. `project://` ist als Sync-Endpunkt, Spiegelziel und Laufwerk
  abgelehnt (`validate_sync_endpoints`, Mount-Zweige) (B-18).
- **Zeitcache:** eine nur entfernte Datei wird für den Lesevorgang geholt und in
  `<AD>/project-cache/<projekt-id>/` mit fester Lebensdauer ab Abruf abgelegt (Vorgabe 15 Minuten, je Projekt
  1–1440; Annahme, der Nutzer nannte keinen Wert). Wiederverwendung nur bei gleicher Größe und Zeit der Quelle.
  Jeder Abruf schreibt eine neue Datendatei `<schlüssel>.<zufall>.data`; die Beschreibung `<schlüssel>.meta.json`
  nennt die gültige Datendatei. So wird nie eine geöffnete Datei ersetzt (unter Windows schlägt das Ersetzen
  einer geöffneten Datei fehl, B-17); nicht mehr genannte Datendateien entfernt das Aufräumen, eine noch
  geöffnete beim nächsten Durchgang. Stage-Dateien tragen eine Zufallskennung (B-17).
- **Aufräumen (B-09, B2-20):** der lesende Zugriff bei Ablauf; ein Minutentakt in jedem Prozess, der über ein
  Projekt gelesen hat (auch der langlebige `se mcp`-Prozess); der Projekt-Takt des Hintergrunddienstes (C9)
  unabhängig von Lesezugriffen; der erste Projektzugriff eines Prozesses. Grenze (dokumentiert): läuft auf
  einem Gerät kein Hintergrunddienst und kein lesender Prozess, bleiben abgelaufene Einträge bis zum nächsten
  Projektzugriff liegen; `status` meldet dann „Hintergrunddienst läuft nicht“.

### C3 Aktive Arbeitsordner und Ausschlüsse (T3; Tor 1 B-04, B-12, N-03, B2-10, N2-02, B3-04, B3-15, B3-16, B4-06, B4-13)
- Je aktivem Arbeitsordner und Mitglied ein *verwaltetes gewöhnliches Sync-Setup* **auf dem Hauptgerät** in
  `sync/jobs/` mit den neuen Feldern `project` (Projekt-ID) und `keep` (Wiedereinschluss-Muster): Kennung
  `prj-<12 Zeichen Projekt-ID>-<8 Zeichen sha256(Ordner\0Gerät)>`, Seite A = eigener Ordner, Seite B = Share-Ort
  des Mitglieds + Ordner, beide Richtungen, `ConflictMode::FileLevel`, Versionen 30 Tage, Auslöser Echtzeit mit
  Abfrage alle 60 s (die Gegenseite ist ein Share-Ort; ob Share-Änderungen als Ereignis ankommen, ist nicht
  belegt, N-02). Das Projekt schreibt diese Setups bei jeder Änderung neu.
- **Schutz verwalteter Setups (B2-16 Punkt 7, B3-04, B3-16):** Die Prüfung sitzt im Speicherweg der
  Oberflächen, nicht in `SyncJob::validate` (das vor jedem Lauf und beim Schreiben jedes Jobs läuft,
  `transfer/src/syncjobs/core/validation.rs:15-25`, und „Nutzer speichert“ nicht von „Projekt speichert“
  unterscheiden kann):
  - `upsert` (`transfer/src/syncjobs/os/shared/persistence.rs:273`; einziger Speicherweg aller Oberflächen,
    Aufrufer außerhalb von Tests laut `rg "syncjobs::upsert"` am 2026-12-08: CLI `cli/src/cli/sync_jobs.rs:241`
    einschließlich `se sync enable|disable` `:167-168` und `cli/src/cli/vault/sync.rs:228`, Desktop
    `gui/src/app/core/menus_sync_jobs.rs:229`, `gui/src/app/core/job_editor_ui.rs:97` (Setup-Editor) und
    `gui/src/app/core/vault_sync_editor_ui.rs:83`, Android `mobile/src/mobile/os/shared/domains/sync_jobs.rs:170`,
    `:217` und `mobile/src/mobile/os/shared/domains/vault_keys.rs:362`) lehnt ab, wenn der gespeicherte Job oder
    der neue Job `project` trägt;
  - `remove` (`persistence.rs:289`; Aufrufer `cli/src/cli/sync_jobs.rs:162`, `gui/src/app/core/menus_sync_jobs.rs:239`,
    `mobile/src/mobile/os/shared/domains/sync_jobs.rs:189`) lehnt ab, wenn der Job `project` trägt;
  - beide nur, solange `<AD>/projects/<project>.conf` existiert (reine Dateiprüfung über
    `support_dirs::app_data_dir`, kein Aufruf des Projektmoduls, Schichtregel `AGENTS.md`); fehlt die Datei, ist
    das Setup verwaist und wird mit dem Hinweis „verwaistes Projekt-Setup“ gespeichert bzw. entfernt;
  - Meldung „vom Projekt <Name> verwaltet – über `project` ändern“; das Projektmodul schreibt und entfernt über
    eigene Funktionen `save_managed`/`remove_managed` (`persistence.rs`) ohne diese Prüfung;
  - Läufe (Hintergrund, Desktop „Jetzt“, Android) und die Bestätigung von Sicherheitsstopps
    (`syncjobs::confirm_block`, `transfer/src/syncjobs/os/shared/job_state_store.rs:271`) sind kein Speichern und
    bleiben für verwaltete Setups erlaubt;
  - **Aufräumen (B3-16):** Aktion `cleanup` (MCP `project`, CLI `se project cleanup`) entfernt `prj-`-Setups,
    deren Projekt auf diesem Gerät fehlt oder unlesbar ist (`ProjectStore` meldet es als „broken“,
    `engine/src/project/os/shared/store.rs:7-9`), und Einfrier-Marken, deren Projekt fehlt oder keinen aktiven
    Auftrag bzw. kein eingefrorenes Mitglied mehr hat; `status` nennt beides. Der Takt (C9) gleicht Marken alle
    60 s mit den Arbeitszuständen ab und entfernt Marken ohne Grund.
- **Keine verschachtelten Arbeitsordner (B4-13):** `create` und `set_work_folders` lehnen Arbeitsordner ab, von
  denen einer im anderen liegt (z. B. `.` und `src`: „`src` liegt in `.` – nur einen davon angeben“), auch nach
  kanonischem Vergleich (C4 Pfadvergleich). Sonst entstünden zwei Setups mit zwei Basen über dieselben Dateien.
- Ein Arbeitsordner ist ein relativer Pfad ohne `..`; `.` (ganzer Projektordner) ist erlaubt, `.se-project` ist
  immer ausgeschlossen.
- **Eingebaute Ausschlüsse:**
  - eindeutige Abhängigkeits- und Werkzeugordner: `node_modules`, `bower_components`, `jspm_packages`,
    `web_modules`, `.npm`, `.pnpm-store`, `.yarn/cache`, `.yarn/unplugged`, `__pypackages__`, `.venv`, `venv`,
    `.pub-cache`, `Pods`, `__pycache__`, `.gradle`, `.kotlin`, `.dart_tool`, `.parcel-cache`, `.turbo`, `.vite`,
    `.next`, `.nuxt`, `.svelte-kit`, `.astro`, `.output`, `.tox`, `.nox`, `.mypy_cache`, `.pytest_cache`,
    `.ruff_cache`, `.hypothesis`, `.vs`, `.cxx`, `.externalNativeBuild`, `DerivedData`, `.build`, `.cache`,
    `*.egg-info`, `.eggs`, `*.py[cod]`, `*.class`, `*.tsbuildinfo`, `.DS_Store`, `Thumbs.db`, `desktop.ini`,
    `.git`, `.se-project` (alle in jeder Tiefe);
  - **fest ausgeschlossen (B3-15, N2-02):** die Host-Einstellungen, die die Maskensperre schützt
    (`HOST_SETTING_TAILS`, `engine/src/masks/os/shared/guarded.rs:31-38`: `.claude/settings.json`,
    `.claude/settings.local.json`, `.claude.json`, `.codex/config.toml`, `.codex/hooks.json`,
    `.codex/requirements.toml`), in jeder Tiefe; die Liste kommt aus `crate::masks` (eine Quelle). Kein
    `!`-Muster schließt sie ein. Grund: der Abgleich des Hauptgeräts würde sie sonst in den Ordner eines Geräts
    mit aktiver Maskenliste schreiben, an dessen Sperre vorbei. Folge (dokumentiert): Projekt-Einstellungen
    der Agent-Hosts gelten je Gerät und werden nicht verteilt;
  - mehrdeutige Build-Ausgaben `target`, `build`, `bin`, `obj`, `dist` **nur außerhalb eines Ordners namens
    `src`** (Vorbild `Gradle.gitignore`: `**/build/` mit `!**/src/**/build/`, Referenz §4): eingebaut als
    Ausschluss plus eingebauter Wiedereinschluss `**/src/**/<name>`. `native/src/bin/se.rs` bleibt gesynct,
    `native/target` nicht (B-04). Nicht eingebaut: `out`, `debug`, `env`, `vendor`, `coverage`.
  - `.git`: Jedes Gerät behält seinen eigenen Git-Stand (Commits, Zweige, Index). Folge: was auf A committet
    wurde, erscheint auf B als geänderte Dateien im Arbeitsbaum, bis B denselben Stand holt (z. B. per
    `git pull`/`fetch`); `!.git` schließt das Repo ein (nicht empfohlen: gleichzeitige Git-Schreibvorgänge
    können es beschädigen) (N-03).
- **Semantik (B-12, B2-10; Abweichung von Git bewusst):** Je Pfad werden die Ebenen (jeder Vorfahr, dann der Pfad
  selbst) von oben nach unten geprüft. Auf jeder Ebene gilt: zuerst die Projektregeln (gitignore-Form; die
  letzte zutreffende Regel entscheidet, `!` = einschließen); trifft keine Projektregel, die eingebauten Regeln
  (eingebauter Wiedereinschluss vor eingebautem Ausschluss). Die tiefste Ebene mit einer Entscheidung gilt.
  Damit schlägt jede Projektregel jede eingebaute Regel (Projektregel `src/gen/build/` schließt aus, obwohl der
  eingebaute Wiedereinschluss `**/src/**/build` passt). Ein ausgeschlossener Ordner wird betreten, wenn ein
  *verankertes* `!`-Muster (mit `/`, ohne `**` am Anfang) darunter beginnt; unverankerte `!`-Muster wirken nur
  dort, wohin der Walk ohnehin kommt. Muster ohne `/` gelten in jeder Tiefe, mit `/` ab dem Arbeitsordner; `*`
  trifft kein `/`.
  Fest ausgeschlossene Pfade (`.se-project`, die Host-Einstellungen oben) gelten vor allen Regeln.
- **Sichtbarkeit (B-04, B2-10):** `status` nennt je Arbeitsordner die vorhandenen Ordner, die wegen eines
  mehrdeutigen Namens (`target`, `build`, `bin`, `obj`, `dist`) ausgeschlossen sind (Suche bis Tiefe 6, höchstens
  10 000 Einträge, Abbruch gemeldet), mit dem Hinweis „mit `!<pfad>` einschließen“.
- **Walk neben den Daten:** Host-Muster sind die Ausschlussmuster, deren Namen in keinem `!`-Muster (eingebaut
  oder Projekt) als Bestandteil vorkommen; enthält ein `!`-Muster einen Platzhalter außer `**`, werden keine
  Host-Muster gesendet (der entfernte Walk lässt nie mehr aus als dieses Gerät, U3). Die eingebauten Namen
  `target`, `build`, `bin`, `obj`, `dist` sind damit nie Host-Muster.
- **Darstellung im Setup (B4-06):** Das verwaltete Setup trägt drei Listen: `ignore` (eingebaute und
  Projekt-Ausschlüsse als Globs, wie bisher), `keep` (Wiedereinschlüsse, neu) und `fixed` (fest Ausgeschlossenes,
  neu: `.se-project` und die Host-Einstellungen). `fixed` füllt das Projektmodul aus `crate::masks`
  (neue öffentliche Funktion `masks::host_setting_tails()` über die bisher private Liste
  `engine/src/masks/os/shared/guarded.rs:31-38`); `transfer` kennt nur die Muster, nicht ihre Herkunft
  (Schichtregel). `KeepRules` (`transfer/src/bisync/core/keep.rs`) prüft `fixed` vor allen anderen Regeln; kein
  `keep`-Muster hebt es auf. Die `fixed`-Muster stehen zusätzlich in `ignore`, damit eine ältere se-Fassung, die
  `fixed=` nicht kennt (U4), sie ebenfalls auslässt. Persistenz `keep=`/`fixed=` je Muster wie `ignore=`
  (`transfer/src/syncjobs/os/shared/persistence_codec.rs:66-69`). Der Echtzeit-Filter
  (`engine/src/daemon/os/shared/job_triggers.rs:17-38`, heute nur `ignore`) wendet dieselben `KeepRules` an,
  damit Änderungen in wieder eingeschlossenen Ordnern (z. B. `node_modules/pkg`) einen Lauf auslösen.
- Ausgeschlossenes bleibt unberührt (Auslassung, kein Löschen, kein Basiseintrag; Referenz §3.5).

### C4 Start Work, Einfrieren, Schreibregeln (T4, T6, T9; Tor 1 B-02, B-03, B-11, B-14, B-21, N-07, B2-01, B2-06, B2-07, B2-14, B2-17, B2-18, B3-02, B3-03, B3-09, B3-12, N3-02, B4-01, B4-02, B4-04, B4-05, B4-07, B5-01, B5-02, B5-03, B5-05, B5-08, N5-01, N5-02, N5-03, B6-01, B6-02, B6-03, B6-04, N6-01, N6-03, N6-04)
- `start(goal, reason)` verlangt beide Texte (je 1–500 Zeichen). Der Auftrag gilt je Projekt und Gerät; ein
  zweites `start` am selben Gerät tritt bei und meldet das laufende Ziel (T9). Folge (N-07): alle Agenten am Ort
  teilen den Auftrag; `submit` gibt auch halbfertige Änderungen anderer Agenten am Ort ab. Der Stop-Hook hält
  nur beteiligte Sitzungen fest (C6, B2-15).
- **Einfrier-Marken (B2-01, B2-18):** Eine Marke ist eine Datei `<sync-daten>/project-frozen/<lock_id>.<grund>`
  mit `grund` = `hub` oder `member-<16 Hex-Zeichen sha256(Geräte-ID)>`; Inhalt (JSON): Projekt-ID, Projektname,
  Gerätename, Ziel, seit. Anlegen mit `create_new` (atomar), Entfernen mit `remove_file`; jede Ursache hat ihre
  eigene Datei, es gibt kein Lesen-Ändern-Schreiben einer gemeinsamen Datei. Modul
  `transfer/src/bisync/os/shared/freeze_marks.rs` (`set(lock_id, grund, info)`, `clear(lock_id, grund)`,
  `reasons(lock_id) -> Vec<FreezeInfo>`). Marken setzt und löscht nur das Projektmodul des Hauptgeräts.
- **Kennung der Marke (B3-09):** Das Projektmodul löst beide Seiten eines Projekt-Setups wie der Lauf auf
  (`connect::resolve_endpoint`, derselbe Weg wie `engine/src/daemon/os/shared/job.rs:152-179`) und bildet
  `bisync::pair_lock_id(a, root_a, b, root_b)` (`transfer/src/bisync/os/shared/pair_lock.rs:94-106`). Der Takt
  bildet die Kennung in jedem Durchgang neu; ändert sie sich (geänderte Backend-Identität), setzt er die Marke
  unter der neuen Kennung und entfernt die alte erst, wenn die Bestätigung unter der neuen vorliegt. Trifft die
  Identitätsmigration eines Laufs (`backend_identity_migration.rs:86-92`) auf eine Marke, meldet
  `orchestration.rs:207-216` den Lauf ebenfalls als eingefroren (`Outcome.frozen`), nicht als Fehler
  „Backend-Identität“.
- **Reichweite (N3-02):** Die Marke hängt an `pair_lock_id` der beiden Wurzeln, nicht an der Job-Kennung. Ein
  Nutzer-Setup mit genau denselben beiden Wurzeln wird deshalb mit eingefroren (gleiche Paarsperre); Setups mit
  anderen Wurzeln (Unterordner, andere Gegenseite) nicht.
- **Prüfung in der Paarsperre (B2-01):** `PairLock::acquire` (`transfer/src/bisync/os/shared/pair_lock.rs:32-49`)
  prüft die Marken **nach** erfolgreichem `try_lock`: liegt eine Marke vor, gibt es die Sperre sofort frei und
  liefert `io::Error::other(FrozenPair { project, device, goal })` (Art `Other`, nicht `WouldBlock`; deshalb
  kehrt `acquire_wait` `:52-83` sofort zurück, statt bis `lock_wait` zu warten). Erkennung über
  `bisync::frozen_pair(&io::Error) -> Option<&FrozenPair>` (`get_ref` + `downcast_ref`). Neue Funktionen nur für
  das Projektmodul: `PairLock::try_acquire_ignoring_freeze(lock_id)` (ohne Warten, für den Takt) und
  `PairLock::acquire_ignoring_freeze_wait(lock_id, wait, cancel)` (für `start` auf dem Hauptgerät).
  Garantie: das Hauptgerät legt die Marke an **bevor** es die Sperre einmal ohne Markenprüfung nimmt und
  freigibt; jeder Lauf, der die Sperre danach nimmt, sieht die Marke; ein Lauf, der sie vorher nahm, wird
  abgewartet. Erst danach gilt das Paar als bestätigt eingefroren.
  Zuordnung der Ablehnung (B3-03): `orchestration.rs:194-205` setzt `Outcome.frozen = Some(Meldung)` (neues
  Feld von `Outcome`, `transfer/src/bisync/os/shared/orchestration.rs:16-39`) statt „Paarsperre“-Fehler. Die eine
  Laufklassifikation `classify_run` (`transfer/src/syncjobs/os/shared/job_state_classify.rs:22-70`) ordnet
  `frozen` wie `busy` ein: `AttemptOutcome::Cancelled` (zählt nichts, keine Rückstellung, Auslöser bleibt),
  Status „eingefroren: Gerät <Name> arbeitet (Ziel …)“. Grund: ein Einfrieren ist geplant und kein Fehler; als
  Fehlschlag würde es Rückstellung und Fehlermeldungen auslösen und den Abgleich nach `submit` verzögern.
  **Zuordnung der Host-Ablehnung (B7-04):** Lehnt der Host von X eine Schreibanfrage eines bereits laufenden Laufs
  ab, trägt die Antwort die neue additive Fehlerart `FsErrorKind::Frozen` (`engine/src/share/core/wire.rs:334`;
  ältere Gegenstellen lesen sie über `#[serde(other)]` als `Unknown`). Der Host erkennt die Ablehnung des Tors an
  ihrem Fehlertyp `bisync::FrozenPair` (`fs_error.rs` `kind_of`); der Client wandelt `Frozen` in einen
  `io::Error` der Art `PermissionDenied` mit Inhalt `FrozenPair` zurück. `orchestration.rs` setzt bei einem Fehler
  mit `FrozenPair` `Outcome.frozen`; `classify_run` ergibt `Cancelled` „eingefroren“, keine Rückstellung, keine
  Zugriffsmeldung. Gegenstelle älterer Fassung: bleibt `Failed` (Grenze).
  Hintergrunddienst, Desktop (`gui/src/app/os/shared/sync_manual_run.rs`) und Android
  (`mobile/src/mobile/os/shared/domains/sync_run.rs`) erhalten die Einordnung damit gleich; Konfliktlösung, Zusammenführung und
  Versionswiederherstellung zeigen den Text des Fehlers (`Display` von `FrozenPair`: „Eingefroren: Projekt
  <Name>, Gerät <Name> arbeitet (Ziel …) – nach `submit` wieder möglich“) (N2-03).
  Da jeder Lauf, jede Konfliktlösung, jede Zusammenführung, jede Versionswiederherstellung und jede Einzelaktion
  der Vorschau die Paarsperre mit Markenprüfung nimmt (U11), gilt das Einfrieren an allen Oberflächen ohne
  einzelne Prüfstellen; nur rein lesende Nehmer (unten) nehmen sie ohne Markenprüfung.
- **Arbeitszustände (N5-01, B6-04, N6-02 Nr. 10):** `WorkState` je Projekt und Gerät:
  - `Idle`;
  - `Active { seq, goal, reason, since }`;
  - `Submitting { seq }`: nur auf dem Hauptgerät, die Abgabe läuft. Schreiben in Arbeitsordnern wird mit „Abgabe
    läuft – Ergebnis abwarten“ abgelehnt, weil die Abgabeläufe gerade in diese Ordner schreiben. Der Stop-Hook hält
    wie bei `Active`. Bricht der Prozess ab, setzt der nächste `submit` oder `status` auf dem Hauptgerät die Abgabe
    fort;
  - `Submitted`: nur auf einem Mitglied, die Abgabe ist angefragt, das Ergebnis kommt über den Takt des
    Hauptgeräts (C5). Schreibregel wie „kein Auftrag“, der Stop-Hook hält nicht. `start` wird in diesem Zustand
    abgelehnt: „Abgabe läuft noch – Ergebnis abwarten (`project status`)“;
  - `Conflicts { paths, waiting_for_hub }`: `waiting_for_hub` heißt, die Lösung von X wartet auf das Ende eines
    Auftrags des Hauptgeräts (C5). `start` ist erlaubt, die Konflikte bleiben in `status`. `resolve` während
    `Active` wird mit „erst `submit` – Konflikte danach lösen“ abgelehnt, weil die Lösung einen frischen Lauf des
    Paars braucht, den das Einfrieren anhält.

  Einen Zustand `Starting` gibt es nicht: `start` speichert sofort `Active`. Einfrierstände: auf dem Hauptgerät
  je Paar `confirmed` oder `pending(Ursache)`; auf jedem Gerät `host_quiet` (Schutz im Share-Host ist wirksam,
  unten).
- **Zwei Seiten des Einfrierens (B6-01, B7-01):** Eingefroren werden die Arbeitsordner eines Geräts gegen jede
  Dateianfrage eines anderen Geräts über Share (se-Dateiprotokoll). Share-Exec (auch über die MCP-Werkzeuge
  `exec`/`shell` mit entferntem Ziel), Bildschirmfernsteuerung und Zugänge außerhalb von se (SMB-Freigabe,
  SSH/SFTP-, WebDAV-Server auf dem Gerät, Cloud-Sync-Programme, Netzlaufwerk als Projektordner) werden nicht
  eingefroren (Grenze, Doku und Skill).
  1. Auf jedem Gerät lehnt der eigene Share-Host Schreibanfragen anderer Geräte in die Arbeitsordner eines Projekts
     ab, solange der eigene Zustand dieses Projekts `Active` oder `Submitting` ist (unten „Schutz im Share-Host“).
     Ein Mitglied wird von anderen Geräten nur über seinen Share-Host beschrieben, denn alle Setups laufen auf dem
     Hauptgerät (C1). Damit erzwingt das Mitglied sein Einfrieren selbst. Das gilt unabhängig davon, ob der Dienst
     des Hauptgeräts läuft, ob das Hauptgerät erreichbar ist, über welche Dateianfrage es schreibt (Lauf, Konfliktfenster,
     Zusammenführung, Versionswiederherstellung, „Datei synchronisieren“, Nutzer-Setup mit denselben Wurzeln,
     se-Schreibwerkzeuge über `share://`) und welche se-Fassung der schreibende Prozess dort hat.
  2. Auf dem Hauptgerät schreiben dessen eigene Läufe und Einzeldatei-Wege lokal in seine Arbeitsordner. Dort
     wirken die Marken `hub` und die Bestätigung über die Paarsperre (unten).
  3. Marken `member-<X>` auf dem Hauptgerät halten die Läufe der Paare eines eingefrorenen Mitglieds ruhig an:
     keine abgelehnten Schreibversuche, keine Übertragung halbfertiger Dateien von X zum Hauptgerät. Die Dateien
     von X schützt Nr. 1, nicht diese Marke.
- **Schutz im Share-Host (B6-01, N6-02 Nr. 7, N6-03):**
  - **Wo geprüft wird:** Alle schreibenden Wege von `GuardedBackend` (`engine/src/share/core/fs_guard_backend.rs`)
    rufen `write` bzw. `destructive` (`:50-59`): `open_write*` (`:177-206`), `copy_file` (`:212-214`), die Stages
    (`:225`, `:230`), die Makro-Wege `write_delegate` (`:96-101`), die Massenwege (`:371-395`) und
    `fs_guard_extensions.rs` (`:18-120`). Beide enden in `TargetPolicy::write`
    (`engine/src/share/os/shared/fs_host_policy.rs:141-160`).
  - **Neue Prüfung:** Dort ruft der Host für lokale Freigaben (`self.local`) nach den bisherigen Prüfungen
    `crate::project::host_gate::check_remote_write(path, effective)` auf (neu,
    `engine/src/project/os/shared/host_gate.rs`; `effective` wie `:153`, `:163-171`).
  - **Ablehnung:** Liegt der wirksame Pfad im Arbeitsordner eines registrierten Projekts oder enthält er einen
    Arbeitsordner (Umbenennen/Löschen eines Vorfahren, B7-02 (c); Pfadvergleich „Host-Pfadvergleich“ unten) und ist
    dessen Zustand auf diesem Gerät `Active` oder `Submitting`, antwortet der Host mit `io::ErrorKind::PermissionDenied`
    und dem Text „Eingefroren: Projekt <Name>, Gerät <Name> arbeitet (Ziel …) – nach `submit` wieder möglich“. Ein
    unlesbarer Arbeitszustand eines solchen Projekts → Ablehnung „Projektzustand nicht lesbar“ (B7-03 Nr. 5).
    Fehlerkennung auf dem Draht: Ablehnungen des Tors tragen eine eigene Kennung (B7-04, unten
    „Zuordnung der Host-Ablehnung“).
  - **Kosten ohne Projekt:** Ohne registriertes Projekt liest die Prüfung nur das Verzeichnis `<AD>/projects/`. Der
    Prozess hält die Projektliste, solange Namen und Änderungszeiten der `.conf`-Dateien gleich sind (B7-03 Nr. 6);
    den Arbeitszustand liest er je Anfrage.
  - **Alle Wege (B7-02 (a)):** `TargetPolicy::write` erreichen `GuardedBackend`, die Vorprüfungen
    `require_target_write`/`require_target_destructive(_observed)` (`engine/src/share/core/fs.rs:291-318`), der
    Schutzgang `fs_host_destructive.rs:38` und die Bereichsstufen (`server_stage_ranges.rs`). Vorprüfungen und
    Schutzgang verwerfen den Halter sofort (die eigentliche Operation prüft erneut über `GuardedBackend`).
  - **Bereichsstufen (B7-02 (b)):** Jeder Block (`server_stage_ranges.rs:370` `claim.write`) prüft das Tor erneut
    und hält dessen Halter für die Dauer des Blocks. Ein vor `start` angenommener Bereich schreibt danach nicht
    weiter; der Abschluss wird abgelehnt, die Stufe entfernt, die Zieldatei bleibt unverändert.
  - **Fähigkeitsabfragen (B7-02 (d)):** `staged_write_capabilities`, `probe_staged_write_capabilities` und
    `mount_path_capabilities` (`fs_guard_backend.rs:274-299`) prüfen ohne Tor (`TargetPolicy::write_ungated`);
    ein Einfrieren meldet keine Fähigkeitsminderung.
  - **Stufenreste (B7-02 (e), Grenze):** Das Entfernen von Stufendateien eines abgebrochenen Laufs des
    Hauptgeräts im Arbeitsordner von X lehnt der Host während `Active` ab; sie bleiben bis zum nächsten Lauf nach
    `submit`. Der Walk überspringt Stufennamen (Prüfung in M4; trifft das nicht zu, Abweichung `A-..`).
  - **Host-Pfadvergleich (B7-03):** Vergleich über die Identität der Ordner (Datenträger und Datei-ID über
    `fs_path_adapter::directory_identity`, wie `fs_host_policy.rs:317`): ein Pfad liegt im Arbeitsordner, wenn ein
    Vorfahre des wirksamen Pfads (einschließlich seiner selbst) dieselbe Identität hat; er enthält einen
    Arbeitsordner, wenn ein Vorfahre des Arbeitsordners die Identität des Pfads hat. Damit gelten Groß/Klein und
    Verknüpfungen so, wie das Dateisystem sie auflöst (Linux/Android mit `casefold`, exFAT, NTFS; Windows außerhalb
    von ASCII). `effective == None` → Vergleich des angegebenen Pfads ohne Groß/Klein (Unicode-Kleinschreibung);
    Treffer → wie „im Arbeitsordner“. Jedes Projekt, dessen Ordner den Pfad enthält, wird geprüft (verschachtelte
    Projekte, B7-03 Nr. 4).
  - **Unverändert:** Freigaben und Rechte bleiben wie sie sind (C8), Lesen bleibt frei (T2).
- **Nebenläufigkeit im Share-Host:** Jedes Projekt hat die Dateisperre `<AD>/projects/<id>.host.lock`
  (`std::fs::File::lock_shared` bzw. `lock`, dieselbe Familie wie `try_lock` in
  `transfer/src/bisync/os/shared/pair_lock.rs:44`).
  - **Host:** Er nimmt die Sperre geteilt **vor** dem Lesen des Zustands. Eine Einzeloperation hält sie bis zu ihrem
    Ende. Ein Schreiber hält sie bis zu seinem Schließen: `TargetPolicy::write` gibt dazu einen undurchsichtigen
    Halter zurück, den `GuardedBackend` an den Operationsaufruf bzw. an `GuardedWriter` bindet
    (`engine/src/share/core/fs_guard_io.rs:25-40`). `core` hält den Wert nur und macht damit keine E/A.
  - **`start`:** Er speichert erst `Active` und nimmt danach die Sperre einmal exklusiv, höchstens 60 s lang. Ist
    sie frei, ist jede vorher zugelassene Operation beendet, und jede spätere sieht `Active`. Dann gilt `host_quiet`
    für die Folgenummer des Auftrags.
  - **Große Übertragung läuft noch:** Ist die Sperre nach 60 s noch belegt, meldet `start` „Eine Übertragung eines
    anderen Geräts in einen Arbeitsordner läuft noch – Schreiben dort bis zu ihrem Ende gesperrt“ (ohne Gerät und
    Ordner: eine Dateisperre trägt keinen Halter, B7-02 (f)). `write_check` versucht dann bei jeder Prüfung
    `try_lock` exklusiv und vermerkt bei Erfolg `host_quiet`, rein lokal ohne Netz.
  - **Frist und Abfrage (B7-02 (h)):** `start` fragt `try_lock` exklusiv alle 100 ms bis 60 s ab (die
    Standardbibliothek bietet kein Sperren mit Frist). Bei dauerndem Anfragestrom, in dem jede Abfrage eine
    geteilte Sperre trifft, bleibt `host_quiet` falsch (sicher: Schreiben gesperrt) bis zu einer erfolgreichen
    Abfrage in `write_check` oder `status`.
  - **Sperrreihenfolge (B7-02 (g)):** `start` wartet auf die Host-Sperre ohne die Sperre von `ProjectStore`. Der
    Host liest den Arbeitszustand ohne die Store-Sperre; der Zustand wird atomar ersetzt (`write_private_atomic`).
  - **Hauptgerät (N7-03 Nr. 7):** Die Host-Sperre und `host_quiet` gelten auf jedem Gerät, auch auf dem
    Hauptgerät; dessen Schreibregel verlangt zusätzlich `host_quiet` (weitere Schreiber auf der Projektfreigabe des
    Hauptgeräts werden nur gewarnt, C8).
- **Fassung des eigenen Dienstes (N6-03):**
  - **Merkdatei (N7-01):** Ein einziger Schreibort: `write_heartbeat` (`state.rs:221`) schreibt nach dem
    Herzschlag `<AD>/projects/host-gate.json` mit Fassung und Zeit (Sekunden). Damit folgt sie jedem Herzschlag
    (`run_loop.rs:87`, `:233`, `:284`); ein Dienst älterer Fassung schreibt sie nicht.
  - **Prüfung bei `start`, `status` und `write_check`:** Läuft ein Dienst (`state.rs:238` `is_running`) und ist die
    Zeit der Merkdatei älter als die Zeit des Herzschlags minus ein Takt (Vorgabe 15 s, `state.rs:7`) minus 2 s,
    läuft eine ältere Fassung ohne den Schutz. Dann lehnt `start` ab: „Hintergrunddienst neu starten – die laufende
    Fassung schützt die Arbeitsordner nicht“; `status` meldet es; `write_check` sperrt während `Active` das
    Schreiben mit derselben Meldung. Verbleibendes Fenster (Grenze): startet ein Dienst älterer Fassung nach dem
    Ende eines neuen Dienstes, gilt die alte Merkdatei bis zu einem Takt plus 2 s als frisch.
  - **Ohne Dienst:** Läuft kein Dienst, gibt es keinen Share-Host und damit keinen Schreibweg von außen.
  - **Android:** Annahme, nicht geprüft: der eingebettete Dienst der App betreibt den Share-Host über denselben
    `run_loop`. M10 belegt das; trifft es nicht zu, schreibt die Startstelle des Android-Hosts die Merkdatei.
- **Reihenfolge Zustand → Marken (B4-02, N5-02, N5-03, B6-02, N6-02 Nr. 3):** Arbeitszustand und Marken ändern
  sich nur unter der Sperre von `ProjectStore` (`engine/src/project/os/shared/store.rs:19`, Dateisperre über alle
  Prozesse des Geräts):
  - `start` auf dem Hauptgerät: unter der Sperre Zustand `Active` (Folgenummer, alle Paare `pending`)
    speichern, dann die Marken `hub` setzen; erst danach (ohne Sperre) auf Halter warten und unter der Sperre
    `confirmed` eintragen;
  - `submit` auf dem Hauptgerät: unter der Sperre Zustand `Submitting` speichern, dann die Marken `hub`
    entfernen; danach die Läufe;
  - Marke `member-<X>`: Wer den Zustand von X gültig gelesen hat (Folgenummer n, eingefroren ja/nein), vergleicht
    unter der Sperre n mit der gespeicherten Folgenummer:
    - n größer → Zustand speichern, dann Marke setzen (eingefroren) bzw. entfernen (nicht eingefroren);
    - n gleich → Marke an den gespeicherten Zustand angleichen, also eine fehlende setzen bzw. eine überzählige
      entfernen (B6-02 Nr. 1);
    - n kleiner → Lesung verwerfen.

    Ein Leser mit älterem Stand kann so keine frische Marke entfernen. Ein abgebrochener Zwischenstand
    gleicht sich mit der nächsten Lesung an;
  - Anlegen einer Marke mit `create_new`: `AlreadyExists` gilt als gesetzt (B6-02 Nr. 2);
  - Marke `hub` entfernen:
    - `submit`, `leave` bzw. Auflösen des Hauptgeräts;
    - nach einem Umzug die Marke unter der alten Kennung, sobald unter der neuen bestätigt ist;
    - Takt und `cleanup`, wenn der Zustand des Hauptgeräts unter der Sperre neu gelesen weder `Active` noch
      `Submitting` ist **und** die Marke älter als 60 s ist.

    Marken `member-<X>` entfernen zusätzlich `remove_member` und `cleanup` (N6-02 Nr. 3). Marken `hub` setzen
    nur `start` und – als einzige Ausnahme – der Takt beim Umzug auf eine neue Kennung (Zustand `Active`, unter
    der Sperre, N5-02);
  - unter der Sperre stehen nur lokale Lesen-Ändern-Schreiben-Schritte: kein Lesen über Share, kein Warten auf
    eine Paarsperre (nur das nicht wartende `try_acquire_ignoring_freeze`). Hook und `project_guard` warten
    höchstens 5 s auf die Sperre; danach entscheidet der Hook nichts (Fehlerverhalten unten), und
    `project_guard` lehnt mit „Projektzustand gerade belegt – erneut versuchen“ ab.
- **Bestätigung auf dem Hauptgerät (B3-02, B6-02 Nr. 3–4):** Für die eigenen Paare gilt ein Paar als
  eingefroren bestätigt, wenn drei Bedingungen erfüllt sind:
  1. die Marke `hub` liegt unter der aktuellen Kennung (`freeze_marks::reasons`);
  2. das Hauptgerät hat die Paarsperre danach einmal ohne Markenprüfung frei vorgefunden
     (`try_acquire_ignoring_freeze` bzw. `acquire_ignoring_freeze_wait`);
  3. `confirmed` mit der Folgenummer ist eingetragen.

  Jeder schreibende Nehmer nimmt die Paarsperre über `PairLock::acquire` mit Markenprüfung. Wer sie vor der Marke
  nahm, hält sie noch (dann `pending`, bis er endet); wer sie danach nimmt, erhält `FrozenPair`. Ein bestätigtes
  Paar wird nicht erneut geprüft und bleibt `confirmed`, solange die Marke unter der aktuellen Kennung liegt;
  lesende Halter ändern daran nichts. Fehlt die Marke oder wechselt die Kennung, fällt das Paar auf `pending`
  zurück, bis es unter der aktuellen Kennung bestätigt ist. Für Mitgliedspaare trägt das Hauptgerät `pending`
  bzw. `confirmed` in die Antwortdatei ein (Ausgang der 10-s-Wartezeit in Schritt 3 unten). Das ist dort nur
  Auskunft („Abgleich auf dem Hauptgerät angehalten: ja/ausstehend“), denn die Dateien von X schützt der Host
  von X.
- **„Unbestätigt“ auf dem Hauptgerät (B3-02):** Solange ein vor dem Einfrieren begonnener schreibender Nehmer
  die Paarsperre hält, kann er bis zu seinem Ende in die Arbeitsordner des Hauptgeräts schreiben. Die Prüfung vor
  dem Überschreiben (`transfer/src/bisync/os/shared/apply_guard.rs:7-20`) schützt nur Dateien, die vor dem
  Schreibvorgang des Laufs geändert wurden, nicht den Ablauf „gelesen, vom Lauf ersetzt, aus dem alten Stand
  zurückgeschrieben“. Deshalb sperren `project_guard::check` und `hook_project::pre_tool_use` auf dem Hauptgerät
  Schreiben in die Arbeitsordner eines nicht bestätigten Paars, mit „Einfrieren noch nicht bestätigt (<Ursache>)
  – `project status` abwarten, danach betroffene Dateien neu lesen“. `status` und `write_check` des Hauptgeräts
  bestätigen dabei selbst, nur lokal: eigene Marken, `try_acquire_ignoring_freeze`, kein Lesen über Share
  (B4-07, B6-03 Nr. 4).
- **Schreibregel auf einem Mitglied X (B4-01, B5-02, B6-01, B6-03):** Während `Active` schreibt X in seine
  Arbeitsordner, sobald `host_quiet` für die Folgenummer gilt. Die Prüfung ist rein lokal: eigener Zustand plus
  `host_quiet`, kein Lesen über Share, kein Warten auf das Hauptgerät. Es gibt deshalb keine Abhängigkeit vom
  Dienst oder von der Erreichbarkeit des Hauptgeräts. Arbeiten ohne erreichbares Hauptgerät (Laptop unterwegs)
  ist möglich, und kein Weg des Hauptgeräts schreibt in dieser Zeit in die Arbeitsordner von X.
- **Mitglied X startet (B2-06, B2-07, N6-04):**
  1. X speichert unter der Sperre von `ProjectStore` den Zustand `Active` (Folgenummer).
  2. X schreibt signiert `frozen: true` + Folgenummer in `.se-project/state/<X>.json` im eigenen Ordner, damit das
     Hauptgerät seine Läufe ruhig anhält.
  3. X nimmt die Host-Sperre exklusiv (oben).
  4. X wartet höchstens 10 s auf die Antwort des Hauptgeräts, nur als Auskunft.

  `StartReport` nennt `host_quiet`, die Antwort des Hauptgeräts (oder „ausstehend“) und immer „Dateien, die vor
  `start` gelesen wurden, vor dem Ändern neu lesen“.
- **Hauptgerät startet (B2-07, B3-02, N6-02 Nr. 8, N6-04):** Reihenfolge oben. Je Paar wartet es mit
  `acquire_ignoring_freeze_wait` auf das Ende eines laufenden Halters, zusammen höchstens 120 s. Paare, die in der
  Zeit nicht frei werden, meldet `start` als „Einfrieren unbestätigt – Paarsperre von <Setup> belegt (<Art des
  Halters, soweit das Laufkennzeichen sie nennt>); Schreiben in <Arbeitsordner> bis zur Bestätigung gesperrt“.
  `StartReport` nennt abgewartete Halter mit „vor dem Ändern neu lesen“. Bestätigt wird später durch Takt,
  `status`, `write_check` oder `run_project_job`.
- **Lauf eines Mitgliedspaars (B4-01, B5-03, N5-03, B6-05 Nr. 3):** `run_project_job` und der Takt starten den
  Lauf eines Paars Hauptgerät ↔ X nur, wenn der Zustand von X **in diesem Vorgang** gültig gelesen wurde
  (Signatur gültig, Folgenummer nicht kleiner als die gespeicherte) und nicht eingefroren ist. Ablauf nach dem
  Nehmen der Projektsperre:
  1. Zustand von X lesen: direkt über `open_read` des Share-Orts, Zeitgrenze 3 s. Der Share-Client schickt dafür
     bei jedem Aufruf eine Leseanfrage (`engine/src/share/core/backend.rs:189-191` → `peer_request.rs:284-287`).
     Im Dienstprozess wird ein Gerät nach einem Fehlschlag 30 s nicht erneut gelesen;
  2. nicht gültig gelesen (Zeitgrenze, Übertragungsfehler, ungültige Signatur, kleinere Folgenummer, Datei fehlt,
     nachdem schon eine gültige gelesen wurde) → kein Lauf, Ergebnis „Zustand von <X> nicht lesbar –
     übersprungen“. Die Einordnung ist `Cancelled`, der Auslöser bleibt. Der Status wird einmal beim Übergang
     geschrieben, es gibt keine Protokollzeile je Versuch. Fehlt die Datei und wurde nie eine gültige gelesen, geht
     es weiter wie bei „nicht eingefroren“: X hat nie eingefroren, und ein späteres Einfrieren schützt der Host
     von X;
  3. eingefroren → unter der Sperre Zustand speichern und Marke `member-<X>` setzen. Ohne Sperre folgt
     `acquire_ignoring_freeze_wait` mit höchstens 10 s: frei → `confirmed`, weiter gehalten → `pending` mit Ursache
     „Paarsperre belegt“. Die Antwort wird unter der Sperre geschrieben. Es gibt keinen Lauf, Ergebnis
     „eingefroren“;
  4. nicht eingefroren → Marke nach der Folgenummer-Regel angleichen, dann Lauf;
  5. nach dem Lauf Zustand von X erneut lesen: eingefroren → wie Schritt 3; nicht lesbar → keine Antwort.

  Damit X nicht durch eine fremd gelöschte Zustandsdatei dauerhaft angehalten wird, schreibt X sie neu, wenn sie
  fehlt oder ungültig ist. Das tun `status`, `write_check` und der Takt von X (B6-04 Nr. 3). Auf dem Hauptgerät
  startet `run_project_job` keinen Lauf eines Paars dieses Projekts, solange der eigene Zustand `Active` ist
  (lokale Datei, unabhängig von der Kennung der Marke, N5-02). `submit` läuft im Zustand `Submitting`.
- **Eingefrorene Setups im Hintergrund (B4-04, B5-07 Punkt 2):** `run_for`
  (`engine/src/daemon/os/shared/job.rs:22`) verzweigt für Jobs mit `project` vollständig in
  `job_project::run_from_daemon` (neu), **bevor** es bei `:31` ein Laufkennzeichen schreibt.
  - **Ruhiges Überspringen:** Dort prüft `frozen_skip(job)` zuerst die Marken der Paarkennung. Das sind lokale
    Dateien; die Kennung kommt aus dem Arbeitszustand des Projekts, gepflegt vom Takt (C4 „Kennung der Marke“).
    Liegt eine Marke vor, endet der Auslöser ohne Laufkennzeichen, ohne Zustandsschreiben und ohne
    Protokollzeile. Den Status „eingefroren: …“ schreibt es einmal beim Übergang.
  - **Nach dem Einfrieren:** Ist die Marke entfernt, läuft das Setup beim nächsten Auslöser oder durch `submit`.
  - **Kosten:** Je Durchgang der Hauptschleife (Standard 15 s) bleibt nur die Dateiprüfung der Marken.
    `job_supervisor.rs` (498 Zeilen) bleibt unverändert.
- **Lesende Nehmer der Paarsperre (B4-05, B5-01, B5-05, N6-01):** Die Markenprüfung gilt nur für schreibende
  Nehmer.
  - **Eigene Typen:** Rein lesende Nehmer erhalten die Sperre als eigenen Typ `PairReadLock` über
    `PairLock::acquire_for_reading(lock_id)` bzw. `acquire_for_reading_wait(lock_id, wait, cancel)`. Das ist neu,
    ohne Markenprüfung und ohne Umwandlung in `PairLock`. Proben des Projektmoduls erhalten den Typ `PairProbe`
    (`try_acquire_ignoring_freeze`, `acquire_ignoring_freeze_wait`), der nur gehalten und freigegeben werden kann.
  - **Was beide Arten annimmt:** Die Funktionen, die nur den Nachweis einer gehaltenen Sperre brauchen,
    nehmen beide Arten über den Trait `PairHeld`: `pending_merge_relatives` (`merge_resume.rs:65`),
    `orchestration_plan::protect_pending_spelled` (Aufruf `preview.rs:100-107`) und `backend_identity_migration::migrate`
    (Aufruf `preview.rs:71-72`; ändert nur Zustandsdaten des Abgleichs, keine Nutzerdateien).
  - **Was nur `PairLock` annimmt:** Alle schreibenden Funktionen nehmen weiter nur `&PairLock`: `single_recorded.rs:47`,
    `version_restore.rs:14`, `versions.rs:185`, `:208`, `:221`, `version_ops.rs:36`, `:141`, `:150`, `:158`,
    `:170`, `replica_state.rs:38`, `:46`, `resolve.rs:163`. Ein Aufruf mit lesender Sperre lässt sich deshalb
    nicht übersetzen.
  - **Lesende Nehmer:**
    - Planung der Vorschau `transfer/src/bisync/os/shared/preview.rs:70` (Wartevariante);
    - aufgezeichnete Pfade `recorded_paths.rs:25`;
    - gespeicherte Eingaben offener Zusammenführungen `merge_resume.rs:17` (`pending_merge_for_key`);
    - Liste offener Zusammenführungen nach einem Desktop-Lauf (`gui/src/app/os/shared/sync_manual_run.rs:68`)
      und auf Android (`mobile/src/mobile/os/shared/domains/sync_merge_recovery.rs:37`).
  - **Schreibend bleibt:** die Einzelaktion der Vorschau `preview.rs:279` (`apply_preview_action`, Desktop „Datei
    synchronisieren“, `gui/src/app/core/preview_core.rs:162`) nimmt weiter `PairLock::acquire` mit
    Markenprüfung.
- **Grenzen des Einfrierens (B2-17, N3-02, N6-02 Nr. 7, B7-01, dokumentiert in T4-Doku und Skill):** Dateianfragen
  anderer Geräte über den Share-Host lehnt der Host während `Active`/`Submitting` immer ab (oben), auch
  se-Schreibwerkzeuge und `se cp` über `share://`. Nicht eingefroren: Share-Exec (auch MCP `exec`/`shell` mit
  entferntem Ziel), Bildschirmfernsteuerung und Zugänge außerhalb von se (B7-01). Nicht eingefroren werden Schreibvorgänge, die auf dem eingefrorenen Gerät selbst
  entstehen, ohne die Paarsperre eines Projekt-Setups zu nehmen: Nutzer-Setups dieses Geräts mit anderen Wurzeln auf
  einen Arbeitsordner oder einen Ordner darin, Ad-hoc-Abgleiche (`gui/src/app/core/sync_core.rs:205-235`) und
  `se cp` in einen lokalen Arbeitsordner. Auf dem Hauptgerät wirken die Marken `hub` zusätzlich auf Nutzer-Setups
  mit genau denselben beiden Wurzeln.
  `status` warnt bei gespeicherten Setups ohne `project`, deren lokaler Ort in einem Arbeitsordner liegt oder
  einen enthält, mit deren Namen.
- **Schreibregeln (T6, T7):** Entscheidung `policy::write_verdict` für lokale Ziele und `project://`:
  - aktiver Auftrag: Schreiben nur in Arbeitsordnern; außerhalb abgelehnt (T6 „darf … nichts schreiben“);
  - kein Auftrag, Arbeitsordner: **ausgeführt mit Unterbrechungshinweis** „Kein Arbeitsauftrag aktiv – im
    Normalfall zuerst `start`; ohne Auftrag nur zum Lösen von Konflikten“ (Nutzer: „Kann er auch, ohne dass ein
    Arbeitsauftrag aktiv ist im Skriptordner arbeiten? muss er ja können zum Konflikte lösen.“ und
    „Unterbrechungskrypt mit dem Hinweis“); bei offenen Konflikten ohne Hinweis (B-21: Entscheidung, Wortlaut
    zitiert);
  - Hauptgerät, `Active`, Paar nicht `confirmed`: Schreiben in dessen Arbeitsordnern abgelehnt (B3-02);
  - Mitglied, `Active`, `host_quiet` für die Folgenummer noch nicht erreicht: Schreiben in Arbeitsordnern abgelehnt
    mit „Übertragung von <Gerät> läuft noch“ (B6-01);
  - `Submitting`: Schreiben in Arbeitsordnern abgelehnt mit „Abgabe läuft – Ergebnis abwarten“ (N6-02 Nr. 10);
  - `Submitted`: wie „kein Auftrag“ (B6-04 Nr. 4);
  - `.se-project`: nur über das Projektwerkzeug;
  - Lesen ist immer frei.
- **Stellen MCP:** eine Prüfung `project_guard::check(target, Change::{Entry, Tree})` an den Schreibstellen (U5)
  – bei `copy` nur für das Ziel, bei `move` für Quelle und Ziel (B-14); der Hinweis wird dem Werkzeugergebnis
  vorangestellt.
- **Stellen Host-Hooks (B2-14):** Ablauf in `cli/src/cli/hook.rs::run` nach einmaligem Lesen der Eingabe:
  1. `hook_event_name == "Stop"` → `hook_project::stop` (C6), Ende.
  2. `PostToolUse`: Werkzeug passt zum Job-Matcher (`hook_install::claude_job_matcher`, se `shell`/`exec`) →
     bisheriger Job-Hook (`post_tool_use`, `hook.rs:105-120`); sonst → `hook_project::post_tool_use`
     (Host-Schreibwerkzeug: Unterbrechungshinweis nach ausgeführtem Schreiben im Arbeitsordner ohne Auftrag;
     se-Schreibwerkzeug: Beteiligung der Sitzung über `tool_use_id`, C6 (c); den Hinweis gibt dort schon das
     Werkzeugergebnis), Ende.
  3. `PreToolUse`/`PreSkillShellCommand` → zuerst `hook_project::pre_tool_use` (lehnt bei aktivem Auftrag
     Schreiben außerhalb der Arbeitsordner ab; vermerkt beteiligte Sitzungen, C6), **vor** dem Frühausgang bei
     ausgeschalteter Maskensperre (`hook.rs:79-80`); eine Ablehnung wird ausgegeben, sonst folgt die bisherige
     Maskenprüfung unverändert.
  **Fehlerverhalten (B3-12):** der Projektteil des Hooks scheitert nie: jeder Fehler (Zustand unlesbar, Eingabe
  unerwartet) und jeder Abbruch (`std::panic::catch_unwind` um den Projektteil) ergibt „keine Entscheidung“ mit
  Meldung auf stderr; danach läuft die bisherige Maskenprüfung. Grund: der Claude-Handler trägt
  `onFailure: "block"` (`cli/src/cli/hook_install.rs:113-134`), und der Projektteil läuft jetzt bei jedem
  Werkzeugaufruf jeder Sitzung; ein Abbruch würde jedes Werkzeug sperren. Ohne registriertes Projekt liest der
  Projektteil nur das Verzeichnis `<AD>/projects/` und endet.
  Werkzeuge: Claude Code `Write`, `Edit`, `MultiEdit`, `NotebookEdit` (wie die Maskenprüfung,
  `cli/src/cli/hook_policy.rs:121`); Codex `apply_patch` (Matcher-Aliasse `Edit`/`Write`, Referenz Zeile 272).
  Installation: Claude `PostToolUse` bekommt eine zweite, synchrone Gruppe (Matcher Host- und se-Schreibwerkzeuge
  wie in C6 (c), Handler `claude_handler`, nicht der asynchrone Job-Handler); Codex
  `[[hooks.PostToolUse]]` mit Matcher `apply_patch` (`cli/src/cli/plugin/codex_hooks.rs`). Ausgabe: Claude Code
  `{"decision":"block","reason":…}` nach ausgeführtem Werkzeug; Codex ebenso – im Quelltext von Codex geprüft
  (Context7 `/openai/codex`, 2026-12-08: `codex-rs/hooks/src/engine/output_parser.rs` kennt für PostToolUse
  Block-Entscheidung, `additionalContext` und Rückmeldung; `codex-rs/core/src/tools/registry.rs`
  `PostToolUseFeedbackOutput` zeigt dem Modell den Grund statt der Werkzeugausgabe; PostToolUse läuft nur nach
  erfolgreichem Werkzeug). Der Grund beginnt deshalb mit „Änderung ausgeführt.“.
- **Pfadvergleich (B-11):** vorhandene Pfadteile werden kanonisch aufgelöst (Verknüpfungen, `..`), Vergleich
  komponentenweise, unter Windows ohne Groß/Klein (Plattformadapter `engine/src/project/os/windows.rs`/
  `engine/src/project/os/linux_os.rs`, nicht `os/shared`, N-08).
- **Grenzen (dokumentiert, B-14):** Shell- und Build-Befehle (`shell`/`exec` des MCP, das MCP-Werkzeug `se`, die
  Shell des Hosts) werden nicht geprüft (Builds müssen laufen; „Macht sein Bild“).

### C5 Submit Work und Konflikte (T7; Tor 1 B-01, B-02, B-15, B2-02, B2-05, B2-09, B3-01, B3-05, B3-06, B3-10, B3-17, B4-03, B4-08, B4-10, B4-12, B5-06, B5-07)
- **Projektsperre (B2-09, B3-05):** Alle Läufe der Setups eines Projekts auf dem Hauptgerät laufen nacheinander
  unter der Dateisperre `<sync-daten>/locks/project-<id>.lock` (`engine/src/project/os/shared/run_lock.rs`,
  Bauart wie `PairLock`), genommen **vor** dem Laufkennzeichen (`RunMark`) und der Paarsperre. Nehmer und
  Wartezeit:
  - Hintergrunddienst für Jobs mit `project` (`engine/src/daemon/os/shared/job_project.rs`): ohne Warten;
    besetzt → wie „besetzt“ der Paarsperre (`Outcome.busy`, `classify_run` → `Cancelled`, Auslöser bleibt);
  - Desktop „Jetzt“ und Android `sync.run` eines verwalteten Setups (`gui/src/app/os/shared/sync_manual_project.rs`
    neu, `mobile/src/mobile/os/shared/domains/sync_run_project.rs` neu): ohne Warten; besetzt → Meldung „Projekt
    <Name> wird gerade abgeglichen“;
  - `submit` und `resolve` auf dem Hauptgerät, Lauf-Faden des Takts: Warten höchstens 600 s (abbrechbar); danach
    je Paar „besetzt – erneut abgeben“ bzw. Anfrage bleibt für den nächsten Durchgang liegen.
  Grund: Hub↔X und Hub↔Y schreiben sonst gleichzeitig in denselben Ordner des Hauptgeräts
  (`engine/src/daemon/os/shared/job_supervisor.rs:15` `MAX_PARALLEL_JOBS = 4`); das führt zu Fehlläufen und
  unvollständigen Abgabeberichten.
  **Einzeldatei-Wege** (Konfliktlösung `resolve.rs:111`, Zusammenführung `merge_recorded.rs:72`,
  Versionswiederherstellung, Vorschau) nehmen nur die Paarsperre, nicht die Projektsperre. Begründung: jeder
  dieser Wege prüft unmittelbar vor dem Ersetzen die erwartete Signatur der Zieldatei (`resolve.rs`,
  `merge_precheck.rs`, `apply_guard.rs:7-20`); ein gleichzeitiger Lauf eines anderen Paars führt dort zu einer
  Ablehnung mit Meldung („geändert – erneut“), nicht zu stillem Überschreiben, und die überschriebene Fassung
  sichert die Versionierung. Dasselbe gilt heute für zwei Nutzer-Setups, die denselben Ordner teilen
  (bestehendes Verhalten). Eine Projektsperre in `transfer` bräuchte einen Port (Schichtregel `AGENTS.md`) für
  einen Fall ohne Datenverlust; Matrixzeile.
- **Lauf mit Konfliktliste und Läuferkennung (B3-06, B4-03, B5-07):** `engine/src/daemon/os/shared/job_project.rs`
  (neu, Export über `engine/src/daemon/mod.rs` für Desktop und Android) bietet `pub fn run_project_job(job,
  ctx: ProjectRunContext { runner: Runner, cause: RunCause, started: i64, heartbeat: Heartbeat, confirmed: bool }, cancel:
  &AtomicBool, progress: Arc<AtomicI64>, held: Option<&ProjectLockGuard>) -> ProjectRunReport`.
  `started` kommt vom Aufrufer (B6-05 Nr. 1): der Dienst gibt den Wert des Aufsehers mit `Heartbeat::Supervisor`
  (`engine/src/daemon/os/shared/job_supervisor.rs:363`, `:380`), damit dessen Erneuerung von `alive` (`:142-153`)
  und die Aufzeichnung abgestürzter Läufe (`:184-201`) greifen. Desktop und Android verzweigen für Projekt-Setups
  **vor** ihrem eigenen Kennzeichen und ihrer Erneuerung, je genau ein Ort (B7-05) – Desktop in `execute` vor dem
  Kennzeichen `:194` (`gui/src/app/os/shared/sync_manual_run.rs`, Kennzeichen `:194-215`, Erneuerung `:432-465`);
  die Bestätigung eines Sicherheitsstopps geht als `ProjectRunContext.confirmed` mit, und `run_project_job` prüft
  Quelle und Ziel wie `:232-237` und ruft `confirm_block`; Android nach der Speicheranmeldung mit Rechteprüfung
  (`mobile/src/mobile/os/shared/domains/sync_attempt.rs:21-30`) und vor dem Kennzeichen (`:33-45`, Erneuerung
  `:52-67`); der Projektzweig hält `keep_awake::hold(Reason::SyncRun)` wie `:74` – und geben wie Lauf-Faden und `Runner::Cli` die eigene Startzeit mit `Heartbeat::Own`: dann erneuert
  ein Hilfsfaden von `run_project_job` `alive` alle 30 s wie `sync_manual_run.rs:453` (sonst gälte das
  Kennzeichen nach 180 s als nicht laufend, `transfer/src/syncjobs/os/shared/job_state.rs:21`, `:89`). Es
  schreibt also immer genau ein Läufer ein Kennzeichen, und zwar nach der Projektsperre. Ablauf: Projektsperre (oder `held`) →
  eigener Zustand `Active` auf dem Hauptgerät → kein Lauf (C4) → für Mitgliedspaare Schritte 1–4 aus C4 „Lauf
  eines Mitgliedspaars“ → `frozen_skip` → Laufkennzeichen mit `Runner` und `started`
  (`transfer/src/syncjobs/os/shared/job_state.rs:310-322`, Zulassung über `running_now` wie
  `sync_manual_run.rs:199-201`) → Laufeinstellungen über dieselbe Funktion wie der Dienst (`run_settings`,
  `job.rs:250-283`, einschließlich Verbrauch eines bestätigten Sicherheitsstopps) → nur im Dienstprozess
  (`Runner::Daemon`): `own_writes::forget` und `own_writes::Observer` wie `job.rs:205-216`, damit eigene
  Schreibvorgänge keinen Echtzeit-Folgelauf auslösen (`engine/src/daemon/os/shared/own_writes.rs:1-2`) → Lauf →
  `classify_run` → Aufzeichnung (wie `persist`, `job.rs:73`) → bei Erfolg im Dienstprozess
  `own_writes::succeeded` (`job.rs:77-79`); `run_from_daemon` bestimmt außerdem vor dem Lauf `host_cursor` wie
  `job.rs:71` und schreibt nach einem erfolgreichen Lauf mit Ursache `Verify`, `Startup` oder `CatchUp`
  `last_verify` und `verify_cursor` wie `job.rs:79-91` (B6-05 Nr. 2) → Schritt 5 aus C4 → offene Zusammenführungen des Paars lesend
  (`acquire_for_reading`, `pending_merge_relatives`) zur Konfliktliste hinzufügen wie `sync_manual_run.rs:61-99`
  (B5-06) → Konfliktliste und Sicherheitsstopp aus dem `Outcome`.
  Wartezeit auf die Paarsperre (`RunSettings.lock_wait`, `transfer/src/bisync/core/run_types.rs:252-254`):
  600 s für `submit`, `resolve` und den Lauf-Faden (ein kurzer Einzeldatei-Halter macht eine Abgabe nicht
  „besetzt“), 0 s für Hintergrunddienst, Desktop und Android (wie heute). `resolve` hält die Projektsperre über
  den ganzen Ablauf (frischer Lauf, Signaturprüfung, `resolve_recorded` bzw. `merge_recorded_for_key`); dafür
  bietet `job_project.rs` die Variante `with_project_lock(project, wait, |guard| …)`, und `run_project_job`
  nimmt die bereits gehaltene Sperre über `held` an (`None` = selbst nehmen). Läufer: Hintergrunddienst und
  Lauf-Faden des Takts `Runner::Daemon`; `submit`/`resolve` im MCP- oder CLI-Prozess `Runner::Cli`; Desktop
  `Runner::Desktop`; Android `Runner::Android`. Weil jeder Projekt-Lauf die Projektsperre vor dem Laufkennzeichen
  nimmt, laufen nie zwei Läufe desselben Jobs gleichzeitig, und kein Lauf überschreibt das Kennzeichen eines
  anderen (`job_state_policy.rs:36-42`). `submit` auf dem Hauptgerät gilt wie Desktop „Jetzt“ als manueller Lauf
  und läuft auch bei pausiertem Hintergrunddienst (Desktop „Jetzt“ prüft die Pause ebenfalls nicht,
  `gui/src/app/os/shared/sync_manual_run.rs`).
- **Hauptgerät:** `submit` entfernt die eigene Marke `hub` und führt jedes Projekt-Setup einmal über
  `run_project_job` aus; Paare mit einer Marke `member-*` werden als „übersprungen: Gerät <Name> arbeitet
  (Ziel …)“ gemeldet; danach führt es liegende Abgabeanfragen von Mitgliedern aus, die auf das Ende des
  Auftrags des Hauptgeräts warteten (unten).
- **Antwortdatei des Hauptgeräts (B4-08):** `.se-project/state/hub/<X>.json` hat mehrere Schreiber auf dem
  Hauptgerät (Takt, Lauf-Faden, `run_project_job` jedes Läufers, `submit`). Jede Änderung ist ein Lesen-Ändern-
  Schreiben unter der Sperre von `ProjectStore` mit neuer Folgenummer; Felder: `answer` (zur Folgenummer des
  Auftrags von X: `pending` mit Ursache oder `confirmed`), `result` (letztes Abgabe-/Lösungsergebnis),
  `conflicts` (offene Konflikte des Paars, einschließlich unterbrochener „beide behalten“). Fehlt die
  Zustandsdatei von X oder ist sie ungültig, gilt auf dem Hauptgerät der zuletzt gültige Zustand von X weiter (nie
  „aufgetaut“ wegen einer ungültigen Datei), und kein Lauf des Paars startet (C4 „Lauf eines Mitgliedspaars“
  Schritt 2, B5-03), außer die Datei fehlt und es wurde nie eine gültige gelesen (N6-02 Nr. 2); `status` nennt die
  Datei, und X schreibt sie bei seiner nächsten Prüfung neu (C4). `answer` ist für X Auskunft (C4
  „Bestätigung auf dem Hauptgerät“); die Dateien von X schützt dessen Share-Host. Folgenummern (B5-08): größer als die zuletzt verarbeitete = neu;
  gleich = unverändert (der zuletzt gültige Inhalt gilt, keine Meldung); kleiner = verworfen und in `status`
  gemeldet. Das gilt für alle signierten Projektdateien (C1). `add_member` setzt die zuletzt verarbeitete Folgenummer von X auf
  die Folgenummer der gerade geprüften `member.json`; jede spätere Datei von X trägt eine größere Nummer (C1).
- **Anfragen in der Zustandsdatei von X (B6-04 Nr. 1):** Die Zustandsdatei trägt alle offenen Anfragen als Liste
  `requests: [{ id, kind: submit | resolve, … }]`; jede bleibt stehen, bis die Antwortdatei sie unter ihrer `id`
  quittiert (`result.request_id`), und erst danach entfernt X sie beim nächsten Schreiben. Ein späteres Schreiben
  (`frozen`, weitere Anfrage) verdrängt deshalb keine Anfrage; das Hauptgerät führt jede `id` höchstens einmal aus
  (zuletzt ausgeführte `id` in der Antwortdatei).
- **Mitglied X:** `submit` schreibt signiert `frozen: false` + Abgabeanfrage (Folgenummer) in die eigene
  Zustandsdatei und setzt den eigenen Zustand `Submitted` („abgegeben, wartet“; neue Variante von `WorkState`,
  `engine/src/project/core/types.rs:137-152`; der Stop-Hook hält in diesem Zustand nicht fest). Das Hauptgerät
  führt im Lauf-Faden des Takts (C9) die Setups des Paars aus und schreibt das signierte Ergebnis (Folgenummer,
  übertragene/gelöschte Dateien, Fehler, Sicherheitsstopps, Konflikte mit beiden Signaturen) nach
  `.se-project/state/hub/<X>.json`; X wartet darauf (Abfrage alle 2 s, höchstens 10 min; danach „Abgabe
  angenommen, Ergebnis folgt“, Zustand bleibt `Submitted`, `status` und der Takt von X übernehmen das Ergebnis).
  Nur das Hauptgerät gleicht ab (B-02).
  **Sonderfälle (B3-17):** Hat das Hauptgerät selbst einen aktiven Auftrag (Marke `hub`), antwortet der Takt
  sofort mit „Hauptgerät arbeitet (Ziel …) – die Abgabe läuft, sobald es abgibt“; die Anfrage bleibt liegen, X
  bleibt `Submitted`. Ebenso eine Lösungsanfrage von X (B4-10): Antwort „Hauptgerät arbeitet – die Lösung läuft,
  sobald es abgibt“; X bleibt `Conflicts` mit dem Vermerk `waiting_for_hub`, in dem der Stop-Hook nicht festhält
  (C6). Ist der Hintergrunddienst des Hauptgeräts pausiert, lautet die Antwort „Dienst des
  Hauptgeräts pausiert – Abgabe wartet“.
- **Sicherheitsstopps (B3-10):** Projekt-Setups sind gewöhnliche Setups mit Massenlösch-Stopp
  (`transfer/src/syncjobs/core/types.rs:223-225`) und Laufwerkswechsel-Stopp (`orchestration.rs:223-226`); beide
  werden `Blocked` (`job_state_classify.rs:31-44`). `SubmitReport` nennt je Paar den Stopp mit Meldung. Bestätigen
  darf nur der Nutzer, über die bestehende Bestätigung im Fenster „Sync-Setups“ (Desktop) und im Sync-Tab
  (Android) (`syncjobs::confirm_block`, `transfer/src/syncjobs/os/shared/job_state_store.rs:271`), für
  verwaltete Setups ausdrücklich erlaubt (C3). Das Werkzeug `project` bietet keine Bestätigung; die Meldung sagt
  dem Agenten „Sicherheitsstopp – den Nutzer bitten (`project wait`)“. Grund: der Stopp schützt vor
  versehentlichem Massenlöschen; bestätigte der Agent selbst, wäre der Schutz wirkungslos. Nach der Bestätigung
  läuft das Paar beim nächsten Auslöser oder `submit`.
- Rückgabe in beiden Fällen (`SubmitReport`): je Paar Zahlen und Fehler, Sicherheitsstopp, übersprungene Geräte
  mit Grund, Konflikte (`ConflictRecord`: Arbeitsordner, Pfad, Gegenseite, Signatur der eigenen Seite, Signatur
  der Gegenseite, Art). Mit Konflikten wird der Zustand `Conflicts`, sonst `Idle`.
- **Konflikte aus Hintergrundläufen (B3-17):** Nach jedem Lauf eines Projekt-Setups (Hintergrund, Desktop,
  Android, Takt, `submit`) speichert `run_project_job` die offenen Konflikte des Paars im Arbeitszustand des
  Hauptgeräts und schreibt sie signiert nach `.se-project/state/hub/<X>.json`; X übernimmt sie im Takt und setzt
  `Conflicts`, wenn kein Auftrag aktiv ist. Lösungen über ein Konfliktfenster erscheinen nach dem nächsten Lauf
  des Paars (Abfrage alle 60 s).
- **Lösen (B-15, B2-02, B3-01):** `resolve(path, keep, device?)` mit `keep` = `this` | `other` | `both`:
  - `this`: die aktuelle Fassung dieses Geräts gilt (auch eine lokal zusammengeführte Fassung);
  - `other`: die Fassung der Gegenseite gilt; auf einem Mitglied ist die Gegenseite immer der Ordner des
    Hauptgeräts (Grenze: diese Fassung kann von einem dritten Gerät stammen; die Rückgabe von `submit` nennt das
    Ursprungsgerät, soweit das Hauptgerät es kennt). Auf dem Hauptgerät nennt `device` das Mitglied, Pflicht,
    wenn der Pfad in mehr als einem Paar im Konflikt steht;
  - `both`: beide bleiben; die Fassung dieses Geräts behält den Namen, die andere wird Konfliktkopie, über
    `bisync::merge_recorded_for_key` mit `MergeChoice::KeepBoth { keep_a }`
    (`transfer/src/bisync/os/shared/merge_recorded.rs:20-23`, `:56-68`). Der Weg verlangt die Inhalte beider
    Fassungen (`merge_precheck.rs:23-27` lehnt eine Signatur ohne Inhalt ab, `merge_recorded.rs:113-120` bricht
    ohne Inhalt der behaltenen Seite ab). `engine/src/project/os/shared/resolve_both.rs` (neu) lädt sie wie
    `gui/src/app/os/shared/sync_merge_task.rs:11-36`, `:78-88`: Orte über `bisync::recorded_original_paths_for_key`
    (`transfer/src/bisync/os/shared/recorded_paths.rs:17`), Lesen je Seite bis 16 MiB (Grenze wie
    `INPUT_BYTES`, `sync_merge_task.rs:10`; beide Fassungen liegen gleichzeitig im Speicher), und übergibt
    `OriginalContent { signature, bytes }` je Seite wie `sync_merge_task.rs:159-166`. Größer als 16 MiB → „Datei zu
    groß für ‚beide behalten‘ – `this` oder `other` wählen“.
  Ausgeführt **immer auf dem Hauptgerät** (auf einem Mitglied als signierte Lösungsanfrage in der eigenen
  Zustandsdatei, die der Lauf-Faden des Takts ausführt). Ablauf: frischer Lauf des Paars über `run_project_job`
  (aufgezeichnete Konflikte neu) → Konflikt des Pfads im frischen Lauf vorhanden, sonst „kein Konflikt mehr“
  (z. B. gleiche Inhalte zusammengeführt) → **Signaturregel:** geprüft wird nur die Seite, die verliert (bei
  `this` die Gegenseite, bei `other` die eigene Seite): ihre frisch aufgezeichnete Signatur muss der Signatur im
  `ConflictRecord` der Abgabe gleichen, sonst „<Seite> wurde seit der Abgabe geändert – erneut abgeben“; die
  gewinnende Seite darf sich geändert haben (zusammengeführte Fassung). Bei `both` keine Signaturprüfung gegen die
  Abgabe (nichts wird überschrieben; `merge_recorded_for_key` prüft die geladenen Inhalte selbst gegen den frisch
  aufgezeichneten Konflikt). Dann `bisync::resolve_recorded` (`transfer/src/bisync/os/shared/resolve.rs:99-110`,
  `keep_a` = gewinnende Seite ist das Hauptgerät) bzw. `merge_recorded_for_key`; die überschriebene Fassung
  sichert die Versionierung des Setups (30 Tage). Beide Signaturen werden vom Hauptgerät auf dieselbe Weise
  gemessen (Abgabe und frischer Lauf), daher vergleichbar. Damit endet der Weg „zusammengeführte Fassung lokal
  schreiben, `resolve this`“ ohne Schleife.
  **Unterbrochenes `both` (B4-12, B5-06):** Bricht `merge_recorded_for_key` ab (Abbruch, Verbindungsfehler),
  bleibt die Wiederaufnahme-Aufzeichnung der Zusammenführung stehen und schützt den Pfad
  (`transfer/src/bisync/os/shared/merge_resume.rs:62-64`, Nutzung `resolve.rs:118-126`); der normale Lauf meldet
  ihn deshalb nicht in `Outcome.conflicts`. `run_project_job` fügt solche Pfade nach dem Lauf als Konflikt
  „unterbrochene Zusammenführung (<gespeicherte Wahl>)“ hinzu (wie `sync_manual_run.rs:61-99`); die gespeicherte
  Wahl ist „beide behalten“ (`KeepBoth`) oder „zusammengeführte Fassung“ (`RecordedMergeChoice::Write`, aus Desktop
  oder Android, `mobile/src/mobile/os/shared/domains/sync_merge_recovery.rs:67-70`) (N6-02 Nr. 6). `status`,
  `SubmitReport` und `conflicts` der Antwortdatei nennen sie. Für einen solchen Pfad gilt im Ablauf oben nicht
  „kein Konflikt mehr“: jedes `resolve` auf ihm wiederholt die **gespeicherte** Zusammenführung mit den
  gespeicherten Eingaben aus `bisync::pending_merge_for_key` (`merge_resume.rs:9-17`), wie die Wiederaufnahme der
  Oberflächen („The repeat uses the exact stored bytes“, `sync_merge_recovery.rs:71`), nicht mit frisch geladenen
  Inhalten (die nach einem teilweisen Schreiben abweichen und abgelehnt würden, `merge_recorded.rs:145-152`).
  Weicht die angefragte Wahl von der gespeicherten ab, antwortet `resolve` „unterbrochene Zusammenführung
  (<gespeicherte Wahl>) wird zuerst abgeschlossen“ und schließt sie ab; danach kann neu gelöst werden.
  Der Zustand `Conflicts` wird nach jedem Lauf aus den aufgezeichneten Konflikten neu gesetzt, auch wenn ein
  Konfliktfenster sie gelöst hat.

### C6 Stop-Hook (T8; Tor 1 B-08, B-16, B2-15, B3-11, B3-12, B4-09, B5-09)
- `se hook claude|codex` wertet `hook_event_name == "Stop"` **vor** der Maskensperre und vor dem Job-Hook aus
  (C4 Ablauf). `SubagentStop` wird nicht installiert und nicht beantwortet (B-08).
- **Zuordnung zum Projekt (B3-12):** Das se-Werkzeug `project` verlangt für alle Aktionen außer `list`,
  `create`, `join` und `cleanup` das Feld `project` (Name oder ID); der Hook liest es aus der Werkzeugeingabe.
  Schreibziele ordnet er über den Pfad zu (absoluter Pfad oder `project://` in einem registrierten
  Projektordner).
- **Beteiligte Sitzungen (B2-15, B3-12):** `hook_project::pre_tool_use` vermerkt die `session_id` der
  Hook-Eingabe in `<id>.work.json`, wenn die Sitzung
  (a) das se-Werkzeug `project` mit `action` = `start`, `submit`, `resolve` oder `wait` für dieses Projekt aufruft
  (Erkennung der se-Werkzeuge wie in `cli/src/cli/hook_policy.rs`);
  (b) bei aktivem Auftrag mit einem Host-Schreibwerkzeug (`Write`, `Edit`, `MultiEdit`, `NotebookEdit`,
  `apply_patch`) in einen Arbeitsordner schreibt;
  (c) bei aktivem Auftrag mit einem se-Schreibwerkzeug (`write`, `edit`, `apply_patch`, `replace`, `mkdir`,
  `remove`, `copy`, `move`) in einen Arbeitsordner schreibt (B4-09, B5-09). Zuordnung im **PostToolUse**, wo die
  Kennung belegt ist: Claude Code schickt die Kennung jedes Werkzeugaufrufs an den MCP-Server
  (`_meta["claudecode/toolUseId"]`) und dieselbe Kennung an den PostToolUse-Hook als `tool_use_id`
  (`cli/src/cli/mcp/call_mark.rs:8-9`, Auswertung `cli/src/cli/hook.rs:110`; Claude-Code-Doku
  `code.claude.com/docs/en/hooks`, Beispiel der PostToolUse-Eingabe mit `tool_use_id`, abgerufen über Context7 am
  2026-12-08; dieselbe Doku nennt `tool_use_id` auch für PreToolUse, genutzt wird hier nur PostToolUse).
  `project_guard` im MCP-Server legt
  nach einem erlaubten Schreiben in einen Arbeitsordner `<AD>/projects/calls/<tool_use_id>.json` (Projekt-ID) an –
  der MCP-Server kennt das aufgelöste Ziel, auch bei relativen Pfaden. `hook_project::post_tool_use` liest bei
  einem se-Schreibwerkzeug diese Datei zu `tool_use_id`, vermerkt `session_id` als beteiligt und entfernt die
  Datei; Dateien älter als 1 h entfernt der Takt bzw. der nächste Aufruf. Dafür trägt die synchrone
  PostToolUse-Gruppe von Claude (C4 „Stellen Host-Hooks“) den Matcher
  `^(Write|Edit|MultiEdit|NotebookEdit|mcp__plugin_smart-explorer_se__(write|edit|apply_patch|replace|mkdir|remove|copy|move))$`
  (Präfix `CLAUDE_SE_PREFIX`, `cli/src/cli/hook_policy.rs:29`); der Job-Hook behält seine eigene Gruppe
  (`claude_job_matcher`, `cli/src/cli/hook_install.rs:159-161`). Weil PostToolUse vor dem Stop derselben Antwort
  läuft, ist die Sitzung beim Stop bereits beteiligt. Ohne Kennung (Codex; Annahme: Codex sendet keine solche
  Kennung, nicht belegt) zählt nur ein absolutes Ziel oder ein `project://`-Ziel, das der Hook im PreToolUse
  selbst einem Arbeitsordner zuordnet; relative Ziele machen dann nicht beteiligt (dokumentierte Grenze: eine
  solche Codex-Sitzung wird nur festgehalten, wenn sie `project start` aufgerufen hat). So werden fremde
  Sitzungen nie über Vermutungen festgehalten.
  Nur vermerkte Sitzungen werden festgehalten; eine Sitzung, die im Projektordner nur liest oder etwas fragt,
  stoppt frei. Ein Auftrag, der über CLI/Desktop/Android gestartet wurde, hält erst die Sitzungen fest, die danach
  in Arbeitsordnern schreiben. Schreiben über Shell-Befehle macht eine Sitzung nicht beteiligt (Grenze C4).
- Bei Zustand `Active`, `Submitting` oder `Conflicts` eines Projekts, an dessen Auftrag die Sitzung beteiligt ist: Ausgabe
  `{"decision":"block","reason":"<Projekt>: Arbeitsauftrag „<Ziel>“ ist aktiv und diese Sitzung arbeitet daran –
  erst `project submit` (offene Konflikte mit `project resolve` lösen); braucht ihr den Nutzer: `project wait`.
  Nur die Sitzung, die den Auftrag gestartet hat oder an ihm schreibt, gibt ab."}`. Im Zustand `Submitted`
  (C5), `Idle` und `Conflicts` mit Vermerk `waiting_for_hub` (C5, B4-10) keine Blockade; `Submitting` blockiert
  wie `Active` (N5-01).
- **Ausgabe bei „Stop erlaubt“ (B3-12):** Claude Code: keine Ausgabe; Codex: `{}` (Codex erwartet bei `Stop`
  und Exit 0 JSON, Klartext ist ungültig, Referenz Z. 244-245).
- `wait(question)`: `hook_project::pre_tool_use` vermerkt beim Aufruf `project` mit `action: "wait"` für diese
  `session_id` „nächster Stop frei“; der nächste Stop dieser Sitzung wird einmal durchgelassen und hebt den
  Vermerk auf. Die MCP-Aktion selbst gibt nur die Frage zurück.
- Endlosschutz: Zähler `stop_blocks` je `session_id`; nach 8 aufeinanderfolgenden Blockaden ohne Projektaktion
  dieser Sitzung lässt der Hook einmal stoppen und vermerkt das im Status (Codex hat keine Grenze, Referenz
  §2.3).
- Fehler im Hook (Zustand nicht lesbar) → Stop erlaubt (Ausgabe wie oben); der Projektteil scheitert nie (C4
  „Fehlerverhalten“). Die `Stop`-Gruppe nutzt einen Handler ohne `onFailure: "block"` (B-16).
- **Installation (B3-11):**
  - Claude Code: `hook_install::claude_hooks` bekommt `Stop` (ohne Matcher) und die synchrone PostToolUse-Gruppe
    (C4); ebenso die verwaltete Installation `cli/src/cli/hook_managed.rs` (`:125-128` Claude, heute nur
    `PreToolUse`).
  - Codex: `[[hooks.Stop]]` (ohne Matcher) und `[[hooks.PostToolUse]]` (Matcher `apply_patch`) in
    `cli/src/cli/plugin/codex_hooks.rs` und in der verwalteten Installation `hook_managed.rs:139-162`
    (`requirements.toml`, heute nur `PreToolUse`). `codex_trust_hash` und `codex_state_key`
    (`cli/src/cli/hook_install.rs:214-261`, heute fest `pre_tool_use` und Matcher `*`) erhalten Ereignis und
    Matcher als Parameter; die Hashbildung selbst bleibt die des bestehenden `codex_trust_hash`
    (`hook_install.rs:217-255`: JSON mit sortierten Schlüsseln über Ereignis-Label, Gruppe und Handler) (N4-01).
    Belegt am Codex-Quelltext (Context7 `/openai/codex`, 2026-12-08): `codex-rs/hooks/src/engine/discovery.rs`
    `hook_hash(event_name, matcher: Option<&str>, group, handler)` setzt `group.matcher = matcher` und hasht die
    Identität `{event_name: <label>, group}` (ohne Matcher entfällt das Feld; der bestehende Code bildet diese
    Identität bereits für `pre_tool_use` nach); `codex-rs/hooks/src/lib.rs` `hook_event_key_label`: `Stop` →
    `stop`, `PostToolUse` → `post_tool_use`;
    `hook_key` = `<quelle>:<label>:<gruppenindex>:<handlerindex>`. Verwaltete Hooks (Codex `Managed`) brauchen
    keinen Vertrauens-Hash.
  - Deinstallation entfernt alle neuen Einträge an allen genannten Orten.

### C7 Oberflächen (T10)
- MCP: Werkzeug `project` mit `action` = `list`, `status`, `create`, `join`, `add_member`, `remove_member`,
  `leave`, `folders`, `rules`, `cache`, `cleanup`, `start`, `submit`, `resolve`, `wait`; Feld `project` Pflicht
  außer bei `list`, `create`, `join`, `cleanup` (C6); `root set project://<projekt>`. **Anleitung (B3-07):** Die
  Regeln für Agenten (Auftrag starten, nur in Arbeitsordnern schreiben, abgeben, Konflikte lösen, `wait`,
  Sicherheitsstopps dem Nutzer überlassen) stehen in der Werkzeugbeschreibung von `project` und im Plugin-Skill
  (`cli/src/cli/plugin/assets/SKILL.md`). Die Serveranweisungen `INSTRUCTIONS` (`cli/src/cli/mcp/catalog.rs:17`)
  bleiben unverändert: sie sind auf 2 048 Byte begrenzt (`catalog.rs:15-16`, Tests `catalog_tests.rs:51`,
  `:321`) und laut Prüfer (Runde 3, eigene Messung) mit rund 2 039 Byte belegt.
- CLI `se project <list|status|create|join|add-member|remove-member|leave|folders|rules|cache|cleanup|start|submit|
  resolve> [--json]` (ohne `wait`: Agentenschritt).
- Desktop: Fenster „Projekte“ (Öffner im Sync-Menü neben „Sync-Setups…“): Liste, Status je Gerät, Arbeitsordner,
  Regeln, Mitglieder hinzufügen/entfernen, Auftrag starten/abgeben, Konflikte lösen, „Projekt öffnen“ (Sicht).
  Aktualisierung durch Abfrage alle 5 s, solange das Fenster offen ist.
- Android: Seite „Projekte“ im Sync-Tab mit denselben Funktionen; Brückendomäne `project.*`; Ereignis
  `{"type":"projects"}` bei Zustandswechsel (Muster `mobile/src/mobile/os/shared/domains/sync_jobs.rs:29-31`).
- Ausnahmen mit Grund: `wait` nur MCP; Stop-Hook nur Agent-Hosts; transparente Sicht lokaler Pfade nur CLI/MCP
  (C2).

### C8 Freigaben (Tor 1 B-06, B2-04, B2-11, B3-08)
- Kein automatisches Anlegen oder Ändern von Freigaben oder Rechten. `join`, `add_member` und `status` prüfen
  auf dem jeweiligen Gerät und nennen genau, was fehlt oder zu weit reicht:
  - Mitglied X: eine Direkt-Freigabe, die seinen Projektordner enthält, mit Zugriff `ReadWrite`, und für das
    Hauptgerät das Schreibrecht (`direct_grants`, `cli/src/cli/share/grants_write.rs`). **Weitere Schreiber
    (B2-04):** X ermittelt alle Geräte, die effektiv in diese Freigabe schreiben können (Direktgeräte mit
    `grant.write`, deren `device_folders` die Freigabe sichtbar machen oder die keinen Eintrag haben,
    `engine/src/share/core/export_config.rs:114-118`; Räume, in denen die Freigabe liegt und `members_may_write`
    gilt). Andere als das Hauptgerät → Warnung mit Geräteliste und Folge („können Dateien im Projektordner,
    auch in `.git/hooks`, ändern; Projektanfragen können sie nicht fälschen, diese sind signiert“). Abgelehnt
    wird nicht (die Signaturen in C1 schützen die Projektabläufe; der Schutz des Ordners vor anderen
    Schreibern ist eine Entscheidung des Nutzers über seine Freigaben).
  - Hauptgerät: eine Direkt-Freigabe seines Projektordners mit Zugriff `ReadOnly` (für Sicht, `project.json`,
    Bestätigungen, Ergebnisse, Lebenszeichen). **Leser (B2-11):** `add_member` und `status` nennen alle Geräte,
    die diese Freigabe sehen (Direktgeräte ohne `device_folders`-Eintrag oder mit Eintrag für diese Freigabe,
    Räume mit dieser Freigabe), die keine Mitglieder sind, mit dem Hinweis „sehen den ganzen Projektordner
    einschließlich `.env`, `.git` und der Ziele und Konfliktlisten unter `.se-project/state/hub/`; Sichtbarkeit
    über die Ordnerauswahl je Gerät einschränken“. **Schreiber (B3-08):** dieselbe Schreiberprüfung wie beim
    Mitglied gilt für jede Freigabe, die den Projektordner des Hauptgeräts enthält; weitere Schreiber → Warnung
    mit Geräteliste (sie können Projektdateien nicht fälschen, aber Dateien im Ordner ändern).
- Schutz: Das Hauptgerät schreibt in den Ordner von X nur über die Projekt-Setups (nur Arbeitsordner, nie
  Ausgeschlossenes wie `.git`, nie `.se-project`); Systemorte bleiben durch `allow_system_writes = false`
  geschützt. Restrisiko dokumentiert: das Schreibrecht des Hauptgeräts gilt technisch für die ganze Freigabe.

### C9 Projekt-Takt im Hintergrunddienst (B2-05, B2-20, B3-06, B4-11, B6-01, B6-04)
- **Zwei eigene Fäden (B2-05, B3-06):** `engine/src/daemon/os/shared/project_tick.rs` (neu) startet beim Start
  des Dienstes (Aufruf aus `engine/src/daemon/os/shared/run_loop.rs`, neben `poll_jobs` `:148`/`:275`, nicht
  darin):
  - **Takt-Faden `se-project-tick`:** nur kurze Schritte ohne Abgleich und ohne Warten auf Paarsperren; die
    Sperre von `ProjectStore` hält jeder Nehmer nur für lokale Schritte (C4 „Reihenfolge“); die Hauptschleife und
    `JobSupervisor` warten nie auf ihn;
  - **Lauf-Faden `se-project-runs`:** führt Abgabe- und Lösungsanfragen aus einer Warteschlange nacheinander über
    `run_project_job` (`Runner::Daemon`, Projektsperre mit 600 s) aus, damit Lebenszeichen und Zustandslesen nie
    hinter einem Abgleich warten.
  Steuerung: `run_loop.rs` setzt in jedem Durchgang ein gemeinsames Kennzeichen „Projektläufe erlaubt“ =
  `sync_enabled && controls.permit_mutation` (dieselbe Bedingung wie `poll_jobs`, `run_loop.rs:147-152`); ist es
  aus, startet der Lauf-Faden nichts, bricht einen laufenden Lauf über dessen Abbruchkennzeichen ab (wie
  `cancel_and_join`, `run_loop.rs:142-144`) und beantwortet Anfragen mit „Dienst des Hauptgeräts pausiert –
  Abgabe wartet“. Beim Beenden des Dienstes werden beide Fäden abgebrochen und verbunden, in
  `engine/src/daemon/os/shared/run_loop_stop.rs` `stop_daemon` neben `supervisor.cancel_and_join()` (`:23`).
- **Auto-Update (B4-11):** Die Leerlaufprüfung des Auto-Updates (`engine/src/daemon/os/shared/auto_update.rs:11`
  `Activity`, Befüllung `:36-43`) erhält das Feld `project_runs` (Lauf-Faden führt gerade einen Lauf aus, Abfrage
  `project_tick::runs_active()`), damit kein Update einen Projekt-Lauf abbricht.
- `background_tick()` alle 5 s (Mitgliedszustände) bzw. 60 s (Rest): auf dem Hauptgerät Zustandsdateien der
  Mitglieder lesen (Zeitgrenze 3 s je Mitglied, nicht erreichbare 30 s überspringen; Signaturen prüfen),
  Einfrier-Marken setzen/entfernen und mit den Arbeitszuständen abgleichen (B3-16), Antworten `pending`/
  `confirmed` schreiben (Bestätigung mit `try_acquire_ignoring_freeze`, ohne Warten; eine besetzte Sperre wird im
  nächsten Durchgang erneut geprüft), Abgabe- und Lösungsanfragen in die Warteschlange des Lauf-Fadens legen,
  `left` umsetzen, `project.json` signiert bereitstellen, signiertes Lebenszeichen
  `.se-project/state/hub/heartbeat.json` (alle 60 s) schreiben, Kennungen der Marken neu bilden (C4); auf
  Mitgliedern die Kopie von `project.json` auffrischen, Antworten, Ergebnisse und Konfliktlisten abholen,
  quittierte Anfragen aus der eigenen Zustandsdatei entfernen, die eigene Zustandsdatei neu schreiben, wenn sie
  fehlt oder ungültig ist (C4), `dissolved` umsetzen, Freigabeprüfung C8 wiederholen; auf jedem Gerät
  `<AD>/projects/host-gate.json` mit dem Herzschlag auffrischen (C4 „Fassung des eigenen Dienstes“); überall Cache-Aufräumen und Aufräumen von
  Ergebnisdateien älter als 7 Tage.
- **Abhängigkeit vom Dienst (B2-20):** `status`, `add_member`, `start` und `submit` prüfen den eigenen Dienst
  (`engine/src/daemon/os/shared/state.rs:238` `is_running`) und melden „Hintergrunddienst läuft nicht – ohne ihn
  gleicht das Projekt nicht ab“. Mitglieder werten das Lebenszeichen des Hauptgeräts uhrunabhängig aus (B5-04): X
  vermerkt mit der eigenen Uhr, seit wann es denselben Wert des Lebenszeichens sieht; ändert er sich 3 min lang
  nicht → `status` meldet „Hauptgerät <Name>: Hintergrunddienst ohne Lebenszeichen seit <Zeit> – Abgaben warten“.
  Die Uhren beider Geräte werden nie verglichen. Das Arbeiten auf einem Mitglied hängt nicht vom Dienst des
  Hauptgeräts ab (C4 „Schreibregel auf einem Mitglied X“); Abgaben, Lösungen und der Dauerabgleich brauchen ihn.
  Auf dem Mitglied selbst braucht nur der Schutz im Share-Host den eigenen Dienst, und ohne ihn gibt es dort
  keinen Share-Host (C4). Grenze in der Doku.

## U — Befund- und Risikoregister

| Nr. | Befund | Beleg | Folge |
|---|---|---|---|
| U1 | Kein geräteübergreifender Projektbegriff; Sync-Setups kennen zwei Orte | `transfer/src/syncjobs/core/types.rs:69-174` | Modul `engine/src/project/` |
| U2 | Filter kennt keine Negation | `transfer/src/bisync/os/shared/snapshot.rs:36-39`, Referenz §5.3 | `KeepRules` (M5) |
| U3 | Ein Walk neben den Daten wendet `host_ignore` an und darf nie mehr auslassen als dieses Gerät | `snapshot.rs:21-25`, `:55-67` | Host-Muster-Regel C3 |
| U4 | Unbekannte Schlüssel in Job-Dateien werden ignoriert | `persistence_codec.rs:127` | `project=`, `keep=` abwärtsverträglich |
| U5 | MCP-Schreibstellen | `file_tools.rs:240,257`, `file_write.rs:26,55`, `patch_tool.rs:90`, `replace_tool.rs:286`, `replace_tool_journal.rs:93`, `transfer_tools.rs:56-57` | `project_guard::check` an diesen Stellen (C4) |
| U6 | Läufe gespeicherter Setups: Hintergrund `daemon/os/shared/job.rs:22-29` (`attempt` `:96`), Desktop `gui/src/app/os/shared/sync_manual_run.rs:12` (Aufruf `menus_sync_jobs.rs:199`, `sync_jobs.rs:5`), Android `mobile/src/mobile/os/shared/domains/sync_run.rs:113-126` mit Laufkennzeichen und `classify_run` in `mobile/src/mobile/os/shared/domains/sync_attempt.rs:31-45`, `:239` | gelesen | Einfrieren über die Paarsperre statt Einzelstellen (C4) |
| U7 | Konfliktlösung gespeicherter Läufe `bisync::resolve_recorded` braucht die aufgezeichneten Konflikte und den Zustandsschlüssel des Laufs | `transfer/src/bisync/os/shared/resolve.rs:99-125`; Desktop `gui/src/app/core/bisync_conflicts.rs:164`; Android `mobile/src/mobile/os/shared/domains/sync_conflicts.rs:375-417` | Lösen nur auf dem Hauptgerät nach frischem Lauf (C5) |
| U8 | Codex begrenzt Stop-Fortsetzungen nicht | Referenz §2.3 | eigener Zähler (C6) |
| U9 | Neue `Scheme`-Variante erfordert erschöpfende Zweige | `storage/src/vfs/core/scheme.rs:3-15`; Zweige mit `Scheme::Vault`: `gui/src/app/core/error_report.rs`, `support_paths.rs`, `gui/src/app/os/shared/remote_open.rs`, `clipboard_materialize.rs`, `clipboard_provide.rs`, `engine/src/mount/os/shared/host_storage.rs`, `host_session.rs`, `engine/src/daemon/os/shared/ipc_protocol_mount.rs`, `mount_client_host.rs`, `storage/src/vfs/os/shared/copy_transfer.rs`, `transfer/src/transfer/os/shared/engine/bottleneck.rs`, `transfer/src/transfer/os/shared/flow_registry.rs` | M3 ergänzt jeden Zweig |
| U10 | Geräteidentität aus der Kopplung: `DirectContact.remote_device_id`; Raumgerät im Ort | `engine/src/share/core/direct_relation.rs:106-131`, `share/core/types.rs:197-236` | Beitritt C1 |
| U11 | Paarsperre nehmen: Lauf `orchestration.rs:194`, Lösen `resolve.rs:111`, Zusammenführung `merge_recorded.rs:72`, `merge_resume.rs:17`, aufgezeichnete Pfade `recorded_paths.rs:25`, Vorschau `preview.rs:70,279`, Versionen Desktop `gui/src/app/os/shared/sync_versions_task.rs:73`, Android `mobile/src/mobile/os/shared/domains/sync_versions.rs:103`, `mobile/src/mobile/os/shared/domains/sync_merge_recovery.rs:37`, Desktop-Lauf `sync_manual_run.rs:68`, einfacher Sync `transfer/src/sync/os/shared/sync_run.rs:20` | gelesen | Einfrier-Marke in `PairLock` wirkt überall (C4) |
| U12 | Share-Rechte je Gerät (Schreibrecht) und Freigabezugriff | `cli/src/cli/share/grants_write.rs:1-40`, `engine/src/share/core/export_config.rs:43-53` | C8 |
| U13 | Nutzeraktionen in CLI/MCP lösen über `cli/src/cli/target.rs::resolve_with` auf | B1 | transparente Sicht C2 |
| U14 | `se hook` beendet die Prüfung bei ausgeschalteter Maskensperre früh | `cli/src/cli/hook.rs:59-80` | Stop vorher auswerten (C6) |
| U15 | Job-Ignore wird an sechs Stellen für den Walk kompiliert und im Echtzeit-Filter des Dienstes ein siebtes Mal (dort nur `ignore`) | `gui/src/app/core/preview_core.rs:32`, `gui/src/app/os/shared/sync_manual_run.rs:287`, `cli/src/cli/sync_jobs/compare.rs:21`, `engine/src/daemon/os/shared/job.rs:186,443`, `mobile/src/mobile/os/shared/domains/sync_run.rs:263`; Echtzeit `engine/src/daemon/os/shared/job_triggers.rs:17-38` | `keep` und `fixed` über `JobIgnore`/`KeepRules` an allen sieben (M5, B4-06) |
| U16 | Entfernen gespeicherter Setups läuft über eine Funktion | `transfer/src/syncjobs/os/shared/persistence.rs:289` (Aufrufer `cli/src/cli/sync_jobs.rs:162`, `gui/src/app/core/menus_sync_jobs.rs:239`, `mobile/src/mobile/os/shared/domains/sync_jobs.rs:189`) | Schutz verwalteter Setups (C3) |
| U17 | Signatur mit dem Share-Schlüssel vorhanden | `engine/src/share/core/crypto.rs:180-197` (`iroh_signature`, `verify_iroh_signature`), `ShareIdentity.iroh_secret` (`engine/src/share/core/identity.rs:52`), `DirectContact.remote_public_key` (`engine/src/share/core/direct_relation.rs:114`) | signierte Projektdateien (C1) |
| U18 | Schreibrecht im Raum raumweit, Direkt je Gerät; Sichtbarkeit Direkt über `device_folders` | `engine/src/share/core/session_authorize.rs:147-155`, `engine/src/share/core/export_config.rs:114-118` | nur Direktkontakte, Schreiber- und Leserliste (C1, C8) |
| U19 | „Beide behalten“ läuft über `merge_recorded_for_key` mit `MergeChoice::KeepBoth { keep_a }` | `transfer/src/bisync/os/shared/merge_recorded.rs:20-23`, `:56-68`; Aufruf `gui/src/app/os/shared/sync_merge_task.rs:149-167` | `resolve both` (C5) |
| U20 | Hauptschleife des Dienstes ruft `poll_jobs` | `engine/src/daemon/os/shared/run_loop.rs:148`, `:275`, `:480` | Takt im eigenen Faden (C9) |
| U21 | Codex PostToolUse kennt Block mit Grund | Context7 `/openai/codex`, abgerufen 2026-12-08: `codex-rs/hooks/src/engine/output_parser.rs`, `codex-rs/core/src/tools/registry.rs` | Hinweis nach Schreiben auch in Codex (C4) |
| U22 | Speichern gespeicherter Setups läuft über `upsert`; `validate` läuft vor jedem Lauf und beim Schreiben | `transfer/src/syncjobs/os/shared/persistence.rs:273` (Aufrufer außerhalb von Tests laut `rg "syncjobs::upsert"` am 2026-12-08: `cli/src/cli/sync_jobs.rs:241`, `cli/src/cli/vault/sync.rs:228`, `gui/src/app/core/menus_sync_jobs.rs:229`, `gui/src/app/core/job_editor_ui.rs:97`, `gui/src/app/core/vault_sync_editor_ui.rs:83`, `mobile/src/mobile/os/shared/domains/sync_jobs.rs:170`, `:217`, `mobile/src/mobile/os/shared/domains/vault_keys.rs:362`; die Tresor-Wege `cli/src/cli/vault/sync.rs:228`, `gui/src/app/core/vault_sync_editor_ui.rs:83` und `mobile/src/mobile/os/shared/domains/vault_keys.rs:362` speichern nur Tresor-Jobs, laufen aber durch dieselbe Prüfung), `transfer/src/syncjobs/core/validation.rs:15-25` | Schutz verwalteter Setups in `upsert`, nicht in `validate` (C3) |
| U23 | Eine Laufklassifikation; Laufkennzeichen je Job mit Läufer | `transfer/src/syncjobs/os/shared/job_state_classify.rs:22-70`; `engine/src/daemon/os/shared/job.rs:31-38`; `transfer/src/syncjobs/os/shared/job_state_policy.rs:36-42`; `Runner` `job_state.rs:310-322` | `frozen` → `Cancelled`; Projektsperre vor dem Kennzeichen (C4, C5) |
| U24 | Codex-Hook-Vertrauen: Hash aus Ereignis-Label, Matcher (optional), Gruppe, Handler; Schlüssel `<quelle>:<label>:<gruppe>:<handler>`; `INSTRUCTIONS` ≤ 2 048 Byte | Context7 `/openai/codex`, abgerufen 2026-12-08: `codex-rs/hooks/src/engine/discovery.rs` `hook_hash`, `codex-rs/hooks/src/lib.rs` `hook_event_key_label`, `hook_key`; `cli/src/cli/mcp/catalog.rs:15-16` | Installation C6; Anleitung C7 |
| U25 | Leerlaufprüfung des Auto-Updates zählt Sync-Jobs, Ausführungen, Bildschirmsitzungen und Übertragungen; Beenden bricht den Job-Aufseher ab und verbindet ihn | `engine/src/daemon/os/shared/auto_update.rs:11` (`Activity`), `:36-43` (Befüllung), `engine/src/daemon/os/shared/run_loop_stop.rs:9`, `:23` | `Activity.project_runs`; Projekt-Fäden in `stop_daemon` verbinden (C9, B4-11) |
| U26 | Rein lesende Nehmer der Paarsperre; `preview.rs:279` (`apply_preview_action`) schreibt dagegen | `transfer/src/bisync/os/shared/preview.rs:70` (Planung), `recorded_paths.rs:25`, `merge_resume.rs:17`, `gui/src/app/os/shared/sync_manual_run.rs:68`, `mobile/src/mobile/os/shared/domains/sync_merge_recovery.rs:37`; schreibend `preview.rs:237`, `:279-290` (Aufruf `gui/src/app/core/preview_core.rs:162`) | `PairLock::acquire_for_reading`/`acquire_for_reading_wait` nur für die lesenden; `:279` bleibt mit Markenprüfung (C4, B4-05, B5-01, B5-05) |
| U27 | Die Liste geschützter Host-Einstellungen ist privat in `masks` | `engine/src/masks/os/shared/guarded.rs:31-38` (`HOST_SETTING_TAILS`) | öffentliche `masks::host_setting_tails()`; Setup-Feld `fixed` (C3, B4-06) |
| U28 | Jede schreibende Dateianfrage eines anderen Geräts endet im Host in `TargetPolicy::write` (Share-Exec, Bildschirmfernsteuerung und Zugänge außerhalb von se nicht, B7-01) | `engine/src/share/core/fs_guard_backend.rs:50-59` (`write`, `destructive`), Aufrufer `:96-101`, `:177-230`, `:371-395`, `fs_guard_extensions.rs:18-120`; Vorprüfungen `engine/src/share/core/fs.rs:291-318` (Aufrufer `fs_access.rs:154`, `server_fs.rs:380`, `host_remove_tree.rs:170`); Schutzgang `engine/src/share/os/shared/fs_host_destructive.rs:38`; Bereichsstufen `engine/src/share/core/server_stage_ranges.rs:166`, `:290`, `:370`, `:399`; `engine/src/share/os/shared/fs_host_policy.rs:141-171`; Schreiber `engine/src/share/core/fs_guard_io.rs:25-40` | Schutz im Share-Host `host_gate` (C4, B6-01) |
| U29 | Der Share-Host läuft im Hintergrunddienst; Herzschlag als Datei | `engine/src/daemon/os/shared/run_loop.rs:86-88`, `:115`, Herzschlag-Schreibstellen `:87`, `:233`, `:284`; `run_loop_stop.rs:18`; `engine/src/daemon/os/shared/state.rs:221` (`write_heartbeat`), `:238` (`is_running`) | Merkdatei `host-gate.json`, Prüfung bei `start` (C4, N6-03) |

## Tor-1-Befunde und Einarbeitung (Protokoll `vier-augen-plan-review.md`)

| Befund | Einarbeitung |
|---|---|
| B-01 zwei Basen | C1 Hauptgerät, ein Setup je Paar; C5 |
| B-02 kein Paarausschluss über Geräte | C4 Paarsperre + Marke (Fassung 3: Prüfung nach `try_lock`, Bestätigung durch den Takt, B2-01/B2-06); C5 nur ein Läufer |
| B-03 Desktop-Stelle, Lösen/Wiederherstellen ungeprüft | C4 Einfrieren in `PairLock` (U11) |
| B-04 mehrdeutige Ausschlüsse | C3 `**/src/**/<name>`-Wiedereinschluss; M1 angleicht `rules.rs` |
| B-05 Beitritt ohne Zustimmung | C1 `add_member` auf dem Hauptgerät, Identität aus Kopplung |
| B-06 schreibbare Freigabe | C8 keine automatische Freigabe; Fassung 3: weitere Schreiber gewarnt, Projektdateien signiert, nur Direktkontakte (B2-04) |
| B-07 `project.json` | C1 nur Hauptgerät ändert, Mitglieder lesen; `.se-project` nie gesynct |
| B-08 SubagentStop | C6 nicht installiert |
| B-09 Cache-Aufräumen | C2/C9 Hintergrunddienst räumt; M2 angleicht `cache.rs` |
| B-10 Prüfkriterien | D: Abnahmesignal je Meilenstein |
| B-11 Windows-Schreibweise, Verknüpfungen | C4 Pfadvergleich |
| B-12 `rules.rs` ≠ Plan | C3 Semantik; M1 |
| B-13 „weicht ab“ | C2 Regel und Grenze |
| B-14 `copy`-Quelle, Umgehungen | C4 Stellen und Grenzen |
| B-15 `resolve` | C5 |
| B-16 Hook-Widersprüche | C6; Fassung 3: Ablauf aller Hook-Ereignisse C4 (B2-14) |
| B-17 Stage-Name | C2, M2 |
| B-18 Schreiben über `project://`, `@`-Ordner, Endpunkt | C2 |
| B-19 Verlassen | C1 `remove_member`/`leave` |
| B-20 Dateien | D, U11, U15 |
| B-21 Unterbrechung | C4 Schreiben mit Hinweis (Wortlaut zitiert) |
| B-22 lokale Pfade | C2 Transparenz in CLI/MCP (Fassung 3: je Befehl, B2-13) |
| N-01 Matrix | Matrix ergänzt |
| N-02 Share-Ereignisse | C3 Abfrage 60 s |
| N-03 `.git` | C3 |
| N-04 Modul vor Tor 1, `allow` | M1/M2 angleichen; `allow(dead_code)`/`allow(unused_imports)` entfallen in M4 |
| N-05 veralteter Satz | entfernt |
| N-06 Vertrag | D Engine-Vertrag vollständig |
| N-07 T9-Folgen | C4 |
| N-08 `cfg!(windows)` in `os/shared` | C4 Pfadvergleich im Plattformadapter |

## Tor-1-Befunde Runde 2 und Einarbeitung (Protokoll `vier-augen-plan-review-2.md`)

| Befund | Einarbeitung |
|---|---|
| B2-01 Marke/Sperre Reihenfolge, Fehlerart | C4 „Prüfung in der Paarsperre“: Prüfung nach `try_lock`, `FrozenPair` (Art `Other`), `acquire_ignoring_freeze_wait`, `Outcome.frozen`, Zuordnung Dienst/Desktop/Android; Suite-Fall M4 |
| B2-02 zusammengeführte Fassung, `both`, `keep=<gerät>` | C5 „Lösen“: `this|other|both` + `device`, Signaturregel nur für die verlierende Seite, `both` über `merge_recorded_for_key`; Suite-Fälle M4 |
| B2-03 Maskenschutz bei Projektsicht | C2 „Maskenschutz“: `Resolved.local_path`, `guard` prüft lokalen Pfad; Matrix; Suite-Fall M3 |
| B2-04 Schreibrecht, gefälschte Anfragen | C1 „Nur Direktkontakte“, „Signierte Projektdateien“; C8 weitere Schreiber; Suite-Fälle M4 |
| B2-05 Takt blockiert Hauptschleife | C9 eigener Faden `project_tick.rs` |
| B2-06 Lesen nach der Sperre | C4 „Bestätigung“, „Lauf eines Mitgliedspaars“ (Fassung 6): Zustand vor und nach dem Lauf, Garantie über Marke und freie Paarsperre |
| B2-07 Warten ohne Grenze | C4: Hauptgerät 120 s, Mitglied 60 s, danach „unbestätigt“ |
| B2-08 Hauptgerät einziger Knoten | C1 „Auflösen“ und „Grenze“ |
| B2-09 gleichzeitige Paarläufe | C5 „Projektsperre“; Matrix |
| B2-10 Ebenenfolge, Statusliste | C3 „Semantik“, „Sichtbarkeit“; Suite-Fall M1 |
| B2-11 Lesebereich | C8 „Leser“ |
| B2-12 Fundort `member.json` | C1 Beitritt Schritt 2: `member_folder` als Argument, sonst Suche mit Fundliste |
| B2-13 Ursprung, Kosten, Erreichbarkeit | C2 „Transparenz je Befehl“, „Erreichbarkeit“ |
| B2-14 Hook-Ablauf PreToolUse/PostToolUse | C4 „Stellen Host-Hooks“ (Ablauf, Gruppen, Codex im Quelltext geprüft, U21) |
| B2-15 fremde Sitzungen | C6 „Beteiligte Sitzungen“, Zähler und `wait` je `session_id` |
| B2-16 Abnahmesignale und Dateien | D (M1–M11) |
| B2-17 Grenze des Einfrierens, unbestätigt | C4 „Grenzen des Einfrierens“, Meldung „Einfrieren unbestätigt“ |
| B2-18 Gründe in der Marke | C4 „Einfrier-Marken“: eine Datei je Grund, atomar |
| B2-19 Vertrag D | D Engine-Vertrag |
| B2-20 Abhängigkeit vom Dienst | C9 „Abhängigkeit vom Dienst“, C2 „Aufräumen“ |
| N2-01 Verweis U1–U14 | C-Einleitung nennt U1–U21 |
| N2-02 gerätebezogene Host-Einstellungen | C3 `.claude/settings.local.json` eingebaut ausgeschlossen, Folge für `.claude/settings.json`/`.codex/` dokumentiert |
| N2-03 Konfliktfenster während des Einfrierens | Matrixzeile; C4 Meldungstext |

## Tor-1-Befunde Runde 3 und Einarbeitung (Protokoll `vier-augen-plan-review-3.md`)

| Befund | Einarbeitung |
|---|---|
| B3-01 `resolve both` ohne Inhalte | C5 „Lösen“ `both`: Laden beider Fassungen bis 16 MiB in `resolve_both.rs`, Ablehnung darüber; Suite-Fälle M4 |
| B3-02 unbestätigtes Einfrieren | C4 „Bestätigung auf dem Hauptgerät“, „„Unbestätigt“ auf dem Hauptgerät“, „Hauptgerät startet“ (Fassung 7); für Mitglieder „Schutz im Share-Host“ und „Nebenläufigkeit im Share-Host“ (`host_quiet`); Suite-Fälle M4 |
| B3-03 `frozen` außerhalb `classify_run` | C4 „Zuordnung der Ablehnung“: `frozen` → `Cancelled`; `job_state_classify.rs` in M4 |
| B3-04 Ort der Bearbeitungssperre | C3: Prüfung in `upsert`/`remove`, nicht in `validate`; `save_managed`/`remove_managed` |
| B3-05 Projektsperre Wartezeit, Einzeldatei-Wege | C5 „Projektsperre“: Wartezeit je Nehmer; Begründung für Einzeldatei-Wege; Matrix |
| B3-06 Takt blockiert, Pause, Laufkennzeichen | C9 zwei Fäden, Steuerkennzeichen; C5 `run_project_job` mit Läufer, Projektsperre vor dem Kennzeichen; Matrix |
| B3-07 `INSTRUCTIONS` ohne Platz | C7: Anleitung in Werkzeugbeschreibung und Skill, `INSTRUCTIONS` unverändert |
| B3-08 Signaturform, Folgenummern, `project.json` | C1 „Signierte Projektdateien“; C8 Schreiber beim Hauptgerät |
| B3-09 Kennung der Marke | C4 „Kennung der Marke“ |
| B3-10 Sicherheitsstopps | C5 „Sicherheitsstopps“ |
| B3-11 Codex-Hash, verwaltete Installation | C6 „Installation“ (am Codex-Quelltext belegt, U24) |
| B3-12 Hook-Fehlerverhalten, `MultiEdit`, Beteiligung, Zuordnung, Codex-Ausgabe | C4 „Fehlerverhalten“, Werkzeugliste; C6 „Zuordnung“, „Beteiligte Sitzungen“ (c), „Ausgabe bei Stop erlaubt“ |
| B3-13 Dateigrößen | D „Dateigrößen“ |
| B3-14 drei und mehr Geräte | C1 „Orte der anderen Mitglieder“ |
| B3-15 Maskensperre und gesyncte Host-Einstellungen | C3 fest ausgeschlossen; Matrix |
| B3-16 verwaiste Setups und Marken | C3 „Aufräumen“, verwaiste Setups speicher- und entfernbar; C9 Abgleich der Marken |
| B3-17 Abgabe des Mitglieds: Sonderfälle | C5 `Submitted`, „Sonderfälle“, „Konflikte aus Hintergrundläufen“ |
| N3-01 Datei von `Outcome` | M4 nennt `transfer/src/bisync/os/shared/orchestration.rs` |
| N3-02 Reichweite der Marke | C4 „Reichweite“, „Grenzen des Einfrierens“; Matrix |

## Tor-1-Befunde Runde 4 und Einarbeitung (Protokoll `vier-augen-plan-review-4.md`)

| Befund | Einarbeitung |
|---|---|
| B4-01 „keine Antwort → Schreiben erlaubt“ falsch begründet | (Fassung 5; in Fassung 6 durch „Schreiben erst nach `confirmed`“, in Fassung 7 durch den Schutz im Share-Host ersetzt, siehe B6-01) C4 „Jeder Läufer prüft und antwortet“: jeder Läufer (Dienst, Takt, Desktop, Android, CLI/MCP) schreibt vor dem Lesen des Zustands von X einen signierten Laufmarker und antwortet nach dem Lauf; C4 „Regel auf Mitglied X“: frischer Laufmarker sperrt, Begründung für „ohne Antwort“ aus der Reihenfolge Marker vor Lesen; Restfälle benannt; Matrix; M4-Fälle |
| B4-02 Marken-Entfernen ohne Reihenfolge | C4 „Reihenfolge Zustand → Marken“: Zustand unter der Sperre von `ProjectStore` vor den Marken, `submit` setzt zuerst `Submitting`, Entfernen nur nach erneutem Lesen unter der Sperre und bei Marken älter als 60 s, Takt setzt nie `hub`; M4-Fälle |
| B4-03 Vertrag `run_project_job` | C5 `run_project_job(job, runner, cause, cancel, progress)` mit Schritten, `lock_wait` je Nehmer, `with_project_lock`, Verbrauch bestätigter Sicherheitsstopps über `run_settings` (`job.rs:250-283`); D-Vertrag |
| B4-04 eingefrorene Paare je Takt versucht | C4 „Eingefrorene Setups im Hintergrund“: stilles Überspringen in `job.rs` `run_for` über `job_project::frozen_skip`, Status einmal beim Übergang; `job_supervisor.rs` unverändert; Matrix; M4-Fall |
| B4-05 lesende Nehmer eingefroren | C4 „Lesende Nehmer der Paarsperre“: `PairLock::acquire_for_reading` für `preview.rs:70`, `:279`, `recorded_paths.rs:25`, `merge_resume.rs:17`; U26; Matrix; M4-Fall |
| B4-06 feste Ausschlüsse in `transfer` und Echtzeit-Filter | C3 „Darstellung im Setup“: Felder `keep`/`fixed`, `masks::host_setting_tails()`, `KeepRules` prüft `fixed` zuerst, Echtzeit-Filter `job_triggers.rs:17-38` mit `KeepRules`; U15, U27; Matrix; M5 |
| B4-07 Bestätigung ohne Dienst | C4 „Bestätigung ohne Dienst“: `status`/`write_check` versuchen auf dem Hauptgerät `try_acquire_ignoring_freeze`; X liest die Antwort bei jeder Schreibprüfung; M4-Fall ohne Dienst |
| B4-08 mehrere Schreiber der Antwortdatei | C5 „Antwortdatei des Hauptgeräts“: Felder `answer`/`running`/`result`/`conflicts`, Lesen-Ändern-Schreiben unter der Store-Sperre, letzter gültiger Zustand gilt weiter, `add_member` setzt die Folgenummer aus `member.json`; M2-Fall |
| B4-09 Beteiligung über relative se-Pfade | C6 (c): Zuordnung über `tool_use_id` → `session_id` in `<AD>/projects/calls/` (Claude); Codex ohne Kennung zählt nur absolute oder `project://`-Ziele; M7-Fälle |
| B4-10 `resolve` eines Mitglieds während Auftrag des Hauptgeräts | C5: Antwort „Hauptgerät arbeitet“, X `Conflicts` mit `waiting_for_hub`; C6: keine Stop-Blockade in diesem Zustand; M4-Fall |
| B4-11 Auto-Update und Beenden | C9: `Activity.project_runs`, Verbinden der Projekt-Fäden in `stop_daemon`; U25; Matrix; M4-Fall |
| B4-12 unterbrochenes `both` | C5 „Unterbrochenes `both`“; M4-Fall |
| B4-13 verschachtelte Arbeitsordner | C3 „Keine verschachtelten Arbeitsordner“; M1-Fall |
| N4-01 Codex-Hashbildung | C6: Hash bleibt JSON mit sortierten Schlüsseln wie `hook_install.rs:217-255`, nur Ereignis und Matcher werden Parameter |
| N4-02 Pfad- und Listenangaben | U6 `attempt` `:96`; U9 voller Pfad `flow_registry.rs`; U22 und C3 vollständige `upsert`-Aufrufer |

## Tor-1-Befunde Runde 5 und Einarbeitung (Protokoll `vier-augen-plan-review-5.md`)

| Befund | Einarbeitung |
|---|---|
| B5-01 `preview.rs:279` schreibt | C4 „Lesende Nehmer“: nur `preview.rs:70` (Wartevariante) lesend; `:279` bleibt bei `PairLock::acquire` mit Markenprüfung; „Prüfung in der Paarsperre“ letzter Satz, U26, Matrix korrigiert; M4-Fall |
| B5-02 schreibende Wege außerhalb von `run_project_job` | (Fassung 6; in Fassung 7 durch den Schutz im Share-Host ersetzt, siehe B6-01) Regel (b): C4 „Bestätigung“, „Wer bestätigt“, „Regel auf Mitglied X“ – X schreibt während eines Auftrags erst nach `confirmed`; bestätigen kann nur das Hauptgerät nach Marke und freier Paarsperre, deshalb gilt die Bestätigung für jeden schreibenden Nehmer (Einzeldatei-Wege, Nutzer-Setups mit gleichen Wurzeln); ohne Dienst bestätigt `status`/`write_check` des Hauptgeräts; Restfall nur noch „Hauptgerät seit `start` nie erreichbar“; Laufmarker entfällt; Matrix; M4-Fälle |
| B5-03 unlesbarer Zustand von X | C4 „Lauf eines Mitgliedspaars“ Schritt 2: Lauf nur nach gültigem Lesen in diesem Vorgang, sonst `Cancelled` „nicht lesbar“; Ausnahme „Datei fehlt, nie eine gültige gelesen“ begründet; C5 Antwortdatei ergänzt; M4-Fall |
| B5-04 Uhren bei `lebt` | Laufmarker entfällt (C4 „Bestätigung“); Lebenszeichen uhrunabhängig (C9); M4-Fall |
| B5-05 zwei lesende Nehmer fehlen | C4 „Lesende Nehmer“: `sync_manual_run.rs:68`, `sync_merge_recovery.rs:37` mit Rückgabe einer `PairLock`; U26; Matrix; M4 |
| B5-06 unterbrochenes `both` | C5 „Unterbrochenes `both`“: Pfad nach dem Lauf als Konflikt ergänzt, Wiederholung mit gespeicherten Eingaben aus `pending_merge_for_key`; `run_project_job` ergänzt offene Zusammenführungen; M4-Fall |
| B5-07 Vertrag `run_project_job` | C5: `ProjectRunContext { runner, cause, started, heartbeat }`, Erneuerung von `alive` je Läufer, `own_writes` im Dienstprozess; C4: vollständige Verzweigung in `run_for` vor `job.rs:31` (`run_from_daemon`), Ausgang der 10-s-Wartezeit (`pending`), unter der Store-Sperre nur lokale Schritte, Wartegrenze 5 s; Matrix; D; M4-Fälle |
| B5-08 Frische, Zwischenspeicher, gleiche Folgenummer | C4 „Lauf eines Mitgliedspaars“ Schritt 1 (Fassung 7): direktes `open_read`, Beleg kein Client-Zwischenspeicher (`engine/src/share/core/backend.rs:189-191`, `peer_request.rs:284-287`); ein Zwischenspeicher entfällt (N7-03 Nr. 6); C5: Folgenummer größer/gleich/kleiner; M2-Fall |
| B5-09 `tool_use_id` in PreToolUse | C6 (c): Zuordnung im PostToolUse (belegt `call_mark.rs:8-9`, `hook.rs:110` und Claude-Code-Doku, Context7 2026-12-08); `project_guard` legt `calls/<tool_use_id>.json` an; Matcher der synchronen PostToolUse-Gruppe um se-Schreibwerkzeuge erweitert; M7-Fall mit Testeingabe nach dem Doku-Beispiel |
| N5-01 Zustände | C4 „Arbeitszustände“: `Starting` gestrichen, `Submitting` mit Schreibregel, Stop und Fortsetzung, `waiting_for_hub`, Einfrierstände; M1, D |
| N5-02 Umzug der Marke `hub` | C4 „Reihenfolge“: Ausnahme Umzug durch den Takt bei `Active`; `run_project_job` startet bei eigenem `Active` keinen Lauf; M4-Fall |
| N5-03 Entfernen der Marke `member-<X>` | C4 „Reihenfolge“: Folgenummer-Vergleich unter der Sperre statt 60-s-Frist; Schritt 4 entfernt die Marke vor dem Lauf; M4-Fall |

## Tor-1-Befunde Runde 6 und Einarbeitung (Protokoll `vier-augen-plan-review-6.md`)

| Befund | Einarbeitung |
|---|---|
| B6-01 `hub_unreachable` öffnet B5-02 wieder | Regel (a): C4 „Zwei Seiten des Einfrierens“, „Schutz im Share-Host“, „Nebenläufigkeit im Share-Host“ – der Share-Host jedes Geräts lehnt während `Active`/`Submitting` Schreibanfragen anderer Geräte in Arbeitsordner ab (`TargetPolicy::write`, U28), Host-Sperre je Projekt, `host_quiet`; ein Mitglied schreibt ohne Warten auf das Hauptgerät; `hub_unreachable` und `unconfirmed` entfallen; Fassung des eigenen Dienstes über `host-gate.json` (U29); Matrix; M4-Fälle |
| B6-02 `confirmed` ohne Bindung an die Marke | C4 „Reihenfolge“: n gleich → Marke angleichen, `AlreadyExists` = gesetzt; „Bestätigung auf dem Hauptgerät“: Bindung an die Marke unter der aktuellen Kennung, kein erneutes Prüfen bestätigter Paare, Rückfall auf `pending` bei fehlender Marke oder Kennungswechsel; für Mitglieder nur Auskunft; M4-Fälle |
| B6-03 Leseweg der Schreibprüfung | C4: Schreibprüfung auf allen Geräten rein lokal (eigener Zustand, eigene Marken, `host_quiet`); `write_check`/`status` des Hauptgeräts lesen keine Mitgliedszustände über Share; D |
| B6-04 Zustandsdatei von X | C5 „Anfragen in der Zustandsdatei von X“ (Liste `requests` mit `id` bis zur Quittung); C1 `join` schreibt frische Zustandsdatei, eine Regel für `add_member`; C4 X schreibt fehlende Zustandsdatei neu; „Arbeitszustände“: `start` in `Submitted` abgelehnt, Schreibregel `Submitted`, `start` in `Conflicts` erlaubt, `resolve` während `Active` abgelehnt; M2-, M4-Fälle |
| B6-05 Vertrag `run_project_job` | C5: Desktop und Android verzweigen vor ihrem Kennzeichen (`Heartbeat::Own`), `host_cursor`/`last_verify`/`verify_cursor` in `run_from_daemon`; C4 Schritt 2: Status einmal, keine Protokollzeile je Versuch, 30 s Abstand im Dienst; M4-Fälle |
| N6-01 lesende Sperre als Schreibnachweis | C4 „Lesende Nehmer“: Typen `PairReadLock`, `PairProbe`, Trait `PairHeld`; schreibende Funktionen nur `&PairLock`; D |
| N6-02 Widersprüche und Reste | Nr. 1 `running` aus M2 gestrichen (Fassung 6); Nr. 2 C5-Ausnahme; Nr. 3 Entferner der Marken; Nr. 4 eine Regel für `add_member` (C1); Nr. 5 Matrix „Konfliktfenster …“; Nr. 6 unterbrochene Zusammenführung nach gespeicherter Wahl (C5); Nr. 7 Grenzen (Host-Schutz gilt auch für `share://`-Schreiben); Nr. 8 Ursache „Paarsperre belegt“; Nr. 9 entfällt (X wartet nicht mehr auf das Hauptgerät); Nr. 10 `Submitting` sperrt Schreiben |
| N6-03 Prozesse älterer Fassung | C4 „Fassung des eigenen Dienstes“; Matrixzeile „Prozesse älterer Fassung“ mit Grenze für Desktop/Android auf dem Hauptgerät |
| N6-04 ersetzte Dateien vor der Bestätigung | `StartReport` mit `awaited_holders` und Neu-Lesen-Hinweis (C4, D) |

## Tor-1-Befunde Runde 7 und Einarbeitung (Protokoll `vier-augen-plan-review-7.md`, Urteil `approved`, Fassung 8)

| Befund | Einarbeitung |
|---|---|
| B7-01 Share-Exec und Zugänge außerhalb von se | C4 „Zwei Seiten des Einfrierens“, „Grenzen des Einfrierens“, U28: auf Dateianfragen über Share eingeschränkt; Share-Exec (auch MCP `exec`/`shell` mit entferntem Ziel), Bildschirmfernsteuerung und Zugänge außerhalb von se als Grenze in Doku und Skill (M6, M11); kein Hinweis bei Share-Exec (kein zweiter Weg) |
| B7-02 Sperrprotokoll des Share-Hosts | (a) „Alle Wege“, U28, M4-Dateien `fs.rs`, `fs_host_destructive.rs`, `server_stage_ranges.rs`; (b) Bereichsstufen prüfen je Block mit Halter; (c) Pfad, der einen Arbeitsordner enthält, gilt wie „im Arbeitsordner“; (d) Fähigkeitsabfragen über `write_ungated`; (e) Stufenreste als Grenze, Walk-Prüfung in M4; (f) Meldung ohne Gerät/Ordner; (g) `start` wartet ohne Store-Sperre, Host liest ohne Store-Sperre; (h) Abfrage alle 100 ms bis 60 s, Dauerstrom → `host_quiet` falsch bis zu einer erfolgreichen späteren Abfrage; Suite-Fälle in M4 |
| B7-03 Host-Pfadvergleich | „Host-Pfadvergleich“: Identität über `directory_identity`, `None` → Vergleich ohne Groß/Klein, alle enthaltenden Projekte, unlesbarer Zustand → Ablehnung, Projektliste an Namen und Änderungszeiten der `.conf`-Dateien gebunden; M2-/M4-Fälle |
| B7-04 Host-Ablehnung als `Failed` | C4 „Zuordnung der Host-Ablehnung“: `FsErrorKind::Frozen`, `FrozenPair` auf beiden Seiten, `Outcome.frozen`; M4-Fall „Lauf hält Paarsperre, X ruft `start` → `Cancelled` ‚eingefroren‘“; Dateien `wire.rs`, `fs_error.rs`, Client-Wandlung (`peer_request.rs`) in M4 |
| B7-05 Verzweigungsorte | C5: Desktop vor `:194` mit `ProjectRunContext.confirmed` (Prüfung wie `:232-237`, `confirm_block`); Android nach `:21-30`, Projektzweig hält `KeepAwake`; D und M4 angeglichen; M4-Fälle |
| N7-01 `host-gate.json` | C4 „Fassung des eigenen Dienstes“: einziger Schreibort `write_heartbeat`; Toleranz ein Takt + 2 s; Prüfung in `start`, `status`, `write_check`; verbleibendes Fenster dokumentiert; U29 |
| N7-02 Host-Fälle prüfbar | M4: Host-Fälle über `GuardedBackend` direkt (`engine/src/share/core/fs_guard_gate_task_tests.rs`, neu) mit einstellbarem Projektordner (`HostGate::at(dir)`, `engine/src/project/os/shared/host_gate.rs`) und über `CopyPastePeerFixture` (`engine/src/share/core/copy_paste_task_fixture.rs`) für den Drahtweg von `FsErrorKind::Frozen` |
| N7-03 Widersprüche und Reste | Nr. 1 M4-Fall angeglichen; Nr. 2 `status` liest keine Mitgliedszustände, Marke `member-<X>` nur aus dem Takt; Nr. 3 `running` gestrichen; Nr. 4 eine Fassung von `start`; Nr. 5 „unterbrochene Zusammenführung (beide behalten)“; Nr. 6 Verweis B5-08 berichtigt; Nr. 7 Hauptgerät schreibt ebenfalls erst ab `host_quiet`; Nr. 8 `status`/`write_check` des Hauptgeräts bilden die Kennung aus den aktuellen Setups lokal neu, Marke unter alter Kennung → `pending`; Nr. 9 `start` in `Conflicts` zieht nicht quittierte Lösungsanfragen von X zurück und meldet sie, eine bereits quittierte, vom Host abgelehnte erhält das Ergebnis „abgelehnt: eingefroren“; Nr. 10 `migrate` nimmt in der Lesevariante die alten Kennungen lesend (`PairReadLock`) |

## Zerstörungsfreiheits-Matrix

| Teilsystem | Bestehendes Verhalten | Änderung | Schutz / Nachweis |
|---|---|---|---|
| bisync Walk | `ignored` = GlobSet-Treffer | `WalkFilter.keep: Option<&KeepRules>`; `None` = bisher | bisherige Konstruktionsstellen setzen `None`; bestehende Walk-Tests grün; neuer Test `keep` |
| Host-Walk | `host_ignore` Teilmenge | Regel C3 | Test: Host-Muster ohne betroffene Namen |
| Paarsperre | Sperre je Paar und Gerät; `WouldBlock` = besetzt | Marke nach `try_lock` geprüft → `FrozenPair` (Art `Other`) | ohne Marke unverändert (bestehende Tests); Marken nur unter Kennungen von Projekt-Paaren (Nutzer-Setups mit denselben beiden Wurzeln teilen die Kennung, N3-02); Suite-Fall Marke zwischen Sperre und Prüfung |
| Lesende Nehmer der Paarsperre (Planung der Vorschau, aufgezeichnete Pfade, gespeicherte Merge-Eingaben, Listen offener Zusammenführungen auf Desktop und Android) | nehmen die Paarsperre wie schreibende Nehmer | `PairLock::acquire_for_reading`/`acquire_for_reading_wait` ohne Markenprüfung; die Einzelaktion der Vorschau bleibt schreibend mit Markenprüfung (B4-05, B5-01, B5-05) | Suite-Fälle: Vorschau-Planung und Listen auf eingefrorenem Paar gelingen; „Datei synchronisieren“ aus dieser Vorschau → „Eingefroren: …“, beide Dateien unverändert; Desktop-Lauf eines Projekt-Setups, nach dem X einfriert → Ergebnis nicht `Failed` |
| Einfrieren eines Mitglieds und Antworten (`.se-project/state/hub/<X>.json`) | – | der Share-Host von X lehnt während `Active` Schreibanfragen anderer Geräte in seine Arbeitsordner ab; X schreibt ab `host_quiet`, ohne auf das Hauptgerät zu warten; `answer` des Hauptgeräts ist Auskunft; Lauf eines Mitgliedspaars nur nach gültigem Lesen des Zustands von X (B6-01, B5-03, B4-08) | Suite-Fälle: X `Active`, Hauptgerät ohne Dienst bzw. nicht erreichbar → X schreibt; Konfliktlösung, Zusammenführung, Versionswiederherstellung, „Datei synchronisieren“, Nutzer-Setup mit denselben Wurzeln und se `write` über `share://` vom Hauptgerät in den Arbeitsordner von X → Ablehnung „Eingefroren: …“ durch den Host von X, Dateien unverändert; Lesen über `share://` bleibt möglich; laufender Schreiber beim `start` → `host_quiet` erst nach seinem Schließen; Zustand von X läuft in die Zeitgrenze → kein Lauf |
| Laufklassifikation `classify_run` | `busy`/Abbruch → `Cancelled`, sonst Block/Fehler/Erfolg | `frozen` → `Cancelled` mit Status „eingefroren: …“ (B3-03) | ohne `frozen` unverändert (bestehende Tests); Suite-Fall `frozen` ≠ `Success` |
| Hintergrundläufe eingefrorener Projekt-Setups | – | stilles Überspringen vor dem Laufkennzeichen, Status einmal beim Übergang (B4-04) | Suite-Fall: eingefrorenes Paar mit dauerndem Änderungsauslöser → kein Laufkennzeichen, keine Protokollzeile, ein Statuswechsel |
| Auto-Update und Beenden des Dienstes | Leerlauf aus Sync-Jobs, Ausführungen, Bildschirmsitzungen, Übertragungen; Beenden verbindet den Job-Aufseher | zusätzlich `project_runs`; Projekt-Fäden werden beim Beenden abgebrochen und verbunden (B4-11) | Suite-Fall: laufender Projekt-Lauf → Auto-Update nicht im Leerlauf; bestehende Auto-Update-Tests grün |
| Laufkennzeichen-Erneuerung und eigene Schreibvorgänge | Aufseher erneuert `alive` für sein `started`; Desktop und Android erneuern selbst; eigene Schreibvorgänge des Dienstes lösen keinen Echtzeit-Lauf aus | `run_project_job` übernimmt `started` des Aufrufers, erneuert bei `Heartbeat::Own` selbst, nutzt im Dienstprozess `own_writes` wie `job.rs:205-216` (B5-07) | Suite-Fälle: Lauf-Faden-Lauf länger als 180 s gilt weiter als laufend; Projektlauf im Dienst löst keinen Folgelauf durch eigene Schreibvorgänge aus |
| Pause und Laufzustand des Dienstes | Läufe nur bei `sync_enabled && permit_mutation`; Abbruch beim Anhalten | Projekt-Lauf-Faden folgt derselben Bedingung; `submit` auf dem Hauptgerät gilt als manueller Lauf wie Desktop „Jetzt“ (B3-06) | Suite-Fall: pausierter Dienst führt keine Abgabeanfrage aus und antwortet „pausiert“ |
| Laufkennzeichen (`RunMark`) | ein Läufer je Job, Zulassung über `running_now` | Projekt-Läufe nehmen die Projektsperre vor dem Kennzeichen (B3-06) | Suite-Fall: Takt-Lauf und Hintergrundlauf desselben Jobs → einer „besetzt“, Kennzeichen des anderen unverändert |
| Einzeldatei-Wege (Lösen, Zusammenführen, Wiederherstellen, Vorschau) neben Projektläufen | nur Paarsperre; Signaturprüfung vor dem Ersetzen | unverändert, keine Projektsperre (Begründung C5, B3-05) | Ablehnung „geändert – erneut“ statt Überschreiben (bestehendes Verhalten) |
| Konfliktfenster, Zusammenführung, Versionswiederherstellung (Desktop `gui/src/app/core/bisync_conflicts.rs:164`, `gui/src/app/os/shared/sync_versions_task.rs:73`; Android `mobile/src/mobile/os/shared/domains/sync_conflicts.rs`, `sync_versions.rs:103`, `sync_merge_recovery.rs:37`) | jederzeit möglich | auf dem Hauptgerät ab dem Setzen der Marke für das Paar abgelehnt: „Eingefroren: Projekt <Name>, Gerät <Name> arbeitet (Ziel …) – nach `submit` wieder möglich“ (N2-03); vor der Marke laufen sie, ihre Schreibvorgänge in die Arbeitsordner eines eingefrorenen Mitglieds lehnt dessen Host ab (N6-02 Nr. 5) | Test: Lösen auf markiertem Paar → dieser Text; ohne Marke unverändert |
| Sync-Setups (Datei) | Schlüssel wie bisher | `project=`, `keep=`, `fixed=` nur bei Projekt-Setups | Codec-Rundlauf; ältere Fassung ignoriert die Schlüssel (U4): sie würde ein Projekt-Setup ohne Wiedereinschluss und ohne Projektbezug ausführen – nur auf dem Hauptgerät, das das Projekt kennt; dokumentiert |
| Bearbeiten und Entfernen verwalteter Setups | frei | `upsert` (inkl. Ein/Aus) und `remove` lehnen ab, wenn `project` gesetzt ist und `<AD>/projects/<project>.conf` existiert; verwaiste Setups bleiben speicher- und entfernbar; `validate` unverändert (B3-04, B3-16) | Test; gewöhnliche Setups unverändert; verwaltete Setups laufen weiter im Hintergrund und über Desktop „Jetzt“ |
| Sicherheitsstopps verwalteter Setups | Nutzer bestätigt im Fenster „Sync-Setups“/Sync-Tab | Bestätigung für verwaltete Setups erlaubt; `project` meldet Stopps, bestätigt nicht (B3-10) | Suite-Fall: Abgabe über der Löschgrenze → Stopp im Bericht, nach `confirm_block` übertragen |
| Sync-Läufe | Start bei Auslöser, bis 4 parallel | Projekt-Setups: Mitgliedszustand vor dem Lauf, Projektsperre (nacheinander je Projekt) | Setups ohne Projekt unberührt und weiter parallel (Test) |
| Überschneidende Nutzer-Setups, Ad-hoc-Abgleich, `se cp` | – | Nutzer-Setups mit anderen Wurzeln, Ad-hoc-Abgleiche und `se cp` nicht eingefroren; Nutzer-Setups mit denselben beiden Wurzeln eingefroren (B2-17, N3-02) | `status` warnt; Doku |
| Echtzeit-Auslöser des Dienstes | Filter nur aus `job.ignore` | Filter aus denselben `KeepRules` wie der Walk, `fixed` zuerst (B4-06) | Suite-Fall: Änderung in `node_modules/pkg` bei `!node_modules/pkg` löst aus, in `node_modules/other` nicht; Setups ohne `keep`/`fixed` unverändert |
| Arbeitsordner-Liste | – | verschachtelte oder überlappende Arbeitsordner abgelehnt (B4-13) | Test: `.` und `src` abgelehnt, `src` und `docs` angenommen |
| Maskensperre und gesyncte Host-Einstellungen | Maskenliste schützt `HOST_SETTING_TAILS` je Gerät | diese Dateien fest vom Abgleich ausgeschlossen, auch gegen `!` (B3-15) | Test: `.claude/settings.json` im Arbeitsordner wird nicht übertragen |
| Ortsauflösung | `project://` war ungültig | `EndpointSpec::Project`; als Sync-Endpunkt abgelehnt | bestehende Formen unverändert (`vault_task_existing_locators_unchanged`-Muster); Test |
| CLI/MCP-Auflösung | lokaler Pfad = lokales Backend | in registriertem Projektordner: `se ls/stat/cat`, MCP `list/stat/read` über die Projektsicht; alle anderen Befehle lokal | ohne Projekte unverändert; Jobs unverändert (Ursprung Job); Test `se grep` lokal |
| MCP-Maskenschutz | lokale Ziele geprüft, nicht lokale frei | Projektziele mit eigenem lokalem Pfad wie lokale Ziele geprüft (B2-03) | Test: `.claude/settings.json` über die Sicht abgelehnt |
| VFS-Scheme | 8 Varianten | `Scheme::Project`, `is_local()` falsch | jeder Zweig U9; `cargo check` Linux und Windows-Ziel |
| Mount/Laufwerk, Ordnerwähler | Vault eigene Zweige | `project://` als Laufwerk abgelehnt; Ordnerwähler zeigt Projektsicht nur über „Projekt öffnen“ | Zweige wie Vault |
| Daemon | Hauptschleife mit `poll_jobs` | eigener Faden für den Projekt-Takt; keine neue IPC-Anfrage | Hauptschleife unverändert (Code-Prüfung Tor 2) |
| MCP-Schreibwerkzeuge | Maskenprüfung | Projektprüfung nur in registrierten Projektordnern | ohne Projekte erlaubt (Test) |
| Verwaltete Hook-Installation | `hook_managed.rs`: Claude und Codex nur `PreToolUse` | zusätzlich `Stop` und PostToolUse-Gruppe (B3-11) | Test: verwaltete Ausgabe enthält die neuen Gruppen; bestehende Einträge unverändert |
| MCP-Serveranweisungen | ≤ 2 048 Byte | unverändert (B3-07) | bestehende Längentests grün |
| Hooks | PreToolUse/PreSkillShellCommand (Maskensperre), PostToolUse-Job-Hook se `shell`/`exec` asynchron | Stop; PreToolUse-Projektprüfung vor dem Masken-Frühausgang; zweite, synchrone PostToolUse-Gruppe für Schreibwerkzeuge; Job-Hook unverändert (Unterscheidung über Werkzeugname) | ohne Projekt keine Ausgabe (Test); bestehende Hook-Tests grün; Job-Hook-Eingabe nimmt den Job-Weg (Test); Deinstallation entfernt alle neuen Einträge |
| Share-Host (Schreibanfragen anderer Geräte) | Prüfung von Sitzung, Rechten, privaten und Systempfaden | zusätzlich `host_gate`: Ablehnung in Arbeitsordnern eines Projekts mit eigenem Zustand `Active`/`Submitting`; geteilte Host-Sperre je Projekt während Operation bzw. Schreiber (B6-01) | ohne registriertes Projekt nur ein Verzeichnislesen, Ergebnis wie bisher (bestehende Host-Tests grün); Suite-Fall: Schreiben außerhalb der Arbeitsordner und in Projekte ohne Auftrag unverändert erlaubt |
| Prozesse älterer Fassung | – | ein Dienst älterer Fassung hat keinen `host_gate`; `start` lehnt ab, solange er läuft (Merkdatei `host-gate.json`); Desktop- oder Android-Prozesse älterer Fassung auf dem Hauptgerät kennen keine Marken `hub` (N6-03) | Suite-Fall: frischer Herzschlag ohne frische Merkdatei → `start` abgelehnt; Grenze in der Doku: nach dem Update alle se-Prozesse des Hauptgeräts neu starten, `status` nennt das |
| Share-Freigaben/-Rechte | Nutzer verwaltet | nur gelesen und geprüft, nie geändert; Räume abgelehnt; Warnungen zu weiteren Schreibern und Lesern | C8; Tests M4 |
| Projektdateien zwischen Geräten | – | signiert, Folgenummer | gefälschte und wiederholte Dateien verworfen (Test) |
| Dateien der Nutzer | – | Abgleich nur in Arbeitsordnern; Lösen über Versionierung | strenger Konfliktmodus, Versionen 30 Tage |
| Ausgeschlossene Inhalte | – | unberührt | Auslassung (C3) |
| Lesecache | – | Datendatei je Abruf | geöffnete Datei wird nie ersetzt (Test) |
| Android als Mitglied | – | Android-Gerät kann Mitglied (Direkt-Freigabe über den Share-Host der App) oder Hauptgerät (eingebetteter Dienst) sein | Grenze: nur wenn die App ihren Share-Host und Dienst laufen lässt; dokumentiert |
| Ältere se-Fassung auf einem Gerät | – | Mitglied mit älterer Fassung kennt `member.json`/Zustandsdateien nicht | `add_member` verlangt `member.json` (Fassung im Feld `se_version`); dokumentiert |
| Plattformen | Windows/Linux/Android | Pfadvergleich im Plattformadapter | Test beide Ziele |

## Oberflächen-Abgleich (gegen `docs/oberflaechen/INDEX.md`)

| Fähigkeit | CLI | Desktop | Android | MCP | Daemon | Doku |
|---|---|---|---|---|---|---|
| Anlegen, Beitreten, Mitglieder, Verlassen/Auflösen | `se project create/join/add-member/remove-member/leave` | Fenster „Projekte“ | Seite „Projekte“ | `project` | Takt | `docs/oberflaechen/project-sync.md` |
| Status, Arbeitsordner, Regeln, Cache-Dauer | ja | ja | ja | ja | – | ja |
| Start/Submit/Resolve | ja | ja | ja | ja | Takt führt Anfragen aus | ja |
| `wait` | – (Agentenschritt) | – | – | ja | – | ja |
| Zusammengeführte Sicht | transparent (`ls/stat/cat`) + `project://` | „Projekt öffnen“ | „Projekt öffnen“ | transparent (`list/stat/read`) + `root set` | – | ja |
| Dauerabgleich, Einfrieren | Setups in `se sync list` (verwaltet) | Sync-Setups | Sync-Tab | – | Läufe + Marken | ja |
| Stop-Hook, Host-Schreibregeln | `se hook` | – | – | – | – | ja |

## D — Arbeitsplan (Fassung 8)

**Engine-Vertrag** (`engine/src/project/`, Rückgaben `serde`-serialisierbar, Fehler als deutsche Meldung mit
nächstem Schritt):
- `list() -> Vec<ProjectSummary>`; `status(p) -> ProjectStatus` (Rolle, Hauptgerät, Mitglieder mit
  Erreichbarkeit bzw. „nicht verbunden: <Grund>“, Zustand `Idle|Active|Submitting|Submitted|Conflicts { waiting_for_hub }`, Einfrieren auf dem Hauptgerät je Paar
  `confirmed|pending(Ursache)`, je Gerät `host_quiet`, Auskunft `answer` des Hauptgeräts je Mitglied, letzte Ergebnisse, Sicherheitsstopps, offene Konflikte, fehlende
  Freigaben, weitere Schreiber, weitere Leser, ausgeschlossene Ordner mit mehrdeutigem Namen je Arbeitsordner,
  überschneidende Setups, verwaiste Setups und Marken, Dienst läuft, Lebenszeichen des Hauptgeräts, verworfene
  Projektdateien, Cache-Dauer);
- `create(name, folder, work_folders) -> ProjectStatus`; `join(hub_contact, hub_folder, folder) -> JoinReport`
  (fehlende Freigaben/Rechte, weitere Schreiber); `add_member(p, contact, member_folder: Option<String>) ->
  ProjectStatus`; `remove_member(p, device)`; `leave(p)` (auf dem Hauptgerät: auflösen); `cleanup() ->
  CleanupReport`;
- `set_work_folders(p, Vec<String>)`, `set_rules(p, Vec<String>)`, `set_cache_minutes(p, u32)` (nur Hauptgerät);
- `submit(p, cancel) -> SubmitReport`; `resolve(p, path, Keep::{This, Other, Both}, device: Option<String>) ->
  ResolveReport`; `wait(p, question) -> String`;
- `write_check(path_or_project_path, Change) -> WriteDecision { allowed, hint: Option<String> }` (C4
  „Schreibregeln“; rein lokal: eigener Zustand, eigene Marken, `host_quiet`, `try_acquire_ignoring_freeze`; kein
  Lesen über Share, B6-03);
- `start(p, goal, reason) -> StartReport { status, pairs: Vec<PairFreeze { pair, state, cause }>, host_quiet: bool,
  hub_answer: Option<Answer>, awaited_holders: Vec<String>, reread_hint: String }` (N6-04, N7-03 Nr. 4);
- Share-Host: `project::host_gate::check_remote_write(path, effective) -> io::Result<Option<HostWriteHold>>`
  (Halter der geteilten Host-Sperre, undurchsichtig), `project::host_gate::announce()` (Merkdatei
  `host-gate.json`), `project::host_gate::quiet(project, seq) -> bool` (exklusive Probe);
- Hooks: `hook_pre_tool_use(ToolInput { host, session_id, tool_name, tool_input, cwd }) -> Option<String>`
  (Ablehnungsgrund; vermerkt Sitzungen nach C6 (a), (b) und für Codex (c); liest nur lokale Dateien), `hook_post_tool_use(ToolInput {
  …, tool_use_id }) -> Option<String>` (Hinweis; vermerkt Sitzungen nach C6 (c) über `calls/<tool_use_id>.json`),
  `stop_check(StopInput { host, session_id, cwd, stop_hook_active, hook_event_name }) -> Option<String>`; alle
  drei geben bei jedem Fehler `None` zurück;
- `open_view(p) -> (BackendHandle, String)` für `project://`; `view_for_local(path) -> Option<ProjectView {
  backend, path, local_path }>` für die transparente Sicht;
- `background_tick()` und Lauf-Faden (C9), `project_tick::runs_active() -> bool` (für `Activity.project_runs`);
  Dienst: `daemon::job_project::run_project_job(job, ProjectRunContext { runner, cause, started, heartbeat },
  cancel, progress, held) -> ProjectRunReport`, `daemon::job_project::run_from_daemon(job, started, cause, cancel,
  progress)` (Verzweigung aus `run_for` vor `job.rs:31`), `daemon::job_project::with_project_lock(project, wait,
  f)`, `daemon::job_project::frozen_skip(job) -> bool`; Antworten über `project::os::shared::answers` (`answer`,
  `result`, `conflicts`; Lesen-Ändern-Schreiben unter der Sperre von `ProjectStore`, nur lokale Schritte unter der
  Sperre); Zustandslesen von X über `project::os::shared::member_state::read_fresh` (direktes `open_read`,
  Zeitgrenze 3 s, Ergebnis `Valid { seq, frozen } | Missing { ever_valid } | Unreadable(Grund)`);
- `masks::host_setting_tails() -> &'static [&'static str]` (neu öffentlich, U27);
- `transfer`: `bisync::freeze_marks::{set, clear, reasons}`, `bisync::FrozenPair`, `bisync::frozen_pair`,
  `PairLock::try_acquire_ignoring_freeze`/`acquire_ignoring_freeze_wait` → `PairProbe`, `PairLock::acquire_for_reading`/
  `acquire_for_reading_wait` → `PairReadLock`, Trait `PairHeld` (für `PairLock` und `PairReadLock`; N6-01),
  `Outcome.frozen`; `bisync::KeepRules { keep, fixed }`; `SyncJob.project`, `SyncJob.keep`, `SyncJob.fixed`;
  `syncjobs::save_managed`, `syncjobs::remove_managed`;
- Ereignisse: Android `{"type":"projects"}` bei Zustandswechsel; Desktop fragt alle 5 s ab, solange das Fenster
  offen ist;
- nicht im Vertrag: Übergabe des Hauptgeräts (Grenze C1); Bestätigung von Sicherheitsstopps (Nutzer, C5).

**Dateigrößen (B3-13, `AGENTS.md` „native Rust architecture“: neue oder wesentlich bearbeitete Rust-Dateien
unter 500 Zeilen und 50 KiB):** Stand `wc -l` am 2026-12-08 und Vorgehen je Datei, die Code erhält:
- `engine/src/daemon/os/shared/job.rs` (499): zuerst Tests `:449-499` nach `job_tests.rs` (`#[path]`), Projektteil
  in `job_project.rs` (neu); `job.rs` erhält nur Aufrufe;
- `engine/src/daemon/os/shared/run_loop.rs` (484): nur Start der Projekt-Fäden und das Steuerkennzeichen (≤ 8
  Zeilen); Logik in `project_tick.rs`;
- `engine/src/daemon/os/shared/job_supervisor.rs` (498): unverändert (B4-04 liegt in `job.rs`/`job_project.rs`);
- kleine Dateien mit Platz (Stand `wc -l` 2026-12-08): `auto_update.rs` (77), `run_loop_stop.rs` (33),
  `job_triggers.rs` (198), `pair_lock.rs` (139), `preview.rs` (292), `recorded_paths.rs` (49), `merge_resume.rs`
  (73), `persistence.rs` (387), `persistence_codec.rs` (375), `guarded.rs` (350), `syncjobs/core/types.rs`
  (446: Felder `project`, `keep`, `fixed` ≤ 12 Zeilen, sonst Typ in eigene Datei), `snapshot.rs` (372),
  `job_state_classify.rs` (331), `orchestration.rs` (392), `mobile/src/mobile/os/shared/domains/sync_attempt.rs` (363), `sync_merge_recovery.rs` (81), `engine/src/daemon/mod.rs` (464: nur Export), `cli/src/cli/hook_install.rs` (323), `cli/src/cli/hook.rs` (187), `cli/src/cli/mcp/call_mark.rs` (220), `cli/src/cli/hook_policy.rs` (271), `engine/src/share/core/fs_guard_backend.rs` (471: ≤ 15 Zeilen netto, Halter-Hilfen in `fs_guard_hold.rs`, neu; bleibt < 500), `engine/src/share/os/shared/fs_host_policy.rs` (378), `engine/src/share/core/fs_guard_io.rs` (42), `fs_guard_extensions.rs` (384), `fs_guard_bulk.rs` (129), `transfer/src/bisync/os/shared/orchestration_plan.rs` (368), `backend_identity_migration.rs` (366), `gui/src/app/os/shared/sync_manual_run.rs` (484: Verzweigung ≤ 6 Zeilen, wie oben);
- `mobile/src/mobile/os/shared/domains/sync_run.rs` (499): zuerst `mirror`/`mirror_task` (`:385-496`) nach
  `sync_mirror.rs` (neu), Projektteil in `sync_run_project.rs` (neu);
- `gui/src/app/os/shared/sync_manual_run.rs` (484): Projektteil in `sync_manual_project.rs` (neu); hier nur
  Aufrufe (≤ 6 Zeilen);
- `engine/src/connect/core/location.rs` (469): Zerlegen und Schreiben von `project://` in `location_project.rs`
  (neu); hier nur Variante und Verteilerzweige;
- `gui/src/app/core/state.rs` (499) und `init.rs` (498): **Ausnahme mit Grund:** je eine Zeile (Feld
  `projects: ProjectsUi` bzw. dessen Vorgabewert); der Fensterzustand liegt in `projects_state.rs`; eine
  Zerlegung des zentralen Zustands ist ein eigener Umbau außerhalb dieses Batches. Beide Dateien bleiben ≤ 500
  Zeilen;
- `cli/src/cli/mod.rs` (549, bereits übergroß): **Ausnahme mit Grund:** nur `mod project_cli;`, eine
  Befehlsvariante und ein Verteilerzweig (≤ 4 Zeilen); Logik in `project_cli.rs`;
- `gui/src/app/core/frame_keyboard.rs` (480): unverändert (kein Tastenkürzel).
Jede neue Datei bleibt unter 500 Zeilen; Tor 2 prüft das mit `wc -l`.

| M | Ergebnis | Dateien | Abnahmesignal (in die eine Suite) |
|---|---|---|---|
| M1 | Kernmodell angeglichen: Regeln (C3-Liste, fest ausgeschlossene Host-Einstellungen, `**/src/**`-Ausnahme, Ebenen-Semantik mit Vorrang der Projektregeln), Schreibentscheidung mit Hinweis und Sperren nach C4 „Schreibregeln“, Zusammenführung mit `devices`/`differs` (C2), Ort mit `@this`/`@`-Ordner, Typen um Hauptgerät, Mitgliedsorte als Freigabe + Pfad, `WorkState` nach C4 „Arbeitszustände“ (`Submitting`, `Submitted`, `Conflicts { waiting_for_hub }`, kein `Starting`), Einfrierstände `confirmed`/`pending` (Hauptgerät) und `host_quiet`, Antworten `pending`/`confirmed` als Auskunft, Anfragenliste `requests` mit `id`, Signaturform (Kennung, Dateiart, Empfänger, kanonisches JSON), Anfragen, `Keep::{This, Other, Both}`, Sitzungen, Arbeitsordner-Prüfung ohne Verschachtelung (B4-13); verworfener Beitrittsweg entfernt (`JoinRequest`, `MEMBERS_DIR`) | `engine/src/project/core/types.rs`, `rules.rs`, `policy.rs`, `policy_tests.rs`, `merge.rs`, `locator.rs`, `signed.rs` (neu, mit Tests), `engine/src/project/mod.rs` (Exporte) | Tests: `native/src/bin/se.rs` nicht ausgeschlossen, `native/target` ausgeschlossen, `!tools/node_modules` und `!node_modules/pkg` wirken, Projektregel `src/gen/build/` schließt `src/gen/build` aus, `.claude/settings.json` bleibt auch mit `!.claude/settings.json` ausgeschlossen; Schreibentscheidung je Zustand inkl. Hinweisfall: Hauptgerät `Active` + Paar `pending` → gesperrt; Mitglied `Active` ohne `host_quiet` → gesperrt, mit `host_quiet` → erlaubt; `Submitting` → gesperrt; `Submitted` → wie ohne Auftrag; `start` in `Submitted` abgelehnt; `resolve` während `Active` abgelehnt; gleiche Dateien einmal, abweichende markiert; Ortsparser; signierte Bytefolge enthält Kennung, Dateiart und Empfänger und ist unabhängig von der Feldreihenfolge; Arbeitsordner `.` und `src` abgelehnt, `src` und `docs` angenommen, `src` und `SRC/x` unter Windows-Regel abgelehnt |
| M2 | Speicher und Cache angeglichen: Zufalls-Stage, Datendatei je Abruf, Plattform-Pfadvergleich, signierte Projektdateien mit Folgenummer (`seq = max(jetzt, letzte + 1)`), `member.json`, signiertes `project.json`, Antwortdatei des Hauptgeräts mit `answer`/`result`/`conflicts` (B4-08, N7-03 Nr. 3); `write_join_request`/`read_join_requests` entfernt | `engine/src/project/os/shared/store.rs`, `store_tests.rs`, `shared_files.rs`, `shared_files_tests.rs`, `cache.rs`, `signed_io.rs` (neu), `answers.rs` (neu, mit Tests), `member_state.rs` (neu, mit Tests), `engine/src/project/os/mod.rs`, `engine/src/project/os/windows.rs`, `engine/src/project/os/linux_os.rs` | Tests: Rundlauf aller Dateien; gefälschte Signatur, wiederholte Folgenummer und Datei einer Art am Ort einer anderen Art verworfen; Folgenummer nach Verlust des Geräteteils größer als die letzte; Cache-Wiederverwendung/Ablauf; zwei parallele Leser derselben Datei; neuer Abruf, während die alte Datendatei geöffnet ist, gelingt und die alte bleibt lesbar; `SRC\main.rs` unter Windows-Regel im Arbeitsordner `src`; Verknüpfung im Arbeitsordner, die aus ihm hinaus zeigt → Schreiben über sie abgelehnt; zwei Schreiber der Antwortdatei (Antwort und Ergebnis gleichzeitig) → keiner verliert seinen Teil; dieselbe Datei mit gleicher Folgenummer erneut gelesen → unverändert, keine Meldung; zwei Anfragen nacheinander vor dem Lesen durch das Hauptgerät → beide in `requests`, jede `id` genau einmal ausgeführt; `join` schreibt nach `member.json` eine frische Zustandsdatei mit größerer Folgenummer, eine alte mit `left: true` wird dadurch ersetzt; kleinere Folgenummer → verworfen und gemeldet; `member_state::read_fresh` unterscheidet `Valid`, `Missing { ever_valid }` und `Unreadable` (Zeitgrenze über ein blockierendes Test-Backend); fehlende oder ungültige Zustandsdatei von X → letzter gültiger Zustand gilt weiter; `add_member` setzt die Folgenummer aus `member.json` |
| M3 | Ort `project://` und Projektsicht; transparente Sicht je Befehl in CLI/MCP; Maskenschutz über den lokalen Pfad; Sicht anderer Mitglieder über eigene Direktkontakte; Ablehnung als Sync-Endpunkt/Laufwerk | `storage/src/vfs/core/scheme.rs` + U9-Zweige, `engine/src/connect/core/location.rs`, `location_project.rs` (neu), `engine/src/connect/core/local_endpoint.rs`, `engine/src/connect/os/shared/resolution.rs`, `engine/src/project/os/shared/backend.rs`, `backend_read.rs`, `view.rs` (neu), `cli/src/cli/target.rs`, `cli/src/cli/mcp/targets.rs`, `cli/src/cli/mcp/mask_layer_guard.rs` | Tests: Liste aus drei lokalen Ordnern als Geräte-Ersatz (Backend über `LocalBackend`) zeigt Vereinigung; ein Mitglied ohne Kontakt zu Y zeigt Y als „nicht verbunden“; Lesen einer nur entfernten Datei über den Cache; `@gerät`-Lesen; Schreiben landet im eigenen Ordner; `validate_sync_endpoints` lehnt `project://` ab; `se ls <lokaler Projektpfad> --json` enthält die entfernte Datei; `se grep` im Projektordner liest nur lokale Dateien; ein blockierendes Geräte-Backend wird nach 3 s als `unreachable` gemeldet; aktive Maskenliste: MCP `write <lokaler Projektpfad>/.claude/settings.json` abgelehnt wie ohne Projekt |
| M4 | Dienst: anlegen, beitreten, Mitglieder (nur Direktkontakte, Signaturen), Setups, Schutz verwalteter Setups, Aufräumen, Einfrier-Marken in der Paarsperre mit `pending`/`confirmed`, Projektsperre, `run_project_job`, Submit (Hauptgerät direkt, Mitglied per Anfrage, Sonderfälle), Sicherheitsstopps im Bericht, Resolve `this/other/both`, Wait, Auflösen, Takt- und Lauf-Faden, Lebenszeichen | `engine/src/project/os/shared/service.rs`, `members.rs`, `jobs.rs`, `freeze.rs`, `work.rs`, `submit.rs`, `resolve.rs`, `resolve_both.rs`, `cleanup.rs`, `tick.rs`, `run_lock.rs` (alle neu), `engine/src/project/mod.rs` (Entfernen von `#![allow(dead_code)]` und `#![allow(unused_imports)]`), `transfer/src/syncjobs/core/types.rs`, `transfer/src/syncjobs/os/shared/persistence_codec.rs`, `transfer/src/syncjobs/os/shared/persistence.rs` (`upsert`/`remove`-Prüfung, `save_managed`, `remove_managed`), `transfer/src/syncjobs/os/shared/job_state_classify.rs`, `transfer/src/bisync/os/shared/pair_lock.rs` (`acquire_for_reading`, `acquire_for_reading_wait`), `transfer/src/bisync/os/shared/preview.rs`, `recorded_paths.rs`, `merge_resume.rs` (lesende Nehmer), `transfer/src/bisync/os/shared/freeze_marks.rs` (neu), `transfer/src/bisync/os/shared/orchestration.rs` (`Outcome.frozen`, Zuordnung inkl. Identitätsmigration), `transfer/src/bisync/mod.rs` (Exporte), `engine/src/daemon/os/shared/job.rs` (`run_for` verzweigt vor `:31` in `run_from_daemon`), `run_loop.rs` (`host_gate::announce` nach `ShareHost::new` `:88` und mit dem Herzschlag), `job_tests.rs` (ausgelagert), `job_project.rs` (neu), `project_tick.rs` (neu), `run_loop.rs`, `run_loop_stop.rs`, `auto_update.rs`, `engine/src/project/os/shared/answers.rs` (aus M2), `engine/src/daemon/mod.rs` (Export `run_project_job`), `engine/src/project/os/shared/host_gate.rs` (neu), `engine/src/share/os/shared/fs_host_policy.rs` (`write` ruft `host_gate`, gibt den Halter zurück), `engine/src/share/core/fs_guard_backend.rs` (Halter an Operation bzw. Schreiber binden, ≤ 15 Zeilen; Hilfen in `fs_guard_hold.rs`, neu), `engine/src/share/core/fs_guard_io.rs` (Halter in `GuardedWriter`), `engine/src/share/core/fs_guard_extensions.rs` und `fs_guard_bulk.rs` (Aufrufe von `write` mit Halter), `engine/src/share/core/fs.rs` (Vorprüfungen verwerfen den Halter), `engine/src/share/os/shared/fs_host_destructive.rs` (Schutzgang), `engine/src/share/core/server_stage_ranges.rs` (Tor je Block, B7-02 (b)), `engine/src/share/core/wire.rs` (`FsErrorKind::Frozen`), `engine/src/share/core/fs_error.rs` und die Client-Wandlung in `engine/src/share/core/peer_request.rs` (B7-04), `engine/src/share/core/fs_guard_gate_task_tests.rs` (neu, Host-Fälle über `GuardedBackend` und `CopyPastePeerFixture`, N7-02), `transfer/src/bisync/os/shared/orchestration_plan.rs` und `backend_identity_migration.rs` (`PairHeld`), `gui/src/app/os/shared/sync_manual_run.rs` (lesende Liste `:68`, Verzweigung), `sync_manual_project.rs` (neu), `mobile/src/mobile/os/shared/domains/sync_merge_recovery.rs` (lesende Liste `:37`), `mobile/src/mobile/os/shared/domains/sync_run.rs`, `sync_attempt.rs` (Verzweigung für Projekt-Setups vor dem Kennzeichen `:31`, ≤ 6 Zeilen), `sync_mirror.rs` (ausgelagert), `sync_run_project.rs` (neu) | Tests mit lokalen Ordnern als Hauptgerät/Mitglieder (Ort `file`, Signaturschlüssel aus Testidentitäten): Setups entstehen je Arbeitsordner; Kennung der Marke aus dem Projektmodul gleich der Kennung des Laufs; Mitglied eingefroren → Lauf endet mit `Outcome.frozen`, `classify_run` ergibt `Cancelled` mit Status „eingefroren“, `PairLock::acquire` liefert `FrozenPair`, `acquire_wait` kehrt sofort zurück; Marke über einen Testeinhängepunkt zwischen `try_lock` und Prüfung gesetzt → der Lauf schreibt nicht; `start` auf X während eines laufenden Paarlaufs → Antwort des Hauptgeräts `pending` mit „Paarsperre belegt“; `host_quiet`, sobald der offene Schreiber schließt; danach ist Schreiben auf X erlaubt, und Schreibanfragen des Laufs werden abgelehnt (N7-03 Nr. 1); `start` auf X ohne Antwort des Hauptgeräts → `host_quiet`, Schreiben erlaubt, `StartReport` mit Antwort „ausstehend“ und Neu-Lesen-Hinweis; Submit überträgt; beidseitige Änderung → Konflikt mit Signaturen; zusammengeführte Fassung lokal geschrieben → `resolve this` gelingt; `resolve other`; `resolve both` mit beidseitig vorhandener Datei legt die Konfliktkopie an; `resolve both` über 16 MiB → Ablehnung „Datei zu groß“; geänderte verlierende Seite → Ablehnung; Fall B-01: Änderung auf X übertragen, danach Änderung und Löschung auf dem Hauptgerät, erneuter Lauf → kein Konflikt, keine Wiederherstellung; Abgabe von X bei aktivem Auftrag des Hauptgeräts → „Hauptgerät arbeitet“, X `Submitted`, nach Abgabe des Hauptgeräts übertragen; Konflikt aus einem Hintergrundlauf erscheint auf X als `Conflicts`; Abgabe mit Löschung über der Grenze → Stopp im Bericht, nach `confirm_block` übertragen; pausierter Dienst führt keine Abgabeanfrage aus; Takt-Lauf und Hintergrundlauf desselben Jobs → einer „besetzt“, Kennzeichen des anderen unverändert; zwei Projekt-Setups laufen nacheinander; Takt entfernt abgelaufenen Cache-Eintrag ohne lesenden Prozess; `add_member` mit abweichender Geräte-ID abgelehnt; gefälschte Abgabeanfrage (falscher Schlüssel) verworfen; zweiter Direktkontakt mit Schreibrecht → Warnung mit Namen; Raumgerät abgelehnt; Codec-Rundlauf `project`/`keep`; `upsert` (Bearbeiten, Ein/Aus) und `remove` verwalteter Setups abgelehnt, verwaistes Setup speicher- und entfernbar, gewöhnliche unverändert; verwaltetes Setup läuft weiter im Hintergrund und über Desktop „Jetzt“; `cleanup` entfernt verwaiste Setups und Marken ohne Grund; Dienst läuft nicht → Meldung in `status`; Lebenszeichen älter als 3 min → Meldung; Auflösen entfernt Setups und Mitglieder löschen ihren Geräteteil; Konfliktlösung auf markiertem Paar → Text „Eingefroren: …“; Runden 4 bis 6: X `Active`, Hauptgerät ohne Dienst → X schreibt; Konfliktlösung, Zusammenführung, Versionswiederherstellung, „Datei synchronisieren“, Nutzer-Setup mit denselben Wurzeln und se `write` über `share://` vom Hauptgerät in den Arbeitsordner von X → Ablehnung durch den Host von X, Dateien unverändert, Lesen über `share://` möglich; Schreiber vor `start` geöffnet → `host_quiet` erst nach seinem Schließen, danach jede neue Schreibanfrage abgelehnt; frischer Herzschlag ohne frische `host-gate.json` → `start` abgelehnt; Schreiben anderer Geräte außerhalb der Arbeitsordner und in Projekte ohne Auftrag unverändert; nach einem Takt-Durchgang des Hauptgeräts Marke `member-<X>` gesetzt (`status` liest keine Mitgliedszustände über Share, N7-03 Nr. 2), danach dieselben Wege auf dem Hauptgerät → „Eingefroren: …“ ohne Schreibversuch; Zustand mit Folgenummer n gespeichert, Marke fehlt → nächste Lesung mit n setzt sie; `AlreadyExists` beim Setzen → gesetzt; Kennungswechsel eines bestätigten Hauptgerät-Paars → `pending` bis zur Bestätigung unter der neuen Kennung; lesender Halter bei bestätigtem Paar → bleibt `confirmed`; fremd gelöschte Zustandsdatei von X → X schreibt sie neu, danach wieder Lauf; `leave`, erneuter `join` und `add_member` → Lauf; `submit` und sofort `start` auf X → `start` abgelehnt, Abgabe ausgeführt; Zustand „nicht lesbar“ → Status einmal, keine Protokollzeile je Versuch, Gerät 30 s nicht erneut gelesen; Desktop- und Android-Lauf eines Projekt-Setups → genau ein Kennzeichen (`Heartbeat::Own`), nach 200 s weiter laufend; Prüflauf (`Verify`) eines Projekt-Setups im Dienst schreibt `last_verify`; `PairReadLock` und `PairProbe` haben keine Umwandlung in `PairLock`, und alle schreibenden Funktionen nehmen `&PairLock` (Prüfung in Tor 2 per `rg`, kein neuer Kompiliertest, keine neue Abhängigkeit); Desktop-Lauf ohne Dienst, nach dem X einfriert → Lauf endet nicht `Failed`, danach `confirmed`; Zustand von X läuft in die Zeitgrenze, Freigabe erreichbar → kein Lauf, Ordner von X unverändert, Ergebnis „nicht lesbar“; Zustandsdatei von X fehlt und war nie gültig → Lauf; Takt-Lesung mit kleinerer Folgenummer entfernt keine Marke `member-<X>`; `start` und `submit` auf X binnen 10 s → übertragen; Marke `hub` jünger als 60 s bleibt beim Takt-Abgleich; Kennungswechsel bei `Active` → Marke `hub` umgezogen, `run_project_job` startet bei eigenem `Active` keinen Lauf; Uhr von X 5 min vor → Lebenszeichen gilt weiter als frisch; Store-Sperre länger als 5 s gehalten → `project_guard` antwortet „Projektzustand gerade belegt“; `submit` setzt `Submitting` vor dem Entfernen der Marken; `status` ohne Dienst bestätigt ein `pending`-Paar, sobald die Paarsperre frei ist; eingefrorenes Paar mit dauerndem Änderungsauslöser → kein Laufkennzeichen, keine Protokollzeile, ein Statuswechsel; Vorschau-Planung und Listen offener Zusammenführungen (Desktop, Android) auf eingefrorenem Paar gelingen; `resolve` von X während eines Auftrags des Hauptgeräts → „Hauptgerät arbeitet“, `waiting_for_hub`; `resolve both` nach dem ersten Schreiben abgebrochen → `status` und `SubmitReport` nennen „unterbrochene Zusammenführung (beide behalten)“, erneutes `resolve both` schließt mit den gespeicherten Eingaben ab, Pfad danach wieder im Abgleich; laufender Projekt-Lauf → `Activity.project_runs` wahr; Beenden des Dienstes verbindet beide Projekt-Fäden; `submit` und `resolve` warten bis 600 s auf eine kurz gehaltene Paarsperre statt „besetzt“; bestätigter Sicherheitsstopp wird im Projektlauf verbraucht; Lauf-Faden-Lauf länger als 180 s gilt weiter als laufend (`Heartbeat::Own`); Hintergrundlauf eines Projekt-Setups nutzt das `started` des Aufsehers; eigene Schreibvorgänge eines Projektlaufs im Dienst lösen keinen Folgelauf aus |
| M5 | `KeepRules { keep, fixed }` im Walk und im Echtzeit-Filter, Host-Muster-Regel, `JobIgnore.keep`/`fixed` an allen sieben Stellen, `masks::host_setting_tails()` | `transfer/src/bisync/core/keep.rs` (neu), `transfer/src/bisync/os/shared/snapshot.rs`, `transfer/src/syncjobs/core/validation.rs`, U15-Stellen (`gui/src/app/core/preview_core.rs:32`, `gui/src/app/os/shared/sync_manual_run.rs:287`, `cli/src/cli/sync_jobs/compare.rs:21`, `engine/src/daemon/os/shared/job.rs:186`, `:443`, `mobile/src/mobile/os/shared/domains/sync_run.rs:263`), `WalkFilter`-Literale (`transfer/src/bisync/os/shared/snapshot.rs:43`, `engine/src/daemon/os/shared/job.rs:192`, `gui/src/app/core/sync_core.rs:225`, `engine/src/gdrive/core/sync_conflict_task_fixture.rs:193`, `engine/src/share/core/hash_walk_wire.rs:119`, Testliterale), `engine/src/daemon/os/shared/job_triggers.rs:17-38` (Echtzeit-Filter), `engine/src/masks/os/shared/guarded.rs` und `engine/src/masks/mod.rs` (Export `host_setting_tails`) | Tests: Walk lässt `node_modules` aus und nimmt `node_modules/pkg` bei `!node_modules/pkg` auf; Host-Muster ohne `node_modules` bei solcher Regel und nie mit `target`/`build`/`bin`/`obj`/`dist`; `.claude/settings.json` im Arbeitsordner wird nicht übertragen, auch mit `!.claude/settings.json`; Echtzeit-Filter: Änderung in `node_modules/pkg` bei `!node_modules/pkg` löst aus, in `node_modules/other` nicht, in `.claude/settings.json` nie; `fixed`-Muster stehen auch in `ignore` (Codec-Rundlauf); bisherige Walk- und Auslöser-Tests unverändert |
| M6 | MCP: Werkzeug `project` (mit Anleitung in der Werkzeugbeschreibung), `project_guard` an U5-Stellen mit Hinweis und `pending`-Sperre, Katalog, Plugin-Skill | `cli/src/cli/mcp/project_tool.rs`, `project_tool_args.rs`, `project_guard.rs` (neu), `cli/src/cli/mcp/file_tools.rs`, `file_write.rs`, `patch_tool.rs`, `replace_tool.rs`, `replace_tool_journal.rs`, `transfer_tools.rs`, `cli/src/cli/mcp/catalog.rs` (`tools()` `:88`; `INSTRUCTIONS` `:17` unverändert), `cli/src/cli/plugin/assets/SKILL.md` | Tests: `tools/list` enthält `project` mit Schema (Feld `project` Pflicht außer `list`/`create`/`join`/`cleanup`); Werkzeugbeschreibung nennt `start`, `submit`, `resolve`, `wait` und Sicherheitsstopps; bestehende Längentests von `INSTRUCTIONS` grün; Schreiben außerhalb der Arbeitsordner bei aktivem Auftrag abgelehnt; Schreiben ohne Auftrag ausgeführt mit Hinweis; `copy` aus Arbeitsordner erlaubt; ohne Projekte unverändert |
| M7 | Hooks: Ablauf Stop → PostToolUse (Job/Projekt) → PreToolUse-Projektprüfung vor der Maskensperre; Projektteil scheitert nie; beteiligte Sitzungen inkl. se-Schreibwerkzeuge; Installation/Deinstallation Claude und Codex, auch verwaltet | `cli/src/cli/hook.rs`, `cli/src/cli/hook_project.rs` (neu), `cli/src/cli/mcp/call_mark.rs` (Lesen der Kennung `claudecode/toolUseId` für `project_guard` wiederverwenden), `cli/src/cli/hook_install.rs` (Matcher der synchronen PostToolUse-Gruppe mit se-Schreibwerkzeugen), `cli/src/cli/hook_install.rs` (`codex_trust_hash`/`codex_state_key` mit Ereignis und Matcher), `cli/src/cli/hook_managed.rs`, `cli/src/cli/hook_policy.rs` (Erkennung des se-Werkzeugs `project` und der se-Schreibwerkzeuge), `cli/src/cli/plugin/codex_hooks.rs` | Tests: Stop einer beteiligten Sitzung bei aktivem Auftrag → `decision:block`; Stop einer nicht beteiligten Sitzung im Projektordner → keine Ausgabe (Claude) bzw. `{}` (Codex); `SubagentStop`-Eingabe → keine Ausgabe; Beteiligung durch PreToolUse `project start`, durch `Write`/`MultiEdit` in einen Arbeitsordner und durch se `write` in einen Arbeitsordner (Claude: `project_guard` legt `calls/<tool_use_id>.json` an, PostToolUse mit einer Testeingabe nach dem Doku-Beispiel – `session_id`, `hook_event_name`, `tool_name`, `tool_input`, `tool_response`, `tool_use_id` – vermerkt die Sitzung, auch bei relativem Pfad); Codex: se `write` mit relativem Pfad macht keine Sitzung beteiligt, mit absolutem Pfad oder `project://` schon; Stop im Zustand `Submitted` → frei; nach `wait` dieser Sitzung einmal frei; nach 8 Blockaden frei; unlesbarer Projektzustand → Werkzeug erlaubt, Stop erlaubt; PostToolUse `Write` im Arbeitsordner ohne Auftrag → `decision:block` mit „Änderung ausgeführt.“; PostToolUse se `shell` → bisheriger Job-Weg; PreToolUse `Write` außerhalb der Arbeitsordner bei aktivem Auftrag und ausgeschalteter Maskensperre → Ablehnung; ohne Projekt keine Ausgabe; Claude-Hooks enthalten `Stop` und die synchrone PostToolUse-Gruppe; Codex `[[hooks.Stop]]` (ohne Matcher) und `[[hooks.PostToolUse]]` mit Hash nach der Codex-Formel (Feldfolge wie `hook_hash`) und Schlüssel `…:stop:<i>:0` bzw. `…:post_tool_use:<i>:0`; verwaltete Installation enthält die neuen Gruppen; Deinstallation entfernt alle |
| M8 | CLI `se project …` | `cli/src/cli/project_cli.rs`, `project_cli_output.rs` (neu), `cli/src/cli/mod.rs` (Ausnahme, ≤ 4 Zeilen) | Tests: `se project --help` listet die Unterbefehle; `create`/`status --json` Rundlauf in temporärem App-Datenordner |
| M9 | Desktop-Fenster „Projekte“ | `gui/src/app/core/projects_ui.rs`, `projects_ui_detail.rs`, `projects_state.rs` (neu), `gui/src/app/core/state.rs`, `init.rs` (Ausnahme, je 1 Zeile), `frame_layout.rs`, `menus_sync.rs` | `cargo check` beider Ziele; Test der Zustandslogik (Aktionsfreigabe je Rolle/Zustand) |
| M10 | Android-Seite „Projekte“, Domäne `project.*`, Ereignis `projects` | `mobile/src/mobile/os/shared/domains/project.rs` (neu), `mobile/src/mobile/os/shared/domains/mod.rs`, `android/app/src/main/java/app/smartexplorer/android/api/ProjectApi.kt` (neu), `android/app/src/main/java/app/smartexplorer/android/ui/sync/ProjectsScreen.kt` (neu), `android/app/src/main/java/app/smartexplorer/android/ui/sync/ProjectsViewModel.kt` (neu), `android/app/src/main/java/app/smartexplorer/android/ui/sync/SyncViewModel.kt` (`SyncPage.Projects`), `android/app/src/main/java/app/smartexplorer/android/ui/sync/SyncScreen.kt` | Rust-Test der Domäne (`project.list`/`project.status` Rundlauf, Ereignis bei `start`); Kotlin-Kompilierung in der Suite |
| M11 | Doku, Testregister, Suite, Graph | `docs/oberflaechen/project-sync.md` (neu), `docs/oberflaechen/INDEX.md`, `docs/ARCHITEKTUR.md`, `docs/TODO.md`, `docs/tests/register.tsv`, Suite-Einstieg `native/test-project-sync-task.py` (neu, Jobs `gate`, `functional`, `android`) mit `.github/workflows/project-sync-task.yml` (neu, Zeitgrenze je Job ≥ 30 min, Muster `sync-abgleich-task.yml`), `graphify-out/` (Vollauffrischung nach `AGENTS.md`) | Register vollständig (`native/test-register.py`); Doku nennt alle Grenzen aus C1–C9 |
| M12 | `cargo check` Linux + `x86_64-pc-windows-gnu` lokal (Ausnahme AGENTS.md); Commit, Push, eine Remote-Suite, Behebungen, Tor 2, ein Release | CI | Suite grün; Tor 2 ohne P0/P1 (inkl. `wc -l` aller geänderten Rust-Dateien); Release mit allen Assets |
