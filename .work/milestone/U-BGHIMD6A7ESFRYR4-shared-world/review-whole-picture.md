# mork: whole-picture review (main at de41f4d, 2026-12-04)

Read: all 35 decisions, 15 learnings, 32 backlog items, PILLARS.md, AGENTS.md, every unit's STATE/PLAN/DESIGN, the
riff's synthesis, protocol write-up, answers and review-1's negative-space list, and the foundation code (capi/,
core/, server/, client/, scripts/, mise-tasks/, content/). Nothing was built or run.

Record ids are cut to eight characters (`D-CBCY4M2M`); they stay unique and greppable.

Where a finding leans on the in-flight world branch (`worktree-agent-a6f9bd1137d7e3e8e`, tip 1b8b7ef) it says
"world branch". That code is unmerged and may change; I looked only to avoid reporting as missing what is being
built.

Findings are ranked by consequence. F1 to F8 should be settled before slices 3 and 5 start.

---

## Findings

### F1. The memory-block lifecycle is described by four records that disagree, and slices 3, 4 and 5 each define part of it

- **Claim.** No single record says which blocks exist, who sizes each, from what, and when the freeze happens.
  Three slices are about to settle it separately.
- **Evidence.**
  - D-WAITJHUJ: the client "allocates one block, and hands it to init". The foundation does this: `capi/src/state.rs#footprint` is `size_of::<MorkCore>()`.
  - D-AHGQ7ATN: a second, per-session block, returned when the view shows Closed. The world branch adds `core/src/session.rs`.
  - D-PSG42SGC: "freeze after content loads", each pool "its estimate plus N%, clamped to a set share of total system memory". No code estimates or clamps; the world branch reads capacities straight from content (`resident_chunks`, `max_edited_chunks`).
  - B-ROC5CRF2: loaded content "has no block and no size", to be decided "before the world store is written". PLAN.md gives it to slice 5, but the store is being written in slice 4 now.
  - B-E4CTA5RA: slice 3 sizes the composer tables "from the content announcement, allocate in the client's session block". The announcement is slice 5, and slice 3 starts first.
  - review-1 finding 6 raised this ("one block at init" versus "size after content loads"). The records were never reconciled.
- **Why it matters.** Slices 3, 4 and 5 run two at a time. Composer tables, chunk slots and the content arena all land in the same block layout and the same footprint call. Whichever merges second reworks the first.
- **Fix.** One decision before slice 3 starts, replacing D-WAITJHUJ's "one block" sentence and closing B-ROC5CRF2:
  - the blocks (process, content, session) and the footprint call for each;
  - what each is sized from: host settings, the announcement, loaded content;
  - where the freeze is, per session on the client;
  - whether "estimate plus N%, clamped" is still the rule or declared capacities replace it.

### F2. The server has no memory or threading architecture; every such decision is written about the client

- **Claim.** Static allocation, the worker pattern and "arrival order never reaches the sim" are specified for the client's block and API thread. The server, where the sim lives, has nothing equivalent, and the foundation's server already departs from them.
- **Evidence.**
  - `server/src/server.rs#run_ticks`: the tick runs as a tokio task on the network runtime, sharing `threads: 2` with I/O, under a `Mutex<Vec<Ticker>>`.
  - `core/src/net/server.rs#Ticker::send` allocates a `Bytes` per client per tick.
  - D-PSG42SGC: "Tests assert zero allocations across steady-state ticks, using a counting allocator in the Rust core". The workspace has no counting allocator; only `spike/workers/core/src/alloc_track.rs` does.
  - D-CBCY4M2M: "the server's per-session block sized by content and frozen, its total stated at freeze". The server has neither a block nor a freeze.
  - D-2ALCNHCO settles the runtime for the client only. B-YXHSNPXZ treats the symptom (sending under the lock).
- **Why it matters.**
  - Slice 6 puts movement, collision and edits into this loop; slices 10 and 12 add light and perception.
  - A multi-millisecond sim step on a two-thread tokio runtime delays network I/O, and its timing depends on tokio's scheduler.
  - Horde's criteria (hundreds of actors, bandwidth per client) stand on it.
  - Retrofitting a frozen-pool sim under working gameplay is the expensive order.
- **Fix.** A decision before slice 6, with B-YXHSNPXZ folded in:
  - the sim on its own thread with a fixed tick;
  - fixed queues between it and the net runtime, as the client has;
  - inputs ordered at tick boundaries;
  - pools sized at start and frozen;
  - the counting-allocator test in the real workspace.

### F3. Most of D-CBCY4M2M's budgets have no instrument, and the first slice judged against them is next

