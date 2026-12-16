"""Real Windows branch of test-agent-views-task.py; never a separate entrypoint."""
from contextlib import closing
import ctypes
from ctypes import wintypes
import json
import mmap
import os
from pathlib import Path
import sqlite3
import subprocess as sp
import time

BASE = b"first\nmiddle\nlast\n"


def run(*args, **kw):
    return sp.run(args, check=True, timeout=60, capture_output=True, **kw).stdout


def refused(operation):
    try:
        operation()
    except OSError:
        return
    raise AssertionError("access unexpectedly allowed")


def fixture(root):
    root.mkdir()
    # TemporaryDirectory supplies a protected Windows DACL. Establish the
    # project's default inheritance before creating any files or junctions.
    # Never reset the temp parent, existing project files or link targets.
    run("icacls.exe", root, "/reset")
    (root / "src").mkdir()
    (root / "src/main.txt").write_bytes(BASE)
    for name in ("late", "cold", "removed", "renamed"):
        (root / name).write_bytes(name.encode())
    (root / "large").write_bytes(b"abcd" * 1048576)
    (root / ".gitignore").write_bytes(b"node_modules/\n.se-project/\ncoverage/\n*.tmp\n")
    for args in (["init", "-q"], ["config", "core.autocrlf", "false"], ["add", "."],
                 ["-c", "user.name=Ghost", "-c", "user.email=fixture@example.invalid",
                  "-c", "commit.gpgsign=false", "commit", "-qm", "base"]):
        run("git", *args, cwd=root)
    (root / "local-only").write_bytes(b"untracked")
    modules = root / "node_modules"
    modules.mkdir()
    (modules / "test").write_bytes(b"package")
    outside = root.parent / "outside"
    outside.mkdir()
    (outside / "secret").write_bytes(b"outside")
    for alias, target in [("workspace", root / "src"), ("escape", outside)]:
        run("cmd.exe", "/D", "/C", "mklink", "/J", modules / alias, target)


def wait_until(predicate):
    deadline = time.monotonic() + 30
    while not predicate():
        assert time.monotonic() < deadline, "timed out waiting for fixture state"
        time.sleep(.1)


def no_directory_reader(work):
    # FILE_LIST_DIRECTORY, share writes/deletes but not reads. A retained
    # ConfinedDirectory root would prevent this open even between MCP calls.
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    create = kernel.CreateFileW
    create.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, wintypes.LPVOID,
                       wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE]
    create.restype = wintypes.HANDLE
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    handle = create(str(work), 1, 2 | 4, None, 3, 0x02000000, None)
    if handle == wintypes.HANDLE(-1).value:
        code = ctypes.get_last_error()
        if code == 32:  # ERROR_SHARING_VIOLATION: allow a transient reader.
            return False
        raise ctypes.WinError(code)
    if not kernel.CloseHandle(handle):
        raise ctypes.WinError(ctypes.get_last_error())
    return True


def profile_folder(work):
    # Resolve this exact lease via userenv, not the runner's LOCALAPPDATA
    # variable (the isolated MCP client has a different environment).
    userenv = ctypes.WinDLL("userenv")
    security = ctypes.WinDLL("advapi32")
    sid = wintypes.LPVOID()
    text = wintypes.LPWSTR()
    folder = wintypes.LPWSTR()
    derive = userenv.DeriveAppContainerSidFromAppContainerName
    derive.argtypes = [wintypes.LPCWSTR, ctypes.POINTER(wintypes.LPVOID)]
    convert = security.ConvertSidToStringSidW
    convert.argtypes = [wintypes.LPVOID, ctypes.POINTER(wintypes.LPWSTR)]
    get_folder = userenv.GetAppContainerFolderPath
    get_folder.argtypes = [wintypes.LPCWSTR, ctypes.POINTER(wintypes.LPWSTR)]
    assert derive(work.name, ctypes.byref(sid)) == 0
    try:
        assert convert(sid, ctypes.byref(text))
        hr = get_folder(text, ctypes.byref(folder))
        assert hr == 0, f"GetAppContainerFolderPath: {hr:#x}"
        path = Path(folder.value)
        assert path.is_dir() and work.name.casefold() in [p.casefold() for p in path.parts]
        return path
    finally:
        if folder:
            ctypes.windll.ole32.CoTaskMemFree(ctypes.cast(folder, wintypes.LPVOID))
        if text:
            ctypes.windll.kernel32.LocalFree(ctypes.cast(text, wintypes.LPVOID))
        security.FreeSid(sid)


