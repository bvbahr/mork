---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - The listener rejects connections past the content's player capacity, with a test
  - Quinn's stream windows, datagram buffers and connection limits come from content; a hostile-client test asserts the enforced limits hold and the measured peak network heap stays under a regression threshold from content, not a hard heap ceiling
  - The bound and its measure (per B-HFQL4VYHNZAJF3MU) are recorded; mise run check, the suite and CI pass
---

# task/net-heap

## Purpose
Limit the transport resources a client can hold outside the server block. Catch unexpected growth in the network workers' heap without pretending Quinn's public knobs can enforce a byte quota.

## Scope
In: listener admission, Quinn transport settings, a client-visible refusal, and a one-connection high-water check in the stalled-answer scenario.
Out: changing transport, a hard heap quota, the full owner-attribution rework in B-HFQL4VYHNZAJF3MU, and changes to existing budgets.

## Context & constraints
D-PSG42SGCEEZ762OS and D-NQZOY45L24TQMRQ7 still apply. The model counts handshakes and serving tasks through session exit. Closed connections draining inside Quinn are not live sessions. The join gate remains separate.

### Origin
Promoted from backlog: B-7YKVF46JR7RUJEPJ Bound tokio's and quinn's heap from content

### Why
D-NQZOY45L24TQMRQ7 lets tokio's and quinn's heap be the one allocation outside the server block, bounded from content. It is unbounded today, so connections and traffic can grow the server's memory past anything the block states, and a hostile client chooses how far.

### Notes
perf. Before slice 13: the listener rejects connections past the player capacity, stream windows and datagram buffers come from content, and pooled Bytes are tried; measure per B-HFQL4VYHNZAJF3MU. This is also the budget for that third-party heap.
- Quinn's receive path allocates about twice per datagram received, client and server (server/tests/allocation.rs; was B-QT3VLXEBVDOZI5X5): part of what the bound covers.
- The network runtime copies each datagram it sends (a Bytes::copy_from_slice, counted by server/tests/allocation.rs); the sim and generation threads allocate nothing and each client's outbox is fixed. Merged from B-KW4EBVR2F5X5OMTY.
- The connection cap, the listener rejecting connections past the player capacity, came here from the join-deadline item, whose deadline D-KYR4DJWGXA6T6D4N delivered.


## Next
Lead: record the harvest on main, tick the boxes and move the unit to finalize.

## Evidence
- Criterion 1 — Pass. The full-server scenario proves refusal at the player cap while a join waits and during play, then reuse after release.
- Criterion 2 — Pass. The hostile-peer credit probes verify content limits; the stalled-answer test checks network-worker peak rise against content, not a hard heap quota.
- Criterion 3 — Pass. The bound, baseline and attribution limits are recorded below; check, the suite and all three CI jobs passed on the merge.