- **Claim.** D-CBCY4M2M says each budget "is measured on rob1 by the foundation's instruments: GPU time stamps and the client's frame counters, the server's tick and bandwidth counters, resident memory at freeze, wall time from launch and from connect". The foundation has only the tick and bandwidth counters.
- **Evidence.** A grep of client/, core/, capi/, server/ and scripts/ finds no GPU timer query, no frame or per-system CPU timers, no RSS reader, no allocator counter, no launch or connect timestamps. `scripts/bench.sh` says "the budgets that would judge the numbers are not set yet", which is stale: they are set.
- **Budgets nothing will measure in time.**

  | Budget | Gap | First needed |
  |---|---|---|
  | GPU 14 ms p99 (terrain 7, actors 4, UI 1) | no GPU timer in the real client | slice 3: "draws composed humanoids within budget on rob1" |
  | Main thread 8 ms p99, no system over 3 ms | no per-system scopes | slices 3 and 6 |
  | Client 2 GiB resident | no reader | slices 4 and 6 |
  | Client 1 GiB GPU memory | not readable portably on radeonsi; unsure. The client must account its own pools | slices 6 and 7 |
  | Server total at freeze | no freeze (F2) | slice 6 |
  | Zero allocation after freeze | no counting allocator (F2) | slices 3 and 4 |
  | First frame in 3 s, playable in 5 s | no timestamps; "playable view" undefined before slice 6 | slice 6 |
  | Server tick 8 ms p99 "so the in-process server fits beside the client" | slice 13 runs rob1 as a client only, so the co-located case is never measured | slice 13 |
  | Whole frame (terrain, actors and UI together) | slice 7 measures terrain alone; the sum is first seen in slice 13 | slice 13 |

- **Related.** B-QOFKQFYN (percentiles read up to an eighth high, peak rate includes the handshake) and B-HCCBSYAH (reports name their render path) are preconditions for judging any slice and sit unscheduled.
- **Fix.** A task before slice 3 closes, `instruments`, that does B-QOFKQFYN and B-HCCBSYAH and adds:
  - a frame report with GPU timer queries, per-system CPU scopes, RSS and launch and connect marks;
  - the counting allocator;
  - one standing rob1 frame scenario that every slice from 6 on reports whole-frame numbers from.

  Correct D-CBCY4M2M's "foundation's instruments" sentence when it lands.

### F4. The interest volume (view distance) is decided nowhere, and it drives every budget

- **Claim.** No decision, plan or content value states how far a player sees or how big the interest volume is.
- **Evidence.**
  - D-PSG42SGC lists "chunk slots per interest volume" as a capacity without a number.
  - D-CBCY4M2M's terrain figure (6.4 ms for about 1.2M quads) comes from the spike's flight, which loaded up to 40k pages (B-32BZUWP7).
  - The world branch sets `resident_chunks: 512` in `content/client.json`: an 8-chunk cube, about 32 m to each side at half-metre blocks. That is roughly 80 times fewer chunks than the load the 7 ms terrain budget was drawn from.
  - It sits in client content, although one server must serve rob1 and a desktop at different distances.
- **Why it matters.** Session-block size, the 8 Mbit/s burst, the 5 s join, the 2 GiB and 1 GiB memory budgets, terrain's 7 ms and the server's chunk residency per player all scale with it. Slice 7 cannot say "terrain fits rob1" without a target.
- **Fix.** Owner call O1, recorded as an amendment to D-CBCY4M2M. Then a plan line: slice 4 or 6 treats it as a per-client setting the server caps, not content (see F5).

### F5. "Content" mixes four kinds of value, and slice 5 is about to hash it into an identity

- **Claim.** `content/` holds sim content, host configuration, player settings and, on the world branch, world data. Content identity is undefined over them.
- **Evidence.**
  - `content/server.json` holds `tick_hz` (sim), and `port`, `threads`, `idle_timeout_ms` (host).
  - `content/client.json` holds `window`, `net_threads` (player and host) and `visit` (test scaffolding).
  - The world branch adds `terrain_seed` and `secret_seed` to server.json. Seeds belong to one world, not to content.
  - D-FM5HROUS: nothing from the secret seed may reach a client. D-7RVPLTDD: content is what a server sends clients.
  - D-D6P6OYIF: a save is refused on a content-identity mismatch.
  - DESIGN.md says "content or config values" without drawing the line.
- **Why it matters (slices 5 and 11).**
  - If identity covers these files, two players with different window sizes mismatch.
  - Changing a port refuses a save.
  - The secret seed sits in a file the handshake announces.
- **Fix.** A decision in slice 5's initialize, with files moved to match:
  - content: identical on server and clients, hashed, announced;
  - host config: per machine, never hashed;
  - player settings;
  - world data: seeds and time, in the save.

