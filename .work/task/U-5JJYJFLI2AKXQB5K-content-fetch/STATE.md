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
Next: the full check and suite, the perf line on the reference machine, a pi review.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- DESIGN part 5's scenarios: `server/tests/scenarios/cache.rs`, 18 tests (fetch once and found by a client of the
  same cache, refetch of an entry changed on disk, another server's palette, seeded, per server, forged identity,
  refusal, unusable payload, missing asset pack, unusable cache, leaving mid-stage, no asset folder, only shared
  files sent, never joins, second ContentWant, payload past the bound, full server while fetching, two clients
  placing one entry); the scenarios binary 51/51, twice. Closed fetch serves from a copy of the set whose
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
  three runs: the payload and its parse are gone before `Join`);
  `serving_content_allocates_nothing_on_the_sim_and_generation_threads_and_grows_no_network_heap` (28 fetches:
  the sim and generation threads 0 allocations, the network floor flat round after round).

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
