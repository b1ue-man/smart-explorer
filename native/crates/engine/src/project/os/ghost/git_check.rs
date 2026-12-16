//! The Git directory stays at the held original. Only the rule input
//! changes for the additional pass over the frozen proposal.
use super::{cancelled, command, invalid, output, stale, Pipe, Repo, R};
use std::io::Write;
use std::process::Stdio;
use std::sync::atomic::AtomicBool;

impl Repo {
    pub(in super::super) fn check_ignore(
        &self,
        input: &[u8],
        new: bool,
        work: Option<&std::path::Path>,
        cancel: &AtomicBool,
    ) -> R<String> {
        self.check()?;
        cancelled(cancel)?;
        let mut cmd = command(&self.root)?;
        if let Some(tree) = work {
            cmd.env("GIT_WORK_TREE", tree);
        }
        cmd.args(["check-ignore", "-z", "--stdin", "-v", "--non-matching"]);
        if new {
            cmd.arg("--no-index");
        }
        let mut pipe = Pipe::spawn(cmd.stdin(Stdio::piped()), &self.root)?;
        pipe.child
            .stdin
            .take()
            .ok_or_else(stale)?
            .write_all(input)?;
        let (data, status) = output(pipe, cancel)?;
        self.check()?;
        match status {
            Some(0 | 1) => Ok(data),
            _ => Err(invalid("Git-Ausschlussprüfung fehlgeschlagen")),
        }
    }
}
