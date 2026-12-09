---
phase: initialize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - Scenario tests cover refetch and refusal - a client whose cache lacks the announced content, or holds a copy that no longer loads as its key, fetches it from the server and joins; a client sent content that is not what the server announced declines with its reason and caches nothing
  - Every peer-shared file lives in the content block - the palette and its colours, worldgen, every kind's habitus and the kinds' models - and MorkConfig carries none of it; a content load through the C API leaves no net heap
  - One core function loads and validates a whole folder and makes the identities from what it loaded; tools/content, the server and the client call it for the parts they read, no hand list of Content types or of identity feeds is left, and a peer-shared type that is not identified or not in the one load does not compile or fails a test
  - Doll coverage is checked at one stage, by one function, and a role map is validated once
  - The asset packs are a sorted set keyed by name, each with its digest; the digests feed the identity (which one is call 2) and the names leave the structural one, and reordering the asset packs changes no identity (a test)
  - Where a missing asset pack comes from is the owner's call, recorded before task 5 starts, and a scenario test covers that case
---

# slice/cache

## Purpose
A client plays the content of the server it joins: it keeps that content in a cache keyed by digest, fetches it when it lacks it, and declines when what it got is not what was announced. Shared content is loaded, checked and identified by construction, through one load, into the content block.

## Scope
In: the tasks of PLAN.md, in order: 1 one-load, 2 asset-packs, 3 content-block, 4 placing, 5 cache. The owner's calls of DESIGN.md come first; task 5 waits on calls 1, 3 and 4.
Out: third-party content and asset packs, mod stacks (moddable); fetching asset packs over the network unless the owner calls for it; a cryptographic content identity (call 4); the save, which slice 11 keys by the structural identity; dressing and doll posing on the server.

## Context & constraints
- On main: the content block holds the actor kinds only (`capi/src/actors.rs#Actors::load_content`, `mork_core_content_footprint`, `_content_load`, `_content_release` in `capi/src/ffi.rs`). The palette, worldgen and the player's habitus reach the core through `MorkConfig` into the process block (`capi/src/state.rs#MorkConfig`), block colours through `MorkViewSettings`, and the client's content identity is `MorkConfig::local`, fixed at init.
- Peer-shared files are `blocks.json`, `worldgen.json`, `actors.json` and `assets.json` (`type Scope = PeerShared`); `MorkContentIdentity::of` takes the four by hand (`core/src/identity.rs`), `MorkAnnouncement::of_this_build` loads them by hand, and `tools/content/src/lib.rs#validate` lists every Content type by hand.
- The client never fetches content today: it reads both peers' files from its own `--content` folder, and a server of other content is declined (`core/src/net/client.rs#join`).
- Must stay true: the C client never parses content (PILLARS); a block is sized exactly and frozen when filled (D-VJ4AJBXXRDPTBKNA, D-PSG42SGCEEZ762OS); a server sends only data (D-KLDRXVXUNT5YLWRL); a join is admitted only after both ends judged the other (D-HH3NYQT5LVTDT3SP); one word for one thing (D-WBK5FRXWG7ZVCJJW: a join is declined, malformed input refused, a C API call returns an error).
- Validation: on GitHub Actions only (`ci.yml` on the branch); locally only targeted `cargo test`.

### Origin
Promoted from backlog: B-GE4IO7DBECSNTNTK Make shared content identified and checked by construction, not by remembering to feed it. Takes in B-H7WQF7SAJOMQ55JR Content block: the rest of the peer-shared content moves into it (its file deleted in the commit that opened this unit).

### Why
A peer that leaves a shared content file out of the identity joins a server whose content differs without either side saying so, and a cross-file rule that only the compiler checks is skipped by a peer loading a folder the compiler never saw. Both rest today on lists kept by hand: a new PeerShared file compiles without Identified, MorkAnnouncement::of_this_build (core/src/announcement.rs) feeds each content by hand, and tools/content's validate lists every Content type by hand too.

B-H7WQF7SAJOMQ55JR: D-VJ4AJBXXRDPTBKNA has everything loaded content becomes live in a content block the client lends, sized exactly and kept across connections. Done: the block, its footprint, load and release, holding the actor kinds (since b32adbf: mork_core_content_footprint, _content_load and _content_release in capi/src/ffi.rs; release an error while a session with actors is open). Left: the other peer-shared content still lives outside it, so the block does not yet hold what the decision says it does.

