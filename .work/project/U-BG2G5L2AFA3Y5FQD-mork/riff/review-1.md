# mork founding review 1

Reviewer: an independent agent, read-only, 2026-12-04. Scope: everything under `.work/` as of 94ccf0f.
Paths are relative to `.work/`, and decision records are named by the first part of their id.

## Top 10, ranked by cost if ignored

### 1. World persistence identity and worldgen versioning are undecided, and the slice criterion bricks worlds
- **What:** shared-world requires "a mismatched save is refused" (`milestone/…shared-world/STATE.md`
  criterion 5). D-276 ties replay and digest validity to the build. No record says what goes into a *world's*
  identity. Untouched terrain is "seed, regenerated" (D-X64, D-276), so **any worldgen change, whether in code or
  in content values, silently rewrites every untouched chunk of every existing world.** Edited chunks stored
  "as a difference from the generated terrain" (D-X64 Consequences says so for the wire, and leaves storage
  ambiguous) are then diffs against the wrong base, which corrupts them.
- **Why it matters:** mork exists for long-lived shared worlds. If identity is the build hash, every update
  refuses every world. If it is too loose, worlds corrupt quietly. Retrofitting either after the first saved
  world means a format break.
- **Action: decide now (a short record before shared-world).**
  - World identity = save-format version + worldgen version + evaluated-content identity of the
    worldgen-affecting packs. Never the build hash.
  - Store edited chunks whole on disk; the diff stays a wire encoding only.
  - A worldgen change either bumps the worldgen version (an old world keeps its generator, or is refused with
    a reason) or materialises the loaded region.
  - Record the harvest's leaning (`riff/harvest.md` §"Migration policy": "no compat yet, but a schema
    version and a refusal message on every record from day one"). It was never promoted into a decision.

### 2. Skylight height map depends on edits the client never receives
- **What:** D-SFT says skylight uses a per-column height map. Its "generated part comes from the seed, and
  edits update it." D-X64 says derived data is never networked, and the client gets edits only for chunks in
  its 3D interest volume. A roof built, or a mountain-top dug away, 40 chunks above the player's interest
  volume changes the light below it, and the client cannot know.
- **Why it matters:** this is the exact Cubic Chunks failure the spike exists to avoid, and it leaks into the
  protocol shape. It also hurts the darkness pillar: the client shows light the server's perception (#8)
  does not have, or the reverse.
- **Action: spike plus a protocol decision.** Make the column height map (or a column "sky-occluder summary")
  a replicated subject in its own right: versioned, tiny, and sent for every column in a wide 2D radius. Or
  rule that the interest volume always includes everything above to the height-map top. Add this case to
  founding-spikes criterion 3. Also name the case where the topmost opaque voxel cannot be computed cheaply
  from the seed: worldgen with overhangs, floating islands or buildings needs a "column top" function as part
  of the worldgen contract.

### 3. No player identity, auth or character persistence
- **What:** none of the 11 records says who a player is. The synthesis said "Split world from character"
  (`riff/synthesis.md` "Saves"), and the harvest said "a server has many characters per world"
  (`harvest.md` §Saves). Neither became a record or a criterion. QUIC needs TLS, so self-hosted servers need a
  certificate story too.
- **Why it matters:** the world save's character records are keyed by identity. Choosing the key after
  worlds exist means migrating every save. Server trust (TOFU, fingerprints) touches the handshake that
  spike 1 is about to build.
- **Action: decide now, cheaply.** A client-generated keypair is the identity. The server keys characters by
  its public key, and the server certificate is trusted on first use and pinned. Accounts and services stay
  Out, as STATE says. Add to shared-world: "a character persists across a reconnect, keyed by player
  identity".

### 4. The trust model is asserted, not decided: no PvP/co-op ruling, and the seed leaks the world
- **What:** D-GB2U says a server "resists cheating without extra work". But:
  - clients regenerate terrain from the **seed** (D-276, D-X64), so a modified client sees every untouched
    cave, sealed room and building interior, and every loot spot if loot is seeded in worldgen. Skelly
    deliberately used "column-granular reveal so sealed rooms never leak" (`harvest.md` row "Concrete scale").
    Seed streaming undoes that.
  - interest is by distance, so actors behind walls stream (wallhack);
  - hits on body parts (D-RU4) on a 30 Hz server, with clients rendering interpolated actors in the past,
    need **lag compensation** (server rewind), which no record mentions;
  - "everything breakable" (D-IIQJ) plus multiplayer means griefing, with no ruling on PvP, friendly fire,
    claims or permissions.
