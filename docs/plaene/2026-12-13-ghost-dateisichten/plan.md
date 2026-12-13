# Ghost-Dateisichten · nur Smart Explorer · 13.12.2026

**Ergebnisauftrag (13.12., Wortlaut)**

> ein wichtiger Punkt dass das viablenist ist ja, dass nur ghost Dateien für die geänderten erstellt werden, nicht alles drum herum. dat nur so btw
>
> ok, ich möchte dass du das umsetzt aber nicht voreilig. das ist ja nur ne fixer grober Plan soweit.
>
> nutze die workflowsnzur Planung, nutze dabei nur Astra 6.3 via codex auf xhigh und von agy carbon oder neon auf high und xhigh, je nach Aufgabe weil sie meine ich in unterschiedlichen Sachen besser waren.
>
> wenn du mit der Planung fertig bist setze normal um, Modellwahl bleibt die gleiche Begrenzung, aber leihe dier aus dem vier Augenprinzip das Vorgehen dass sichergestellt werden muss dass die Umsetzung zu keiner ungeplanten Regression führt. führe alles bis zum deploy fertig.
> du machst nur se btw

## Stufe 1: vom beobachteten Fehler zum Schnitt

Ein Liefergegenstand: die ausdrücklich gewählte lokale Ghost-Sicht im SE-MCP, mit
SE-Starter für den ganzen Werkzeugprozess, Weiterarbeit und kontrollierter Übergabe.
Kein automatisches Einschalten, kein Umbau eines Fremdprojekts. Referenzen Stand
9a617538, relativ zu E = native/crates/engine/src/project/os, C = native/crates/cli/src/cli.

* U1: E/shared/agent.rs:125–198, agent_tree.rs:172 ff. Die Arbeitskopie enthält
  jede zugelassene Datei, dazu kleine Basisdateien. Kein Git-Worktree, aber
  Kosten selbst ohne Schreiben. Stattdessen vorhandene Git-Objekte, gemeinsamer
  Zusatz für lokale Abweichungen und pro Sicht nur ein Verweis und ein Schreibdelta.
* U2: C/mcp/agent_route.rs:125 und shell_tool.rs:148. Cwd und Textprüfung biegen
  absolute Pfade (auch bei Kindprozessen) nicht um. Prozessbaum beim Start in
  privaten Mount-Namensraum setzen. Kein Erraten anhand von Befehlsnamen.
* U3: E/../core/rules.rs:36 und Praxisbericht. Ein npm-Workspace braucht die
  gemeinsam installierten Pakete und relative Links über die Teilprojekte hinweg.
  Paketdateien nur lesend, Links nur mit sicherem relativem Ziel in der Sicht;
  keine Kopien und keine Änderungen an den Project-Sync-Regeln.
* U4: E/shared/agent_plan.rs:108 und agent_apply.rs:100. Der bisherige Scan und
  Basistextordner setzen alle Dateien voraus. Für Ghost nur geänderte Pfade, nie
  Löschungen aus einem fehlgeschlagenen Scan. Besitzer/Gruppe und Zusatzrechte
  nicht durch den Ausführungsnutzer des Dienstes ersetzen.
* U5: Linux-Laufwerke in engine/src/mount/os/linux_os/fuse_*.rs stellen entfernte
  Daten bereit. Deren lokaler Lesecache und Zurückschreiben sind hier falsch.
  fuser 0.18 erneut verwenden, eigener lokaler Adapter, kein neuer Kernel-Treiber.

### Recherche und verworfene Wege (Primärquellen 13.12.2026)

