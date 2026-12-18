#!/usr/bin/env python3
"""Single automated task-level verification suite for Quick Share (M1-M9).

Runs static guards (test register, <500-line / <50-KiB file bounds, core/ OS
independence, legacy GUI stub removal), builds the three affected library test
binaries (`smart_explorer_engine`, `smart_explorer_gui`, `smart_explorer_cli`)
in a single unified incremental `cargo test --no-run` invocation, selects exact
full test names via `--list` / `--list --ignored`, enforces non-vacuous execution
(`passed == expected` and `failed == 0`) on every test step, and runs the
program-level `smart_explorer` `quickshare_task` integration test.
"""

from __future__ import annotations

import argparse
import json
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

TEST_RESULT_RE = re.compile(
    r"test result:\s+(ok|FAILED)\.\s+(\d+)\s+passed;\s+(\d+)\s+failed;\s+(\d+)\s+ignored;"
)

ENGINE_REQUIRED_EXACT = (
    "android_background_task_input_fingerprint_follows_file_changes",
    "drive_task_drive_restore_no_jobs_without_sync_autostart",
    "drive_task_status_command_promotes_restricted_daemon",
    "lokal_task_every_daemon_token_sender_dials_through_the_proof",
)

GUI_REQUIRED_EXACT = (
    "quickshare_ui_state_disables_background_ipc_when_background_false",
)

GUI_REQUIRED_IGNORED = (
    "quickshare_gui_settings_banner_send_dialog_and_wifi_masking",
)

CLI_REQUIRED_EXACT = (
    "mcp_task_catalog_is_complete_and_within_host_limits",
    "abgleich_task_instructions_name_connection_rights_as_trust",
    "mcp_masks_task_catalog_registers_shell_replace_patch_and_masks",
    "masks_placeholder_task_instructions_say_how_placeholders_work",
    "dynamic_engine_completes_nested_share_commands",
)


def check_static_guards(summary: list[str]) -> None:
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
    summary.append(
        f"- Static file bounds (<{MAX_LINES} lines, <{MAX_BYTES} B): OK ({len(SIZE_CHECK_FILES)} files)"
    )

    core_dir = REPO_ROOT / "native/crates/engine/src/quickshare/core"
    core_violations: list[str] = []
    for path in sorted(core_dir.glob("*.rs")):
        text = path.read_text(encoding="utf-8")
        prod = text.split("#[cfg(test)]", 1)[0]
        for pattern, label in FORBIDDEN_CORE_PATTERNS:
            if pattern.search(prod):
                core_violations.append(f"{path.relative_to(REPO_ROOT)}: forbidden {label}")
    if core_violations:
        raise RuntimeError(
            "quickshare/core/ purity violations:\n  " + "\n  ".join(core_violations)
        )
    summary.append("- `quickshare/core/` OS-independence guard: OK")

    legacy = REPO_ROOT / "native/crates/gui/src/quickshare"
    if legacy.exists():
        raise RuntimeError(f"Obsolete GUI stub still exists: {legacy}")
    summary.append("- Legacy `gui/src/quickshare` removed: OK")