- **Why it matters:** PvP versus co-op-only is a game-identity call that decides lag compensation, the
  interest culling depth, the griefing tools and how much secrecy the seed needs. The seed split is very
  cheap now and impossible after worldgen places loot.
- **Action: owner ruling now.**
  - Pick co-op-only, PvP-optional or PvP.
  - Split the seed: a *terrain* seed the client gets, and a server-secret seed for loot, spawns and
    container contents. Loot never comes out of client-visible worldgen.
  - Record "trusted friends" or "public servers" as the target, and with it whether griefing tools are in
    scope.
  - Soften the D-GB2U "without extra work" sentence.

### 5. "Time never pauses" contradicts single-player as an in-process server
- **What:** D-SHEK says there is no pause, ever. D-IIQJ says hordes keep moving on an empty server. D-GB2U says
  single-player is the server inside the client process, so when the player quits, the world stops. On a
  dedicated server, an empty world also burns CPU forever.
- **Why it matters:** "the world moves on" is a pillar, and the answer shapes the catch-up model (abstract
  simulation of elapsed wall time on load?), the save format (wall-clock timestamp in identity) and the
  server's idle cost.
- **Action: owner ruling now.** Choose one: (a) offline time catches up on load through the abstract tier,
  bounded; (b) single-player pauses when closed and only multiplayer runs on; (c) dedicated servers run
  always and single-player freezes. Amend D-SHEK with the choice.

### 6. Memory phases conflict: "one block at init" versus "size after content loads"
- **What:** D-WAITJ says the client asks the core for its footprint, allocates one block, and hands it to
  init. D-PSG says pools are sized *after* content loads. In multiplayer the content comes **from the
  server** (D-ZWU: the server sends JSON+CEL), so networking (quinn allocates internally) must run before the
  footprint is knowable. Joining a second server with another mod stack means a different footprint.
- **Why it matters:** this is the first API the C client writes against. Getting the lifecycle wrong breaks
  the cbindgen surface.
- **Action: fix the text, and decide in spike 1.** Name the phases explicitly in D-WAITJ: process init (a
  fixed block: transport, UI heap), then session init per server (a footprint from the announced content
  identity and capacities, a second block), then freeze, then session teardown. Add a criterion to spike 1:
  connect, receive a content stub, size, freeze, disconnect, rejoin with different capacities.

### 7. The milestone order puts things the first slice needs into later milestones
- **What:**
  - *Prediction scope* is a horde criterion (milestone 3), but shared-world (milestone 2) already requires
    "predicted actions" and own-movement feel. Movement prediction against voxel collision is not optional
    at any real latency.
  - *Content identity handshake* ("the server announces its pack list and content identity") is a moddable
    criterion (milestone 5). But shared-world loads content (the glowstick), D-X64 compares cache versions
    "within one evaluated-content identity", and #1 needs it.
  - *The composer* plus its conformance fixtures is needed for shared-world's zombie, and it depends on
    B-EOIM (the upstream fixture ask), which is backlog with no unit.
- **Action: fix the milestones.** Move "own-movement prediction plus block prediction, measured under 100 ms
  and 2 % loss" into shared-world, and leave only the *scope widening* (held items, actors) in horde. Move
  the handshake into shared-world. Make B-EOIM's fixture item a prerequisite of shared-world, or generate the
  fixtures in mork from skelly-assets' JS as a build step.

### 8. Sim light versus render light: the darkness pillar has two sources of truth
- **What:** shared-world wants a light-aware zombie. Founding-spikes measures cascaded sun shadows and a
  shadow-casting flashlight, which are GPU techniques the server cannot run. The server's perception
  therefore uses some voxel or analytic light model, and the client draws another.
- **Why it matters:** a player who sees themself in shadow and still gets spotted (or the reverse) breaks
  dread, the core pillar. Retrofitting a sim light model after content tunes perception means re-tuning
  everything.
- **Action: decide in the lighting spike.** Perception reads a *sim light* in the core: voxel block and sky
  light plus analytic cones with voxel ray occlusion. Rendering must never show darker than the sim light
  says. Record this in the lighting decision the spike produces, and add a D-SFT `read_if` "you add sim logic
  that reads light".

