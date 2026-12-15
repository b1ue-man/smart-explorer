# bubblewrap: PID 1, `--die-with-parent` und Abbruch von Ghost-Jobs

Abgerufen und gemessen 2026-12-15 (Hinweisboard Nr. 469). Gilt für bubblewrap 0.9.0 (Ubuntu 24.04,
`/usr/bin/bwrap`), Kernel 6.8.0 und das AppArmor-Profil `bwrap-userns-restrict` mit
`kernel.apparmor_restrict_unprivileged_userns=1`. Verwendung: `native/crates/engine/src/project/os/ghost/launch.rs`
(Start) und `native/crates/engine/src/elevate/os/linux_os/tree.rs` (Abbruch).

## Quellen

| Kürzel | Quelle | Stand |
|---|---|---|
| B1 | `https://raw.githubusercontent.com/containers/bubblewrap/v0.9.0/bwrap.xml` (Handbuchseite) | Tag v0.9.0 |
| B2 | `https://raw.githubusercontent.com/containers/bubblewrap/v0.9.0/bubblewrap.c` | Tag v0.9.0 |
| K1 | `https://raw.githubusercontent.com/torvalds/linux/v6.8/security/apparmor/lsm.c` | Tag v6.8 |
| M1 | `pid_namespaces(7)`, `https://raw.githubusercontent.com/mkerrisk/man-pages/master/man7/pid_namespaces.7` | Zweig master |
| M2 | `prctl(2)`, `https://raw.githubusercontent.com/mkerrisk/man-pages/master/man2/prctl.2`, Abschnitt `PR_SET_PDEATHSIG` | Zweig master |
| A1 | `/etc/apparmor.d/bwrap-userns-restrict` auf dem Server | Paket apparmor von Ubuntu 24.04 |

## Optionen (B1, wörtlich)

- `--unshare-pid`: „Create a new pid namespace“.
- `--as-pid-1`: „Do not create a process with PID=1 in the sandbox to reap child processes.“
- `--die-with-parent`: „Ensures child process (COMMAND) dies when bwrap's parent dies. Kills (SIGKILL) all bwrap
  sandbox processes in sequence from parent to child including COMMAND process when bwrap or bwrap's parent dies.
  See prctl, PR_SET_PDEATHSIG.“
- `--new-session`: „Create a new terminal session for the sandbox (calls setsid()).“
- `--json-status-fd FD` / `--info-fd FD`: schreiben `child-pid`, „the process ID of the child process in the pid
  namespace from which bwrap was run“.

## Ablauf in bubblewrap.c (B2)

- Zeile 2958: der äußere bwrap-Prozess (Monitor) ruft `handle_die_with_parent ()` (`prctl (PR_SET_PDEATHSIG,
  SIGKILL)`, Zeile 380) für sich selbst.
- Zeile 3300: `setsid ()` bei `--new-session`, also vor dem Fork des Init: Init und Kommando liegen in einer neuen
  Sitzung und Prozessgruppe, nicht in der Gruppe des bwrap-Monitors.
- Zeile 3309: nur ohne `--as-pid-1` forkt bwrap einen eigenen Init (`do_init`); dieser ruft in Zeile 618
  `handle_die_with_parent ()` und führt kein `exec` aus.
- Zeile 3362: mit `--as-pid-1` ruft das Kommando selbst `handle_die_with_parent ()` direkt vor seinem `execve`.

## Warum das Todessignal beim Kommando verloren geht

- A1: das Profil `bwrap` enthält `allow px /** -> bwrap//&unpriv_bwrap,`; jedes `exec` aus bwrap wechselt das
  AppArmor-Profil.
- K1, `apparmor_bprm_committing_creds`: ändert sich das Profil beim `exec`, setzt AppArmor
  `current->pdeath_signal = 0;`.
- M2: „The parent-death signal setting is cleared for the child of a fork(2)“ und beim Ausführen eines
  set-user-ID- oder set-group-ID-Programms beziehungsweise eines Programms mit Dateirechten (Capabilities).
- M1: „Only signals for which the "init" process has established a signal handler can be sent to the "init"
  process“, auch aus einem Vorfahren-Namensraum; „SIGKILL or SIGSTOP are treated exceptionally“ (aus einem
  Vorfahren-Namensraum zugestellt). „If the "init" process of a PID namespace terminates, the kernel terminates
  all of the processes in the namespace via a SIGKILL signal.“

## Messung auf dem Server (2026-12-15)

Start wie Smart Explorer (`process_group(0)`, Flags aus `launch.rs`), Kommando
`bash -c 'sleep 300 & (setsid sleep 301 &); exec sleep 302'`, dann `SIGTERM` an die Prozessgruppe von bwrap:

| Variante | Ergebnis |
|---|---|
| alle Flags inklusive `--as-pid-1` | bwrap endet mit Signal 15; `sleep 302` (PID 1 im Namensraum), `sleep 300` und `sleep 301` laufen mit PPID 1 weiter |
| ohne `--disable-userns` | wie oben |
| ohne `--new-session` | `sleep 300` endet; `sleep 302` (PID 1) und `sleep 301` (setsid) laufen weiter |
| ohne `--as-pid-1` | nichts läuft weiter: der Init erhält beim Tod von bwrap `SIGKILL` und nimmt den Namensraum mit |

- `prctl(PR_GET_PDEATHSIG)` im Kommando unter `--as-pid-1`: `0`, auch ganz ohne User-Namensraum-Flags; Label im
  Kommando `bwrap//&unpriv_bwrap (enforce)`, `AT_SECURE` `0`.
- Ohne `--as-pid-1` liest das Kommando aus `/proc/1/environ` die Startumgebung von bwrap (im Test 39 Variablen
  einschließlich einer Probe-Variable des Aufrufers). Mit `/usr/bin/env -i /usr/bin/bwrap …` ist sie leer.

## Folgerung für Smart Explorer

- Start: `/usr/bin/env -i /usr/bin/bwrap …` ohne `--as-pid-1`; bwraps Init ist PID 1, behält das Todessignal und
  beendet den Namensraum beim Ende des Kommandos, beim Tod von bwrap und beim Ende von Smart Explorer.
- Abbruch: `Tree` schickt zusätzlich jedem Kind des ersten Prozesses, das Init eines eigenen PID-Namensraums ist,
  `SIGKILL` über einen pidfd und meldet das Ende erst, wenn dieser Init beendet ist. Dieser Pfad wirkt auch,
  wenn das Todessignal fehlt (Wettlauf beim Einrichten des Inits) oder bwrap `SIGTERM` nicht annimmt.