[OverlayFS](https://docs.kernel.org/filesystems/overlayfs.html) über dem lebenden
Ordner scheidet aus: Änderungen am unteren Baum sind nicht zulässig und bereits
Schreiböffnen kann kopieren. Ein nachträglicher Watcher kann den alten Inhalt
nicht zurückholen. Keine Hardlinks auf veränderliche Projektdateien. Kein
vorhandenes Snapshot-Volume voraussetzen. [Git-Bäume](https://git-scm.com/docs/git-ls-tree)
und [Batch-Leser](https://git-scm.com/docs/git-cat-file) liefern unveränderliche
Objekte; Checkout-Bytes wegen [Attributen](https://git-scm.com/docs/gitattributes)
nicht blind mit Blob-Bytes gleichsetzen. Keine Hooks, Filter oder Netzwerkabrufe.
[Linux FUSE](https://docs.kernel.org/filesystems/fuse/fuse-io.html): gepufferter
Write-through, nicht Writeback-Cache oder Direct-I/O; mmap und ausführbare Dateien
beachten. [Mount-Namensräume](https://man7.org/linux/man-pages/man7/mount_namespaces.7.html)
mit [bubblewrap](https://manpages.debian.org/trixie/bubblewrap/bwrap.1.en.html),
kein privilegierter Dauerprozess. [npm-Workspaces](https://docs.npmjs.com/cli/v11/using-npm/workspaces/)
verknüpfen lokale Pakete. [rename](https://man7.org/linux/man-pages/man2/rename.2.html)
darf bestehende offene Handles nicht auf den neuen Inhalt umleiten.

## Stufe 2: Schnittstellen und Abnahme

Alle M-Fälle erst nach Integration zusammen über den bestehenden Einstieg
native/test-agent-views-task.py in .github/workflows/agent-views-task.yml.
Nur kurzlebige Testdaten, eigener SE-Profilpfad und lokales Git ohne Remote.

1. **M1 Basis** – E/ghost/{basis,git,packages}.rs. Gültiges lokales Linux-Git-Root
   und fester Commit. Sichtbare reguläre Dateien samt Modus und Verzeichnisnamen:
   Überprüfung am Arbeitsstand unter Projektlock, Git-Objekt bei identischen
   Bytes, sonst nur abweichende zulässige Bytes in privatem, pro Projekt
   gemeinsamem inhaltsadressiertem Speicher. Ignorierte unversionierte Eingaben
   nicht einsammeln. Keine Git-Schreiboperationen; fehlende oder beschädigte
   Objekte, Submodule und Rennen führen nicht zum Rückgriff auf das Original.
   Geteiltes Manifest mit Prüfsumme, keine persistente Vollinventur pro Agent.
   RAM-Metadaten und Plattenverbrauch getrennt betrachten. Pakete inventarisieren,
   Identität beim Lesen prüfen, bei Wechsel verweigern. Keine neue Sicht von
   einem geänderten Versionszeiger ableiten, wenn die alte fortgesetzt wird.
   Abnahme late_read: A publiziert Änderung, Löschung und Neuanlage, B liest
   erstmals danach noch den alten Stand, C sieht die übernommenen Deltas.
2. **M2 Delta** – E/ghost/{state,delta,namespace}.rs auf M1. Stabile Inodes,
   Neuanlagen, Leeren, Schreibdaten, Ausführungsrechte, Umbenennung und
   Löschmarken. Atomare Zuordnung, persistente Wiederaufnahme. Kein Anlegen
   privater Quelldaten bei lookup, read, open(O_RDWR) oder unverändertem close.
   Private Build-Ergebnisse getrennt von abgabefähigen Änderungen. Abnahme
   delta_only: gesamter Lesevorgang, danach eine Änderung, Editor-Rename mit
   offenem Vorgänger, Wiederaufnahme und Rücknahme; kein Abbild aller Quellen.
3. **M3 Dateisicht** – E/ghost/{mod,fs,io}.rs, E/{mod,ghost_stub}.rs sowie
   E/shared/agent.rs. Auf M2, getrennte FUSE-Sitzung, lokale Benutzerbindung,
   private, leere Mountstelle; deren Identität und die des Mounts getrennt
   prüfen. Exklusive Lease bis Abbau. Bei Wiederaufnahme dieselbe Basis oder
   expliziter Fehler. Nie in eine Einhängestelle hinein rekursiv aufräumen.
   Abnahme lifecycle: Parallelöffnung verweigert, close/resume, Status nach
   Verlust, discard entfernt keine Projektdaten oder Sicherungen.
4. **M4 Übergabe** – E/shared/agent_{plan,apply,tree}.rs, E/linux_os.rs,
   E/ghost/mod.rs auf M3. Schreiber und laufende Jobs ausschließen, Status
   und Merge aus der Änderungsmenge, Dreiervergleich, Tokens und gesicherte
   Veröffentlichung wiederverwenden. Vor Schreibbeginn Zielrechte prüfen,
   unvertretbare Metadaten ablehnen. Nach Erfolg versiegeln. Keine Zusage
   atomarer Mehrdatei-Ersetzung oder Kontrolle unabhängiger Host-Schreiber.
   Abnahme handoff: parallele Textänderung automatisch, Überschneidung nur
   mit frischer Entscheidung; kein Schreiben bei Konflikt oder Schutzfehler.
5. **M5 Zugang** – C/mcp/{agent_tool,agent_route,project_tool,project_tool_args,
   shell_tool}.rs, C/project_cli.rs und E/ghost/launch.rs. Auf M3/M4:
   project view_ghost (getrennt von view_open für eine Kopie).
   Bindung gilt für alle SE-Dateiwerkzeuge der Sitzung. Shell und
   se project view-run PROJEKT SICHT-ID -- PROGRAMM ... für eine geschlossene
   Ghost-Sicht starten im eingeblendeten Originalpfad. Prozess und Kinder
   erhalten keinen Schreibpfad zum Projekt außerhalb der Sicht. Keine
   Umleitung beliebiger bereits laufender Dienste. Abnahme workspace:
   absichtlicher Typfehler nur in A (tsc über absoluten Pfad und Workspace-Link),
   Kindprozess, Paket-Schreibverbot, Rust mit lokaler Abhängigkeit.
6. **M6 Integration** – docs/AI_AGENT_PLUGIN.md, docs/oberflaechen/project-sync.md,
   Suite oben. Unabhängige Prüfung des integrierten Diffs und der Matrix
   vor CI; auf echte Befunde reagieren. Nur ein SE-Release über release.yml.

### Zerstörungsfreiheits-Matrix / Oberflächenabgleich

| Vertrag (docs/oberflaechen/INDEX.md) | unverändert / Grenze | Nachweis |
|---|---|---|
| CLI, MCP-Katalog und Schema | additive Option, kein neues MCP-Tool; alter Aufruf und alte Indexdatei bleiben Kopie; falscher Modus kein Fallback | scenario, lifecycle |
| Dateiziele, Masken, Sperren | keine Sicht außerhalb Projekt, keine .git/.se-project/Hostdaten oder Umleitung über Links; keine höhere Berechtigung | scenario, workspace |
| Merge | unverändertes Status-/Entscheidungsformat, Sicherung und Wiederholbarkeit; keine Paket-/Cache-Übernahme | handoff, late_read |
| Linux | ohne FUSE, Git oder Mount-Recht keine stille Vollkopie bzw. Originalshell | lifecycle, workspace |
| Windows/Android | keine neuen Abhängigkeiten, kein Linux-Code; Kopien unverändert, Ghost nicht unterstützt | Windows scenario, Plattformauswahl |
| Explorer/Sync, GUI, Share und Daemon | keine Änderung an Remote-Locators, Draht, DB, UI, IPC oder Sync-Scan | Diffgrenze, bestehender Project-Guard |

### Verbindliche Nachschärfung nach Plan A, C und unabhängiger Prüfung

Erstfassung nicht freigegeben. Diese Korrekturen haben Vorrang.

* U6 (M5): docs/AI_AGENT_PLUGIN.md:625–655, C/mcp/session.rs:62. Ein Relais
  kann eine neue Runtime ohne Slot starten. **Eigene Aktion view_ghost** zum
  Öffnen (ohne view_id) und Fortsetzen (mit view_id) statt ignorierbarem
  Parameter an view_open. Altes view_resume darf kein Ghost binden. Alte
  Runtime kann den neuen Index nicht als Kopie lesen. In
  engine/src/mcp_launcher/{mod,os/shared/{relay,launcher}}.rs: Unterstützung
  des Relais an Kind/Runtime weitergeben, Alt-Relais verweigern. Ab dem ersten
  view_ghost-Aufruf diese Verbindung bei Runtimeverlust beenden statt Replay
  ins Original, auch nach close. Andere Sitzungen wie bisher. Direkter
  se-mcp-Prozess: nach Verbindungsverlust neuer Verbindungsaufbau und explizite
  Wiederaufnahme; fremde Clients müssen die ID selbst verwahren.
* U7 (M3): [O_PATH](https://man7.org/linux/man-pages/man2/open.2.html)
  hält Referenzen auch ohne FUSE-open. Nicht nur Handles zählen.
  [fuser 0.18](https://docs.rs/fuser/0.18.0/src/fuser/session.rs.html):
  Owner, kein AutoUnmount. Eigener zufälliger Einhängepunkt pro Öffnung,
  mount_id verpflichtend. Bei Close Schreiber ausschließen, alle Callbacks
  von der Zustandsquelle trennen, dann aushängen und Entfernung verifizieren,
  keine Wiederverwendung des Pfades. Lease bis zur Stilllegung. Bei Fehler
  kein Erfolg, keine rekursive Löschung. Nach SIGKILL keine Wiederverwendung
  eines möglicherweise verwaisten Mounts. Status/Merge nur bei eingefrorenen
  Mutationen inklusive direkter Schreibhandles und mmap. Kein Sperrhalten
  beim Rücklesen durch den Mount. Nach Erfolg auch bei Resume versiegelt.
* U8 (M4): Nur Ghost prüft bekannte Schutzfehler für alle Pfade vorab.
  Snapshot behält die in scenario Zeile 202–225 geprüfte Teilübergabe.
  Ghost: Eltern und reguläre Dateien prüfen, Modus, UID/GID bei Ersatz erhalten
  oder verweigern; [ACL/xattrs](https://man7.org/linux/man-pages/man7/xattr.7.html),
  Mehrfachlinks und privilegierte Bits konservativ ablehnen. Neue Einträge
  dem Elternbesitzer zuordnen. Wiederprüfung vor Ersetzung; keine Abschwächung
  für fehlgeschlagene Sicherungen. Bei I/O-Ausfall bleibt Journal für Retry;
  früher übernommene Pfade nicht erneut überschreiben. Keine Quelldatei bei
  zugunsten des Projekts entschiedenem Zielkonflikt automatisch mitlöschen.
* M1/M2: Relative, begrenzte Paketlinks nur über die Linux-Tools; MCP folgt
  keinen Links. Paketdaten sind schreibgeschützte geteilte Eingaben, keine
  veränderliche Quellbasis; bei Austausch Fehler statt anderer Daten. Kein
  Versprechen gegen Aufräumen nicht mehr vorhandener Git-Objekte, dann Fehler.
  Reine Lese-/Öffnungsvorgänge, identisches Überschreiben, Modusänderung
  sowie veränderte und zurückgesetzte Daten getrennt messen. Kein dauerhafter
  zweiter Basistext je Agent. Bei Rename beide Enden gleicher Klasse prüfen.
  Einzige Ausnahme: die unten beschriebene Initialisierung eines privaten
  Cargo-Caches ohne Quellinhalt. Ausgelassene Links sind keine Löschaufträge.
* M5: Der absolute Originalpfad ist nur in der gestarteten Ghost-Shell
  zugelassen. Privates Home und Temp, schreibgeschützte Werkzeugpfade,
  keine Host-Wurzel, keine App-Daten. Start aus derselben aktiven MCP-Lease
  oder getrennt über CLI mit freier Lease. stdin, argv, Unter-cwd, Kind,
  Exitcode und Job-Abbruch beibehalten; keine erweiterte Shell-Berechtigung.
* M6: Linux-Fixture mit echter lokaler Git-Historie, FUSE, bwrap und
  TypeScript separat von scenario mit künstlichem .git. Keine ausgelassenen
  Pflichtfälle als Erfolg. Windows prüft auch Ablehnung des neuen Modus.
  Kein zu einer anderen Sicht gehörender Prozess/Dateihandle als Beweis.
  Abweichungen zwischen Entwurf und Nachweis getrennt benennen.
* U6/M6, abschließende Prüfauflage: Persistenz als ghost.json, **nicht**
  index.json. Altes view_list ignoriert die Sicht statt mit einem unbekannten
  Index abzubrechen. RelayBook (engine/src/mcp_launcher/core/relay.rs)
  setzt die Sperre vor Weitergabe einschließlich Warteschlange dauerhaft.
  C/mcp/server.rs akzeptiert view_ghost nur als wörtliche Aktion vor und
  nach Maskenauflösung. In derselben Suite das Verhalten bei Abbruch mit
  wartendem Folgezugriff, altem Relais und normaler Neuverbindung abgrenzen.

### Tor 2 · Befunde am integrierten Stand und Abnahme der Korrekturen

| Grenze | Schutz und erwartetes Ergebnis in derselben Suite |
| --- | --- |
| M1/M2 Git-Ausschluss | Ausgeblendete Originale bleiben auch bei gleicher Neuanlage unsichtbar. Gemeinsame Regeln inkl. geschachtelter Ausnahme und info/exclude; ignorierte Ausgabe privat, aufgenommene Quelle weiterhin sichtbar. Keine Quelle per Rename ausblenden. Bei neuer Ausschlussregel im Projekt keine Übergabe des betroffenen neuen Pfades. |
| M2/M5 Cargo | [Cargo im Runner 1.100.1](https://github.com/rust-lang/cargo/blob/3acc79c0c841844675bc53a605922dbfc441e750/crates/cargo-util/src/paths.rs#L749-L815) legt einen Nachbarordner mit Cache-Markierung an und benennt ihn atomar um (geprüft 13.12.2026). Nur `target…` mit einzigem gültigem `CACHEDIR.TAG` in fehlendes privates `target` übernehmen. Beide Namen direkt in dieser Öffnung angelegt, ohne Basis- oder Verschiebebezug. Keine generelle Präfixregel. Gleiche Suite: echtes Offline-`cargo check`, fertiger Cache überlebt Wiederaufnahme ohne Quelländerung. Ungültige Markierung, weitere Datei, umbenannte Neuanlagen, Übergang nach Neuöffnung, verdeckte Quellverschiebung und Rückrichtung verweigern. |
| M2/M4 Umbenennung | Zielpflicht unabhängig von Speicherblöcken über Editor-Rename und Wiederaufnahme behalten. Verschwundenes bytegleiches Ziel (auch leer) erzeugt Konflikt, nicht bloß Quelllöschung. Ziel vor dem Löschen erneut vergleichen. |
| M4 Folgeentscheidung | Bei abgelehntem Ziel nur zugehörige Löschung bestätigen. Ghost-Status mit bereits getroffenen Entscheidungen paginieren, Token auch auf Folgeseite erreichbar, Vorschau schreibt nichts. |
| M4 Rechte | Zusätzlich zur Verzeichnisprüfung wirksames Schreibrecht am gehaltenen Original prüfen. Auch Modus 0460 verweigert dem Eigentümer die Änderung; kein früherer Schreibpfad ausgeführt. |
| M5 Aufrufgrenze | Beim Eintritt vor Masken und Runtime die Generation erfassen, unter der passenden Sperre prüfen. Nach einem oder zwei Wechseln beide Sperrarten ablehnen, frische Lesezugriffe bleiben parallel. |
| M3/M6 Lebensdauer | Geändertes Shared-Mapping ohne offenen Nutzer-FD sperrt Merge. Ein Relais bleibt nach Schließen einer Ghost-Sicht bis zum Verbindungsende an seine Runtime gebunden. |
| M1/M6 Bereichslesen | Große Quelle über dem kleinen RAM-Cache, Paketdaten über Seitenrand und EOF lesen. Der begrenzte Lesepuffer im RAM (8 MiB plus höchstens ein großes Quellobjekt pro Sicht, zusätzlich zu temporären Puffern und Inventar) ist kein privater Dateibaum. |
