---
phase: execute
parent: U-MXTSFWNDMKIC4E7Y
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'a client joins a server of other content, fetching it once per server and refetching only when the server''s full digest changes; a server never sends asset packs or local files: DESIGN part 5''s scenario tests pass on CI (fetch, refetch, another server''s content, seeded, per server, forged identity, refusal, unusable, missing asset pack, cache unusable, leaving mid-stage, no asset folder, closed fetch, a client that never joins, a second ContentWant, a payload past the bound, a full server while another fetches, two clients placing one entry, allocation on both ends)'
  - a missing asset pack declines the join with the pack and both digests in the client's log (own-install, the owner 2026-12-09); refusal, unusable and cache unusable read the client's log too, and the server's log holds no client path
  - every live decline code has a text and every retired one none (the decline-text test)
  - the C API's tests of PLAN.md task 5 pass (a join before content is held, another server's content of the announced identity, a decline from the client, a connect with no content held, releases during Connecting and Closing, a release refused throughout Ending), and the C client's own tests and shots
  - 'CI green on linux and windows; the perf line: join time cached and fetched, bytes per fetch, the server block''s growth and the three parses of a fetched entry, measured on the reference machine through mise run deploy'
---

# task/content-fetch

## Purpose
Cache task 5 (slice/cache PLAN.md, '5. content-fetch'): the join's content stage, so a client fetches a server's peer-shared content instead of being declined

## Scope
In: PLAN.md task 5 as written: the protocol's ContentWant/SharedContent and the retired decline codes,
ContentMismatch; the client's content stage in `core/src/net/client.rs` (cache, else fetch, verify, place) and
`MorkFailure::Cache`; the server's answer from its block (payload kept beside `ServerOptions`), its patience and
`joins_in_flight`; the C API's `AwaitingContent`, `held_content_matches`, `mork_core_join`,
`mork_core_decline_join`, connect needing no content; the C client's stage; DESIGN part 5's scenario tests.
Out: fetching asset packs (own-install: a missing pack declines); a log on the client's net thread; anything
outside the join's content stage that cache tasks 1-4 own.

## Context & constraints
Cache tasks 1-4 are on main: the one load (`SharedContent::from_payload`), the content identity, the cache
(`ContentCache::load`/`place`, origins `Install` and `Server(fingerprint)`), the footprint by identity, and
task/decline-detail's `MorkDeclineDetail`. Cornerstones met: static allocation (the payload lives in the server's
block, the client's fetch in the join's scratch, freed before Join); servers send only data (the shared
content payload, never asset packs or local files). PROTOCOL_DIGEST and MORK_API_DIGEST move; task/action re-pins
PROTOCOL_DIGEST too, and whoever merges second re-pins again.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The content stage runs end to end: the Rust side and the C client (visit's content stage through a hold
callback, `host_hold_content`, the terrain re-coloured and the crowd re-kinded, the base UI's cache-unusable
stage), and DESIGN part 5's scenarios run against a real server (`server/tests/scenarios/cache.rs`, on the
`test-skewed` set); the C API's task-5 tests, the decline-text test and the allocation tests on both ends pass.
The full suite passes (two world tick-timing tests failed under load and pass alone) and the perf line is
measured on the reference machine. A review's findings are fixed: a connection's place among the joins in flight
is bounded through its hello and its payload's send by `content_patience_ms`. Main (f5b14522) is merged in and the
wire re-pinned. A second review's findings are fixed: the announcement's send and a server's decline are within
the join's bound, the server reads only a client's tags, every decline-carrying failure has a path-free detail of
its own, the C client retries a full queue at its content stage; the suite's time this unit adds is cut from about
18 s to about 6 s of test time. Main (f6f20481: task/kit, task/first-person, task/glow) is merged in, the wire
re-pinned and the server block sized for the kit table and the payload both. Next: CI on linux and windows
within its budget, then the lead's review and merge. The Harvest's one-patience decision awaits the owner's
call `hello-patience` (drive-calls/2026-12-10-spawn-fetch, dert shelf).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- DESIGN part 5's scenarios: `server/tests/scenarios/cache.rs`, 18 tests (fetch once and found by a client of the
  same cache, refetch of an entry changed on disk, another server's palette, seeded, per server, forged identity,
  refusal, unusable payload, missing asset pack, unusable cache, leaving mid-stage, no asset folder, only shared
  files sent, never joins, second ContentWant, payload past the bound, full server while fetching, two clients
  placing one entry, now forced by a scripted server that answers neither until both have asked); the scenarios
  binary 51/51, twice. Two more for the review's findings: a client that asks for the content and never reads it,
  and a connection that never says hello, are each let go after `content_patience_ms` with
  `joins_in_flight` 1, a second client then joining (the hello one fails without the fix, at 35 s); the scenarios,
  allocation and interest, 62/62. Closed fetch serves from a copy of the set whose
  `client.json` places another block, whose `ui.json` has another grace and whose UI script is marked: the payload
  is the six shared files as the folder has them, and the client keeps its own `place_block`.
