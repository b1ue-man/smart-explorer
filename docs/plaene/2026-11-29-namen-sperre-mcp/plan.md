# Batch 2026-11-29: Namen ersetzen, pfadgenaue Sperre, se-Server beim Agentenstart

Stand 2026-11-29. Folgt auf Release v0.5.211 (Plan `docs/plaene/2026-11-28-ersetzen-masken-shell/plan.md`).

## A — Auftrag (Wortlaut des Nutzers)

- N1: „ich will dass auch ersetzungen von dateinamen und ordnernamen möglich sind. um die reihenvolge sinnvoll zu
  halten, dateiinhalt erst, speichern sicher stellen, neu laden, namen der ordner und dateien, speichern und neu laden
  zum prüfen.“
- S1: „auch wenn ein unterordner ist wird der lockdown angewendet. NUR auf filezugriffe IN den ordnern darf er
  angewendet werden.“ (dazu die Fehlermeldung des Hooks für `mcp__arbeitsweise__skill_message`)
- S2: „ich will keinen hook der nach bestimmten commands sucht, ich will sicheren file zugriffserkennung egal über
  welchen weg und command des agenten“
- S3: „die maske soll auch ordnerpfade sperren oder freigeben können. also entweder, standard freigegeben, sperrung
  per ordner (oder regex match) oder anders herum, standard gesperrt, freigabe via pfad (oder regex pfad match)“
- M1: „der se server ist nicht erreichbar für den agenten. der hat zu laufen wenn der agent startet.“
- M2: „se mcp gibt mir das, mehr nicht. TEST DEINEN SCHEISS MANN!“ (Ausgabe: „se mcp: one-time migration through
  installed se; …“)
- P1: „1. agy wird den server auch nutzen, 2. das sollte providerunabhängig funzen.“
- K1: „es muss einen weg geben wie er an die platzhalter namen kommen kann und diese für suchen nutzen kann. der
  scheint aktuell zu fehlen, shell befehle scheinen das aktuell nicht in beide richtungen richtig um zu wandeln oder er
  weiß nicht wie er den platzhalter eintippen muss dass es erkannt wird.“

- K2: „das hab ich nie gesagt dass er solche unverändert lassen soll. es kann ja auch sein dass er sie entfernen soll,
  anonymisieren. und scheinbar gibt es noch wege wie er an den inhalt der platzhalter kommt. also was sie sein sollen.“

- K3: „lücke erkannt, wenn, z.B. es nachvollziebar ist was wo sein sollte, also C://User und user ersetzt wird mit ner
  maske, ist dem agenten ja absolut klar was da stehen sollte und somit auch überall wo die selbe maske verwendet wird. ich
  habe hier also zwei konfliktierende probleme. der agent muss in der lage sein ne maske zu verwenden zum suchen,
  gleichzeitig darf er nicht wissen was da steht wenn er beim lesen ein wort maskiert bekommt, auch nicht durch
  herleitung. daher denke ich brauchen wir volgendes: es muss per wort sowie generell einstellbar sein ob die maske die er
  bekommt randomized ist. die wird dann beim lesen generiert, und nirgends gespeichert. standard ist das an. dennoch kann
  er eine liste an maskenworten bekommen und diese nutzen. die kann der nutzer weiterhin selbst setzen.“
- K4: „aso nicht zuordenbare sollen beim lesen generiert und nicht gespeichert werden. auch nicht im arbeitsspeicher, selbe
  datei selber read neu generierte maske“

## B — Bestand und Befund

### M1/M2: se-Server in der Claude-Desktop-App nicht erreichbar (belegt am 2026-11-29)

- Die Desktop-App startet ihr eigenes Claude Code (2.1.330, `--setting-sources=user,project,local`); Plugin und
  `.mcp.json` sind dieselben wie in der CLI (`claude mcp list` beider Programme: `plugin:smart-explorer:se` verbunden).
- Eine Sitzung um 17:31:14 UTC meldete für `plugin:smart-explorer:se` `CONNECTION_CLOSED` nach etwa 10 s. Claude Code
  merkt sich den Fehlschlag eines stdio-Plugin-Servers 15 Minuten lang (`~/.claude/mcp-needs-auth-cache.json`) und
  überspringt den Server in jeder neuen Sitzung („Skipping connection (recent failure cached; retries automatically
  in 15 min, or edit the plugin config to retry now)“, Text im Programm 2.1.332). Bei aktiver Sperre blieb dem Agenten
  dann kein Werkzeug.
- Ursache: Der Launcher wartete fest 10 s auf die Bestätigung der Laufzeit (`mcp_launcher/os/windows/spawn.rs`,
  Linux `linux_os/spawn.rs`: Lesetimeout 10 s) und beendete sie danach. Zur gleichen Zeit liefen viele Sitzungen
  und Agenten; Windows meldete um 18:34 Ortszeit einen Hänger der Claude-App.