### F6. Slice 5 is three slices, and slice 4 is fixing things slice 5 is meant to decide

- **Claim.** Slice 5 bundles five pieces of work and is planned "parallel with 4". Slice 4 is hardcoding the block palette that slice 5 owns.
- **Evidence.**
  - PLAN.md slice 5 holds: the handshake and skew refusal; the digest-keyed cache with refetch; the declarative pipeline (Jsonnet to JSON does not exist yet, content is hand-written JSON through `core/src/content.rs#Content`); the content block (B-ROC5CRF2); and all base content for the milestone.
  - World branch, `core/src/world/block.rs`: "Until loaded content names the blocks (slice 5), worldgen's own table is the world's palette", with ids as code constants and worldgen naming `STONE` and `BRICK` directly.
- **Undecided, and each forces rework if discovered late.**
  1. **Block id assignment.** Saved chunks and chunk hashes hold ids. If ids follow load order, a mod that adds a block shifts them. Options: ids from sorted namespaced names, or a name-to-id table per save.
  2. **How worldgen refers to blocks.** Code naming content entries breaks "a new entry needs no code edit". B-6K6IQMTB also says base content stays private, so code that names it cannot be tested in public CI. D-BRIC4XEF has the precedent: by role, never by content name.
  3. **Where Jsonnet runs.** A build tool that emits JSON, or jrsonnet linked into the core. It affects build time (D-LLHSP6UX), "changing a value needs no rebuild" (PILLARS) and what identity hashes. The riff's synthesis leans to untracked compiled JSON; no record says so.
  4. **What the handshake carries.** The criterion lists build id, protocol version, content identity and pack list. Worldgen version is missing, although D-D6P6OYIF puts it in the save identity and a mismatch fails every chunk hash. What a build id is, is nowhere: no code produces one. Whether a build-id mismatch refuses is unstated; review-1 proposed "exact same build".
  5. **Where a client gets a missing pack.** From the server, or only from the pinned release or the player's installed packs. review-1 asked for this ruling ("Mod asset distribution"); there is no record and no backlog item.
  6. **What a chunk-hash mismatch on untouched terrain does.** If the client quietly refetches the chunk whole, a cross-platform worldgen bug becomes a silent bandwidth cost, never a failure. It should be counted and loud.
- **Fix.** Split slice 5 into 5a (handshake and identity: the announcement, skew, refusal reasons), 5b (pipeline and base content, with decisions 1 to 3) and 5c (cache and pack fetch, with decision 5). Record 1, 2 and 4 before slice 4 merges its palette.

### F7. Version skew cannot be refused "with a message" over the foundation's protocol

- **Claim.** The protocol version travels only in ALPN, so a skewed peer looks like an unreachable server. There is no path for a reason from the server to the player.
- **Evidence.**
  - `core/src/protocol.rs`: "a peer of another version never gets as far as a frame: its connection attempt fails, and the client reports it as a connect failure" (`MorkFailure::Connect`).
  - Criterion 4: "a client refuses version skew with a message".
  - D-4SQBHPR4 keeps error detail in "a per-call buffer until a call after init needs more", and B-CIGVZOGU waits for "a call after init". Handshake refusals, and D-GB2UEMPM's "refuses, with a reason the UI can show", arrive asynchronously through the view, not as a call's result.
- **Why it matters.** Slice 5 reworks the foundation's connect path. Slices 9 and 11 (refused intents, save and certificate refusals) need the same mechanism.
- **Fix.** Decide in 5a:
  - version in Hello and Welcome with ALPN kept coarse, or the ALPN alert mapped to its own failure;
  - refusal reasons as codes in the view with text from content, or server-sent strings.

  Fold B-CIGVZOGU's last-error item into it.

### F8. The tick rate in content contradicts two decisions

- **Evidence.** `content/server.json` has `"tick_hz": 20`, since the first workspace commit (7aeb2de). D-X64KZJS6: "The sim runs at 30 Hz as the starting point". D-CBCY4M2M: "the 30 Hz sim", "Server tick, 33.3 ms at 30 Hz".
- **Why it matters.** Slice 4's bandwidth numbers, slice 8's feel judgement and the tick budget's share are all read against 30.
- **Fix.** Set content to 30, or amend both decisions with the reason. Either way before slice 4 records numbers.

### F9. Slice 6 is the largest slice and gates the first playable; two of its parts are planned to be rewritten by slices 7 and 8

- **Claim.** Slice 6 holds seven pieces of work, and its ordering builds two of them twice.
- **Evidence (PLAN.md slice 6).** It holds, at once:
  - terrain meshing and GPU paging;
  - the skylight summary;
  - the actor tables (D-JVZKFAZK);
  - actor replication;
  - input;
  - server movement and collision;
  - break and place, on a windowed client.
