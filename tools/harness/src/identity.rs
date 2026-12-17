//! The identity of the code a measurement ran: the commit, the tree of the files as they are, and a
//! name, which the core's build announces as its build id (core/build.rs). It is worked out here
//! alone; a build records it beside what it built, and a bundle, which is no checkout, carries that.

use std::ffi::OsString;
use std::fs::{self, DirBuilder, FileTimes};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use crate::stamp::die;
use crate::{Done, Exit};

/// `git -C <root>` on the checkout's own repository and index, whoever runs the harness: run from a git
/// hook, or under a caller's `GIT_INDEX_FILE`, git would read the caller's instead.
pub fn git(root: &Path) -> Command {
    let mut command = Command::new("git");
    command.arg("-C").arg(root).stderr(Stdio::inherit());
    for name in local_env_vars() {
        command.env_remove(name);
    }
    // A replacement ref of the checkout's own repository (`refs/replace`) would change what a commit's
    // parents and tree are to every read here, so none is looked at.
    command.env("GIT_NO_REPLACE_OBJECTS", "1");
    command
}

/// The variables git reads as the repository's own, asked of git once a run.
fn local_env_vars() -> &'static [OsString] {
    static NAMES: OnceLock<Vec<OsString>> = OnceLock::new();
    NAMES.get_or_init(|| {
        // Outside a checkout, or without git, there is nothing to clear.
        let local = Command::new("git").args(["rev-parse", "--local-env-vars"]).stderr(Stdio::null()).output();
        local
            .map(|output| output.stdout)
            .unwrap_or_default()
            .split(|&byte| byte == b'\n')
            .filter(|name| !name.is_empty())
            .map(|name| OsString::from(String::from_utf8_lossy(name).into_owned()))
            .collect()
    })
}

/// What a git command printed, without its trailing newline; its failure fails the identity.
pub fn read(command: &mut Command, what: &str) -> Result<String, Exit> {
    let output =
        command.stdin(Stdio::null()).output().map_err(|error| die(format!("git cannot run, so {what}: {error}")))?;
    if !output.status.success() {
        return Err(die(format!("git failed, so {what}")));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim_end_matches('\n').to_owned())
}

/// The folder as the file system names it, so that it compares with what git reports for a
/// checkout's top level.
fn physical(root: &Path) -> PathBuf {
    fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
}

/// Whether the folder is a checkout of its own; a bundle shipped inside some other repository is not
/// one.
pub fn in_checkout(root: &Path) -> bool {
    let root = physical(root);
    git(&root).args(["rev-parse", "--show-toplevel"]).stderr(Stdio::null()).output().is_ok_and(|output| {
        output.status.success() && output.stdout.strip_suffix(b"\n") == Some(root.as_os_str().as_encoded_bytes())
    })
}

/// A folder of the harness's own, readable by its user alone as `mktemp -d` made one, and removed
/// with everything in it when it is dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Result<Self, Exit> {
        let nanos =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().subsec_nanos();
        let folder = std::env::temp_dir().join(format!("mork-identity-{}-{nanos}", std::process::id()));
        DirBuilder::new().mode(0o700).create(&folder)?;
        Ok(Self(folder))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The checkout's identity, as three lines: `commit`, `changes`, which is the tree of the files as
