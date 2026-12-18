#!/usr/bin/env python3
"""Single automated task-level verification suite for Quick Share (M1-M9).

Runs static guards (test register, <500-line / <50-KiB file bounds, core/ OS
independence) and targeted incremental cargo tests across the affected crates
(`smart_explorer_engine`, `smart_explorer_gui`, `smart_explorer_cli`, and the
`smart_explorer` `quickshare_task` binary integration test) plus directly
affected compatibility regressions.
"""

from __future__ import annotations

import argparse
import os
import pathlib
import re
import subprocess
import sys
import time

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
MAX_LINES = 500
MAX_BYTES = 50 * 1024

SIZE_CHECK_FILES = [
    # Engine quickshare modules
    *sorted((REPO_ROOT / "native/crates/engine/src/quickshare").rglob("*.rs")),
    # Engine daemon touchpoints
    REPO_ROOT / "native/crates/engine/src/daemon/mod.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/ipc.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/ipc_protocol.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/ipc_host.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/ipc_host_defaults.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/ipc_host_ext.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/ipc_host_service.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/ipc_host_service_tests.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/ipc_client.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/runtime_hello.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/run_start_reason.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/run_loop_stop.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/quickshare_modules.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/ipc_protocol_quickshare.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/ipc_host_quickshare.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/quickshare_ipc.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/quickshare_ipc_client.rs",
    REPO_ROOT / "native/crates/engine/src/daemon/os/shared/quickshare_ipc_tests.rs",
    # Desktop GUI touchpoints
    REPO_ROOT / "native/crates/gui/src/lib.rs",
    REPO_ROOT / "native/crates/gui/src/app/mod.rs",
    REPO_ROOT / "native/crates/gui/src/app/core/state.rs",
    REPO_ROOT / "native/crates/gui/src/app/core/init.rs",
    REPO_ROOT / "native/crates/gui/src/app/core/frame_layout.rs",
    REPO_ROOT / "native/crates/gui/src/app/core/frame_update.rs",
    REPO_ROOT / "native/crates/gui/src/app/core/shell_commands.rs",
    REPO_ROOT / "native/crates/gui/src/app/core/share_window_ui.rs",
    REPO_ROOT / "native/crates/gui/src/app/core/shutdown.rs",
    REPO_ROOT / "native/crates/gui/src/app/core/quickshare_modules.rs",
    REPO_ROOT / "native/crates/gui/src/app/core/quickshare_state.rs",
    REPO_ROOT / "native/crates/gui/src/app/core/quickshare_ui.rs",
    REPO_ROOT / "native/crates/gui/src/app/core/quickshare_send_dialog.rs",
    REPO_ROOT / "native/crates/gui/src/app/core/quickshare_ui_tests.rs",
    # CLI touchpoints
    REPO_ROOT / "native/crates/cli/src/cli/mod.rs",
    REPO_ROOT / "native/crates/cli/src/cli/ops_args.rs",
    REPO_ROOT / "native/crates/cli/src/cli/completions.rs",
    REPO_ROOT / "native/crates/cli/src/cli/mcp/catalog.rs",
    REPO_ROOT / "native/crates/cli/src/cli/quickshare.rs",
    REPO_ROOT / "native/crates/cli/src/cli/quickshare_args.rs",
    REPO_ROOT / "native/crates/cli/src/cli/quickshare_output.rs",
    REPO_ROOT / "native/crates/cli/src/cli/quickshare_cli_tests.rs",
    # Program integration test
    REPO_ROOT / "native/tests/quickshare_task.rs",
]

FORBIDDEN_CORE_PATTERNS = [
    (re.compile(r"\bstd::os::(windows|unix)\b"), "std::os::windows/unix import"),
    (re.compile(r"\b(windows_sys|winreg|libc)::"), "OS crate import"),
    (re.compile(r"\bwindows::"), "windows crate import"),
    (re.compile(r"#\[cfg\((windows|unix|target_os\s*=)"), "target cfg in core/"),
    (re.compile(r"\bcfg!\((windows|unix|target_os\s*=)"), "cfg! OS check in core/"),
]