- `se mcp` von Hand zeigt nach der Startzeile nichts weiter: der Server wartet auf JSON-RPC von stdin. Die Zeile
  „one-time migration …“ sagte das nicht.
- agy (Antigravity) startet `se-mcp-launcher.exe` über seinen Sprachserver und bleibt über Updates verbunden
  (Relay, Generation 23 beobachtet).

### S1–S3: Sperre

- Heute (`cli/src/cli/hook_policy.rs`): bei aktiver Sperre jedes native Datei-, Shell-, Notebook- und LSP-Werkzeug,
  jedes fremde MCP-Werkzeug außer erlaubten Servern und jedes unbekannte Werkzeug abgelehnt, unabhängig vom Pfad.
- Schutzpfade: `ListDoc.scopes` (`engine/src/masks/core/doc.rs`), nur Pfade, kein Modus, keine Regex. Der Hook kennt
  sie nicht (er liest nur `state.json` ohne Schlüssel: Generationen und `lockdown`).
- Agenten laufen mit den Rechten des Nutzers. Sicher unabhängig von Weg und Befehl (S2) und für jeden Anbieter (P1;
  agy hat keine Hooks) kann nur das Betriebssystem den Zugriff auf die Ordner verhindern. Entscheidung dazu: Teil D5
  (offen beim Nutzer, Frage vom 2026-11-29).

### N1: Ersetzen

- `storage/src/vfs/os/shared/content_replace.rs` (Ablauf), `content_replace_write.rs` (eine Datei: Stufe neben dem
  Ziel, `StageDurability::Now`, `promote_staged`), Journal `replace_journal*.rs`, Rückgängig
  `replace_journal_undo.rs`; Ersetzung `storage/src/agent_proto/os/shared/content_replace.rs` (`ReplaceProgram`).
- Oberflächen laut `docs/oberflaechen/dateisuche.md`: CLI `se replace`, MCP `replace`, Desktop-Dialog „In Dateien
  suchen“ / Ergebnis / Verlauf, Android `ContentSearchPage.kt` mit Brücke `search.content.replace.*`.

### K1: Platzhalter suchen (belegt am 2026-11-29)

- Ein Agent sollte alle Stellen der Einträge „ToRemove1“/„ToRemove2“ finden und suchte einzelne Platzhalter
  (`⟦ToRemove1-1.8⟧`, `⟦ToRemove2-2.10⟧`); jeder steht für genau einen gefundenen Wert oder eine Variante
  (`cli/src/cli/mcp/mask_layer.rs`: jeder Platzhalter wird zu seinem Wert, ein unbekannter lehnt den Aufruf ab).
  Andere Nummern blieben unerfasst; der Agent meldete: „Platzhaltervarianten außerhalb der sechs Muster … nicht
  erfasst. Die Maskenliste wurde nicht eingesehen“.
- `masks` `list` nennt Listen und Einträge ohne Werte, aber nicht die vergebenen Platzhalter; einen Platzhalter für
  „jeden Wert eines Eintrags“ gibt es nicht.

### K2: Rückschluss auf den Inhalt von Platzhaltern (belegt am 2026-11-29, Protokolle eines Agenten im Projekt des Nutzers)

- Eine unscharfe Variante maskierte ein Schlüsselwort an fester Stelle: `⟦…-1.10⟧ override void Dispose(bool
  disposing)`; dort steht im Standardmuster immer dasselbe Wort, also ist die Variante bekannt und der Wert ihr ähnlich.
  Ein Umsetzungsagent meldete die Zeile als „maskierten Modifikator“.
- Treffer mitten in Bezeichnern lassen den Rest des Bezeichners stehen (`Broken⟦…⟧eEventArgs.cs`,
  `I⟦…⟧ing⟦…⟧.cs`); die Bruchstücke ergeben den Wert.
- Server-Anleitung und Skill sagen „Use them unchanged in inputs“; der Nutzer will, dass der Agent Platzhalter auch
  entfernen oder ersetzen (anonymisieren) kann.

## C — Entscheidungen

- C1 (M1): Der Launcher wartet auf die Bestätigung, solange die Laufzeit lebt; ihr Ende meldet er wie bisher. Kein
  fester Zeitwert (Regel „keine willkürlichen Grenzen“); eine hängende Laufzeit beendet der Verbindungs-Timeout des
  Agenten-Hosts. Umgesetzt.
- C2 (M2): `se mcp` nennt den Launcher, sagt, dass der Server von Hand still auf einen Agenten wartet, und wie er
  endet. Umgesetzt.
- C3 (N1): Namen werden nach den Inhalten ersetzt, Kinder vor Eltern (tiefste Pfade zuerst), damit kein Pfad eines
  noch offenen Eintrags ungültig wird; jede Umbenennung über `Backend::rename_no_replace` (überschreibt nie), danach
  Prüfung durch erneutes Lesen (neuer Pfad vorhanden, alter weg). Referenz: PowerToys PowerRename (Optionen Dateien,
  Ordner, Unterordner; Konflikte werden übersprungen statt überschrieben).
