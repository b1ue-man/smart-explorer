"""Linux cases of test-agent-views-task.py. No separate test entry point."""
from contextlib import closing
import ctypes
import errno
import hashlib
import json
import mmap
import os
from pathlib import Path
import shutil
import signal
import sqlite3
import subprocess
import time
import tomllib

ORIGINAL = "first\nmiddle\nlast\n"
GOOD = "export const answer = 42;\n"
BAD = "export const answer = 'wrong';\n"
CACHE_SIGNATURE = b"Signature: 8a477f597d28d172789f06886806bc55"


def fixture(root):
    root.mkdir()
    files = {
        ".gitignore": "node_modules/\ntarget/\n.se-project/\n*.tsbuildinfo\n.env.test\ncoverage/\n",
        "frontend/.gitignore": "generated-*.tmp\n!generated-keep.tmp\n",
        "frontend/generated-tracked.tmp": "tracked",
        "frontend/index.ts": GOOD,
        "frontend/package.json": '{"name":"example-lib","types":"index.ts"}',
        "package.json": '{"private":true,"workspaces":["frontend"]}',
        "main.ts": "import {answer} from 'example-lib';\nconst result: number = answer;\n",
        "tsconfig.json": '{"compilerOptions":{"moduleResolution":"node","strict":true},'
                         '"files":["main.ts"]}',
        "change": ORIGINAL, "late": "before", "removed": "kept",
        "Cargo.toml": '[package]\nname="app"\nversion="0.1.0"\nedition="2021"\n'
                      '[dependencies]\nlocal={path="local"}\n',
        "src/lib.rs": "pub fn f() -> i32 { local::value() }\n",
        "local/Cargo.toml": '[package]\nname="local"\nversion="0.1.0"\nedition="2021"\n',
        "local/src/lib.rs": "pub fn value() -> i32 { 42 }\n",
    }
    files.update({f"delete-{i:02}": "old" for i in range(25)})
    files.update({"z-source": "", "z-target": "", "same-a": "same", "same-b": "same"})
    for name, data in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(data)
    (root / "large").write_bytes(b"abcd" * (3 * 1024 * 1024))
    (root / "change").chmod(0o750)
    (root / ".env.test").write_text("outside")
    # Use real npm-created .bin and workspace links, not a global tsc.
    subprocess.run(["npm", "install", "--no-audit", "--no-fund", "--ignore-scripts",
                    "--no-save", "--package-lock=false", "typescript@5.9.3"],
                   cwd=root, check=True, timeout=180)
    assert (root / "node_modules/example-lib").is_symlink()
    assert (root / "node_modules/.bin/tsc").is_symlink()
    (root / "node_modules/escape").symlink_to("../../")
    (root / "node_modules/check").write_bytes(b"shared")
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=root, check=True, timeout=60)
    for args in (["init", "-q"], ["add", "-f", "--", *files, "large", "Cargo.lock"],
                 ["-c", "user.name=Ghost", "-c", "user.email=fixture@example.invalid",
                  "-c", "commit.gpgsign=false", "commit", "-qm", "base"]):
        subprocess.run(["git", *args], cwd=root, check=True, timeout=30)
    (root / "local-only").write_bytes(b"untracked")
    with (root / ".git/info/exclude").open("a") as out:
        out.write("\ninfo-output\n")


def mounts(temp):
    return [line.split()[4] for line in Path("/proc/self/mountinfo").read_text().splitlines()
            if line.split()[4].startswith(str(temp) + "/") and " - fuse.se-ghost se-ghost " in line]


def cleanup_mounts(temp):
    for point in mounts(temp):
        subprocess.run(["/usr/bin/fusermount3", "-uz", "--", point], timeout=15, check=True)


def delta(home):
    # Only after disconnection. Never inspect a live SQLite writer.
    assert not (home / "index.json").exists() and not list((home / "base").iterdir())
    db = (home / "delta/overlay.sqlite").resolve(strict=True)
    with closing(sqlite3.connect(db.as_uri() + "?mode=ro", uri=True)) as conn:
        return tuple(conn.execute("SELECT COUNT(*) FROM " + name).fetchone()[0]
                     for name in ("nodes", "blocks", "gone"))


