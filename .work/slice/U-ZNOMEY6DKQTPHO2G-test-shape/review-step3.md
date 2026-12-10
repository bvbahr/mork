# Review: slice/test-shape step 3 (U-ZNOMEY6DKQTPHO2G)

No Must findings. Six Should, eight Nit. I read the whole diff, the log, AGENTS.md, PILLARS.md, DESIGN (to "The measured run"), PLAN step 3, the decision, and main's `test.sh`, `env.sh`, `budget.sh`, `ci.yml`, `nextest.toml` and the support start paths.

## Should

**S1. `.github/workflows/ci.yml`, "Test times against main" (and `scripts/suite-times.sh:19`, `suite_times.rs` `show`): a report that is "shown, not gated" can fail the job and skip later steps.**
- The step has no `continue-on-error` and sits before "Pinned assets" and "Scenarios", which have no `if`.
- Scenario: `gh run list` hits a rate limit or network error. Under `set -e` the step fails, the linux job goes red on a green suite, and Scenarios never draws.
- Scenario: one of main's kept junit files fails to parse (`read` errors on a duplicate or a non-numeric time). Every branch's job then fails until that run ages out of the last five.
- Fix: `continue-on-error: true`, or move the step after Scenarios with the same `if`.

**S2. `scripts/suite-times.sh:22`: `gh run download … 2> /dev/null` reports every failure as "kept no test times".**
- Scenario: the `actions: read` permission is dropped, the token expires, or the API errors. The log names five runs as having kept nothing, the summary says "No run of main to hold this one against", and the step passes.
- That is the same output as today's legitimate state, so the comparison can go dark without anyone noticing.
- Fix: keep gh's stderr, and treat only "no artifact of that name" as the quiet case.

**S3. `ci.yml` summary step and `AGENTS.md` (Drive roles; Adding a test, item 5): the summary goes only to `$GITHUB_STEP_SUMMARY`.**
- The new rules have the lead read the summary before merging and put it in the review brief.
- As far as I know, neither `gh run view` nor the REST API returns job summaries, and the step's stdout is redirected, so the log does not hold it either. I could not confirm this here.
- If so, an agent lead cannot fetch what the rule tells it to read.
- Fix: `| tee -a "$GITHUB_STEP_SUMMARY"`, so `gh run view --log` shows it.

**S4. PLAN step 3 is ticked, but one done-when clause is unmet.**
- The clause: "a dispatched CI run's summary shows … the change against main". STATE's evidence says none of main's runs has an artifact yet.
- So the success branch of `suite-times.sh` (the download, the `$main_reports/$run/junit.xml` layout, newest-first order) has never run end to end. The comparison was produced locally.
- STATE's Next is honest about this; the tick is not. Either leave the clause open until the second main run, or have the lead check that run and log it.
- Smaller, same clause list: the `players_limit` evidence is a copied binary. It is not stated to be the release world-test from a bundle, as the done-when words it. `include_str!` makes the outcome certain all the same.

**S5. `server/src/sim.rs:1128-1132`: the new comment names `deb15` in code.**
- No tracked code file on main names the build host. AGENTS.md keeps host names in `CLAUDE.local.md`.
- It also puts a measured figure (8 µs, 30 µs) in a comment, which PILLARS' Zero drift says belongs elsewhere.
- Fix: say "the build host, 2026-12-10", or keep the figures in STATE's evidence and leave only the argument in the comment.

**S6. The ledger gate lives only in `server/tests/support`.**
- A new test that calls the public `mork_server::Server::start` or `capi::state::init` directly is never refused. That covers a `server/tests/*.rs` without `mod support`, a `server/src` test module, or a test in another crate.
- This is the path an agent takes when the ledger panic is in the way.
- The design accepts it ("support's start functions refuse"), but AGENTS.md item 3 says "the suite refuses one that is not" without the qualifier.
- Fix: a grep in `check.sh` for `Server::start(` in test code outside support, in the style of the wall check, or state the limit in the rule.

## Nit

