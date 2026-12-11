//! The archives' sizes, kept for every merge to main so that a growth can be bisected and traced to its
//! commit after the fact (D-KYQJMLQT7PWN4AUQ): one JSON line per archive in `sizes.jsonl`, in a store
//! folder on the dert shelf (scripts/sizes.sh), never written over. A line is a bundle archive's or a
//! results archive's, each keyed to the commit its provenance names; recording one again adds nothing.
//! A line does not say it is main's, as any clean commit can be recorded (a bisect's among them): a
//! reader takes main's lines by ancestry, and of two lines of one key, which two clones recording at
//! once leave when their files merge, the first.
//!
//! The sizes are read from the archive as unpacked, so that they are what the owner downloads and what
//! their disk holds: `packed`, `unpacked`, and `parts`, which sum to `unpacked` and each say where a
//! change lands; a bundle's line adds `debug`, the part of its binaries that is debug info.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{FileExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::{Done, Exit, identity, machine, stamp};

/// The file in the store that holds the trend, a line an archive.
const TREND: &str = "sizes.jsonl";
/// The form of a line; a change of what a line holds, or of what a key means, is a new one.
const SCHEMA: u64 = 1;

fn fail(said: impl Into<String>) -> Exit {
    Exit::fail(format!("sizes: {}", said.into()))
}

/// The failure of reading or writing `path`, for `map_err`: `doing` says what failed, as "cannot be
/// read".
fn failed(path: &Path, doing: &str) -> impl FnOnce(std::io::Error) -> Exit {
    let path = path.display().to_string();
    let doing = doing.to_owned();
    move |error| fail(format!("{path} {doing}: {error}"))
}

/// Which archive a line measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `mork-bundle-<name>.tar.gz`, which unpacks to `mork-bundle-<name>/` (bundle-archive.sh).
    Bundle,
    /// `trials-<host>-<name>.tar.gz`, holding `trials/` and the bundle's `provenance` (trial.sh).
    Results,
}

impl Kind {
    const ALL: [Self; 2] = [Self::Bundle, Self::Results];

    fn name(self) -> &'static str {
        match self {
            Self::Bundle => "bundle",
            Self::Results => "results",
        }
    }

    pub fn parse(name: &str) -> Result<Self, Exit> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .ok_or_else(|| fail(format!("no kind of archive '{name}'; the kinds are bundle and results")))
    }

    /// The fields that say which archive a line is of: two lines with the same are one recording. A
    /// results archive grows with the trials run into it, so its trials are part of what it measures,
    /// and each machine's is its own.
    fn key(self) -> &'static [&'static str] {
        match self {
            Self::Bundle => &["kind", "commit"],
            Self::Results => &["kind", "commit", "host", "trials"],
        }
    }
}

/// What the unpacked archive holds, in bytes of its regular files.
#[derive(Debug, PartialEq, Eq)]
struct Measured {
    unpacked: u64,
    parts: BTreeMap<&'static str, u64>,
    /// The bytes of the ELF files' debug sections, which `binaries` holds.
    debug: u64,
    /// A results archive's trials, by their folders under `trials/`.
    trials: Vec<String>,
}

/// Every regular file under `folder`, each with its path below it; links are not followed, as the
/// archive holds them as links.
fn files(folder: &Path, below: &Path, found: &mut Vec<(PathBuf, u64)>) -> Done {
    for entry in fs::read_dir(folder).map_err(failed(folder, "cannot be read"))? {
        let entry = entry.map_err(failed(folder, "cannot be read"))?;
        let kind = entry.file_type().map_err(failed(&entry.path(), "cannot be read"))?;
        let path = below.join(entry.file_name());
        if kind.is_dir() {
            files(&entry.path(), &path, found)?;
        } else if kind.is_file() {
            found.push((path, entry.metadata().map_err(failed(&entry.path(), "cannot be read"))?.len()));
        }
    }
    Ok(())
}

/// A little-endian field of `width` bytes at `at`.
fn field(bytes: &[u8], at: usize, width: usize) -> u64 {
    bytes[at..at + width].iter().rev().fold(0, |value, &byte| value << 8 | u64::from(byte))
}