def refused(f):
    try:
        f()
    except OSError:
        return
    raise AssertionError("unexpected access")


def mapped_writer(path, session, handle, view):
    # Python 3.12 mmap keeps a dup(fd). Close our only fd, leaving just
    # a shared mapping with dirty bytes, to exercise kernel release semantics.
    libc = ctypes.CDLL(None, use_errno=True)
    libptr = ctypes.c_void_p
    libc.mmap.argtypes = [libptr, ctypes.c_size_t, ctypes.c_int, ctypes.c_int,
                          ctypes.c_int, ctypes.c_long]
    libc.mmap.restype = libptr
    libc.munmap.argtypes = [libptr, ctypes.c_size_t]
    libc.msync.argtypes = [libptr, ctypes.c_size_t, ctypes.c_int]
    with path.open("r+b") as f:
        ptr = libc.mmap(None, 4096, mmap.PROT_READ | mmap.PROT_WRITE,
                        mmap.MAP_SHARED, f.fileno(), 0)
    assert ptr and ptr != libptr(-1).value, ctypes.get_errno()
    try:
        ctypes.memmove(ptr, b"WXYZ", 4)
        assert libc.msync(ptr, 4096, 4) == 0  # Linux MS_SYNC
        view(session, "merge", handle, fail=True)
    finally:
        assert libc.munmap(ptr, 4096) == 0
    with path.open("r+b") as f:
        assert f.read(4) == b"WXYZ"
        f.seek(0)
        f.write(b"abcd")


def rename_contract(a, root, view):
    handle = view(a, "ghost")
    work = Path(handle["work_path"])
    for i in range(25):
        (work / f"delete-{i:02}").unlink()
    for source, target in [("same-a", "same-b"), ("z-source", "z-target")]:
        (work / source).replace(work / target)
        (root / target).unlink()
    # Replace the destination inode once more and remount before reconciling.
    (work / "editor").write_bytes(b"same")
    (work / "editor").replace(work / "same-b")
    view(a, "close", handle)
    view(a, "ghost", handle)
    assert view(a, "merge", handle)["conflicts"] == 2
    assert (root / "z-source").exists() and (root / "delete-00").exists()
    entries = view(a, "status", offset=24)["changes"]
    choices = [{"path": c["path"], "take": "project" if c["path"] == "z-target" else "agent",
                "token": c["token"]} for c in entries if c["action"] == "conflict"]
    assert {c["path"] for c in choices} == {"same-b", "z-target"}
    assert view(a, "merge", handle, resolutions=choices)["conflicts"] == 1
    page = view(a, "status", resolutions=choices)
    assert page["conflicts"] == 1 and page["next_offset"] == 24
    tail = view(a, "status", offset=page["next_offset"], resolutions=choices)
    secondary, = [c for c in tail["changes"] if c["action"] == "conflict"]
    assert secondary["path"] == "z-source" and (root / "same-a").exists()
    choices.append({"path": "z-source", "token": secondary["token"], "take": "project"})
    assert view(a, "merge", handle, resolutions=choices)["merged"]
    assert (root / "z-source").exists() and not (root / "z-target").exists()
    assert not (root / "same-a").exists() and (root / "same-b").read_text() == "same"
    assert not (root / "delete-00").exists()
    view(a, "close", handle)
    view(a, "discard", handle, confirm_discard=True)
    print("Ghost rename: identical targets, second page decisions and remount", flush=True)


