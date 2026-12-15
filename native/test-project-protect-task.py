#!/usr/bin/env python3
"""Single checked-in task suite for Project Folder Protection + 3-Provider Hooks
(plan `docs/plaene/2026-12-14-projektordner-schutz/plan.md`, M6, Tor 2 T2-17/18).

Entrypoint for `.github/workflows/project-protect-task.yml`:
  --job linux    register parity, rustfmt, strict <500 lines / <50 KiB & core/
                 OS-free (incl. tests) checks, clippy on changed lines since
                 v0.5.226, all `project_protect_task_*` tests (verified
                 individually by name in isolated app-data dir), root trust-chain
                 test in $RUNNER_TEMP via `sudo -n -E`, non-empty affected
                 regression modules (incl. handed-over `screen_viewer_hang_task_tests`),
                 narrow affected-crates compile check.
  --job windows  all `project_protect_task_*` tests (verified individually by
                 name in isolated app-data dir), Windows admin DACL/Junction/Lock
                 negative test in $RUNNER_TEMP, non-empty affected regression
                 modules (incl. `screen_viewer_hang_task_tests`).
  --job android  narrow Android NDK bridge check (dependency tree + arm64-v8a /
                 x86_64 `cargo ndk check` of `smart_explorer_android`).
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil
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
    "project_protect_task_mcp_guarded_backend_workers_update_move_and_undo",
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

EXPECTED_PROJECT_GUARD_LEGACY = [
    "project_sync_task_guard_refuses_writes_outside_the_work_folders_of_an_order",
    "project_sync_task_guard_runs_writes_without_an_order_with_the_hint",
    "project_sync_task_guard_masks_its_hint_like_the_answer",
    "project_sync_task_guard_checks_the_destination_of_a_copy_and_both_ends_of_a_move",
    "project_sync_task_guard_notes_calls_into_running_orders_for_the_stop_hook",
    "project_sync_task_guard_refuses_writes_while_the_project_list_cannot_be_read",
    "project_sync_task_guard_changes_nothing_without_projects",
]

CORE_OS_FORBIDDEN = re.compile(
    r"\b(?:std::fs|std::os|std::process|libc::|windows_sys::|std::env::var|crate::project::os|super::os)\b"
)
HOT_FILES_MAX_490 = (
    "native/crates/cli/src/cli/mcp/jobs.rs",
    "native/crates/cli/src/cli/mcp/shell_registry.rs",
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


def count_passed_tests(output: str) -> int:
    total = 0
    for m in re.finditer(r"test result: ok\.\s+(\d+)\s+passed;", output):
        total += int(m.group(1))
    return total


def isolated_test_env() -> tuple[dict[str, str], Path]:
    data_dir = Path(tempfile.mkdtemp(prefix="se-pp-data-"))
    env = dict(os.environ)
    if WINDOWS:
        env["LOCALAPPDATA"] = str(data_dir)
    else:
        env["XDG_DATA_HOME"] = str(data_dir)
    return env, data_dir


def stage_static_gates(results: Results, log_root: Path) -> None:
    reg = run_cmd([sys.executable, "native/test-register.py"], ROOT, log_root / "register.log")
    results.record("gate", "test-register.py 1:1 parity", reg.returncode == 0, reg.stdout[-1500:])

    rs_files = changed_rs_files()
    oversized = []
    for path in rs_files:
        text = path.read_text(encoding="utf-8", errors="replace")
        nlines = len(text.splitlines())
        nbytes = path.stat().st_size
        rel = path.relative_to(ROOT).as_posix()
        limit = 490 if rel in HOT_FILES_MAX_490 else 500
        if nlines >= limit or nbytes >= 50 * 1024:
            oversized.append(f"{rel} ({nlines} lines >= {limit} or {nbytes} bytes >= 51200)")
    results.record(
        "gate",
        f"changed .rs files strictly <500 lines (<490 hot) & <50 KiB ({len(rs_files)} files)",
        not oversized,
        "; ".join(oversized),
    )

    core_dir = ROOT / "native/crates/engine/src/project/core"
    core_violations = []
    for p in sorted(core_dir.glob("*.rs")):
        for idx, line in enumerate(p.read_text(encoding="utf-8").splitlines(), 1):
            if line.lstrip().startswith("//"):
                continue
            if CORE_OS_FORBIDDEN.search(line):
                core_violations.append(f"{p.name}:{idx}: {line.strip()}")
    results.record(
        "gate",
        "project/core/ (incl. tests) remains OS-free",
        not core_violations,
        "\n".join(core_violations),
    )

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
            "-p", "smart_explorer_storage", "-p", "smart_explorer_engine",
            "-p", "smart_explorer_cli",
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

    test_env, data_dir = isolated_test_env()
    try:
        # 1. Engine `project_protect_task_` tests (explicit per-test check).
        eng_expected = EXPECTED_ENGINE_COMMON + ([] if WINDOWS else EXPECTED_ENGINE_LINUX)
        eng_run = run_cmd(
            [str(engine_bin), "project_protect_task_"],
            NATIVE,
            log_root / "engine-protect.log",
            env=test_env,
        )
        eng_missing = verify_test_names(eng_run.stdout, eng_expected)
        results.record(
            "unit",
            f"engine project_protect_task_* ({len(eng_expected)} explicit cases)",
            eng_run.returncode == 0 and not eng_missing,
            f"missing={eng_missing}\n{eng_run.stdout[-1500:]}",
        )

        # 2. CLI `project_protect_task_` tests (explicit per-test check).
        cli_run = run_cmd(
            [str(cli_bin), "project_protect_task_"],
            NATIVE,
            log_root / "cli-protect.log",
            env=test_env,
        )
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
                 f"project::os::protect_os_trust_tests::{LINUX_ROOT_IGNORED}"],
                NATIVE,
                log_root / "linux-root-trust.log",
                env=test_env,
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
                 f"project::os::protect_os_trust_tests::{WINDOWS_ADMIN_IGNORED}"],
                NATIVE,
                log_root / "windows-admin-dacl.log",
                env=test_env,
            )
            miss = verify_test_names(priv.stdout, [WINDOWS_ADMIN_IGNORED])
            results.record(
                "privileged",
                f"Windows admin DACL/Junction/Lock test ({WINDOWS_ADMIN_IGNORED})",
                priv.returncode == 0 and not miss,
                f"missing={miss}\n{priv.stdout[-1500:]}",
            )

        # 4. Affected legacy regression modules (skipping `project_protect_task_` so
        #    regressions cannot trivially pass via the new task tests, and explicitly
        #    verifying all 7 legacy `project_sync_task_guard_*` names; Tor 2 R2-5/R2-13!).
        for label, binary, filt, skip_new, required_names in [
            ("engine masks:: regressions", engine_bin, "masks::", True, []),
            ("engine project:: regressions", engine_bin, "project::", True, []),
            ("cli hook:: regressions", cli_bin, "hook::", True, []),
            (
                "cli mcp::project_guard legacy regressions",
                cli_bin,
                "mcp::project_guard::tests::",
                False,
                EXPECTED_PROJECT_GUARD_LEGACY,
            ),
            ("cli mcp::shell_ regressions", cli_bin, "mcp::shell_", True, []),
            ("cli mcp::patch_ regressions", cli_bin, "mcp::patch_", True, []),
            ("cli mcp::replace_ regressions", cli_bin, "mcp::replace_", True, []),
            ("cli mcp::mask_layer regressions", cli_bin, "mcp::mask_layer", True, []),
            ("cli mcp::exec_session_job regressions", cli_bin, "mcp::exec_session_job", True, []),
            ("cli project_cli:: regressions", cli_bin, "project_cli::", True, []),
            (
                "gui screen_viewer_hang_task_tests (070be157)",
                gui_bin,
                "screen_viewer_hang_task_tests::",
                False,
                EXPECTED_SCREEN_HANG,
            ),
        ]:
            slug = re.sub(r"[^a-z0-9]+", "-", label.lower()).strip("-")
            cmd = [str(binary), filt]
            if skip_new:
                cmd.extend(["--skip", "project_protect_task_"])
            if "project" in label:
                cmd.append("--test-threads=1")
            r = run_cmd(cmd, NATIVE, log_root / f"reg-{slug}.log", env=test_env)
            passed = count_passed_tests(r.stdout)
            missing = verify_test_names(r.stdout, required_names) if required_names else []
            extra_ok = passed > 0 and not missing
            results.record(
                "regression",
                label,
                r.returncode == 0 and extra_ok,
                f"passed={passed} missing={missing}\n{r.stdout[-1500:]}",
            )
    finally:
        shutil.rmtree(data_dir, ignore_errors=True)


def job_linux(results: Results, log_root: Path) -> None:
    stage_static_gates(results, log_root)
    stage_unit_and_privileged(results, log_root)
    # Narrow compile check of affected crates only (Tor 2 T2-17).
    chk = run_cmd(
        [
            "cargo", "check", "--locked",
            "-p", "smart_explorer_storage",
            "-p", "smart_explorer_engine",
            "-p", "smart_explorer_cli",
            "-p", "smart_explorer_gui",
            "-p", "smart_explorer_mobile",
            "--all-targets",
        ],
        NATIVE,
        log_root / "affected-crates-check.log",
    )
    results.record(
        "compile",
        "affected crates check (storage/engine/cli/gui/mobile)",
        chk.returncode == 0,
        chk.stdout[-1500:],
    )


def job_windows(results: Results, log_root: Path) -> None:
    stage_unit_and_privileged(results, log_root)


def job_android(results: Results, log_root: Path) -> None:
    # Narrow NDK bridge compile check only (no APK/Gradle/JVM build; Tor 2 T2-17).
    script = r"""