def reader(session, stop=False):
    # This fixture's own direct Git child only. Never kill a machine-wide git.exe.
    script = (f"$p=@(Get-CimInstance Win32_Process -Filter 'ParentProcessId={session.process.pid}' | "
              "Where-Object { $_.Name -eq 'git.exe' -and $_.CommandLine -match 'cat-file --batch' });"
              "foreach ($item in $p) { if ($item.ExecutablePath -notin @("
              r'"$env:ProgramFiles\Git\ucrt64\bin\git.exe", "$env:ProgramFiles\Git\mingw64\bin\git.exe"'
              ")) { throw ('Unexpected Git reader: ' + $item.ExecutablePath) } };")
    if stop:
        script += ("if ($p.Count -ne 1) {throw 'expected exactly one fixture reader'};"
                   "Stop-Process -Id $p[0].ProcessId -Force -ErrorAction Stop;")
    return int(run("pwsh.exe", "-NoProfile", "-Command", script + "$p.Count"))


def child_marker(work, name):
    # The *child* writes its own PID; hold that exact process, not a name
    # or a PID that could be recycled while waiting for the job to die.
    marker = work / (name + ".tmp")

    def hold():
        if not marker.exists() or not marker.read_bytes().strip():
            return False
        return True

    wait_until(hold)
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    kernel.OpenProcess.restype = wintypes.HANDLE
    kernel.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
    kernel.WaitForSingleObject.restype = wintypes.DWORD
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    handle = kernel.OpenProcess(0x100000, False, int(marker.read_bytes()))
    assert handle and kernel.WaitForSingleObject(handle, 0) == 258

    def stopped():
        try:
            assert kernel.WaitForSingleObject(handle, 30000) == 0, "orphaned Ghost process"
        finally:
            kernel.CloseHandle(handle)

    return stopped


