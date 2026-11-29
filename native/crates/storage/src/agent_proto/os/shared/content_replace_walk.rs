//! The entries whose names a replacement may change (plan
//! docs/plaene/2026-11-29-namen-sperre-mcp, D2): the tree is read with the
//! filters of the content search (`PathFilter`: subfolders, hidden folders,
//! Notepad++'s filter field for file names, the folder path expressions;
//! with `respect_ignore_files` the ignore files as `content_walk.rs` reads
//! them), but the files are not opened: a binary file is a candidate as
//! well. A folder is a candidate where the search enters it, a file where
//! the search would read it; both only in folders whose files the search
//! reads (`PathFilter::search_in_folder`). Links and special files are never
//! candidates (the search never touches them either); the root itself is
//! never one. The walk is sequential: renaming follows it anyway, entry by
//! entry.
use std::io;

use super::content_filter::PathFilter;
use super::content_query::{ContentQuery, SkipReason};
use super::content_walk::{join_rel, tree_folder_files, ContentTree, IgnoreChain, TreeKind};

/// What the walk of names reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameWalkEvent {
    /// A candidate: the entry `name` of the folder `parent` (relative to the
    /// root, "" = the root).
    Entry {
        parent: String,
        name: String,
        folder: bool,
    },
    /// A folder that could not be listed or an entry that cannot be used.
    Skipped { rel: String, reason: SkipReason },
}

/// Walks `tree` with the filters of `query` and hands every candidate to
/// `visit`. `Ok(false)` when `stopped` ended it early; `Err` for invalid
/// filters (`InvalidInput`, German) or an unlistable root.
pub fn walk_names(
    tree: &dyn ContentTree,
    query: &ContentQuery,
    stopped: &dyn Fn() -> bool,
    visit: &mut dyn FnMut(NameWalkEvent),
) -> io::Result<bool> {
    let filter = PathFilter::new(query)
        .map_err(|message| io::Error::new(io::ErrorKind::InvalidInput, message))?;
    if tree.root_file()?.is_some() {
        // A file as the root: it is the root, and the root keeps its name.
        return Ok(true);
    }
    let ignores = if query.respect_ignore_files {
        IgnoreChain::above_root(&tree.parent_ignores())
            .with_excludes(tree.excludes_file().as_deref())
    } else {
        IgnoreChain::default()
    };
    let mut folders = vec![(String::new(), 0usize, ignores)];
    while let Some((rel, level, ignores)) = folders.pop() {
        if stopped() {
            return Ok(false);
        }
        let entries = match tree.list(&rel) {
            Ok(entries) => entries,
            Err(error) if rel.is_empty() => return Err(error),
            Err(error) => {
                visit(NameWalkEvent::Skipped {
                    rel,
                    reason: SkipReason::UnlistableFolder(error.to_string()),
                });
                continue;
            }
        };
        let ignores = if query.respect_ignore_files {
            ignores.child(&rel, &tree_folder_files(tree, &rel, &entries))
        } else {
            ignores
        };
        let here = filter.search_in_folder(&rel);
        let mut children = Vec::new();
        for entry in entries {
            let child = join_rel(&rel, &entry.name);
            match entry.kind {
                TreeKind::Folder => {
                    if filter.admit_folder(&child, level + 1, &entry.name, entry.hidden)
                        && !ignores.ignored(&child, true)
                    {
                        if here {
                            visit(NameWalkEvent::Entry {
                                parent: rel.clone(),
                                name: entry.name,
                                folder: true,
                            });
                        }
                        children.push(child);
                    }
                }
                TreeKind::File => {
                    if here && filter.admit_file(&entry.name) && !ignores.ignored(&child, false) {
                        visit(NameWalkEvent::Entry {
                            parent: rel.clone(),
                            name: entry.name,
                            folder: false,
                        });
                    }
                }
                TreeKind::Other => {}
                TreeKind::Unreadable(reason) => visit(NameWalkEvent::Skipped {
                    rel: child,
                    reason: SkipReason::Unreadable(reason),
                }),
            }
        }
        // Reversed, so the folders are listed in the order they were found.
        for child in children.into_iter().rev() {
            folders.push((child, level + 1, ignores.clone()));
        }
    }
    Ok(true)
}