- [CI 49029559301](https://github.com/bvbahr/mork/actions/runs/49029559301) passed on 4a59951f. After merging main 1210376b as 0a538f20, `mise run check` passed in 43 s, then `mise run test` passed (965 Rust tests, 11 skipped, crowd 28.3 s, remaining steps passed, unmeasured). [CI 49031758932](https://github.com/bvbahr/mork/actions/runs/49031758932) on 0a538f20 passed linux, windows and windows-run. Linux: 965 passed, 11 skipped; crowd 40.7 s against 42.0 s, main 35.1 s.
- `server/tests/scenarios/handshake.rs` checks that the extra connection gets `ServerFull` before another session starts, both during a pending join and during play, and the next join after release succeeds. `cache.rs` checks that fetching counts against connections but not seats (renamed in the ledger, no new server). `scripts/client-test.sh` checks both logs. `core/src/content/server.rs` checks content limits; `core/src/net/tls.rs` applies them, including the pending-attempt limits.
- `content/local/server.ts` sizes credit against D-CBCY4M2MH23FPM7A: four seconds at 64 kbit/s per incoming stream, a quarter second at 8 Mbit/s for sending, two seconds at 256 kbit/s for outbound datagrams. The client sends no datagrams in ordinary play. One stream of each kind is a protocol constraint.
- `server/tests/allocation.rs` checks the stalled session in its own nextest process. The figure is the lifetime high water of group Network minus the live reading before the only handshake, through session loss and before reuse. Group counts update on every allocation; realloc changes the group's total once. This includes mork running there, charges frees where they run, and excludes startup work on the calling thread. It is not ownership attribution or a count of all Quinn allocations.
- [Eight calibration readings](http://10.11.1.21:8765/_/s/sba55btvl2): 49,518–49,563 bytes. `capacity.network_peak_bytes` = 131,072 bytes, the next power of two above twice that maximum, to allow for platform and scheduling differences. Both scenarios passed 8/8 iterations. `Unread::check_credit` polls 32 excess requests of each stream kind, checks local rejection of an oversized send, then sends three legal frames together exceeding the queue. Sim ticks continue and sim and generation allocations stay flat. This is a bounded loopback exercise, not a sustained flood or a raw oversized packet on the wire.

- [CI 49020000036](https://github.com/bvbahr/mork/actions/runs/49020000036) on 4aa48f08: windows and windows-run passed, Linux check passed, Linux tests 940/941. The stalled-answer test counted generation startup (group allocations 0 → 2) in the exercise. The fixture now uses one generation worker, so the blocked answer proves that worker is running before sampling the sim and generation groups. No change to network sampling. Eight further iterations of both tests passed (49,212–50,028 bytes, same evidence link).
- Local `mise run check` → `mise run test`, serial, repeated after the fix: passed. Nextest 941 passed, 10 skipped; Linux and ASan client checks both saw the refusal, all other suite steps passed (unmeasured run).

- Review probes: `core/src/net/server.rs` uses the real listener and an unread loopback pair. With each setter in `core/src/net/tls.rs` removed individually the ceiling test failed (observed vs expected bytes):
  - `stream_receive_window`: first control write 2,560 vs 1,024.
  - `receive_window`: third write 1,024 vs 512. The two protocol streams cannot exceed the validated aggregate window, so the test grants one more stream after negotiation.
  - `send_window`: server write 2,561 vs 512.
  - `datagram_send_buffer_size`: fresh queue space 1,048,544 vs 1,150. At the validated minimum a ceiling payload reached the client; one byte less than the minimum fails content validation.
  - Restored all four setters and reran the ceiling and capacity tests: both passed. The stalled session's traffic counter shows activity, not queue eviction.

- The full-server scenario now holds one join at the content stage, races two more attempts for the second connection place, and requires one refusal before releasing the gate. The waiting player then joins, the full server refuses again and a freed place can be reused. This and the credit test passed 12/12 paired local iterations.

- [CI 49021189381](https://github.com/bvbahr/mork/actions/runs/49021189381) on fc6b0afd passed 941 Rust tests but Linux failed `crowd` at 42.4 s against 42.0 s. Local diagnostic `crowd` runs (seconds; main 26fcf44e / branch with gate fix / separate probe endpoint): join 0.68 / 3.37 / 0.93, open 2.85 / 3.57 / 2.29, join_among 1.22 / 2.25 / 0.86, build 13.70 / 12.78 / 12.06, walk 10.01 / 10.00 / 9.99, leave 0.02 / 0.03 / 0.03, hunt 2.20 / 2.20 / 2.18; whole test 38.07 / 46.71 / 34.83. Loaded build host, not a budget judgement. All eight players can join concurrently. Strangers' slowest welcome took 0.19 / 3.11 / 0.70 s, known players' 0.14 / 0.17 / 0.14 s. A post-trust refusal had waited on its own drain as well as the probe's (`quinn-proto` `set_close_timer`); the retry now waits for the probe alone.

- Local review verification: `mise run check` passed (57 s) after converting the queue size with `try_from` and rerunning after a loaded 112 s check. Then `mise run test` passed (941 Rust tests, 10 skipped, remaining steps passed, unmeasured). `crowd` 27.95 s, join 0.5 s, join_among 0.5 s. `dp check` passed.

- Re-review: `server/src/server.rs#queued_connections_give_back_their_places_on_their_arrival_deadline` holds the sole join place while two more connection tasks first run half a patience late on a paused clock. Both time out before a fresh patience would expire, with both connection places free. The full-server scenario waits for both the seat and the listener's permit before reconnecting. `mise run check` passed (25 s), then `mise run test` passed (942 Rust tests, 10 skipped, remaining steps passed, unmeasured). `crowd` 30.567 s.

- [CI 49025735808](https://github.com/bvbahr/mork/actions/runs/49025735808) on 0d9a07ab passed all three jobs. Linux `crowd` 41.0 s against 42.0 s, main 35.6 s. The comparison attributes +1.2 s to open, +1.8 s to build, +0.3 s to join and +0.6 s to join_among; walk, leave and hunt unchanged to 0.1 s. The earlier [CI 49023282116](https://github.com/bvbahr/mork/actions/runs/49023282116) with the same retry took 36.2 s.
- Build-host diagnostics, not a budget judgement: three interleaved `crowd` runs with the departure fix versus main 6f53139b (seconds, branch/main): 27.59/27.08, 28.23/27.17, 26.71/26.05. Means: join 0.49/0.50, open 0.99/1.03, join_among 0.49/0.48, build 9.08/9.13, walk 10.00/10.00, leave 0.03/0.03, hunt 2.17/2.17. The difference was outside those phases (4.27/3.44). Three more pairs, main first, timing hunter setup too: 26.04/26.01, 26.20/26.21, 26.37/26.62; mean seating and opening 1.13/0.99, gathering 2.05/2.21. Temporary retry timing saw concurrent probe waits of 0.09–0.51 s, not a multi-second stall. A small retry cost is possible, but the CI gap across open and build looks like runner variation; it did not reproduce. No production or budget change.
- After removing diagnostic timing, `mise run check` passed (26 s), then `mise run test` passed (942 Rust tests, 10 skipped, crowd 27.484 s, all remaining steps passed, unmeasured).

## Harvest
- [x] decision (D-LXIQ4QTCORFCS2HI; D-KYR4DJWGXA6T6D4N corrected): count active serving tasks from before handshake to task exit against player capacity, refusing before authentication. The refusal has no player identity or seat detail. The network high water is a regression check, not a runtime quota or a quiescent-live assertion.
- [x] backlog (B-64H7VMQE23TACTO5, needs owner; B-HFQL4VYHNZAJF3MU corrected): **owner, perf** — decide whether to patch or replace the channel or change transport for a hard limit. Quinn 0.11.12 `quinn/src/endpoint.rs:614,827` queues endpoint-to-connection events on an unbounded channel before flow control. Its public settings cannot enforce a hard heap ceiling. Account for draining connections too.
- [x] learning (L-VW2O3TL4FQFTGS4G extended; L-G3LJU3IHTD55AQLV): an immediate trust answer can race the probe's close at capacity (first suite's `crowd`). Retry a refused post-trust connect once after the probe's own endpoint drains, never a normal refusal. Sharing the endpoint would also wait out the refused handshake's drain timer. Quinn also charges the in-memory frame record against datagram credit, not just wire overhead (`quinn-proto` 0.11.19 `DatagramState::received`).
- [x] backlog (B-D3R6OLUNM6QJ7PPH): perf — assess pooled outgoing Bytes separately if the copy in `server/src/session.rs` matters; it is not needed to enforce the queue limits and a pool must outlive Quinn's references without stalling the sim.
- perf: bounded admission and transport credit; the allocation scenario measures worker-group peak, not ownership (B-HFQL4VYHNZAJF3MU). No change to send copies or pooling; receive allocations and per-send copies remain.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 Lead accepted an enforced transport limit plus a measured peak threshold in place of a hard ceiling. Applied content limits, pre-handshake refusal and test accounting.
- 2026-12-12 First suite exposed a trust-probe race, a cache test expecting three connections with two places and datagram record overhead. Corrected those and the scripted client's expectation. Focused crowd, lossy link, cache, refusal and allocation scenarios passed. `mise run check` and the full local suite passed in sequence.
- 2026-12-12 Pushed 4aa48f08, dispatched once and watched CI 49020000036. Ordered the worker baseline after the blocked answer, reran check, suite and eight paired iterations locally; all passed.
- 2026-12-12 Review: included Quinn's frame record in the minimum outgoing queue and checked the server's own credit independently of the stalled client's window.
- 2026-12-12 Moved the join wait into the connection-limited task so the listener keeps refusing while all join places are taken.
- 2026-12-12 Compared crowd phases against main after the Linux time failure; separated the trust probe from the reconnect. No target, budget or heap threshold changed.
- 2026-12-12 Re-review: carried the arrival deadline from connection admission through the join gate and establishment (D-KYR4DJWGXA6T6D4N), and synchronized reuse with connection cleanup.
- 2026-12-12 Shared the departure wait between the crowd's single and full exits. Compared phases and timed post-trust retries against main before repeating local verification.
- 2026-12-12 Astra reviews: three “fix first” verdicts. All findings resolved, the last by 4a59951f.
- 2026-12-12 Merged main with the cone-test fix. Check, suite and CI 49031758932 passed; handed the harvest to the lead.
- 2026-12-12 phase execute → finalize