- **N1. `tools/harness/src/ledger.rs` `entries`:** a new test can be added under the "before 2026-12-10, not judged" heading with no reason, and nothing mechanical refuses it. Only the reviewer reading the diff position catches it. Related: PLAN's "so the ledger cannot go stale" overclaims, since a listed test that stops starting a server stays listed.
- **N2. `server/tests/support/ledger.rs:15-16`:** on a named non-test thread (a tokio worker, a `Builder::name` thread) the panic tells the author to add `scenarios::tokio-runtime-worker` to `servers.txt`, which `harness ledger` then refuses. No test does this today; the message misleads the first one that does.
- **N3. `server/tests/support/ledger.rs:19`:** the message says "extend a `world` phase", but `support::world` does not exist until step 5. The message is DESIGN's text, while AGENTS.md says "shared scenario"; that is two terms for one thing.
- **N4. `ledger.rs` key:** the test side uses `CARGO_CRATE_NAME` (underscores) and the harness side uses nextest's `binary-name` (hyphens kept). A test file named `foo-bar.rs` could never be listed. No such file exists today.
- **N5. `AGENTS.md`, overarching review item 5:** "tests over 5 s" copies `SLOW_SECONDS`, and the bracketed list copies what `suite_times.rs` prints. Zero drift says counts and lists belong to the enforcing file; cue it by path.
- **N6. `.config/nextest.toml:19-20`:** "Kept to the suite, which names where nextest keeps it, as a store under the checkout would sit in its tree" took me several reads. Running `--profile suite` by hand without the tool config writes `target/nextest/suite/junit.xml` in the checkout (gitignored, so harmless).
- **N7. `suite_times.rs`, added and removed:** these compare against main's newest run, so a branch behind main shows main's newer tests as "removed". A line in the summary header would save the reader a wrong conclusion.
- **N8. `scripts/test.sh`:** the local summary is skipped when the rust tests step fails, which is when the slowest and timed-out tests matter most. CI covers it; locally nothing does.

## Checked and found sound

- **Ledger coverage in support:** every `ScriptedClient::start*` funnels into `start_on_cache`, every `start_server*` into `start_server_on`, and `ScriptedServer::start*` into `start_answering`. No server test starts one from a spawned thread.
- **Ledger content:** 99 entries, with per-binary counts matching PLAN. The three `#[ignore]` world tests are accounted for: two are listed and `mesh_job::bench` starts no server.
- **Ledger parsing:** the runtime side and the harness side agree on first word as key. Comments and headings cannot match a key.
- **`harness ledger`:** its handling of nextest's list JSON and the `server_ledger` pipeline under `pipefail`.
- **`test.sh` store handling:** the single-quote guard, `rm -f` of a stale junit, and all paths under `$run_dir`, so nothing lands in the checkout or under `/home` beyond `MORK_BUILD`.
- **CI:** job-level permissions keep `contents: read` and add only `actions: read`. The artifact's single-file layout matches the download path. The `if` conditions hold, and the empty `against` array is safe.
- **`suite_times.rs`:** `<testcase` splitting against escaped output, attribute and reference parsing, median, and the slowest-rows cut-off.
- **Docs:** the DESIGN marker table against `wall-check.sh`'s header, and AGENTS.md "Adding a test" against the decision.

## Not checked

- Nothing was built or run. I could not confirm nextest 0.9.152's actual JSON and junit shapes, that `[store] dir` is honoured from a tool config, that `profile.default` overrides apply to `suite`, or libtest's thread naming at `--test-threads 1`. I took STATE's evidence for these.
- The job-summary API gap in S3 and gh's `--status success --limit` behaviour.
- `wall-check.sh`, lint and clippy results on the new files.
- Whether `hold_the_running_test`'s allocation disturbs any allocation test (CI green suggests not).
- The DESIGN remainder (line 347 on), STATE in full, and the drive-calls sheet.
- The rule this branch adds was not applied to this review: the brief carried no CI job summary, and no entry sits below the seed heading to judge.