def stop_fixture_reader(session, root):
    # Only the batch reader of this fixture's direct MCP process. Pin its
    # identity before checking the executable, cwd and parent; no PID reuse.
    parent = session.process.pid
    children = set()
    for task in (Path("/proc") / str(parent) / "task").iterdir():
        try:
            children.update(map(int, (task / "children").read_text().split()))
        except FileNotFoundError:
            continue
    for pid in children:
        proc = Path("/proc") / str(pid)
        try:
            fd = os.pidfd_open(pid)
        except ProcessLookupError:
            continue
        try:
            if ((proc / "exe").samefile("/usr/bin/git")
                    and (proc / "cwd").samefile(root)
                    and (proc / "cmdline").read_bytes().endswith(b"cat-file\0--batch\0")
                    and f"PPid:\t{parent}" in (proc / "status").read_text().splitlines()):
                signal.pidfd_send_signal(fd, signal.SIGKILL)
                return True
        except FileNotFoundError:
            continue
        finally:
            os.close(fd)
    return False


def cache_boundaries(work):
    pending = work / "target-pending"
    pending.mkdir()
    marker = pending / "CACHEDIR.TAG"
    target = work / "target"

    def rejected(pending):
        marker = pending / "CACHEDIR.TAG"
        before = marker.read_bytes()
        try:
            pending.rename(target)
        except OSError as error:
            assert error.errno == errno.EXDEV, error
        else:
            raise AssertionError("cache rename hid a source")
        assert not target.exists() and marker.read_bytes() == before

    marker.write_bytes(b"not a cache")
    rejected(pending)
    marker.write_bytes(CACHE_SIGNATURE + b"\n")
    source = pending / "main.rs"
    source.write_text("still source")
    rejected(pending)
    assert source.read_text() == "still source"
    source.unlink()
    with marker.open("r+b"):
        rejected(pending)
    # Even a new source without a basis inode is not a cache initializer.
    note = work / "notes"
    note.write_bytes(CACHE_SIGNATURE + b"\n")
    note.replace(marker)
    rejected(pending)
    marker.unlink()
    renamed = pending.rename(work / "target-renamed")
    (renamed / "CACHEDIR.TAG").write_bytes(CACHE_SIGNATURE + b"\n")
    rejected(renamed)
    pending.mkdir()
    # An editor replacement inherits the old name's publication obligation
    # even if the new marker itself has never needed bytes from the basis.
    (work / "change").replace(marker)
    saved = pending / "save"
    saved.write_bytes(CACHE_SIGNATURE + b"\n")
    saved.replace(marker)
    rejected(pending)
    staged = work / "target-session"
    staged.mkdir()
    (staged / "CACHEDIR.TAG").write_bytes(CACHE_SIGNATURE + b"\n")


