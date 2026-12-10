---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - Scenario tests cover refetch and refusal - a client whose cache lacks the announced content, or holds a copy that no longer loads as its key, fetches it from the server and joins; a client sent content that is not what the server announced, or that its build cannot load, declines with the true reason and caches nothing
  - Every peer-shared file lives in the content block - the palette and its colours, worldgen, every kind's habitus and the kinds' models - and MorkConfig carries none of it; a content load through the C API leaves no net heap
  - One core function loads and validates a whole folder and makes the identities from what it loaded; tools/content, the server and the client call it for the parts they read, no hand list of Content types or of identity feeds is left, and a peer-shared type that is not identified or not in the one load does not compile or fails a test
  - Doll coverage is judged at one stage, by one function, and a role map is validated once, by its type
  - The asset packs are a sorted set keyed by name, each with its digest; the digests feed the full identity only and the names leave the structural one, and reordering the asset packs changes no identity (a test)
  - Where a missing asset pack comes from is the owner's call, recorded before task 5 starts, and a scenario test covers that case
---

# slice/cache

## Purpose
A client plays the content of the server it joins: it keeps that content in a cache keyed by digest, fetches it when it lacks it, and declines, with the true reason, when what it got is not what was announced or not what it can run. Shared content is loaded, validated and identified by construction, through one load, into the content block.

## Scope
In: the tasks of PLAN.md, one after another: 1 one-load, 2 asset-packs, 3 content-block, 4 content-cache, 5 content-fetch. The owner's calls of DESIGN.md are answered (2026-12-09): asset-source own-install, content-reach per-server.
Out: third-party content and asset packs, mod stacks (moddable); fetching asset packs over the network (asset-source: own-install, the owner expecting a later feature to streamline it); a cryptographic content identity (content-reach: per-server needs none); the save, which slice 11 keys by the structural identity; dressing and doll posing on the server.