### 9. Coordinates, world bounds and float precision are unstated
- **What:** the sim allows floats (D-276), D-EXHB cites "f64 rapier", and positions travel "quantised
  relative to the chunk" (`riff/protocol.md`). Nothing fixes the sim position type (f32 or f64, or chunk i32
  plus a local f32), whether the world is bounded horizontally or vertically, or that rendering is
  camera-relative.
- **Why it matters:** the representation spreads into every system, the C API, the save and the wire. f32
  world positions lose millimetres at about 10 km, which shows as jitter and seams.
- **Action: decide now** (one paragraph, which can go into D-SFT or its own record): integer chunk coordinates
  plus local offsets in core types and on the wire, camera-relative rendering, and explicit world bounds with
  a reason.

### 10. No networked-play test infrastructure or server observability planned
- **What:** shared-world says "headless scenario tests against the server". There is nothing for latency,
  loss or reorder simulation, no headless *bot clients*, no per-system tick-time telemetry, no bandwidth per
  client, and no crash capture (D-WAITJ: the core "aborts loudly", but abort to where, on a player's Windows
  machine?).
- **Why it matters:** the horde criteria ("bandwidth within a measured budget", "prediction decided from
  measurements") are unmeasurable without these, and a link conditioner added late misses the class of
  bugs that are designed in.
- **Action: decide before shared-world, and add the build to B-2J45.** Put a link conditioner inside the
  core's transport (always compiled; on in tests and debug). A pure-Rust headless client drives bots. The
  server exports tick-time and bandwidth counters from day one, and the client writes a crash log or
  minidump next to its config. Add a shared-world criterion: "two clients play under 150 ms RTT and 2 % loss
  without ghost blocks".

## Quick text fixes (cheap and certain)
- **Luau is still named** in `project/…/STATE.md` Scope ("Luau for UI mods only") and in
  `milestone/…moddable/STATE.md` criterion 3 ("A Luau UI mod"). D-ZWU chose Janet. Agents will read these.
- **"Block of nine"** in D-IIQJ is skelly's 2D 3×3 column concept, but mork's interest is a 3D volume (D-SFT).
  Define the abstract-tier boundary in 3D, or say it is still columnar and why.
- **DESIGN.md "Three binaries, one core":** only client and server are named anywhere. Name the third (tools?
  a headless client?) or say "two".
- **DESIGN.md Risks**, last bullet: "Next riff topics: actor representation … shared-core API" is already
  decided (D-IIQJ, D-WAITJ). Delete it.
- **Founding-spikes STATE has two `## Harvest` headings.** Merge them.
- **Night "moonlit blue in good weather"** (shared-world criterion 4) implies a weather system that no scope
  holds. Drop "in good weather" or put weather in a scope.
- **The Janet ruling has no answer record.** `founding.answers.jsonl` says "Lua(u)". The switch to Janet is
  only in the founding-spikes Log and the D-ZWU Why. Add the owner's ruling to the Log with a date so it can
  be traced.

## Lens 1: correctness and consistency (beyond the top 10)
- **D-276, the digest across refactors with floats:** a refactor that reorders float arithmetic in the source
  changes the digest even when behaviour is equivalent. Say that the digest compares *behaviour* and that
  float reordering counts as a behaviour change, or the refactor tool will be distrusted.
- **D-276, parallelism:** D-WAITJ gives the core a worker pool. Per-build determinism also needs
  "parallel systems merge in a fixed order" and "replay = snapshot + the recorded input journal" (network
  arrival order is not deterministic). Add both as consequences.
- **D-276 and D-X64, the hash mismatch path:** the client checks worldgen against the server's hash on every
  chunk load, but nothing says what a mismatch does. It must fall back to fetching the full chunk and report
  the event. Otherwise a single libm or compiler slip bricks a platform.
- **D-276, prediction across targets:** the client's prediction build (Windows, MSVC or MinGW) is not the
  server's build (Linux). Per-build determinism does not hold across them, so small corrections are normal.
  Say so, so nobody "fixes" the corrections by demanding cross-platform sim determinism.
- **D-EXHB, rapier:** its role is undefined. Voxel movement and collision are custom in the core. If rapier is
  only for ragdolls and props, say so. Also, per-build determinism does not need rapier's
  `enhanced-determinism`, while its `parallel` and `simd` features endanger even per-build determinism.
- **D-ZWU, the Janet frame cost:** "about 1 ms GC at 4 MiB, per mod, at the end of each frame" scales with the
  number of mods. Budget *total* UI-script time per frame on turd1 (the probe ran on a desktop
  i7-11700KF, per `janet-embed.md`). Is the *base* game's UI also Janet (the core game is a mod)? If so, Janet
  sits on every frame's hot path. Rule on it in the spike.
- **D-PSG, the allocation test:** a global counting allocator cannot tell quinn's allowed allocations from the
  core's own. It needs per-thread or per-scope tagging. Without it, the "zero allocations per tick" test is
  either impossible or vacuous.
- **D-SHEK, two clocks:** "content rates are written in game time" must not reach physical rates (walk speed,
  projectile speed, zombie shamble), which stay in sim seconds. State the two typed clocks (skelly had three)
  and make GameTimeFactor part of the world identity, since changing it mid-world rescales every timer.
- **Unobservable criteria:**
  - project: "playable smoothly";
  - horde: "hundreds of actors", "a stated tolerance";
  - survival-loop: "the slice's playtest question", which is never stated.
  Give numbers: for example, p99 frame time ≤ 16.7 ms at 1080p on turd1 with 300 composed actors in view, and
  ≤ X KB/s per client.

## Lens 2: maintainability of the records
- **D-IIQJ bundles six decisions that will change independently:**
  - actor storage (plain data in tables, generational handles);
  - activity tiers;
  - three-layer navigation;
  - everything breakable (a game-design and griefing ruling);
  - dumb enemies;
  - "hordes move on an empty server", which belongs with D-SHEK and #5.
  Split it into at least: actor storage and tiers / navigation / breakability. Its 94ccf0f amendment already
  shows the churn.
- **How and what that will drift (the dev-proc rule is why plus code cues):**
  - D-ZWU Consequences is the embedding recipe step by step, with a version (`v1.43.1+`) and a heap size
    (4 MiB). It belongs in the code and its tests. Keep the trust rule and the fact that the probe exists.
  - D-X64: "The sim runs at 30 Hz as the starting point" is a config value. Remove it, or say the rate is
    config and why 30 is the floor.
  - D-SFT: "16³ or 32³ … the owner leans 16³" is a pending choice with a lean. It goes stale the day the spike
    ends. Leave the measurement to the spike's record, and keep the "why cubic" here. The skylight *algorithm*
    in its Consequences also pre-empts the spike that is supposed to choose it. Mark it as the candidate.
  - "Half-metre blocks" is buried in D-SFT, yet it is its own durable decision with a skelly measurement
    behind it (`harvest.md` row "Concrete scale": quarter-metre was rejected). Give it a line of why, or its
    own record.
- **Spike-dependent records are `accepted`:** D-EXHB says founding-spikes criterion 1 will record "the
  findings as a decision", while D-EXHB is already accepted. Either mark the spike-gated parts `proposed`, or
  say the spike can only supersede.
- **Missing `read_if` triggers:**
  - D-X64: "you change a save format or what is persisted" (only "persistence" is there);
  - D-276: "you change worldgen content values";
  - D-GB2U: "you decide what a client may know (secrecy, interest culling)";
  - D-SHEK: "you add a physical speed or rate", so the two clocks are not confused.
- **Ownership:** every unit is owned by BR and claude. That is fine. But the upstream asks to skelly-assets
  (B-EOIM) are the owner's other repo, and composer fixtures gate shared-world. Give B-EOIM a dependency
  marker or a unit.

## Lens 3: negative space, prioritised by retrofit cost
**Decide before the first slice** (beyond the top 10):
1. **Client/server version skew:** for now, a hard rule that client and server must be the exact same build,
   checked at handshake with build id + protocol version + content identity, and refused with a message.
   Cheap. Later relaxation is a deliberate decision. Without it, skew bugs look like desyncs.
2. **Mod asset distribution:** servers send JSON+CEL, but a mod that adds a model or sound needs assets the
   client lacks. Rule on "mods may only reference assets from the pinned skelly-assets release (plus
   client-installed packs), announced by hash in the handshake", or define a fetch.
