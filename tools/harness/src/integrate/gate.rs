//! Whether a merge's code has passed: it is the code of a commit that passed `mise run gate`
//! (scripts/gate.sh), or of one a green CI run of the branch tested. Code is a commit's tree with the
//! top-level `.work/` left out: the records there change nothing that check, analysis or test read, so
//! records that land between a gate and its merge do not make the gate stale.

use std::fs;
use std::io;
use std::path::Path;

/// What git prints for its arguments, none when it fails.
type Git<'a> = dyn Fn(&[&str]) -> Option<Vec<u8>> + 'a;

/// The entries of a commit's (or a tree's) top folder but the folder `.work`; none when git does not
/// hold it.
fn code_of(git: &Git, rev: &str) -> Option<Vec<u8>> {
    let listing = git(&["ls-tree", "-z", "--full-tree", rev])?;
    let records = |entry: &[u8]| {
        let name = entry.iter().position(|byte| *byte == b'\t').map(|tab| &entry[tab + 1..]);
        entry.starts_with(b"040000 ") && name == Some(b".work".as_slice())
    };
    let mut code = Vec::new();
    for entry in listing.split(|byte| *byte == 0).filter(|entry| !entry.is_empty() && !records(entry)) {
        code.extend_from_slice(entry);
        code.push(0);
    }
    Some(code)
}

