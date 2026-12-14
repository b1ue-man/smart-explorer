#!/usr/bin/env python3
"""Single checked-in task suite for Project Folder Protection + 3-Provider Hooks
(plan `docs/plaene/2026-12-14-projektordner-schutz/plan.md`, M6).

Entrypoint for `.github/workflows/project-protect-task.yml`:
  --job linux    register parity, rustfmt, file-size & core/ OS-free checks,
                 clippy on changed lines since v0.5.226, all `project_protect_task_*`
                 tests (verified individually by name), root trust-chain test in
                 $RUNNER_TEMP via `sudo -n -E`, affected regression modules
                 (incl. handed-over `screen_viewer_hang_task_tests`), workspace check.
  --job windows  all `project_protect_task_*` tests (verified individually by name),
                 Windows admin DACL/Junction/Lock negative test in $RUNNER_TEMP,
                 affected regression modules (incl. `screen_viewer_hang_task_tests`).
  --job android  Android NDK bridge compile check (`android/test-android-task.sh android-build`).
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

NATIVE = Path(__file__).resolve().parent
ROOT = NATIVE.parent
WINDOWS = os.name == "nt"
BASELINE_TAG = "v0.5.226"

EXPECTED_ENGINE_COMMON = [
    "project_protect_task_modes_ordering_parsing_and_record_defaults",
    "project_protect_task_lexical_overlap_reach_and_glob_matching",
    "project_protect_task_weakening_and_target_bound_confirm_digest",
    "project_protect_task_apply_doc_mutation_lock_old_check_and_no_loss",
    "project_protect_task_shell_scan_posix_cd_fallback_quoting_and_redirects",
    "project_protect_task_shell_scan_archives_inline_scripts_and_budget",
    "project_protect_task_se_admin_refusal_parity_and_protect_commands",
    "project_protect_task_path_id_symlinks_new_child_and_dangling_target",
    "project_protect_task_path_id_evaluate_shell_and_mask_adapter_parity",
    "project_protect_task_binding_conflict_and_view_authorization",
    "project_protect_task_control_planes_and_view_work_dir_exemption",
]
EXPECTED_ENGINE_LINUX = ["project_protect_task_linux_trust_chain_nonroot_and_negative_cases"]
LINUX_ROOT_IGNORED = "project_protect_task_linux_root_trust_chain_in_runner_temp"
WINDOWS_ADMIN_IGNORED = "project_protect_task_windows_admin_dacl_junction_and_lock_negatives"

EXPECTED_CLI = [
    "project_protect_task_agy_install_uninstall_status_and_disabled_flag",
    "project_protect_task_agy_hook_wire_format_and_mask_lockdown_rules",
    "project_protect_task_agy_stop_hook_termination_and_continuation",
    "project_protect_task_three_providers_four_modes_five_workstates",
    "project_protect_task_mcp_always_allowed_and_unreadable_fail_closed",
    "project_protect_task_pre_skill_shell_run_workflow_and_host_continuations",
    "project_protect_task_hook_control_planes_and_isolated_home",
    "project_protect_task_mcp_file_write_patch_replace_transfer_and_local_binding",
    "project_protect_task_mcp_project_and_se_cli_action_parity",
    "project_protect_task_mcp_shell_port_binding_and_job_input",
    "project_protect_task_cli_protect_partial_and_unverified_errors",
    "project_protect_task_cli_confirm_change_target_binding_and_elevated_wire",
    "project_protect_task_cli_protect_status_per_host_and_gaps",
]

EXPECTED_SCREEN_HANG = [
    "screen_task_viewer_status_text_and_presented_do_not_deadlock",
    "screen_task_viewer_decode_thread_never_blocks_on_stalled_ipc_send",
    "screen_task_viewer_direct_detach_clears_owner_and_avoids_held_poisoning",
    "screen_task_viewer_direct_steady_frame_suppresses_redundant_wake",
]

CORE_OS_FORBIDDEN = re.compile(
    r"\b(?:std::fs|std::os|std::process|libc::|windows_sys::|std::env::var)"
)


class Results:
    def __init__(self, log_root: Path):
        self.log_root = log_root
        self.rows: list[dict] = []

    def record(self, stage: str, check: str, ok: bool, detail: str = "") -> None:
        self.rows.append({"stage": stage, "check": check, "ok": bool(ok), "detail": detail})
        status = "PASS" if ok else "FAIL"
        print(f"[{status}] {stage}: {check}", flush=True)
        if detail and not ok:
            print(detail[:2500], flush=True)

    def write(self, title: str) -> int:
        (self.log_root / "summary.json").write_text(
            json.dumps({"title": title, "results": self.rows}, indent=2), encoding="utf-8"
        )
        lines = [f"## {title}", "", "| Status | Stage | Check | Detail |", "|---|---|---|---|"]
        for r in self.rows:
            d = r["detail"].replace("\n", " ").replace("|", "/")[:240]
            lines.append(f"| {'PASS' if r['ok'] else 'FAIL'} | {r['stage']} | {r['check']} | {d} |")
        (self.log_root / "summary.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
        return 0 if all(r["ok"] for r in self.rows) else 1


def run_cmd(cmd: list[str], cwd: Path, log_file: Path, env: dict | None = None, timeout: int = 3600):
    print(f"+ {' '.join(cmd)}", flush=True)
    proc = subprocess.run(
        cmd,
        cwd=cwd,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=timeout,
    )
    log_file.write_text(proc.stdout, encoding="utf-8")
    return proc


def changed_rs_files() -> list[Path]:
    out = subprocess.check_output(
        ["git", "diff", "--name-only", "--diff-filter=ACMR", f"{BASELINE_TAG}..HEAD", "--", "*.rs"],
        cwd=ROOT,
        text=True,
        encoding="utf-8",
    )
    return [ROOT / p.strip() for p in out.splitlines() if p.strip()]


def changed_lines_by_file() -> dict[str, set[int]]:
    diff = subprocess.check_output(
        ["git", "diff", "-U0", f"{BASELINE_TAG}..HEAD", "--", "native/"],
        cwd=ROOT,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    by_file: dict[str, set[int]] = {}
    current: str | None = None
    for line in diff.splitlines():
        if line.startswith("+++ b/"):
            current = line[6:]
            by_file.setdefault(current, set())
        elif current and line.startswith("@@ "):
            m = re.search(r"\+(\d+)(?:,(\d+))?", line)
            if m:
                start = int(m.group(1))
                count = int(m.group(2)) if m.group(2) is not None else 1
                for n in range(start, start + count):
                    by_file[current].add(n)
    return by_file


def verify_test_names(output: str, expected: list[str]) -> list[str]:
    missing = []
    for name in expected:
        if not re.search(rf"(?:^|::){re.escape(name)}\s+\.\.\.\s+ok\b", output, re.MULTILINE):
            missing.append(name)
    return missing


def stage_static_gates(results: Results, log_root: Path) -> None:
    reg = run_cmd([sys.executable, "native/test-register.py"], ROOT, log_root / "register.log")
    results.record("gate", "test-register.py 1:1 parity", reg.returncode == 0, reg.stdout[-1500:])

    rs_files = changed_rs_files()
    oversized = []
    for path in rs_files:
        text = path.read_text(encoding="utf-8", errors="replace")
        nlines = len(text.splitlines())
        nbytes = path.stat().st_size
        if nlines > 500 or nbytes > 50 * 1024:
            oversized.append(f"{path.relative_to(ROOT)} ({nlines} lines, {nbytes} bytes)")
    results.record(
        "gate",
        f"changed .rs files within <500 lines / <50 KiB ({len(rs_files)} files)",
        not oversized,
        "; ".join(oversized),
    )

    core_dir = ROOT / "native/crates/engine/src/project/core"
    core_violations = []
    for p in sorted(core_dir.glob("*.rs")):
        if p.name.endswith("_tests.rs"):
            continue
        for idx, line in enumerate(p.read_text(encoding="utf-8").splitlines(), 1):
            if line.lstrip().startswith("//"):
                continue
            if CORE_OS_FORBIDDEN.search(line):
                core_violations.append(f"{p.name}:{idx}: {line.strip()}")
    results.record("gate", "project/core/ remains OS-free", not core_violations, "\n".join(core_violations))

    if rs_files:
        fmt_bad = []
        for path in rs_files:
            proc = subprocess.run(
                ["rustfmt", "--edition", "2021", "--check"],
                input=path.read_text(encoding="utf-8", errors="replace"),
                cwd=ROOT,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=120,
            )
            if proc.returncode != 0:
                fmt_bad.append(f"{path.relative_to(ROOT)}:\n{proc.stdout[:400]}")
        (log_root / "rustfmt.log").write_text("\n".join(fmt_bad), encoding="utf-8")
        results.record("gate", "rustfmt --check on changed .rs files", not fmt_bad, "\n".join(fmt_bad[:10]))

    changed = changed_lines_by_file()
    clip = run_cmd(
        [
            "cargo", "clippy", "--locked",
            "-p", "smart_explorer_engine", "-p", "smart_explorer_cli", "-p", "smart_explorer_gui",
            "--lib", "--tests", "--message-format", "short", "--", "--cap-lints", "warn",
        ],
        NATIVE,
        log_root / "clippy.log",
    )
    findings = []
    for line in clip.stdout.replace("\\", "/").splitlines():
        m = re.match(r"^(crates/[^:]+):(\d+):\d+: (error|warning)", line)
        if m and int(m.group(2)) in changed.get("native/" + m.group(1), ()):
            findings.append(line)
    results.record(
        "gate",
        f"clippy compiles cleanly with 0 findings on changed lines since {BASELINE_TAG}",
        clip.returncode == 0 and not findings,
        "\n".join(findings[:40]) or clip.stdout[-1500:],
    )


def build_and_find_test_bin(package: str, log_file: Path) -> Path:
    proc = run_cmd(
        [
            "cargo", "test", "--locked", "--no-run", "-p", package, "--lib",
            "--message-format=json-render-diagnostics",
        ],
        NATIVE,
        log_file,
    )
    if proc.returncode != 0:
        raise RuntimeError(f"failed to compile test binary for {package}:\n{proc.stdout[-2000:]}")
    for line in proc.stdout.splitlines():
        if not line.startswith("{"):
            continue
        row = json.loads(line)
        if row.get("reason") == "compiler-artifact" and row.get("executable"):
            if row.get("target", {}).get("kind") == ["lib"] and row.get("profile", {}).get("test"):
                return Path(row["executable"])
    raise RuntimeError(f"could not locate lib test binary for {package}")


def stage_unit_and_privileged(results: Results, log_root: Path) -> None:
    engine_bin = build_and_find_test_bin("smart_explorer_engine", log_root / "build-engine-test.log")
    cli_bin = build_and_find_test_bin("smart_explorer_cli", log_root / "build-cli-test.log")
    gui_bin = build_and_find_test_bin("smart_explorer_gui", log_root / "build-gui-test.log")

    # 1. Engine `project_protect_task_` tests (explicit per-test check).
    eng_expected = EXPECTED_ENGINE_COMMON + ([] if WINDOWS else EXPECTED_ENGINE_LINUX)
    eng_run = run_cmd([str(engine_bin), "project_protect_task_"], NATIVE, log_root / "engine-protect.log")
    eng_missing = verify_test_names(eng_run.stdout, eng_expected)
    results.record(
        "unit",
        f"engine project_protect_task_* ({len(eng_expected)} explicit cases)",
        eng_run.returncode == 0 and not eng_missing,
        f"missing={eng_missing}\n{eng_run.stdout[-1500:]}",
    )

    # 2. CLI `project_protect_task_` tests (explicit per-test check).
    cli_run = run_cmd([str(cli_bin), "project_protect_task_"], NATIVE, log_root / "cli-protect.log")
    cli_missing = verify_test_names(cli_run.stdout, EXPECTED_CLI)
    results.record(
        "unit",
        f"cli project_protect_task_* ({len(EXPECTED_CLI)} explicit cases)",
        cli_run.returncode == 0 and not cli_missing,
        f"missing={cli_missing}\n{cli_run.stdout[-1500:]}",
    )

    # 3. Privileged OS trust-chain test in isolated $RUNNER_TEMP (never /etc or %ProgramData%).
    if not WINDOWS:
        priv = run_cmd(
            ["sudo", "-n", "-E", str(engine_bin), "--ignored", "--exact",
             f"project::os::protect_os_tests::{LINUX_ROOT_IGNORED}"],
            NATIVE,
            log_root / "linux-root-trust.log",
        )
        miss = verify_test_names(priv.stdout, [LINUX_ROOT_IGNORED])
        results.record(
            "privileged",
            f"Linux uid==0 trust-chain test ({LINUX_ROOT_IGNORED})",
            priv.returncode == 0 and not miss,
            f"missing={miss}\n{priv.stdout[-1500:]}",
        )
    else:
        priv = run_cmd(
            [str(engine_bin), "--ignored", "--exact",
             f"project::os::protect_os_tests::{WINDOWS_ADMIN_IGNORED}"],
            NATIVE,
            log_root / "windows-admin-dacl.log",
        )
        miss = verify_test_names(priv.stdout, [WINDOWS_ADMIN_IGNORED])
        results.record(
            "privileged",
            f"Windows admin DACL/Junction/Lock test ({WINDOWS_ADMIN_IGNORED})",
            priv.returncode == 0 and not miss,
            f"missing={miss}\n{priv.stdout[-1500:]}",
        )

    # 4. Affected regression modules (Masks, Project Sync, Agent Views, Hooks, MCP Guards, Screen Hang).
    for label, binary, filt in [
        ("engine masks:: regressions", engine_bin, "masks::"),
        ("engine project:: regressions", engine_bin, "project::"),
        ("cli hook:: regressions", cli_bin, "hook::"),
        ("cli mcp::project/shell/patch/replace regressions", cli_bin, "mcp::project_"),
        ("cli project_cli:: regressions", cli_bin, "project_cli::"),
        ("gui screen_viewer_hang_task_tests (070be157)", gui_bin, "screen_viewer_hang_task_tests::"),
    ]:
        r = run_cmd([str(binary), filt], NATIVE, log_root / f"reg-{re.sub(r'[^a-z0-9]+', '-', label.lower())}.log")
        extra_ok = True
        if "screen_viewer_hang_task_tests" in label:
            extra_ok = not verify_test_names(r.stdout, EXPECTED_SCREEN_HANG)
        results.record("regression", label, r.returncode == 0 and extra_ok, r.stdout[-1500:])


def job_linux(results: Results, log_root: Path) -> None:
    stage_static_gates(results, log_root)
    stage_unit_and_privileged(results, log_root)
    ws = run_cmd(
        ["cargo", "check", "--locked", "--workspace", "--exclude", "smart_explorer_android", "--all-targets"],
        NATIVE,
        log_root / "workspace-check.log",
    )
    results.record("workspace", "full workspace check (incl. gui + mobile)", ws.returncode == 0, ws.stdout[-1500:])


def job_windows(results: Results, log_root: Path) -> None:
    stage_unit_and_privileged(results, log_root)


def job_android(results: Results, log_root: Path, out: Path) -> None:
    env = dict(os.environ, SMART_EXPLORER_TASK_LOG_ROOT=str(log_root))
    ran = run_cmd(
        ["bash", "android/test-android-task.sh", "android-build", "--out", str(out)],
        ROOT,
        log_root / "android-build.log",
        env=env,
        timeout=7200,
    )
    results.record("android", "NDK bridge check + APK + JVM tests", ran.returncode == 0, ran.stdout[-2500:])


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--job", choices=("linux", "windows", "android"), required=True)
    parser.add_argument("--log-root", required=True)
    parser.add_argument("--out", help="android APK output dir")
    args = parser.parse_args()
    log_root = Path(args.log_root).resolve()
    log_root.mkdir(parents=True, exist_ok=True)
    results = Results(log_root)
    try:
        if args.job == "linux":
            job_linux(results, log_root)
        elif args.job == "windows":
            job_windows(results, log_root)
        else:
            out = Path(args.out).resolve() if args.out else Path(tempfile.mkdtemp(prefix="se-pp-apk-"))
            job_android(results, log_root, out)
    except Exception as error:  # noqa: BLE001
        import traceback
        results.record(args.job, "unhandled exception", False, traceback.format_exc()[-2000:])
    return results.write(f"project-protect-task: {args.job}")


if __name__ == "__main__":
    sys.exit(main())
