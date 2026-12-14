# Vieraugen-Umsetzungsreview (Tor 2) — Projektordner-Schutz

Prüfer: Unabhängiger CH-Agent (`codex` / `gpt-6.3-astra`, Effort `xhigh`, `permissionMode: plan`, Sitzung `08eb7caa-3ac6-45f4-84af-487512188241`).
Maßstab: Freigegebener Tor-1-Plan (`plan.md` Rev. 4), `vier-augen-plan-review.md`, `docs/refs/agy-hooks-contract-2026-12-14.md` und direkte Nutzervorgaben.

---

## Runde 1 (Stand `2a1bba21`, 2026-12-14)

**Urteil:** `NACHBESSERN`

### P0 – freigabeblockierend
- **T2-01 · Lesen/Schreiben vertauscht:** `protect_control.rs:254–295` definiert `is_read=true` als Lesen, aber `hook_project_protect.rs:213–220,293–299,360–367,394`, `mcp/project_guard.rs:215–226,294–302` und `mcp/project_action_guard.rs:190–205,219–225,262–268,403–409` übergeben `true` für Mutationen. Fix: typisiertes `AccessKind::{Read, Write}` statt `bool`.
- **T2-02 · Prüfung und Änderung nicht an dasselbe Elternverzeichnis gebunden:** `mcp/project_guard.rs:48–93,107–129` hält `_parent_handle`, öffnet beim Prüfen den Namen erneut und gibt nur `()` zurück; `file_tools.rs`, `file_write.rs` und `patch_tool_publish.rs` ändern pfadbasiert. Fix: fehlende Eltern kontrolliert absteigen/anlegen, beide Bindungen halten und endgültige Operation relativ zum tatsächlich geprüften Elternhandle absichern/ausführen.
- **T2-03 · Worker prüfen nicht jeden endgültigen Namen:** `transfer_tools.rs:86–135,188–211` (inkl. `Update` ohne Guard), `ops_move.rs:170–191,215–246` (`KeepBoth`/Rename/journalisierter Move + `destination_check=None`), `replace_tool.rs` / `replace_tool_run.rs` / `replace_tool_journal.rs` geben Bindung nicht bis zu Einzelmutation/Rename/Undo weiter. Fix: gemeinsame geprüfte Prüfung für tatsächlich reservierte Endnamen, jeden Publish, Rename, `Update`, `Undo` und jede Quellentfernung.
- **T2-04 · Falscher Sichtordner geschützt:** `agent.rs:50–56,204–205` legt Metadaten unter `<AD>/agent-views`, Arbeitsbäume unter dem Geschwisterordner `smart_explorer-views/<id>` an; `protect_control.rs:26–28,103–112` schützt/privilegiert nur den Metadatenstamm. Fix: beide Wurzeln aus gemeinsamem Adapter beziehen; Metadaten nie ausnehmen, nur das verifizierte eigene Arbeitsverzeichnis in allen Pfadformen.
- **T2-05 · Zustimmung deckt nicht jede Bindungsänderung:** `core/protect.rs:321–329` lässt `None -> Some` bei Konto/ID/Kanonik unberücksichtigt; `project_protect_cli.rs:218–272` erzeugt lokale Zustimmung aus Systembestätigung; `protect_registry.rs:96–112` / `project_protect_system.rs:295–300` machen Altwertvergleich optional. Fix: symmetrischer Vergleich, verpflichtender Altwert-Fingerprint unter Lock, ausdrückliche Bestätigung beider Übergänge.