- C4 (S3): Je Liste ein Modus: `freigegeben` (Standard, Regeln sperren) oder `gesperrt` (alles gesperrt, Regeln geben
  frei). Regeln sind Pfade (wie bisher, ganzer Unterbaum) oder reguläre Ausdrücke auf den Pfad.
- C5 (S1 vorläufig): Der Hook entscheidet nach den Pfaden der Werkzeugeingaben gegen die Regeln aus `state.json`;
  Werkzeuge ohne gesperrten Pfad laufen. Shell-Werkzeuge bleiben bei aktiver Sperre ganz gesperrt, bis D5 steht: eine
  Shell kann jede Datei öffnen, ohne sie im Befehl zu nennen, und eine Befehlssuche lehnt der Nutzer ab (S2).

## D — Arbeitsplan

### D1 Launcher und `se mcp` (erledigt)

`engine/src/mcp_launcher/os/windows/spawn.rs`, `linux_os/spawn.rs`, `os/shared/launcher.rs`.

### D2 Namen ersetzen (Kern, CLI, MCP, Desktop, Android)

Vertrag (Kern `storage`):

- `ReplaceRequest.targets: ReplaceTargets { content: bool, file_names: bool, folder_names: bool }`,
  `Default` = nur Inhalt (bestehende Aufrufer bleiben gleich).
- Reihenfolge eines Laufs: (1) Inhalt wie bisher; jede geschriebene Datei wird nach `promote_staged` neu gelesen und
  mit dem geschriebenen Inhalt verglichen; Abweichung: Grund `ReplaceSkip::VerifyFailed`, der Eintrag bleibt im
  Journal. (2) Namen: der Baum wird mit denselben Filtern wie die Suche gelesen (Unterordner, versteckte Ordner,
  Notepad++-Filter für Dateinamen, Ordnerpfad-Regex, Ignorierdateien), Dateien ohne Inhaltsprüfung (auch binär);
  der Wurzelordner selbst wird nie umbenannt. Neuer Name über `ReplaceProgram::rename(name)` (dieselbe Suche und
  Ersetzungssyntax wie im Inhalt, UTF-8, ohne Zeilen). (3) Umbenennen tiefste zuerst. (4) Prüfung: der Elternordner
  wird neu gelistet; der neue Name muss da sein, der alte weg.