def check_static_guards(summary: list[str]) -> None:
    # 1. File size & line bounds (< 500 lines, < 50 KiB).
    violations: list[str] = []
    for path in SIZE_CHECK_FILES:
        rel = path.relative_to(REPO_ROOT)
        if not path.is_file():
            violations.append(f"missing expected file: {rel}")
            continue
        raw = path.read_bytes()
        lines = raw.splitlines()
        if len(lines) >= MAX_LINES:
            violations.append(f"{rel}: {len(lines)} lines (limit < {MAX_LINES})")
        if len(raw) >= MAX_BYTES:
            violations.append(f"{rel}: {len(raw)} bytes (limit < {MAX_BYTES})")
    if violations:
        raise RuntimeError("File size/line violations:\n  " + "\n  ".join(violations))
    summary.append(f"- Static file bounds (<{MAX_LINES} lines, <{MAX_BYTES} B): OK ({len(SIZE_CHECK_FILES)} files)")

    # 2. quickshare/core/ platform-independence guard.
    core_dir = REPO_ROOT / "native/crates/engine/src/quickshare/core"
    core_violations: list[str] = []
    for path in sorted(core_dir.glob("*.rs")):
        text = path.read_text(encoding="utf-8")
        # Strip #[cfg(test)] tail if present (AGENTS.md allows portable test assertions).
        prod = text.split("#[cfg(test)]", 1)[0]
        for pattern, label in FORBIDDEN_CORE_PATTERNS:
            if pattern.search(prod):
                core_violations.append(f"{path.relative_to(REPO_ROOT)}: forbidden {label}")
    if core_violations:
        raise RuntimeError("quickshare/core/ purity violations:\n  " + "\n  ".join(core_violations))
    summary.append("- `quickshare/core/` OS-independence guard: OK")

    # 3. Legacy GUI stub must remain removed.
    legacy = REPO_ROOT / "native/crates/gui/src/quickshare"
    if legacy.exists():
        raise RuntimeError(f"Obsolete GUI stub still exists: {legacy}")
    summary.append("- Legacy `gui/src/quickshare` removed: OK")


