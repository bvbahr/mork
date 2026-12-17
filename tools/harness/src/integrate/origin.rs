//! Where origin's main stands against a run of `integrate`. Two sessions push main, so a run finds it
//! at its integration commit, at its log commit, behind it (a first push is due), or advanced by what
//! the other session pushed meanwhile: that is accepted when it is commits of records alone, which the
//! run's log commit then goes on top of, and refused, naming the commit, when it is anything else.

/// What git prints on stdout for its arguments, or none when it failed.
pub type Git<'a> = &'a dyn Fn(&[&str]) -> Option<Vec<u8>>;

/// How origin's main stands against the integration commit and the run's log commit.
#[derive(Debug, PartialEq, Eq)]
pub enum Origin {
    /// Behind the integration commit: the first push is due.
    Behind,
    /// At the integration commit.
    Integration,
    /// At the log commit: the run is whole.
    Log,
    /// Past the integration commit (and the log commit's base, if there is one), by records alone, the
    /// log commit, if any, not among them: the log goes on top of what is there.
    Ahead,
    /// Past the log commit, by records alone: the log is pushed.
    AheadOfLog,
}

impl Origin {
    pub fn word(&self) -> &'static str {
        match self {
            Self::Behind => "behind",
            Self::Integration => "integration",
            Self::Log => "log",
            Self::Ahead => "ahead",
            Self::AheadOfLog => "ahead-of-log",
        }
    }
}

/// Why a commit is no commit of records alone.
pub enum Unrecorded {
    Parents(usize),
    Code(String),
}

pub fn short(commit: &str) -> &str {
    &commit[..commit.len().min(8)]
}

/// The first commit of `range` (oldest first) that is not a single-parent commit that changes `.work/`
/// alone, and why; none when all are. A commit whose diff git cannot read is a failure, not a commit of
/// records.
pub fn unrecorded(git: Git, range: &str) -> Result<Option<(String, Unrecorded)>, String> {
    let between = git(&["rev-list", "--parents", "--reverse", range])
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .ok_or_else(|| format!("git cannot list the commits of {range}"))?;
    for line in between.lines() {
        let mut fields = line.split_whitespace();
        let Some(commit) = fields.next() else { continue };
        let extra = fields.count();
        if extra != 1 {
            return Ok(Some((commit.to_owned(), Unrecorded::Parents(extra))));
        }
        let changed = git(&["diff", "--no-renames", "--name-only", "-z", &format!("{commit}^"), commit])
            .ok_or_else(|| format!("git's diff of {} failed: it cannot be told whether it is code", short(commit)))?;
        let code = changed.split(|byte| *byte == 0).find(|path| !path.is_empty() && !path.starts_with(b".work/"));
        if let Some(path) = code {
            return Ok(Some((commit.to_owned(), Unrecorded::Code(String::from_utf8_lossy(path).into_owned()))));
        }
    }
    Ok(None)
}

/// What the other session put on `from..to`, said of the first commit that is not records.
fn records_only(git: Git, from: &str, to: &str) -> Result<(), String> {
    match unrecorded(git, &format!("{from}..{to}"))? {
        None => Ok(()),
        Some((commit, why)) => {
            let what = match why {
                Unrecorded::Parents(count) => format!("has {count} parents"),
                Unrecorded::Code(path) => format!("changes {path}"),
            };
            Err(format!(
                "origin's main {} has advanced past {} by commit {}, which {what}: only commits of records may sit \
                 on top of a merge this run finishes, so nothing is done",
                short(to),
                short(from),
                short(&commit)
            ))
        }
    }
}

/// What a run has of origin's main: the commits it is of (full ids), where its checkout stands, and the
/// tip it saw last (empty on its first read).
pub struct Run<'a> {
    pub integration: &'a str,
    /// The run's own log commit, empty when it has made none.
    pub log_commit: &'a str,
    /// The checkout's HEAD.
    pub head: &'a str,
    pub seen: &'a str,
}

