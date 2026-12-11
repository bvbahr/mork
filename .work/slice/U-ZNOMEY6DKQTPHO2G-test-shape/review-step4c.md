# Verify and review: review-ts4 fixes plus step 4c

No Must findings; four Should and seven Nits. Nothing was built or run. I read the patch and the branch's worktree, `.claude/worktrees/agent-ae41b47f4caedef75`, whose lines are cited below.

## 1. Verify of review-ts4's findings

| # | Verdict | Where |
|---|---|---|
| S1 | **fixed, bound sound** | `server/tests/world.rs:556-574`. See below. |
| S2 | **fixed** | `core/src/replica.rs:1009-1010` clears `pending` as the record goes Dying; test at `:2172-2183`. Nothing sets it again: `column_of` drops the record at `:1018`, and `complete_column`'s Dying branch returns at `:1692-1696`. |
| S3 | **fixed** | PLAN 4a line, STATE's 4a log line and `test-support/src/wall.rs:69-70` all say "except the tests step 5 replaces"; PLAN step 5 removes `sent_kbit_per_s_since`. |
| S4 | **fixed** | `core/src/net/client.rs:617-653`: "no frame" expects `Err(Protocol)`, the cache whose folder is a file expects `Err(Cache)`, and both keep the capacity and live-bytes asserts. |
| S5 | **fixed** | `server/tests/allocation.rs:597-600`: `rise < (FETCH_ROUNDS − 1) × FETCHES_A_ROUND × payload`. A payload kept per fetch reaches that exactly, so it fails. |
| N1 | **fixed** | `server/tests/scenarios/link.rs:57-62`. |
| N2 | **fixed as far as asked** | `world.rs:649-650`, `:664`: the doc names D-RST3's 0.52 ms. The limits stay coarse, as recorded. |
| N3 | **fixed** | `world.rs:660-661`, `:681-687`: idle cost is a difference over 60 ticks after a 30-tick lead-in. |
| N4 | **fixed** | `replica.rs:1085`, `core/src/workers.rs:161`, `capi/src/state.rs:1180` are gated. |

**S1's bound.** It is sound, and simpler than either suggested option.
- Every counted byte was served, and is charged, before the probe's answer leaves: `serve` is one task, and `chunk_served` and `charge` (`server/src/session.rs:316-317`) both run before the next `deliver`.
- `took` runs from before the first want to after the probe is held, so it spans the first send to the probe's send.
- Answers still queued or served after the read only add to `took`, never to the bound.
- This leans on `rest` not pulling the due time back, which review-ts4 checked and I did not re-read.
- The bound is weaker than before: 678 ms against 103–165 ms unpaced is about 4×, where the old one was 1.57 s. The doc already calls it a smoke check; no action.

## 2. Step 4c

**terrain.rs, waiting on `chunks_served == 1 + NEIGHBOUR_COLUMNS`: a sound departure, and better than DESIGN's.**
- `chunk_served` counts every answer sent, columns and refusals included (`session.rs:314-317`), so 10 means the centre and its nine columns are written to the stream.
- The neighbours' wants go out only after that, so their refusals follow the centre on the same ordered stream. The conditioner's count would only have shown that a datagram was carried.
- The client is not pumped during the wait, so it takes the centre with the neighbours already wanted. That is the path under test.
- It cannot race. If the server ever owes a different number of answers, `==` runs to the hang guard, which is loud.

**S1. Should — `tools/harness/tests/supervise.rs:73-81`: the test narrows a race rather than closing it, and the doc says otherwise.**
- End of file on the script FIFO says the script ended, not that a broken supervisor has yet exited.
- If the test thread runs `try_wait`, `drop(hold)` and the orphan's read of `/proc/$$/stat` before that supervisor exits, the parent still reads as the supervisor.
- The miss is a false pass, never a false fail, and "6 of 6" shows it is rare. No event exists to wait on for a correct supervisor not exiting, so the scheme is acceptable.
- The doc at `:60-63` ("so the supervisor must live then") should say the check is one-sided.
- For a correct supervisor the scheme is tight: the orphan is reparented before `exec 3>`, does not hold fd 3, and is reaped before `wait_with_output` returns.

**S2. Should — the two FIFO opens in supervise.rs (`:74`, `:79`) and the `read` in `scripts/prune-builds-test.sh:177` block with no bound.**
- If the orphan never starts, or the `cd` fails, the test hangs where the old code failed in 5 s.
- In the suite, nextest ends it at 120 s (`.config/nextest.toml:16`). I did not check what bounds the prune script.
- A panic between the two opens in supervise.rs leaves the script blocked in `exec 3>` for ever, with its supervisor.
- Fix: open the FIFOs read-write or non-blocking and poll under a hang guard, or have the background shell write a failure word on every way out.

**S3. Should — the inbox test's guard is unproven (`world.rs:485-493`).**
- The wait itself is right: the test knows the reader parked, and `INBOX_BUFFERS + 4` unpumped answers guarantee it, so it cannot hang.
- STATE's Harvest says the test passes with each of three planted leaks. So "does it still fail when the thing it guards breaks" is no for now.
- This is honestly recorded as a backlog item. It should be settled before the slice closes, not left behind it.

**`Shared::parks_waited`: acceptable.**
- No existing state shows "the reader is waiting"; the server's send count does not.
- It is gated like `ignore_ticks` beside it and costs shipped builds nothing (`core/src/shared.rs:169-170`, `:305-317`).

**wait.rs's injected clock: correct.** The test advances `Made.clock` per sample instead of sleeping, and the void message now reads the clock once.

## 3. Records

**S4. Should — DESIGN and PLAN still name the conditioner's count.**
- `DESIGN.md:213` (terrain row) and PLAN 4c's Work line (`PLAN.md:53`) describe what was not built. Only PLAN's 4c summary line records the departure.
- DESIGN has no line for `parks_waited` either.

## Nits

- **N1.** `allocation.rs:547-548` ("step 6 of test-shape") and `wall.rs:69` ("test-shape's step 5") are step cues in code. PLAN step 7 clears cues from decisions only; add these two or reword them.
- **N2.** `core/Cargo.toml:34-36`: `test-peers` now also gates `is_at_rest`, `has_tasks_out` and `parks_waited`. The comment names only `is_at_rest`, and the feature's name no longer fits.
- **N3.** `world.rs:544-547`: `answers_sent` reads two counters without a lock. A tear costs 1 µs of bound per answer, which is harmless.
- **N4.** `world.rs:486`: `parks_waited` lives on `Shared` across visits. A previous session's reader still parking after `Closed` would satisfy the next visit's wait early. I did not check that the reader has ended by then.
- **N5.** `tools/harness/src/wait.rs:116`: `lock::take` still waits on the real clock, so `Host::clock` covers only half of the wait. `Machine`'s `clock` sits first in the impl and last in the trait.
- **N6.** `scripts/suite-times.sh:9`: the rewrapped comment's last line is still overlong.
- **N7.** `capi/src/state.rs:1167`: "which the C API does not offer" reads as the reason for the method; say it is for tests, as `is_at_rest`'s neighbours do.

## Not checked

- Anything built or run; the mutation and repeat-run evidence is taken from STATE.
- Whether the worktree equals the branch tip.
- `pacer.rs`'s `rest` and `observe`.
- That `ContentCache::new` on a file yields `MorkFailure::Cache` and not another failure.
- Review-ts4's N5 and N6, and its nit on D-NQZO being edited on the branch; the brief did not ask for them.
- `stats.rs`'s doc for `chunks_served`.
- The rest of prune-builds-test.sh.
