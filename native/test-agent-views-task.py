#!/usr/bin/env python3
"""Single native host suite for the agent-view plan. Only isolated CI profiles."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

NATIVE = Path(__file__).resolve().parent
MCP = runpy.run_path(str(NATIVE / "test-ai-plugin-task.py"))


def development_cli():
    # Build just the affected development binary, once. Use Cargo's reported
    # path rather than assuming a target directory, suffix or host triple.
    names = ["se"] + (["se-mcp-launcher"] if sys.platform == "linux" else [])
    bins = [token for name in names for token in ("--bin", name)]
    result = subprocess.run(
        ["cargo", "build", "--locked", "-p", "smart_explorer", *bins,
         "--message-format=json-render-diagnostics"], check=True, stdout=subprocess.PIPE,
        cwd=NATIVE, text=True, encoding="utf-8", timeout=8100)
    tools = {row["target"]["name"]: Path(row["executable"])
             for row in map(json.loads, result.stdout.splitlines())
             if row.get("executable") and row["target"]["name"] in names}
    assert set(names) == tools.keys(), tools
    return tools["se"], tools.get("se-mcp-launcher")


def admission_and_catalog():
    # Only the affected CLI library. The scheduling gap before admit is
    # deterministic here, not a race against two host-side pipe writes.
    cases = ["agent_view_task_generation_changes_before_admission",
             "project_sync_task_tools_list_offers_project_with_the_guide"]
    outcome = subprocess.run(
        ["cargo", "test", "--locked", "-p", "smart_explorer_cli", "--lib", "--", *cases],
        cwd=NATIVE, text=True, stdout=subprocess.PIPE, timeout=3600)
    print(outcome.stdout, flush=True)
    outcome.check_returncode()
    for case in cases:
        assert f"::{case} ... ok" in outcome.stdout, case


# Keep transport arguments positional: shell's own "session" belongs in args.
def call(session, tool, /, fail=False, **args):
    # ProjectGuard may put a work-order hint before the JSON text.
    r = session.request("tools/call", {"name": tool, "arguments": args}, timeout=90)
    assert bool(r.get("isError")) == fail, (tool, args, r)
    return r["structuredContent"]


def view(session, action, handle=None, fail=False, **args):
    if handle:
        args["view_id"] = handle["view_id"]
    return call(session, "project", fail, project="Demo", action="view_" + action, **args)


def scenario(binary, temp, stack):
    client = MCP["Client"](temp, "profile")

    def connect(name, lifecycle="initialize"):
        session = MCP["McpSession"](binary, client, lifecycle, temp, name)
        stack.callback(session.close)
        return session

    a, b = connect("first"), connect("second", "modern")
    catalog = a.tools()
    assert [t["name"] for t in catalog] == MCP["EXPECTED_TOOLS"]
    project = next(t for t in catalog if t["name"] == "project")
    assert len(project["description"].encode()) <= 2048
    actions = project["inputSchema"]["properties"]["action"]["enum"]
    assert {"view_open", "view_ghost", "view_status", "view_merge", "start", "resolve", "submit"} <= set(actions)
    root = temp / "Project folder"
    src = root / "src"
    src.mkdir(parents=True)
    file = src / "demo.txt"
    original = b"one\r\nmid\r\nthree"
    file.write_bytes(original)
    (root / ".git").mkdir()
    (root / ".git" / "HEAD").write_bytes(b"untouched")
    (root / "node_modules").mkdir()
    (root / "node_modules" / "large").write_bytes(b"not in scope")
    outside = temp / "outside"
    outside.write_bytes(b"safe")
    if os.name != "nt":
        (root / "link").symlink_to(outside)
        file.chmod(0o750)
    call(a, "project", action="create", name="Demo", folder=str(root), work_folders=["."])
    call(a, "root", action="set", target=str(temp))
    # Unsupported platform or an incomplete Git root must not create a copy.
    view(a, "ghost", fail=True)
    assert not view(a, "list")["views"]
    aa = view(a, "open")
    assert aa["view_mode"] == "snapshot"
    view(b, "ghost", aa, fail=True)
    wa = Path(aa["work_path"])
    assert not (wa / ".git").exists() and not (wa / ".se-project").exists()
    assert not (wa / "node_modules").exists()
    if os.name != "nt":
        assert "link" in aa["omitted"] and not (wa / "link").exists()
    view(b, "resume", aa, fail=True)
    call(a, "write", target=str(file), content="ONE\r\nmid\r\nthree", overwrite=True)
    if os.name != "nt":
        assert (wa / "src/demo.txt").stat().st_mode & 0o111 == 0o110
    # Preflight ends at the retained view root, even for new ancestors.
    call(a, "write", target="top", content="local")
    call(a, "write", target="nested/new/item", content="initial")
    call(a, "edit", target="nested/new/item", edits=[{"old_text": "initial", "new_text": "edited"}])
    assert (wa / "top").read_bytes() == b"local"
    assert (wa / "nested/new/item").read_bytes() == b"edited"
    assert not (root / "nested").exists() and not (root / "top").exists()
    if os.name != "nt":
        redirect = wa / "redirect"
        redirect.symlink_to(temp, target_is_directory=True)
        call(a, "write", target="redirect/outside", content="bad", overwrite=True, fail=True)
        assert outside.read_bytes() == b"safe"
        redirect.unlink()
    bb = view(b, "open")
    wb = Path(bb["work_path"])
    assert wa != wb and file.read_bytes() == original
    assert (wb / "src/demo.txt").read_bytes() == original
    assert call(a, "read", target="project://Demo/src/demo.txt")["content"].startswith("ONE")
    call(a, "write", target="../outside", content="bad", fail=True)
    call(a, "write", target=str(outside), content="bad", overwrite=True, fail=True)
    call(a, "read", target="project://Demo/@else/src/demo.txt", fail=True)
    call(a, "root", action="clear", fail=True)
    call(a, "shell", command="echo no", cwd="..", fail=True)
    call(a, "shell", command="echo no", session="shared", fail=True)
    # Shell child and an external editor both see private files.
    script = ("from pathlib import Path; p=Path('demo.txt'); "
              "p.write_bytes(p.read_bytes().replace(b'three',b'THREE'))")
    job = call(b, "shell", argv=[sys.executable, "-c", script], cwd="src")
    ended = b.wait_job(job)
    assert ended["status"] == "completed", ended
    assert call(b, "read", target="src/demo.txt")["content"].endswith("THREE")
    (wb / "external").write_bytes(b"only B")
    assert call(b, "read", target="external")["content"] == "only B"
    call(a, "read", target="external", fail=True)
    print("M1/M3: isolated MCP roots, original locator, shell, external writer and boundaries", flush=True)

    job = call(a, "shell", argv=[sys.executable, "-c", "input()"],
               keep_stdin_open=True, background=True)
    view(a, "merge", aa, fail=True)
    cancelled = call(a, "job_cancel", job_id=job["job_id"])
    stopped = a.wait_job(cancelled)
    assert stopped["status"] == "cancelled", stopped
    assert view(a, "merge", aa)["merged"]
    assert file.read_bytes() == b"ONE\r\nmid\r\nthree"
    assert (root / "top").read_bytes() == b"local"
    assert (root / "nested/new/item").read_bytes() == b"edited"
    assert not (wb / "top").exists() and not (wb / "nested").exists()
    call(a, "write", target="late", content="no", fail=True)
    assert call(b, "read", target=str(file))["content"].startswith("one")
    assert view(b, "status", path="src/demo.txt")["changes"][0]["action"] == "combine"
    view(b, "close", bb)
    assert bb["view_id"] in view(a, "list")["views"]
    c = connect("reconnected")
    view(c, "resume", bb)
    assert view(c, "merge", bb)["merged"]
    assert file.read_bytes() == b"ONE\r\nmid\r\nTHREE"
    if os.name != "nt":
        assert file.stat().st_mode & 0o777 == 0o750
    assert (root / "external").read_bytes() == b"only B"
    assert call(a, "read", target="src/demo.txt")["content"].endswith("three")
    view(a, "close", aa)
    view(c, "close", bb)
    assert Path(call(a, "root", action="show")["root"]) == temp
    print("M2/M3: resume, job boundary, stable reader, CRLF three-way combination", flush=True)

    # A conflict anywhere prevents even a lexically earlier creation.
    v = view(a, "open")
    work = Path(v["work_path"])
    (work / "aaa").write_bytes(b"new")
    (work / "src/demo.txt").write_bytes(b"agent")
    (work / "external").unlink()
    file.write_bytes(b"project")
    (root / "external").write_bytes(b"project edit")
    result = view(a, "merge", v)
    assert not result["merged"] and result["conflicts"] == 2 and not (root / "aaa").exists()
    assert file.read_bytes() == b"project"

    def choices(status):
        return [{"path": row["path"], "token": row["token"],
                 "take": "project" if row["path"] == "external" else "agent"}
                for row in status["changes"] if row["action"] == "conflict"]

    file.write_bytes(b"project2")
    view(a, "merge", v, resolutions=choices(result), fail=True)
    detail = view(a, "status", path="src/demo.txt")["changes"][0]["texts"]
    assert detail["agent"] == "agent" and detail["project"] == "project2"
    (work / "src/demo.txt").write_bytes(b"manual resolution")
    assert view(a, "merge", v, resolutions=choices(view(a, "status")))["merged"]
    assert file.read_bytes() == b"manual resolution" and (root / "aaa").read_bytes() == b"new"
    assert (root / "external").read_bytes() == b"project edit"
    view(a, "close", v)
    view(a, "discard", v, fail=True)
    view(a, "discard", v, confirm_discard=True)
    assert not work.exists()
    backups = client.app_data / "agent-views" / v["view_id"] / "backups"
    assert any(p.read_bytes() == b"project2" for p in backups.iterdir())
    print("M2: manual decisions, stale token, backup survives explicit disposal", flush=True)

    v = view(a, "open")
    work = Path(v["work_path"])
    (work / "aaa").unlink()
    (work / "external").write_bytes(b"\0agent")
    (root / "external").write_bytes(b"\0current")
    if os.name != "nt":
        (work / "link").symlink_to(outside)
        view(a, "merge", v, fail=True)
        (work / "link").unlink()
    result = view(a, "merge", v)
    assert result["conflicts"] == 1 and (root / "aaa").exists()
    assert view(a, "merge", v, resolutions=choices(result))["merged"]
    assert (root / "external").read_bytes() == b"\0current" and not (root / "aaa").exists()
    assert outside.read_bytes() == b"safe" and (root / ".git/HEAD").read_bytes() == b"untouched"
    view(a, "close", v)
    print("M2: binary conflict, guarded omission and deletion", flush=True)

    # Competing opens share the project lock, never their working directory.
    with ThreadPoolExecutor(max_workers=2) as pool:
        first, second = pool.map(lambda s: view(s, "open"), [a, b])
    work = Path(first["work_path"])
    other = Path(second["work_path"])
    assert work != other
    (work / "early").write_bytes(b"first")
    (work / "src/demo.txt").write_bytes(b"last")
    mode = file.stat().st_mode
    try:
        file.chmod(0o400)
        view(a, "merge", first, fail=True)
        assert (root / "early").read_bytes() == b"first"
        assert file.read_bytes() == b"manual resolution"
    finally:
        file.chmod(mode)
    view(a, "close", first)
    (root / "early").write_bytes(b"later editor")
    view(a, "resume", first)
    assert view(a, "merge", first)["merged"]
    assert file.read_bytes() == b"last" and (root / "early").read_bytes() == b"later editor"
    assert not (other / "early").exists()
    view(a, "close", first)
    print("M1/M2: concurrent opens and recovery without replay after a partial handoff", flush=True)

    (other / "external").unlink()
    (other / "external").mkdir()
    (other / "before").write_bytes(b"unpublished")
    view(b, "merge", second, fail=True)
    assert not (root / "before").exists() and (root / "external").read_bytes() == b"\0current"
    (other / "external").rmdir()
    call(a, "project", action="rules", project="Demo", rules=["external"])
    view(b, "merge", second, fail=True)
    assert not (root / "before").exists() and (root / "external").read_bytes() == b"\0current"
    view(b, "close", second)
    print("M2/M3: changed entry type or project rules never authorize a deletion", flush=True)


if __name__ == "__main__":
    if not os.environ.get("GITHUB_ACTIONS") or not __debug__:
        raise SystemExit("Use the remote task workflow with assertions enabled")
    parser = argparse.ArgumentParser()
    parser.add_argument("--se", type=Path)
    parser.add_argument("--launcher", type=Path)
    opt = parser.parse_args()
    if opt.se:
        binary, launcher = opt.se.resolve(strict=True), opt.launcher
    else:
        binary, launcher = development_cli()
    with tempfile.TemporaryDirectory(prefix="se-agent-view-") as directory, ExitStack() as cleanup:
        scenario(binary, Path(directory).resolve(), cleanup)
    if not opt.se:
        admission_and_catalog()
    if os.name == "nt":
        from agent_ghost_windows import exercise
        with tempfile.TemporaryDirectory(prefix="se-ghost-") as directory, ExitStack() as cleanup:
            exercise(binary, Path(directory).resolve(), cleanup, MCP, call, view)
    elif sys.platform == "linux":
        from agent_ghost_cases import exercise
        assert launcher, "--se also requires --launcher on Linux"
        with tempfile.TemporaryDirectory(prefix="se-ghost-") as directory, ExitStack() as cleanup:
            exercise(binary, launcher.resolve(strict=True), Path(directory).resolve(), cleanup,
                     MCP, call, view)
