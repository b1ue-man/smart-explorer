//! `se ls`, `se stat` and `se cat`: the reading commands, which resolve
//! their target with the project view (`target::resolve_view`, Project
//! Sync T2); split from `mod.rs`, which is over the size rule of AGENTS.md.
use super::{ls_recursive, ops, target, LsArgs, PathArg};
use crate::share::OperationOrigin;

/// `se ls [-R] [--json] <target>`.
pub(super) fn ls(args: LsArgs) -> Result<i32, String> {
    let t = target::resolve_view(&args.target, OperationOrigin::User)?;
    if args.recursive {
        return ls_recursive::list(&t, args.json);
    }
    ops::list(&t, args.json)?;
    Ok(0)
}

/// `se stat <target>`.
pub(super) fn stat(args: super::ops_args::StatArgs) -> Result<i32, String> {
    let t = target::resolve_view(&args.target, OperationOrigin::User)?;
    ops::stat(&t, args.json)?;
    Ok(0)
}

/// `se cat <target>`.
pub(super) fn cat(args: PathArg) -> Result<i32, String> {
    let t = target::resolve_view(&args.target, OperationOrigin::User)?;
    ops::cat(&t)?;
    Ok(0)
}
