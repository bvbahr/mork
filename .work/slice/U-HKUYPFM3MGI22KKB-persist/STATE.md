---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-13
success_criteria:
  - Tracer scenario edits terrain, moves, turns and changes hand, stops cleanly, restarts on the same data and rejoins by key; chunk blocks and version, character position, yaw, kit and hand return, another key gets none of that character.
  - Content places mobs only at creation. Restart restores live kinds and movement states including desk additions and removals, even with no survivors.
  - Periodic failure permits one retry inside the unchanged durable window; a second failure or expiry stops play and exits unsuccessfully.
  - Restart scenarios recover both seeds, untouched terrain, rebuilt skylight and advancing game time without offline catch-up; tuning alone still loads.
  - Three scenario variants change save format, worldgen or structural content identity alone; each refuses startup before listening, names the difference and remedy, logs saved and expected values and leaves the save intact.
  - A parent kills a server mid-periodic-write and restarts it; the previous complete cut returns, never a mixture. After publication the new cut returns. Controlled deadlines show at most 60 seconds of play at risk even with a busy writer; clean stop commits the final boundary or reports failure.
  - Active play counts once across repeated cuts, takeover, leave, restart and rate changes without rounding away time. Indexed fingerprint lookup agrees with occupied rows through replacement and reload, with no table scan on a waiting takeover.
  - A full kept table still declines a stranger until an offline operator removes a row by full fingerprint; restart reflects the release and the newcomer inherits neither kit nor play.
  - Allocation and footprint checks cover snapshot, writer and index; the measured world run exercises capture within existing server budgets.
---

# slice/persist

## Purpose
The world survives a restart: the server saves and restores with save-format, worldgen and structural content identity, refuses a mismatch with a message saying why, and flushes changed chunks and characters periodically so a crash loses at most the last minute (shared-world PLAN slice 11b, criterion 8).

## Scope
In: one authoritative world per server data folder, startup, periodic and clean-stop checkpoints, operator diagnostics, crash proof, all three character-table items below. Tracer first; its playable path already honours identity, allocation and crash contracts.

Out: migration, backups, paging beyond declared capacities, client caches, key recovery, allowlists and new game spawn rules.

## Context & constraints
- Shared-world 11b follows 5b, 10 and 11a. `server/src/main.rs` already owns the data folder and persistent server key. `Server::start` and `Block::allocate` must agree on restored options before threads or welcomes.
- `core/src/world/store.rs#ChunkStore` and `server/src/characters.rs#Characters` live only in the sim. `Sim::edit` maintains sky too; a seated actor can be newer than its row. Rejoin remains at rest by proven fingerprint, newest session wins (D-PGXHPDFUMPM7NPDX, D-P4LVRTC4GUFM4IHU).
- D-NBS3LU6YPYZ5Y76P, D-NQZOY45L24TQMRQ7, D-PSG42SGCEEZ762OS and D-276Z5EFVMZJ73CIW: fixed block, one sim writer, no disk wait or wall clock in gameplay. Use existing allocation tests, shared scenarios and reference-machine world run; no new budgets.

### Origin
Promoted from backlog: B-DE4D5UEPTLYUSUCU Slice 11b's character table: kept characters released, live play counted, a lookup by player

### Why
A character played past players.keep_character_after_s is kept for good, so a table full of kept characters declines every new player for ever, and honest use alone can bring a server there. The owner kept the full-table rule and asked for a way out in slice 11b (owner, sheet 2026-12-07-identity-content). Historical (before task 2): a character's play time counted a session only when it ended, so a periodic flush that wrote it as it stood would have lost the live session's ticks on a crash and a long session would never have counted toward keeping its character; `Characters::capture` now projects active duration into checkpoints and `let_go` commits it to the live row (`server/src/characters.rs`), while indexing and operator release remain open. While a takeover waits, the sim scans the whole table every tick, which costs nothing at 256 characters and would at MAX_CHARACTERS.