/// The bytes of an ELF file's `.debug*` and `.zdebug*` sections that it stores (not those it only
/// reserves), or `None` when the file is no ELF file. Only 64-bit little-endian ELF is read, which is
/// all a bundle holds; any other is refused rather than counted as none.
fn elf_debug(file: &Path) -> Result<Option<u64>, Exit> {
    const HEADER: usize = 64;
    const SECTION: usize = 64;
    const NOBITS: u64 = 8;
    let unreadable = |error: std::io::Error| fail(format!("{} cannot be read: {error}", file.display()));
    let malformed = || fail(format!("{} is not an ELF file that can be read", file.display()));
    let elf = File::open(file).map_err(unreadable)?;
    let mut header = [0; HEADER];
    match (&elf).read_exact(&mut header) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(unreadable(error)),
    }
    if header[..4] != *b"\x7fELF" {
        return Ok(None);
    }
    if header[4] != 2 || header[5] != 1 {
        return Err(fail(format!("{} is an ELF file that is not 64-bit little-endian", file.display())));
    }
    let table = field(&header, 0x28, 8);
    let (width, count, names) = (field(&header, 0x3a, 2), field(&header, 0x3c, 2), field(&header, 0x3e, 2));
    // With no section table, or no table of section names, no section can be told for debug info.
    if table == 0 || names == 0 {
        return Ok(Some(0));
    }
    // A count of 0, or the name table's index 0xffff, would put them in the first section (extended
    // numbering), which only objects of more than 65,279 sections use; a linked program has far fewer.
    if usize::try_from(width).ok() != Some(SECTION) || count == 0 || names >= count {
        return Err(malformed());
    }
    let count = usize::try_from(count).map_err(|_| malformed())?;
    let mut sections = vec![0; count * SECTION];
    elf.read_exact_at(&mut sections, table).map_err(unreadable)?;
    let section = |index: usize| &sections[index * SECTION..(index + 1) * SECTION];
    let names = section(usize::try_from(names).map_err(|_| malformed())?);
    // The name table's size is the file's word, so it is held to the file's length before it is read.
    let (at, size) = (field(names, 0x18, 8), field(names, 0x20, 8));
    let length = elf.metadata().map_err(unreadable)?.len();
    if at.checked_add(size).is_none_or(|end| end > length) {
        return Err(malformed());
    }
    let mut text = vec![0; usize::try_from(size).map_err(|_| malformed())?];
    elf.read_exact_at(&mut text, at).map_err(unreadable)?;
    let mut debug = 0;
    for index in 0..count {
        let header = section(index);
        let start = usize::try_from(field(header, 0, 4)).map_err(|_| malformed())?;
        let name = text.get(start..).ok_or_else(malformed)?;
        let name = &name[..name.iter().position(|&byte| byte == 0).ok_or_else(malformed)?];
        if (name.starts_with(b".debug") || name.starts_with(b".zdebug")) && field(header, 4, 4) != NOBITS {
            debug += field(header, 0x20, 8);
        }
    }
    Ok(Some(debug))
}