3. **Persistence engine and crash safety:** a 24/7 server needs atomic, crash-safe writes and backups. The
   harvest leaned to an embedded store (SQLite, LMDB or redb, `harvest.md` Q11). Nothing records it.
4. **Platforms:** only "cross-builds for Windows" appears. Name the targets (Linux, Windows; macOS? Steam
   Deck, which implies gamepad and UI navigation). This drives sokol backends, the MSVC versus GNU ABI for the
   Rust staticlib with C++ ImGui, and input design.
5. **Localisation keys:** if content holds player-facing strings, make them ids from the first content entry.
   A retrofit means touching every entry.

**Decide by their milestone, and backlog now:**
- **Death, respawn and bodies** (deadvox "bodies"): permadeath versus respawn, and a character's body as world
  state. Survival-loop, but it touches the character record from #3.
- **Server admin and ops:** config file, allowlist and bans, admin intents, graceful save on shutdown,
  backups. Before any public test.
- **Audio:** sokol_audio is a raw stream, so a mixer, a decoder (Ogg from skelly-assets) and occlusion are
  needed. Sound events are sim (hearing), playback is client. Low retrofit cost.
- **Input, accessibility and brightness:** "pitch black" versus gamma sliders and monitor brightness. Decide
  whether exposure is locked. In PvP that is fairness.
