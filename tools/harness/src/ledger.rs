//! The ledger of the server tests (server/tests/servers.txt; D-XZPKTZAKR3B25SHE): the tests that
//! start a server or a scripted client, each a line the merge's diff shows. The tests themselves
//! refuse to start one that is not listed (server/tests/support/ledger.rs), which reads a line's first
//! word as its key; this holds the rest of the form, and every key to a test there is, so the list
//! cannot outlive the tests it names.

use std::collections::{BTreeSet, HashSet};
use std::io::Write;

use serde_json::Value;

use crate::{Done, Exit};

/// The heading of the tests listed when the ledger began, which carry no reason: one written for each
/// after the fact would be invented, and teach that the reason is boilerplate. Every line under any
/// other heading gives its reason.
pub const UNJUDGED: &str = "before 2026-12-10, not judged";

/// A line of the ledger that lists a test: its key, and whether it is of the seed, which gives no
/// reason.
#[derive(Debug, PartialEq)]
struct Entry<'a> {
    key: &'a str,
    unjudged: bool,
}

/// The ledger's entries, or the first line that breaks its form, by its number. A line is blank, a
/// comment (`#`), a heading (`## <title>`), or a key and its reason, split at the first space.
fn entries(ledger: &str) -> Result<Vec<Entry<'_>>, String> {
    let mut unjudged = false;
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for (number, line) in ledger.lines().enumerate().map(|(index, line)| (index + 1, line.trim())) {
        if let Some(title) = line.strip_prefix("## ") {
            unjudged = title.trim() == UNJUDGED;
        } else if !line.is_empty() && !line.starts_with('#') {
            let (key, reason) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            if reason.trim().is_empty() && !unjudged {
                return Err(format!("line {number}: {key} gives no reason why no shared scenario holds it"));
            }
            if !seen.insert(key) {
                return Err(format!("line {number}: {key} is listed twice"));
            }
            entries.push(Entry { key, unjudged });
        }
    }
    Ok(entries)
}

/// The tests a `cargo nextest list --message-format json` listed as its filter's, each as the ledger
/// keys it: its binary's crate name, which is the binary's name with `_` for `-`, as the test reads it
/// from `CARGO_CRATE_NAME`, and its path.
fn listed_tests(list: &Value) -> Result<BTreeSet<String>, String> {
    let suites =
        list.get("rust-suites").and_then(Value::as_object).ok_or("the list is not nextest's: it has no rust-suites")?;
    let mut tests = BTreeSet::new();
    for suite in suites.values().filter(|suite| suite.get("status").and_then(Value::as_str) == Some("listed")) {
        let binary = suite.get("binary-name").and_then(Value::as_str).ok_or("a suite of the list names no binary")?;
        let binary = binary.replace('-', "_");
        let cases = suite.get("testcases").and_then(Value::as_object).ok_or("a suite of the list has no testcases")?;
        for (path, case) in cases {
            if case.pointer("/filter-match/status").and_then(Value::as_str) == Some("matches") {
                tests.insert(format!("{binary}::{path}"));
            }
        }
    }
    Ok(tests)
}

/// Holds the ledger `named` to its form and to the tests `list` holds, and says how many it lists and
/// how many of those came after its seed.
pub fn check(named: &str, ledger: &str, list: &str, out: &mut dyn Write) -> Done {
    let fail = |why: String| Exit::fail(format!("ledger: {named}: {why}"));
    let entries = entries(ledger).map_err(fail)?;
    let list: Value =
        serde_json::from_str(list).map_err(|error| fail(format!("the test list does not read: {error}")))?;
    let tests = listed_tests(&list).map_err(fail)?;
    let gone: Vec<&str> = entries.iter().map(|entry| entry.key).filter(|key| !tests.contains(*key)).collect();
    if !gone.is_empty() {
        return Err(fail(format!("it names tests there are not, to remove from it: {}", gone.join(", "))));
    }
    let judged = entries.iter().filter(|entry| !entry.unjudged).count();
    Ok(writeln!(out, "{named} lists {} tests that start a server, {judged} of them with a reason", entries.len())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"{"rust-suites": {
        "mork-server::world": {"binary-name": "world", "status": "listed", "testcases": {
            "dig::eight": {"filter-match": {"status": "matches"}},
            "players_limit": {"filter-match": {"status": "matches"}},
            "mesh_job::bench": {"filter-match": {"status": "mismatch"}}}},
        "mork-server::doll": {"binary-name": "doll", "status": "listed", "testcases": {
            "a_watcher": {"filter-match": {"status": "matches"}}}},
        "mork-server::two-words": {"binary-name": "two-words", "status": "listed", "testcases": {
            "a": {"filter-match": {"status": "matches"}}}},
        "mork-core": {"binary-name": "mork_core", "status": "skipped", "testcases": {}}}}"#;

    fn checked(ledger: &str) -> Result<String, String> {
        let mut out = Vec::new();
        check("servers.txt", ledger, LIST, &mut out).map_err(|exit| exit.said.unwrap_or_default())?;
        Ok(String::from_utf8(out).unwrap())
    }

    #[test]
    fn a_ledger_of_tests_there_are_holds() {
        let ledger = "# why\n\n## before 2026-12-10, not judged\nworld::dig::eight\nworld::players_limit\n\n\
                      ## since\ndoll::a_watcher  a watcher's doll needs a second client\n";
        assert_eq!(
            checked(ledger).unwrap(),
            "servers.txt lists 3 tests that start a server, 1 of them with a reason\n"
        );
        assert_eq!(entries(ledger).unwrap()[2], Entry { key: "doll::a_watcher", unjudged: false });
    }

    #[test]
    fn a_line_after_the_seed_gives_its_reason() {
        let said =
            checked("## before 2026-12-10, not judged\nworld::dig::eight\n## since\ndoll::a_watcher\n").unwrap_err();
        assert_eq!(
            said,
            "ledger: servers.txt: line 4: doll::a_watcher gives no reason why no shared scenario holds it"
        );
        assert!(checked("doll::a_watcher\n").is_err(), "a line before any heading is not the seed's");
    }

    #[test]
    fn a_test_is_listed_once() {
        let said = checked("## since\nworld::dig::eight one\nworld::dig::eight two\n").unwrap_err();
        assert_eq!(said, "ledger: servers.txt: line 3: world::dig::eight is listed twice");
    }

    #[test]
    fn a_key_names_a_test_of_the_list() {
        let said =
            checked("## since\nworld::dig::eight one\nworld::gone two\nworld::mesh_job::bench three\n").unwrap_err();
        assert_eq!(
            said,
            "ledger: servers.txt: it names tests there are not, to remove from it: world::gone, world::mesh_job::bench"
        );
        assert!(checked("## since\nworld::dig::eight one\n").is_ok());
        assert!(checked("## since\ntwo_words::a one\n").is_ok(), "keyed by the crate's name, as the test reads it");
        let mut out = Vec::new();
        assert!(check("servers.txt", "", "{}", &mut out).is_err(), "a list that is not nextest's");
    }
}
