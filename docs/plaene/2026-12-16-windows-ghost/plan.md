# Windows-Ghost · 16.12.2026

## A · T1 Feature, Nutzerwortlaut
> setze nach dem vier augenprinzip eine funktionelle ghost ansicht auf windows um. nutze neon xhigh als partner, nutze die linux implementation als funktionsumfangsvorgabe.
>
> volge dabei oc der arbeitsweise für 4 augen

Eine Auslieferung. Windows-Werkzeuge sollen an einem echten privaten Dateibaum
arbeiten, ohne beim Lesen eine Kopie anzulegen. Linux, normale Arbeitskopien
und explizite Übergabe erhalten. Offen aus dem Prompt: Plattformadapter,
Prozessgrenze, Veröffentlichungsrechte; technisch im Projekt zu entscheiden.

## B · Stufe 1, Bestand und Schnitt (de34f1b6)
E = native/crates/engine/src/project/os, G = E/ghost, C = native/crates/cli/src/cli.
Suchschnitt: rg -n 'ghost|view_ghost|view-run' native/crates/{engine/src/project,cli/src/cli}.
* U1 E/mod.rs:13–17, ghost_stub.rs:11–20: Windows scheitert vor dem Mount.
  G/mod.rs:155–330, state.rs:130–310: Git-Basis, Live-Pakete, Scratch,
  SQLite-Delta, Freeze und Diff sind wiederverwendbar, FUSE und errno nicht.
* U2 E/shared/agent.rs:174–222, C/mcp/shell_tool.rs:197–216,
  C/project_ghost.rs:18–56, G/launch.rs:265–338: beide Starts über View::command,
  nicht unter der normalen Host-Shell ausführen. E/shared/agent_plan.rs:135–170,
  agent_apply.rs:110–190: dieselben geprüften Handles, Konflikte, Backups,
  Journal und erneute Zielprüfung vor jeder Mutation.
* U3 native/crates/engine/src/mount/os/windows/{dokany_abi.rs:1–55,runtime.rs:150–250}
  stellt den dynamischen Dokany-2.3.1-Zugang bereit. Nur ABI und Lebensdauer
  übernehmen, kein Laufwerkscache und kein Rückschreiben an eine Remote-Quelle.

