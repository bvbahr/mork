//! What `integrate` may remove of the integrated branch's checkouts: its agent worktrees, each clean,
//! unlocked and a direct child of the repository's `.claude/worktrees` named `agent-*`; anything else
//! that has the branch out is kept and reported, and keeps the branch.

use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

/// A worktree that has the branch out.
#[derive(Debug, PartialEq, Eq)]
pub struct Checkout {
    pub path: PathBuf,
    pub locked: bool,
}

/// The worktrees of git's `worktree list --porcelain -z` that have the branch out. The listing is
/// NUL-separated, a path may hold anything but a NUL, and each record is read once, at the empty field
/// that ends it.
pub fn branch_worktrees(listing: &[u8], branch: &str) -> Vec<Checkout> {
    let want = format!("refs/heads/{branch}");
    let mut found = Vec::new();
    let (mut path, mut branch_ref, mut locked) = (None, None, false);
    for field in listing.split(|byte| *byte == 0) {
        if let Some(named) = field.strip_prefix(b"worktree ") {
            (path, branch_ref, locked) = (Some(PathBuf::from(OsString::from_vec(named.to_vec()))), None, false);
        } else if let Some(named) = field.strip_prefix(b"branch ") {
            branch_ref = Some(named);
        } else if field.starts_with(b"locked") {
            locked = true;
        } else if field.is_empty() {
            if let (Some(path), Some(named)) = (path.take(), branch_ref.take())
                && named == want.as_bytes()
            {
                found.push(Checkout { path, locked });
            }
            (path, branch_ref, locked) = (None, None, false);
        }
    }
    found
}

/// What is to be done with a worktree.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Kept, for this reason.
    Keep(&'static str),
    /// Removable if it is clean, which only git can say.
    IfClean,
}

/// Whether a worktree is an agent's, and unlocked: a direct child named `agent-*` of the repository's
/// `.claude/worktrees`.
pub fn judge(repository: &Path, checkout: &Checkout) -> Verdict {
    let under = repository.join(".claude/worktrees");
    let agents = checkout.path.parent() == Some(under.as_path())
        && checkout.path.file_name().is_some_and(|name| name.as_bytes().starts_with(b"agent-"));
    if !agents {
        Verdict::Keep("not an agent's worktree")
    } else if checkout.locked {
        Verdict::Keep("locked")
    } else {
        Verdict::IfClean
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(records: &[&[&str]]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for record in records {
            for field in *record {
                bytes.extend_from_slice(field.as_bytes());
                bytes.push(0);
            }
            bytes.push(0);
        }
        bytes
    }

    #[test]
    fn the_worktrees_that_have_the_branch_out_are_listed() {
        let bytes = listing(&[
            &["worktree /r", "HEAD aaaa", "branch refs/heads/main"],
            &["worktree /r/.claude/worktrees/agent-x", "HEAD bbbb", "branch refs/heads/task/x"],
            &["worktree /r/.claude/worktrees/demo", "HEAD cccc", "detached"],
            &["worktree /r/.claude/worktrees/agent-y", "HEAD dddd", "branch refs/heads/task/x", "locked a reason"],
            &["worktree /r/.claude/worktrees/agent-z", "HEAD eeee", "branch refs/heads/task/xy"],
            &["worktree /r/.claude/worktrees/agent-last", "HEAD ffff", "branch refs/heads/task/x"],
        ]);
        let paths: Vec<(&str, bool)> = vec![
            ("/r/.claude/worktrees/agent-x", false),
            ("/r/.claude/worktrees/agent-y", true),
            ("/r/.claude/worktrees/agent-last", false),
        ];
        let found = branch_worktrees(&bytes, "task/x");
        let got: Vec<(&str, bool)> = found.iter().map(|at| (at.path.to_str().unwrap(), at.locked)).collect();
        assert_eq!(got, paths);
    }

    #[test]
    fn a_path_may_hold_a_newline_and_the_last_record_is_read() {
        // git ends the list with its own empty field, but a listing cut at its last record is read too.
        let mut bytes = listing(&[&["worktree /r/.claude/worktrees/agent-a\nb", "HEAD a", "branch refs/heads/task/x"]]);
        assert_eq!(branch_worktrees(&bytes, "task/x").len(), 1);
        bytes.pop();
        assert_eq!(branch_worktrees(&bytes, "task/x").len(), 1, "no empty field after the last record");
    }

    #[test]
    fn only_an_unlocked_agent_worktree_under_the_repository_is_removed() {
        let repository = Path::new("/r");
        let at = |path: &str, locked| judge(repository, &Checkout { path: path.into(), locked });
        assert_eq!(at("/r/.claude/worktrees/agent-x", false), Verdict::IfClean);
        assert_eq!(at("/r/.claude/worktrees/agent-x", true), Verdict::Keep("locked"));
        for not_an_agent in [
            "/r/.claude/worktrees/demo",
            "/r/.claude/worktrees/other",
            "/elsewhere/.claude/worktrees/agent-x",
            "/r/.claude/worktrees/agent-x/inner",
            "/r/.claude/worktrees/sub/agent-x",
            "/r/agent-x",
            "/r/.claude/worktrees",
        ] {
            assert_eq!(at(not_an_agent, false), Verdict::Keep("not an agent's worktree"), "{not_an_agent}");
        }
    }
}