def run_streaming_step(
    name: str,
    cmd: list[str],
    log_dir: pathlib.Path,
    summary: list[str],
    *,
    env_extra: dict[str, str] | None = None,
    expect_passed: int | None = None,
    min_passed: int | None = None,
) -> str:
    print(f"::group::{name}", flush=True)
    print(f"+ {' '.join(cmd)}", flush=True)
    env = os.environ.copy()
    if env_extra:
        env.update(env_extra)
    t0 = time.monotonic()
    chunks: list[str] = []
    with subprocess.Popen(
        cmd,
        cwd=REPO_ROOT,
        env=env,
        text=True,
        encoding="utf-8",
        errors="replace",
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    ) as proc:
        assert proc.stdout is not None
        for line in proc.stdout:
            chunks.append(line)
            sys.stdout.write(line)
            sys.stdout.flush()
        rc = proc.wait()
    elapsed = time.monotonic() - t0
    output = "".join(chunks)
    safe_name = re.sub(r"[^a-zA-Z0-9._-]+", "_", name)
    (log_dir / f"{safe_name}.log").write_text(output, encoding="utf-8")
    print("::endgroup::", flush=True)

    if rc != 0:
        summary.append(f"- **{name}**: FAILED (exit {rc}, {elapsed:.1f}s)")
        raise RuntimeError(f"Step `{name}` failed with exit code {rc}")

    if expect_passed is not None or min_passed is not None:
        matches = TEST_RESULT_RE.findall(output)
        if not matches:
            summary.append(f"- **{name}**: FAILED (no libtest summary line found)")
            raise RuntimeError(f"Step `{name}` produced no libtest `test result:` summary")
        total_passed = sum(int(m[1]) for m in matches)
        total_failed = sum(int(m[2]) for m in matches)
        if total_failed != 0:
            summary.append(f"- **{name}**: FAILED ({total_failed} failed tests)")
            raise RuntimeError(f"Step `{name}` reported {total_failed} failed tests")
        if expect_passed is not None and total_passed != expect_passed:
            summary.append(
                f"- **{name}**: FAILED (expected {expect_passed} passed, got {total_passed})"
            )
            raise RuntimeError(
                f"Step `{name}` executed {total_passed} passed tests, expected {expect_passed}"
            )
        if min_passed is not None and total_passed < min_passed:
            summary.append(
                f"- **{name}**: FAILED (expected >= {min_passed} passed, got {total_passed})"
            )
            raise RuntimeError(
                f"Step `{name}` executed {total_passed} passed tests, expected >= {min_passed}"
            )
        summary.append(f"- **{name}**: OK ({total_passed} passed, 0 failed, {elapsed:.1f}s)")
    else:
        summary.append(f"- **{name}**: OK ({elapsed:.1f}s)")
    return output


def build_unit_test_binaries(
    packages: tuple[str, ...],
    log_dir: pathlib.Path,
    summary: list[str],
) -> dict[str, str]:
    name = "build-unit-test-binaries"
    cmd = [
        "cargo",
        "test",
        "--locked",
        "--manifest-path",
        "native/Cargo.toml",
        "--lib",
        "--no-run",
        "--message-format=json-render-diagnostics",
    ]
    for pkg in packages:
        cmd.extend(["-p", pkg])

    print(f"::group::{name}", flush=True)
    print(f"+ {' '.join(cmd)}", flush=True)
    t0 = time.monotonic()
    binaries: dict[str, str] = {}
    log_lines: list[str] = []
    with subprocess.Popen(
        cmd,
        cwd=REPO_ROOT,
        text=True,
        encoding="utf-8",
        errors="replace",
        stdout=subprocess.PIPE,
    ) as proc:
        assert proc.stdout is not None
        for line in proc.stdout:
            stripped = line.strip()
            if not stripped.startswith("{"):
                if stripped:
                    log_lines.append(line)
                    sys.stdout.write(line)
                    sys.stdout.flush()
                continue
            event = json.loads(stripped)
            if (
                event.get("reason") == "compiler-artifact"
                and event.get("executable")
                and event.get("profile", {}).get("test")
            ):
                binaries[event["target"]["name"]] = event["executable"]
        rc = proc.wait()
    elapsed = time.monotonic() - t0
    (log_dir / f"{name}.log").write_text("".join(log_lines), encoding="utf-8")
    print("::endgroup::", flush=True)

    if rc != 0:
        summary.append(f"- **{name}**: FAILED (exit {rc}, {elapsed:.1f}s)")
        raise RuntimeError(f"Unified unit-test build failed with exit code {rc}")
    missing = [pkg for pkg in packages if pkg not in binaries]
    if missing:
        raise RuntimeError(f"Missing unit-test executables for: {missing} (got {binaries})")
    summary.append(f"- **{name}**: OK ({len(binaries)} binaries, {elapsed:.1f}s)")
    return binaries


def list_binary_tests(binary: str, *, ignored: bool = False) -> list[str]:
    cmd = [binary, "--list"]
    if ignored:
        cmd.append("--ignored")
    out = subprocess.check_output(cmd, cwd=REPO_ROOT, text=True, encoding="utf-8")
    return [
        row.removesuffix(": test")
        for row in out.splitlines()
        if row.endswith(": test")
    ]