- The C API's task-5 tests (`capi/tests/c_api.rs`, 33/33): a join before the announced content is held, a decline
  from the client and its bad codes (`the_content_stage_is_answered_with_a_join_or_a_decline_through_the_c_api`);
  another server's entry of the announced identity is `BadState`, the server's own fetched entry joins
  (`a_join_on_another_server_s_entry_of_the_announced_identity_is_bad_state`); release refused at every pump of
  `Ending`, Ok while `Closing` with no session
  (`a_release_is_refused_throughout_ending_and_not_while_closing_without_a_session`); connect with no content held
  and release while `Connecting` (`a_join_no_server_answers_can_be_given_up`).
- The decline-text test: `capi/src/settings.rs#every_live_decline_code_indexes_its_own_nul_terminated_text_and_every_retired_one_none`
  (codes 0, 3 and 4 have no text, every live one its own).
- Allocation on both ends (`server/tests/allocation.rs`): `a_join_with_a_fetch_leaves_no_net_heap_on_the_client`
  (a client's net runtime, a group of its own now, grows by 3 060 064..3 060 090 bytes from a drained heap to the
  content stage of a join that fetched 3 126 bytes, and by 3 059 779..3 061 517 for joins from the cache, over
  three runs: the payload and its parse are gone before `Join`; held to the largest join from the cache within a
  quarter payload, after one run under load 19 went 1 861 bytes past their median);
  `serving_content_allocates_nothing_on_the_sim_and_generation_threads_and_grows_no_network_heap` (32 fetches:
  the sim and generation threads 0 allocations; the network runtime's heap, settled after each round past two
  warm-up rounds, grows by less than half a payload over the six measured, flat at 5 698 or 5 962 bytes).