/// Measures the archive's tree as unpacked at `root`: a bundle's binaries (its ELF files), assets,
/// content and the rest; a results archive's shots (its PNGs) and the rest.
fn measure(kind: Kind, root: &Path) -> Result<Measured, Exit> {
    let mut found = Vec::new();
    files(root, Path::new(""), &mut found)?;
    let mut measured = Measured { unpacked: 0, parts: BTreeMap::new(), debug: 0, trials: Vec::new() };
    let names: &[&str] = match kind {
        Kind::Bundle => &["assets", "binaries", "content", "other"],
        Kind::Results => &["other", "shots"],
    };
    measured.parts.extend(names.iter().map(|name| (*name, 0)));
    for (path, bytes) in found {
        let part = match kind {
            Kind::Bundle => match elf_debug(&root.join(&path))? {
                Some(debug) => {
                    measured.debug += debug;
                    "binaries"
                }
                None if path.starts_with("out/assets") => "assets",
                None if path.starts_with("out/content") || path.starts_with("content") => "content",
                None => "other",
            },
            Kind::Results if path.extension().is_some_and(|extension| extension == "png") => "shots",
            Kind::Results => "other",
        };
        *measured.parts.entry(part).or_default() += bytes;
        measured.unpacked += bytes;
    }
    if kind == Kind::Results {
        let trials = root.join("trials");
        for entry in fs::read_dir(&trials).map_err(failed(&trials, "cannot be read"))? {
            let entry = entry.map_err(failed(&trials, "cannot be read"))?;
            if entry.file_type().map_err(failed(&entry.path(), "cannot be read"))?.is_dir() {
                measured.trials.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
        measured.trials.sort();
    }
    Ok(measured)
}

/// An archive's line, and what of it is said when it is recorded.
#[derive(Debug)]
struct Line {
    json: Value,
    name: String,
    host: String,
    packed: u64,
    unpacked: u64,
}

/// The line for the archive, unpacked into `unpacked`: a bundle unpacks to one folder named as its
/// archive is, a results archive's tree is all of it. Its commit, name and cleanliness come from the
/// provenance the archive holds, its date from `date_of` the commit; a bundle's host is the one
/// recording it, a results archive's the trial's, which its name gives (`trials-<host>-<name>`).
fn describe(
    kind: Kind,
    archive: &Path,
    unpacked: &Path,
    host: &str,
    date_of: impl Fn(&str) -> Result<String, Exit>,
) -> Result<Line, Exit> {
    let file_name = archive.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    let stem = file_name
        .strip_suffix(".tar.gz")
        .ok_or_else(|| fail(format!("{} is not named as an archive is, <name>.tar.gz", archive.display())))?;
    let root = match kind {
        Kind::Bundle => unpacked.join(stem),
        Kind::Results => unpacked.to_path_buf(),
    };
    if !root.is_dir() {
        return Err(fail(format!("{file_name} does not unpack to a folder of its own name, {stem}, as a bundle does")));
    }
    let provenance = root.join("provenance");
    if !provenance.is_file() {
        return Err(fail(format!(
            "{file_name} holds no provenance, so it names no commit: only a bundle's, and the results of a trial run from one, are recorded"
        )));
    }
    let provenance = provenance.to_string_lossy();
    let part = |part: &str| {
        stamp::part(&provenance, part).map_err(|_| fail(format!("{file_name}'s provenance has no '{part}'")))
    };
    let (commit, changes, name) = (part("commit")?, part("changes")?, part("name")?);
    // As git writes a hash, in lower case, so that one commit is one key.
    if commit.len() != 40 || !commit.chars().all(|digit| matches!(digit, '0'..='9' | 'a'..='f')) {
        return Err(fail(format!("{file_name}'s provenance names the commit '{commit}', which is no commit's hash")));
    }
    if changes != "clean" {
        return Err(fail(format!(
            "{file_name} was built from uncommitted changes ({name}), so its sizes are no commit's and are not recorded"
        )));
    }
    let host = match kind {
        Kind::Bundle => {
            if stem != format!("mork-bundle-{name}") {
                return Err(fail(format!("{file_name} is not named mork-bundle-{name}, as its provenance names it")));
            }
            host.to_owned()
        }
        Kind::Results => stem
            .strip_prefix("trials-")
            .and_then(|rest| rest.strip_suffix(&format!("-{name}")))
            .filter(|host| !host.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| {
                fail(format!("{file_name} is not named trials-<host>-{name}, as its provenance names it"))
            })?,
    };
    let measured = measure(kind, &root)?;
    let packed = fs::metadata(archive).map_err(failed(archive, "cannot be read"))?.len();
    let mut json = json!({
        "schema": SCHEMA,
        "kind": kind.name(),
        "commit": commit,
        "date": date_of(&commit)?,
        "host": host,
        "name": name,
        "packed": packed,
        "unpacked": measured.unpacked,
        "parts": measured.parts,
    });
    match kind {
        Kind::Bundle => json["debug"] = json!(measured.debug),
        Kind::Results => json["trials"] = json!(measured.trials),
    }
    Ok(Line { json, name, host, packed, unpacked: measured.unpacked })
}

/// Gives a file or folder of the store the group's write, as the shelf is shared between users; its
/// folder's set-group-id gives it the shelf's group.
fn shared(path: &Path) -> Done {
    let mut permissions = fs::metadata(path).map_err(failed(path, "cannot be read"))?.permissions();
    permissions.set_mode(permissions.mode() | 0o020);
    fs::set_permissions(path, permissions).map_err(failed(path, "cannot be given its group's write"))
}

/// Why the store's file cannot be opened: with the group's write lost, which git's writing it again
/// (a pull) does, as it keeps no mode but the execute bit, the file's owner and mode say who can
/// give it back.
fn unopened(path: &Path, error: &std::io::Error) -> Exit {
    let lost = fs::metadata(path).ok().filter(|metadata| metadata.mode() & 0o020 == 0);
    fail(match lost {
        Some(metadata) => format!(
            "{} cannot be opened: {error}; it is uid {}'s, mode {:o}, and its group cannot write it: its owner records once, which gives it back, or runs chmod g+w on it",
            path.display(),
            metadata.uid(),
            metadata.mode() & 0o7777
        ),
        None => format!("{} cannot be opened: {error}", path.display()),
    })
}

/// Appends the line to the store's file unless a line of the same key is there; says whether it did.
/// The file is read and appended to under its lock, so two recordings at once add one line.
fn append(store: &Path, line: &Value) -> Result<bool, Exit> {
    if !store.is_dir() {
        fs::create_dir_all(store).map_err(failed(store, "cannot be made"))?;
        shared(store)?;
    }
    let path = store.join(TREND);
    let mut file =
        File::options().read(true).append(true).create(true).open(&path).map_err(|error| unopened(&path, &error))?;
    // Made now, or written again by git, the file is given back the group's write.
    if file.metadata().map_err(failed(&path, "cannot be read"))?.mode() & 0o020 == 0 {
        shared(&path)?;
    }
    file.lock().map_err(failed(&path, "cannot be locked"))?;
    let mut text = String::new();
    file.read_to_string(&mut text).map_err(failed(&path, "cannot be read"))?;
    // A last line cut short, or edited by hand without its newline, would take the new line onto it.
    if !text.is_empty() && !text.ends_with('\n') {
        return Err(fail(format!("{} does not end in a whole line; mend its last line first", path.display())));
    }
    let key = |line: &Value| -> Value {
        let kind = line["kind"].as_str().and_then(|kind| Kind::parse(kind).ok());
        kind.map_or(Value::Null, |kind| kind.key().iter().map(|field| line[*field].clone()).collect())
    };
    let wanted = key(line);
    for (number, recorded) in text.lines().enumerate().filter(|(_, recorded)| !recorded.is_empty()) {
        let recorded: Value = serde_json::from_str(recorded)
            .map_err(|error| fail(format!("{} line {} is not JSON: {error}", path.display(), number + 1)))?;
        if key(&recorded) == wanted {
            return Ok(false);
        }
    }
    file.write_all(format!("{line}\n").as_bytes()).map_err(failed(&path, "cannot be written"))?;
    Ok(true)
}

/// Bytes as megabytes to a tenth, as a person reads a size.
fn megabytes(bytes: u64) -> String {
    let tenths = (bytes + 50_000) / 100_000;
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

/// Records the archive, unpacked into `unpacked`, in the store's file, the commit's date read in the
/// checkout at `root`; says what it recorded, or that it was recorded already.
pub fn record(root: &Path, kind: Kind, archive: &Path, unpacked: &Path, store: &Path, out: &mut dyn Write) -> Done {
    let date_of = |commit: &str| {
        identity::read(
            identity::git(root).args(["show", "-s", "--format=%cI", &format!("{commit}^{{commit}}")]),
            &format!("the date of {commit} is not in this checkout's history; fetch it"),
        )
    };
    let line = describe(kind, archive, unpacked, &machine::host(), date_of)?;
    let (said, trend) = (format!("{} {} of {}", kind.name(), line.name, line.host), store.join(TREND));
    if append(store, &line.json)? {
        writeln!(
            out,
            "sizes: {said} recorded in {}: {} packed, {} unpacked",
            trend.display(),
            megabytes(line.packed),
            megabytes(line.unpacked)
        )?;
    } else {
        writeln!(out, "sizes: {said} is recorded in {} already, so nothing was added", trend.display())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stamp::tests::work;
    use std::path::PathBuf;

    /// A 64-bit little-endian ELF file whose sections are `.debug_info` of `debug` bytes, `.text` of
    /// `code` bytes, and `.debug_reserved`, which reserves 1000 bytes it does not store.
    fn elf(debug: usize, code: usize) -> Vec<u8> {
        let names = b"\0.shstrtab\0.debug_info\0.text\0.debug_reserved\0";
        let data_at = 64;
        let table = data_at + names.len() + debug + code;
        let mut bytes = vec![0; table];
        bytes[..4].copy_from_slice(b"\x7fELF");
        bytes[4] = 2;
        bytes[5] = 1;
        let put = |bytes: &mut Vec<u8>, at: usize, width: usize, value: usize| {
            bytes[at..at + width].copy_from_slice(&value.to_le_bytes()[..width]);
        };
        put(&mut bytes, 0x28, 8, table);
        put(&mut bytes, 0x3a, 2, 64);
        put(&mut bytes, 0x3c, 2, 5);
        put(&mut bytes, 0x3e, 2, 1);
        bytes[data_at..data_at + names.len()].copy_from_slice(names);
        // Name, type, offset and size of each section; the first is the null section.
        let sections = [
            (0, 0, 0, 0),
            (1, 3, data_at, names.len()),
            (11, 1, data_at + names.len(), debug),
            (23, 1, data_at + names.len() + debug, code),
            (29, 8, 0, 1000),
        ];
        for (name, kind, offset, size) in sections {
            let at = bytes.len();
            bytes.resize(at + 64, 0);
            put(&mut bytes, at, 4, name);
            put(&mut bytes, at + 4, 4, kind);
            put(&mut bytes, at + 0x18, 8, offset);
            put(&mut bytes, at + 0x20, 8, size);
        }
        bytes
    }

    fn write(file: &Path, bytes: &[u8]) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }

    fn provenance(changes: &str, name: &str) -> String {
        format!(
            "commit 0123456789abcdef0123456789abcdef01234567\nchanges {changes}\nname {name}\nabc  out/linux/client\n"
        )
    }

    /// A bundle archive as bundle-archive.sh writes it, unpacked: `<work>/mork-bundle-<name>.tar.gz`
    /// (its bytes stand for the packed archive) and `<work>/unpacked/mork-bundle-<name>/`.
    fn bundle(work: &Path, changes: &str) -> (PathBuf, PathBuf) {
        let archive = work.join("mork-bundle-0123456789.tar.gz");
        write(&archive, &[0; 321]);
        let unpacked = work.join("unpacked");
        let root = unpacked.join("mork-bundle-0123456789");
        write(&root.join("out/linux/client"), &elf(4000, 600));
        write(&root.join("out/cargo/release/mork-server"), &elf(2000, 300));
        write(&root.join("out/linux/client.identity"), &[b'i'; 50]);
        write(&root.join("out/assets/pack/model.glb"), &[0; 700]);
        write(&root.join("out/content/base/client.json"), &[0; 40]);
        write(&root.join("content/client.json"), &[0; 30]);
        write(&root.join("scripts/bundle-run.sh"), &[0; 20]);
        write(&root.join("provenance"), provenance(changes, "0123456789").as_bytes());
        (archive, unpacked)
    }

    /// The date every commit has here.
    fn date() -> impl Fn(&str) -> Result<String, Exit> {
        |_| Ok("2026-12-11T10:00:00+01:00".to_owned())
    }

    /// Only stored `.debug` sections count as debug info, and a file that is not ELF is none.
    #[test]
    fn an_elf_files_debug_info_is_its_stored_debug_sections() {
        let work = work("sizes-elf");
        write(&work.join("program"), &elf(4000, 600));
        assert_eq!(elf_debug(&work.join("program")).unwrap(), Some(4000));
        write(&work.join("short"), b"#!/bin/sh\n");
        assert_eq!(elf_debug(&work.join("short")).unwrap(), None);
        write(&work.join("text"), &[b'x'; 100]);
        assert_eq!(elf_debug(&work.join("text")).unwrap(), None);
        let mut narrow = elf(10, 10);
        narrow[4] = 1;
        write(&work.join("narrow"), &narrow);
        assert!(elf_debug(&work.join("narrow")).is_err());
        // No table of section names: no section can be told for debug info.
        let mut unnamed = elf(10, 10);
        unnamed[0x3e] = 0;
        write(&work.join("unnamed"), &unnamed);
        assert_eq!(elf_debug(&work.join("unnamed")).unwrap(), Some(0));
        // A table of names that would run past the file's end is refused, not read.
        let mut overlong = elf(10, 10);
        let names = usize::try_from(field(&overlong, 0x28, 8)).unwrap() + 64;
        overlong[names + 0x20..names + 0x28].copy_from_slice(&u64::MAX.to_le_bytes());
        write(&work.join("overlong"), &overlong);
        assert!(elf_debug(&work.join("overlong")).is_err());
    }

    /// A bundle's parts sum to its unpacked size: the ELF files are its binaries, with their debug
    /// info apart, then its assets, its content (compiled and the base set) and the rest.
    #[test]
    fn a_bundles_line_holds_its_parts_its_debug_info_and_its_commit() {
        let work = work("sizes-bundle");
        let (archive, unpacked) = bundle(&work, "clean");
        let line = describe(Kind::Bundle, &archive, &unpacked, "builder", date()).unwrap().json;
        let binaries = u64::try_from(elf(4000, 600).len() + elf(2000, 300).len()).unwrap();
        let other = 50 + 20 + u64::try_from(provenance("clean", "0123456789").len()).unwrap();
        assert_eq!(
            line,
            json!({
                "schema": 1,
                "kind": "bundle",
                "commit": "0123456789abcdef0123456789abcdef01234567",
                "date": "2026-12-11T10:00:00+01:00",
                "host": "builder",
                "name": "0123456789",
                "packed": 321,
                "unpacked": binaries + 700 + 70 + other,
                "parts": { "assets": 700, "binaries": binaries, "content": 70, "other": other },
                "debug": 6000,
            })
        );
    }

    /// A results archive's shots are its PNGs; its host is the one its name gives, and its trials the
    /// folders it holds.
    #[test]
    fn a_results_line_holds_its_shots_its_trials_and_its_host() {
        let work = work("sizes-results");
        let archive = work.join("trials-tester-0123456789.tar.gz");
        write(&archive, &[0; 99]);
        let unpacked = work.join("unpacked");
        write(&unpacked.join("trials/view/rungs/24-1/far.png"), &[0; 500]);
        write(&unpacked.join("trials/view/report.json"), &[0; 60]);
        write(&unpacked.join("trials/actors/report.json"), &[0; 40]);
        write(&unpacked.join("provenance"), provenance("clean", "0123456789").as_bytes());
        let line = describe(Kind::Results, &archive, &unpacked, "recorder", date()).unwrap().json;
        let other = 100 + u64::try_from(provenance("clean", "0123456789").len()).unwrap();
        assert_eq!(line["host"], "tester");
        assert_eq!(line["trials"], json!(["actors", "view"]));
        assert_eq!(line["parts"], json!({ "other": other, "shots": 500 }));
        assert_eq!(line["unpacked"], 500 + other);
        assert_eq!(line["packed"], 99);
        assert!(line.get("debug").is_none());

        let misnamed = work.join("trials-tester-9876543210.tar.gz");
        write(&misnamed, &[0; 1]);
        assert!(describe(Kind::Results, &misnamed, &unpacked, "recorder", date()).is_err());
        fs::remove_file(unpacked.join("provenance")).unwrap();
        let said = describe(Kind::Results, &archive, &unpacked, "recorder", date()).unwrap_err().said.unwrap();
        assert!(said.contains("holds no provenance"), "{said}");
    }

    /// A bundle of uncommitted changes, one whose provenance names no commit's hash, and one whose
    /// archive was renamed, so that it no longer unpacks to a folder of its name, are refused.
    #[test]
    fn a_bundle_that_is_no_commits_is_refused() {
        let work = work("sizes-refused");
        let refused = |archive: &Path, unpacked: &Path, why: &str| {
            let said = describe(Kind::Bundle, archive, unpacked, "builder", date()).unwrap_err().said.unwrap();
            assert!(said.contains(why), "{said}");
        };
        let (archive, unpacked) = bundle(&work, "4b825dc642cb6eb9a060e54bf8d69288fbee4904");
        refused(&archive, &unpacked, "uncommitted changes");
        let provenance_file = unpacked.join("mork-bundle-0123456789/provenance");
        write(&provenance_file, b"commit HEAD\nchanges clean\nname 0123456789\n");
        refused(&archive, &unpacked, "no commit's hash");
        write(&provenance_file, b"commit 0123456789ABCDEF0123456789ABCDEF01234567\nchanges clean\nname 0123456789\n");
        refused(&archive, &unpacked, "no commit's hash");
        write(&provenance_file, provenance("clean", "9876543210").as_bytes());
        refused(&archive, &unpacked, "is not named mork-bundle-9876543210, as its provenance names it");
        write(&provenance_file, provenance("clean", "0123456789").as_bytes());
        let renamed = work.join("mork-bundle-other.tar.gz");
        fs::rename(&archive, &renamed).unwrap();
        refused(&renamed, &unpacked, "does not unpack to a folder of its own name");
    }

    /// A line is added once per key: a bundle per commit, results per commit, host and trials; the
    /// store's folder and file are made the group's to write.
    #[test]
    fn a_recording_is_added_once_per_key() {
        let work = work("sizes-append");
        let store = work.join("shelf/sizes");
        let bundle = |commit: &str, packed: u64| json!({ "kind": "bundle", "commit": commit, "packed": packed });
        let results =
            |host: &str, trials: &[&str]| json!({ "kind": "results", "commit": "a", "host": host, "trials": trials });
        assert!(append(&store, &bundle("a", 1)).unwrap());
        assert!(!append(&store, &bundle("a", 2)).unwrap());
        assert!(append(&store, &bundle("b", 1)).unwrap());
        assert!(append(&store, &results("tester", &["view"])).unwrap());
        assert!(!append(&store, &results("tester", &["view"])).unwrap());
        assert!(append(&store, &results("tester", &["actors", "view"])).unwrap());
        assert!(append(&store, &results("owner", &["view"])).unwrap());
        let trend = store.join(TREND);
        let text = fs::read_to_string(&trend).unwrap();
        let lines: Vec<Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0], bundle("a", 1));
        let group_writes = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o020 != 0;
        assert!(group_writes(&store) && group_writes(&trend));

        // Written again without the group's write, as a pull writes it, the file is given it back by its
        // owner's next recording, and another user who cannot open it is told whose it is.
        fs::set_permissions(&trend, fs::Permissions::from_mode(0o644)).unwrap();
        let said = unopened(&trend, &std::io::Error::from(ErrorKind::PermissionDenied)).said.unwrap();
        assert!(said.contains("mode 644, and its group cannot write it"), "{said}");
        assert!(!append(&store, &bundle("a", 1)).unwrap());
        assert!(group_writes(&trend));

        fs::write(&trend, "{\"kind\":\"bundle\"}\nnot json\n").unwrap();
        let said = append(&store, &bundle("c", 1)).unwrap_err().said.unwrap();
        assert!(said.contains("line 2 is not JSON"), "{said}");
        fs::write(&trend, "{\"kind\":\"bundle\"}").unwrap();
        let said = append(&store, &bundle("c", 1)).unwrap_err().said.unwrap();
        assert!(said.contains("does not end in a whole line"), "{said}");
    }

    #[test]
    fn a_size_reads_in_megabytes_to_a_tenth() {
        assert_eq!(megabytes(61_727_282), "61.7 MB");
        assert_eq!(megabytes(253_206_647), "253.2 MB");
        assert_eq!(megabytes(0), "0.0 MB");
    }
}