## Context & constraints
- On main since task 3: the content block holds the held content record (`capi/src/actors.rs#MorkContent`: the palette and its colours, worldgen, the habitus table, the identity, the client's resolved build block and crowd kind) and the kinds, judged against `client.json`'s `content_block_budget_kib`; the client reads it through `mork_core_content`, and `MorkConfig` and `MorkSettings` carry no peer-shared content. Since task 4 the C client seeds the content cache from its own `--content` folder and loads its block from the cache's entry before it connects (`client/src/launch.c#host_load_content`, `core/src/content/cache.rs`), and the net task judges the announcement against the held identity.
- Shared files are the `SharedFile`s (`core/src/content/mod.rs`), the fields of `SharedContent`, loaded, validated and identified only through the one load, `SharedContent` (`core/src/content/shared.rs`, task 1); `MorkContentIdentity::of(&SharedContent)` and `MorkAnnouncement::of_this_build(&SharedContent)` take the one load. Local files are `LocalFile`s, each a field of a peer's load (`ServerLocal`, `ClientLocal`, `ClientUi` in `core/src/content/local.rs`); `tools/content`'s validate is `validate_folder`.
- Since task 5 the client fetches a server's content when its cache lacks the announced entry, verifies it through the one load and places it in the cache under that server (`core/src/net/client.rs#join`, `#fetch`); a server sends only the shared payload, never asset packs or local files, and a missing asset pack declines the join (own-install).
- Must stay true: the C client never parses content (PILLARS); a block is sized exactly and frozen when filled (D-VJ4AJBXXRDPTBKNA, D-PSG42SGCEEZ762OS); a server sends only data (D-KLDRXVXUNT5YLWRL); a join is admitted only after both ends judged the other (D-HH3NYQT5LVTDT3SP); one word for one thing (D-WBK5FRXWG7ZVCJJW: a join is declined, malformed input refused, a C API call returns an error).
- Validation: on GitHub Actions only (`ci.yml` on the branch); locally only targeted `cargo test`.

### Origin
Promoted from backlog: B-GE4IO7DBECSNTNTK Make shared content identified and checked by construction, not by remembering to feed it. Takes in B-H7WQF7SAJOMQ55JR Content block: the rest of the peer-shared content moves into it (its file deleted in the commit that opened this unit).

### Why
A peer that leaves a shared content file out of the identity joins a server whose content differs without either side saying so, and a cross-file rule that only the compiler checks is skipped by a peer loading a folder the compiler never saw. Both rested on lists kept by hand until task 1: a new shared file compiled without being identified, MorkAnnouncement::of_this_build (core/src/announcement.rs) fed each content by hand, and tools/content's validate listed every Content type by hand too. Now the compiler holds each file to one load (`Content::Kind`, `SharedFile` or `LocalFile`).

B-H7WQF7SAJOMQ55JR: D-VJ4AJBXXRDPTBKNA has everything loaded content becomes live in a content block the client lends, sized exactly and kept across connections. Done: the block, its footprint, load and release, holding the actor kinds (since b32adbf: mork_core_content_footprint, _content_load and _content_release in capi/src/ffi.rs; release an error while a session with actors is open). Left: the other peer-shared content still lives outside it, so the block does not yet hold what the decision says it does.

### Notes
- A file's `Content::Kind` (`LocalFile`; before task 1 the `Scope` trait) keeps local files out of the identities. Load every shared file through one function that also feeds the identities (task 1), and move pack names out of the structural identity once pack contents are hashed (task 2: asset packs are tuning, their names and archives' digests in the full digest only).
- Widened by the second overarching review of 2026-12-08 (part 3, P11): core owns one "load and check a whole folder" function that tools/content calls and each peer calls for the parts it reads. The cross-file rule that a kind's model pack is among the assets' packs lives only in tools/content/src/lib.rs (validate); it moves there. the_base_set_is_valid and every_base_habitus_fits_the_chunks_held_around_an_actor (core/src/content/mod.rs) repeat a subset of what content.sh enforces on every set and go with it.
- Owner, overarching-2 sheet (content-block = remainder-5c): this is the second half of the content block's remainder, with B-H7WQF7SAJOMQ55JR, both in slice 5c (shared-world PLAN.md). Slice 5b closed without it. The asset packs' sorted set (D-KXNRJ3JUHPPXMNEZ, asset-pack-list = sorted-5c) and hashing the packs' contents land with it: task 2 made `assets.json` a keyed map of each asset pack's name to its archive's digest, beside the manifest's, fed by `AssetsContent`'s `feed_tunable` only (core/src/content/assets.rs), and the content load holds the asset folder to it through the stamp (core/src/actors/stamp.rs).
- Overarching review 4 (H2): doll coverage is checked at three stages with three subsets: tools/content runs validate_against_actors only, tools/assets runs Manifest::kinds without dolls.json, and only Manifest::kind_files (client load) checks that a doll has a dolls.json entry and a mob none; RoleMap::validate runs three times. The fetch resolves through Manifest::kind_files, so doll coverage fails where model names do; validate runs once, at parse. The claim above that the model-pack rule lives only in tools/content/src/lib.rs is stale: Manifest::resolve (core/src/actors/manifest.rs) checks it too, with a different message.
- B-H7WQF7SAJOMQ55JR, owner, overarching-2 sheet (content-block = remainder-5c): the remainder is the other peer-shared content moving into the block, plus identity by construction (B-GE4IO7DBECSNTNTK), both in slice 5c (shared-world PLAN.md). Slice 5b closed with the block holding only the actor kinds. Say there whether a load leaves no net heap, which the records disagreed on.
- Checked against the code at the design (2026-12-09; DESIGN.md "The backlog's claims"): every claim holds but two. The two model-pack checks no longer differ in their message, and "validate runs once, at parse" is the review's remedy, not today's code. A load leaving no net heap is settled in DESIGN.md, part 1.