/// Where origin's `remote` main stands against the run. What the run's main sits on, its floor, is the log
/// commit's parent, or HEAD when there is none: the integration commit, or commits of records above it
/// (a run that took the other session's records in). Origin's main has to go forward from the tip seen
/// before and stay on that floor; a main that went back is refused, whoever put it there. Anything but
/// a main behind the integration commit (only while the floor is it), at it, at the log commit, or past
/// the floor or the log commit by commits of records alone, is refused, naming the commit that is not.
pub fn origin_in(git: Git, run: &Run, remote: &str) -> Result<Origin, String> {
    let Run { integration, log_commit, head, seen } = *run;
    let ok = |args: &[&str]| git(args).is_some();
    let ancestor = |old: &str, new: &str| ok(&["merge-base", "--is-ancestor", old, new]);
    if !ok(&["cat-file", "-e", &format!("{remote}^{{commit}}")]) {
        return Err(format!("origin's main {} is not in this repository and cannot be fetched", short(remote)));
    }
    let own_log = !log_commit.is_empty();
    let floor = if own_log {
        git(&["rev-parse", &format!("{log_commit}^")])
            .map(|bytes| String::from_utf8_lossy(&bytes).trim().to_owned())
            .filter(|parent| !parent.is_empty())
            .ok_or_else(|| format!("git cannot name the parent of the log commit {}", short(log_commit)))?
    } else {
        head.to_owned()
    };
    let past = floor != integration;
    if past {
        if !ancestor(integration, &floor) {
            return Err(format!("{} is not on {}: nothing is done", short(&floor), short(integration)));
        }
        records_only(git, integration, &floor)?;
    }
    if !seen.is_empty() && remote != seen && !ancestor(seen, remote) {
        return Err(format!(
            "origin's main went from {} to {}, which is not forward of it: a rewind, so nothing more is done",
            short(seen),
            short(remote)
        ));
    }
    if remote == integration && !past {
        return Ok(Origin::Integration);
    }
    if own_log && remote == log_commit {
        return Ok(Origin::Log);
    }
    if !past && ancestor(remote, integration) {
        return Ok(Origin::Behind);
    }
    if own_log && ancestor(log_commit, remote) {
        records_only(git, log_commit, remote)?;
        return Ok(Origin::AheadOfLog);
    }
    if ancestor(&floor, remote) {
        records_only(git, &floor, remote)?;
        return Ok(Origin::Ahead);
    }
    Err(format!(
        "origin's main {} is not {}, nor behind it, nor its log commit, nor past what this run sits on by commits of records",
        short(remote),
        short(integration)
    ))
}

/// Whether `commit` goes on from `remote` by fast-forward alone: what a push of it, bound to that tip,
/// has to be.
pub fn fast_forwards(git: Git, remote: &str, commit: &str) -> Result<(), String> {
    match git(&["merge-base", "--is-ancestor", remote, commit]) {
        Some(_) => Ok(()),
        None => Err(format!(
            "{} does not go on from origin's main {}: it moved or went back under this run, nothing is pushed",
            short(commit),
            short(remote)
        )),
    }
}

