---
phase: finalize
parent: U-MXTSFWNDMKIC4E7Y
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - the held content record holds the palette, block colours, worldgen, the habitus table, the identity and the client's resolved build block and crowd kind besides the kinds, all in the content block, its footprint judged against content_block_budget_kib (the criterion said _bytes; the client's memory budgets are in KiB, ui.json's _kib, an engineering call)
  - MorkConfig and MorkSettings lose the fields PLAN step 3 names; mork_core_content returns the borrowed MorkContent; the C client loads its content block from --content before it connects and reads palette, habitus and build block from it
  - 'PLAN step 3''s tests pass (allocation: no net heap; the BadState cases; null asset folder holds no kinds; each failure sets its MorkDecline), the C client''s tests and shots, CI green on linux and windows'
  - '''perf: the content block''''s and process block''''s bytes before and after on the reference machine'''
---

# task/content-block

## Purpose
Step 3 of slice/cache (PLAN.md; DESIGN.md part 3): the content block holds everything the client's loaded content
becomes, not only the actor kinds, so `MorkConfig` and `MorkSettings` carry no peer-shared content and the held
identity is the one the client judges a server by.

## Scope
In: the held content record (`MorkContent`: identity, palette, block colours, worldgen, the habitus table, the build
block and the crowd's kind) placed in the content block with the kinds; `mork_core_content`; the footprint judged
against `client.json`'s budget; the out `MorkDecline` of footprint and load, with the two declines it names
(`AssetPackMissing`, `ContentUnusable`) appended; a null asset folder; `MorkConfig`'s and `MorkSettings`' fields
going; the net task judging the announcement against the held identity; the C client loading its block from
`--content` at start and reading the content from it.
Out: the cache (task 4), the fetch, `ContentMismatch`, the retired declines and `mork_core_decline_join` (task 5); the
records' amendments (Harvest, for the lead).

## Context & constraints
- A block is sized by the code that fills it (L-26YTUI47V4LIT7B4): footprint and load run one placing, measured and
  filled, and a load leaves no net heap (D-VJ4AJBXXRDPTBKNA).
- The C client never parses content (PILLARS); it reads the held record through `mork_core_content`, borrowed until
  the content is released.
- `MorkDecline`'s codes are the wire's (`capi/src/state.rs`), so the two declines the content load names are appended
  to `protocol::Decline`, with their words in `declines.json`; no peer sends them before task 5.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Done, for the lead's second review's fixes: CI, then the lead's merge. The lead ruled the report's calls as
engineering ones (the budget named in KiB, the decline mapping, `client.json` read from `--content` until task 4,
handed to task 4 in Harvest); none is left for the owner.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Held record and budget: `MorkContent` (`capi/src/actors.rs`) is placed first in the content block, then the Rigs.
  It is measured and filled by one placing (`ContentFiles::place`), and judged against `content_block_budget_kib`
  (65536 in `content/local/client.libsonnet`; the field is `_kib`, not the criterion's `_bytes`, see Harvest). Tests:
  `content_the_client_cannot_run_is_said_to_decline_a_join` (a 1 KiB budget and an unknown build block, both
  `ContentUnusable`).
- Fields and C client: `MorkConfig` keeps threads, link, crash log, player, easing and pump; `MorkSettings` has no
  peer-shared content; `mork_core_content` (ffi.rs). The C client loads before it connects (`host_load_content`,
  `client/src/launch.c`), and terrain colours, the player's habitus, the build block and the crowd's kind come from
  it (`terrain.c`, `window_main.c`, `dig.c`).
- PLAN step 3's tests:
  - allocation: `a_content_footprint_fill_and_release_each_leave_no_net_heap`, each call measured alone from the
    process's first, the block lent outside the measures;
  - BadState: session footprint, connect and send_input without content, release during a session; the release's
    lifetime rule: refused while `Connecting` and `Closing` (a disconnect right after a connect), allowed once
    `Closed` and during `Trusting`, and a shutdown with a connect untaken (`a_join_no_server_answers_can_be_given_up`,
    `a_server_is_trusted_refused_and_told_apart_through_the_c_api` in `c_api.rs`);
  - `a_load_without_an_asset_folder_holds_the_content_and_no_kinds`;
  - declines: the asset stamp → `AssetPackMissing`; an unknown clip and an eye height off the doll's →
    `ContentUnusable`, and a clip missing against the shared rules → `None`, each at footprint and load alike
    (`refused_with`).
  Run locally under nextest: c_api 24/24, capi lib 13/13, core content 53/53, server content/doll 11/11. The
  window scripts `window-smoke.sh` and `window-play.sh` were also run locally, against both asset folder cases.
- CI: run 48362183191 green on linux and windows (at 14202b4f); after the review, run 48370147393 green (at
  2e2c8ecd).
- Shots (CI 48362183191 against main's 48343774286): the terrain, sky and fog are pixel-identical. The 4
  window-smoke viewpoints and `not-started` are 0% different. Every other difference is run-varying text (ports,
  keys, ticks, build hash) and the actors' positions.
- Perf, `frame` on the reference machine, with main's base 0c755fc2 against 69893a24:
  - process block 905152 → 904896 bytes (−256: the config's content copies gone);
  - content block 2658880 → 2662976 bytes (+4096: the held record);
  - content-footprint 13.462 → 13.885 ms; content-load 10.351 → 10.698 ms.
  Re-measured after the review, two interleaved runs a side, main 9e68bb34 against 2e2c8ecd (the review's A/B; logs
  main http://192.168.9.73:8765/_/s/6rquphxwhm and http://192.168.9.73:8765/_/s/oczuilnsbt, tip
  http://192.168.9.73:8765/_/s/lp3lc3mtmi and http://192.168.9.73:8765/_/s/vcyi44o37e), means main → tip:
  - blocks as above, identical in every run;
  - content-load 10.99 → 10.85 ms; frame thread CPU mean 1490.5 → 1486.5 us; connect-to-playable 3358.7 →
    3358.2 ms; launch-to-first-frame 250.0 → 236.6 ms: no regression these runs can show;
  - content-footprint 14.81 → 19.11 ms (+4.3): each tip run is above each main run. The cost was most likely
    moved, not added, by the heap's first touch: the build host supports it, and the reference machine's runs do
    not break the footprint down. Timed locally by phase (release build, base content and the assets): the
    task's additions to the footprint, `client.json`, the references, the record and its identity, take under
    0.1 ms; the rest is the kinds' measure (`Rigs::load` under `Arena::measure`), main's code but for the
    error type, which is 13.6–13.8 ms on a process's first call and 8.4–9.1 ms on the next, and 8.6 ms on the
    first when 64 MiB of heap was touched before it: on the build host, the first measure in a process pays for
    the heap's first touch. On main the footprint ran after `open_world` had grown the heap; here it runs before,
    as the content must be held before the world is opened, and in the same runs launch-to-first-frame is 250.0 →
    236.6 ms and the load the same. The split on the reference machine is a backlog item (Harvest).
  Shots: main http://192.168.9.73:8765/_/s/n3h3lm5t23, branch http://192.168.9.73:8765/_/s/nyvdrpehh2.
  At a7c600aa the process block was 906944 bytes, because the identity was copied into `Command::Connect`: the
  slots grew by 8 bytes × 256 = 2048 bytes over 69893a24's 904896 (which undid it), a net 1792 over main's 905152.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] process: PILLARS.md's Errors paragraph: "the one exception is `why`, the reason a call gives, which every
  return writes." becomes "the exceptions are `why`, the reason a call gives, which every return writes, and the
  content calls' `decline`, whether their failure declines the join at hand, which each of their returns writes."
  (`mork_core_content_footprint` and `_content_load` write it on every return, as `capi/src/ffi.rs`'s checklist now
  says.)
- [x] process: the slice's DESIGN.md (part 3, twice) and PLAN.md (step 3, twice): `content_block_budget_bytes`
  becomes `content_block_budget_kib`, as the client's other memory budgets, in `ui.json`, are named (`_kib`); DESIGN's
  line reads "The footprint is judged against `client.json`'s `content_block_budget_kib`, set within
  D-CBCY4M2MH23FPM7A's memory budget: …", and its table's row "the footprint over `content_block_budget_kib`".
- [x] process: the slice's PLAN.md step 5: "`Decline` retires `StructuralContent` and `FullContent`, appends
  `ContentMismatch`, `AssetPackMissing`, `ContentUnusable`;" becomes "`Decline` retires `StructuralContent` and
  `FullContent`, appends `ContentMismatch` (task 3 appended `AssetPackMissing` and `ContentUnusable`);", and
  "`content/local/declines.libsonnet` words the three." becomes "`content/local/declines.libsonnet` words it.";
  DESIGN's amendment of D-HH3NYQT5LVTDT3SP: "three declines appended" becomes "`ContentMismatch` appended (task 5;
  `AssetPackMissing` and `ContentUnusable` by task 3)".
- [x] decision: D-VJ4AJBXXRDPTBKNA's and D-6APLHSJFZUOZ2F3A's task-3 amendments as the slice's DESIGN.md words them
  (its list of the records' amendments) now hold in the code: the block holds the palette and its colours,
  worldgen, every kind's habitus, the kinds, the identity and the resolved references (`capi/src/actors.rs`,
  `MorkContent`); `MorkConfig` carries no content; release is `BadState` while a session is open; footprint and load
  name the decline; a null asset folder holds no kinds, which the client passes when it has no unpacked assets at the
  default folder, and a missing `--assets` folder fails its start (`client/src/actors_scene.c`,
  `actors_scene_assets`). The no-net-heap test runs through the C API's Rust calls
  (`server/tests/allocation.rs`, `a_content_footprint_fill_and_release_each_leave_no_net_heap`).
- [x] process: the slice's DESIGN.md part 3, the table under "The core sets:", made concrete by whose fault a
  failure is (`LoadError::Broken` and `::Unusable`, `core/src/actors/rig.rs`); its rows become:
  ```
  | Failure | `MorkDecline` |
  |---|---|
  | a wanted asset pack missing or at another digest, or another manifest, in the given asset folder | `AssetPackMissing` |
  | the client's local content does not fit the shared content: its build block or crowd kind not in it | `ContentUnusable` |
  | the shared content asks of the asset packs it pins what they do not hold: a model not in the release or in another asset pack, a `dolls.json` that does not cover the release's dolls, a doll's motions file or clip they have not, a clip of another kind than its role plays, gaits out of speed order, an eye height off the doll's standing eye (`LoadError::Unusable`) | `ContentUnusable` |
  | the footprint over `content_block_budget_kib` | `ContentUnusable` |
  | the client's own folder unreadable or malformed, shared content that breaks its own rules, the asset folder's manifest or files unreadable or malformed, a model the manifest lists as both a mob and a doll (`LoadError::Broken`), the cache entry gone or no longer its key, an argument wrong | `None` |
  ```
- [x] process: perf: the slice's PLAN step 3 perf line can read "measured on the reference machine, `frame`, two
  interleaved runs a side, main 9e68bb34 against 2e2c8ecd: content block 2658880 → 2662976 bytes (+4096, the held
  record), process block 905152 → 904896 (−256), both the same in every run; content-load 10.99 → 10.85 ms,
  frame thread CPU 1490.5 → 1486.5 us, connect-to-playable 3358.7 → 3358.2 ms (means); content-footprint
  14.81 → 19.11 ms, higher in each tip run (18.8, 19.4, and 35.1 in an earlier pair) than in each of main's (16.2,
  13.4, 13.1), most likely the heap's first touch moved into the footprint, which now runs before the world
  opens (supported by phase timings on the build host; launch-to-first-frame 250.0 → 236.6 ms). Unmeasured: the
  split on the reference machine (backlog)."
- [x] backlog: priority 3: measure the content footprint's heap first-touch split on the reference machine: a
  `frame` run whose client times `mork_core_content_footprint` after touching the heap first (as the build host's
  phase timing did, 64 MiB), against one without, to confirm that the +4.3 ms task 3's A/B showed is the first
  touch moved from the world's opening into the footprint, not a cost of the footprint.
- [x] process: handoff to the slice's task 4 (the cache), a line under its PLAN step: "`client.json` is read from the
  `--content` folder by both `mork_core_settings` and the content load, as task 3 left it; parting the cache from
  the client's own content, task 4 says which folder each reads."
- [x] decision: D-P47MGYQK4IQPVQZO, in its loaders paragraph, "and its caller adds the prefix (`MorkConfig::validate`,
  `Server::start`)." becomes "and its caller adds the prefix (`Server::start`; the client's palette is built from
  the shared content its load checked, `SharedContent::table`)." `MorkConfig` holds no palette since task 3.
- [x] decision: D-VJ4AJBXXRDPTBKNA, the release contract task 3 adds: "`mork_core_content_release` is
  `MorkResult_BadState` while a session is open or ending, and while the view shows `Connecting` or `Closing`,
  as a connect the net task may not have taken yet reads the held identity (`Command::Connect` borrows it);
  `Trusting` and `Connected` without a session may release. The block is the core's until the release succeeds or
  the shutdown returns."

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 the habitus table crosses the C API (`MorkHabitusTable`, `MORK_MAX_ACTOR_KINDS` in the core, as
  `MORK_BLOCK_KINDS` is)
- 2026-12-09 `Decline` appends `AssetPackMissing` and `ContentUnusable`, worded in `declines.json`, for the content
  load's out `MorkDecline` (DESIGN part 3's table); `ContentMismatch` stays task 5's, which no load names
