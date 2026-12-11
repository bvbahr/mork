# Review: slice/test-shape steps 4a and 4b, and verify of step 3's fixes

No Must findings; five Should and six Nits. Nothing was built or run.

The patch holds only step 3's verify fixes and 4b. I read 4a from the branch's worktree, `.claude/worktrees/agent-ae41b47f4caedef75`; paths and lines below are that tree's. Its PLAN 4b line already differs from the patch's tip ("step 5 renames them" against "renaming them is the lead's"), so the worktree is not exactly the reviewed tip.

## 1. Verify of step 3's verify findings

| # | Verdict | Where |
|---|---|---|
| D1 | **fixed** | `scripts/suite-times.sh:32-42`: asks `gh api …/runs/$run/artifacts?name=junit-linux` and counts unexpired artifacts; no string match on gh's wording is left. |
| D2 | **fixed** | `suite-times.sh:23-27`: stderr goes to `$said`, so `$runs` holds ids only. |
| D3 | **fixed** | `PLAN.md` suite-time table, row 3: "read in the counted rust tests step in milliseconds". |
| D4 | **fixed** | `ci.yml:108-111`: "the step still shows green; what went unread is listed in the summary and the log". |
| D5 | **fixed** | D-NQZO: the reason now sits on "a figure, not an assertion", and the schedule is its own sentence. |
| S4 | **fixed** | `PLAN.md` step 3: "two clauses", the bundle clause named; STATE's Next agrees. |
| N4 | **fixed** | DESIGN "Keyed by binary and test": "the test file's crate name, with `-` as `_`". |

Two nits from the fixes:
- `suite-times.sh:7` is now one overlong comment line; rewrap it.
- D-NQZO is edited on the branch, which AGENTS.md leaves to the lead on main. The same commits defer D-XZPK's refs to the lead through Harvest, so the two are handled differently.

## 2. Step 4a

**S1. Should — `world.rs:570-575`: the pacer bound reads its two ends in the wrong order.**
- `took` is read before `after`, so an answer served between the two reads counts in `bytes` but not in `took`.
- Only the probe's bytes are subtracted, yet nothing makes the probe the last answer counted. The test itself prints 47 refetches, so answers may still be queued when the probe is wanted.
- Scenario: a refetch answer leaves just after the probe, and the test thread is descheduled before `server.stats()`. The bound then rises by that answer's time (about 30 ms each at 300 kbit/s) while `took` stays.
- Today's margin hides it (2.39 s against 1.57 s), but the derivation is not load-safe as written.
- Fix: read `after` first and `took` second, and subtract the largest answer's bytes, or wait for the lane to be empty before the probe.
- The rest of the derivation holds: `chunk_served` and `charge` take the same `sent` (`session.rs:316-317`), and `observe`'s negative correction applies only when `due <= now`, where the next charge runs from `now` anyway.

**S2. Should — `core/src/replica.rs:1092`: `is_at_rest` can stay false for ever after a column is let go.**
- It scans every column record for `pending.is_none()`, free ones included.
- `leave_column` and `bury_column` (`:1009-1036`) and `complete_column`'s Dying branch (`:1690-1693`) never clear `pending`; only `Column::new` does, on reuse.
- Scenario: a column with a height change pending behind a running job or a pin is let go, then buried. Its record goes Free with `pending: Some`, and any later wait on `is_at_rest` runs to `HANG_GUARD`.
- The roof test never lets a column go, so it is latent today; step 5's walking tests would hit it.
- Fix: count only `Wanted | Leaving` records, as `retop` does, or clear `pending` on bury.
- Otherwise the predicate covers the roof chain: delta, `pending`, column job, `relight`, `to_mesh`, mesh job. Light slots that are due always have a task out or wait on the server.

**S3. Should — records overclaim "every wire rate printed, never compared".**
- Five ceilings are still asserted on the raw `u64` from `sent_kbit_per_s_since`: `world.rs:963`, `:1522`, `:1868`, `:1947`, `:1948`.
- They are allowlisted for step 5, so the code is as planned. PLAN 4a's summary line, STATE's log line and `wall.rs`'s "nothing compares it" should say "except the step 5 tests".
- `Kbit` is bypassed by a product method returning `u64`; that method should go, or return nothing comparable, when step 5 lands.

**N1. Nit — `link.rs:57-58`: the per-connection counter lost its guard.**
- `then` and `now` now serve only the age check; `connections[].sent_bytes` over the steady window is asserted nowhere in this test.
- A counted replacement costs nothing: `now.sent_bytes - then.sent_bytes` within `ticks × payload ..= ticks × TICK_WIRE_BYTES_LIMIT`.
- The removed lateness line is covered by the clock's synthetic test (`server/src/sim.rs:1601-1608`). Nothing asserts that lateness is recorded on every tick, which is trivial.