set -Eeuo pipefail
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}"
[[ -n "$sdk" && -d "$sdk" ]] || { echo "ANDROID_HOME missing" >&2; exit 1; }
version="$(tr -d '[:space:]' < android/ndk-version)"
ndk_home="$sdk/ndk/$version"
if [[ ! -f "$ndk_home/source.properties" ]]; then
  sdkmanager="$sdk/cmdline-tools/latest/bin/sdkmanager"
  [[ -x "$sdkmanager" ]] || sdkmanager="$(command -v sdkmanager)"
  set +o pipefail
  yes | "$sdkmanager" --licenses >/dev/null
  yes | "$sdkmanager" --install "ndk;$version"
  set -o pipefail
fi
export ANDROID_NDK_HOME="$ndk_home"
if ! cargo ndk --version 2>/dev/null | grep -q '4\.1\.2'; then
  cargo install cargo-ndk --locked --version 4.1.2
fi
for target in aarch64-linux-android x86_64-linux-android; do
  rustup target list --installed | grep -qx "$target" || rustup target add "$target"
  tree="$(cd native && cargo tree --locked --target "$target" -e normal -p smart_explorer_android --prefix none --format '{p}')"
  names="$(awk '{ print $1 }' <<<"$tree" | sort -u)"
  forbidden="$(grep -xE 'smart_explorer_gui|smart_explorer_cli|eframe|egui_extras|winit|rfd|trash|zbus' <<<"$names" || true)"
  [[ -z "$forbidden" ]] || { echo "$target contains forbidden crates: $forbidden" >&2; exit 1; }
  for req in smart_explorer smart_explorer_mobile smart_explorer_engine; do
    grep -qx "$req" <<<"$names" || { echo "$target lacks $req" >&2; exit 1; }
  done
done
(cd native && cargo ndk -t arm64-v8a --platform 30 check --locked -p smart_explorer_android)
(cd native && cargo ndk -t x86_64 --platform 30 check --locked -p smart_explorer_android)
"""
    ran = run_cmd(["bash", "-c", script], ROOT, log_root / "android-ndk-check.log", timeout=3600)
    results.record(
        "android",
        "NDK bridge dependency tree + arm64-v8a/x86_64 cargo ndk check",
        ran.returncode == 0,
        ran.stdout[-2500:],
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--job", choices=("linux", "windows", "android"), required=True)
    parser.add_argument("--log-root", required=True)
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
            job_android(results, log_root)
    except Exception:  # noqa: BLE001
        import traceback
        results.record(args.job, "unhandled exception", False, traceback.format_exc()[-2000:])
    return results.write(f"project-protect-task: {args.job}")


if __name__ == "__main__":
    sys.exit(main())