- Review (`pi`, openai/gpt-6-astra:medium, of the unit's diff): two high findings fixed in `server/src/session.rs`
  (the payload's send was outside `content_patience_ms`; establishment and the hello had no deadline at all, so a
  silent connection held a `joins_in_flight` place for as long as it kept the connection alive), two medium ones
  in the tests (the two-clients scenario did not force two fetches; the server's network-heap assertion only
  rejected a heap that grew in every round).
- The full suite at 6a365cb4 (`mise run test`, not measured): rust tests 649/651 twice, the failures world
  tick-timing tests on a host at load 9 to 21, each passing alone (`a_join_among_seven_idle_players_misses_no_tick`
  in both runs, `eight_walking_players_hold_the_tick_budget_and_the_steady_rate` in the second); the steps after
  them, run on their own in test.sh's order, all ok: doc tests, client linux, unit linux, ui analyze, ui linux,
  window without assets, window ui, window play, client asan, unit asan, ui asan.
- The full suite after the review's fixes (`mise run test`, not measured): rust tests 651/653, the failures
  `a_join_among_seven_idle_players_misses_no_tick` and `roof::a_roof_above_the_interest_volume_darkens_the_client_below_it_and_removing_it_lights_it_again`,
  the sim waiting for loads on a host at load 15 to 19, both passing alone; the steps after them all ok but window
  ui, which timed out meshing (10.8 s to near-meshed at load 19) and passes alone. A first run failed in the
  measurement glue while another worktree's suite ran it too; alone it passes.
- Merge of main at f5b14522 (task/action among it): `core/src/protocol.rs` takes both sides' imports (action's
  `BuildKind` and `MAX_TICK_HZ`, the content stage's `MAX_SHARED_CONTENT_BYTES`; main's asset-pack constants are
  dropped, as this unit's announcement no longer carries packs) and re-pins the wire's golden pin from the merged
  wire, 7_139_385_726_696_726_259 (PROTOCOL_DIGEST follows the file's source); `client/src/headless_main.c` keeps
  main's walking and building client whole, its `visit_init` given this unit's content hold. After it: protocol
  tests 30/30; the full suite's rust tests 662/664, the failures
  `eight_players_opening_their_view_distances_at_once_keep_the_tick_rate` and
  `a_join_among_seven_idle_players_misses_no_tick` at load 15 to 20, both passing alone; the measurement glue ok,
  run after another worktree's suite had ended; the steps after the rust tests all ok; `scripts/walkers.sh` and
  `scripts/action.sh` with MORK_SOFTWARE_RENDER=1 exit 0, their shots showing the six gaits and a block broken
  between `quarter` and `quarter-later`.
- Second review (after d4d80e12): the five stalled-peer scenarios are one,
  `a_connection_that_stalls_its_join_anywhere_is_let_go_after_a_patience_and_its_place_freed`: a silent
  connection, two peers with a receive window of 0 (one of this protocol, unannounced; one of another, undeclined),
  one that never reads its payload and one that never answers, each let go within a patience with its own log
  line, then a client joins; 1.1 s, and without the fix (HEAD's `session.rs` and `net/server.rs`) it fails at 11 s,
  the unannounced peer never let go. `a_decline_under_the_default_content_folder_name_tells_its_detail_whole`
  (C API, content folder `content` by its relative name) keeps "content_block_budget_kib" whole. Core and C API
  409/409; scenarios and allocation 58/58; the C API 54/54; the allocation fetch tests five runs in five.
- The suite's time (nextest per-test sums on deb15, main f5b14522 against the branch, three binaries): main 61.1 s
  at load 4 to 24, the branch 76.4 s at load 13 to 19, of which the branch's new tests 10.9 s and main's tests
  4.4 s slower, spread thinly (load); at load about 10 the new tests sum to about 5.7 s (cache.rs 2.5, the
  allocation fetch tests 1.2 and 1.9, the C API's new 0.3), from about 18 s before the cuts: the stalled peers
  folded into one scenario whose server declines within the join's bound (2.1 s to 1.1), the allocation tests'
  settling 100 ms and their fetches four at once, three measured rounds. A connection closed without waiting out
  its draining was tried and dropped: the next round's connections then overlap the last's on the server, whose
  heap steps 166 KB.
- Merge of main f6f20481 (kit, first-person, glow): the wire re-pinned to 11_926_975_357_993_020_552; the server
  block sized for the kit table and the payload both (`Block::bytes(content, spawn_kit, payload_bytes)`); the
  payload is seven shared files, items.json last. `mise run check` ok. Two full `mise run test` runs at load 10
  to 23: the first 688/695, the cache scenarios' six-file payload check failing (fixed) and five world tests
  aborting under load, which pass alone; the second 693/695, `a_join_among_seven_idle_players_misses_no_tick` and
  `the_client_view_distance_walked_in_a_straight_line_holds_the_budgets` aborting, both passing alone; the
  suite's later steps run by hand in its order all exit 0 (doc tests, client, unit and ui on linux and asan, the
  three window steps). `scripts/walkers.sh` and `scripts/action.sh` with MORK_SOFTWARE_RENDER=1 exit 0, the
  shots showing the gaits and blocks placed.
- The perf line: `mise run deploy U-5JJYJFLI2AKXQB5K client-test` at 6a365cb438 (exit 0; logs under
  `$MORK_OUT/deploy/U-5JJYJFLI2AKXQB5K-6a365cb438/client-test/`), one visit each, client-test being evidence and
  not a quiet-host measurement.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: what the content cache could not tidy during a join's lookup or placing on the net thread goes
  untold (`core/src/net/client.rs#fetch` drops its `CacheNotes`): the net thread has no log; carry them to the
  API thread for the client's log.
- [ ] perf: on the reference machine (deploy client-test at 6a365cb438, one sample each): connect-to-joined
  55.5 ms for a join that fetched test-skewed's content, 15.3 ms for the next join from the cache (65.7 ms for the
  run's first join of the client's own content, cold); 5213 bytes sent per fetch for 5208 bytes of content; the
  server block grows by the payload beside `PAYLOAD_OWNER_BYTES`' 24, byte for byte (34 486 307 bytes serving the
  base set's 5119, 34 486 396 serving test-skewed's 5208); of a fetched entry's three parses, the footprint's
  0.415 ms and the load's 0.309 ms (0.160 and 0.074 ms warm), the net thread's verification unmarked as it has
  no log: it is inside the fetching join's time.
- [ ] backlog: the fetch's verification parse on the net thread has no timing of its own; a mark carried to the
  API thread with the cache's notes would give the third parse its number.
- [ ] learning: a client's first join to a new server is two connections, the question of trust's and the
  join's, and the first one's quinn state (about 3 MB on the client's runtime) drains a while after its close: a
  heap measured across joins compares joins of a player who already trusts the server, from a settled heap
  (`server/tests/allocation.rs#a_join_with_a_fetch_leaves_no_net_heap_on_the_client`).
- [ ] decision: `content_patience_ms` bounds a connection's whole join. Context: the server takes a
  `capacity.joins_in_flight` permit at accept, before establishment and the hello; neither had a deadline of the
  app's, and the listener's idle timeout ends only a silent transport, so a peer that keeps its connection alive
  and never opens its control stream, never says hello, or takes no bytes of the announcement held a place
  indefinitely, and enough of them shut every join out. Decision: one patience from the connection's arrival
  through establishment, the hello and the announcement's send (`server/src/session.rs#serve_session`, `join`);
  the content stage keeps its own from the announcement, the payload's send within it; a decline's send is within
  `DECLINE_PATIENCE` and, at the hello, the join's bound, whichever ends first (`Session::decline`). Alternatives:
  a `hello_patience_ms` (a knob nobody would set apart: a hello is one round trip); taking the permit after the
  hello (the gate bounds connections, and an unbounded phase before it would still hold a resource without a
  limit). Consequence: a stalled connection holds its place at most two patiences, each within
  MAX_CONTENT_PATIENCE_MS, and no new setting.
- [ ] learning: a test peer on a current-thread tokio runtime is driven only inside `block_on`: a hello or
  `ContentWant` written in one `block_on` stays in quinn's buffers until the next, so a stalled-peer scenario on
  one tests the wrong stall (the server saw no control stream, not a window of 0) and passes without the fix. Run
  such peers on a multi-thread runtime of one worker (`server/tests/scenarios/cache.rs#peer_runtime`).
- [ ] backlog: two worktrees' `mise run test` at once share `$MORK_BUILD/<hash>/run/measure-test`, and each
  one's fake deploy tramples the other's (`budget_run_measures: 'client-test' is not one of bundle-run.sh's runs`,
  exit 2 where 1 or 5 is wanted): the measurement glue fails for both, and passes when run once the other's
  suite has ended. Give `scripts/measure-test.sh` a work folder of its own run (mktemp under the build), or hold
  a suite lock over it; a sibling of B-Y3PR7WZVAVYG7LW5 (the fixtures' fetch racing between worktrees).
- [ ] learning: `server/src/block.rs#PAYLOAD_OWNER_BYTES` budgets `Bytes::from_owner`'s shared record as bytes 1.x's
  private `Owned` (a reference count and the boxed slice, three words); the block's exact-bytes test catches a
  `bytes` upgrade that moves it.

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 the content stage: protocol, client fetch, server answer, C API, C client; a skewed server is now
  joined by a client with no asset folder (client-test.sh) and declined for asset_pack_missing by one with
  (window-ui.sh, ui-screen.sh)
- 2026-12-10 DESIGN part 5's scenarios in `cache.rs`, with a scripted content server and a content-stage test
  peer
- 2026-12-10 closed fetch with the server's own local files and UI script; the C API's task-5 tests; the
  decline-text test
- 2026-12-10 the allocation tests of a fetch on both ends; test-support counts the client's net runtime as a
  group
- 2026-12-10 the C client marks connect-to-joined; full suite; the perf line from the reference machine
- 2026-12-10 review: the hello and the payload's send under `content_patience_ms`; the two-clients scenario
  forced; the allocation tests' bounds against settled baselines
- 2026-12-10 merged main (f5b14522): the protocol re-pinned on the merged wire, the headless client walks and
  builds and holds content
- 2026-12-10 second review: the announcement's and the decline's sends under the join's bound, the stalled
  peers one scenario, client tags only, path-free decline details, the C client's content stage through a full
  queue; the suite's added time cut
- 2026-12-10 merged main (f6f20481): kit, first-person and glow beside the content stage; the wire re-pinned