/// A whole commit id.
pub fn whole_id(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// The commits that passed a gate, by the notes in `folder`: a note is a file named by the commit's whole
/// id that holds it. Anything else there is no note (a part a stop left). No folder is no note.
pub fn notes(folder: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut passed = Vec::new();
    for entry in entries {
        let entry = entry?;
        if let Some(name) = entry.file_name().to_str()
            && whole_id(name)
            && fs::read_to_string(entry.path())?.trim_end_matches('\n') == name
        {
            passed.push(name.to_owned());
        }
    }
    Ok(passed)
}

/// A commit of `passed` whose code is that of `merge`.
pub fn gated(git: &Git, merge: &str, passed: &[String]) -> Result<String, String> {
    let code = code_of(git, merge).ok_or_else(|| format!("git has no tree for {merge}"))?;
    let found = passed.iter().find(|commit| code_of(git, commit).is_some_and(|tested| tested == code));
    found.cloned().ok_or_else(|| {
        if passed.is_empty() {
            "no gate has passed in this clone".to_owned()
        } else {
            "no commit that passed the gate has the merge's code (the top-level .work/ left out)".to_owned()
        }
    })
}

/// The branch's CI run whose result gates a merge in place of the lead's gate: of `runs`, one
/// `<run> <tested commit> <status> <conclusion>` a line, newest first, the first that ended green and
/// tested the merge's code, as `<run> <tested tree>`. A run of other code, red, unfinished, or of a
/// commit git does not hold, is none, and the reason says which kind there was.
pub fn reuse(git: &Git, merge: &str, runs: &str) -> Result<String, String> {
    let code = code_of(git, merge).ok_or_else(|| format!("git has no tree for {merge}"))?;
    let (mut listed, mut green, mut held) = (0, 0, 0);
    for line in runs.lines().filter(|line| !line.trim().is_empty()) {
        listed += 1;
        let mut fields = line.split_whitespace();
        let (Some(run), Some(commit), Some("completed"), Some("success")) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        // What goes to git is a whole hash, never a word that reads as an option.
        if !run.bytes().all(|byte| byte.is_ascii_digit()) || !whole_id(commit) {
            continue;
        }
        green += 1;
        match code_of(git, commit) {
            Some(tested) if tested == code => {
                let tree = git(&["rev-parse", &format!("{commit}^{{tree}}")])
                    .ok_or_else(|| format!("git has no tree for {commit}"))?;
                let tree = String::from_utf8_lossy(&tree);
                let tree = tree.trim_end();
                return Ok(format!("{run} {}", &tree[..tree.len().min(12)]));
            }
            Some(_) => held += 1,
            None => {}
        }
    }
    Err(match (listed, green) {
        (0, _) => "the branch has no CI run".to_owned(),
        (_, 0) => format!("none of the branch's {listed} CI runs ended green"),
        _ => format!(
            "no green CI run of the branch tested the merge's code, the top-level .work/ left out ({held} of {green} \
             green runs held other code)"
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(digit: char) -> String {
        digit.to_string().repeat(40)
    }

    /// The merge `m` and the commits of `a`s hold the same code, `r` the same with other records, `b`
    /// other code, `w` a file named `.work`, `d` a folder `.work` further down, `c` nothing git has.
    fn git(args: &[&str]) -> Option<Vec<u8>> {
        let spec = args.last().copied()?;
        if args[0] == "rev-parse" {
            return Some(format!("0123456789abcdef{}\n", &spec[..1]).into_bytes());
        }
        let listing: &str = match spec.chars().next()? {
            'm' | 'a' => "040000 tree 1\t.work\u{0}100644 blob 2\tsrc\u{0}",
            'e' => "040000 tree 9\t.work\u{0}100644 blob 2\tsrc\u{0}",
            'f' => "100644 blob 2\tsrc\u{0}",
            'b' => "040000 tree 1\t.work\u{0}100644 blob 3\tsrc\u{0}",
            '1' => "100644 blob 1\t.work\u{0}100644 blob 2\tsrc\u{0}",
            '2' => "040000 tree 1\t.work\t\u{0}100644 blob 2\tsrc\u{0}",
            _ => return None,
        };
        Some(listing.as_bytes().to_vec())
    }

    #[test]
    fn a_gate_speaks_of_the_code_and_not_of_the_records() {
        let passed = |commits: &[char]| commits.iter().map(|c| id(*c)).collect::<Vec<_>>();
        for same in ['a', 'e', 'f'] {
            assert_eq!(gated(&git, "merge", &passed(&[same])), Ok(id(same)), "{same}: records differ at most");
        }
        assert_eq!(gated(&git, "merge", &passed(&['c', 'b', 'a'])), Ok(id('a')), "any one of them");
        for other in ['b', '1', '2', 'c'] {
            let said = gated(&git, "merge", &passed(&[other])).unwrap_err();
            assert!(said.contains("no commit that passed the gate"), "{other}: {said}");
        }
        assert!(gated(&git, "merge", &[]).unwrap_err().contains("no gate has passed"));
        assert!(gated(&git, "cut", &passed(&['a'])).is_err(), "a merge git cannot read");
    }

    #[test]
    fn a_note_is_a_file_named_by_the_id_it_holds() {
        let work = crate::stamp::tests::work("integrate-notes");
        assert_eq!(notes(&work.join("none")).unwrap(), Vec::<String>::new());
        fs::write(work.join(id('a')), format!("{}\n", id('a'))).unwrap();
        fs::write(work.join(id('b')), id('b').split_at(20).0).unwrap();
        fs::write(work.join(id('c')), "").unwrap();
        fs::write(work.join(id('d')), id('a')).unwrap();
        fs::write(work.join("part.aB3x"), format!("{}\n", id('e'))).unwrap();
        assert_eq!(notes(&work).unwrap(), [id('a')], "cut short, empty, another's or a part: none");
    }

    /// A merge's gate is a green run of the branch that tested the merge's own code: the newest such run,
    /// and nothing else (other code, red, unfinished, a commit git does not hold, a malformed line).
    #[test]
    fn a_branch_run_gates_a_merge_only_on_the_same_code() {
        let (a, b, c, e) = (id('a'), id('b'), id('c'), id('e'));
        let same = reuse(&git, "merge", &format!("9 {b} completed success\n8 {a} completed success\n"));
        assert_eq!(same, Ok("8 0123456789ab".to_owned()), "the newest run of the merge's code");
        assert!(reuse(&git, "merge", &format!("7 {e} completed success\n")).is_ok(), "other records");
        for runs in [
            String::new(),
            format!("9 {a} completed failure\n"),
            format!("9 {a} in_progress\n"),
            format!("9 {a} completed\n"),
            format!("9 {b} completed success\n"),
            format!("9 {c} completed success\n"),
            "9 -x completed success\n".to_owned(),
            format!("x {a} completed success\n"),
        ] {
            assert!(reuse(&git, "merge", &runs).is_err(), "{runs:?}");
        }
        assert!(reuse(&git, "merge", &format!("9 {b} completed success\n")).unwrap_err().contains("tested"));
        assert!(reuse(&git, "merge", &format!("9 {a} completed failure\n")).unwrap_err().contains("green"));
        assert!(reuse(&git, "merge", "").unwrap_err().contains("no CI run"));
    }
}