def exercise(binary, launcher, temp, stack, mcp, call, view):
    root = temp / "Project folder"
    fixture(root)
    stack.callback(cleanup_mounts, temp)
    client = mcp["Client"](temp, "profile")
    stack.callback(mcp["stop_background_daemons"], [client])
    for key in ("SE_MCP_RELAY_CHILD", "SE_MCP_RELAY_GHOST_GUARD"):
        client.env.pop(key, None)
    for key, directory in (("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")):
        client.env.setdefault(key, str(Path.home() / directory))

    def connect(name, program=binary, **env):
        session = mcp["McpSession"](program, client, "initialize", temp, name, extra_env=env)
        stack.callback(session.close)
        return session

    def tool(session, argv, code=0, **options):
        job = session.wait_job(call(session, "shell", argv=list(map(str, argv)), **options))
        assert job["status"] == "completed" and job["exit_code"] == code, job
        return job["stdout"]["text"]

    a, b = connect("a"), connect("b")
    call(a, "project", action="create", name="Demo", folder=str(root), work_folders=["."])
    aa, bb = view(a, "ghost"), view(b, "ghost")
    assert aa["view_mode"] == bb["view_mode"] == "ghost"
    home = client.app_data / "agent-views" / aa["view_id"]
    other = home.parent / bb["view_id"]
    assert json.loads((home / "ghost.json").read_text())["generation"] == \
        json.loads((other / "ghost.json").read_text())["generation"]
    shared = client.app_data / "ghost-bases" / aa["project"]
    assert [p.read_bytes() for p in (shared / "objects").iterdir()] == [b"untracked"]
    wa, wb = Path(aa["work_path"]), Path(bb["work_path"])
    assert wa != wb and wa.is_mount() and wb.is_mount()
    # Same FUSE subtype and generation, different mount authority.
    assert call(a, "read", target=str(wa / "late"))["content"] == "before"
    def outside(session, path):
        error = call(session, "read", target=str(path), fail=True)
        assert "Ziel außerhalb der lokalen Agentensicht" in str(error), error

    outside(a, wb / "late")
    outside(b, wa / "late")
    # A cold read from inside the server must not spawn in a FUSE callback.
    # After a broken stream, a second uncached read must not respawn either.
    # /proc may omit a child if another exits during enumeration. Retry
    # only a missed lookup; a successful signal is never sent twice.
    assert any(stop_fixture_reader(a, root) for _ in range(3)), "no batch reader for this view"
    for name in ("removed", "change"):
        call(a, "read", target=str(wa / name), fail=True)
    view(a, "close", aa)
    assert not wa.exists() and delta(home) == (0, 0, 0)
    wa = Path(view(a, "ghost", aa)["work_path"])
    assert call(a, "read", target=str(wa / "removed"))["content"] == "kept"
    assert call(a, "read", target=str(wa / "change"))["content"] == ORIGINAL
    print("Ghost reader: cold MCP read, failed stream, close and explicit resume", flush=True)
    first_mount = wa
    view(connect("busy"), "ghost", aa, fail=True)
    for path in (".git", ".se-project", ".env.test", "node_modules/escape"):
        assert not os.path.lexists(wa / path)
    call(a, "read", target="node_modules/example-lib/index.ts", fail=True)
    call(a, "shell", command="true", elevated=True, fail=True)
    assert (wa / "large").read_bytes() == (root / "large").read_bytes()
    for name in ("large", "node_modules/typescript/lib/typescript.js"):
        expected = (root / name).read_bytes()
        with (wa / name).open("rb", buffering=0) as f:
            for start in (4093, 65534, len(expected) - 7, len(expected)):
                f.seek(start)
                assert f.read(23) == expected[start:start+23]
    with (wa / "large").open("r+b"):
        pass
    # The real SE launcher, not a stand-alone bwrap smoke test. An inherited
    # host network is not an acceptable workaround for userns restrictions.
    network = tool(a, ["/usr/bin/readlink", "/proc/self/ns/net"]).strip()
    assert network.startswith("net:[") and network != os.readlink("/proc/self/ns/net"), network
    tsc = [root / "node_modules/.bin/tsc", "--noEmit", "--pretty", "false",
           "--project", root / "tsconfig.json"]
    tool(a, tsc)
    assert view(a, "status")["total"] == 0
    view(a, "close", aa)
    assert not wa.exists() and delta(home) == (0, 0, 0)
    assert sum(p.stat().st_size for p in home.rglob("*") if p.is_file()) < 512 * 1024
    view(a, "resume", aa, fail=True)
    wa = Path(view(a, "ghost", aa)["work_path"])
    assert wa != first_mount
    outside(a, first_mount / "late")
    assert call(a, "read", target=str(root / "late"))["content"] == "before"
    with (wa / "large").open("r+b") as f:
        f.write(b"abcd")
        f.seek(131072)
        f.write(b"WXYZ")
    view(a, "close", aa)
    assert delta(home) == (1, 1, 0)
    wa = Path(view(a, "ghost", aa)["work_path"])
    with (wa / "large").open("r+b") as f:
        f.seek(131072)
        assert f.read(4) == b"WXYZ"
        f.seek(131072)
        f.write(b"abcd")
    (wa / "large").chmod(0o744)
    view(a, "close", aa)
    assert delta(home)[1] == 0
    wa = Path(view(a, "ghost", aa)["work_path"])
    (wa / "large").chmod((root / "large").stat().st_mode & 0o777)
    assert view(a, "status")["total"] == 0
    print("Ghost delta_only: full read, tsc, open, rewrite, sparse change, resume and revert", flush=True)

    # Non-inputs are private, even if a tool chooses the name of a
    # concealed existing file. Details must not reveal that original.
    (wa / "coverage").mkdir()
    for path in (".env.test", "coverage/report.html", "frontend/generated-a.tmp", "info-output"):
        (wa / path).write_text("private")
        assert view(a, "status", path=path)["changes"] == []
    refused(lambda: (wa / "late").replace(wa / ".env.test"))
    assert (root / ".env.test").read_text() == "outside"
    assert view(a, "status")["total"] == 0

    assert (wa / "frontend/generated-tracked.tmp").read_text() == "tracked"
    (wa / "frontend/generated-keep.tmp").write_text("new input")
    assert view(a, "status", path="frontend/generated-keep.tmp")["total"] == 1
    rules = root / ".gitignore"
    initial = rules.read_text()
    nested = root / "frontend/.gitignore"
    child_rules = nested.read_text()
    try:
        # Removing the rule outside the view must not turn old scratch
        # files into input. New live ignores must prevent publication.
        rules.write_text(initial.replace(".env.test\n", ""))
        nested.write_text("generated-*.tmp\n")
        view(a, "merge", aa, fail=True)
        assert not (root / "frontend/generated-keep.tmp").exists()
        assert (root / ".env.test").read_text() == "outside"
    finally:
        rules.write_text(initial)
        nested.write_text(child_rules)
    (wa / "frontend/generated-keep.tmp").unlink()

    # A proposal must not publish files that its own new rules would
    # exclude. Unrelated names can still accompany a legitimate edit.
    pending = wa / ".gitignore"
    pending.write_text(initial + "private.out\n")
    output = wa / "private.out"
    output.write_text("not for handoff")
    view(a, "status", path="private.out", fail=True)
    view(a, "merge", aa, fail=True)
    assert rules.read_text() == initial and not (root / "private.out").exists()
    output.unlink()
    allowed = wa / "public.out"
    allowed.write_text("source")
    assert view(a, "status", path="public.out")["changes"][0]["action"] == "create"
    allowed.unlink()
    pending.write_text(initial)
    assert view(a, "status")["total"] == 0

    # Real CLI with no MCP lease. Two paths, same mounted files, child and stdin.
    view(a, "close", aa)
    script = ("const fs=require('fs');const file=process.argv[1];"
              "fs.writeFileSync(file,fs.readFileSync(0));"
              "if(fs.readFileSync('frontend/index.ts','utf8')===process.argv[2])process.exit(7)")
    cli = client.se(binary, "project", "view-run", "Demo", aa["view_id"], "--",
                    "node", "-e", script, str(root / "frontend/index.ts"), BAD, input_text=BAD)
    assert cli.returncode == 7, (cli.stdout, cli.stderr)
    wa = Path(view(a, "ghost", aa)["work_path"])
    assert call(a, "read", target="frontend/index.ts")["content"] == BAD
    assert (root / "frontend/index.ts").read_text() == GOOD
    assert "TS2322" in tool(a, tsc + ["--incremental"], code=2)
    assert (wa / "tsconfig.tsbuildinfo").exists() and not (root / "tsconfig.tsbuildinfo").exists()
    tool(b, tsc)
    child = ("const cp=require('child_process');process.stdout.write("
             "cp.execFileSync('/bin/cat',[process.argv[1]]));"
             "console.log(process.cwd());console.log(process.env.NAME);process.exit(3)")
    out = tool(a, ["node", "-e", child, root / "frontend/index.ts"], code=3, cwd="frontend",
               env={"NAME": "literal $argument"})
    assert out == BAD + str(root / "frontend") + "\nliteral $argument\n", out
    assert tool(a, ["cat"], stdin="hello\n") == "hello\n"
    tool(a, ["sh", "-ec", 'test ! -e "$1"; test ! -e "$2"; ! echo no > node_modules/check',
             "fixture", home, root / ".git"])
    assert (root / "node_modules/check").read_bytes() == b"shared"
    call(a, "write", target=str(root / "frontend/index.ts"), content=GOOD, overwrite=True)
    assert not (wa / "target").exists()
    tool(a, ["cargo", "check", "--locked", "--offline"])
    view(a, "close", aa)
    wa = Path(view(a, "ghost", aa)["work_path"])
    assert (wa / "target/debug").exists() and not (root / "target").exists()
    marker = wa / "target/CACHEDIR.TAG"
    assert marker.read_bytes().startswith(CACHE_SIGNATURE)
    refused(lambda: marker.replace(wa / "exported"))
    assert marker.exists() and not (wa / "exported").exists()
    assert not view(a, "status")["changes"]
    print("Ghost workspace: CLI, child, absolute paths, cwd, exit, TS workspaces and local Cargo", flush=True)

    # Writers, including a writable shared mapping left after close, gate publication.
    with (wa / "large").open("r+b") as f:
        view(a, "merge", aa, fail=True)
        view(a, "close", aa, fail=True)
    mapped_writer(wa / "large", a, aa, view)
    job = call(a, "shell", argv=["cat"], keep_stdin_open=True, background=True)
    view(a, "merge", aa, fail=True)
    assert a.wait_job(call(a, "job_cancel", job_id=job["job_id"]))["status"] == "cancelled"
    with (wa / "late").open("rb") as old:
        (wa / "replacement").write_text("after")
        (wa / "replacement").replace(wa / "late")
        assert old.read() == b"before" and (wa / "late").read_text() == "after"
    (wa / "removed").unlink()
    call(a, "write", target="created", content="new")
    (wa / "change").write_text("FIRST\nmiddle\nlast\n")
    (wb / "change").write_text("first\nmiddle\nLAST\n")
    (root / "late").chmod(0o400)
    # The refusal names the entry and the condition (2026-12-15 batch).
    refusal = view(a, "merge", aa, fail=True)["error"]
    assert "für Datei late: schreibgeschützt (Modus 0400" in refusal, refusal
    assert (root / "change").read_text() == ORIGINAL and not (root / "created").exists()
    (root / "late").chmod(0o460)  # owner r--, group rw- is not owner write
    refusal = view(a, "merge", aa, fail=True)["error"]
    assert "für Datei late: kein Schreibrecht für das Konto von se" in refusal, refusal
    assert "Modus 0460" in refusal, refusal
    assert (root / "change").read_text() == ORIGINAL and not (root / "created").exists()
    (root / "late").chmod(0o644)
    assert view(a, "merge", aa)["merged"]
    assert (root / "change").stat().st_mode & 0o777 == 0o750
    assert (root / "late").read_text() == "after" and not (root / "removed").exists()
    assert not (root / "target").exists() and not (root / "tsconfig.tsbuildinfo").exists()
    assert (root / ".env.test").read_text() == "outside"
    for path in ("coverage", "frontend/generated-a.tmp", "info-output"):
        assert not (root / path).exists()
    assert (wb / "late").read_text() == "before" and not (wb / "created").exists()
    assert (wb / "removed").read_text() == "kept"
    refused(lambda: (wa / "forbidden").write_text("sealed"))
    view(a, "close", aa)
    sealed = view(a, "ghost", aa)
    assert sealed["merged"]
    refused(lambda: (Path(sealed["work_path"]) / "forbidden").write_text("sealed"))
    view(a, "close", aa)
    view(a, "discard", aa, confirm_discard=True)
    assert (home / "backups").is_dir() and shared.exists()
    view(b, "close", bb)
    wb = Path(view(b, "ghost", bb)["work_path"])
    assert (wb / "late").read_text() == "before"
    assert view(b, "status", path="change")["changes"][0]["action"] == "combine"
    assert view(b, "merge", bb)["merged"] and (root / "change").read_text() == "FIRST\nmiddle\nLAST\n"
    view(b, "close", bb)
    cc = view(a, "ghost")
    wc = Path(cc["work_path"])
    assert (wc / "created").read_text() == "new" and not (wc / "removed").exists()
    assert (wc / "late").read_text() == "after"
    print("Ghost late_read: frozen writers, atomic editor save, protected handoff, A/B/C", flush=True)

    (wc / "first-add").write_bytes(b"atomic")
    (wc / "late").write_text("agent")
    (root / "late").write_text("project")

    def decide():
        status = view(a, "status", path="late")
        change = status["changes"][0]
        assert change["action"] == "conflict" and change["texts"]["base"] == "after"
        return [{"take": "agent", "path": "late", "token": change["token"]}]

    choice = decide()
    assert not view(a, "merge", cc)["merged"]
    (root / "late").write_text("newer")
    view(a, "merge", cc, resolutions=choice, fail=True)
    assert not (root / "first-add").exists()
    assert view(a, "merge", cc, resolutions=decide())["merged"]
    assert (root / "late").read_text() == "agent"
    view(a, "close", cc)
    dd = view(a, "ghost")
    wd = Path(dd["work_path"])
    cache_boundaries(wd)
    assert (wd / "node_modules/check").read_bytes() == b"shared"
    with (wd / "node_modules/check").open("rb", buffering=0) as held:
        (root / "node_modules/check").write_bytes(b"mutated")
        # An open handle never serves bytes the host rewrote in place.
        refused(held.read)
    # A new open follows the host (npm rewrites and replaces packages).
    assert (wd / "node_modules/check").read_bytes() == b"mutated"
    # A stale handle must not acquire authority over a later mount.
    fd = os.open(wd, os.O_PATH | os.O_DIRECTORY)
    try:
        view(a, "close", dd)
        resumed = Path(view(a, "ghost", dd)["work_path"])
        assert resumed != wd
        # A detached lease loses the proof of direct creation.
        refused(lambda: (resumed / "target-session").rename(resumed / "target"))
        assert (resumed / "target-session/CACHEDIR.TAG").read_bytes() == CACHE_SIGNATURE + b"\n"
        assert not (resumed / "target").exists()
        refused(lambda: os.open("no", os.O_CREAT | os.O_WRONLY, 0o600, dir_fd=fd))
        assert not (resumed / "no").exists()
    finally:
        os.close(fd)
    view(a, "close", dd)
    for old in (bb, cc, dd):
        view(a, "discard", old, confirm_discard=True)
    for path in ("target", "target-pending", "target-renamed", "target-session", "notes"):
        assert not (root / path).exists()
    assert (root / "change").read_text() == "FIRST\nmiddle\nLAST\n"
    assert not shared.exists() and not mounts(temp)
    print("Ghost handoff: stale choice, package replacement, stale mount descriptor, disposal", flush=True)
    rename_contract(a, root, view)
    from agent_ghost_fixes import run as batch_cases
    batch_cases(connect, view, call, root)
    assert not shared.exists() and not mounts(temp)
    relay_contract(binary, launcher, temp, client, connect, view, call, root)
    assert not mounts(temp)


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def relay_contract(binary, launcher, temp, client, connect, view, call, root):
    install = temp / "install"
    install.mkdir(mode=0o700)
    shutil.copyfile(binary, install / "se")
    (install / "se").chmod(0o755)
    cargo = Path(__file__).with_name("Cargo.toml")
    version = tomllib.loads(cargo.read_text())["workspace"]["package"]["version"]
    subprocess.run([launcher, "--provision", "--root", install,
                    "--runtime-source", binary, "--runtime-sha256", sha(binary),
                    "--launcher-source", launcher, "--launcher-sha256", sha(launcher),
                    "--version", version], check=True, timeout=120, env=client.env)
    manifest = json.loads((install / "mcp/current.v1.json").read_text())
    registered = install / "mcp/launchers" / manifest["launcher_sha256"] / launcher.name
    runtime = install / manifest["runtime_file"]

    def child(pid, image):
        pids = {int(i) for t in (Path("/proc") / str(pid) / "task").iterdir()
                for i in (t / "children").read_text().split()}
        matches = []
        for pid in pids:
            proc = Path("/proc") / str(pid)
            try:
                if ((proc / "exe").samefile(image)
                        and (proc / "cmdline").read_bytes().split(b"\0")[1:2] == [b"mcp"]):
                    matches.append(pid)
            except FileNotFoundError:
                continue
        assert len(matches) == 1, (image, matches)
        return matches[0]

    def victim(session):
        return child(child(session.process.pid, registered), runtime)

    def all_stopped(proc):
        # A group stop need not reach the stdin reader at the same instant
        # as the leader. A thread exiting during enumeration requires a retry.
        tasks = proc / "task"
        threads = set(tasks.iterdir())
        try:
            for thread in threads:
                status = (thread / "status").read_text()
                if not any(line.split()[1] == "T" for line in status.splitlines()
                           if line.startswith("State:")):
                    return False
        except FileNotFoundError:
            return False
        return bool(threads) and threads == set(tasks.iterdir())

    legacy = connect("legacy", registered, SE_MCP_RELAY_CHILD="1")
    assert legacy.tools()
    assert "newer relay" in str(view(legacy, "ghost", fail=True))
    assert not view(legacy, "list")["views"]
    normal = connect("ordinary", registered)
    old = victim(normal)
    os.kill(old, signal.SIGKILL)
    deadline = time.monotonic() + 60
    while True:
        event = normal.messages.get(timeout=max(0, deadline - time.monotonic()))
        assert event is not None
        if event.get("method") == "notifications/tools/list_changed":
            break
    assert normal.tools() and victim(normal) != old

    bound = connect("guarded", registered)
    handle = view(bound, "ghost")
    call(bound, "write", target="survivor", content="retained")
    sentinel = root / "late"
    before = sentinel.read_bytes()
    pid = victim(bound)
    os.kill(pid, signal.SIGSTOP)
    try:
        # The host pipe can already be empty while the relay is still
        # parsing a line. Observe the stopped runtime's input instead.
        import fcntl
        import termios
        import array
        proc = Path("/proc") / str(pid)
        deadline = time.monotonic() + 10
        while not all_stopped(proc):
            assert time.monotonic() < deadline, "runtime did not stop"
            time.sleep(.02)
        fd = os.open(proc / "fd/0", os.O_RDONLY | os.O_NONBLOCK)
        try:
            size = array.array("i", [0])
            fcntl.ioctl(fd, termios.FIONREAD, size, True)
            assert size[0] == 0, "unexpected pending input before the sentinel"
            bound.send({"jsonrpc": "2.0", "id": 9001, "method": "tools/call",
                        "params": {"name": "write", "arguments": {
                            "target": str(sentinel), "content": "not replayed", "overwrite": True}}})
            while True:
                fcntl.ioctl(fd, termios.FIONREAD, size, True)
                if size[0] > 0:
                    break
                assert time.monotonic() < deadline, "relay did not forward the sentinel"
                time.sleep(.02)
        finally:
            os.close(fd)
    finally:
        os.kill(pid, signal.SIGKILL)
    events = []
    deadline = time.monotonic() + 60
    while (event := bound.messages.get(timeout=max(0, deadline - time.monotonic()))) is not None:
        events.append(event)
    bound.process.wait(timeout=10)
    assert any(e.get("id") == 9001 and e["error"]["code"] == -32001 for e in events), events
    assert not any(e.get("method") == "notifications/tools/list_changed" for e in events)
    assert sentinel.read_bytes() == before and not (root / "survivor").exists()
    after = connect("after-crash", registered)
    view(after, "ghost", handle)
    assert call(after, "read", target="survivor")["content"] == "retained"
    view(after, "close", handle)
    view(after, "discard", handle, confirm_discard=True)
    # Pinning lasts to EOF, even if the host had just closed/discarded the view.
    os.kill(victim(after), signal.SIGKILL)
    deadline = time.monotonic() + 60
    while (event := after.messages.get(timeout=max(0, deadline - time.monotonic()))) is not None:
        assert event.get("method") != "notifications/tools/list_changed", event
    after.process.wait(timeout=10)
    print("Ghost relay: legacy refused, ordinary restart, no replay through close, resume after SIGKILL", flush=True)