- **Rework planned in.**
  - **Meshing.** Slice 6 renders terrain; slice 7 moves "remeshing on workers" (B-H3LIQJDX). D-CBCY4M2M already says "meshing and streaming stay off the main thread", and slice 4 brings the worker pool and slots into the core. Meshing written on the main thread in 6 is rewritten in 7.
  - **Unloading.** It is in slice 7 (B-32BZUWP7), but with frozen slots a walking player needs slot reuse the first time they leave the initial volume, in slice 6. The spike got away with it because its pools grew.
  - **Movement.** Slice 6 simulates it "by the server, not yet predicted"; slice 8 predicts it on the client. Unless slice 6 writes it in the core as a tick-stepped function of state, input and chunks, slice 8 moves and rewrites it.
- **Fix.** Plan changes:
  - Split 6 into 6a (terrain drawn, meshed on workers, slots recycled by interest; client-only, can start when 4 merges), 6b (actors, input and server movement in the core; headless, scenario-tested) and 6c (dig and place; first playable).
  - Slice 7 keeps occlusion culling, far meshes and the GPU high-water budget only.
  - Correct B-O4KTBHGB: it says "measure real mesh sizes from slice 4's streamed world", but slice 4 is headless and makes no meshes.

### F10. The persistent world rests on a fixed pool of whole chunks, and durability is undecided

- **Claim.** "Slice 11 only serialises" assumes every edited chunk stays in memory for the world's life. The store's bound and crash safety have no record.
- **Evidence.**
  - PLAN.md slice 4: "Edits are stored as the save will hold them ... so slice 11 only serialises".
  - D-XKHGXTMK: "its size per chunk is measured when the store is written".
  - World branch: `max_edited_chunks: 1024`, `EditError::StoreFull`, "the edit is refused, never the pool grown".
  - D-T5XZ24HU: every actor breaks terrain, hordes included.
  - D-4SQBHPR4: the core aborts on panic.
  - review-1 asked for "Persistence engine and crash safety" before the first slice; there is no record and no backlog item.
  - D-ACRGUUGY mentions only "wall-clock time at shutdown".
- **Why it matters (slice 11, horde, survival-loop).**
  - A world that refuses edits after 1024 touched chunks is not the project's "persistent, editable world".
  - Paging edited chunks to disk makes the store a cache with I/O, which is more than serialising.
  - A panic aborts the server, so anything unsaved since the last write is lost. How much loss is acceptable is not stated.
- **Fix.** Owner call O5 on durability. Then a decision before slice 11: the engine (embedded store or files), dirty-chunk flush cadence, atomic writes, and the store as a bounded cache over it. PLAN.md slice 11 should stop saying "only serialises".

### F11. The column height summary is a replicated, persistent subject that no headless slice owns

- **Evidence.**
  - D-DN5S2O3I: a "versioned per-column height summary that only the authority edits and every replica applies".
  - D-X64KZJS6 lists light as derived and "never networked or saved". The summary is an input to light that is networked, and it must be saved or rebuilt from every edited chunk in a column.
  - PLAN.md first mentions it in slice 6 ("with the skylight summary"). Slice 4's criteria and the world branch have no column subject (no match in `core/src/world`, `protocol.rs`, `replica.rs`).
- **Why it matters.** It is a second versioned subject with its own gap and refetch path, edited by the same server call that edits a chunk. It is testable headless and under loss, like chunks. Left to slice 6 it lands inside the biggest slice and reopens slice 4's edit path. Slice 11 then meets it as an unplanned save item.
- **Fix.**
  - Plan: add it to slice 4's follow-up or to 6b as a headless criterion: replicas agree on summaries after edits above the interest volume, also under loss.
  - Record: amend D-X64KZJS6 so the summary is named as state, and add `read_if: you apply a block edit on the server` to D-DN5S2O3I.

### F12. Worldgen's cross-platform exactness and its version have no mechanism

- **Evidence.**
  - D-276Z5EFV: "no platform libm, no FMA contraction, enforced mechanically".
  - D-ZUBHZMHM: "Build, determinism and worldgen checks cover Linux and Windows from the start".
  - B-6XWLL7VQ covers only wall-clock time and unseeded RNG in the sim.
  - `.github/workflows/ci.yml`'s windows job only cross-builds, and the wine run is opt-in (`MORK_WINE=1`, `scripts/test.sh`).
  - D-D6P6OYIF makes "worldgen version" part of save identity. No code holds one (world branch: no match for a worldgen version). A hand-bumped constant is the drift PILLARS forbids.
