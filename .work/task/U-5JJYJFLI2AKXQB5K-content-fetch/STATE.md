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
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Review fixes in progress (two Shoulds: deadlines on the join's writes, the decline detail's folder replace) and the CI linux suite budget (108 of 105 s). Owner call hello-patience on drive-calls/2026-12-10-spawn-fetch (dert shelf).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
