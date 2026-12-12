#!/usr/bin/env python3
"""The one remote task suite for two-sided setups (plan D3, M1–M10).
No installation, external device, full workspace, cross-build or release.
"""
import argparse
import csv
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import xml.etree.ElementTree as ET

NATIVE = Path(__file__).resolve().parent
ROOT = NATIVE.parent
ANDROID = ROOT / "android"
PLAN = ROOT / "docs/plaene/2026-12-12-zweiseitige-syncs/plan.md"
KOTLIN = "app.smartexplorer.android.ui.sync.SyncPartnerMappingTest"
CRATES = ("transfer", "engine", "gui", "cli", "mobile")
# Existing, directly affected paths: preservation of backend identity, link
# boundaries and baselines; local Share hash walk; trigger/block and project gates.
INTEGRATION = {
    "sync_paths_task_picker_locators_preserve_literal_paths_and_credentials",
    "sync_paths_task_saved_paths_roundtrip_without_whitespace_or_url_decoding",
    "sync_paths_task_all_backend_pairs_transfer_changes_and_keep_baselines_separate",
    "sync_paths_task_real_share_cross_peer_sync_and_local_roundtrip",
    "sync_links_task_nested_link_preserves_counterparts_baseline_and_incremental_recovery",
    "abgleich_task_share_host_hashes_and_enters_nothing_the_filter_leaves_out",
    "project_sync_task_member_state_decides_whether_its_pair_runs",
    "project_sync_task_host_gate_refuses_frozen_work_folders_and_their_ancestors",
    "review_task_job_state_block_confirmation_matches_the_shown_stop",
    "review_task_job_state_triggers_survive_until_a_covering_run",
}


def require(condition, detail):
    if not condition:
        raise RuntimeError(detail)


def output(*args, cwd=ROOT, env=None):
    return subprocess.check_output(args, cwd=cwd, env=env, text=True, encoding="utf-8")


def partner_task_file_size_limits():
    # The base is the tagged release from which this task started, not the
    # last commit (a fix must keep checking every file added by the task).
    base = "v0.5.221"
    subprocess.run(["git", "merge-base", "--is-ancestor", base, "HEAD"], cwd=ROOT, check=True)
    added = output("git", "diff", "-z", "--diff-filter=A", "--name-only", base, "HEAD")
    paths = {ROOT / name for name in added.split("\0") if name.endswith((".rs", ".kt"))}
    for path in (
        "engine/src/share/core/server_fs.rs", "engine/src/share/core/service.rs",
        "engine/src/daemon/os/shared/run_loop.rs", "cli/src/cli/sync_jobs.rs",
        "engine/src/share/os/shared/host_watch.rs", "engine/src/daemon/os/shared/ipc_host.rs",
    ):
        paths.add(NATIVE / "crates" / path)
    for path in sorted(paths):
        source = path.read_bytes()
        require(len(source) < 50 * 1024 and len(source.splitlines()) < 500, f"Size limit: {path}")
    for path in ("README.md", "docs/oberflaechen/INDEX.md", "docs/oberflaechen/project-sync.md",
                 "docs/ARCHITEKTUR.md", "docs/oberflaechen/einstellungen.md", "docs/SYNC_FEATURES.md"):
        require("sync-gegenstuecke.md" in (ROOT / path).read_text(encoding="utf-8"), f"No link: {path}")
    require((ROOT / "docs/oberflaechen/sync-gegenstuecke.md").is_file(), "Missing user guide")


def selection():
    subprocess.run(["python", "native/test-register.py"], cwd=ROOT, check=True)
    with (ROOT / "docs/tests/register.tsv").open(encoding="utf-8") as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    registered = {row["Test"] for row in rows if row["Datei"].endswith(".rs")}
    names = {name for name in registered if name.startswith("partner_task_")}
    planned = set(re.findall(r"\x60(partner_task_\w+)\x60", PLAN.read_text(encoding="utf-8")))
    planned.discard("partner_task_file_size_limits")
    require(planned and planned <= names, f"Plan cases missing: {sorted(planned - names)}")
    require(INTEGRATION <= registered, f"Integration cases missing: {sorted(INTEGRATION - registered)}")
    return names | INTEGRATION