- **Why it matters (slices 4 and 11).** The world branch's worldgen is integer-only by its own comment, which is good, but nothing stops the next edit from adding a float. A changed generator with an unchanged version loads old saves over new terrain.
- **Fix.** A backlog item for slice 4's finalize:
  - a golden test of chunk hashes for fixed seeds, which fails on any worldgen change and so forces the version bump in the same commit;
  - the same test run in the Windows wine job;
  - a clippy disallowed-types or disallowed-methods list for the worldgen module.

### F13. The UI host has no slice, three slices need a screen, and the language decision fans out to records nobody has listed

- **Evidence.**
  - Shared-world STATE: "the Janet UI host lands where a slice needs a screen". No slice in PLAN.md does it.
  - Needs: slice 5 (a skew "message"), slice 11 (trust on first use "asks the player", per the `core/src/net/tls.rs` header comment; a changed certificate "shown to the player", D-PGXHPDFU), slice 10 (the spawn kit, unsure).
  - The host is spike code only (`spike/ui`), with hardening owed (B-OTZWME4Z).
  - Its build needs C++ and, in the probe, cmake. D-25NNWIRH says "No CMake or Meson until a real need shows". The deploy task notes the "ImGui and Luau build is not on zig yet".
  - Language: luau-probe awaits the owner. If Luau is chosen, these still say Janet: D-7RVPLTDD (title, decision and the why "the owner works in it daily", which D-LA45IPBM already says "no longer holds"), moddable's third criterion, the project STATE scope ("Janet for UI"), shared-world's scope, and B-ILFRAXOY's premise.
- **Fix.**
  - Owner call O3 on where the host lands.
  - When the language is ruled, supersede D-7RVPLTDD as well as D-LA45IPBM and sweep the four unit documents in the same commit.
  - Backlog: build ImGui and the script VM through zig c++ for both targets, inside the check budget.

### F14. Slice 3's conformance fixtures conflict with the pillars, the suite budget and CI

- **Evidence.**
  - D-BRIC4XEF: fixtures are "generated by skelly-assets' own JavaScript, from a build the pipeline makes at the pinned release, and cross-checked against skelly's posedActor".
  - PILLARS: "Generated artifacts are never committed".
  - So every clean clone needs node, an npm install, a skelly-assets source build and a skelly checkout (B-3TZH7QIN), inside a 120 s suite (D-LLHSP6UX). The scripted clean-clone CI (D-SBD2YLMU) and later the public CI (B-6K6IQMTB) need the same.
  - `mise.toml` pins no node.
  - B-VT5VQWEW: skelly's posedActor "throws on skelly-assets v0.16.0's grouped clips", so the cross-check is already partly broken at the pin.
  - B-EOIMEYAW asks skelly-assets for "composer conformance fixtures". The owner owns skelly-assets.
- **Why it matters.** Slice 3's "conformance holds in CI" cannot be met as written without one of: a JS toolchain in the suite, committed generated files, or fixtures in the release.
- **Second gap.** The server composes too (D-RU4GBQ3T: hits, attachment sites). So the server binary, the scenario tests and the deploy bundle need the asset pack at run time. No plan line says so. B-MJXYMMPZ (use the verified bytes) is its precondition.
- **Fix.** Owner call O6. Then amend D-BRIC4XEF and L-FGWD3Z5V to the chosen source of fixtures.

### F15. Three milestones of content will be authored before the mechanism that lets a mod patch it

- **Evidence.**
  - Milestone order (project STATE): shared-world, horde, survival-loop, moddable.
  - PILLARS: "A mod states only what it changes; restating content ... is a defect in the mechanism". D-7RVPLTDD: "the core game is a mod".
  - Today's mechanism is one struct per whole file (`core/src/content.rs#Content`).
  - B-CSKQYWQY already records the defect for one test file and defers the overlay to moddable.
  - review-1's "Localisation keys" ("a retrofit means touching every entry") has no record or backlog item.
- **Why it matters.** Block palette, kinds, items, loot and crafting get schemas in slices 5 and 10 and in survival-loop. A schema built without stable namespaced ids, keyed maps for patchable lists, attribution and string ids is rewritten wholesale at moddable.
- **Fix.**
  - A decision in 5b on schema conventions: namespaced ids, no positional lists where a patch could target an entry, player-facing strings as ids, and the base game loaded through the stack loader as a stack of one.
  - Pull the minimal overlay (B-CSKQYWQY) into 5b, since the tests need it now.
  - Leave third-party packs and CEL in moddable.

### F16. Single-player is in no milestone, while process-global state accumulates against it

