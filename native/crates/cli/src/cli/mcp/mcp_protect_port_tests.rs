//! Real port-bound MCP shell integration tests (`ShellRegistry::get_or_open_with`
//! with real `port.client.submit` + live `CommandOutcome` + `PWD`/env tracking
//! + `JobSink` timeout finality + `job_input` scopes; Tor 2 T2-10, R3-08, R3-12).
use super::super::exec_session_job::finished_stays_true_after_wait;
use super::super::shell_protect::{
    check_job_input, check_local_command, check_port_command_locked, update_port_after_command,
    JobScope, PortExecState, PortOrigin,
};
use super::super::shell_registry::{Opening, ShellRegistry};
use super::super::shell_tool_shells::{session_shell, LocalHost};
use super::super::targets::Targets;
use super::{record, ID_1};
use crate::cli::shell_session::{
    CommandOutcome, CommandRequest, CommandSink, Dialect, OutcomeStatus, StdinMode, Stream,
    TargetSpec,
};
use crate::elevate::ElevatedSpec;
use crate::project::{
    load_snapshot_with, path_id, ProjectProtection, ProjectStore, SystemProtection,
};
use crate::share::ExecCommand;
use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex};

struct OneShotSink {
    done: Mutex<Option<CommandOutcome>>,
    cv: Condvar,
}

impl OneShotSink {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            done: Mutex::new(None),
            cv: Condvar::new(),
        })
    }

    fn wait(&self) -> CommandOutcome {
        let mut guard = self.done.lock().unwrap();
        while guard.is_none() {
            guard = self.cv.wait(guard).unwrap();
        }
        guard.take().unwrap()
    }
}

impl CommandSink for OneShotSink {
    fn output(&self, _stream: Stream, _bytes: &[u8]) {}
    fn finished(&self, outcome: CommandOutcome) {
        let mut guard = self.done.lock().unwrap();
        *guard = Some(outcome);
        self.cv.notify_all();
    }
}

