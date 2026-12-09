#!/usr/bin/env python3
"""One remote-only task suite of the batch "Project Sync" (plan
docs/plaene/2026-12-08-project-sync/plan.md, milestones M1-M10, suite entry of M11).

Run only on GitHub Actions (.github/workflows/project-sync-task.yml); never on the workstation
(AGENTS.md). Development profile only; never `--release`, installer, feed or release workflow.
The suite loads the helpers of native/test-speed-setup-task.py (process runner, test list,
outcome parser, rustfmt on changed lines) and re-points their constants to this batch
(`BASELINE_TAG`, `PREFIXES`, `MOVED`, `AFFECTED`), as native/test-sync-abgleich-task.py does.

Jobs (--job):
  gate        (Linux, Windows) clippy on the library, binary and test targets of the workspace with the
              lints capped at warnings (`--cap-lints warn`, so a denied finding in an unchanged file does not stop
              the crates above it): compile errors and any exit code but 0 fail, findings fail only on lines
              changed since v0.5.220.
              Linux only, in addition: the test register is complete (native/test-register.py),
              rustfmt (stdin mode) on the changed lines, and the size rule of AGENTS.md for every
              changed Rust source (a new file under 500 lines and 50 KiB; a file that had at most
              500 lines keeps at most 500; an already oversized file gets at most 4 lines beyond
              module wiring (`mod`, `use`, `#[path]`, `#[cfg]`), the plan's exception for
              cli/src/cli/mod.rs)
  functional  (Linux, Windows) the library tests of the workspace crates (development profile,
              isolated app data): every test function named `project_sync_task_` in the sources is
              in the test list (unless gated to the other platform) and passes; then every test of
              the directly affected modules (project, bisync, syncjobs, daemon, share, masks,
              connect, vfs scheme, cli, mobile, app). A failing test of those modules counts only
              when v0.5.220 passes the same selection's test (built from a git worktree); the
              ignored `project_sync_task_` tests that need this job's environment (isolated app
              data, SMART_EXPLORER_COPY_PASTE_TASK=1, Suite project-sync-task) run by name and pass
  android     (Linux) the Android build stage of android/test-android-task.sh (NDK check of the
              bridge with the new `project.*` domain, APKs with the Kotlin page "Projekte", JVM unit
              tests); a JVM test class whose file name contains "ProjectSync" must have run green

Each job writes summary.json and summary.md into --log-root; exit code 1 when a check failed.
"""
import argparse
import importlib.util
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
BASELINE_TAG = "v0.5.220"
TEST_PREFIX = "project_sync_task_"
AFFECTED = ("project::", "bisync::", "syncjobs::", "daemon::", "share::", "masks::", "connect::",
            "vfs::core::scheme", "cli::", "mobile::", "app::")
OVERSIZE_GROWTH = 4
NEW_FILE_LINES = 500
NEW_FILE_BYTES = 50 * 1024
# `--cap-lints warn`: a finding Clippy denies by default in an unchanged file (`never_loop` in
# masks/core/views.rs, `not_unsafe_ptr_arg_deref` in core's Windows access fixtures) would stop that crate and
# leave every crate above it unlinted (suite run 48181885213, Tor 2 RS1-B-02); capped, it is a warning like any
# other, and only a finding on a changed line fails.
CLIPPY_RUNS = (
    ["clippy", "--locked", "--workspace", "--exclude", "smart_explorer_android", "--exclude", "smart_explorer",
     "--lib", "--tests", "--message-format", "short", "--", "--cap-lints", "warn"],
    ["clippy", "--locked", "-p", "smart_explorer", "--lib", "--bins", "--tests", "--message-format", "short",
     "--", "--cap-lints", "warn"],
)