- **Evidence.**
  - D-GB2UEMPM and PILLARS: single-player is the same server in-process.
  - PLAN.md: "Not in this milestone ... nothing here blocks it later". No other milestone's criteria mention it.
  - Globals that already block it:
    - `capi/src/ffi.rs#LIVE`, one core per process;
    - the global panic hook and crash-log path;
    - the allocation phase "one global a second in-process core would overwrite" (B-LKVKKCLV);
    - a counting allocator that cannot tell the server's allocations from the client's (B-5PIZLSVG, B-HFQL4VYH).
  - D-25NNWIRH: one Rust staticlib per binary, so the server crate links into capi.
  - D-CBCY4M2M sizes the server's tick share by it.
- **Why it matters.** Every slice adds server code written as a standalone binary. The budget reserves for a mode that nothing builds or measures.
- **Fix.** Owner call O4. If in-process stays, name the milestone that builds it and add a criterion to slice 13: server and client together on rob1.

### F17. Prediction, movement and physics have no decision

- **Evidence.**
  - `dev-proc find "movement collision prediction"` matches nothing.
  - DESIGN.md: "Prediction scope ...: decided by a spike and measurement". No spike did; the owner moved prediction into shared-world.
  - Only fragments exist: D-X64KZJS6 (sequence numbers, rollback), D-ZCXI4AUT ("never predict" actors), D-NSOU4ADV (f32 offsets, "physics ... in chunk-local frames").
  - Rapier is cited as a reason for Rust (D-EXHBTKQY, "deterministic f64 rapier") and as an allocation exception (D-PSG42SGC), never chosen. f64 rapier sits badly with f32 chunk-local positions.
- **Why it matters (slices 6b, 8, 9).** The movement code is shared by server and client. Its form decides the client's fixed-tick loop, and rapier would add build time and allocation to the client's staticlib.
- **Fix.** A decision in 6b's initialize. My recommendation: a hand-written kinematic box against voxels in the core, stepped per tick from tick-stamped input, with render interpolation. Rapier stays out until bodies need it. State the reconciliation rule there too, so slice 8 only measures.

### F18. Slice 11 joins two unrelated things, and identity is later than it needs to be

- **Evidence.** PLAN.md slice 11 holds world save and restore, and also the keypair, trust on first use, the crypto provider (D-2ALCNHCO) and the character across reconnect. The foundation's server certificate is throwaway (`core/src/net/tls.rs`: "a stable server key rather than the throwaway one generated here"). Criterion 9 (reconnect) needs identity but not a restart.
- **Why it matters.** Until slice 11 a player is a connection, so slices 6 to 10 have no "same player came back". The riskiest part of 11 (F10) queues behind the least related part.
- **Fix.** Split into 11a identity (stable server key, client certificate, pin store, reconnect; can follow 6b) and 11b save and restore. 11a needs O3's answer for the prompt.

### F19. review-1's "backlog now" list was never backlogged, and the riff holding it is due for deletion

- **Evidence.**
  - `riff/review-1.md`, Lens 3, names items to decide or backlog: persistence engine and crash safety; mod asset distribution; localisation keys; death, respawn and bodies; server admin and ops; audio; brightness and gamma against "pitch black"; a licence deny list.
  - None is a decision or a backlog item.
  - Project STATE says the riff is "to be deleted once founding-spikes settles what it informs". Founding-spikes is closed, and the riff (about 140 KB) is still there.
  - D-XKHGXTMK's `refs` points into it (`riff/review-1.ask.json`), so deleting it breaks a record.
  - `DESIGN.md` "Risks & open questions" still lists as open: chunk size, the build tool, skylight, prediction scope "by a spike".
- **Fix.**
  - Backlog one item per unharvested line. Brightness matters for PvP fairness; audio and death belong to survival-loop.
  - Re-point D-XKHGXTMK's ref to the decision text, then delete the riff.
  - Rewrite DESIGN's risk list to what is still open (F1, F2, F4, F10, F17).

### F20. Stale claims inside accepted decisions (replace, not amend)

Each is small, but agents act on them, and PILLARS says "Replace superseded text".

