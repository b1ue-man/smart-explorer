# Fortschritt: zweiseitige Syncs

| Datum | Schritt | Stand |
|---|---|---|
| 2026-12-12 | Auftrag aufgenommen (`auftrag.md`), Bestand gelesen, Plan Fassung 1 (`plan.md`) | Tor 1 Runde 1 ausstehend |
| 2026-12-12 | Tor 1 Runde 1 (`vier-augen-plan-review.md`): `revisions`, 2 × P0, 10 × P1, 4 × P2, 11 Umsetzungsauflagen; Plan Fassung 2 schließt alle Befunde (Abschnitt E) | Tor 1 Runde 2 (Schließprüfung) ausstehend |
| 2026-12-12 | Tor 1 Runde 2: `revisions`, offen 1 × P0 (B-02 Rest), 2 × P1 (B-07 Rest, B-13), neu N-05 bis N-08, UA-12 bis UA-17; Plan Fassung 3 schließt sie (Abschnitt E2), Tor 1 abgeschlossen nach Bedingung (b) | Umsetzung M1 |
| 2026-12-12 | M1 Kern umgesetzt: `engine/src/partner/{mod.rs,core/*}`, `parse_kv_fields`; Prüfungen P-01, P-02, P-04, P-25, P-26, P-29, P-35, P-37, P-38 mit Registerzeilen; `cargo check -p smart_explorer_engine --tests` (Linux) ohne Fehler und ohne Warnung in `partner` | Umsetzung M2 |
| 2026-12-12 | M2: Gegenstücke getrennt je Koordinator, atomarer Ausgang, Laufanforderungen, Ortsvergleich und lokales Entfernen. A-07. | M3/M4, Prüfung ausstehend |
| 2026-12-12 | M3: lokale Änderungsmeldung und Share-Kanal (`3c032144`, `c4437d96`). M4: Koordination, Rechte, Laufanforderungen und lokale Auslöser (`432c8f0d`). | M5 |
| 2026-12-12 | M5–M8: Projektstatus, CLI/MCP, Desktop und Android (`36d7fb66`, `d44d9eec`, `e569cb25`, `a58dfbe2`). | Integration |
| 2026-12-12 | Anfragen an das gezeigte Paar gebunden, Fernänderungen mit anderen Schreibern abgestimmt und Laufprüfung angeglichen (`898ac4d5`, `18c9fd2e`). M9: [Oberflächen](../../oberflaechen/sync-gegenstuecke.md) und Datenweg dokumentiert. | Prüfung und M10 ausstehend |
| 2026-12-12 | M10: `e5bd3242`, eine Suite für den Kandidaten über `partner-setups-task.yml` und `native/test-partner-setups-task.py`. | Remote-Ausführung ausstehend |

## Tor 2 – Eigenprüfung vor dem Remote-Lauf

Maßstab: Fassung 3, D3–D6 und E2. Das ist eine statische Prüfung, keine unabhängige Zweitfreigabe und kein Laufnachweis.

- B-02: `rights.rs` verlangt eine enthaltende, sichtbare Freigabe und den aktuellen Schlüssel. Die Berechtigungsfälle prüfen auch eine schreibbare Unterfreigabe und wartende Raummitglieder. B-07: `announce.rs`, `display.rs`, `invert.rs` trennen Anzeigen, Ergebniszahlen und Sperrtyp von Ort, Hooks und Fehlertext. Fremde Befehle erhalten keine internen Einreihungsfehler.
- B-13 und UA-12 bis UA-17: Abgleich der tatsächlichen Übergänge in `partner_requests.rs`, `local_triggers.rs`, `remote_watch.rs`, `edit_apply.rs` und `fs_request_partner.rs` mit P-14 und P-36 bis P-41. Zum Fall „pausiert“ gehört eine ausdrückliche Ablehnung, nicht nur ein fehlender Start.
- Nachbesserungen: Bindung alter Befehle an das ursprüngliche Paar und Schutz konkurrierender Schreibvorgänge (A-09/A-10). Die Suite enthält zusätzlich eine gespeicherte Raumbeziehung mit lokalem Alias und eine Prüfung der Zuordnung nach Hauptgerät und Projekt.
- Grenzen: Die gemeinsame Suite verwendet isolierte Profile und lokale Share-Gegenstellen auf dem Runner. Keine Aussage über echte Geräte, laufende Benutzerkonten oder die Zeit bis zur ersten Verbindung. Vor Austausch der Ortskennungen gibt es keine geräteübergreifende Sperre (A-11).

## Abweichungen

A-01 bis A-11 in `plan.md` Abschnitt F.