def pick_exact_suffixes(all_tests: list[str], required_names: tuple[str, ...], crate: str) -> list[str]:
    picked: list[str] = []
    for req in required_names:
        matches = [t for t in all_tests if t == req or t.endswith(f"::{req}")]
        if len(matches) != 1:
            raise RuntimeError(
                f"Expected exactly 1 test matching `{req}` in `{crate}`, found {len(matches)}: {matches}"
            )
        picked.append(matches[0])
    return picked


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
        run_streaming_step(
            "test-register",
            [sys.executable, "native/test-register.py"],
            log_dir,
            summary,
        )

        # Single unified build for engine, gui, and cli unit tests.
        binaries = build_unit_test_binaries(
            ("smart_explorer_engine", "smart_explorer_gui", "smart_explorer_cli"),
            log_dir,
            summary,
        )

        # M1-M6: Engine Quick Share tests + directly affected daemon regressions.
        engine_bin = binaries["smart_explorer_engine"]
        engine_all = list_binary_tests(engine_bin)
        engine_qs = sorted(t for t in engine_all if "quickshare" in t)
        if len(engine_qs) < 20:
            raise RuntimeError(
                f"Expected >= 20 quickshare tests in smart_explorer_engine, found {len(engine_qs)}"
            )
        engine_regs = pick_exact_suffixes(
            engine_all, ENGINE_REQUIRED_EXACT, "smart_explorer_engine"
        )
        engine_picked = sorted(set(engine_qs + engine_regs))
        run_streaming_step(
            "engine-quickshare-and-regressions",
            [engine_bin, "--exact", "--color", "never", *engine_picked],
            log_dir,
            summary,
            expect_passed=len(engine_picked),
        )

        # M7: Desktop GUI unit + settings regressions + ignored egui layout harness.
        gui_bin = binaries["smart_explorer_gui"]
        gui_all = list_binary_tests(gui_bin)
        gui_exact = pick_exact_suffixes(gui_all, GUI_REQUIRED_EXACT, "smart_explorer_gui")
        gui_settings_regs = sorted(t for t in gui_all if "batches_task_settings_" in t)
        if len(gui_settings_regs) < 2:
            raise RuntimeError(
                f"Expected >= 2 batches_task_settings_ tests in smart_explorer_gui, found {gui_settings_regs}"
            )
        gui_picked = sorted(set(gui_exact + gui_settings_regs))
        run_streaming_step(
            "gui-quickshare-unit-and-settings-regressions",
            [gui_bin, "--exact", "--color", "never", *gui_picked],
            log_dir,
            summary,
            expect_passed=len(gui_picked),
        )

        gui_ignored_all = list_binary_tests(gui_bin, ignored=True)
        gui_harness = pick_exact_suffixes(
            gui_ignored_all, GUI_REQUIRED_IGNORED, "smart_explorer_gui (ignored)"
        )
        run_streaming_step(
            "gui-quickshare-harness",
            [gui_bin, "--ignored", "--exact", "--color", "never", *gui_harness],
            log_dir,
            summary,
            env_extra={"SMART_EXPLORER_GUI_TASK": "1"},
            expect_passed=len(gui_harness),
        )

        # M8: CLI Quick Share + completions + MCP catalog & consent-guard regressions.
        cli_bin = binaries["smart_explorer_cli"]
        cli_all = list_binary_tests(cli_bin)
        cli_qs = sorted(t for t in cli_all if "quickshare" in t)
        if len(cli_qs) < 2:
            raise RuntimeError(
                f"Expected >= 2 quickshare tests in smart_explorer_cli, found {len(cli_qs)}"
            )
        cli_regs = pick_exact_suffixes(cli_all, CLI_REQUIRED_EXACT, "smart_explorer_cli")
        cli_picked = sorted(set(cli_qs + cli_regs))
        run_streaming_step(
            "cli-quickshare-and-regressions",
            [cli_bin, "--exact", "--color", "never", *cli_picked],
            log_dir,
            summary,
            expect_passed=len(cli_picked),
        )

        # M9: Program-level `se quickshare` binary integration test.
        run_streaming_step(
            "program-quickshare-task",
            [
                "cargo",
                "test",
                "--locked",
                "--manifest-path",
                "native/Cargo.toml",
                "-p",
                "smart_explorer",
                "--test",
                "quickshare_task",
                "--",
                "--color",
                "never",
            ],
            log_dir,
            summary,
            min_passed=1,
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