## Next
Every child is merged and closed (the last, content-fetch, at dd1e0d09): finalize the slice. Tick PLAN's design-review step, which the Log records done; write Evidence per criterion and the perf lines from the children's; settle each unchecked Harvest item (the content-cache and one-load decisions, the amendments, the shared-parse backlog against B-7LYG4K56XVKTE2EC and B-KYAXFY34D24I3S7G); then close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Design pass (Opus, 2026-12-09): DESIGN.md and PLAN.md written from the code at abdbdbc3; five tasks, six calls for the owner, five proposed amendments.
- Design review (Fable, 2026-12-09, against f61b9208): revise before the calls go out; six Musts, eleven Shoulds. Revision: all Musts and Shoulds taken; calls 5 and 6 decided in the design; four calls left, call 4 recommending a cache per server; eleven proposed amendments and the milestone plan's line.
- Task 2 (asset-packs, U-HHOROA5CM6S4EFSS), merged at 1fa212ef (CI 48343774286 green): criterion 5's sorted set, digests in the full identity only and the reorder test (`asset_packs_written_in_another_order_are_the_same_content`). Its perf line: L-VRQV35IK6FP2FM7N. Harvested: D-2SMYAVH65PNJUJ37's pack-names sentence (record fix), D-SVTMN53MHEW7BS6X's and D-KXNRJ3JUHPPXMNEZ's task-2 amendments, refs on D-6APLHSJFZUOZ2F3A and D-P47MGYQK4IQPVQZO, and the milestone PLAN 5c's hashing line.
- Task 3 (content-block, U-ZGREU4T22Z7YRPKG), merged at ff0f30bf (CI 48384502503 green on the merged code): criterion 2's block holds every peer-shared file's product and `MorkConfig` none of it; no net heap across footprint, fill and release (`server/tests/allocation.rs#a_content_footprint_fill_and_release_each_leave_no_net_heap`). A/B on the reference machine (`frame`, two interleaved runs a side, main 9e68bb34 against 2e2c8ecd): content block +4096 bytes, process block −256, no regression in load, frame or connect; `content-footprint` +4.3 ms, most likely the heap's first touch moved before the world opens (PLAN step 3's perf line; its reference-machine split is B-K5UQ3VNHAU7JN6KM). Harvested: the decline table (DESIGN part 3), D-VJ4AJBXXRDPTBKNA's and D-6APLHSJFZUOZ2F3A's task-3 amendments with the release contract, D-P47MGYQK4IQPVQZO's stale `MorkConfig::validate` caller, PILLARS' Errors exception for `decline`, and the `client.json` handoff to task 4 (PLAN step 4).
- Design review of the folded answers (pi, 2026-12-10; scratchpad `U-MXTSFWNDMKIC4E7Y-review-out.md`): revise first; four Musts, two Shoulds, one Nit, all found true against the code and taken: held content keeps its origin (M1), a temporary file per placing (M2), the bound under concurrency with bounded bookkeeping and reads (M3), screen text and log detail per new failure with tests reading the log, through task/decline-detail's mechanism (M4), the pre-Join and post-Welcome lifecycle (S1), a `content-seed` mark (S2), the connect borrow worded as it is (N1).
- Task 4 (content-cache, U-5WU43LBYFG2INPNX), merged at 694ac49c (CI 48464133393 green on the branch merged with main; pi review, two verifies): the cache, its bound and tidy, and the client's seed and load through it. Harvested: L-2U3N4EP6MKAXUOYD (overlapping placings and the bound), B-KYAXFY34D24I3S7G (count the parses at start); perf: seed 0.5 to 1.1 ms at start, footprint 15.8 to 17.5 ms against main's 40.9, load 10.6 to 11.0 against 12.2 (one run each on the reference machine).
- Task 5 (content-fetch, U-5JJYJFLI2AKXQB5K), merged at 98427bad (CI 48511617673 green; pi review and a second review): criterion 1's refetch and refusal scenarios (`server/tests/scenarios/cache.rs`) and criterion 6's missing-asset-pack case; the whole join bounded by `content_patience_ms` from the connection's arrival (D-KYR4DJWGXA6T6D4N, accepted with the owner's hello-patience: one-setting on drive-calls/2026-12-10-spawn-fetch), so B-NQ3YZEI32CKFWL4S was dropped as delivered; the task closed at dd1e0d09. Perf on the reference machine (deploy client-test, one sample each): connect-to-joined 55.5 ms for a join that fetched, 15.3 ms for the next from the cache; 5 213 bytes sent per fetch of 5 208 bytes of content; the server block grows by the payload plus `PAYLOAD_OWNER_BYTES`, byte for byte; of a fetched entry's three parses the footprint's 0.415 ms and the load's 0.309 ms, the net thread's verification inside the join's time (B-7LYG4K56XVKTE2EC).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: the content cache: the client keeps peer-shared content as one payload file per entry, keyed by its full digest and owned by the server that filled it or the install, seeded from its own folder, filled from the server it joins, and holding only what the one load verified; the content identity is a check between honest peers, not proof against a hostile one, and nothing may treat a digest as proof across origins until a cryptographic one replaces it (tasks 4 and 5; D-2SMYAVH65PNJUJ37's cache sentence reworded: world-data caches checked against the structural identity, the content cache keyed by the full digest)
- [ ] decision: peer-shared content is loaded, validated and identified only through the one load (`SharedContent`, one payload for folder, wire and cache); local files load one by one; the shared files' schema is a protocol source (task 1; refs on D-2SMYAVH65PNJUJ37, D-SVTMN53MHEW7BS6X and D-HH3NYQT5LVTDT3SP)
- [ ] decision: amendments of DESIGN.md's "Proposed amendments" to D-2SMYAVH65PNJUJ37, D-SVTMN53MHEW7BS6X, D-BRIC4XEFD4VCJ7SO, D-KRHM3ETE3FE6CWUA, D-KXNRJ3JUHPPXMNEZ, D-VJ4AJBXXRDPTBKNA, D-6APLHSJFZUOZ2F3A, D-HH3NYQT5LVTDT3SP, D-NQZOY45L24TQMRQ7 and D-WBK5FRXWG7ZVCJJW, each as its task lands; the milestone PLAN 5c's hashing line (into the full digest), and its title under asset-source's own-install; D-2SMYAVH65PNJUJ37's pack-names sentence as a record fix (asset packs are tuning)
- [x] (moot: owner took per-server) backlog: a cryptographic content identity, only if the owner takes content-reach's shared-checksum; under per-server none is needed
- [ ] backlog: footprint and load share one parse of a fetched entry, if task 5's measurement shows the three parses in join time
- [ ] perf: a line per child (PLAN.md), the last at task 5 (join time cached and fetched, bytes per fetch, server block growth)