#[test]
fn project_protect_task_mcp_shell_port_binding_and_job_input() {
    let dir = tempfile::tempdir().unwrap();
    let store = ProjectStore::at(dir.path().join("projects"));
    let work = dir.path().join("arbeit");
    let proj = work.join("Demo");
    let free = work.join("Frei");
    let free_sub = free.join("sub");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::create_dir_all(&free_sub).unwrap();

    store
        .save(&record(ID_1, "Demo", &proj, ProjectProtection::GhostOnly))
        .unwrap();
    let snap = load_snapshot_with(&store, SystemProtection::Absent);
    let env = BTreeMap::new();
    let free_s = path_id::plain_path(&free).to_string_lossy().into_owned();
    let free_sub_s = path_id::plain_path(&free_sub)
        .to_string_lossy()
        .into_owned();
    let proj_s = path_id::plain_path(&proj)
        .to_string_lossy()
        .replace('\\', "/");

    let sh = |cmd: &str| ExecCommand::Shell {
        command: cmd.into(),
    };
    let port_check = |origin: &PortOrigin,
                      st: &PortExecState,
                      dialect: Dialect,
                      cmd: &str,
                      req_cwd: Option<&str>| {
        check_port_command_locked(&snap, origin, st, dialect, &sh(cmd), req_cwd, &env, None)
    };
    assert!(check_local_command(
        &snap,
        &sh(&format!("touch {proj_s}/bad.txt")),
        None,
        Some(&free_s),
        &env,
        None,
        None,
        None
    )
    .is_err());
    assert!(check_local_command(
        &snap,
        &sh("echo ok > good.txt"),
        None,
        Some(&free_s),
        &env,
        None,
        None,
        None
    )
    .is_ok());

    // Open a REAL local shell port via `ShellRegistry::get_or_open_with`, ACTUALLY submit
    // a real command with `env: { P: proj_s }` and `cwd: free_sub`, consume the REAL
    // `CommandOutcome` through `update_port_after_command`, verify `PWD` synced to `free_sub`,
    // and prove the next command touching `$P/leak.txt` is refused (R3-08, R3-12)!
    let (shell_cmd, real_dialect) = session_shell(&LocalHost::detect(), None).unwrap();
    let registry = ShellRegistry::default();
    let port = registry
        .get_or_open_with(
            "pp-port-test",
            Some(Opening::Spec(TargetSpec::Local {
                label: "this device".into(),
                start: ElevatedSpec {
                    command: shell_cmd,
                    cwd: None,
                    env: BTreeMap::new(),
                },
                dialect: real_dialect,
                elevated: false,
            })),
            false,
            Some(free_s.clone()),
            &Targets::default(),
        )
        .unwrap();
    {
        let mut st = port.exec_lock.lock().unwrap();
        assert!(st.verified_cwd.is_some(), "real open must verify cwd");
        assert!(
            st.verified_env.is_some(),
            "real local open must seed verified_env"
        );
        if real_dialect == Dialect::Posix {
            assert_eq!(
                st.verified_env.as_ref().and_then(|m| m.get("PWD")),
                st.verified_cwd.as_ref(),
                "POSIX PWD must start synced to verified_cwd"
            );
        }
        assert!(!st.env_tainted);
        // R4-05 + R5-05: request.cwd AND chained `cd` MUST update effective `$PWD` BEFORE eval!
        let pwd_leak_cmd = if real_dialect == Dialect::PowerShell {
            "Set-Content \"$PWD/leak.txt\" hi"
        } else {
            "touch $PWD/leak.txt"
        };
        let pwd_cwd_err = port_check(
            &port.origin,
            &st,
            real_dialect,
            pwd_leak_cmd,
            Some("../Demo"),
        )
        .unwrap_err();
        assert!(pwd_cwd_err.contains("Projektschutz"), "{pwd_cwd_err}");
        let chain_pwd_cmd = if real_dialect == Dialect::PowerShell {
            "Set-Location ../Demo; Set-Content \"$PWD/leak.txt\" hi"
        } else {
            "cd ../Demo && touch $PWD/leak.txt"
        };
        let chain_err =
            port_check(&port.origin, &st, real_dialect, chain_pwd_cmd, None).unwrap_err();
        assert!(chain_err.contains("Projektschutz"), "{chain_err}");

        let mut pwd_override_env = BTreeMap::new();
        pwd_override_env.insert("PWD".into(), free_s.clone());
        if real_dialect == Dialect::Posix {
            let pwd_ov_err = check_port_command_locked(
                &snap,
                &port.origin,
                &st,
                real_dialect,
                &sh("echo ok"),
                None,
                &pwd_override_env,
                None,
            )
            .unwrap_err();
            assert!(pwd_ov_err.contains("PWD"), "{pwd_ov_err}");
        }

        // Actually execute a real `$PWD`-using command in `free_sub` on the live port (R5-05)!
        let real_pwd_cmd = if real_dialect == Dialect::PowerShell {
            "Set-Content -Path \"$PWD/real_pwd.txt\" -Value ok"
        } else {
            "printf ok > \"$PWD/real_pwd.txt\""
        };
        let mut exported = BTreeMap::new();
        exported.insert("P".into(), proj_s.clone());
        let taints = check_port_command_locked(
            &snap,
            &port.origin,
            &st,
            real_dialect,
            &sh(real_pwd_cmd),
            Some(&free_sub_s),
            &exported,
            None,
        )
        .unwrap();
        let sink = OneShotSink::new();
        port.client
            .submit(
                CommandRequest {
                    command: real_pwd_cmd.into(),
                    cwd: Some(free_sub_s.clone()),
                    env: exported.clone(),
                    stdin: StdinMode::Null,
                },
                sink.clone(),
            )
            .unwrap();
        let live_outcome = sink.wait();
        assert_eq!(live_outcome.status, OutcomeStatus::Completed);
        assert_eq!(live_outcome.exit_code, Some(0));
        assert!(live_outcome.cwd.is_some());
        assert!(
            free_sub.join("real_pwd.txt").is_file(),
            "real port command must write via updated $PWD inside free_sub"
        );
        update_port_after_command(&mut st, &live_outcome, taints, &exported);
        if real_dialect == Dialect::Posix {
            assert_eq!(
                st.verified_env.as_ref().and_then(|m| m.get("PWD")),
                st.verified_cwd.as_ref(),
                "POSIX PWD must stay synced to marker-verified cwd after cd"
            );
            let tainted_open = PortExecState::for_opened(
                &port.origin,
                Some(Dialect::Posix),
                Some(free_s.clone()),
                &pwd_override_env,
            );
            assert!(tainted_open.env_tainted && tainted_open.verified_env.is_none());
            let mut st_pwd_update = st.clone();
            update_port_after_command(&mut st_pwd_update, &live_outcome, false, &pwd_override_env);
            assert!(st_pwd_update.env_tainted && st_pwd_update.verified_env.is_none());
        }
        // PowerShell port does NOT fabricate fake `$env:PWD` from `Set-Location` (R5-05)!
        let ps_state = PortExecState::for_opened(
            &port.origin,
            Some(Dialect::PowerShell),
            Some(free_sub_s.clone()),
            &BTreeMap::new(),
        );
        assert_ne!(
            ps_state.verified_env.as_ref().and_then(|m| m.get("PWD")),
            Some(&free_sub_s)
        );

        let leak_cmd = if real_dialect == Dialect::PowerShell {
            "Set-Content $env:P/leak.txt hi"
        } else {
            "touch $P/leak.txt"
        };
        let leak_err = port_check(&port.origin, &st, real_dialect, leak_cmd, None).unwrap_err();
        assert!(leak_err.contains("Projektschutz"), "{leak_err}");
    }
    let _ = registry.close("pp-port-test");

    // `for_opened` edge cases: missing cwd, elevated, attachable, AttachedExternal, GIT_DIR!
    let local_private = PortOrigin::for_opened("local", 1, false);
    let local_elevated = PortOrigin::for_opened("local elevated", 2, false);
    let local_attachable = PortOrigin::for_opened("local", 3, true);
    let remote = PortOrigin::for_opened("ssh:prod", 4, false);

    let no_cwd_state =
        PortExecState::for_opened(&local_private, Some(Dialect::Posix), None, &BTreeMap::new());
    assert!(no_cwd_state.verified_cwd.is_none() && no_cwd_state.verified_env.is_none());
    let no_cwd_err = port_check(
        &local_private,
        &no_cwd_state,
        Dialect::Posix,
        "echo hi",
        Some(&free_s),
    )
    .unwrap_err();
    assert!(no_cwd_err.contains("Projektschutz"), "{no_cwd_err}");

    let elev_state = PortExecState::for_opened(
        &local_elevated,
        Some(Dialect::Posix),
        Some(free_s.clone()),
        &BTreeMap::new(),
    );
    assert!(elev_state.verified_env.is_none() && elev_state.env_tainted);
    assert!(port_check(
        &local_elevated,
        &elev_state,
        Dialect::Posix,
        "echo hi",
        None
    )
    .is_err());

    let mut git_open_env = BTreeMap::new();
    git_open_env.insert("GIT_DIR".into(), proj_s);
    let git_env_state = PortExecState::for_opened(
        &local_private,
        Some(Dialect::Posix),
        Some(free_s.clone()),
        &git_open_env,
    );
    let git_err = port_check(
        &local_private,
        &git_env_state,
        Dialect::Posix,
        "git status",
        None,
    )
    .unwrap_err();
    assert!(git_err.contains("Projektschutz"), "{git_err}");

    let clean_state = PortExecState::for_opened(
        &local_private,
        Some(Dialect::Posix),
        Some(free_s),
        &BTreeMap::new(),
    );
    assert!(port_check(&remote, &clean_state, Dialect::Posix, "rm -rf /tmp/x", None).is_ok());
    assert!(port_check(
        &PortOrigin::AttachedExternal,
        &clean_state,
        Dialect::Posix,
        "echo hi",
        None
    )
    .is_err());
    assert!(port_check(
        &local_attachable,
        &clean_state,
        Dialect::Posix,
        "echo hi",
        None
    )
    .is_err());
    assert!(port_check(
        &local_private,
        &clean_state,
        Dialect::Posix,
        "touch x",
        Some("../Demo")
    )
    .is_err());
    // R7-03: stale `OLDPWD` is invalidated on POSIX ports; expandable `$OLDPWD` without a
    // tracked same-command `cd` fails closed, while literal `'$OLDPWD'` stays allowed, and
    // explicit `OLDPWD` in `request.env` is refused!
    assert!(port_check(
        &local_private,
        &clean_state,
        Dialect::Posix,
        "touch \"$OLDPWD/a\"",
        None
    )
    .is_err());
    assert!(port_check(
        &local_private,
        &clean_state,
        Dialect::Posix,
        "echo '$OLDPWD'",
        None
    )
    .is_ok());
    let mut oldpwd_override = BTreeMap::new();
    oldpwd_override.insert("OLDPWD".into(), free.to_string_lossy().into_owned());
    assert!(check_port_command_locked(
        &snap,
        &local_private,
        &clean_state,
        Dialect::Posix,
        &sh("echo hi"),
        None,
        &oldpwd_override,
        None,
    )
    .is_err());

    let mut state = clean_state;
    let failed_outcome = CommandOutcome {
        status: OutcomeStatus::Failed,
        exit_code: Some(1),
        cwd: None,
        session_ended: false,
        message: Some("err".into()),
    };
    update_port_after_command(&mut state, &failed_outcome, false, &BTreeMap::new());
    assert!(state.env_tainted);
    assert!(port_check(&local_private, &state, Dialect::Posix, "echo hi", None).is_err());

    // `JobSink` permanent completion flag stays `true` after `wait()` (Tor 2 T2-10)!
    assert!(finished_stays_true_after_wait());

    // `job_input` scope checks:
    assert!(check_job_input(&snap, JobScope::LocalUnverified, 5, "", true).is_ok());
    assert!(check_job_input(&snap, JobScope::Remote, 5, "ls\n", false).is_ok());
    assert!(check_job_input(
        &snap,
        JobScope::GhostSandbox { view_generation: 5 },
        5,
        "ok\n",
        false
    )
    .is_ok());
    assert!(check_job_input(
        &snap,
        JobScope::GhostSandbox { view_generation: 4 },
        5,
        "stale\n",
        false
    )
    .is_err());
    assert!(check_job_input(&snap, JobScope::LocalPlain, 5, "bad\n", false).is_err());
    assert!(check_job_input(
        &snap,
        JobScope::SnapshotView { view_generation: 5 },
        5,
        "bad\n",
        false
    )
    .is_err());
    assert!(check_job_input(&snap, JobScope::LocalUnverified, 5, "bad\n", false).is_err());
}