- D-D6P6OYIF context: "edits are stored as diffs against it". D-XKHGXTMK was written to contradict this and left it standing.
- D-SFT73DWJ: the chunk size is "chosen by measurement on turd1; the owner leans 16³", and sky visibility "floods sideways". D-BRJGP6EV and D-DN5S2O3I settled both.
- D-PSG42SGC: "The reference machine's integrated GPU shares system RAM, so the client's budget comes from what turd1 measures". D-JVZKFAZK: "smooth on turd1". The reference is rob1 with a discrete GPU (D-RT4GMB2M).
- D-25NNWIRH: "System gcc is used only for ASan builds". `scripts/lint-c.sh` runs gcc `-fanalyzer` on every check, and D-4SQBHPR4 says so.
- D-25NNWIRH consequences hold open tasks with no backlog item: evaluate windows-gnullvm; keep a trivial link check for both targets. "Drop panic=abort" is done (`Cargo.toml`). D-WAITJHUJ's "Threads are budgeted in config" has no item either; `content/` holds two unrelated thread counts.
- Horde criterion 1 says "instanced GPU skinning". D-BRIC4XEF decided rigid bones from a palette texture.
- D-LA45IPBM and B-VCXUJSR7 quote Janet at 0.96/1.19 ms. The probe re-measured 0.608/1.09 ms, and B-VCXUJSR7's "1 ms target" is in no record.
- PILLARS: the check "runs before every commit and again in CI". There is no runner (D-SBD2YLMU).
- L-HIBYQSNT: "frame runs go headless wherever a hardware device exists". The owner's call (de41f4d) is that rob1 runs use its real display. The pending decision in deploy-rob1's Harvest must say vsync and compositor are off; L-HIBYQSNT measured 7.6 ms windowed against 1.29 ms headless for the same pass. Otherwise D-CBCY4M2M's GPU p99 is judged on desktop-inflated numbers.

**Fix.** One sweep commit on main.

### F21. Records whose `read_if` will not fire when needed

Checked with `dev-proc find` on the topics of slices 3 to 13.

| Record | Miss | Add |
|---|---|---|
| D-WAITJHUJ | `find "session block footprint"` does not return it, yet it holds "one block" and the footprint rule | "you size, lend or free a block" |
| D-DN5S2O3I | does not fire on a server block edit or on designing the chunk protocol (F11) | "you apply a block edit on the server"; "you add a replicated subject" |
| D-ACRGUUGY | holds a save requirement (wall-clock at shutdown) but fires only on clocks and long actions | "you write the save" |
| D-ZUBHZMHM | holds "worldgen checks cover Linux and Windows" but fires only on platform APIs | "you write a worldgen or determinism test" |
| D-JVZKFAZK | holds generational handles and fixed tables | "you replicate or save actors" |
| D-CLC25LSX | fires on "the headless EGL seam", which the real client does not have yet | "you unload a GL or EGL library" |
| PILLARS.md | has `read_if` front matter but is not a record, so `find "block palette content"` cannot route to the content pillar; only AGENTS.md's "read it before changing code" does | unsure whether dev-proc can index it; if not, drop the front matter so it does not look routed |

Also: nine records ref only `spike/` paths (D-AHGQ7ATN, D-BRIC4XEF, D-DN5S2O3I, D-ZS43UVPN, D-LA45IPBM, D-CLC25LSX and several learnings). Each slice that ports a spike should re-point them at finalize. See O7 for the spikes themselves.

### F22. Backlog items that duplicate, contradict or dangle

- B-ROC5CRF2's own deadline ("before the world store is written") contradicts PLAN.md placing it in slice 5 (F1).
- B-O4KTBHGB assumes slice 4 makes meshes (F9).
- B-H3LIQJDX "relates to B-PLICD25XCQC7W5OI", an id that no longer exists; the content is now D-AHGQ7ATN.
- B-32BZUWP7 holds two jobs with different owners: unloading (needed by slice 6) and occlusion and far meshes (slice 7). Split it.
- B-CIGVZOGU names "the actor slice" for entity handles; no slice has that name (6b under F9).
- B-OTZWME4Z, B-PS2BSVID and luau-probe's STATE name a host path (`/opt/coding/share/mork/drive-calls/...`) in repo files.
- B-5PIZLSVG, B-62X67LUU, B-HFQL4VYH and B-ROC5CRF2 have `TODO` for Notes; B-EOIMEYAW has `TODO` for Why.
- B-JYU2O6CF's conclusion is already used as a bound on the world branch (`MAX_WORKER_THREADS = 8`, citing it), although the item says the cause is "not yet shown".

---

## Owner calls

