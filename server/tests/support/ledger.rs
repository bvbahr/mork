//! The ledger of the tests that start a server or a scripted client (server/tests/servers.txt;
//! D-XZPKTZAKR3B25SHE): each such test costs the suite a server's start-up and its own waits, so one
//! is added on purpose, with the reason no shared scenario holds it, in a line the merge's
//! diff shows. The ledger is compiled in, so a test binary run from a bundle, away from any
//! checkout, holds it too. `harness ledger` checks its form and that every key names a test.

/// The ledger as the build found it: a key is the first word of its line.
const LEDGER: &str = include_str!("../servers.txt");

/// Panics unless the ledger names the running test, which is about to start a server or a scripted
/// client. Its key is the test binary's name and the test's path, as libtest names the thread it runs
/// the test on.
pub fn hold_the_running_test() {
    let thread = std::thread::current();
    let test = thread.name().expect("a server or a scripted client starts on the thread libtest runs its test on");
    let key = format!("{}::{test}", env!("CARGO_CRATE_NAME"));
    // A thread of the test's own, or a runtime's worker, bears another name, which no line can list.
    assert!(
        LEDGER.lines().any(|line| line.split_whitespace().next() == Some(key.as_str())),
        "this test starts a server; extend a shared scenario, or add `{key}` to server/tests/servers.txt with \
         the reason no shared scenario holds it (if `{test}` is not the test's path, start the server on the \
         test's own thread)"
    );
}