### P1 – weitere erforderliche Änderungen
- **T2-06 · Sichtberechtigung nicht durchgängig aktuell:** `project_guard.rs` prüft bei Sichtschreiben nur Lesbarkeit/Control-Planes und verwirft bei Merge `view_id`/`is_ghost`; `shell_tool.rs` / `agent.rs` leiten Ausnahme ohne erneute Konto-/ID-/Generationsprüfung ab.
- **T2-07 · Steuerdateien und Workflow-Auflösung:** Workspace-Hook-Suffixe auch für rekursive Konfig-Ordner-Mutationen (`Tree`), Shell-Globs auch gegen Control-Planes, alle Pfadformen bei Control-Planes, `run_workflow.ScriptPath` gegen effektive Workflow-`cwds`.
- **T2-08 · Shell-Semantik und Budgets:** kombinierte `tar`-Optionen (`-cf` vs. `-xf`), `adb devices` kein Schreibzugriff, UTF-8-sicheres Schneiden, Gesamtbudget für `argv`/`base_dirs`/Script-Tokens mit explizitem `uncertain` statt stillem Abschneiden, Quote-Kontext & `has_dynamic_sub` auswerten.
- **T2-09 · CLI-/MCP-Parität:** CLI einmal typisiert parsen, `cp`-Quelle (`Read`) vs. Ziel (`Write`), `se shell`/`exec` bei `SeOnly` über gemeinsamen Shell-Guard, `mask_layer_guard.rs` an zentrale `se_admin_refusal` delegieren.
- **T2-10 · Port-Zustand und Timer:** belegte geerbte Port-Umgebung (`verified_env`) statt Prozess-Umgebung, verifizierter Cwd vor Cwd-Override, `exec_session_job.rs` Timeout an unverwechselbaren Auftrag & dauerhaften Abschlusszustand binden.
- **T2-11 · Identitätskonflikte:** alle Wurzelformen & Bindungen erhalten, kanonische Duplikate erkennen, widersprüchliche/mehrdeutige Überlappungen explizit verweigern statt nur innerstem Treffer zu vertrauen.
- **T2-12 · Teilpublikation und Rücklesen:** lokales Absenken auf Nicht-Off mit `--system` ohne alten Systemeintrag darf Upsert nicht auslassen; Fehler nach erstem Schreiben liefern ehrliches `partial`/`unverified_after_write`; Größenprüfung vor Schreiben; Helper liefert bei `verified=false` Exit != 0.
- **T2-13 · Status überschätzt Bereitschaft:** verwaltete Claude-`PreToolUse` auf echten SE-Handler prüfen; Windows-`hook_program`-Vertrauen über Plattformadapter oder als unbelegt ausweisen.
- **T2-14 · Plattformvertrag:** `windows.rs` prüft auch `INHERIT_ONLY`-ACEs positiv; OS-Reparse-Logik in Plattformadapter verschieben (Redirect vs. Daten-Reparse-Punkte); Unix-Backslashes in `protect_match.rs` nicht als Trenner deuten; Windows-Negativtests je auf sauberem Ausgangsobjekt.
- **T2-15 · CI-Fixtures:** gültige 32-Hex-Projekt-IDs & eindeutige Wurzeln, `label()` konsistent (`ghost-only`), Elternanlage in Linux-Trust-Test, isolierter Store im Sicht-Test.
- **T2-16 · Provider-Tests:** echte AGY-Protojson-Struktur (`toolCall.{id,name,args}`), Event/Name explizit verifizieren, echten Hook-Einstieg inkl. Stop/`wait` & 4×5-Matrix testen.
- **T2-17 · Nachweislücken der Suite:** leere Regressionstreffer verbieten, echte `mcp::shell`/`patch`/`replace`-Regressionen, echte Integrations-/Lock-Fälle, schmale Compile-Checks inkl. NDK-Bridge.

### P2 – Qualität
- **T2-18 · Schicht- und Budget-Gates:** Registry-Test aus `core/protect_tests.rs` nach `os/` verschieben; strikte `< 500` Zeilen / `< 50 KiB` & `core/` OS-free inkl. Tests im Gate; `jobs.rs` & `shell_registry.rs` `< 490`; Pfadfeldtabellen zwischen `hook_paths.rs` und `hook_project_places.rs` bündeln.