### Notes
For slice 11b (shared-world PLAN.md); all three are server/src/characters.rs. Merged from B-3MWPGZSHA3KFFB6N and B-XRNK5LCMMLDOPWP2.
- Keep D-U5OHKI2VEOLJ6MUD: LAN capacity 256, no automatic eviction of kept characters. An offline operator can remove one by full fingerprint (still open, PLAN task 4). The characters that pile up first are the orphans: a player who lost or changed their key has no way back to the old character (no recovery, D-PGXHPDFUMPM7NPDX), so it is never played again. Keyed in server/src/characters.rs#Characters.
- Historical (before task 2): play time counted only at `server/src/characters.rs#let_go`. Now `Characters::capture` projects active play duration into checkpoints without mutating the live row, and `let_go` commits it when the seat ends (`server/src/characters.rs`, landed in task 2; task 4 covers rate-change and pressure proof).
- perf: index the characters by player instead of scanning per tick while a takeover waits (server/src/sim.rs#admit, server/src/characters.rs#find). Still open (PLAN task 4): the owner kept capacity at 256 for LAN play and set the index to wait for slice 11b (owner, 2026-12-07); build it with 11b's character work, or when capacity grows.


## Next
Task 3: complete restoration and fault proof. Tasks 4–5 retain character pressure and measured capture. Record the playable handoff separately.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Task 1 store: cargo test -p mork-core --lib world::store passed (8). Sentinel slots prove clean captures skip copying, including after a refused change at MAX.
- Task 1: server/src/storage/tests.rs passed ten consecutive parallel runs (6 tests each). Reopened two edits, then both back to seed; compared ordered positions, all blocks, versions and rebuilt hashes across cuts. Reloaded MAX-2, MAX-1 and MAX. Verified lock exclusion across replacement, release, ignored drafts, read refusal, separate identity errors with unchanged bytes, tuning, truncation, checksum, trailing bytes and insufficient capacity. Pipe barriers and kill/reap sampled only two boundaries: partial draft returned the complete old cut and immediately after rename the new cut. They do not test continuity of the name during replacement. No server or client started.
- Local gates, task 1: mise run check passed (29 s), mise run test passed (105 s unmeasured, nextest 977 passed, 11 skipped). [Gate and focused test summaries](http://10.11.1.21:8765/_/s/ossmhh5xda).
- Task 1 review fixes: cargo test -p mork-server --lib storage:: passed (6). A complete distinct draft was ignored; reading the regular commit through a write-only handle failed without fallback. Both left committed bytes unchanged. Storage is private.

- Task 2 integration: `cargo test -p mork-server --test night a_character_taken_up_again_keeps_its_kit_and_hand` passed. Stopped while seated and rejoined after a fresh start: same chunk hash/version and same-block no-op, moved position, yaw and changed hand; stranger at spawn with first hand. `cargo test -p mork-server --lib -- characters:: sim::tests::a_restart storage::` passed (19), including a non-spawn kit, active play projected repeatedly, all supported rates, complete format pin, two mob reloads (moved/removed/desk, then empty), zero allocations on capture/encode/publication here and all three startup refusals ahead of a deliberately occupied listen address. Server all-target clippy passed.

- Task 2 initial crash checks: `cargo test -p mork-server --lib -- storage:: sim::restart` passed (10). The child ran the serving threads with a seated actor and the initial request period already elapsed. Kills at partial draft and just after replacement recovered respectively the old and new roof/version, character position, hand and play. Expiring the independent supervisor at a held partial draft, in play and at final stop, exited 1 without a parent kill; each retained the old cut. Synthetic instants checked schedule predicates, not termination. Making the draft name a directory exercised retry success, repeated failure, final failure and the last confirmed cut. First full check and unmeasured test passed before the synthetic grace adjustment (984 passed, 11 skipped).

- Task 2 frozen path: `storage::writer::tests::the_playable_block_and_repeated_worker_handoffs_stay_frozen` measured exact declared block plus native paths and no sim or writer allocations across three synthetic periods and final publication in a long directory. All 11 storage/restart tests passed. Windows GNU `cargo check -p mork-server` passed with the project's Zig wrappers; Windows execution awaits CI.

- Task 2 gates before review: `mise run check` passed (33 s; earlier attempts 68 s and 76 s exceeded 60 s under concurrent load, unchanged budget); `mise run test` passed (117 s unmeasured, 229 s with builds; 985 passed, 11 skipped); `dp check` passed. Windows GNU cargo check passed; an extra cross-target clippy with warnings denied stopped at the pre-existing `core/src/net/trust.rs#owner_only` unnecessary-wraps warning. [Focused tests and local gate summaries](http://10.11.1.21:8765/_/s/ss5pe3dkhr).

- Review: a shell probe with a stub server checked the explicit play folder retained its sentinel, two trials with the same log received distinct folders and both temporary folders disappeared at exit. No interactive client played.

- Review: `cargo test -p mork-server --lib -- storage:: sim::restart` passed (13). `periodic_publication_and_blocked_exit` uses real serving threads in library-test children with injected scheduler samples. Late wake began no tick; an overrun at equality began one and completed no boundary. Two refused writes began and completed exactly two ticks with the diagnostic callback unable to return before stop. Each child called the binary's `Server::stop_and_report`, signalled that it returned, exited 1 and left the old cut. These are not launches of the standalone binary.
- `a_retry_must_fit_at_both_ends_of_capture` sampled equality before and after the copy and inspected the undispatched image. `an_outstanding_success_after_play_expiry_only_counts_during_a_timely_drain` sampled receipt at 61 s: play refused, stop begun at 59 s published a final cut. These are worker/schedule tests, not elapsed-minute runs. Server all-target clippy and `mise run check` passed (20 s for check); `mise run test` passed (111 s unmeasured, 151 s with builds; 987 passed, 11 skipped); `dp check` passed. [Focused tests and gate summaries](http://10.11.1.21:8765/_/s/6w6jssmgvd).
- Re-review: `shutdown_does_not_extend_an_outstanding_or_final_retry` staged a first failure and sampled successful worker receipt at the original deadline during stop. Both an outstanding retry and a final cut serving as the retry returned failure without advancing confirmed game time; the watch retained the original deadline. Before the fix the outstanding case returned success. All six writer tests passed after the fix.
- Re-review: `periodic_publication_and_blocked_exit` added a late-wake library-test child with a thread holding stderr and writing to a pipe left unread until exit. It signalled before `stop_and_report`, exited 1 without a parent kill and retained the old cut. Before the fix the parent had to kill it. Focused storage and restart tests passed (14). `mise run check` passed (23 s); `mise run test` passed (112 s unmeasured, 153 s with builds; 988 passed, 11 skipped); `dp check` passed. [Regression probes and gate summaries](http://10.11.1.21:8765/_/s/jdfv54ybqm).

## Harvest
- [ ] decision: Prefer a whole-image rewrite despite extra I/O because independent replacements can restore a character and its terrain from different moments.
- [ ] decision: Exclude competing world owners because atomic publication alone lets a stale server overwrite newer play or undo an operator removal.
- [ ] decision: Pace requests from capture because waiting for completion adds storage latency to every period; judge risk from the confirmed cut because neither pending work nor a late acknowledgement makes the saved play newer.
- [ ] decision: Keep live play accounting independent of saves because crediting elapsed play without ending the seat counts it again on release, while rebasing on a fallible save couples gameplay to I/O.
- [ ] decision: Prefer a derived sorted index because waiting takeovers repeat far more often than row changes, and a second saved ordering could disagree with the rows.
- [ ] learning: Explicit unlock matters even with close-on-exec: a concurrent process launch can inherit the open file description between fork and exec, transiently denying immediate reopen after close (server/src/storage.rs#WorldLock).
- [ ] decision: Encode the exact fraction with prime-power mixed radices: their product divides time into the required common denominator, long division terminates for every supported tick rate and lexical order is duration order without a heap integer.
- [ ] decision: Prepare native path strings at startup because recurring filesystem path conversions can allocate even when capture and encoding do not (core/src/publication.rs#Publication).
- [ ] decision: Keep diagnostic I/O off both the writer and the sim because blocked output must neither conceal a failed publication nor prevent its bounded retry. Prefer a bounded latest pending detail plus a count over an unbounded error queue. Terminal reporting needs the same supervision as cleanup because a full stderr pipe can otherwise prevent unsuccessful exit.
- perf: task 2 accounts for the complete block and prepared paths, checking repeated capture, handoff and real writer allocation locally. Index churn, capture cost and rewrite volume under the measured world workload remain in PLAN.

## Log
- 2026-12-13 initialized
- Designed 11b from the milestone, character backlog and current server.
- Revised after independent design review: separated storage proof from playable handoff, retained the kept-table rule and scoped the two remaining owner gates to later work.
- 2026-12-13 phase initialize → execute
- 2026-12-13 Task 1 complete: exercised the production storage boundary independently of gameplay. Parallel reopen failed intermittently with close alone; added explicit unlock and repeated the focused run.
- 2026-12-13 owner (2026-12-13, sheet 2026-12-13-persist): mob-continuity=persist (live mobs survive a restart; content places mobs only in a new world); write-failure=retry-then-exit (one bounded retry inside the durable window, then stop play and exit unsuccessfully).
- 2026-12-13 Task 2 integrated the full checkpoint: startup before bind, creation-only placement, one writer and supervisor, stop through final publication and isolated scenario worlds.
- 2026-12-13 Added event-controlled child proof in the server library so controls stay out of shipped builds; the test ledger now includes library tests.
- 2026-12-13 Kept native publication paths inside the frozen allocation, with the system calls isolated in the core.
- 2026-12-13 Task 2 complete locally. The world lock survives the worker join; stop reports failure and last confirmed game time before waiting on a blocked writer. Added capture CPU, writer time, confirmed game time, bytes, failures and periodic result age to server counters.
- 2026-12-13 Task 2 review: restored interactive play's stable server folder; temporary trial worlds are owned by the calling script's exit cleanup.
- 2026-12-13 Task 2 review: isolated failure reporting, checked expiry across capture, separated drain from play and exercised terminal scheduling through the server's stop result. Corrected creation and restart comments.
- 2026-12-13 Task 2 re-review: restricted the drain allowance to ordinary writes, including when a retry crosses into shutdown.
- 2026-12-13 Task 2 re-review: kept the supervisor armed until terminal failure reporting completes or the process exits.
- 2026-12-13 tasks 1–2 merged to main at 7697d78e after the second re-review (merge-ready); merged check 38 s, suite 153 s unmeasured on the build host
- 2026-12-13 task 3 WIP saved on task/persist (neon quota hit; a storage::writer test hung 50+ min and was killed); resume after the quota resets
