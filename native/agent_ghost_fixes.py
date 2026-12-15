"""Ghost cases of the 2026-12-15 batch, called by agent_ghost_cases.exercise.
No separate test entry point.

- Sandbox end (#469): job_cancel and the death of `se mcp` end every process
  of the job's PID namespace, also background and setsid children.
- Host package replacement: a node_modules package the host replaces while a
  view is open reads with its new content (no ESTALE, no stale names).
- Termination signals: SIGTERM, SIGINT and SIGHUP end `se mcp` with its Ghost
  views unmounted; the view resumes.
- Messages: `path` instead of `target`, edit and grep errors name the path,
  copy without `source`, a literal grep that reads like a regex.
"""
import os
from pathlib import Path
import shutil
import signal
import subprocess
import time

# Three markers: a background child, a setsid grandchild and the command itself.
SANDBOX = "sh -c 'sleep 7301 & (setsid sleep 7302 &); exec sleep 7303'"


def sandbox_sleeps():
    rows = subprocess.run(["ps", "-eo", "pid=,args="], capture_output=True, text=True,
                          check=True).stdout.splitlines()
    return [row for row in rows
            if len(row.split(None, 1)) == 2 and row.split(None, 1)[1].startswith("sleep 730")]


def await_sleeps(count, timeout=15):
    deadline = time.monotonic() + timeout
    while len(sandbox_sleeps()) != count:
        assert time.monotonic() < deadline, (count, sandbox_sleeps())
        time.sleep(.1)


def mounted(point):
    escaped = (str(point).replace("\\", "\\134").replace(" ", "\\040")
               .replace("\t", "\\011").replace("\n", "\\012"))
    return any(line.split()[4] == escaped
               for line in Path("/proc/self/mountinfo").read_text().splitlines())


def discard(connect, view, handle, name):
    # Resuming also detaches a disconnected mount of a killed server.
    session = connect(name)
    assert mounted(view(session, "ghost", handle)["work_path"])
    view(session, "close", handle)
    view(session, "discard", handle, confirm_discard=True)


def sandbox_end(connect, view, call):
    assert not sandbox_sleeps(), sandbox_sleeps()
    session = connect("sandbox-cancel")
    handle = view(session, "ghost")
    job = call(session, "shell", command=SANDBOX, background=True)
    await_sleeps(3)
    assert session.wait_job(call(session, "job_cancel", job_id=job["job_id"]))["status"] == "cancelled"
    await_sleeps(0)
    # The parent dies without any chance to clean up.
    call(session, "shell", command=SANDBOX, background=True)
    await_sleeps(3)
    session.process.kill()
    session.process.wait(timeout=30)
    await_sleeps(0)
    discard(connect, view, handle, "sandbox-after-kill")
    print("Ghost sandbox: job_cancel and SIGKILL of se mcp end the whole PID namespace", flush=True)


def package_swap(connect, view, call, root):
    session = connect("package-swap")
    handle = view(session, "ghost")
    work = Path(handle["work_path"])
    old = root / "node_modules/swap-pkg"
    (old / "lib").mkdir(parents=True)
    (old / "index.js").write_text("v1\n")
    (old / "lib/never.js").write_text("never-v1\n")
    # A package the host adds after the opening appears.
    assert (work / "node_modules/swap-pkg/index.js").read_text() == "v1\n"
    assert call(session, "read", target="node_modules/swap-pkg/index.js")["content"] == "v1\n"
    with (work / "node_modules/swap-pkg/index.js").open("rb", buffering=0) as held:
        # npm install: the folder is moved away and a new one takes its name.
        old.rename(root / "node_modules/.swap-pkg-old")
        new = root / "node_modules/swap-pkg"
        (new / "lib").mkdir(parents=True)
        (new / "index.js").write_text("v2\n")
        (new / "lib/never.js").write_text("never-v2\n")
        (new / "added.js").write_text("added\n")
        shutil.rmtree(root / "node_modules/.swap-pkg-old")
        assert call(session, "read", target="node_modules/swap-pkg/index.js")["content"] == "v2\n"
        assert (work / "node_modules/swap-pkg/index.js").read_text() == "v2\n"
        # Never read before the replacement.
        assert (work / "node_modules/swap-pkg/lib/never.js").read_text() == "never-v2\n"
        assert sorted(os.listdir(work / "node_modules/swap-pkg")) == ["added.js", "index.js", "lib"]
        # The handle opened before still names the replaced file; it never
        # reads bytes of another file.
        try:
            data = held.read()
        except OSError:
            data = None
        assert data in (None, b"v1\n"), data
    # A file rewritten in place reads with its new content on the next open.
    (new / "index.js").write_text("v3\n")
    assert (work / "node_modules/swap-pkg/index.js").read_text() == "v3\n"
    shutil.rmtree(new)
    assert not os.path.lexists(work / "node_modules/swap-pkg")
    view(session, "close", handle)
    view(session, "discard", handle, confirm_discard=True)
    print("Ghost packages: host replacement, addition and removal follow in an open view", flush=True)


def termination(connect, view):
    for name in ("SIGTERM", "SIGINT", "SIGHUP"):
        session = connect("signal-" + name.lower())
        handle = view(session, "ghost")
        work = Path(handle["work_path"])
        assert mounted(work)
        session.process.send_signal(getattr(signal, name))
        assert session.process.wait(timeout=60) == 0, name
        assert not mounted(work) and not os.path.lexists(work), name
        discard(connect, view, handle, "after-" + name.lower())
    print("Ghost signals: SIGTERM, SIGINT and SIGHUP unmount the views before the exit", flush=True)


def messages(connect, view, call):
    session = connect("messages")
    handle = view(session, "ghost")
    error = call(session, "read", fail=True, path="late")["error"]
    assert "pass `target` instead of `path`" in error, error
    error = call(session, "edit", fail=True, target="late",
                 edits=[{"old_text": "absent text", "new_text": "x"}])["error"]
    assert "late: edit 1: `old_text` was not found" in error, error
    error = call(session, "grep", fail=True, target="missing-dir", pattern="x",
                 wait_seconds=60)["error"]
    assert "missing-dir: " in error, error
    error = call(session, "copy", fail=True, source="", destination="copied")["error"]
    assert error.startswith("`source` is empty"), error
    error = call(session, "copy", fail=True, destination="copied")["error"]
    assert error.startswith("`source` is missing"), error
    found = session.wait_job(call(session, "grep", target=".", pattern="absent.*text|x9q",
                                  wait_seconds=60))
    assert found["status"] == "completed" and found["hits"] == 0, found
    assert "searched the pattern literally" in found["note"], found
    view(session, "close", handle)
    view(session, "discard", handle, confirm_discard=True)
    print("Ghost messages: target hint, paths in edit/grep errors, copy source, literal grep", flush=True)


def run(connect, view, call, root):
    messages(connect, view, call)
    package_swap(connect, view, call, root)
    termination(connect, view)
    sandbox_end(connect, view, call)