def run_step(
    name: str,
    cmd: list[str],
    log_dir: pathlib.Path,
    summary: list[str],
    env_extra: dict[str, str] | None = None,
) -> None:
    print(f"\n=== [{name}] {' '.join(cmd)} ===", flush=True)
    env = os.environ.copy()
    if env_extra:
        env.update(env_extra)
    t0 = time.monotonic()
    proc = subprocess.run(
        cmd,
        cwd=REPO_ROOT,
        env=env,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    elapsed = time.monotonic() - t0
    safe_name = re.sub(r"[^a-zA-Z0-9._-]+", "_", name)
    log_path = log_dir / f"{safe_name}.log"
    log_path.write_text(proc.stdout, encoding="utf-8")
    sys.stdout.write(proc.stdout)
    sys.stdout.flush()
    if proc.returncode != 0:
        summary.append(f"- **{name}**: FAILED (exit {proc.returncode}, {elapsed:.1f}s)")
        raise RuntimeError(f"Step `{name}` failed with exit code {proc.returncode}")
    summary.append(f"- **{name}**: OK ({elapsed:.1f}s)")


def main() -> int:
    parser = argparse.ArgumentParser(description="Quick Share remote task suite")
    parser.add_argument("--log-root", default="", help="Optional directory for logs and summary.md")
    args = parser.parse_args()

    log_dir = (
        pathlib.Path(args.log_root)
        if args.log_root
        else REPO_ROOT / "native/target/quickshare-task-logs"
    )
    log_dir.mkdir(parents=True, exist_ok=True)
    summary = ["# Quick Share Task Suite Summary", ""]

    try:
        check_static_guards(summary)
        run_step(
            "test-register",
            [sys.executable, "native/test-register.py"],
            log_dir,
            summary,
        )

        # M1-M6: Engine Quick Share (proto, endpoint_info, UKEY2/D2D, quarantine,
        # loopback E2E, service, daemon IPC) + directly affected daemon regressions.
        run_step(
            "engine-quickshare-tests",
            [
                "cargo",
                "test",
                "--manifest-path",
                "native/Cargo.toml",
                "-p",
                "smart_explorer_engine",
                "--lib",
                "quickshare",
            ],
            log_dir,
            summary,
        )
        for reg_name in [
            "android_background_task_input_fingerprint_follows_file_changes",
            "drive_task_drive_restore_no_jobs_without_sync_autostart",
            "drive_task_status_command_promotes_restricted_daemon",
            "lokal_task_every_daemon_token_sender_dials_through_the_proof",
        ]:
            run_step(
                f"engine-regression-{reg_name}",
                [
                    "cargo",
                    "test",
                    "--manifest-path",
                    "native/Cargo.toml",
                    "-p",
                    "smart_explorer_engine",
                    "--lib",
                    reg_name,
                    "--",
                    "--exact",
                ],
                log_dir,
                summary,
            )

        # M7: Desktop GUI unit + ignored egui layout harness + settings regression.
        run_step(
            "gui-quickshare-unit",
            [
                "cargo",
                "test",
                "--manifest-path",
                "native/Cargo.toml",
                "-p",
                "smart_explorer_gui",
                "--lib",
                "quickshare_ui_state_disables_background_ipc_when_background_false",
                "--",
                "--exact",
            ],
            log_dir,
            summary,
        )
        run_step(
            "gui-quickshare-harness",
            [
                "cargo",
                "test",
                "--manifest-path",
                "native/Cargo.toml",
                "-p",
                "smart_explorer_gui",
                "--lib",
                "quickshare_gui_settings_banner_send_dialog_and_wifi_masking",
                "--",
                "--ignored",
                "--exact",
            ],
            log_dir,
            summary,
            env_extra={"SMART_EXPLORER_GUI_TASK": "1"},
        )
        run_step(
            "gui-settings-regressions",
            [
                "cargo",
                "test",
                "--manifest-path",
                "native/Cargo.toml",
                "-p",
                "smart_explorer_gui",
                "--lib",
                "batches_settings_task_",
            ],
            log_dir,
            summary,
        )

        # M8: CLI + completions + MCP catalog & consent-guard regressions.
        run_step(
            "cli-quickshare-tests",
            [
                "cargo",
                "test",
                "--manifest-path",
                "native/Cargo.toml",
                "-p",
                "smart_explorer_cli",
                "--lib",
                "quickshare",
            ],
            log_dir,
            summary,
        )
        for cli_reg in [
            "mcp_task_catalog_is_complete_and_within_host_limits",
            "abgleich_task_instructions_name_connection_rights_as_trust",
            "mcp_masks_task_catalog_registers_shell_replace_patch_and_masks",
            "masks_placeholder_task_instructions_say_how_placeholders_work",
            "dynamic_engine_completes_nested_share_commands",
        ]:
            run_step(
                f"cli-regression-{cli_reg}",
                [
                    "cargo",
                    "test",
                    "--manifest-path",
                    "native/Cargo.toml",
                    "-p",
                    "smart_explorer_cli",
                    "--lib",
                    cli_reg,
                    "--",
                    "--exact",
                ],
                log_dir,
                summary,
            )

        # M9: Program-level `se quickshare` binary integration test.
        run_step(
            "program-quickshare-task",
            [
                "cargo",
                "test",
                "--manifest-path",
                "native/Cargo.toml",
                "-p",
                "smart_explorer",
                "--test",
                "quickshare_task",
            ],
            log_dir,
            summary,
        )
        summary.append("")
        summary.append("Result: **PASS**")
        (log_dir / "summary.md").write_text("\n".join(summary) + "\n", encoding="utf-8")
        return 0
    except Exception as exc:
        summary.append("")
        summary.append(f"Result: **FAIL** — {exc}")
        (log_dir / "summary.md").write_text("\n".join(summary) + "\n", encoding="utf-8")
        print(f"\nERROR: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
