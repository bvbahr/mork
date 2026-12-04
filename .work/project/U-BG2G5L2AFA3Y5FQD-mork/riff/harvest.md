# mork: harvest from skelly/deadvox

Read: skelly `PILLARS.md`, `AGENTS.md`, `GLOSSARY.md`, `README.md`, `docs/PROCESS.md`, root ADRs 0004–0010,
deadvox ADRs 0001–0011, `PROJECT/DESIGN/EPIC/LESSONS/CHALLENGES`, topic docs, package shape, skelly-assets
README + built tree, and git history (7,853 non-merge + 3,512 merge commits, 2026-09-24 → 11-30, mostly
agent-built).

Size for scale: `engine/src` 104k lines TS, `presentation/src` 47k, `deadvox/src` 12k, **tests 152k**,
content ~430 Jsonnet sources (plus their committed JSON twins), `DESIGN.md` 4,365 lines.

The short version: skelly's **content/mod architecture and simulation discipline are its crown jewels** and
port almost unchanged. Its **network model (lockstep, no server)** and **all browser plumbing** go. Its
**process** is good but over-heavy in prose and in TS-specific enforcement tooling that a native toolchain
gives you for free.

---

## 1. Keep (transfers as-is)

| What | Where in skelly | Why it survives the move |
|---|---|---|
| **Content holds values, code holds mechanisms.** A new content id selecting an existing mechanism needs no code. Missing data is an error, never a silent fallback. Validation checks selections, not id whitelists. | `PILLARS.md` "Content forward compatibility"; `engine/src/core/content.ts` `buildRegistry`, `referenceIssues` | Doesn't depend on language. It's the thing that made deadvox moddable and agent-safe ("agents copy the in-code patterns they find"). |
| **The core game is a mod.** Products are content stacks (entry packs) on one framework. Tiers theme < product < scenario. First-party `skelly.*` ids get no privilege. | ADR 0004, ADR 0009 "Definitions and distribution", "Mod identity and tiers" | With a server this matters even more: the server's pack list *is* the game. |
| **Typed field patches addressed by content id → field path → keyed element.** Two operation classes (commuting add, override). Overrides need a declared dependency. Conflicts fail closed at load. `derive` with a depth cap. | ADR 0007 "Decision", "Conflicts" | This is the best-reasoned design in the repo. Port the rules verbatim. |
| **Restricted rule language (CEL inside a typed Jsonnet envelope).** Triggers come from engine events or timers. Rules never roll dice (random thunks). Rules return validated requests, never callbacks. Mod state is declared, bounded and namespaced. | ADR 0004 "Mod rules"; `core/ruleExpressions.ts`, `core/castRules.ts` | Pure, hashable rules that the engine schedules suit a server-authoritative sim perfectly. CEL has native implementations (cel-cpp, cel-rust). |
| **Actor-carried modifiers, applied once by the owner that resolves the effect.** | `PILLARS.md`; `core/modifiers.ts` `modified` | Pure mechanism. |
| **Simulation is plain data, kept apart from rendering.** Systems talk through events. Each system has its own seeded stream. Explicit system order, bounded steps. | `DESIGN.md` "Simulation architecture" | This *becomes* the server/client split. Skelly already did the hard conceptual part. |
| **Three typed clocks (Sim / Game / Real).** Content rates use Game time. Sim never sees Real time. | `DESIGN.md` "Clocks and units"; `core/time.ts`; `tools/time-lint.mjs` | Keep the model. Enforce it with newtypes instead of a custom lint. |
| **A save is an exact snapshot plus identity.** Identity = sim fingerprint, envelope schema, generator ids and *evaluated* content identity. Refuse on mismatch, keep the refused save as evidence. Projections are exhaustive, so every new field gets a save decision. | deadvox ADR 0002; `core/saveFormat.ts` `Envelope`, `decodeSave`; `core/actorState.ts` `projectSnapshot` | Applies unchanged to server world persistence. |
| **Unedited terrain = seed, an edited column is stored whole. Part state is lazy: save size grows with change, not with exploration.** Part seeds come from identity (world, assembly, slot), never from a shared stream. | `DESIGN.md` "Storage", "Edits persist"; deadvox ADR 0011 | Also the ideal **network** encoding (see §2). |
| **Curated map kits with exclusive cell ownership** (unclaimed / owned solid / owned air). A bounded, loud quota retry, no general grammars. Region and settlement layers are owned above chunks, so generation is order-independent. | ADR 0005; `CHALLENGES.md` §10 | Pure worldgen design. |
| **Activity tiers + the "block of nine" catch-up model.** Regions near a player tick fully. Unloaded regions inside the block catch up within a stated tolerance. Outside the block a coarse model is canonical. Tiers follow *position*, never load timing. | deadvox ADR 0008 "Around the player", "Catch-up", "Streaming"; `CHALLENGES.md` §4, §11 | Maps directly onto server interest management. The rule "the union of blocks for several players" was already written. |
| **Glossary separation: Entity / Actor / Player (control role) / Character / Agent (decider).** | `GLOSSARY.md` | Exactly the split a server needs: a client connection controls a Player role, which drives an Actor. |
| **Design pillars of the game itself**: dread not shocks, depth through data, grounded weird, the world moves on, realism without tedium. | `DESIGN.md` "Pillars" 2–5, 7 | Product identity. Pillar 1 (compressed time) needs rework, see §6. Pillar 6 (browser first) dies. |
| **Zero drift.** Code owns what and how, docs own why and when. Cue by path + symbol. Replace text, don't append. Obsolete ADRs are deleted. | `PILLARS.md` "Zero drift" | Already the owner's global rule. |
| **`read_if:` frontmatter on every doc.** | every skelly doc | Cheap, and very effective at routing agents. |
| **Testing doctrine.** Test properties, never drifting data (counts, seeded outputs, tuning, wording). No flakes: fix or quarantine with an issue, never retry or raise a timeout. A playtest bug becomes a failing scenario before its fix. | `AGENTS.md` "Tests"; `CHALLENGES.md` §14 | Language-independent and hard-won. |
| **Simulation digest:** hash a fixed run before and after a refactor to prove behaviour held. Pins nothing. | `docs/simulation-digest.md`; `tools/simulationDigest.ts` | Even more useful with a headless server binary. |
| **Bound every run.** A CI step bound is about twice its measured time. Split the work when it grows, don't raise the bound. | `docs/PROCESS.md` "Bound every run"; `docs/browser-ci.md` | Same. |
| **Dependency age / pin, upgrade only on demand** (physics especially: an upgrade changes results). | `AGENTS.md` "Dependency age"; deadvox ADR 0009 | Matters as much natively. |
| **Code-unit ordering, no locale collation in anything hashed or saved.** | `tools/lint/no-locale-order.grit`; `core/codeUnitOrder.ts` | Same trap exists in every language. |
| **Concrete scale and perf decisions**: half-metre blocks (quarter-metre measured and rejected), greedy meshing, homogeneous-chunk collapse, frustum but not occlusion culling, fog by horizontal distance, column-granular reveal so sealed rooms never leak. | `DESIGN.md` "Performance and scale"; `CHALLENGES.md` §1 | Measured findings, not browser artefacts. |