**N2. Nit — the debug CPU limits are honest as worded but close to vacuous.**
- "At least 3×" is a floor. The real headroom over today's worst is 6.8× for the tick (33.3 ms against 4.93 ms), 54× for generation (100 ms against 1.85 ms) and 11× for an edit (1.56 ms against 138 µs).
- The edit's 3× is of D-RST3's 0.52 ms, not of the 138 µs measured now. `DEBUG_EDIT_LIMIT`'s doc ("the worst debug mean an edit recorded") should name that source.
- They catch gross regressions only. That is sufficient only if release `world.sh` runs happen between now and step 6; nothing in the suite holds `load_overruns` or `missed_ticks` in debug.

**N3. Nit — `world.rs:673`: the idle baseline is the mean of the server's first 60 ticks.**
- Start-up ticks may cost more than steady idle ones, which overstates idle and understates an edit's cost; `saturating_sub` hides a negative result.
- Take the baseline as a difference of `busy_cpu` over 60 ticks after a short lead-in.

**N4. Nit — `is_at_rest` is an ungated test-only API in product code.**
- `core/src/replica.rs:1084` and `capi/src/state.rs:1174` are `pub` with only tests calling them, and the core doc speaks of "a scenario that waits".
- It matches `mesh_version` and `column_state` beside it, and it is not in the C API. B-UBMNFYIX2FMYCVAR asks for such surfaces to be gated, so gate it under `test-inputs` or add it to that item.

The edit-cost tick counting and the release-only wall half (`support/mod.rs:1186`) read correct.

## 3. Step 4b

**S4. Should — `core/src/net/client.rs:617-637`: the new test skips the two exits whose behaviour changed.**
- All three cases `.expect("no failure")`. The protocol failure and the cache failure, which PLAN 4b names as newly freed, are not exercised.
- Add a malformed frame (for example `b"x"`), and a place that fails (a cache folder that is a file), each asserting `Err`, `scratch.capacity() == 0` and the fall in live bytes.
- For the three cases it has, the test is strong: `fell >= room` fails on any net byte kept on the thread, as the planted lines show.

**S5. Should, to confirm — two server-side leaks have no guard until step 6.**
- A per-tick leak on the network runtime (`allocation.rs:318-321`) and a payload copy kept per fetch (`:595-599`) are now figures only.
- CI hides a passing test's output, so the figures are not even seen there.
- The design sanctions this. But the evidence shows both figures at 0 bytes on all 20 loaded runs, and only the client fetch assertion was reported as flaky.
- The serving figure is the only check of D-NQZO's "answered by sharing, never copying". Either keep a generous bound there (a payload per fetch is far above any noise seen), or record the gap as accepted.

**N5. Nit — the "no `.await`" contract is enforced, and the doc could say how.**
- `load_fetched` is a plain `fn`, so the compiler rejects `.await`, and the test calls it synchronously, so making it `async` breaks the test.
- Not enforced: that `fetch` hands it the scratch untouched. A copy made in `fetch` before the call would escape the test.

**N6. Nit — the leave-and-join test's span after the join fell from 4 s to 30 ticks** (`allocation.rs:433-436`). It is event-gated now (`seats_taken == 2`, then `walk_to`), so this is acceptable.

Other checks that read correct:
- Splitting `CacheNotes` between the cache's load and its place changes no behaviour, as the notes go untold.
- `pump_ticks` matches the old spans at 30 Hz (120 and 30 ticks) and is hang-guarded.
- The allowlist's 4b section is gone.

## Not checked

- Anything built or run; the 20-run and mutation evidence is taken from STATE.
- The 4a diff itself, including whether the branch tip equals the worktree.
- The pushed-back inputs stamped at `lead − 1`.
- `PeakRate` call sites beyond `Scenario` and the low-rate test.
- The answer lane's ordering in `session.rs`, which decides how likely S1 is.
- `gh api`'s `{owner}/{repo}` placeholders and token scope in CI.
- `scripts/wall-check.sh` against the new `// wall:` markers.
- Windows behaviour of `thread_live_bytes` in the new core test, beyond CI's green.
- `DESIGN.md` beyond the patch's hunk.
- `PILLARS.md` and D-XZPKTZAKR3B25SHE in full, which the brief asked for; I did not open either file and know D-XZPK only through the refs in the code and records.