### Notes
- The handshake's Scope trait keeps local files out of the identities. Load every shared file through one function that also feeds the identities, and move pack names out of the structural identity once pack contents are hashed.
- Widened by the second overarching review of 2026-12-08 (part 3, P11): core owns one "load and check a whole folder" function that tools/content calls and each peer calls for the parts it reads. The cross-file rule that a kind's model pack is among the assets' packs lives only in tools/content/src/lib.rs (validate); it moves there. the_base_set_is_valid and every_base_habitus_fits_the_chunks_held_around_an_actor (core/src/content/mod.rs) repeat a subset of what content.sh enforces on every set and go with it.
- Owner, overarching-2 sheet (content-block = remainder-5c): this is the second half of the content block's remainder, with B-H7WQF7SAJOMQ55JR, both in slice 5c (shared-world PLAN.md). Slice 5b closed without it. The asset packs' sorted set (D-KXNRJ3JUHPPXMNEZ, asset-pack-list = sorted-5c) and hashing the packs' contents (core/src/content/assets.rs, AssetsContent's feed_structural) land with it.
- Overarching review 4 (H2): doll coverage is checked at three stages with three subsets: tools/content runs validate_against_actors only, tools/assets runs Manifest::kinds without dolls.json, and only Manifest::kind_files (client load) checks that a doll has a dolls.json entry and a mob none; RoleMap::validate runs three times. The fetch resolves through Manifest::kind_files, so doll coverage fails where model names do; validate runs once, at parse. The claim above that the model-pack rule lives only in tools/content/src/lib.rs is stale: Manifest::resolve (core/src/actors/manifest.rs) checks it too, with a different message.
- B-H7WQF7SAJOMQ55JR, owner, overarching-2 sheet (content-block = remainder-5c): the remainder is the other peer-shared content moving into the block, plus identity by construction (B-GE4IO7DBECSNTNTK), both in slice 5c (shared-world PLAN.md). Slice 5b closed with the block holding only the actor kinds. Say there whether a load leaves no net heap, which the records disagreed on.
- Checked against the code at the design (2026-12-09; DESIGN.md "The backlog's claims"): every claim holds but two. The two model-pack checks no longer differ in their message, and "validate runs once, at parse" is the review's remedy, not today's code. A load leaving no net heap is settled in DESIGN.md, part 1.

## Next
The owner answers the calls in DESIGN.md's "Calls for the owner"; then a review of DESIGN.md, and task 1 (one-load) starts. Tasks 1 to 4 need no call; task 5 waits on calls 1, 3 and 4, and task 2's identity feed on call 2.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Design pass (Opus, 2026-12-09): DESIGN.md and PLAN.md written from the code at abdbdbc3; five tasks, six calls for the owner, five proposed amendments.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: the content cache: the client keeps peer-shared content keyed by its full digest, fills it from the server it joins, and stores only what the one load verified (task 5; amends D-2SMYAVH65PNJUJ37's "the content cache is keyed by the structural identity")
- [ ] decision: peer-shared content is loaded, checked and identified only through the one load (`content::Shared`, `SharedContent`); local files load one by one (task 1; refs on D-2SMYAVH65PNJUJ37 and D-SVTMN53MHEW7BS6X)
- [ ] decision: amendments of DESIGN.md's "Proposed amendments" to D-VJ4AJBXXRDPTBKNA, D-KXNRJ3JUHPPXMNEZ, D-HH3NYQT5LVTDT3SP, D-6APLHSJFZUOZ2F3A and D-KRHM3ETE3FE6CWUA, each as its task lands
- [ ] backlog: a cryptographic content identity before a client joins servers it has not pinned, if the owner takes call 4's recommendation
- [ ] perf: open until task 5 (join time with and without a fetch, measured on the reference machine)

## Log
- 2026-12-09 initialized
- 2026-12-09 B-H7WQF7SAJOMQ55JR folded in, its file deleted; design pass: DESIGN.md and PLAN.md