- **Licences:** all named deps are permissive (sokol zlib, ImGui MIT, Janet MIT, quinn and rapier
  MIT/Apache, jrsonnet MIT). Record a deny list in CI (cargo-deny). If outside contributions are ever taken,
  relicensing needs a CLA or DCO decision first.
- **The skelly-assets risk** is low (the same owner), but the composer fixtures need a JS runtime in the
  toolchain. Pin it with mise.
- **Process:** all 11 records were accepted the day the riff happened, with no review gate. This review is the
  first. Add "an Opus review of every new decision record" to the agent rules in B-2J45.

## Lens 4: the spike plan
**Right:** the stack seam (spike 1) and chunk size with skylight (spikes 2 and 3) are the correct first
spikes: they are expensive to change and need turd1 numbers.

**Riskiest unknowns not covered:**
1. **Bit-exact worldgen across Linux and Windows.** D-276 makes streaming depend on it, and it is cheap to test
   in spike 1: hash N generated chunks on both builds, in CI. Add it to criterion 1.
2. **Actor render scale on Iris Xe.** `riff/protocol.md` itself says "the bottleneck … is the client: posing
   and drawing hundreds of skinned actors". This is first measured in horde (milestone 3), after the boundary
   (pose-palette views per pump) and the composer port are frozen. Add a small spike: 300 instanced actors
   with CPU-composed palettes from the core, drawn on turd1, giving frame time and core compose time.
3. **The height-map replication case** from #2. Make it part of the skylight spike, with an edit above the
   interest volume.
4. **The memory-phase lifecycle** from #6, inside spike 1.

**What I'd cut or defer:**
- **Cascaded sun shadows** in criterion 3: render-only, and it does not change the chunk or light data model.
  With voxel skylight already giving sky occlusion, CSM may never be needed on Iris Xe. Keep the
  shadow-casting flashlight, which is core to dread and to #8.
- **The Janet inventory spike** is lowest priority. Its trust questions are answered (`janet-embed.md`), UI
  mods are milestone 5, and the client is a leaf. Run it last, unless the owner rules that the base UI is
  Janet, in which case it is a frame-budget question and moves up.

## Good; do not churn
- **Authoritative server, with single-player in-process over the same protocol** (D-GB2U). It is the correct
  core, and its single-path argument is sound.
- **State is truth, events are hints, derived data is never saved** (D-X64). It is robust, bounded and
  well-argued with the NMS example. Only the height map (#2) needs an exception.
- **Per-build sim determinism with bit-exact integer worldgen** (D-276). It is the right cost and benefit under
  server authority, and separating build identity from behaviour digest fixes a real skelly lesson.
- **Servers never push code** (D-ZWU). It removes the hostile-code trust case instead of hardening against it.
  The Janet probe is unusually thorough.
- **The boundary rules in D-WAITJ:** no graphics in the core, no callbacks, abort on panic, the header not
  committed, and "a few dozen functions" as the leak alarm. They are crisp and enforceable.
- **Visible refusal on pool exhaustion** (D-PSG). It is good design and good UX.
- **The flow field per pursued player plus bounded bash edges** (D-IIQJ navigation layer): the right shape for
  hundreds of dumb pursuers.
- **The first slice as two clients, one server, break and place, one zombie, save and restore.** Keep it, and
  move into it the pieces #7 lists.