def test_binaries():
    # Cargo reuses the runner's development artifacts and tells us the exact
    # test binaries. Never guess a target path or rebuild for another filter.
    args = ["cargo", "test", "--locked", "--lib", "--no-run", "--message-format=json-render-diagnostics"]
    for name in CRATES:
        args += ["-p", "smart_explorer_" + name]
    binaries = {}
    with subprocess.Popen(args, cwd=NATIVE, stdout=subprocess.PIPE, text=True, encoding="utf-8") as proc:
        for line in proc.stdout:
            event = json.loads(line)
            if (event["reason"] == "compiler-artifact" and event.get("executable")
                    and event["profile"]["test"]):
                binaries[event["target"]["name"]] = event["executable"]
        require(proc.wait() == 0, "Cargo failed")
    require(set(binaries) == {"smart_explorer_" + c for c in CRATES}, f"Unexpected targets: {binaries}")
    return binaries


def native():
    partner_task_file_size_limits()
    expected = selection()
    results = {}
    for name, binary in sorted(test_binaries().items()):
        with tempfile.TemporaryDirectory(prefix="se-partner-") as directory:
            home = Path(directory).resolve()
            env = dict(os.environ, HOME=str(home), SE_PARTNER_PROFILE=str(home),
                       SMART_EXPLORER_COPY_PASTE_TASK="1", RUST_BACKTRACE="1")
            for key in ("XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "TMPDIR"):
                path = home / key
                path.mkdir()
                env[key] = str(path)
            crate = NATIVE / "crates" / name.removeprefix("smart_explorer_")
            listed = output(binary, "--list", cwd=crate, env=env)
            tests = [line.removesuffix(": test") for line in listed.splitlines() if line.endswith(": test")]
            picked = [test for test in tests if test.split("::")[-1] in expected]
            require(picked, f"No cases for {name}")
            print(f"::group::{name}", flush=True)
            args = [binary, "--include-ignored", "--exact", "--test-threads=1", "--color", "never", *picked]
            result = subprocess.run(args, cwd=crate, env=env, text=True, encoding="utf-8",
                                    stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            print(result.stdout, flush=True)
            print("::endgroup::", flush=True)
            passed = set(re.findall(r"^test (\S+) \.\.\. ok$", result.stdout, re.M))
            results[name] = (result.returncode == 0 and passed == set(picked))
            expected -= {test.split("::")[-1] for test in passed}
    require(not expected and all(results.values()), f"Unverified: {sorted(expected)}; results: {results}")


def android():
    # The locked verifier crate ships the Maven component consumed by Gradle.
    data = json.loads(output("cargo", "metadata", "--locked", "--format-version", "1",
                             "--filter-platform", "aarch64-linux-android", cwd=NATIVE))
    manifests = {p["manifest_path"] for p in data["packages"] if p["name"] == "rustls-platform-verifier-android"}
    require(len(manifests) == 1, "Missing or ambiguous verifier")
    maven = Path(manifests.pop()).parent / "maven"
    require((maven / "rustls/rustls-platform-verifier").is_dir(), "Missing verifier Maven module")
    subprocess.run(["sh", "./gradlew", "--no-daemon", "--console=plain", f"-PrustlsVerifierMaven={maven}",
                    ":app:testDebugUnitTest", "--tests", KOTLIN], cwd=ANDROID, check=True)
    report = ANDROID / "app/build/test-results/testDebugUnitTest" / f"TEST-{KOTLIN}.xml"
    cases = ET.parse(report).findall("testcase")
    require(cases and all(case.get("classname") == KOTLIN and
                          not any(case.find(tag) is not None for tag in ("failure", "error", "skipped"))
                          for case in cases), "Android counterpart test not passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--part", choices=["native", "android"], required=True)
    args = parser.parse_args()
    require(os.getenv("GITHUB_ACTIONS") == "true", "Remote task only")
    sha = output("git", "rev-parse", "HEAD").strip()
    require(sha == os.environ["CANDIDATE_SHA"] == os.environ["GITHUB_SHA"], "Wrong candidate")
    {"native": native, "android": android}[args.part]()


if __name__ == "__main__":
    main()