## 2. Adapt (good idea, rethink for native + server/client)

- **Determinism: from "lockstep requirement" to "replay, test and worldgen tool".** ADR 0008 forced
  bit-exact agreement across browsers *because* lockstep with no server was the multiplayer plan. That plan
  was never exercised (1 commit mentions lockstep or peers). The ADR admits "input timing, peer streams and
  the union of blocks may need rework when they first meet real peers". Under server authority:
  - **Simulation:** deterministic *per server build* (seeded streams, fixed tick, ordered systems, no
    wall-clock time). That buys replay, digest, save continuation and bug reproduction. You don't need
    cross-platform bit equality for the sim, because clients don't run it (only movement prediction).
  - **Worldgen:** *do* keep it cross-platform deterministic. Then clients regenerate unedited terrain from the
    seed and the server streams only edited columns. That is skelly's save encoding (`seed + whole
    changed columns`) reused as the wire protocol, which cuts bandwidth a lot for a large voxel world.
    Same rule as ADR 0008: own transcendental math (Rust: the `libm` crate, not `f64::sin`; ban the std ones
    with clippy `disallowed_methods`), no FMA contraction, no platform `libm`.
- **The sim fingerprint becomes the build identity.** `tools/simulationFingerprint.ts` hashes the TS import
  graph of simulation modules, because the browser had no other identity. Natively the sim is its own
  library, so the fingerprint is that library's build hash plus the content identity. The rule "cosmetic code
  stays outside sim identity" is then enforced by the dependency graph (`LESSONS.md` "Simulation identity").
- **The engine/presentation split becomes server/client.** Skelly built `tools/runtimeClosure.ts`, a no-DOM
  typecheck, a browser-name lint ban and a Vite resolution gate (`docs/runtime-closure-limits.md`) to stop
  the runtime reaching presentation. In Rust or C++ that is just "the `sim` crate doesn't depend on
  `render`". Shape: `sim` (headless, no IO) ← `server` (net + persistence) and `sim` ← `client` (render,
  audio, UI, prediction). `engine/src/core` vs `engine/src/game` is roughly `sim` vs `server-session`.
- **"Admission" becomes server validation of client commands.** Skelly already routes every player intent
  through owners that admit or refuse (`game/commandRouter.ts` `keyAdmitted`, `INTERFACE.md` "Action
  admission", `docs/world-key-admission.md`). In mork, clients send *intents*, and the server admits, commits
  and broadcasts results plus refusal reasons. Keep the refusal vocabulary, because the UI shows it.
- **Sound admission:** "commit seeded sound choice and hearing stimulus in the sim before playback"
  (`LESSONS.md` "Sound admission") becomes "the server emits noise events; clients play them". The
  separation already exists.
- **Time compression (deadvox pillar 1)** conflicts with a shared world. Skelly's implementation (pure
  function of sim input, bounded step, Sim-time ramp-down: `core/compression.ts`, `game/frameDriver.ts`)
  ports to a single-player local server. Multiplayer needs a ruling, see §6.
- **Catch-up horizon:** the block of nine per player is good. On a server with N players, cost is up to 9N
  regions. Budget admission and border hysteresis (ADR 0008 "Consequences") become server capacity planning.
  The "coarse model is canonical outside the block" rule lets a dedicated server keep a huge world cheap.
- **Saves become world persistence.** Keep the snapshot + identity + refusal rules. Replace "one compressed
  record, A/B OPFS slots, origin locks" with region-sharded storage (one file per region, or SQLite/LMDB) so a
  long-lived server world isn't rewritten whole. Keep "persist every future-affecting owner state with the
  change that introduces it". Character vs world: a server has many characters per world, and skelly's ADR
  0002 binds *one* character to a world. Split them.
- **Migration policy.** Skelly: no compatibility until v1.0 beta (#1023). That fits a hobby browser game. A
  server world lives longer. Adopt the same "no compat yet" stance, but give every persisted record a schema
  version and a refusal message from day one so migration can bolt on later.
- **Content compilation.** Jsonnet → JSON, compiled before every build, test and validate run, with the JSON
  twins *committed* beside the sources and a hand-built compile cache (`docs/jsonnet.md` "Compile cache").
  Natively: compile packs with jrsonnet or go-jsonnet into a canonical binary or JSON bundle at build time,
  don't track the twins, and let the build system own caching. Maps stay in Tiled (`.tmj`).
- **Content distribution to clients.** The browser bundled everything. With a server, the handshake is: the
  server announces the pack list, evaluated-content identity and asset release pin; the client verifies or
  fetches. The client needs the content for presentation and prediction, but it is never authoritative.
- **URL mods and hash state (ADR 0006)** become launch arguments: `--mods`, `--start-mod`. A dev console or
  debug overlay owns the hash-state role ("what the developer is poking, never in save identity"). Keep the
  four-homes model: launch config / mods / debug state / player options.
- **Look fixtures and browser stages** become *headless scenario runs against the server*, plus a small set
  of rendered captures from the native client. Rendering CI will still meet software rasterisers (lavapipe or
  SwiftShader). Keep the lessons on pixel-capture budgets and centroid interpolation
  (`LESSONS.md` "Shader interpolation", browser readiness).
- **Physics:** deadvox ADR 0009 built a custom Python pipeline to produce a deterministic f64 Rapier WASM. In
  Rust that's `rapier3d-f64` with the `enhanced-determinism` feature, a Cargo flag. Keep "one physics build for
  every consumer, pinned". Ragdolls and corpse motion are client-only presentation unless they affect the sim
  (skelly already says so).
- **The UI ideals** (text-dense, moddable, diegetic, refusal reasons visible: `INTERFACE.md`) survive. The
  lit-html/HTML/CSS implementation (ADR 0001) doesn't. See the UI question in §6.

## 3. Drop

**Browser/JS-only plumbing.** None of it has a reason to exist natively:
- OPFS save storage, origin locks, durable-storage prompts, `visibilitychange`/`pagehide` saves, bfcache
  handling (`LESSONS.md` "Save-storage deadlines", "Persistence requests"; ADR 0002 A/B records).
- Pointer-lock workarounds, synthetic locked cursor, wheel retargeting (`LESSONS.md` "Pointer-lock scrolling";
  `presentation/src/ui/menuPointer.ts`).
- Gesture-gated pointer capture ordering, transient activation (`LESSONS.md` "Browser readiness").
- Vite asset-glob plugins, dependency-scan gates, eager URL import narrowing (ADR 0010 "Staged admission",
  2nd half).
- The JS `Math.*` ban as a *custom* lint, the GritQL plugins, knip double runs, the lit template checker, the
  time lint, the runtime-closure walker. Replace them with the type system, the crate graph and clippy.
- GitHub Pages static hosting ("GitHub Pages cannot set response headers", ADR 0005).
- Worker juggling for terrain and meshing on a single JS main thread (`engine/docs/decisions/terrain-workers.md`;
  `PROJECT.md` "Known boundaries"). Native threads with a job system replace it.
- "Many zombies in a browser" ceilings (60 active / 300 background / 4 ms) as a design constraint
  (`CHALLENGES.md` §4). Keep tiers as an idea, but re-derive the numbers for a server.

**Things skelly's own history shows were mistakes, or got too heavy:**
- **Lockstep as the multiplayer plan.** It drove the "own everything, no server" engine decision (ADR 0005
  rejects Voxelize *because* lockstep doesn't need a server), but nothing ever ran it. It also scales badly
  with a living world: every peer simulates every player's block of nine.
- **One giant `DESIGN.md`.** At 4,365 lines it is the most-edited file in history (~1,140 edits across its
  two locations) and a merge-conflict magnet. Split design by system from day one.
- **God files**: `presentation/play.ts` (4,110 lines, the second-hottest file), `game/session.ts` (3,704),
  `core/inventory.ts` (3,919), `core/content.ts` (3,622), `core/schema.ts` (hot). Mork should keep session
  wiring thin and per-system modules small.
- **Committed compiled artefacts** (JSON twins of Jsonnet, and stamped maps up to 335k lines under
  `deadvox/mods`+`maps`): churn, regenerate commits ("Regenerate horde look starts …"), single-writer rules.
- **Work docs left in the product tree** (`SLICE-3.md`, `SLICE-5.md`, `SLICE-6.md` in `packages/deadvox/`)
  and live PR numbers inside ADRs (ADR 0002 names open PRs #1106/#1097/…). Both break skelly's own zero-drift
  rule. dev-proc's `.work/`-deleted-at-finalize fixes this structurally.
- **Product-specific "item drafts" in skelly-assets** (`models/catalogue/drafts/` = "Deadvox gameplay data").
  That is game content living in the asset repo. Keep gameplay data on the mork side.

## 4. Lessons and pain points to design out

1. **Browser CI flakiness dominated the infrastructure effort.** About 224 commits touch "browser" and about
   60 name Firefox or Chromium. There are flake-fix "Start:" units (pump-handling, OPFS continue reload,
   reading stage, scope zoom, melee build click), quarantines (#1721 OPFS reload), "disable flaky optic pixel
   contracts", and software-GL shader compiles taking tens of seconds (`LESSONS.md` "Browser readiness";
   `docs/browser-ci.md`). **Design out:** most gameplay proof should run against the headless sim or server
   with no renderer. Reserve rendered tests for render contracts.
2. **Readiness races.** Many lessons are "X does not certify readiness". **Design out:** one explicit
   lifecycle state machine for loading, world-ready and accepting-input, owned by one module, with tests
   that wait on its verdict. A server/client split makes this a protocol state.
3. **Tests outgrew code** (152k vs 104k lines), so sharding, a test-budget doc and per-suite reductions
   followed (`docs/test-budget.md`). Treat suite time as a budget from day one. Prefer fewer, sharper
   scenario and property tests. Keep full-registry admission out of unit tests.
4. **Content validation cost scales with content.** Route proofs, skyline admission and scenario
   certificates were repeatedly made cheaper (`LESSONS.md` "Scenario plans…", "Construction-route probes…";
   `test-budget.md`). **Design out:** validate per pack closure, once, at build, and cache by
   evaluated-content hash.
5. **Merge churn: 45% of commits are merges**, mostly "Merge origin/main into <branch>". That is parallel
   agent branches colliding on hot files. Split modules and docs finely enough that parallel units rarely
   touch the same file, and keep branches short.
6. **Lighting and shadows were a sink**: about 81 commits on sky, shadow and light fields, plus open risks
   #680 and #1261 (`CHALLENGES.md` §9, `GRAPHICS.md`). Skylight transport consistent with edits and streaming
   is hard. **Design out:** pick the lighting model early and decide which part is sim truth (light exposure
   for stealth) and which is client presentation. Skelly says "carried-light rendering and simulation
   exposure remain separate authorities". Keep that.
7. **Perf work on CPU hot paths**: sun exposure caches, furniture bounds, aperture lookup taking "a third of
   the main thread" (`engine/PROJECT.md` "Terrain clearance", "Sense caching"). Natively the constants
   shrink, but the same O(obstacles × furniture) traps remain. Keep the benches (`src/bench/*`) as a habit.
8. **Save identity churn.** "Bump the save schema for X" recurs. A fingerprint over source *files* changes
   on any refactor (`simulation-digest.md` explains why the digest had to be added on top). In mork: a build
   id for refusal, plus a behaviour digest for refactors. Never conflate them.
9. **Content-mechanism migration (#393, #1532)** to extract TS-owned tuning into content and engine from
   product took bounded sweeps over months. **Design out:** start with the content/mechanism split in place.
   Mork has no legacy, so it never needs that sweep.
10. **Vehicles on voxels stayed infeasible-ish** (`CHALLENGES.md` §8, `docs/vehicle-feasibility.md`,
    reverted "richer parked-vehicle shape spike"). Half-metre steps exceed wheel clearance. If vehicles
    matter, decide traversal surfaces (ramps, sub-block shapes) in the foundational block model.
11. **Agent process friction.** Notes like "the stop key leaves picking", "merge reviewed fixes",
    "regenerate look starts" show heavy per-change ceremony. dev-proc should keep the spec → build → review
    → owner-verdict loop and drop regenerate-and-commit steps by not tracking generated files.

## 5. Asset contract (skelly-assets → mork)

**What it produces** (pinned release `vN.M.K`; skelly pins v0.15.0 in `tools/skelly-assets/release.json`):
- `manifest.json`: the consumer-facing authority for packs, models, vehicles, motions, sounds, renames and
  finishes. Per model: path, title, category and tags, `massKg`, `volumeM3`, anchors, grips, collision
  shapes, datums. Plus `renames.json`, `model-history.json`, `finishes.json`.
- `<packId>.tar.gz` per pack, each with a SHA-256 in the pin. Logical paths `built/<packId>/…`. Pack
  dependencies are in `models/packs.json`.
- **Models:** binary glTF (`.glb`, ~10k files) in **glTF's frame (+z forward, +y up, +x left)**
  (skelly-assets ADR 0002), voxel by default. `*.smooth` packs hold smooth-mesh copies. Rigged GLBs are a
  separate pack (ADR 0025).
- **Actors:** `<mob>.body.json` (bones with head/tail and per-bone voxel lists at `voxelSize`),
  `<mob>.clips.json` (nested stance → gait → variant, root translation + local quaternion per bone),
  `<mob>.genome.json` (generator params and seed). One representation, "pose". Consumers compose with
  `tools/actorCompose.mjs` `decodeFrame`/`sampleClip`.
- **Sounds:** Ogg Vorbis takes plus the row as data, deterministic bytes per row and seed
  (README "Sounds"). Games play baked files and never synthesise.
- Licence: assets are **CC-BY-NC-SA-4.0**, tools EUPL-1.2.

**What mork needs:**
1. A pinned tag, per-pack tarballs and a SHA-256 check, same as skelly. Write a small native or CLI fetcher
   instead of `tools/skelly-assets/setup.mjs` (Node). Prefer a **release download over a submodule**, unless
   mork content imports skelly-assets' libsonnet the way skelly does (`docs/jsonnet.md`: content imports
   `packages/skelly-assets/...` by path). Decide this explicitly.
2. A **schema for `manifest.json`, `body.json` and `clips.json`** (JSON Schema) published with the release,
   so native types are generated rather than hand-mirrored.
3. **Conformance fixtures for pose composition**: sampled bone transforms for a few clips and times,
   generated by `actorCompose.mjs`. Today the composition semantics live only in ~500 lines of JS
   (`actorCompose.mjs`, `actorFrame.mjs`), and a native port will drift silently without fixtures.
4. **Body bounds in the manifest.** Skelly hand-copies `spawnEnvelope` into content because the manifest
   lacks it (ADR 0010 "Staged admission", "The cost accepted: the envelope is copied by hand"). Ask for it.
5. Rename handling: map saved ids through `renames.json` on every pin move. Persisted model ids in a server
   world make this a must.
6. Optionally, **binary sidecars** (or let mork bake its own cache): JSON clips and per-voxel bone lists are
   large and slow to parse at server or client start. The server needs only bodies (collision,
   hit regions) and clip timing, not GLBs.
7. Mork as a **third consumer** (deadvox, arpg1, mork). Pack-named dirs (never product-named) already make
   that clean. Mork must not add `mork`-named anything there.

**Friction for a native consumer:** JS-only composition semantics (2, 3), no published schema, Node-based
setup, Jsonnet-by-path coupling, JSON size, and the NC licence if mork ever goes commercial.

---

## 6. Founding questions

Ordered roughly by how much else depends on them.

### Q1. Authority and multiplayer model
- Options: (a) dedicated authoritative server, clients render and predict; (b) listen-server / host;
  (c) lockstep (skelly's plan); (d) single-player only.
- **Leaning: (a), with single-player as a local server process or thread (Q2).** The owner already chose
  server/client. Lockstep is a poor fit for a large, living, catch-up world (each peer simulates every
  player's block of nine), and skelly never proved it. Authority also makes mods server-side and
  cheat-resistant for free.

### Q2. Single-player = local server?
- Options: an integrated server in-process (Minecraft); a separate local process; a separate SP code path.
- **Leaning: in-process server thread over the same message protocol, loopback transport.** One code
  path. Skelly's whole testing doctrine (headless core, scenarios) carries over, and you can test the
  network boundary in every SP run. Cost: serialization overhead in SP. Usually negligible, and it can be
  bypassed with zero-copy loopback later.

### Q3. Language / runtime
- Options: **Rust** (own engine on wgpu + winit, or Bevy); **C++** (own engine + bgfx/sokol/Vulkan);
  **C# + Godot** (Godot client, .NET headless server); Zig/Odin.
- **Leaning: Rust, own engine, no general-purpose game framework.** Reasons from skelly's evidence:
  - Static-analysis pillar: the TS repo needed knip, a runtime-closure walker, a no-DOM typecheck, GritQL
    rules, a time lint and a lit checker. Rust's crate graph, newtypes, `#[deny]` and clippy
    `disallowed_methods` give most of those natively.
  - Rapier is native Rust, so the deterministic f64 build is a feature flag, not a Python build pipeline
    (ADR 0009).
  - CEL (`cel-interpreter`) and Jsonnet (`jrsonnet`) exist natively.
  - The agent-heavy workflow benefits from a compiler that rejects more.
  - ADR 0005 already argued for owning the voxel engine. Bevy's quarterly breaking releases clash with the
    dependency-age rule.
  - Counter-case: Godot gives UI, audio, an editor and export for free. The voxel engine and the sim would
    still be custom, and the sim would sit in C#/GDExtension across a boundary. Worth one honest spike if UI
    cost scares you (Q9).

### Q4. Simulation and tick model
- Options: fixed tick (20/30/60 Hz) + scheduler for slow systems; variable step; ECS vs plain data.
- **Leaning: a fixed server tick (around 20–30 Hz) for actors and physics. Skelly's event scheduler
  (`core/scheduler.ts`) for slow systems: rot, fire, power, catch-up. The three typed clocks. Plain data
  stores per system, not a framework ECS.** Skelly's sim is plain mutable data with events and it worked.
  Decide whether movement uses a finer sub-step for prediction fidelity.

### Q5. Determinism scope
- Options: none; per-build (replay and tests); cross-platform for worldgen only; cross-platform for
  everything.
- **Leaning: per-build sim determinism + cross-platform worldgen determinism** (see §2). That keeps replay,
  the digest, scenario tests and "seed + edited columns" streaming without paying for cross-platform
  sim equality. Enforce it from commit 1. ADR 0008's "cheapest now" argument is correct.

### Q6. Networking and replication
- Decisions: transport (UDP+reliability via renet or GameNetworkingSockets; QUIC via quinn); entity
  replication (snapshot deltas per interest set); terrain (seed + edited columns per region); client
  prediction scope (own movement and aim only? held-item handling?); lag compensation for firearms;
  intent/command schema.
- **Leaning:** the interest set = the client's block of nine regions. Terrain = worldgen on the client +
  server-streamed column diffs. Commands = skelly's admitted intents. Predict only player movement, and
  start without rollback. Firearms in a slow zombie game tolerate server-side hit resolution with modest
  rewind.

### Q7. Time compression in a shared world (deadvox pillar 1)
- Options: (a) SP only, MP plays in real time; (b) all-players-consent (everyone sleeping or crafting →
  compress); (c) per-player "time debt" bubbles (incoherent in a shared world); (d) make long actions
  shorter in real time with no compression.
- **No leaning possible without the owner.** It is a game-identity ruling. Note that skelly's compression is
  already a pure function of sim input (`core/compression.ts`), so (a) and (b) are cheap to support.

### Q8. Content and mod format
- **Leaning: keep the skelly stack**: Jsonnet authoring → canonical compiled content, schema validation at a
  single admission boundary, typed field patches, CEL rules in typed envelopes, tiers, pack dependencies,
  and identity from *evaluated* content. Open sub-questions:
  - Is the schema defined in Rust types (serde + derive) or in a language-neutral schema (JSON Schema /
    KDL) that tools also read?
  - Do mods ship client presentation (UI, models) and if so, how does the client fetch them from the server?
  - Native code mods: skelly said no scripting language. Keep that.

### Q9. UI stack
- Options: an HTML/CSS-like retained UI (RmlUi), immediate mode (egui, Dear ImGui) for debug only, own
  retained UI with content-owned layouts, an embedded web view (Ultralight/CEF, which could reuse skelly's
  screens), or Godot Controls.
- **Leaning: decide early via a spike on the inventory screen** (skelly's 2,809-line
  `ui/inventoryScreen.ts` is the hardest screen). Deadvox's interface is text-dense and *moddable*
  (ADR 0005 rejected Luanti over UI moddability). Immediate-mode toolkits fail the modding requirement. Use
  egui for dev tools regardless.

### Q10. Rendering stack
- Options: wgpu (Vulkan/Metal/DX12/GL); raw Vulkan; bgfx; an engine.
- **Leaning: wgpu.** Portable, Rust-native, a headless/offscreen path for CI captures. Carry over the
  measured decisions (§1). Decide early: voxel GLBs vs `.smooth` packs, the lighting model (skylight
  transport was skelly's biggest render sink), and the potato-PC target (skelly: HD 530 @ 60 fps).

### Q11. Persistence
- Options: region files (Anvil-like); an embedded KV/SQL store (SQLite, LMDB, redb); one snapshot blob.
- **Leaning: per-region records in an embedded store, plus a world/character split.** Same identity and
  refusal rules as ADR 0002, versioned envelopes from day one, and crash-safe writes from the store's
  transactions instead of hand-rolled A/B.

### Q12. Asset ingestion
- Release download vs submodule. Bake a native cache or read GLB/JSON directly. Who ports pose composition,
  and against which fixtures? See §5. **Leaning: release download + SHA pin + a build-time bake into
  a mork-native cache keyed by pin.**

### Q13. Scope of the first playable
- Skelly's rule: each slice is playable, answers a playtest question and has a cut list (`CHALLENGES.md`
  §13, `EPIC.md`). **Leaning: the first slice is "two clients, one server, walk a generated chunked world,
  break and place blocks, one zombie, save and restore"**. That proves Q1–Q6 and Q11 before any depth system.

### Q14. Process and tooling
- **Leaning:** dev-proc for units. Port `PILLARS.md` (minus the TS-specific static-analysis paragraph,
  rewritten for the new toolchain), the testing doctrine, zero drift, `read_if` frontmatter, the lessons
  format and ADRs. New ones: per-system design docs, no tracked generated files, CI bounds from day one, and
  a perf bench in CI from the first slice.

### Q15. Licensing
- Skelly: code EUPL-1.2, assets CC-BY-NC-SA-4.0 (`README.md` "Licence"). Does mork stay non-commercial?
  This affects whether skelly-assets is a permanent dependency. Settle it before mork's first release.