**O1. How far must a player see on rob1?** (F4)
- a. About 32 m each way (today's 512 chunks): cheap, and likely too close for outdoor dread.
- b. About 64 m horizontally, 32 m vertically.
- c. About 128 m horizontally, 48 m vertically, with far terrain coarsened.
- Recommendation: pick the number you want to play at, as a target in D-CBCY4M2M, and let slice 7 prove it or propose a change. I would start at (b) for rob1 with (c) as a per-client setting on stronger machines. Unsure of the costs until 6a measures.

**O2. How many players is a server sized for?** No record says; "two or more".
- Options: 2, 4, 8, 16.
- Recommendation: size pools and budgets for 8 and test with 2. It sets the server's chunk residency, the tick load and D-CBCY4M2M's "milestone's own load".

**O3. Where does the script UI host enter the real client?** (F13) This is separate from the pending language choice, which blocks it either way.
- a. Not in shared-world: messages and the trust prompt are plain C ImGui, and the host arrives with survival-loop's inventory.
- b. A small slice in wave C: the host and one screen (connect, refusal, trust prompt).
- Recommendation: (b), after 6c. D-7RVPLTDD says the base UI is a mod; (a) writes C screens that are thrown away and leaves the host's build and hardening risk to a later milestone.

**O4. Is single-player an in-process server or a child process, and when?** (F16)
- a. In-process (D-GB2UEMPM as written): one process; needs the globals undone, an allocator split and a thread budget.
- b. The client starts the server binary as a child on loopback: the same protocol path, crash isolation, and none of B-5PIZLSVG; costs process handling on Windows and a second process's memory.
- Recommendation: (b), recorded now as superseding that clause, built in survival-loop. If (a), add the rob1 co-located measurement to slice 13.

**O5. How much of a world may a server crash lose?** (F10)
- a. Everything since the last clean shutdown.
- b. The last N seconds (periodic flush of dirty chunks and characters, atomic writes).
- c. Nothing acknowledged (write before acknowledge).
- Recommendation: (b), with N around 10 to 30 s. (a) is wrong for a server that aborts on panic; (c) puts disk latency in the tick.

**O6. Where do the composer's conformance fixtures come from?** (F14)
- a. mork builds skelly-assets with node in its own pipeline, as the spike did.
- b. skelly-assets ships the fixtures in its release, verified by the pin's digest.
- c. mork commits generated fixtures behind a digest guard, as a stated exception to the pillar.
- Recommendation: (b), since you own skelly-assets and B-EOIMEYAW already asks for it. Drop the skelly posedActor cross-check, which is broken at v0.16.0. Use (a) only until the release has them.

**O7. When are the spikes deleted?** `spike/` is 428 tracked files that look like the real thing and break the pillars by design; agents copy what they find.
- a. Keep all as frozen reference, as now.
- b. Delete each when the slice that ports it closes; git keeps it.
- Recommendation: (b). `spike/stack` can go now.

**O8. Does content identity cover tunables?** (F5, F6)
- a. One digest over all content: any tweak refuses the save and the client's cache.
- b. A structural identity (palette names, worldgen inputs, schema) that saves and caches check, and a full digest that the handshake checks.
- Recommendation: (b). Survival-loop's playtests will tune loot and rates daily against a world you want to keep. D-D6P6OYIF allows (a) before 1.0, but it wipes more than worldgen changes do.

**O9. Are worldgen's shape numbers content or mechanism?** The world branch has them as named constants in code. PILLARS reads them as content.
- a. Content: mods reshape terrain; clients need them before generating; identity covers them.
- b. Mechanism, versioned as code, with only block choice by role coming from content; recorded as a stated exception.
- Recommendation: (b) until moddable, recorded, so reviewers stop arguing it per branch.

**O10. Is the first playable allowed to arrive in parts?** (F9)
- a. As planned: one slice 6, playable at its end.
- b. 6a, 6b and 6c: you see terrain on rob1 first, then walk it, then dig it.
- Recommendation: (b). You judge feel and visuals three times instead of once, and the budgets are met earlier.

---

## Holding up well

- **The C API contract.** D-4SQBHPR4, PILLARS and `capi/src/ffi.rs` agree to the line: refusals the compiler makes C read, a negative control in `scripts/lint-c.sh`, a thread-local owner flag, out-params only on success.
- **State is truth, events are hints** (D-X64KZJS6, D-XKHGXTMK). The world branch follows it: versioned whole chunks, an edit event carrying version and hash.
- **Test instruments from the first test.** The link conditioner, percentile histograms and per-connection traffic are real. Criterion 3's "100 ms and 2 % loss" is measurable today.
- **Zero drift in the foundation's code.** Bounds are named constants with reasons, content fails closed on unknown fields, and the one restated file has a test that it has not drifted.
- **The seed split, integer worldgen and position type** were settled before any code depended on them, and the world branch respects all three.
- **D-N7G7P7MV's perf line.** The backlog's perf items are specific and measured, with machines named.
- **Learnings.** Most are about checks that pass while guarding nothing (L-MVCDRJGC, L-YMAFKCET, L-RDP6KWSA, L-FGWD3Z5V, L-UVVRLFLX). They are worth more than their size.
- **The plan's shape.** Headless world before rendering, prediction after a server-simulated walk, the riskiest unknown spiked first. The findings above are about slice sizes and missing decisions, not about the order of ideas.
