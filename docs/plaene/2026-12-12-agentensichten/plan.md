# Agentensichten für lokale Projektordner

Auftrag vom 12.12.2026 nach dem Sync-Release, kein Umbau eines echten Projekts:
Mehrere Agenten arbeiten über das Smart-Explorer-MCP an demselben Projekt, ohne
Git-Worktrees, Branches oder neue Mounts. Jeder behält seine Basis und seine Änderungen
in Dateiwerkzeugen und Shell. Am Ende werden konfliktfreie Änderungen übernommen,
Konflikte von Hand gelöst. Externe Zugriffe und Zeitpunkt der Übergabe klären.

## Vorplan aus dem Bestand

Ein registriertes Projekt hat einen lokalen Ordner (ProjectStore), eine geräteübergreifende
Leseansicht und Schreibregeln. Die Leseansicht ist kein Snapshot. Der Graph führt zu
ProjectStore, die Einstiege in docs/ARCHITEKTUR.md zu project/os/shared, cli/mcp/server,
targets, shell_tool und project_guard. Eine stdio-Sitzung besitzt ein Arbeitsziel, nicht
jede Tool-Anfrage. Deshalb eine explizit geöffnete Sicht pro Sitzung, mit eigener
Arbeitskopie außerhalb von Projekt und Sitzungs-Spool. Kein Umschreiben von Sync-Orten,
keine Verbindung zu fremden Geräten. Merge unter der vorhandenen Projektsperre.
Der Zweiervergleich in core/linemerge dient der manuellen Zeilenauswahl, nicht einem
Drei-Wege-Merge. Die vorhandenen Project-Sync- und MCP-Tests schützen u.a. Katalog,
Schreibregeln, relative Wurzeln, Shell-Jobs und Masken.

## Recherche (12.12.2026)

- Ein lebendes Projekt als untere Schicht eines [OverlayFS](https://docs.kernel.org/filesystems/overlayfs.html#changes-to-underlying-filesystems)
  ist ungeeignet: Änderungen darunter bei eingehängter Sicht sind nicht definiert.
  [Reflinks](https://man7.org/linux/man-pages/man2/ioctl_ficlonerange.2.html) und
  [ReFS-Blockklone](https://learn.microsoft.com/en-us/windows-server/storage/refs/block-cloning)
  sind volumenabhängig. Getrennte reguläre Dateien, Kopie über offene Handles, keine
  beschreibbaren Hardlinks. Das kostet Platz, vermeidet Treiber und Mount-Rechte.
- Externe Werkzeuge können den gelieferten Arbeitspfad nutzen, auch ohne MCP.
  Ein Prozess am Originalpfad bleibt außen: [Pfadauflösung](https://man7.org/linux/man-pages/man7/path_resolution.7.html)
  und [Windows-Pfade](https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file)
  unterscheiden relative und absolute Ziele. Eine Identität pro Prozess müsste z.B.
  über [Mount-Namespaces](https://man7.org/linux/man-pages/man7/mount_namespaces.7.html)
  vererbt werden. Ein Watcher kann einen schon erfolgten Lesezugriff nicht umlenken.
  Kooperative Isolation, keine Sandbox für absichtliche Zugriffe auf andere Pfade.
- [Drei-Wege-Prinzip](https://git-scm.com/docs/git-merge-file): Basis gegen Agent
  und heutigen Projektstand. Kein Git-Prozess. Übergabe je fertiger Sicht, nicht
  nach dem letzten Agenten; bestehende Sichten lesen nie durch aufs Live-Projekt.

## Meilensteine, Abhängigkeiten und Abnahmesignale

1. Engine project: unveränderlicher Startindex, private Arbeitsdateien und Basis
   für Text, zufällige Kennung, exklusiv wiederaufnehmbare Sicht. Zwei Öffnungen
   ergeben denselben Inhalt, nicht dieselben Dateien. Keine Projekt-Metadaten,
   Git-Interna, gesperrten Host-Einstellungen, Links oder Geräte übernehmen.
   Regeln und Wiedereinschlüsse beachten. Abbruch/Lesefehler ergeben keine fertige Sicht.
2. Darauf: Planer und Veröffentlichung für Dateiinhalte, Anlegen und Löschen,
   Umbenennen als Dateioperationen. Gleiche Änderungen nur einmal, getrennte Textstellen
   automatisch, konkurrierende Binärversionen, Löschung gegen Änderung und Überlappungen
   manuell. Keine Veröffentlichung bei ungeklärtem Konflikt. Entscheidungen an beide
   Inhalte binden. Sperre, Sicherung vor Ersetzen/Löschen und Wiederanlauf nach Fehler.
   Kein Zurückschreiben unveränderter Dateien, keine rekursive Verzeichnislöschung.
3. Darauf: MCP project-Aktionen, Sitzung, Ziele und Shell. Relative Pfade, absolute
   Pfade im Projekt und lokale Projektorte führen in dieselbe Sicht; fremde Ziele,
   fremde Shell-Sitzungen, Wechsel während aktiver Jobs und Rechteausweitung abweisen.
   Alte Aufrufe ohne Sicht bleiben gleich. Projekt- und Maskenregeln an der Übergabe
   nicht umgehen. Bedienung und Grenzen im Plugin und in docs/AI_AGENT_PLUGIN.md.
4. Erst danach eine Remote-Suite in Wegwerfprofilen: M1–3 mit parallelen Sitzungen,
   Shell und externem Dateischreiber, unverändertem Original, Konfliktentscheidungen,
   Wiederaufnahme, Pfadgrenzen, Abbruch, Backup und normalen Aufrufen nach Schließen.
   Eigene Änderungen prüfen, Kandidat auf main, eine Suite, ein terminaler Release.

## Zweiter Abgleich, verbindliche Details

[File::try_lock](https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock)
koordiniert nur Teilnehmer, die sich daran halten. Vor der Übernahme aktuelle Hashes
erneut prüfen; Fremdschreiber während der Veröffentlichung anhalten. Die Übergabe ist
pro Datei wiederaufnehmbar, keine atomare Transaktion eines ganzen Verzeichnisbaums.
ConfinedDirectory und ConfinedLocalBackend halten Ordnerhandles; neue Namen ohne
[Überschreiben](https://man7.org/linux/man-pages/man2/rename.2.html) veröffentlichen.
Für Text die im Workspace vorhandene Bibliothek
[similar 3.1.1](https://docs.rs/similar/3.1.1/similar/struct.TextDiffConfig.html#method.diff_slices)
mit Zeilen inklusive Endungen, Grenzen und Frist benutzen. Keine Annäherung bei Timeout.
Ein unvollständiger Baum, veränderte Regeln oder ausgetauschte Wurzel dürfen keine
Löschungen hervorrufen. Keine Prüfung am produktiven Projekt.