- 2026-12-09 the content block holds the content record (`MorkContent`, read through `mork_core_content`) beside the
  kinds, judged against `content_block_budget_kib`; `MorkConfig` and `MorkSettings` lose the content; the net task
  takes the held identity with `Connect`; the C client loads its block at start (`host_load_content`) and reads the
  colours, the habitus and the build block from it
- 2026-12-09 `Command::Connect` borrows the held identity rather than copying it, so the command slots keep their size
  (a 16-byte copy widened all 256 by 8 bytes, 2048 bytes of slots over 69893a24's 904896, a net 1792 over main's
  905152); the net task copies it as it takes the
  command, and release is `BadState` while the view shows `Connecting` or `Closing`
- 2026-12-09 a given `--assets` that is not there fails the start, so the window scripts stand a client without
  assets through `window_no_assets` (`scripts/env.sh`); CI 48362183191 green; measured and shot
- 2026-12-09 review (pi): the kinds' load says whose fault a failure is (`LoadError::Broken`, `::Unusable`), so a
  broken install declines nothing and shared content asking for what its asset packs lack is `ContentUnusable`; the
  measure and the load of each refused content are held to one decline and one reason (`c_api.rs`, `refused_with`)
- 2026-12-09 review: the allocation test measures the footprint, the fill and the release each alone, the block lent
  and freed outside them, from the process's first calls, without the kinds and with them
  (`a_content_footprint_fill_and_release_each_leave_no_net_heap`)
- 2026-12-09 review: the release's lifetime rule is stated in `mork_core_content_release`'s doc and tested through
  the connection's states; the budget is judged with `within`; Harvest gains the decline table, the release
  contract, D-P47MGYQK4IQPVQZO's stale caller and task 4's `client.json` handoff
- 2026-12-09 review: CI 48370147393 green; A/B on the reference machine, two interleaved `frame` runs a side
  against main 9e68bb34: blocks as before, no regression shown in load, frame or connect; the footprint +4.3 ms
- 2026-12-09 the footprint's +4.3 ms is most likely the heap's first touch, moved: timed by phase, the task's
  additions take under 0.1 ms, and the kinds' measure, main's code, is 13.7 ms on a process's first call, 8.6 ms
  with the heap touched before; the footprint now runs before the world opens, which grew the heap first on main
- 2026-12-09 second review: the manifest's `resolve` and `kinds` keep whose fault each failure is, so a model
  the manifest lists as both a mob and a doll is `Broken` (declines nothing), tested at footprint and load
  (`a_model_the_manifest_lists_twice_is_no_reason_to_decline`); the footprint's cost worded as the evidence
  bears, its reference-machine split a backlog item
- 2026-12-09 phase execute → finalize