def exercise(binary, temp, stack, mcp, call, view):
    root = temp / "Project folder"
    fixture(root)
    client = mcp["Client"](temp, "profile", extra={"GHOST_PARENT_SECRET": "not-for-child"})
    stack.callback(mcp["stop_background_daemons"], [client])
    for key in ("SE_MCP_RELAY_CHILD", "SE_MCP_RELAY_GHOST_GUARD"):
        client.env.pop(key, None)

    def connect(name, **env):
        session = mcp["McpSession"](binary, client, "initialize", temp, name, extra_env=env)
        stack.callback(session.close)
        return session

    def tool(session, **args):
        job = session.wait_job(call(session, "shell", **args))
        assert job["status"] == "completed" and job["exit_code"] == 0, job
        return job["stdout"]["text"]

    a, b = connect("first"), connect("second")
    call(a, "project", action="create", name="Demo", folder=str(root), work_folders=["."])

    def background(session, work, name):
        child = (f"[IO.File]::WriteAllText('{work}\\{name}.tmp',[string]$PID); "
                 "Start-Sleep -Seconds 180")
        job = call(session, "shell", shell="cmd", background=True,
                   command=f'pwsh.exe -NoProfile -NonInteractive -Command "{child}"')
        return job, child_marker(work, name)

    def test_windows_protection_and_relay():
        legacy = connect("legacy", SE_MCP_RELAY_CHILD="1")
        assert "newer relay" in str(view(legacy, "ghost", fail=True))
        assert not view(a, "list")["views"]
        run(binary, "project", "protect", "Demo", "ghost-only", env=client.env)
        direct = connect("outside")
        call(direct, "write", target=str(root / "late"), content="bad", overwrite=True, fail=True)
        assert (root / "late").read_bytes() == b"late"
        guarded = connect("guarded", SE_MCP_RELAY_CHILD="1", SE_MCP_RELAY_GHOST_GUARD="1")
        g = view(guarded, "ghost")
        # A visible drive letter alone is insufficient. A Win32 caller must
        # resolve the actual assigned drive and the lease through its handle.
        work = Path(g["work_path"])
        assert work.is_absolute() and work.resolve(strict=True) == work, work
        assert (work / "late").read_bytes() == b"late"
        view(guarded, "close", g)
        assert not work.exists()
        view(guarded, "discard", g, confirm_discard=True)

    test_windows_protection_and_relay()
    aa, bb = view(a, "ghost"), view(b, "ghost")
    assert aa["view_mode"] == bb["view_mode"] == "ghost"
    home = client.app_data / "agent-views" / aa["view_id"]
    other = home.parent / bb["view_id"]
    wa, wb = Path(aa["work_path"]), Path(bb["work_path"])

    def test_windows_git_basis_reader_crash_and_ignores():
        assert wa.drive != wb.drive and wa.name != wb.name
        assert json.loads((home / "ghost.json").read_bytes())["generation"] == \
            json.loads((other / "ghost.json").read_bytes())["generation"]
        assert not (wa / ".git").exists() and not (wa / ".se-project").exists()
        assert (wa / "large").read_bytes() == (root / "large").read_bytes()
        assert (wa / "local-only").read_bytes() == b"untracked"
        call(a, "read", target=str(wb / "late"), fail=True)
        assert reader(a, stop=True) == 1
        for name in ("cold", "removed"):
            call(a, "read", target=name, fail=True)
        assert reader(a) == 0
        view(a, "close", aa)
        assert not wa.exists() and not (home / "index.json").exists()
        db = home / "delta/overlay.sqlite"
        with closing(sqlite3.connect(db.as_uri() + "?mode=ro", uri=True)) as conn:
            for table in ("nodes", "blocks", "gone"):
                assert conn.execute("SELECT COUNT(*) FROM " + table).fetchone() == (0,)
        new = Path(view(a, "ghost", aa)["work_path"])
        assert new.name != wa.name and (new / "cold").read_bytes() == b"cold"
        (new / "coverage").mkdir()
        (new / "coverage/x").write_bytes(b"cache")
        (new / "output.tmp").write_bytes(b"ignored")
        assert view(a, "status")["total"] == 0
        rules = (root / ".gitignore").read_bytes()
        (new / "public").write_bytes(b"public")
        (root / ".gitignore").write_bytes(rules + b"public\n")
        view(a, "merge", aa, fail=True)
        assert not (root / "public").exists()
        (root / ".gitignore").write_bytes(rules)
        # A proposed (not yet published) control file is checked in the
        # mounted work tree, including a non-canonical input spelling.
        (new / ".GITIGNORE").write_bytes(rules + b"public\n")
        assert "Git schließt" in str(view(a, "merge", aa, fail=True))
        assert not (root / "public").exists()
        (new / ".gitignore").write_bytes(rules)
        (new / "public").unlink()
        (new / "Scratch.TSBUILDINFO").write_bytes(b"private")
        assert not view(a, "status")["changes"]
        return new

    wa = test_windows_git_basis_reader_crash_and_ignores()

    def test_windows_names_case_and_rename():
        assert "main.txt" in os.listdir(wa / "SRC")
        call(a, "write", target=str(root / "SRC/MAIN.TXT").swapcase(), content="FIRST\nmiddle\nlast\n",
             overwrite=True)
        assert (wa / "src/MAIN.TXT").read_bytes() == b"FIRST\nmiddle\nlast\n"
        assert (wb / "src/main.txt").read_bytes() == BASE
        assert (root / "src/main.txt").read_bytes() == BASE
        refused(lambda: (wa / "renamed").rename(wa / "RENAMED"))
        refused(lambda: (wa / "late:ads").write_bytes(b"x"))
        refused(lambda: (wa / "LONGNA~1.TXT").write_bytes(b"x"))
        call(a, "write", target="src/COM1.txt", content="bad", fail=True)
        (wa / "renamed").rename(wa / "Different")
        assert (wa / "different").read_bytes() == b"renamed"
        assert not (wa / "renamed").exists()
        with (wa / "large").open("r+b") as f:
            f.truncate(4)
            f.truncate(8)
        with (wa / "large").open("ab") as f:
            f.write(b"!")
        assert (wa / "large").read_bytes() == b"abcd\0\0\0\0!"

    test_windows_names_case_and_rename()

    def test_windows_packages_and_workspace_links():
        modules = wa / "node_modules"
        assert (modules / "workspace/main.txt").read_bytes().startswith(b"FIRST")
        call(a, "read", target="node_modules/workspace/main.txt", fail=True)
        refused(lambda: (modules / "escape/secret").read_bytes())
        refused(lambda: (modules / "workspace/main.txt").write_bytes(b"bad"))
        refused(lambda: (modules / "test").write_bytes(b"bad"))
        live = root / "node_modules/test"
        for replacement in [False, True]:
            with (modules / "test").open("rb", buffering=0) as old:
                new = os.urandom(18)
                if replacement:
                    live.with_suffix(".new").write_bytes(new)
                    live.with_suffix(".new").replace(live)
                else:
                    live.write_bytes(new)
                assert (modules / "test").read_bytes() == new
                refused(old.read)
        live.unlink()
        refused(lambda: (modules / "test").read_bytes())
        (live.parent / "fresh").mkdir()
        (live.parent / "fresh/package.json").write_bytes(b"{}")
        assert (modules / "FRESH/Package.json").read_bytes() == b"{}"
        live.write_bytes(b"back")
        assert (modules / "test").read_bytes() == b"back"

    test_windows_packages_and_workspace_links()

    def test_windows_appcontainer_tool_tree_and_isolation():
        call(a, "shell", command="dir", elevated=True, fail=True)
        call(a, "shell", command="dir", session="blocked", fail=True)
        cmd = Path(os.environ["SystemRoot"]) / "System32/cmd.exe"
        assert "quoted" in tool(a, shell="cmd", command=f'"{cmd}" /D /C echo quoted')
        profile = profile_folder(wa)
        assert "mixed" in tool(a, argv=[str(cmd).swapcase(), "/D", "/C", "echo", "mixed"])
        # Real cmd child, absolute argument, cwd, adjacent root and inherited environment.
        output = tool(a, shell="cmd", cwd="src", env={"SRC": str(root), "NEAR": str(root)+"-next"},
                      command=f'cmd /D /C type "{root}\\src\\main.txt" & echo %SRC% & echo %NEAR% & cd')
        assert "FIRST" in output and str(wa).lower() in output.lower() and str(root)+"-next" in output, output
        assert (str(wa) + "\\src").lower() in output.lower(), output
        output = tool(a, command="if ($env:GHOST_PARENT_SECRET) { exit 9 }; "
                      "Set-Content -NoNewline -LiteralPath 'child.txt' -Value 'private'; "
                      "Get-Content -Raw -LiteralPath 'child.txt'")
        assert "private" in output and not (root / "child.txt").exists()
        # This path is assembled *after* launch, so no argument rewriter can protect it.
        (wa / "probe.cmd").write_text(f'@echo off\n(type "{root}\\late") >nul 2>nul && exit /b 9\n'
                                      f'(echo bad >"{root}\\late") 2>nul && exit /b 8\nexit /b 0\n')
        tool(a, argv=["cmd.exe", "/D", "/C", "probe.cmd"])
        assert (root / "late").read_bytes() == b"late"
        (wa / "probe.cmd").unlink()
        job, stopped = background(a, wa, "cancel")
        view(a, "merge", aa, fail=True)
        assert a.wait_job(call(a, "job_cancel", job_id=job["job_id"]))["status"] == "cancelled"
        stopped()
        assert profile.is_dir()
        view(a, "close", aa)
        wait_until(lambda: not profile.exists())
        assert run(binary, "project", "view-run", "Demo", aa["view_id"], "--",
                   "cmd.exe", "/D", "/C", "type", "child.txt", env=client.env,
                   stdin=sp.DEVNULL).strip() == b"private"
        return Path(view(a, "ghost", aa)["work_path"])

    wa = test_windows_appcontainer_tool_tree_and_isolation()

    def test_windows_dokany_lifecycle_freeze_and_recovery():
        view(connect("busy"), "ghost", aa, fail=True)
        with (wa / "late").open("r+b") as writer:
            view(a, "merge", aa, fail=True)
            view(a, "close", aa, fail=True)
            mapping = mmap.mmap(writer.fileno(), 0, access=mmap.ACCESS_WRITE)
        with mapping:
            mapping[0:1] = b"L"
            mapping.flush()
            view(a, "merge", aa, fail=True)
        (wa / "replacement").write_bytes(b"after")
        (wa / "replacement").replace(wa / "late")
        assert (wa / "late").read_bytes() == b"after"
        (wa / "removed").unlink()
        assert call(a, "read", target="late")["content"] == "after"
        wait_until(lambda: no_directory_reader(wa))
        _, stopped = background(a, wa, "killed")
        profile = profile_folder(wa)
        a.process.kill()
        a.process.wait(timeout=30)
        stopped()
        wait_until(lambda: not wa.exists())
        wait_until(lambda: not profile.exists())
        session = connect("resume")
        resumed = Path(view(session, "ghost", aa)["work_path"])
        assert resumed != wa and (resumed / "late").read_bytes() == b"after"
        assert call(session, "read", target="late")["content"] == "after"
        call(session, "read", target=str(wa / "late"), fail=True)
        assert not (resumed / "removed").exists()
        return session, resumed

    a, wa = test_windows_dokany_lifecycle_freeze_and_recovery()

    def test_windows_publish_rights_and_delete():
        original = root / "late"
        before = (root / ".git/index").read_bytes()
        status = view(a, "status")
        expected = {"Different": "create", "child.txt": "create", "large": "update",
                    "late": "update", "removed": "delete", "renamed": "delete",
                    "src/main.txt": "update"}
        assert {c["path"]: c["action"] for c in status["changes"]} == expected, status

        def inherited_rights():
            # Inspect the real originals, not the Dokany ACL. Compare owner,
            # group and DACL again after the successful replacements.
            script = """
                $ErrorActionPreference = 'Stop'
                $rows = foreach ($file in 'large','late','src/main.txt') {
                    $acl = Get-Acl -LiteralPath $file
                    $direct = @($acl.Access | Where-Object { -not $_.IsInherited })
                    [pscustomobject]@{
                        path = $file
                        descriptor = $acl.Sddl
                        inherited = (!$acl.AreAccessRulesProtected -and
                                      $acl.Access.Count -gt 0 -and $direct.Count -eq 0)
                    }
                }
                $rows | ConvertTo-Json -Compress
            """
            records = json.loads(run("pwsh.exe", "-NoProfile", "-NonInteractive",
                                     "-Command", script, cwd=root))
            assert len(records) == 3, records
            assert all(r["inherited"] and r["descriptor"] for r in records), records
            return {r["path"]: r["descriptor"] for r in records}

        def denied_late(reason):
            problem = view(a, "merge", aa, fail=True)
            error = problem.get("error", "")
            assert "late" in error and reason in error, problem
            assert original.read_bytes() == b"late" and not (root / "Different").exists()

        rights = inherited_rights()
        try:
            original.chmod(0o400)
            denied_late("schreibgeschützt")
        finally:
            original.chmod(0o600)
        run("attrib.exe", "+S", original)
        try:
            denied_late("Systemdatei")
        finally:
            run("attrib.exe", "-S", original)
        # Replacing an ancestor with a junction must never authorize a
        # write to its destination, even when the file bytes still match.
        target = temp / "foreign"
        target.mkdir()
        (target / "main.txt").write_bytes(BASE)
        (root / "src").rename(root / "held-src")
        try:
            run("cmd.exe", "/D", "/C", "mklink", "/J", root / "src", target)
            view(a, "merge", aa, fail=True)
            assert (target / "main.txt").read_bytes() == BASE
        finally:
            if (root / "src").is_junction():
                (root / "src").rmdir()
            (root / "held-src").rename(root / "src")
        alias = temp / "hardlink"
        os.link(original, alias)
        try:
            denied_late("Mehrfachlink")
        finally:
            alias.unlink()
        stream = Path(str(original) + ":extra")
        stream.write_bytes(b"stream")
        try:
            denied_late("Zusatzdatenströme")
            assert stream.read_bytes() == b"stream"
        finally:
            stream.unlink()
        run("icacls.exe", original, "/inheritance:d")
        try:
            denied_late("keine vererbte DACL")
        finally:
            run("icacls.exe", original, "/reset")
        assert original.read_bytes() == b"late" and (root / "removed").exists()
        assert not (root / "Different").exists()
        assert view(a, "merge", aa)["merged"]
        assert inherited_rights() == rights
        assert (root / "child.txt").read_bytes() == b"private"
        assert (root / "src/main.txt").read_bytes() == b"FIRST\nmiddle\nlast\n"
        assert (root / "large").read_bytes() == b"abcd\0\0\0\0!"
        assert not (root / "removed").exists() and not (root / "renamed").exists()
        assert (root / "Different").read_bytes() == b"renamed" and original.read_bytes() == b"after"
        assert (root / ".git/index").read_bytes() == before and not (root / "coverage").exists()
        assert not (root / ".cache").exists() and not (root / "output.tmp").exists()
        view(a, "close", aa)
        sealed = view(a, "ghost", aa)
        assert sealed["merged"]
        refused(lambda: (Path(sealed["work_path"]) / "post").write_bytes(b"x"))
        view(a, "close", aa)
        view(a, "discard", aa, confirm_discard=True)
        assert any(p.read_bytes() == b"late" for p in (home / "backups").iterdir())
        assert (wb / "late").read_bytes() == b"late"
        (wb / "late").write_bytes(b"conflict")
        assert view(b, "merge", bb)["conflicts"] == 1
        view(b, "close", bb)
        view(b, "discard", bb, confirm_discard=True)
        assert original.read_bytes() == b"after"

    test_windows_publish_rights_and_delete()
    print("Windows Ghost: protected drive, Git generations, packages, tools and publication", flush=True)