def _load_speed():
    spec = importlib.util.spec_from_file_location("speed_setup_task", NATIVE / "test-speed-setup-task.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


speed = _load_speed()
ai = speed.ai
ensure = ai.ensure
# The helpers of the earlier suite read these module constants at call time.
speed.BASELINE_TAG = BASELINE_TAG
speed.PREFIXES = (TEST_PREFIX,)
speed.MOVED = ()
speed.AFFECTED = AFFECTED

run = speed.run
leaf = speed.leaf


def short(ran, size=1500):
    return speed.redact((ran.stdout + "\n" + ran.stderr)[-size:])


def changed_rust_files():
    """(path relative to the repository, status letter) of every Rust file changed since the baseline."""
    ran = run(["git", "diff", "--name-status", "--no-renames", BASELINE_TAG, "HEAD", "--",
               "native/crates", "native/src", "native/tests"], cwd=ROOT, timeout=300)
    ensure(ran.ok, f"git diff {BASELINE_TAG}: {short(ran)}")
    files = []
    for line in ran.stdout.splitlines():
        status, _, path = line.partition("\t")
        if path.endswith(".rs") and status[:1] in ("A", "M"):
            files.append((path, status[:1]))
    return files


def base_line_count(path):
    ran = run(["git", "show", f"{BASELINE_TAG}:{path}"], cwd=ROOT, timeout=120)
    return ran.stdout.count("\n") if ran.ok else None


WIRING = re.compile(r"^\s*(#\[(cfg|path)\b[^\]]*\]|(pub(\([^)]*\))?\s+)?(mod\s+\w+|use\s+[^;]+);|//.*)?\s*$")


def added_code_lines(path):
    """Lines the batch added to `path` that are more than module wiring (`mod`, `use`, `#[path]`, `#[cfg]`,
    comments, blank lines)."""
    ran = run(["git", "diff", "-U0", "--no-color", BASELINE_TAG, "--", path], cwd=ROOT, timeout=120)
    return [line[1:] for line in ran.stdout.splitlines()
            if line.startswith("+") and not line.startswith("+++") and not WIRING.match(line[1:])]


# --------------------------------------------------------------------------- job gate

def stage_register(results, log_root):
    ran = run([sys.executable, str(NATIVE / "test-register.py")], cwd=ROOT, timeout=600,
              log=log_root / "register.log")
    results.record("register", "docs/tests/register.tsv names every Rust and Kotlin test exactly once "
                   "(native/test-register.py)", ran.ok, "" if ran.ok else short(ran, 3000))


def stage_sizes(results):
    problems, checked = [], 0
    for path, status in changed_rust_files():
        file = ROOT / path
        if not file.is_file():
            continue
        checked += 1
        data = file.read_bytes()
        lines = data.count(b"\n")
        before = None if status == "A" else base_line_count(path)
        if before is None:
            if lines >= NEW_FILE_LINES or len(data) >= NEW_FILE_BYTES:
                problems.append(f"{path}: new file with {lines} lines, {len(data)} bytes")
        elif before <= NEW_FILE_LINES and lines > NEW_FILE_LINES:
            problems.append(f"{path}: {before} -> {lines} lines (over {NEW_FILE_LINES})")
        elif before > NEW_FILE_LINES and lines > before:
            code = added_code_lines(path)
            if len(code) > OVERSIZE_GROWTH:
                problems.append(f"{path}: oversized file ({before} -> {lines} lines) got {len(code)} lines "
                                f"beyond module wiring (at most {OVERSIZE_GROWTH}): " + " | ".join(code[:6])[:400])
    results.record("size", f"size rule of AGENTS.md on {checked} changed Rust files", not problems,
                   "\n".join(problems))


def stage_clippy(results, log_root):
    changed = speed.changed_lines(BASELINE_TAG)
    output, statuses = [], []
    for arguments in CLIPPY_RUNS:
        ran = run(["cargo", *arguments], cwd=NATIVE, timeout=4 * 3600, log=log_root / "clippy.log")
        statuses.append(ran.code)
        output.extend(ran.output.replace("\\", "/").splitlines())
    errors = [line for line in output if re.match(r"(\S+:\d+:\d+: )?error(\[E\d+\])?:", line)]
    # With the lints capped, any exit code but 0 is a compile error (RS1-B-02).
    results.record("clippy", "the workspace compiles under clippy (library, binaries, tests)",
                   not errors and all(code == 0 for code in statuses),
                   "\n".join(errors[:60]) or f"exit codes {statuses}")
    findings = set()
    for line in output:
        match = re.match(r"^((?:crates/[^/:]+/)?(?:src|tests)/[^:]+):(\d+):\d+: (error|warning)", line)
        if match and int(match.group(2)) in changed.get("native/" + match.group(1), ()):
            findings.add(line.rstrip())
    results.record("clippy", "no clippy finding on a line changed since " + BASELINE_TAG, not findings,
                   "\n".join(sorted(findings)[:80]))


def job_gate(results, log_root):
    if not WINDOWS:
        stage_register(results, log_root)
        stage_sizes(results)
        speed.job_fmt(results, log_root)
    stage_clippy(results, log_root)


# --------------------------------------------------------------------------- job functional

def declared_tests():
    """{test name: (file, attribute text above it)} of every `project_sync_task_` function."""
    found = {}
    pattern = re.compile(r"((?:^[ \t]*#\[[^\n]*\n)*)[ \t]*(?:pub(?:\([^)]*\))? )?(?:async )?fn ("
                         + TEST_PREFIX + r"\w*)\s*\(", re.MULTILINE)
    for path in speed.source_files():
        text = path.read_text(encoding="utf-8", errors="replace")
        for match in pattern.finditer(text):
            found[match.group(2)] = (path, match.group(1), text)
    return found


def module_gates():
    """{folder and file of a crate's top-level module: cfg text} for every `#[cfg(...)] mod name;` in a
    crate's `src/lib.rs` (the module `mobile` compiles only on Android and in unix tests,
    `crates/mobile/src/lib.rs`)."""
    gates = {}
    pattern = re.compile(r"#\[cfg\(([^\n]*)\)\]\s*\n\s*(?:pub(?:\([^)]*\))? )?mod (\w+);")
    for lib in (NATIVE / "crates").glob("*/src/lib.rs"):
        for match in pattern.finditer(lib.read_text(encoding="utf-8", errors="replace")):
            gates[lib.parent / match.group(2)] = match.group(1)
            gates[lib.parent / (match.group(2) + ".rs")] = match.group(1)
    return gates


MODULE_GATES = None


def gated_elsewhere(path, attributes, text):
    """A test this platform does not compile: its own attributes, its file's inner attribute, the gate of
    its crate's top-level module, or its file name another OS."""
    global MODULE_GATES
    if MODULE_GATES is None:
        MODULE_GATES = module_gates()
    other = ("unix", "linux", "not(windows)") if WINDOWS else ("windows", "not(unix)")
    gates = re.findall(r"cfg\(([^\]]*)\)", attributes)
    head = "\n".join(text.splitlines()[:5])
    gates += re.findall(r"#!\[cfg\(([^\]]*)\)\]", head)
    gates += [gate for root, gate in MODULE_GATES.items() if path == root or root in path.parents]
    return any(any(word in gate for word in other) for gate in gates) or \
        any(part in path.name for part in (("linux", "unix") if WINDOWS else ("windows",)))


def stage_listing(results, listed):
    leaves = {leaf(name) for name in listed}
    declared = declared_tests()
    results.record("listing", f"test functions named `{TEST_PREFIX}` exist in the sources", bool(declared),
                   "none found")
    missing = sorted(name for name in declared if name not in leaves)
    excused = [name for name in missing if gated_elsewhere(*declared[name])]
    failed = [name for name in missing if name not in excused]
    results.record("listing", f"every `{TEST_PREFIX}` test of the sources is in the test list "
                   f"({len(declared) - len(missing)} listed, {len(excused)} gated to the other platform)",
                   not failed, "missing from the list (not compiled or misspelled): " + ", ".join(failed))


def stage_baseline(results, log_root, env, failed, selection):
    """The same selection once more on v0.5.220 from a worktree (same flags, one thread, same isolated
    environment, the candidate's target folder so the dependencies compile once): a failing test of the
    directly affected modules that fails there too is pre-existing; every other failure, and a failing
    test v0.5.220 does not have, fails the check."""
    if not failed:
        return
    name = f"directly affected modules: every failing test fails on {BASELINE_TAG} too"
    log = log_root / "baseline.log"
    tree = Path(tempfile.mkdtemp(prefix="se-project-baseline-")) / "src"
    added = run(["git", "worktree", "add", "--detach", tree, BASELINE_TAG], cwd=ROOT, timeout=600, log=log)
    try:
        ensure(added.ok, f"worktree {BASELINE_TAG}: {added.tail(400)}")
        build_env = dict(env, CARGO_TARGET_DIR=str(NATIVE / "target"))
        command = ["cargo", "test", "--locked", "--no-fail-fast", "--workspace", "--exclude",
                   "smart_explorer_android", "--exclude", "smart_explorer", "--lib", "--"]
        listed = run([*command, "--list"], cwd=tree / "native", env=build_env, timeout=4 * 3600, log=log)
        known = {m.group(1) for m in re.finditer(r"^(\S+): test$", listed.stdout, re.MULTILINE)}
        ran = run([*command, "--test-threads=1", *selection], cwd=tree / "native", env=build_env,
                  timeout=4 * 3600, log=log)
        outcomes = speed.test_outcomes(ran.output)
        old = [test for test in failed if test in known and outcomes.get(test) == "FAILED"]
        new = [test for test in failed if test not in old]
        (log_root / "pre-existing.txt").write_text("\n".join(old) + "\n", encoding="utf-8")
        detail = f"{len(old)} of {len(failed)} fail on {BASELINE_TAG} too (pre-existing.txt)"
        if new:
            detail += "; new: " + ", ".join(
                f"{test}{'' if test in known else ' (absent in ' + BASELINE_TAG + ')'}" for test in new[:60])
        results.record("unit", name, not new, detail)
    finally:
        run(["git", "worktree", "remove", "--force", str(tree)], cwd=ROOT, timeout=300)


def stage_ignored(results, log_root, command, env):
    """The `project_sync_task_` tests ignored in ordinary runs because they need this job's
    environment (isolated app data, SMART_EXPLORER_COPY_PASTE_TASK=1, the runner's right to create
    directory links on Windows; their `#[ignore]` names Suite project-sync-task) or set process-wide
    state (statics, the per-process memory of unreadable members): each runs alone in its own
    `cargo test` invocation (`--exact` full name, so its own test processes) and must pass."""
    names = sorted({name for name in speed.list_tests(command, ignored=True, env=env)
                    if TEST_PREFIX in leaf(name)})
    if not names:
        results.record("ignored", f"no ignored `{TEST_PREFIX}` test", True)
        return
    for index, name in enumerate(names):
        ran = speed.run([*command, "--ignored", "--exact", name, "--test-threads=1"], cwd=NATIVE,
                        env=env, timeout=3600, log=log_root / f"ignored-{index:02d}.log")
        outcomes = speed.test_outcomes(ran.output)
        matching = [state for test, state in outcomes.items() if test == name]
        results.record("ignored", f"{leaf(name)} (alone in its process)", matching == ["ok"],
                       "" if matching == ["ok"] else speed.failure_detail(ran.output))


def job_functional(results, log_root):
    work = Path(tempfile.mkdtemp(prefix="se-project-functional-"))
    env = dict(os.environ, SMART_EXPLORER_COPY_PASTE_TASK="1", SMART_EXPLORER_GUI_TASK="1", RUST_BACKTRACE="1")
    profile = work / "app-profile"
    for variable in (("APPDATA", "LOCALAPPDATA") if WINDOWS else ("XDG_DATA_HOME", "XDG_CONFIG_HOME")):
        (profile / variable.lower()).mkdir(parents=True, exist_ok=True)
        env[variable] = str(profile / variable.lower())
    try:
        command, built = speed.lib_test_command(log_root / "build.log", env=env)
        results.record("build", "library tests of the workspace crates (development profile)", bool(command),
                       "" if command else built.tail(4000))
        if not command:
            return
        try:
            stage_listing(results, speed.list_tests(command, env=env))
        except Exception as error:  # noqa: BLE001 - every stage runs
            results.record("listing", "stage", False, f"{type(error).__name__}: {error}")
        try:
            speed.stage_unit(results, log_root, command, env)
        except Exception as error:  # noqa: BLE001
            results.record("unit", "stage", False, f"{type(error).__name__}: {error}")
        try:
            stage_baseline(results, log_root, env, getattr(speed.stage_unit, "affected_failures", []),
                           getattr(speed.stage_unit, "selection", []))
        except Exception as error:  # noqa: BLE001
            results.record("unit", "baseline comparison", False, f"{type(error).__name__}: {error}")
        try:
            stage_ignored(results, log_root, command, env)
        except Exception as error:  # noqa: BLE001
            results.record("ignored", "stage", False, f"{type(error).__name__}: {error}")
    finally:
        shutil.rmtree(work, ignore_errors=True)


# --------------------------------------------------------------------------- job android

def job_android(results, log_root, out):
    env = dict(os.environ, SMART_EXPLORER_TASK_LOG_ROOT=str(log_root))
    ran = run(["bash", "android/test-android-task.sh", "android-build", "--out", str(out)], cwd=ROOT, env=env,
              timeout=3 * 3600, log=log_root / "android-build.log")
    results.record("android", "bridge check, APKs and JVM unit tests (android/test-android-task.sh android-build)",
                   ran.ok, "" if ran.ok else short(ran, 4000))
    sources = [path for path in (ROOT / "android" / "app" / "src" / "test" / "java").rglob("*.kt")
               if "ProjectSync" in path.name]
    if not sources:
        results.record("android", "no JVM test class named ProjectSync; the page is covered by the Kotlin "
                       "compilation of the APK build and the Rust tests of the domain `project.*`", True)
        return
    import xml.etree.ElementTree as ElementTree  # noqa: PLC0415 - only this stage parses JUnit files
    for source in sorted(sources):
        text = source.read_text(encoding="utf-8")
        package = re.search(r"^package\s+([\w.]+)", text, re.MULTILINE)
        full = f"{package.group(1)}.{source.stem}" if package else source.stem
        report = log_root / "unit-test-results" / f"TEST-{full}.xml"
        if not report.is_file():
            results.record("android", f"{full} ran", False, f"no result file {report}")
            continue
        suite = ElementTree.parse(report).getroot()
        tests = int(suite.get("tests", 0))
        bad = int(suite.get("failures", 0)) + int(suite.get("errors", 0))
        skipped = int(suite.get("skipped", 0))
        results.record("android", f"{full}: every test passed", tests and not bad and skipped < tests,
                       f"{tests} tests, {bad} failed, {skipped} skipped")


def main():
    try:
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")
    except AttributeError:
        pass
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--job", choices=("gate", "functional", "android"), required=True)
    parser.add_argument("--log-root", required=True)
    parser.add_argument("--out", help="android: folder for the APKs")
    args = parser.parse_args()
    log_root = Path(args.log_root).resolve()
    log_root.mkdir(parents=True, exist_ok=True)
    results = ai.Results(log_root)
    title = f"project-sync: {args.job} ({speed.platform_key()})"
    try:
        if args.job == "gate":
            job_gate(results, log_root)
        elif args.job == "functional":
            job_functional(results, log_root)
        else:
            job_android(results, log_root, Path(args.out) if args.out else log_root / "apk")
    except Exception as error:  # noqa: BLE001 - the report is written in every case
        import traceback  # noqa: PLC0415
        trace = traceback.format_exc()
        print(trace, flush=True)
        results.record(args.job, "job", False, f"{type(error).__name__}: {error}; {trace[-1500:]}")
    finally:
        speed.write_functional_summary(results, log_root, title)
    return results.finish()


if __name__ == "__main__":
    sys.exit(main())