/// they are, tracked and untracked, made in a throwaway index so that it depends on their content alone
/// (not on what the real index has staged), and `clean` when that tree is the commit's own, and
/// `name`. Outside a checkout there is none: a bundle's identity is the one its build recorded.
pub fn identity(root: &Path) -> Result<String, Exit> {
    let root = physical(root);
    if !in_checkout(&root) {
        return Err(die(format!("{} is not a checkout of its own, so it has no identity", root.display())));
    }
    let what = "the checkout has no identity";
    let commit = read(git(&root).args(["rev-parse", "HEAD"]), what)?;
    let head_tree = read(git(&root).args(["rev-parse", "HEAD^{tree}"]), what)?;
    let mut name: String = commit.chars().take(10).collect();
    // The throwaway index starts as a copy of the real one. The real index is the list of tracked
    // files: `git add -A` keeps a tracked file that an ignore rule matches, and leaves out one the
    // index does not list, so an identity from any other start could give two contents of such a
    // file one tree. A checkout whose index is missing or cannot be copied therefore has no identity,
    // and the stamp fails. The copy also spares hashing the files git already knows: only the
    // changed ones are written to the repository. It keeps the index's modification time: git
    // trusts a file whose cached stat matches its entry unless the file is no older than the index,
    // so a fresh time would hide a same-size edit made in the second git recorded for the file. An
    // entry marked assume-unchanged or skip-worktree would hide an edit too; nothing here sets one.
    let real_index =
        PathBuf::from(read(git(&root).args(["rev-parse", "--path-format=absolute", "--git-path", "index"]), what)?);
    let scratch = Scratch::new()?;
    let index = scratch.0.join("index");
    let cannot_copy = |error: std::io::Error| {
        die(format!(
            "the index {} cannot be copied: without the list of tracked files it holds, no identity can be told ({error})",
            real_index.display()
        ))
    };
    let times = fs::metadata(&real_index).and_then(|metadata| {
        Ok(FileTimes::new().set_accessed(metadata.accessed()?).set_modified(metadata.modified()?))
    });
    fs::copy(&real_index, &index)
        .and_then(|_| fs::File::options().write(true).open(&index)?.set_times(times?))
        .map_err(cannot_copy)?;
    read(git(&root).env("GIT_INDEX_FILE", &index).args(["add", "-A"]), what)?;
    let tree = read(git(&root).env("GIT_INDEX_FILE", &index).arg("write-tree"), what)?;
    let mut changes = "clean".to_owned();
    if tree != head_tree {
        name = format!("{name}-{}", tree.chars().take(8).collect::<String>());
        changes = tree;
    }
    Ok(format!("commit {commit}\nchanges {changes}\nname {name}"))
}

/// The name an identity gives, if it gives one.
fn name_of(identity: &str) -> Option<&str> {
    identity.lines().find_map(|line| line.strip_prefix("name "))
}

/// Fails unless the checkout is still the code the identity names: what a build or a bundle takes
/// from the checkout must be the code its identity names.
pub fn unmoved(root: &Path, recorded: &str) -> Done {
    let now = identity(root)?;
    if now == recorded.trim_end_matches('\n') {
        return Ok(());
    }
    Err(die(format!(
        "the checkout is {}, no longer {}, the code the build recorded; build again",
        name_of(&now).unwrap_or("?"),
        name_of(recorded).unwrap_or("?")
    )))
}