## C · Entscheidung und zweite Recherche (Abruf 16.12.2026)
[Dokany 2.3.1](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/dokan/dokan.h):
CreateFileSystem mit gepinnten Options, Operations und Kontext bis Close;
Create/Read/Write/GetInfo/Find, Move, Delete-Prüfung vor Cleanup, Handle bis
Close, Flush, SetEndOfFile, Status als NTSTATUS. Treiber laut native/dokany-runtime.nsh.
[ProjFS](https://learn.microsoft.com/windows/win32/projfs/cache-state) hydratisiert
Lesedaten auf Platte; Kopien und Hardlinks erfüllen die Isolation nicht. WSL
allein stellt keine native Windows-Sicht für se.exe und PowerShell bereit.
[BindLinks](https://learn.microsoft.com/windows/win32/api/bindlink/nf-bindlink-createbindlink)
sind global: keine Umleitung des Hosts. [AppContainer](https://learn.microsoft.com/windows/win32/secauthz/appcontainer-isolation)
mit eigener SID je Mount und ohne Netzwerkfähigkeiten, nur eigene Sicht freigeben.
[UpdateProcThreadAttribute](https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute):
SECURITY_CAPABILITIES, HANDLE_LIST für Standardstreams und JOB_LIST vor CreateProcessW,
EXTENDED_STARTUPINFO_PRESENT, keine Zwischenphase als Hostprozess;
[Job](https://learn.microsoft.com/windows/win32/procthread/job-objects) mit Kill-on-close.
Absolute Projektpfade an der Startgrenze in Argumenten und Umgebung auf Sicht
abbilden; kein Anspruch auf globale oder nachträgliche Umleitung intern
konstruierter Pfade. Kein Rückfall bei fehlendem Treiber oder Startrecht.
[Handle-Fakten](https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-getfileinformationbyhandleex):
FileIdInfo, FileBasicInfo (ChangeTime), keine Identität aus Pfad oder mtime allein.
[PeekNamedPipe](https://learn.microsoft.com/windows/win32/api/namedpipeapi/nf-namedpipeapi-peeknamedpipe)
für Git-stdout mit Abbruch und bisherigem Zeitlimit; Git for Windows im
Programminstallationsordner statt ausführbarer Datei aus dem Projekt.

## D · Stufe 2 · Abhängigkeiten, Schutzmatrix und Abnahme
1. M1 G/{basis,catalog,git,exclusions,packages,live,delta,state,namespace,nodes}.rs,
   G/windows/ und native/crates/engine/Cargo.toml: Plattformgrenzen für Handles,
   Git, Dateikennungen, SQL und Fehler; Linux-Katalogformat unverändert.
   Kein Zugriff über Quell-Reparse-Points. Paketziel nur innerhalb der virtuellen
   Sicht, bei Ersetzung keine neuen Daten an alte Handles. Test basis_delta:
   zwei Generationen, abweichende Bytes, spätes Lesen, Wiederaufnahme,
   keine privaten Lesekopien, Pakete und ignorierte Ausgaben.
2. M2 auf M1, G/{mod.rs,windows/}, E/mod.rs: privates Dokany-Laufwerk je
   Lease (eigene Seriennummer, Verzeichnis-ID und aktive Instanz prüfen),
   handlegebundene Dateioperationen, Freeze vor Übergabe, keine Rückwirkung
   alter Handles. Windows-Namen ohne ADS, Geräte, Namensalias oder doppelte
   Faltung. Bei Publikation Schreibschutz, Mehrfachlinks, Reparse, Zusatzströme,
   abweichende Rechte sperren; Originalidentität erneut prüfen. Tests
   lifecycle und publish: Anlegen, Suchen, Lesen, Schreiben, Kürzen, Umbenennen,
   Löschen, konkurrierende Schreiber, Status, Konflikt, Backup, Merge, Discard.
3. M3 auf M2, G/windows/, native/src/bin/se.rs, E/shared/agent.rs,
   C/mcp/{agent_tool,project_tool}.rs, C/plugin/assets/SKILL.md,
   docs/{AI_AGENT_PLUGIN,oberflaechen/project-sync}.md:
   isolierter Einzelstart mit Argumenten, cwd, privater Umgebung und Prozessbaum.
   Test tool_tree: absolute Eingabe, Kind, Abbruch, view-run, Host unverändert.
   Kein implizites Öffnen, keine Erhöhung, kein Ausweichen auf Kopie.
4. M4 auf M1–3: native/test-agent-views-task.py mit native/agent_ghost_windows.py
   und .github/workflows/agent-views-task.yml; Windows-MSI über Projektpin,
   temporäre Git-Repos, eigener App-Pfad. Linux-Fälle aus native/agent_ghost_cases.py
   und native/agent_ghost_fixes.py und bestehende Kopiefälle beibehalten.
   Ein Remote-Einstieg nach Tor 2 und Push; ein komplettes Release über release.yml.

Oberflächen laut docs/oberflaechen/project-sync.md:3–10: MCP project, Dateiwerkzeuge,
shell und CLI view-run; keine neue GUI-, Android-, Sync- oder Netzwerkaktion.
Kein neues Drahtformat, keine Migration von Index, Delta oder Linux-Sichten.
Schutzgrenzen: Projekt- und Kontoprüfung vor Start und Merge, keine Änderung
der Freigaben, keine Lockerung von VFS, Masken, Originalrechten oder Retry.

## Tor 1 · Schließstand nach Neon, Runde 1 (revisions)
Die folgenden UA konkretisieren M1–4. Die Testnamen sind Fälle der einzigen
Python-E2E-Suite, nicht redundante Rust-Tests. Kein neuer Rust-/Kotlin-Fall,
also keine neue Registerzeile; bei Änderung gilt docs/tests/register.tsv.

* B/UA-01 · test_windows_publish_rights_and_delete: in E/shared/agent_apply.rs
  vorheriges Ziel am offenen Handle aufnehmen und direkt vor Veröffentlichung
  erneut mit File-ID, ChangeTime, Besitzer und DACL vergleichen. Danach
  Originalhandle vor rename/remove schließen (Windows delete pending).
  Nur lokales NTFS/ReFS, eine Verknüpfung, kein Reparse/EFS/Offline/System,
  kein Datei-Schreibschutz, keine Zusatzstreams (FileStreamInfo), keine
  Zusatzrechte verlieren; Stufenrechte gegen Original prüfen, Pfad nennen.
* B/UA-02 · test_windows_names_case_and_rename: DOS-Laufwerk gegen
  kanonischen Pfad ohne erweiterten Präfix prüfen. C/mcp/agent_route.rs
  vergleicht den Root komponententreu ohne Beachtung der Großschreibung.
  Inode-Namen in Originalschreibweise, gefalteter Zugriff, gleiche Zuordnung
  für Tombstones und Regeln. Kollision, reine Umbenennung der Schreibweise,
  Geräte, ADS, Alias über Kurznamen und ungültige Zeichen ablehnen; exec=0.
* B/UA-03 · test_windows_packages_and_workspace_links: Junctions und Symlinks
  am Handle lesen, nur in virtuelle Segmente des Projektbaums übersetzen.
  Niemals Host-Link verfolgen. Auflösung in Dokany rein virtuell, keine
  Änderung über Paketalias, kein Folgen durch MCP; Austausch, Ergänzung,
  In-place-Änderung und Entfernung gegen offene Handles prüfen.
* B/UA-04 · test_windows_appcontainer_tool_tree_and_isolation:
  Current-session-Laufwerk, kein Reparse in views_work_root, kein neuer
  Ausnahmefall in protect_control.rs:94–155. VolumeSecurityDescriptor nur
  Benutzer und Lease-SID, niedrige Integritätsstufe. Vorabzugriff aufs Original
  ausschließen, keine Host-ACL ändern. Programme aus zugänglichen System- und
  Installationspfaden, kein Öffnen geschützter Nutzer-Toolchains: bei fehlendem
  Zugriff expliziter Fehler. Privates Profil aufräumen. Frischer Unicode-Env-Block,
  keine Nutzer-Env in Argumenten, nur duplizierte Standardhandles. Elternende
  und Abbruch beenden Kinder. Pfadgrenzen für command, argv, env, cwd beachten.
* B/UA-05 · test_windows_dokany_lifecycle_freeze_and_recovery: alle mutierenden
  Dispositionen, Daten-, Attribut-, Lösch- und Delete-on-Close-Rechte als
  Schreiber bis CloseFile einschließlich Mapping zählen. DeletePending in
  Cleanup, Fehler sperrt Publikation. Paging auf EOF begrenzen, Append unter
  Lock, Allokation nur kürzen, ACL unveränderlich, keine Extrastreams.
  Backend vor Volume schließen, keine fremden Laufwerke entfernen. Kein
  dauerhaftes Laufwerk nach Prozessende; neue Lease mit neuer Identität,
  versiegelte Daten bleiben versiegelt.
* B/UA-06 · test_windows_git_basis_reader_crash_and_ignores: System-Git,
  SYSTEMROOT, NUL, enger PATH, gehaltene Wurzel vor und nach Zugriff,
  ERROR_BROKEN_PIPE als EOF, Abbruch und 30 s; kein Respawn im Callback.
  Regelprüfung mit GIT_WORK_TREE auf aktuellem Laufwerk, Hostdrift sperrt.
* N-01–04/UA-07 · test_windows_protection_and_relay: Schutz, Katalog und
  Relaisprüfung (native/crates/engine/src/mcp_launcher/core/relay.rs:70–105,
  os/shared/relay.rs:33–44) auch Windows, Installer mit Größe und SHA-256 auf
  flüchtigem Windows-Runner, Graph-Vollrefresh, Adapter <500 Zeilen.
  CLI-Hilfe C/project_cli.rs:94 ergänzen. Keine lokale Suite oder Testmatrix.

Z-01: gemeinsamer Root-Vergleich (UA-02) betrifft auch Kopien; über bestehende
Kopiefälle absichern. Z-02: Dateigrößen nahe am Limit, separate Adapter (UA-07).
Z-03: Windows-Anteil Katalog/Relais in M4, keine unabhängige Release-Scheibe.

## Umsetzung für Tor 2

Tor 1, Runde 2: Neon xhigh hat den Stand 6f12acda ohne offene P0/P1
freigegeben. M1 00073eb1, M2 21200b15, M3 7f2595ae. Der gezielte
Server-Check von se für x86_64-pc-windows-gnu nach M3 endet mit Code 0
(Warnungen; kein Laufzeitnachweis). M4 ergänzt den Windows-Zweig in derselben
Suite um die sieben benannten Fälle aus UA-01 bis UA-07. Suchschnitt:
`rg 'def test_windows_' native/agent_ghost_windows.py`; geänderte Dateien:
`git diff --name-only 6f12acda..HEAD`. Ausführung erst nach Tor 2 auf CI.

* A-01 (M1): Git-Pipe und zusätzlicher Regelvergleich in G/git_poll.rs und
  G/git_check.rs getrennt, damit G/git.rs unter 500 Zeilen bleibt. Linux
  behält seinen offenen Deskriptor und poll; Windows prüft das gehaltene
  Projekt vor und nach den Git-Zugriffen. UA-06.
* A-02 (M2): Die Wurzel des privaten Laufwerks enthält einen zufälligen
  Lease-Ordner statt eines Mounts unter views_work_root. Die Prüfung umfasst
  aktive Instanz, private Seriennummer im Wurzelindex, Verzeichnis-ID und
  zufälligen Pfad. Keine Junction oder Ausnahme in der Schutzprüfung. UA-05/07.
* A-03 (M3, Profilverwaltung durch A-17 ersetzt): Der Helfer in se.exe
  leitet die SID direkt aus dem zufälligen Mountnamen ab, benutzt unter
  share/os/windows/exec_ghost.rs dieselbe Job- und Handle-Infrastruktur wie
  die Share-Kommandos und registriert kein Konto. Home und Temp liegen in
  einem frischen Unterordner der privaten .cache der Sicht. Keine Freigabe
  von Nutzer-Toolchains; System32, PowerShell, Git, nodejs, dotnet und Programme
  aus der Sicht. Keine nachträgliche globale Pfadumleitung (Abschnitt C).
  UA-04 prüft Kind, CLI, Abbruch, Umgebung und Zugriff aus einem Skript.
* A-04 (M4): Windows prüft den Relaisvertrag direkt mit Legacy- und
  GhostGuard-Markierung im echten MCP-Prozess. Der vorhandene SIGKILL- und
  Restart-Fall für das installierte Relais bleibt auf Linux, da seine
  Prozesssuche /proc voraussetzt. Windows prüft eigenen Laufwerksverlust
  und Wiederaufnahme nach hartem Prozessende separat. UA-05/07.

## Tor 2 · Befunde Runde 1 zu da76a630 und Korrekturen

* A-05 (P0-1, UA-07): Katalogtext auf 2038 UTF-8-Bytes gekürzt, Limit 2048.
* A-06 (P0-2, UA-01): Windows-Standardbesitzer des Erzeugertokens
  (TokenOwner) für Dateien statt Kontokennung. Volume-Zugriff weiter nur
  Benutzer und Lease. Besitzer, Gruppe und DACL müssen unverändert zur Stufe
  passen. Systemattribut und umgeleiteter Zielvorfahr zusätzlich geprüft (P2-3).
* A-07 (P0-3, UA-04): eigene äußere Anführungszeichen für cmd /S /C, damit
  ein zitiertes Programm am Anfang seinen Pfad behält. Test beginnt mit cmd-Pfad.
* A-08 (P0-4, UA-06): DOS-Startpfad an die Pipe binden, nach jedem Git-Befehl
  einschließlich check-ignore sowie vor und nach jedem Batch-Blob die
  Verzeichniskennung gegen den offenen Ursprung vergleichen.
* A-09 (P0-5, UA-05): widersprüchliche Verzeichnisoptionen vor create sperren,
  Löschbarkeit vor Delete-on-close prüfen, Öffnungen mit Erstellrecht, maximalem
  Zugriff und DELETE_CHILD bis zum Close als Schreiber zählen. Erneutes Cleanup
  eines bereits gelöschten Inodes ist folgenlos. Bei Buchstabenkollision den
  nächsten freien Kandidaten versuchen (P2-1).
* A-10 (P1-1, UA-02/06): feste Scratch-Tokens unabhängig von Großschreibung
  erkennen. Neue Regeldatei immer als .gitignore speichern, mehrdeutige Basis
  verweigern. Regeländerung über .GITIGNORE mit widersprechendem neuen Pfad
  im GIT_WORK_TREE der Sicht als Negativfall.
* A-11 (P1-2, UA-03): Paketverzeichnis bei fehlendem Namen und expliziter
  Auflistung auch bei gleicher Zeitkennung erneuern. Test ergänzt einen Ordner.
* A-12 (P1-3, UA-03/04): Komponentengrenzen ordinal prüfen, Endnamen erhalten,
  Paketziele in beiden Katalogphasen und bei der Aktualisierung gefaltet
  suchen, Verzeichnisangaben der tatsächlichen virtuellen Linkziele verwenden.
  Ein zwischenzeitlicher Windows-Check schlug mit E0618 in windows/host.rs
  fehl (lokaler bool gleicher Name wie Hilfsfunktion). Nach Umbenennung
  gezielter Check für se unter windows-gnu mit Exit 0; kein Funktionstest.
* A-13 (P1-4, UA-04/05): zusätzlich zum Jobstatus einen offenen Prozesshandle
  des Werkzeugkindes vor Abbruch und nach Jobabbruch bzw. Elternende prüfen.
  Kontroll- und Paketfälle ergänzt wie in A-10 und A-11.
* A-14 (P2-2): Windows-Home und Temp sind pro Start getrennt. Wie die
  Build-Caches bleiben sie absichtlich privat bis view_discard. Keine
  rekursive Löschung aus vom Werkzeug beeinflussbaren Pfaden im Helfer.

## Nachbesserungen nach Tor 2

* A-15 (UA-06, 16.12.2026): [Lauf 49751677558](https://github.com/b1ue-man/smart-explorer/actions/runs/49751677558)
  auf aa58e2ee: Linux erfolgreich, Windows-Setup vor der Suite mit Exit 1
  abgebrochen. Git 2.56.1.windows.2 ist installiert, aber der erwartete Pfad
  `Git\mingw64\bin\git.exe` fehlt. Laut [Versionshinweisen](https://github.com/git-for-windows/build-extra/blob/main/ReleaseNotes.md?plain=1)
  ist das x64-Programm nun unter `ucrt64` installiert. Ghost sucht dort vor
  `mingw64`, ausschließlich unter Program Files; Identitätsprüfung und
  eingeschränkte Umgebung bleiben unverändert. Die CI-Vorbereitung fragt
  nur den [stabilen Starter](https://gitforwindows.org/git-wrapper.html) ab.
  Für den abbruchfähigen Leser darf dieser Starter nicht dazwischenstehen.
  Bestätigung im selben Einstieg: `test_windows_git_basis_reader_crash_and_ignores`
  prüft den nativen Programmpfad des direkten Kindes, beendet den Leser,
  verlangt einen Lesefehler statt Neustart und öffnet die Sicht erneut.
* A-16 (UA-05/07, 16.12.2026): [Lauf 49757511640](https://github.com/b1ue-man/smart-explorer/actions/runs/49757511640)
  auf 68a046a4: Linux und Windows-Vorbereitung erfolgreich. Unter Windows
  meldet das erste geschützte `view_ghost` in `test_windows_protection_and_relay`
  nur „os error 2“. Die fehlschlagende Operation ist im Protokoll nicht
  erkennbar. Arbeitshypothese: Die reine DOS-Zuordnung reicht zum Auflösen
  der Wurzel per Handle nicht aus. Wie der Windows-Laufwerkshost verwendet
  Ghost nun den [Mount Manager mit CURRENT_SESSION](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/dokan/dokan.h#L89-L105).
  Die geschützte DACL bleibt bestehen. Ghost-Starts derselben App-Ablage
  serialisieren die Auswahl; belegte DOS-Namen werden nicht angefordert
  ([DokanEventStart](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/sys/event.c#L961-L998)).
  Nur den [bestätigten Buchstaben](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/dokan/dokan.c#L865-L883)
  verwenden und am Handle die Seriennummer und die ID der Lease-Wurzel
  mit den eigenen Vorgaben vergleichen. Keine Lockerung von `open_root`.
  Systemfehler bei Basisaufnahme, Delta und Mount nennen die Operation.
  Bestätigung im selben Test: den Pfad zwingend auflösen, Originalinhalt
  über die Sicht lesen und nach dem Schließen die Trennung nachweisen.
* A-17 (UA-04/05, 16.12.2026): [Lauf 49767661094](https://github.com/b1ue-man/smart-explorer/actions/runs/49767661094)
  auf 029bd6c8: Linux erfolgreich. Unter Windows bestanden
  `test_windows_protection_and_relay` (A-16),
  `test_windows_git_basis_reader_crash_and_ignores` (A-15),
  `test_windows_names_case_and_rename` und `test_windows_packages_and_workspace_links`.
  Danach scheiterte `CreateProcessW` für System32/cmd.exe mit Fehler 2.
  Arbeitshypothese: Für die zufällige Lease-SID fehlt das Windows-Profil.
  [Microsofts Startfolge](https://learn.microsoft.com/en-us/windows/win32/secauthz/implementing-an-appcontainer)
  sieht für einen neuen Namen `CreateAppContainerProfile` statt bloßer
  SID-Ableitung vor. Deshalb erzeugt ein separater se-Helfer erst beim
  ersten Werkzeugstart ein lokales Profil ohne Fähigkeiten. Nur bei S_OK
  gehört es ihm. Er vergleicht die SID mit der für die Volume-DACL und
  hält das Profil bis zum Ende der Pipe des Sichtprozesses. Dann folgt
  [DeleteAppContainerProfile](https://learn.microsoft.com/en-us/windows/win32/api/userenv/nf-userenv-deleteappcontainerprofile),
  mit begrenzten Wiederholungen bei Fehlern. Kein Rückgriff auf vorhandene
  Profile, keine manuelle Baum-Löschung. Die Schutzprüfung vor ResumeThread
  bleibt bestehen. `test_windows_appcontainer_tool_tree_and_isolation` prüft
  das Profil nach dem Start, nach Jobabbruch und nach view_close;
  `test_windows_dokany_lifecycle_freeze_and_recovery` prüft das Entfernen
  nach hartem Ende des MCP-Prozesses. Ein gleichzeitiger Ausfall des
  Profilhelfers und des Hosts kann ein verwaistes Windows-Profil hinterlassen.
* A-18 (UA-01/05, 16.12.2026): [Lauf 49776356305](https://github.com/b1ue-man/smart-explorer/actions/runs/49776356305)
  auf 44d5a56c bestätigte Linux sowie unter Windows den Werkzeugstart,
  Abbruch, Profilabbau, das Wiederöffnen und die Zustandswiederherstellung
  nach Prozessende (A-17). In `test_windows_publish_rights_and_delete`
  verweigerte der erste Merge den Schreibzugriff, aber die Prüfung auf
  `late` scheiterte. Die Antwort stand nicht im Log. Hypothese: Ein früher
  sortiertes Ziel wie `large` scheitert bereits an der Rechteprüfung.
  [CPython 3.12.10](https://github.com/python/cpython/blob/v3.12.10/Modules/posixmodule.c#L5024-L5040)
  erzeugt den temporären Elternordner mit geschützter DACL. Die Suite
  setzt nur am leeren Testprojekt vor der Dateianlage mit
  [icacls /reset](https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/icacls)
  die Standardvererbung. Sie prüft danach die geerbten Rechte auf den
  drei zu ersetzenden Dateien und vergleicht Besitzer, Gruppe und DACL
  mit dem Zustand nach erfolgreichem Merge. Vor dem ersten Merge muss
  `view_status` nach Resume genau die sieben erwarteten Pfadaktionen
  liefern. Schreibschutz, Systemattribut, Hardlink, Zusatzstream und
  geschützte DACL müssen jeweils Datei und Ablehnungsgrund nennen;
  bei Abweichung wird die MCP-Antwort protokolliert. Keine Änderung
  der Rechteprüfung im Produkt. Bestätigung über dieselbe Remote-Suite.
* A-19 (UA-04/05, 16.12.2026): [Lauf 49785019790](https://github.com/b1ue-man/smart-explorer/actions/runs/49785019790)
  auf 73dc46b6: Linux erfolgreich. In `test_windows_dokany_lifecycle_freeze_and_recovery`
  signalisierte der Windows-MCP-Prozess nach `kill` weder binnen 30 Sekunden
  noch beim anschließenden Aufräumen binnen 60 Sekunden sein Ende. A-18
  wurde nicht erreicht. [TerminateProcess](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-terminateprocess)
  wartet für den endgültigen Prozessabschluss auf ausstehende E/A.
  [Dokany 2.3.1](https://github.com/dokan-dev/dokany/blob/v2.3.1.1000/sys/cleanup.c#L141-L196)
  baut beim Schließen des Keepalive-Handles ab, kann davor aber Cleanup
  für Verzeichnisse an den Sichtprozess stellen. Hypothese: Schließt
  Windows zuerst die eigenen, bis dahin dauerhaft gehaltenen Handles der
  Sichtwurzel und ihres Vorfahren, fehlt der Dispatcher für diese Anfragen.
  G/windows/volume.rs und G/mod.rs binden daher das Windows-Backend nur
  für den Zugriff. Seriennummer, vollständige Wurzel-ID und laufende
  Instanz werden am selben Handle geprüft, das die Dateioperation trägt.
  G/windows/launch.rs übernimmt die geprüfte Wurzel für die Startvorbereitung.
  C/mcp/{agent_route,targets}.rs halten bei Windows-Ghost keine Kopie des
  Backends im Leerlauf. Linux und normale Arbeitskopien behalten die
  bisherige Bindung. Der genannte Test prüft nach MCP-Lesen die Freigabe
  des Ordners über [CreateFileW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew)
  ohne Lesefreigabe, dann unverändert das harte Prozessende mit aktivem
  Kind und nach Wiederaufnahme das Lesen über die neue Sicht sowie die
  Ablehnung des alten Pfads. Keine längeren Fristen, kein Abhängen nach
  Laufwerksbuchstabe. A-18 bleibt Teil desselben Bestätigungslaufs.