- Neue Gründe in `ReplaceSkip`: `NameInvalid(String)` (leer, `.`/`..`, `/`, `\`, NUL, unter Windows-Zielen
  `<>:"|?*`, Steuerzeichen, endet mit Punkt oder Leerzeichen, reservierte Gerätenamen), `NameExists`,
  `NameCollision` (zwei Einträge desselben Ordners bekämen denselben Namen), `RenameUnsupported` (Backend ohne
  `rename_no_replace`), `RenameFailed(String)`, `VerifyFailed`.
- Neues Ereignis `ReplaceEvent::Renamed { rel_before, rel_after, folder: bool, replacements }` (bei `dry_run`: würde).
- `ReplaceSummary` zusätzlich `names_changed`.
- Journal: Umbenennungen werden je Lauf mit `rel_before`, `rel_after`, `folder` vermerkt, bevor sie geschehen
  (ausstehend → angewandt). Rückgängig macht zuerst die Umbenennungen in umgekehrter Reihenfolge rückgängig (nur wenn
  der neue Pfad noch da und der alte frei ist), dann die Inhalte.
- Nur mit `ReplaceSelection::All`; mit `Files`/`Hits` gilt nur der Inhalt.

Oberflächen: CLI `se replace --names files|folders|both` (Standard keine), `--json` mit `renamed`; MCP `replace`
Felder `file_names`, `folder_names`, Strom `renames`, Ergebnis `names_changed`; Desktop: zwei Schalter „Dateinamen“,
„Ordnernamen“ im Dialog, Vorschau und Ergebnis zeigen Umbenennungen; Android: dieselben Schalter, Brücke
`fileNames`/`folderNames`, Ergebniskarte zählt Umbenennungen.

### D3 Sperr- und Freigaberegeln der Maskenlisten (S3)

- `ListDoc.scope_mode: ScopeMode { Allow, Deny }` (`serde(default)` = `Allow`), `ListDoc.scope_patterns:
  Vec<String>` (Regex, `serde(default)`); `scopes` bleiben die Pfadregeln.
- Gesperrt ist ein Pfad, wenn eine aktive Liste ihn sperrt: `Allow`: eine Regel trifft ihn oder einen seiner
  Ordner; `Deny`: keine Regel trifft ihn oder einen seiner Ordner.
- Regex: `regex`-Kiste, geprüft gegen den absoluten Pfad jedes Ordners von der Wurzel bis zum Ziel und gegen das
  Ziel selbst, Trenner `/` (Windows `C:/…`), unter Windows ohne Unterschied von Groß/Klein.
- Sperre an: eine aktive Liste im Modus `Deny` oder mit einer Regel.
- `state.json` trägt die Regeln der aktiven Listen ohne Werte (`lists: [{mode, paths, patterns}]`) für den Hook.
- Rechte: stärkend (ohne Bestätigung) sind Regel hinzufügen in `Allow`, Wechsel `Allow`→`Deny`, Regel entfernen in
  `Deny`; schwächend (Systemdialog) das Gegenteil.
- Oberflächen: `se masks scope add|remove <Liste> <Ziel> [--regex]`, `se masks mode <Liste> allow|deny`; MCP
  `masks` `add_path` mit `regex`, `set_mode` (nur stärkend); Desktop-Seite „Maskenlisten“: Modus je Liste,
  Regeln mit Art Pfad/Regex.
- Verwaltete Claude-Einstellungen: `Read`/`Edit`-Ablehnungen nur für Pfadregeln im Modus `Allow` (Regex und `Deny`
  sind dort nicht ausdrückbar; der Hook entscheidet).

### D4 Hook nach Pfaden (S1 vorläufig, C5)

- Dateiwerkzeuge: Pfad aus den Feldern (`file_path`, `notebook_path`, `path`, Glob `pattern`), relativ zu `cwd`
  aufgelöst, Verknüpfungen aufgelöst, unter Windows ohne Groß/Klein; abgelehnt, wenn der Pfad gesperrt ist oder
  (Glob, Grep, LS) unter ihm ein gesperrter Ordner liegt. Codex `apply_patch`: Pfade aus den Kopfzeilen des Patches.
- Immer gesperrt bei aktiver Sperre: App-Daten von se (lesen und schreiben), Installationsordner von se (schreiben).
- Shell-Werkzeuge: gesperrt (C5). Fremde MCP-Werkzeuge und alle übrigen: erlaubt, außer ein Textargument ist ein
  gesperrter lokaler Pfad.
- Zustand unbekannt: wie bisher alles außer se gesperrt.

### D5 Sicherer Schutz durch das Betriebssystem (S2, P1)

Offen: Entscheidung des Nutzers zwischen eigenem lokalem Konto für Agenten und Sandbox je Betriebssystem
(Frage 2026-11-29). Bis dahin gilt D4.

### D7 Platzhalter erfahren und nach Einträgen suchen (K1)

- `masks` `list`: je Eintrag Bezeichnung und die bisher vergebenen Platzhalter (`⟦Bezeichnung-N⟧`, Zahl der
  Varianten), nie Werte.
- `⟦Bezeichnung⟧` ohne Nummer in `grep`, `search`, `replace` (Muster) steht für jeden Wert und jede Variante der
  Einträge mit dieser Bezeichnung: gesucht wird mit dem Abgleich der Maskierung (wörtlich, Regex, unscharf, alle
  Kodierungen), auch in Datei- und Ordnernamen; Treffer erscheinen maskiert. In anderen Eingaben bleibt ein
  Platzhalter ohne Nummer abgelehnt (er hat keinen einzelnen Wert).
- Server-Anleitung und Skill nennen Schreibweise (`⟦` U+27E6, `⟧` U+27E7), die Liste und die Suche nach Einträgen.

### D8 Kein Rückschluss aus der Umgebung eines Platzhalters (K2)

- Liegt ein Treffer in einem längeren Wort oder Bezeichner (Buchstaben, Ziffern, `_`), wird das ganze Wort
  maskiert; das Wort ist dann eine Variante des Werts (`⟦Bezeichnung-N.V⟧`) und wird beim Zurückführen genau so
  geschrieben.
- Eine unscharfe Variante, die nur durch die Toleranz trifft, gilt nicht, wenn sie ein gewöhnliches Wort ist, das
  keinen Wert der Liste enthält: Schlüsselwörter der gängigen Programmiersprachen und eine Wortliste je Sprache
  (Deutsch, Englisch), außer der Nutzer hat genau dieses Wort als Wert eingetragen.

### D9 Anleitung: Platzhalter behalten, entfernen oder ersetzen (K2)

- Server-Anleitung (`cli/src/cli/mcp/catalog.rs`) und Skill (`cli/src/cli/plugin/assets/SKILL.md`): ein Platzhalter
  steht für seinen Wert; wer ihn stehen lässt, schreibt den Wert, wer ihn löscht oder durch anderen Text ersetzt,
  entfernt oder anonymisiert den Wert; Schreibweise `⟦` U+27E6 und `⟧` U+27E7; die Liste der Platzhalter und die
  Suche nach Einträgen (D7).

### D10 Zufällige Platzhalter beim Lesen (K3)

- Einstellung je Eintrag (an, aus, wie allgemein) und allgemein (Vorgabe an). An: jede Fundstelle jeder Ausgabe bekommt
  einen frischen Platzhalter `⟦#` + 8 Hex-Zeichen + `⟧` ohne Bezeichnung und Nummer, auch zwei Fundstellen desselben
  Werts verschieden; eine Herleitung an einer Stelle überträgt sich nicht auf andere.
- Jede Ausgabe erzeugt frische Platzhalter, auch erneutes Lesen derselben Datei (K4: „nicht zuordenbare sollen beim
  lesen generiert und nicht gespeichert werden. auch nicht im arbeitsspeicher, selbe datei selber read neu generierte
  maske“; K5: „ok, im ram speichern ist ok, wird aber nicht für widerholte reads der selben datei verwendet. und ram
  dafür wird limitert und alte masken expiren.“). Die laufende MCP-Sitzung hält die Zuordnung nur im Arbeitsspeicher,
  um Eingaben zurückzuführen: höchstens 64 MiB Werte (älteste fallen zuerst heraus), Verfall 60 Minuten nach der
  Erzeugung (beide Zahlen eigene Wahl); nie auf Platte, im Maskenspeicher, Journal oder Protokoll. Unbekannte oder
  verfallene `⟦#…⟧` lehnen den Aufruf ab (Hinweis: neu lesen).
- Aus: festes `⟦Bezeichnung-N⟧` wie bisher. Maskenwörter (Bezeichnungen) nennt `masks` `list`; Suche mit
  `⟦Bezeichnung⟧` (D7). Einschalten stärkend, ausschalten schwächend.
- Oberflächen: CLI `se masks add|update --random on|off|default`, `se masks random on|off`; Desktop allgemeiner Schalter
  und Auswahl je Eintrag; MCP `masks` `list`.

### D6 Prüfung und Auslieferung

`crates-task` (Teil suite) und `ai-plugin-task` auf dem Kandidaten, dann ein Release.

Verlauf:

- Lauf 1 auf `450daed8` (`crates-task` 46304871335, `ai-plugin-task` 46304883957) rot:
  - Die gekürzte Serveranleitung nannte das Werkzeug `sessions` nicht mehr. Die MCP-Suite prüft das, also ist es wieder
    genannt; die Anleitung hat jetzt 2039 Byte.
  - Unter Windows ist ein Pfad ab der Wurzel ohne Laufwerk (`\p\a`) nicht absolut, deshalb übersprang der Hook ein
    solches Argument eines fremden MCP-Werkzeugs ohne `cwd`. Jetzt wird es so verglichen, wie es ist; der Pfadtest
    akzeptiert beide Trenner.
  - Einmalige Ausreißer in unverändertem Code, die die Läufe nur wiederholen:
    - `se share grants exec enable` meldete „Direct repair is active“ direkt nach dem Annehmen (Linux-Suite).
    - `verbindungen_task_exec_negotiates_v3_and_remembers_v2_peers` meldete „connection lost: closed by peer: 0“
      (Windows).
- Lauf 2 auf `9cab0675` (`crates-task` 46313418853, `ai-plugin-task` 46313432537) rot:
  - Die zwei Hook-Tests unter Windows scheiterten weiter. Ohne `cwd` in der Hook-Eingabe nimmt der Hook das
    Prozessverzeichnis, auf dem Runner mit Laufwerk (`D:\p\a`), das die laufwerkslosen Testregeln nie treffen. Die
    Eingaben nennen jetzt `cwd`.
  - Einmalige Ausreißer in unverändertem Code: `real_systemd_cgroup_exec_provider_contains_and_drains_processes`
    (Linux, „No such device“ im cgroup des Runners), `concurrent_connection_adds_retain_every_entry` (Windows, os
    error 32 beim Sperren des Verbindungsspeichers).
- Nachträge des Nutzers am 2026-11-29 (gleicher Batch):
  - D11: `root set`, `list` und `exec` auf einem Share-Peer aus `se mcp` scheiterten mit 10054 („vom Remotehost
    geschlossen“), `se` in der Shell nicht. Ursache: `write_request` handelte RuntimeHello über eine zweite
    Verbindung aus, nachdem die Anfrageverbindung schon bestätigt war; der Worker parkt sie nur 250 ms. Behebung:
    5 s für bestätigte Verbindungen, angenommene Aushandlung je Daemon-Generation wiederverwendet, volle
    Anmeldeplätze antworten `ipc_busy`.
  - D12: nach `se share worker stop` (wie „Trennen“, bleibt über Neustarts) fehlte der CLI das „Verbinden“;
    `refresh` lädt nur neu. Neu: `se share worker start`; jede Antwort „Share getrennt“ nennt den Weg zurück.
  - D13: Claude Code bis 2.1.331 kennt `PreSkillShellCommand` nicht und öffnet für eine Einstellungsdatei mit dem
    Ereignis einen Dialog; die verwaltete Datei trägt nur `PreToolUse` und `disableSkillShellExecution`.
- Lauf 3 auf `5543e675` (`crates-task` 46321392783, `ai-plugin-task` 46321405057) grün.
- Veröffentlicht als v0.5.212 am 2026-11-30: Release-Lauf 46328629019 (`release.yml`, `source_sha` `5543e675`) grün, Release-Commit `266f8ffb`, Veröffentlichungsprüfung (28 Assets, Signatur, `latest/download/version.txt`) bestanden.
- D14 (nach v0.5.212 gefunden): `root set` auf einen Share-Peer listete unter `route` jede Verbindung ohne ihr
  Protokoll, sodass die getrennten Verbindungen für Dateien, Befehle und Bildschirm als gleiche Einträge „Direkt“
  erschienen. Jetzt nennt jeder Eintrag `protocol` und `connections` (Zahl gleicher Verbindungen).
  Suiten `crates-task` 46397508318 und `ai-plugin-task` 46397530839 grün auf `02bb1df1`; veröffentlicht als v0.5.213
  (Release-Lauf 46407468839, Release-Commit `2ba029cb`).
- Nachtrag des Nutzers am 2026-11-30: „die se tools ham zu funzen wie normale agenten tools“. Anlass war die Vermutung
  eines Agenten, unter einer Maskenliste werde wegen der se-Werkzeuge kleinteilig gearbeitet. Ausgewertet wurden die
  Verläufe eines Batches mit 114 Teilagenten. Belegt sind folgende Unterschiede zu den Werkzeugen des Hosts:
  - 94 `grep`-Aufrufe nach `⟦` und acht `write`/`edit` mit Notizen wie `⟦ ⟧` oder `⟦…⟧` wurden abgelehnt.
  - `read` lieferte höchstens 20 000 Byte, das Read des Hosts bis zu 25 000 Tokens. 112 von 1576 ganzen Lesevorgängen
    waren geteilt.
  - `read` lieferte den Dateitext als JSON-Zeichenkette, in der jedes Zeilenende, Tab und Anführungszeichen
    escaped ist.
  - Die Konfiguration der Agenten-Hosts (`~/.claude`) war für die se-Werkzeuge auch zum Lesen gesperrt, auch eine
    ausgelagerte Datei, die der Host selbst dort ablegt.
  - Jeder Aufruf schickt den bisherigen Verlauf mit; das gilt für die Werkzeuge des Hosts genauso und liegt nicht an
    se.
  - D15: Als Platzhalter gilt in einer Eingabe nur, was so aussieht: `⟦#` mit Hexziffer oder Bezeichnung, `-` und
    Ziffer. Jedes andere `⟦` ist Text. `⟦Wort⟧` wird nur abgelehnt, wenn `Wort` die Bezeichnung eines aktiven
    Eintrags ist.
  - D16: `read`, `list`, `stat`, `root`, `grep` und `search` lesen die Konfiguration der Agenten-Hosts maskiert.
    Änderungen dort und jeder Zugriff auf die App-Daten und die Installation von se bleiben abgelehnt.
  - D17: Die Seitengröße folgt dem Client (`clientInfo.name`). Für `claude-code` sind es 45 000 Byte als Vorgabe und
    Obergrenze, denn Claude Code lagert Ergebnisse über 50 000 Zeichen oder 25 000 Tokens in eine Datei unter
    `~/.claude` aus (code.claude.com/docs/en/mcp, geprüft 2026-11-30). Für jeden anderen Client bleiben es 20 000 Byte
    (Codex kürzt bei 10 000 Tokens). `read` liefert im Textblock eine JSON-Zeile mit den übrigen Feldern und danach
    den Text, wie er in der Datei steht. `structuredContent` bleibt vollständig.
  - Suiten auf `644c719b`: `ai-plugin-task` 46416724893 grün; `crates-task` 46416704271 grün nach Wiederholung eines
    Jobs (einmaliger Ausreißer in unverändertem Code: `content_search_task_host_limit_holds_over_the_whole_search`
    fand 1 statt 2 Treffer). Veröffentlicht als v0.5.214 (Release-Lauf 46440886658, Release-Commit `bcf6e0c9`).
- Nachträge des Nutzers am 2026-11-30 (Abend):
  - D5 entschieden: kein eigenes Konto und keine Sandbox für Agenten. Die se-Shell bleibt erhöht nutzbar. Es bleibt bei
    der Sperre durch die Hooks (D4) und bei den dort genannten Grenzen.
  - D18 (se startete in Claude Desktop nicht): Claude Desktop aus dem Microsoft Store (MSIX) startet den Starter in
    seinem Paket. Dort zeigt Windows `%LOCALAPPDATA%` mit der Zugriffsliste von `Packages\<Familie>\LocalCache\Local`,
    die der Paketkennung (`S-1-15-3-…`) Vollzugriff gibt. `check_ancestor` lehnte das als fremden Schreibzugriff ab
    (`runtime_ancestor_replace_grant`), Claude meldete „Connection closed“. Claude Code merkt sich solche Fehler
    15 Minuten für alle Sitzungen, so fiel se danach auch im Terminal aus. Jetzt vertraut der Starter auf Ordnern
    oberhalb der Installation der Paketkennung des Pakets, in dem er selbst läuft (`GetCurrentPackageFamilyName`,
    `DeriveAppContainerSidFromAppContainerName`), keiner anderen.
  - D19 (nach dem Update fehlte se in laufenden Agenten): `claude plugin install` legt eine Kopie des Plugins im Cache
    von Claude Code an und trägt deren Version ein; ein späteres `install` behält sie. Auf einem Gerät war das seit
    dem 21.10. die Kopie von 0.5.182 mit `se mcp` des installierten Programms, ein Weg, den jedes Update beendet.
    Claude Code 2.1.332 lädt ein Ordner-Plugin direkt aus dem Ordner, das Claude Code in Claude Desktop (2.1.330) und
    dessen Serverpool nehmen die Kopie. Jetzt gleicht `se plugin refresh` die eingetragene Version ab und ruft bei
    Abweichung `claude plugin marketplace update smart-explorer` und `claude plugin update smart-explorer@smart-explorer
    --scope user -y` auf. Das läuft ohne Zutun nach jedem Update (Updater und `se update`) und im Hintergrund jedes
    MCP-Starts; ein vom Nutzer entferntes Plugin bleibt entfernt.
  - D20 entschieden, Werkzeugliste bleibt: 22 Werkzeuge (50,8 KB) lädt Claude Code sofort. Es sind die Gegenstücke der
    eigenen Werkzeuge des Hosts für Dateien, Suche, Shell und Jobs sowie `masks` und `connections`. Die übrigen neun
    (`status`, `se`, `screen`, `screen_window`, `screen_input`, `tcp_forward`, `apps`, `rdp`, `login`) lädt Claude Code
    erst über die Werkzeugsuche.
  - D19 Nachtrag: Die Suite stellte die alte Kopie zuerst nur über das Versionsfeld nach. Claude Code entscheidet
    `plugin update` aber nach dem Ordner der Kopie: Mit aktuellem Ordner meldet es „already at the latest version“ und
    lässt das Feld stehen. se vergleicht deshalb die `plugin.json` in der Kopie selbst, und die Suite legt einen alten
    Kopie-Ordner an wie auf dem Gerät (`e298db60`).
  - D21 (se-Shell im Hintergrund wie die Shell des Hosts): `shell` und `exec` nehmen `background`. Ein Client mit der
    Erweiterung `io.modelcontextprotocol/tasks` (Claude Code ab 2.1.319) bekommt dann sofort eine MCP-Task. Ohne
    `background` antwortet der Aufruf nach `wait_seconds` mit einer Task, wenn der Befehl noch läuft. Claude Code
    schiebt eine Task in den Hintergrund (`/tasks`) und meldet dem Modell das Ergebnis, wenn sie endet.
    `tasks/get` liefert den Stand oder die maskierte Antwort, `tasks/cancel` bricht ab. Ohne die Erweiterung (Codex)
    liefert `background` sofort die `job_id`. Strg+B wirkt in Claude Code laut Doku nur auf Bash und Agenten, nicht
    auf MCP-Aufrufe; Claude Code schiebt aber jeden MCP-Aufruf nach 2 Minuten selbst in den Hintergrund. Die
    Beschreibungen von `shell` und `exec` und der Skill nennen den Hintergrundlauf, damit der Agent ihn wählt.
  - Suiten: auf `e298db60` war `ai-plugin-task` grün und `crates-task` rot in unverändertem Code
    (`screen_task_reset_streams_free_slots` unter Windows mit `ConnectionLost`, die Messung im Job `verbindungen`). Auf
    `1e2c5225` waren `crates-task` 46516882572 und `ai-plugin-task` 46516904951 grün; beide Tests scheiterten kein
    zweites Mal. D18, D19 und D21 veröffentlicht als v0.5.215 (Release-Lauf 46530503362, Release-Commit `51edd9a0`).
- Prüfung am echten Host nach v0.5.215 (2026-12-01): Claude Code 2.1.332 und 2.1.330 bekamen auf
  `background: true` die `job_id`, keine Task. Claude Code meldet die Tasks-Erweiterung nur, solange
  Anthropics Schalter `tengu_glowing_lark` für das Konto an ist (Code von 2.1.332); auf dem Gerät
  stand er aus. Ohne ihn verschiebt Claude Code auch keinen MCP-Aufruf nach 2 Minuten. se handelte
  mit Claude Code das Protokoll 2026-07-28 aus.
  - D22 (Ende eines Hintergrund-Jobs ohne Tasks): Claude Code schickt bei jedem `tools/call` die
    Kennung des Aufrufs (`_meta["claudecode/toolUseId"]`) und gibt dieselbe einem `PostToolUse`-Hook
    als `tool_use_id`. Lässt eine Antwort von `shell` oder `exec` ihren Job laufen, hält der Job eine
    Sperre auf `calls/<Kennung>.lock` im Sitzungsordner und schreibt an seinem Ende
    `calls/<Kennung>.end`. Der Hook des Plugins (`se hook claude`, `async` und `asyncRewake`) wartet
    ohne Abfrageschleife auf die Sperre und weckt das Modell mit dem Ende, wie bei einem
    Bash-Hintergrundlauf. Ein schon gemeldetes Ende (Antwort, Task, `job_status`, `job_cancel`) zieht
    die Marke zurück.
  - D23 (`subscriptions/listen`): Claude Code öffnet im Protokoll 2026-07-28 einen Strom für
    Listenänderungen; se lehnte ihn ab, Claude Code versuchte es laufend neu und bekam Änderungen
    der Werkzeugliste nach einem Update nicht mit. se bestätigt den Strom jetzt für
    `toolsListChanged`.
  - Suite auf `f8d16422`: `crates-task` 46612841434 grün; `ai-plugin-task` 46612864734 rot unter Linux
    und Windows an einer Stelle: Endete der Job, während sein Aufruf noch wartete, nahm das Ende die
    ganze Marke mit, die Antwort konnte sie nicht mehr zurückziehen und der Hook meldete das Ende ein
    zweites Mal. Das Wecken nach dem Ende eines laufenden Jobs bestand. Jetzt gibt das Ende nur die
    Sperre frei und die Marke bleibt bis zum Zurückziehen (`8dc38f52`). `ai-plugin-task` 46625769100
    auf `8dc38f52` grün. D22 und D23 veröffentlicht als v0.5.216 (Release-Lauf 46632989254,
    Release-Commit `6ca6f222`).
  - Claude Code führt einen Hook im Hintergrund aus, wenn er `async` trägt; `asyncRewake` allein
    gilt nur in einer interaktiven Sitzung oder bei Eingabe als Strom (Bedingung
    `e.async||e.asyncRewake&&(!ge()||…)` im Code von 2.1.332 und 2.1.334). Der Hook des Plugins trägt
    beide, läuft also in jeder Sitzungsart im Hintergrund. (Berichtigt am 2026-12-02; vorher stand
    hier, ein schlichtes `claude -p "…"` führe ihn im Vordergrund aus.)
  - Prüfung mit dem echten Claude Code am 2026-12-02 (Linux, se 0.5.216 aus dem GitHub-Release, Plugin
    nur für die Sitzung über `--plugin-dir`, eigene XDG-Ordner): Mit Eingabe als Strom (wie Terminal
    und Claude Desktop) kam `shell` mit `background: true` nach 4–13 ms mit der `job_id` zurück, der
    Zug endete, und rund 15 s später weckte der Hook das Modell mit „background shell job j1 ended:
    completed, exit code 0“; das Modell antwortete darauf (Claude Code 2.1.334 und 2.1.260). Mit
    schlichtem `claude -p "…"` endet Claude Code nach der ersten Antwort und beendet dabei `se mcp`;
    der Hook meldet dann, dass der Server vor dem Job endete und das Ergebnis verloren ist.
  - D23 am selben Binary: `server/discover` nennt `2026-07-28` unter `supportedVersions`, und
    `subscriptions/listen` wird mit `notifications/subscriptions/acknowledged` für `toolsListChanged`
    bestätigt. Claude Code 2.1.334 handelte auf diesem Linux-Host mit se selbst `2025-11-25` aus
    (`protocolEra` `legacy`) und öffnete daher keinen Strom; Listenänderungen kommen dort wie bisher
    unaufgefordert.
  - Die Prüfung von D22/D23 am echten Windows-Host steht aus: Er bekam 0.5.216 bis 2026-12-02 nicht,
    weil die automatische Update-Prüfung nur beim Start des Hauptfensters läuft (TODO
    `UPDATE-AUTOSTART-PRUEFUNG`).
  - D18 am echten Host nach v0.5.215: Im Paketkontext von Claude Desktop (MSIX) beantwortet der
    Starter aus der Plugin-Kopie `initialize` ohne Fehlermeldung; vorher endete derselbe Start mit
    `runtime_ancestor_replace_grant`.
  - Korrektur 2026-12-03: Diese Prüfung lief über `Invoke-CommandInDesktopPackage`, also *mit*
    Paketkennung, und war damit kein Beleg für Claude Desktop selbst. Claude Desktop 18.19841 startet
    sein eingebautes Claude Code ohne Paketkennung (`GetPackageFamilyName` 15700), aber in der
    Virtualisierung des Pakets; dort scheiterte der Starter von 0.5.216 weiter mit
    `runtime_ancestor_replace_grant` für die SID von Claude. Behebung D18b im Plan
    `docs/plaene/2026-12-03-automatische-updates/plan.md`.