/// The identity the build wrote beside what it built; fails unless every file holds the same one, so
/// that the client and the server agree.
pub fn built(files: &[&Path]) -> Result<String, Exit> {
    let mut first: Option<(String, &Path)> = None;
    for file in files {
        let text = fs::read_to_string(file).unwrap_or_default();
        if text.is_empty() {
            return Err(die(format!("{} holds no identity: the build did not finish, or has not run", file.display())));
        }
        let text = text.trim_end_matches('\n').to_owned();
        match &first {
            None => first = Some((text, file)),
            Some((identity, one)) if *identity != text => {
                return Err(die(format!(
                    "{} and {} were built from different code; build again",
                    file.display(),
                    one.display()
                )));
            }
            Some(_) => {}
        }
    }
    first.map(|(identity, _)| identity).ok_or_else(|| die("no identity file named"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stamp::tests::work;

    fn run(repo: &Path, args: &[&str]) {
        let status = Command::new("git").arg("-C").arg(repo).args(args).stdout(Stdio::null()).status().unwrap();
        assert!(status.success(), "git {args:?}");
    }

    /// Sets the file's modification time to that of another.
    fn same_time(file: &Path, as_of: &Path) {
        let time = fs::metadata(as_of).unwrap().modified().unwrap();
        fs::File::options().write(true).open(file).unwrap().set_modified(time).unwrap();
    }

    fn changes(repo: &Path) -> String {
        let identity = identity(repo).unwrap();
        identity.lines().find_map(|line| line.strip_prefix("changes ")).unwrap().to_owned()
    }

    #[test]
    fn the_identity_is_the_checkouts_content_and_refuses_where_none_can_be_told() {
        let repo = work("identity");
        run(&repo, &["init", "-q"]);
        // The file, its entry and the index share one past second, and every same-size edit below is
        // put back in that second, so git's racy-entry check is what finds the edits, every run: a copy
        // of the index that lost its time would read them clean. Ctime is left out, as it moves with
        // every write.
        run(&repo, &["config", "core.trustctime", "false"]);
        let file = repo.join("file");
        fs::write(&file, "one\n").unwrap();
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_hours(271_752))
            .unwrap();
        run(&repo, &["add", "-A"]);
        run(&repo, &["-c", "user.name=test", "-c", "user.email=test@test", "commit", "-q", "-m", "first"]);
        let index = repo.join(".git/index");
        same_time(&index, &file);
        let rewrite = |text: &str| {
            fs::write(&file, format!("{text}\n")).unwrap();
            same_time(&file, &index);
        };
        assert_eq!(changes(&repo), "clean");
        rewrite("two");
        let edited = changes(&repo);
        assert_ne!(edited, "clean", "an edit left the checkout clean");
        rewrite("six");
        assert_ne!(changes(&repo), edited, "two different edits have one hash");
        rewrite("one");
        assert_eq!(changes(&repo), "clean", "undoing an edit does not read clean");
        fs::write(repo.join("untracked"), "new\n").unwrap();
        assert_ne!(changes(&repo), "clean", "an untracked file left the checkout clean");
        fs::remove_file(repo.join("untracked")).unwrap();

        // A tracked file that an ignore rule matches is part of the identity, which only the real
        // index's list of tracked files tells: without an index to copy, the identity fails rather
        // than leave the file out.
        fs::write(repo.join(".gitignore"), "ignored\n").unwrap();
        fs::write(repo.join("ignored"), "one\n").unwrap();
        run(&repo, &["add", "-f", ".gitignore", "ignored"]);
        run(&repo, &["-c", "user.name=test", "-c", "user.email=test@test", "commit", "-q", "-m", "ignored"]);
        fs::write(repo.join("ignored"), "two\n").unwrap();
        assert_ne!(changes(&repo), "clean", "an edit to a tracked, ignored file left the checkout clean");
        // A build's identity, recorded while the checkout's could still be told.
        let recorded_file = repo.join("identity-recorded");
        fs::write(&recorded_file, format!("{}\n", identity(&repo).unwrap())).unwrap();
        let aside = repo.join("index-aside");
        fs::rename(&index, &aside).unwrap();
        let refused = identity(&repo).unwrap_err();
        assert!(refused.said.unwrap().contains("cannot be copied"));
        // No command that reads the identity turns its failure into success.
        assert!(unmoved(&repo, "").is_err());
        let stamp = repo.join("no-identity.stamp");
        assert!(
            crate::stamp::begin(&repo, &stamp, "test", std::process::id(), &[]).is_err(),
            "a run begun where no identity can be told"
        );
        assert!(
            crate::stamp::begin(&repo, &stamp, "test", std::process::id(), &[&recorded_file]).is_err(),
            "a run begun on a build's identity where the checkout's cannot be told"
        );
        fs::rename(&aside, &index).unwrap();
        fs::remove_file(&recorded_file).unwrap();

        // Nor outside a checkout of its own, as in a bundle shipped inside another repository.
        let loose = repo.join("loose");
        fs::create_dir_all(&loose).unwrap();
        assert!(identity(&loose).is_err());
        assert!(unmoved(&loose, &identity(&repo).unwrap()).is_err());
        fs::remove_dir_all(&loose).unwrap();

        // What a build or a bundle takes from the checkout must be the code the build recorded.
        fs::write(repo.join("ignored"), "one\n").unwrap();
        assert_eq!(changes(&repo), "clean", "putting the tracked, ignored file back does not read clean");
        let recorded = identity(&repo).unwrap();
        unmoved(&repo, &recorded).unwrap();
        rewrite("two");
        assert!(unmoved(&repo, &recorded).is_err(), "a checkout edited since the build");
        rewrite("one");
        unmoved(&repo, &recorded).unwrap();
        fs::write(repo.join("new-script.sh"), "new\n").unwrap();
        assert!(unmoved(&repo, &recorded).is_err(), "a checkout with a file new since the build");
    }

    #[test]
    fn a_client_and_a_server_built_from_different_code_name_nothing() {
        let work = work("built");
        let (a, b) = (work.join("identity-a"), work.join("identity-b"));
        fs::write(&a, "commit 1\nchanges clean\nname one\n").unwrap();
        fs::write(&b, "commit 1\nchanges clean\nname other\n").unwrap();
        assert_eq!(built(&[&a, &a]).unwrap(), "commit 1\nchanges clean\nname one");
        assert!(built(&[&a, &b]).is_err());
        assert!(built(&[&a, &work.join("absent")]).is_err());
    }
}
