# Verify: slice/test-shape, fixes to the last verify (889af569, 8264b609)

No Must, one Should, three Nits. Nothing was built or run; I read the patch and the worktree, whose lines are cited.

## 1. Verdicts

| # | Verdict | Where |
|---|---|---|
| S1 | **fixed** | `tools/harness/tests/supervise.rs:92-95` states that the check is one-sided and why. |
| S2 | **fixed** | `supervise.rs:99-102`, `:69-84`; `scripts/prune-builds-test.sh:172-178`, `:186-188`. See part 3. |
| S4 | **fixed** | `DESIGN.md:182` (`parks_waited`), `:213` (`chunks_served`); `PLAN.md:53`. |
| N1 | **fixed** | `server/tests/allocation.rs:548`, `test-support/src/wall.rs:69-70`. One more cue, not in N1's list, is still there (Nit 3). |
| N4 | **fixed** | `core/src/net/client.rs:125-130`, `:225-226`; comment at `server/tests/world.rs:491`. See part 2. |
| N5 | **fixed** | `tools/harness/src/lock.rs:101`, `:119-121`; `wait.rs:32-33`, `:48-55` (the impl's order now matches the trait's). |
| N6 | **fixed** | `scripts/suite-times.sh:2-10`. |
| N7 | **fixed** | `capi/src/state.rs:1167-1168`. |

## 2. N4: `Answers::end` awaits the aborted reader

**`end` cannot hang.**
- Every await in `read_answers` (`client.rs:436`, `:444`, `:450`, `:458`) is a point where the abort lands: `read_frame`, `reserve` and the 1 ms sleep in `park` (`core/src/shared.rs:319`).
- The reader has no blocking call or loop without an await.
- A reader stuck on a full channel or a full inbox is cancelled by the abort itself, so `end` needs no progress from the API thread.
- If the reader already ended in `serve`'s `finished` arm, `task` is `None` and `end` skips the await (`:538-539`).

**The old race was real, and is closed.**
- A reader aborted mid-poll runs to its next await, so it could `slot.send` after `end` had drained the channel. A held permit makes `try_recv` read empty, so that buffer leaked.
- The reader takes the buffer and sends it with no await between (`:450-452`). Once it has ended, each buffer is in the channel or on the ring, as the doc at `:120-124` says.

**No event is lost or reordered.**
- `end` emits nothing, so `Closed` or `Replaced` is still the session's last event; it only moves after the buffers are freed.
- That order is better than before: a full ring no longer delays the freeing.
- On a failure, `outcome?` returns after `end` and `drive` emits `Failed` (`:92-94`), as before.
- Answers still in the channel at a close are dropped, as before.
- The capi side only sets the view's state from the event (`capi/src/state.rs:1475-1476`); nothing reads state between `serve` returning and the event.
- The early `Closed` emits during the join (`client.rs:180`, `:200`, `:216`, `:394`) have no reader yet and are untouched.

**`Replaced` still works.** `serve` returns `Ok(Event::Replaced)` (`:530`) and `session` emits it (`:226`). `server/tests/scenarios/keys.rs:117` waits on that state, so a lost event would fail there.

**Should — no test fails on the old race.**
- The patch adds only a comment to the inbox test (`world.rs:491`). That test passed before the fix, and the window is one poll wide.
- STATE records the learning but does not say the fix is unproven by a test.
- Either add a core test (a reader aborted with a permit held, then `end`, then assert the inbox's free count), or say in STATE's step-5 line that the fix holds by construction only.

## 3. `lock::take`, `Host::pause` and the FIFO bounds

**The real host still waits in real time.**
- `Machine::pause` is `thread::sleep` and `Machine::clock` is `Instant` elapsed (`wait.rs:48-55`).
- Both production callers pass `Machine` (`wait.rs:176`, `main.rs:175`).
- `Made::pause` advances its clock by the span, so ten 100 ms pauses give exactly the 1 s the test asserts (`lock.rs:165`).
- The other `wait_quiet` tests reach `take` only with the lock free or with 0 s left, so none spins.

**supervise.rs has no unbounded block.**
- The test opens `hold` read-write and `told` read-only with `O_NONBLOCK`; neither open waits.
- The orphan and the script open `told` read-write, so neither waits for a reader or gets `SIGPIPE`.
- The orphan's read-only open of `hold` returns because the test holds a writer, and its read ends when the test drops `hold`, on a panic too.
- `told()` is bounded by `HANG` (`:81`).
- Its end-of-file rule is sound: two lines means the script spoke, and the script and its children hold fd 3 until they end. The orphan starts before `exec 3<>`, so it does not hold it.

**prune-builds-test.sh has no unbounded block in the script.**
- Both FIFOs are opened read-write, so no open waits.
- The `read` is bounded by `-t 60`, and a failed `cd` writes `out` and fails the test at once.

**Nit 1 — `prune-builds-test.sh:175-179`: the busy process can outlive a killed script.**
- The subshell inherits `busy_hold_fd` read-write, so `cat` holds its own write end and never sees end of file.
- If the script is killed with `SIGKILL`, the EXIT trap does not run and `cat` stays for ever. The old code had the same hole.
- Closing both fds in the subshell before `exec cat` would let it end when the script does.

**Nit 2 — `supervise.rs:16-19`: "leaves nothing blocked" has one hole.**
- If the orphan reaches `read x < hold` only after the test has given up and dropped `hold`, its open waits for a writer for ever, and the supervisor with it.
- That needs an orphan more than 60 s late, so a word in the doc is enough.

**Nit 3 — `scripts/wall-check.sh:23`** still says "until the step of slice/test-shape that removes it", a step cue in code. It was not in N1's list; add it to PLAN step 7 or reword it.

## Not checked

- That the worktree equals the branch tip.
- STATE's "fails 3 of 3 with the early exit planted" claim.
- quinn's `read_exact` being safe to cancel; I assumed it, as a dropped stream read is.
- The capi FFI callers beyond `state.rs`.