## Log
- 2026-12-09 initialized
- 2026-12-09 B-H7WQF7SAJOMQ55JR folded in, its file deleted; design pass: DESIGN.md and PLAN.md
- 2026-12-09 merged main (keys-stop, readable-font and play-in-eyes closed there); revised after the Fable design review: one payload for wire and cache (placing task dropped), the cache task split in two, calls 5 and 6 decided, call 4 rewritten
- 2026-12-09 after the Fable review of the calls: calls 2 (asset packs count as tuning) and 3 (cache keyed by the full digest) decided in the design; asset-source and content-reach to the owner on drive-calls/2026-12-09-cache.ask.json; awaiting owner
- 2026-12-09 phase initialize → execute
- 2026-12-09 task 2 (asset-packs) merged and harvested; DESIGN.md parts 1 and 2 say what it built
- 2026-12-09 lead: the decline texts asset-packs merged with are the owner's call on drive-calls/2026-12-09-declines.ask.json; the answer lands as a lead commit to content/local/declines.libsonnet
- 2026-12-09 task 3 (content-block) merged (ff0f30bf, CI 48384502503) and harvested; next is task 4 (content-cache), which waits on the owner's content-reach answer (PLAN.md)
- 2026-12-09 owner (declines sheet): structural text 'defines its world differently', full text names asset packs; detail to the log (D-WKXBE4UQWRSC7MZS, B-UOVBSSBHBHYQDJST)
- 2026-12-09 owner (cache sheet, 2026-12-09): asset-source own-install (KISS for now; streamlining may come later), content-reach per-server; DESIGN.md's alternatives to be folded out and the design reviewed before task 4 starts; the cryptographic-identity backlog line is moot under per-server
- 2026-12-10 design: the owner's answers folded into DESIGN.md and PLAN.md (the unchosen options out; tasks 4 and 5 restated; claims checked against main at e7382431); the gate step ticked, the review of DESIGN.md next (lead, through pi)
- 2026-12-10 design revised for pi's review (M1-M4, S1, S2, N1); task 5 starts after task/decline-detail (U-AOFUG2QT6VNTECGN) merges and logs its failures through it; a verify of the revision next (lead, through pi)
- 2026-12-10 design reviewed by pi (review, two verifies); the last open point, crash-left partials, stated as the bound's one exception with its test; ready for task 4
- 2026-12-10 task 4 (content-cache) merged at 694ac49c and task 5 (content-fetch) at 98427bad, held for the owner's hello-patience; PLAN steps ticked (overarching review 28)