/// The integration commit a run at HEAD is of, and its own log commit when HEAD is that: HEAD, whose
/// subject is `drive: <unit> merged <8 hex>`, with the merge among its ancestors, is the log commit of
/// that merge; HEAD that is past the `recorded` integration commit (the one a run that took the other
/// session's records in noted) is of that; any other HEAD is the integration commit. Printed as
/// `<integration> <log commit or ->`.
pub fn commits_in(git: Git, unit: &str, recorded: &str) -> Result<String, String> {
    let text = |args: &[&str]| git(args).map(|bytes| String::from_utf8_lossy(&bytes).trim_end().to_owned());
    let head = text(&["rev-parse", "HEAD"]).ok_or("git cannot name HEAD")?;
    let own = (|| {
        let subject = text(&["log", "-1", "--format=%s", "HEAD"])?;
        let named = subject.strip_prefix(&format!("drive: {unit} merged "))?;
        if named.len() != 8 || !named.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)) {
            return None;
        }
        let merge = text(&["rev-parse", "-q", "--verify", &format!("{named}^{{commit}}")])?;
        let below = text(&["rev-parse", "-q", "--verify", "HEAD~1"])?;
        (merge.starts_with(named) && git(&["merge-base", "--is-ancestor", &merge, &below]).is_some()).then_some(merge)
    })();
    let recorded = recorded.trim();
    Ok(match own {
        Some(merge) => format!("{merge} {head}"),
        None if !recorded.is_empty() && git(&["merge-base", "--is-ancestor", recorded, &head]).is_some() => {
            format!("{recorded} -")
        }
        None => format!("{head} -"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A history of commits `name: parents`, and what each changes, for `origin_in`'s git. Names are
    /// the commits' ids; `a < b` is the ancestry the lines give.
    struct History {
        parents: Vec<(&'static str, Vec<&'static str>)>,
        changes: Vec<(&'static str, &'static str)>,
    }

    impl History {
        fn ancestors(&self, of: &str) -> Vec<String> {
            let mut seen = vec![of.to_owned()];
            let mut at = 0;
            while at < seen.len() {
                if let Some((_, parents)) = self.parents.iter().find(|(name, _)| *name == seen[at]) {
                    for parent in parents {
                        if !seen.iter().any(|known| known == parent) {
                            seen.push((*parent).to_owned());
                        }
                    }
                }
                at += 1;
            }
            seen
        }

        fn git(&self) -> impl Fn(&[&str]) -> Option<Vec<u8>> + '_ {
            move |args: &[&str]| match args {
                ["cat-file", "-e", spec] => {
                    let name = spec.strip_suffix("^{commit}")?;
                    self.parents.iter().any(|(known, _)| *known == name).then(Vec::new)
                }
                ["merge-base", "--is-ancestor", old, new] => {
                    self.ancestors(new).iter().any(|known| known == old).then(Vec::new)
                }
                ["rev-parse", spec] => {
                    let name = spec.strip_suffix('^')?;
                    let (_, parents) = self.parents.iter().find(|(known, _)| *known == name)?;
                    parents.first().map(|parent| parent.as_bytes().to_vec())
                }
                ["rev-list", "--parents", "--reverse", range] => {
                    let (from, to) = range.split_once("..")?;
                    let old = self.ancestors(from);
                    let mut lines = Vec::new();
                    for name in self.ancestors(to).iter().rev() {
                        if old.contains(name) {
                            continue;
                        }
                        let (_, parents) = self.parents.iter().find(|(known, _)| known == name)?;
                        lines.push(format!("{name} {}", parents.join(" ")));
                    }
                    Some(lines.join("\n").into_bytes())
                }
                ["diff", .., _, commit] => self
                    .changes
                    .iter()
                    .find(|(known, _)| known == commit)
                    .map(|(_, paths)| paths.replace(' ', "\0").into_bytes()),
                _ => None,
            }
        }
    }

    /// root - p - i (integration) - r1 - r2 (records), with c (code) off i, a merge m of i and r1, and the
    /// log commit l on i, and l2 on r1.
    fn history() -> History {
        History {
            parents: vec![
                ("root", vec![]),
                ("p", vec!["root"]),
                ("i", vec!["p"]),
                ("r1", vec!["i"]),
                ("r2", vec!["r1"]),
                ("c", vec!["i"]),
                ("m", vec!["i", "r1"]),
                ("l", vec!["i"]),
                ("l2", vec!["r1"]),
                ("r3", vec!["l"]),
                ("r4", vec!["r2", "c"]),
                ("c2", vec!["r1"]),
                ("r5", vec!["c2"]),
            ],
            changes: vec![
                ("r1", ".work/a.md"),
                ("r2", ".work/b.md .work/c.md"),
                ("c", "src/x.rs"),
                ("l", ".work/project/p/STATE.md"),
                ("l2", ".work/project/p/STATE.md"),
                ("r3", ".work/d.md"),
                ("c2", ".work/e.md src/y.rs"),
                ("r5", ".work/f.md"),
            ],
        }
    }

    /// `origin_in` of the run of integration commit `integration`, at HEAD `head`, that has seen `seen`.
    fn stands(
        git: Git,
        (integration, log_commit, head, seen): (&str, &str, &str, &str),
        remote: &str,
    ) -> Result<Origin, String> {
        origin_in(git, &Run { integration, log_commit, head, seen }, remote)
    }

    #[test]
    fn origin_stands_at_behind_or_past_by_records() {
        let history = history();
        let git = history.git();
        let at = |log: &str, remote: &str| stands(&git, ("i", log, if log.is_empty() { "i" } else { log }, ""), remote);
        assert_eq!(at("", "i"), Ok(Origin::Integration));
        assert_eq!(at("", "p"), Ok(Origin::Behind));
        assert_eq!(at("", "root"), Ok(Origin::Behind));
        assert_eq!(at("l", "l"), Ok(Origin::Log));
        assert_eq!(at("l", "p"), Ok(Origin::Behind));
        assert_eq!(at("", "r1"), Ok(Origin::Ahead), "records on top of the merge");
        assert_eq!(at("", "r2"), Ok(Origin::Ahead), "two commits of records");
        assert_eq!(at("l", "r1"), Ok(Origin::Ahead), "a log commit made before the records came");
        assert_eq!(at("l", "r3"), Ok(Origin::AheadOfLog), "records on top of the log commit");
        assert_eq!(at("l2", "r1"), Ok(Origin::Ahead), "a log commit on records, origin at its base");
        assert_eq!(at("l2", "r2"), Ok(Origin::Ahead), "a log commit on records, origin past its base");
        assert_eq!(at("l2", "l2"), Ok(Origin::Log));
    }

    #[test]
    fn origin_past_by_anything_else_is_refused_by_name() {
        let history = history();
        let git = history.git();
        let at = |log: &str, remote: &str| stands(&git, ("i", log, if log.is_empty() { "i" } else { log }, ""), remote);
        let said = at("", "c").unwrap_err();
        assert!(said.contains("commit c, which changes src/x.rs"), "{said}");
        assert!(said.contains("origin's main c"), "{said}");
        let said = at("", "r4").unwrap_err();
        assert!(said.contains("commit c, which changes src/x.rs"), "code under a merge: {said}");
        let said = at("", "r5").unwrap_err();
        assert!(said.contains("commit c2, which changes src/y.rs"), "{said}");
        let said = at("l", "r4").unwrap_err();
        assert!(said.contains("origin's main"), "{said}");
        // A rewrite: main that is neither behind, at nor above the commits.
        let said = at("", "m").unwrap_err();
        assert!(said.contains("which has 2 parents"), "a merge above: {said}");
        let said = stands(&git, ("r1", "", "r1", ""), "c").unwrap_err();
        assert!(said.contains("is not r1, nor behind it"), "a sibling: {said}");
        let said = at("", "gone").unwrap_err();
        assert!(said.contains("is not in this repository"), "{said}");
        // A log commit that is not on the integration commit, or whose records are not.
        let said = stands(&git, ("r2", "l", "l", ""), "r2").unwrap_err();
        assert!(said.contains("is not on r2"), "{said}");
        let nothing = |_: &[&str]| None;
        assert!(stands(&nothing, ("i", "", "i", ""), "i").is_err(), "git that says nothing refuses");
    }

    /// Origin's main goes forward from what the run saw and stays on what its main sits on: a rewind to the
    /// merge after the run took the other session's records in, to below it, or of what was seen, is refused.
    #[test]
    fn a_rewind_of_origin_is_refused_whatever_it_rewinds_to() {
        let history = history();
        let git = history.git();
        // The run took r1 in (HEAD is r1, or its log commit l2 sits on it) and saw r1.
        for (log, head) in [("", "r1"), ("l2", "l2")] {
            for rewound in ["i", "p", "root"] {
                let said = stands(&git, ("i", log, head, "r1"), rewound).unwrap_err();
                assert!(said.contains("not forward of it: a rewind"), "{rewound}: {said}");
                let said = stands(&git, ("i", log, head, ""), rewound).unwrap_err();
                assert!(said.contains("nor past what this run sits on"), "{rewound}, never seen: {said}");
            }
        }
        assert_eq!(stands(&git, ("i", "", "r1", "r1"), "r2"), Ok(Origin::Ahead), "forward of what was seen");
        assert_eq!(stands(&git, ("i", "", "r1", "r1"), "r1"), Ok(Origin::Ahead), "where it was seen");
        assert_eq!(stands(&git, ("i", "", "i", "root"), "p"), Ok(Origin::Behind), "forward, still behind the merge");
        assert_eq!(stands(&git, ("i", "", "i", "p"), "i"), Ok(Origin::Integration), "forward to the merge");
    }

    #[test]
    fn a_push_only_goes_on_from_the_tip_it_is_bound_to() {
        let history = history();
        let git = history.git();
        assert_eq!(fast_forwards(&git, "r1", "l2"), Ok(()));
        assert!(fast_forwards(&git, "r2", "l2").unwrap_err().contains("does not go on from origin's main r2"));
    }

    /// A log commit on commits that are not records, or a main behind its base, is no run's own.
    #[test]
    fn a_log_commit_above_code_or_pushed_behind_is_refused() {
        let mut history = history();
        history.parents.push(("l3", vec!["c2"]));
        history.changes.push(("l3", ".work/project/p/STATE.md"));
        let git = history.git();
        let said = stands(&git, ("i", "l3", "l3", ""), "r1").unwrap_err();
        assert!(said.contains("changes src/y.rs"), "{said}");
        let said = stands(&git, ("i", "l2", "l2", ""), "p").unwrap_err();
        assert!(said.contains("is not"), "a main behind the log commit's base: {said}");
    }

    fn head_git<'a>(
        subject: &'a str,
        head: &'a str,
        below: &'a str,
        merges: &'a [(&'a str, &'a str)],
    ) -> impl Fn(&[&str]) -> Option<Vec<u8>> + 'a {
        move |args: &[&str]| match args {
            ["rev-parse", "HEAD"] => Some(format!("{head}\n").into_bytes()),
            ["log", "-1", "--format=%s", "HEAD"] => Some(format!("{subject}\n").into_bytes()),
            ["rev-parse", "-q", "--verify", "HEAD~1"] => Some(format!("{below}\n").into_bytes()),
            ["rev-parse", "-q", "--verify", spec] => {
                let short = spec.strip_suffix("^{commit}")?;
                merges
                    .iter()
                    .find(|(known, _)| known.starts_with(short))
                    .map(|(known, _)| format!("{known}\n").into_bytes())
            }
            ["merge-base", "--is-ancestor", old, new] => {
                merges.iter().any(|(known, under)| known == old && *under == *new).then(Vec::new)
            }
            _ => None,
        }
    }

    #[test]
    fn head_is_the_integration_commit_or_its_own_log_commit() {
        let full = |short: &str| format!("{short}{}", "0".repeat(40 - short.len()));
        let (merge, head, base) = (full("deadbeef"), full("1111"), full("2222"));
        let merges = [(merge.as_str(), base.as_str())];
        let log = "drive: u merged deadbeef";
        assert_eq!(commits_in(&head_git(log, &head, &base, &merges), "u", ""), Ok(format!("{merge} {head}")));
        assert_eq!(commits_in(&head_git("merge", &head, &base, &merges), "u", ""), Ok(format!("{head} -")));
        assert_eq!(
            commits_in(&head_git(log, &head, &base, &merges), "v", ""),
            Ok(format!("{head} -")),
            "another unit's"
        );
        assert_eq!(
            commits_in(&head_git("drive: u merged deadbee", &head, &base, &merges), "u", ""),
            Ok(format!("{head} -")),
            "not eight hex digits"
        );
        assert_eq!(
            commits_in(&head_git("drive: u merged main", &head, &base, &merges), "u", ""),
            Ok(format!("{head} -"))
        );
        let elsewhere = full("3333");
        assert_eq!(
            commits_in(&head_git(log, &head, &elsewhere, &merges), "u", ""),
            Ok(format!("{head} -")),
            "a merge that is not below HEAD"
        );
        assert!(commits_in(&|_: &[&str]| None, "u", "").is_err());
        // A HEAD past the integration commit the run noted when it took the other session's records in.
        let (noted, other) = (full("4444"), full("5555"));
        let below = [(noted.as_str(), head.as_str())];
        assert_eq!(commits_in(&head_git("their records", &head, &base, &below), "u", &noted), Ok(format!("{noted} -")));
        assert_eq!(
            commits_in(&head_git("their records", &head, &base, &below), "u", &other),
            Ok(format!("{head} -")),
            "a note of a commit that is not below HEAD"
        );
    }
}
