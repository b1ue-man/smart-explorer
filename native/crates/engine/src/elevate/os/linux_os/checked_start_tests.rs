//! Tests of the checked start (`checked_start.rs`, `checked_start.sh`) and
//! of pkexec's stream hand-over. The script also runs without root (the
//! copy then belongs to the account that runs it), so its checks run in
//! every `cargo test`; the pkexec test needs pkexec and a polkit rule that
//! grants the runner's account `org.freedesktop.policykit.exec` without a
//! question (suite crates-task).
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::super::helper_args::{self, HelperCall};
use super::super::types::{ElevatedCommand, ElevatedEvent, ElevatedExit, ElevatedSpec, Elevation};
use super::super::wire::{self, FromHelper, ToHelper};
use super::checked_start::{self, Requested};

/// A fresh directory for one test's files.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "se-elevate-rest-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// A shell script standing in for se; it first removes its checked copy.
    fn stand_in(&self, name: &str, body: &str) -> Requested {
        let path = self.path(name);
        let script = format!("#!/bin/sh\nrm -rf -- \"${{0%/se}}\"\n{body}");
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        Requested {
            sha256: checked_start::sha256_of(&path).unwrap(),
            source: path,
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// Runs `program` with `args`, writes `input` to its standard input.
fn run(program: &str, args: Vec<OsString>, input: &[u8]) -> Output {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    // The refused start never reads its input.
    let _ = stdin.write_all(input);
    drop(stdin);
    child.wait_with_output().unwrap()
}

/// The stand-in that reports its arguments, input, own path and account.
const REPORTING: &str = "read line\n\
printf 'args:%s|in:%s|uid:%s|self:%s\\n' \"$*\" \"$line\" \"$(id -u)\" \"$0\"\n\
echo err >&2\n\
exit 7\n";

/// `self:` of a reporting stand-in is the checked copy, not the source.
fn assert_ran_from_a_checked_copy(stdout: &str, source: &Path) {
    let copy = stdout
        .trim_end()
        .rsplit_once("|self:")
        .map(|(_, copy)| PathBuf::from(copy))
        .expect("the stand-in names its path");
    assert_ne!(copy, source);
    assert_eq!(copy.file_name().unwrap(), "se");
    let dir = copy.parent().unwrap();
    assert!(dir
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("se-elevate."));
    assert!(["/tmp", "/var/tmp", "/root"].contains(&dir.parent().unwrap().to_str().unwrap()));
    // The stand-in removed its copy, as the real helper does.
    assert!(!dir.exists());
}

#[test]
fn elevate_rest_task_checked_start_runs_only_the_checked_copy() {
    let scratch = Scratch::new();
    let requested = scratch.stand_in("se", REPORTING);
    let output = run(
        checked_start::SH,
        checked_start::shell_args(&requested, &strings(&["exec", "--", "x y"])),
        b"ping\n",
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    // SAFETY: geteuid has no preconditions and cannot fail.
    let own_uid = unsafe { libc::geteuid() };
    assert!(
        stdout.starts_with(&format!(
            "args:elevated exec -- x y|in:ping|uid:{own_uid}|self:"
        )),
        "{stdout}"
    );
    assert_ran_from_a_checked_copy(&stdout, &requested.source);
    assert_eq!(String::from_utf8_lossy(&output.stderr), "err\n");
    assert_eq!(output.status.code(), Some(7));
}

#[test]
fn elevate_rest_task_checked_start_refuses_a_swapped_program() {
    let scratch = Scratch::new();
    let requested = scratch.stand_in("se", REPORTING);
    // Another program takes the file's place after the request was made.
    let marker = scratch.path("foreign-code-ran");
    std::fs::write(
        &requested.source,
        format!("#!/bin/sh\ntouch '{}'\necho ran\n", marker.display()),
    )
    .unwrap();
    let output = run(
        checked_start::SH,
        checked_start::shell_args(&requested, &strings(&["exec", "--", "true"])),
        b"",
    );
    assert_eq!(output.status.code(), Some(checked_start::EXIT_HASH_DIFFERS));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("SHA-256 differs") && stderr.contains("nothing ran as root"),
        "{stderr}"
    );
    assert!(!marker.exists(), "the swapped program must not run");
}

#[test]
fn elevate_rest_task_polkit_dialog_names_se_and_the_command() {
    assert!(checked_start::SCRIPT.starts_with(": Smart Explorer checked se "));
    let requested = Requested {
        source: PathBuf::from("/proc/4242/exe"),
        sha256: "ab".repeat(32),
    };
    let call = HelperCall {
        spec: ElevatedSpec {
            command: ElevatedCommand::Argv {
                program: "/usr/bin/apt-get".into(),
                args: strings(&["install", "-y", "nginx"]),
            },
            cwd: Some("/".into()),
            env: BTreeMap::new(),
        },
        pipe: None,
        image_hash: Some(requested.sha256.clone()),
    };
    let helper = helper_args::build("exec", &call);
    let pkexec = super::pkexec_command(&requested, &helper);
    assert_eq!(pkexec.get_program(), "/usr/bin/pkexec");
    let args: Vec<String> = pkexec
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    assert_eq!(args[0], "--disable-internal-agent");
    assert_eq!(args[1], checked_start::SH);
    assert_eq!(args[2], "-c");
    assert_eq!(args[3], checked_start::SCRIPT);
    assert_eq!(&args[5..7], ["/proc/4242/exe", "ab".repeat(32).as_str()]);
    assert_eq!(args[7..], helper[..]);
    // pkexec's `command_line` is its argv from the program on, joined by
    // blanks (pkexec.c line 676).
    let command_line = args[1..].join(" ");
    let shown = checked_start::polkit_cmdline_short(&command_line);
    assert_eq!(
        shown,
        format!(
            "/bin/sh -c : Smart Explorer checked se ... {}",
            &command_line[command_line.len() - 37..]
        )
    );
    assert!(shown.ends_with("-- /usr/bin/apt-get install -y nginx"));
    // sudo -n starts the same checked start.
    let sudo = super::sudo_command("/usr/bin/sudo", &requested, &helper);
    let sudo_args: Vec<String> = sudo
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    assert_eq!(&sudo_args[..3], ["-n", "--", checked_start::SH]);
    assert_eq!(sudo_args[3..], args[2..]);
}

#[test]
fn elevate_rest_task_checked_copy_is_removed_only_from_its_own_directory() {
    let own = Path::new("/tmp/se-elevate.Ab12Cd34/se");
    assert_eq!(
        checked_start::checked_copy_dir(own, 0, 0o40700),
        Some(Path::new("/tmp/se-elevate.Ab12Cd34"))
    );
    for base in ["/var/tmp", "/root"] {
        let exe = PathBuf::from(format!("{base}/se-elevate.x1/se"));
        assert!(checked_start::checked_copy_dir(&exe, 0, 0o700).is_some());
    }
    for (exe, uid, mode) in [
        ("/tmp/se-elevate.Ab12Cd34/se", 1000, 0o700),
        ("/tmp/se-elevate.Ab12Cd34/se", 0, 0o755),
        ("/tmp/se-elevate.Ab12Cd34/other", 0, 0o700),
        ("/tmp/se-elevate./se", 0, 0o700),
        ("/tmp/se-elevate.a-b/se", 0, 0o700),
        ("/tmp/elsewhere/se", 0, 0o700),
        ("/tmp/x/se-elevate.Ab12Cd34/se", 0, 0o700),
        ("/home/user/.local/opt/smart-explorer/se", 0, 0o700),
        ("/usr/local/bin/se", 0, 0o700),
    ] {
        assert_eq!(
            checked_start::checked_copy_dir(Path::new(exe), uid, mode),
            None,
            "{exe}"
        );
    }
}

#[test]
#[ignore = "pkexec mit polkit-Regel; Suite crates-task"]
fn elevate_rest_task_pkexec_passes_the_standard_streams() {
    assert!(
        Path::new(super::PKEXEC).is_file(),
        "{} is missing (package pkexec)",
        super::PKEXEC
    );
    let scratch = Scratch::new();
    // 1. Standard input, output, error and the exit status pass pkexec, and
    //    the checked copy runs as root.
    let requested = scratch.stand_in("se", REPORTING);
    let mut args: Vec<OsString> = vec!["--disable-internal-agent".into(), checked_start::SH.into()];
    args.extend(checked_start::shell_args(
        &requested,
        &strings(&["exec", "--", "x"]),
    ));
    let output = run(super::PKEXEC, args, b"ping\n");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stdout.starts_with("args:elevated exec -- x|in:ping|uid:0|self:"),
        "stdout {stdout:?}, stderr {stderr:?}, {:?}",
        output.status
    );
    assert_ran_from_a_checked_copy(&stdout, &requested.source);
    assert_eq!(stderr, "err\n");
    assert_eq!(output.status.code(), Some(7));

    // 2. A program swapped after the request does not run as root.
    let marker = scratch.path("foreign-code-ran");
    std::fs::write(
        &requested.source,
        format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
    )
    .unwrap();
    let mut args: Vec<OsString> = vec!["--disable-internal-agent".into(), checked_start::SH.into()];
    args.extend(checked_start::shell_args(
        &requested,
        &strings(&["exec", "--", "x"]),
    ));
    let output = run(super::PKEXEC, args, b"");
    assert_eq!(output.status.code(), Some(checked_start::EXIT_HASH_DIFFERS));
    assert!(!marker.exists(), "the swapped program ran as root");

    // 3. The frame channel of the real launcher path: the ready frame, the
    //    helper's output, the caller's input and the exit frame.
    let frame = |frame: FromHelper| {
        let mut bytes = Vec::new();
        wire::send_from_helper(&mut bytes, &frame).unwrap();
        bytes
    };
    std::fs::write(scratch.path("ready"), frame(FromHelper::Ready)).unwrap();
    std::fs::write(
        scratch.path("root"),
        frame(FromHelper::Stdout(b"root".to_vec())),
    )
    .unwrap();
    std::fs::write(
        scratch.path("user"),
        frame(FromHelper::Stdout(b"user".to_vec())),
    )
    .unwrap();
    // The header of a stdout frame carrying the caller's 9-byte stdin frame.
    std::fs::write(scratch.path("echo"), [0x11u8, 9, 0, 0, 0]).unwrap();
    let exit = ElevatedExit {
        code: Some(5),
        ..ElevatedExit::default()
    };
    std::fs::write(scratch.path("exit"), frame(FromHelper::Exit(exit.clone()))).unwrap();
    let files = scratch.0.display().to_string();
    let framed = scratch.stand_in(
        "framed",
        &format!(
            "f='{files}'\ncat \"$f/ready\"\n\
             if [ \"$(id -u)\" = 0 ]; then cat \"$f/root\"; else cat \"$f/user\"; fi\n\
             cat \"$f/echo\"\nhead -c 9\ncat \"$f/exit\"\n"
        ),
    );
    let helper = strings(&["exec", "--", "x"]);
    let mut child = super::launch(
        super::pkexec_command(&framed, &helper),
        super::Launcher::Pkexec,
        Elevation::Polkit,
    )
    .unwrap()
    .unwrap();
    assert_eq!(child.via(), Elevation::Polkit);
    assert_eq!(
        child.next_event(),
        Some(ElevatedEvent::Stdout(b"root".to_vec()))
    );
    child.input().stdin(b"ping").unwrap();
    let mut sent = Vec::new();
    wire::send_to_helper(&mut sent, &ToHelper::Stdin(b"ping".to_vec())).unwrap();
    assert_eq!(sent.len(), 9);
    assert_eq!(child.next_event(), Some(ElevatedEvent::Stdout(sent)));
    assert_eq!(child.next_event(), Some(ElevatedEvent::Exited(exit)));
}
