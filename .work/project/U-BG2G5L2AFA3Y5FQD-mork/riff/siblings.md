# What the sibling prototypes teach mork

Sources: td1, arpg2 (deep); ahg3, rog1, arpg1 (skim); skelly-assets README and decisions. Paths are relative to
`/home/agent2/devel/`. All siblings are agent-driven at high throughput (td1: 217 commits over 19–20 Nov; arpg2:
156 commits on 3 Dec; rog1: 5071; ahg3: 1755; arpg1: 2434). None of them has networking yet.

---

## 1. Per project

### td1: Zig 0.17.1 + sokol + Dear ImGui (zgui), tower defense
- **Shape.** The compiler enforces the boundary: `build.zig` makes `src/sim/` and `src/actor/` modules with
  *no imports*, so neither can reach the renderer. `content.zig` is also free of the renderer, so tests load
  the whole shipped `data/`. The game in `main.zig`, `render/`, `hud/` and `screens/` reads sim state and
  interpolates between ticks. `sim/stepper.zig` is a fixed-tick accumulator with a catch-up cap of 0.25 s, and
  game speed changes only how many ticks run.
- **Sim contract.** Player input is a `Command` applied on a tick, and a replay is the list of commands by
  tick (`D-HMBZTSDHX7RIPGIU`, `data/replays/*.zon`). Each step the sim fills hit, kill and leak event lists,
  sized to a bound derived from the world, so the step never allocates (`D-X2QEJYVR2UAEBMLH`). Creeps are
  instances of shared kinds (`D-MJORIQL4IDAIPK4V`). Sim maths uses f32 (`sim/lane.zig`), so it is
  deterministic only within one binary.
- **Content.** ZON under `data/` is loaded at runtime and validated with named errors (`D-K6JFJ27HZBS7ER63`,
  `D-7HNSURZP6OBWJ44D`: plain ZON until repetition shows which reuse tool fits). Error sets are checked
  complete against the content's text at load (`L-AZZOJ6BBLBGPRGLJ`).
- **What worked.**
  - Headless shots: `--shot out.png --frames N --commands replay.zon --pointer x,y` under xvfb steps the sim
    without drawing and then draws the last 3 frames (`L-Q7HBGFDVYZVLAWFX`).
  - Per-phase frame timing written as Chrome traces.
  - Windows D3D11 cross-build and a WebGL 2 page shot in headless Chromium, all as mise tasks.
  - Moving from raylib to sokol was cheap because the sim sat behind a narrow interface (`c7d8915`).
  - GPU skinning of crowds: one instanced draw per kind (`bdf4e59`).
- **The four-way spike decided the stack.** The same showcase was built four ways on the real sim: Zig +
  raylib, BRUTAL/C#, Godot + a Zig GDExtension, and Zig + sokol. The owner's sheet is at
  `/opt/coding/share/td1/spike/spike4.ask.json`.
  - The agent recommended Godot. The owner picked **sokol**, "on condition Dear ImGui works"
    (`D-RZFF2DAWPLUFQGFZ`), because "owning the whole stack in one language weighed more … than Godot's
    ready-made UI, lighting and skinning".
  - Each side took about 35–45 agent-minutes.
  - Every side wrapped the sim behind a few hundred lines of interface without changing it.
- **What hurt.**
  - **Zig churn.** "Five of the first eight learnings were 0.17.1 API or build changes"
    (`D-JZHWAQMITW2FFMHQ`). Examples: std.Io, main's `std.process.Init`, `bufPrintZ` gone, lazy dependency
    fetch rules, and `zig-pkg/` unpacked per checkout. Model memory predates 0.17, so a local std source at
    `~/devel/zig` is kept for checking. The decision freezes Zig until the milestone ends, then reopens "a
    Zig upgrade, or a move to Rust or C".
  - The test runner fails any test that logs at error level (`L-QP5FKBGJFC4JRMXX`).
  - Arena self-reference footgun (`L-IWJZW7LIOAYNZGTD`).
  - zgui trails upstream and borrows include paths it does not export.
  - sokol: an upload during a pass panics, transient buffers last one frame, and a GL screenshot needs a
    state reset.
  - No GPU timer queries in sokol_gfx.

### arpg2: Nim 2.4.2 + naylib (raylib 5.5), first-person horde shooter
- **Shape.**
  - Plain rule modules (`round.nim`, `crowd.nim`, `navigation.nim`, `chunk.nim`, `collision.nim`) are tested
    without a window (`D-E2JUBMGUZISNE534`, `D-EKRONNP6ZKWZ4OJ4`).
  - `sim.nim` steps in whole ticks. Owed time is counted in integer nanosecond-steps rather than a float
    accumulator, because a float accumulator gained or lost steps (`D-XML46DKP4PO6B7U2`).
  - Drawing is read-only *by type*: the cast takes the round by value (`D-5SJROP2IBWS64EFK`).
  - Randomness comes from keyed streams per use (`D-C7ZOZ7FCVIFVBH6M`), so loot never perturbs spawns.
  - Events are reported per step as data, and sound reads them.
  - There is no command layer or replay file. Determinism comes from the seed plus scripted input only.
- **Content.** One `content/game.json` (with `--content:<file>`), validated on load. The validation includes
  game invariants, for example pressure curves that may never fall (`D-HY3PRZGVQDFI3QKK`), because "a test
  covers only the content shipped; a check on load covers every content".
- **What worked.**
  - About 4.1k lines of src delivered a streamed endless arena, two-scale flow fields, a crowd of hundreds and
    GPU-posed creatures within a day.
  - Its posing ports skelly's `actorCompose.mjs` faithfully and is pinned by **fixtures generated by
    skelly's own JS** (`tests/fixtures/actor`, `tools/actorFixture.mjs`). This is the best cross-language
    contract technique seen in the siblings.
  - Release benches are kept separate from debug tests (`L-R3RYMN5KVN22ER5M`).
- **What hurt.**
  - **raylib with skelly GLBs** (`L-3FAJD3QN42XJNEOT`, `L-XU6XNQ2Q7CBIHVSC`, `L-T6TJ4PNHNZBNNLEZ`):
    - COLOR_0 alpha 0 draws creatures black.
    - Linear colours are quantised to 8 bits, so darks band.
    - u32 indices are narrowed to u16, so a primitive past 65535 vertices is garbled.
    - Node transforms are baked into the vertices.
    - rlgl batches 2D until frame end, so a screenshot misses the HUD unless the batch is flushed.
  - **Bone limit.** Posing goes through a uniform array capped at 64 bones, so `amalgam.1` (73 bones) is refused
    (`D-G4XU6S3BA2JLXMKA`).
  - **Nim and its tooling:**
    - config.nims runs in every parent directory, so a nested worktree silently compiled the outer
      checkout's code (`L-75ZFH46BQHM2HRCP`).
    - nimble joins an absolute binDir onto the package dir (`L-KRNM4VQPPP7I5IUS`).
    - std/json `to` demands every field (`L-CIW7DNNFTRGBB6MM`).
    - naylib's ModelFromMesh does not own its mesh (`L-LIYBGZUQRU3P57PT`).
    - nimble test compiles one binary per test file: about 40 s of compiling for about 1 s of tests
      (`B-C5ZYDNMRCP64DZ57`).
    - A broken game build landed because the test task did not build the game (`297328f`).
  - The binary bakes in its checkout path (`D-WQOQ5NHB3LBODBVA`), so it is not packageable as is.

### ahg3: Godot 4 GDScript sim + Rust kernels, squad tactics
- **Shape.** This is the closest sibling to a server/client split.
  - `sim/` is a deterministic library. `game/` reaches it only through `SimSession` and immutable *snapshot*
    values, and a boundary check enforces that (`D-EUCXNPSCWF54JSCC`, `tools/check_sim_boundary.py`).
  - The sim steps on **a worker thread ahead of the view**. The view shows only published ticks, and an order
    is stamped with the first tick the worker has not claimed (`D-4ABBJ4GU3ZVUJI2U`). That is a local
    server in all but transport.
  - Commands are `tick, verb, ints`. Submit-time checks look only at the command; rules that depend on
    world state apply at execution, so a replay submitted up front cannot diverge (`D-E7N4CZFW3NJOKZOO`).
  - The tick runs at 20 Hz and commands run before systems (`D-4P54H2JHGTMDZTVN`).
  - The state hash is SHA-256 over a canonical, length-prefixed layout (`D-XJ2KTEVK44XX22QC`).
- **Determinism.** Fixed-point from line one, with a decimal scale of 4 places, half away from zero and
  saturation (`D-LB7EHEASPQXG3JZE`, `D-GNJJCATPXQ3KJM3I`). The reason is to survive platforms and the planned
  Rust port.
- **Hurt.** GDScript is too slow for the sim: about 48 ms of a 50 ms budget at 100 actors. Hot kernels moved to
  Rust through gdext, and each port had to keep the state hash exact. Perception went from 9 to 2 ms and motion
  from 8 to 2.5 ms (`D-YDIZW7ZH3HKLQUET`, `66f98ee`, `f04dc27`). In other words the scripting host became the
  bottleneck.

### rog1: C# (.NET 10) sim + Godot view + a Zig inventory library, top-down extraction
- **Shape.** `PILLARS.md` is the most mature statement of the shared doctrine:
  - The sim is a plain assembly with no Godot reference and runs in lockstep ticks. Commands are stamped with
    a tick.
  - No floats: Q32.32 fixed-point, enforced by a **default-deny Roslyn allowlist analyzer** that also bans
    hash-ordered collections, culture and formatting (`D-X6IQN2HDRTQM464X`).
  - Each system has its own RNG stream.
  - A save carries the sim's fingerprint and is refused on mismatch.
  - A FailClosed analyzer refuses defaults nobody chose.
  - A "balance probe" scales every content value up and down, and the suite must still pass.
- **Content.** Jsonnet is compiled by a pinned go-jsonnet to tracked JSON, and the game loads only the JSON. A
  gate fails on drift (`D-Q4NMWTFZQZBHVHDS`).
- **Multi-language.** Pure, portable inventory rules live in a stateless, integer-only **Zig library** bound
  from C#. It cross-builds for Windows and wasm and is checked for floats at the LLVM IR level
  (`D-3FGW4FJVLTFCOQZ4`, `inventory-determinism` task).
- **Hurt.** About 19 Godot-specific learnings: import caches, `.import` and `.uid` litter, headless Mono import
  aborts, the X11 focus race, xvfb still rendering on the discrete GPU, and global shader uniforms. MSBuild node
  reuse hangs, which needs `MSBUILDDISABLENODEREUSE`. The pillar text also records that arpg1 and
  darker-yet-zero "had to retrofit the [sim/view] split, and the retrofit was expensive".

### arpg1: Godot GDScript
This is the origin of the "deterministic headless runs" lesson that td1 cites (`L-6ONQWAN6P7JPN7LT`). Its
determinism rode on engine frames (`--fixed-fps 60`). The rest is mostly Godot friction: segfaults on import,
hung runs after a failed skelly fetch, orphan nodes, and logger quirks. It counts as negative evidence for
putting gameplay inside an engine's frame loop.

---

## 2. sokol vs raylib, Zig vs Nim, as seen here

| | **sokol (td1)** | **raylib (arpg2; td1's first viewer)** |
|---|---|---|
| Ergonomics | Lower level: you own pipelines, passes and buffers. About 2.9k lines for the showcase. | Immediate, quick to first pixel. About 2k lines for the same showcase. Hidden GL state bites later (silent default-shader fallback, batch flushes, upside-down render textures). |
| 3D ceiling | GL 4.1, D3D11, Metal, WebGL 2, with WebGPU reachable. One GLSL source translated by sokol-shdc. Real MSAA into offscreen targets. | GL 3.3 / WebGL 2. MSAA only on the window framebuffer, so a post chain loses it (`L-53ORV5GVRCZRRPFI`). |
| Skinned models | Nothing built in: glTF loading, skinning, shadows and lighting are yours. td1 wrote its own GLB reader and instanced GPU skinning. | Loads glTF skins and animations, but **not skelly actors** (rigid mesh plus clips; `L-JMKKG2VMIFX3RZAH`), and it mangles skelly colours and indices. Both raylib projects ended up posing manually anyway, so its main advantage did not apply. |
| Headless and tests | The sim is testable without any GL. Shots need GL readback, so they run on Linux under xvfb. Web shots run in headless Chromium. | The same: xvfb plus `--screenshot`, and logic modules tested with no window. |
| Cross-platform | Linux, Windows D3D11 cross-build and web were all done in td1. The web build was "the easiest of all four sides". | Linux, Windows cross-compile, web via its own 385 MB emsdk. |
| Footguns | Upload during a pass panics. Transient buffers last one frame. GL screenshot state. No GPU timers. | Colour space, alpha, u16 indices, baked node transforms, rlgl batching, the 64-bone uniform path. |
| UI | Dear ImGui through zgui and sokol_imgui, styled from data. It worked on all three targets. | Hand-drawn HUD, or Clay. |

**Verdict.** For a 3D voxel game with skinned and animated actors, a post chain and a native client, use sokol.
raylib's head start disappears as soon as skelly actors, MSAA plus post, or more than 65k-vertex chunks appear,
and voxel chunk meshes will exceed 65k vertices. sokol also has first-class bindings for C, Zig, Rust, Odin and
Nim, so **choosing sokol does not lock the language**.

**Zig vs Nim as hosts.**
- **Zig:**
  - Explicit allocators and the bounded, allocation-free step suit a sim.
  - Its build system replaced every fetch script: packages are pinned by hash, and the C, C++ and ImGui
    dependencies cross-compile to Windows and wasm from one `build.zig`.
  - Module isolation makes the sim/render boundary a compile error.
  - The cost is churn: the language is pre-1.0, and std.Io changed in 0.17, so agents' memory is wrong. That
    needs pinning, a local std source, and learnings recorded as they are found.
  - Still, td1 shipped about 16k lines and 217 commits in two days with no reverts. Agents did well once
    pinned.
- **Nim:**
  - Faster to write and terse.
  - Its pain is the toolchain and config (nimble, config.nims inheritance, compile time per test binary) and a
    thinner ecosystem (naylib ownership quirks, std/json rigidity).
  - Agents also did well (156 commits in a day), but more of their learnings were tooling traps than language
    traps.
  - For a long-lived server/client game, Nim's ecosystem, cross-builds and memory/GC story are less proven
    here than Zig's.
- **Unexplored here:** Rust. ahg3's gdext kernels show agents port to Rust with hash-exact results, and td1's
  language review names Rust as the alternative. C# (rog1) has the strongest *enforcement* story through
  Roslyn analyzers, but it comes with Godot and is not "native".

---

## 3. Consuming skelly-assets from native code

**What ships, per skelly-assets `README.md` "Outputs/Using the assets" and decisions 0002, 0020 and 0025:**
- **Manifest and layout.** `manifest.json` is the file authority: model id → pack, path, `body`/`clips`,
  `smooth`, `rigged`, plus `renames`, `finishes` and pack dependencies (`models/packs.json`). Each release
  ships `<packId>.tar.gz`, and the archives unpacked side by side form `built/<pack>/<path>`.
- **Models.** GLB files in glTF's frame. Actors face +z when consumed (`L-PHHBBJ7QOZ7UQC5N`, arpg1
  `L-HTS2KUY2RA4OITDP`). Voxel is the default; a `<pack>.smooth` companion holds smooth copies. mork, being
  voxel, wants the default packs.
- **Mobs (actors).** A *rigid* GLB with each vertex's bone index in `TEXCOORD_1.x` (in `body.bones` order) and
  COLOR_0 alpha 0. Beside it sit `<actor>.body.json` (bones, parents, heads) and `<actor>.clips.json`
  (per-bone quaternions plus root, with easing). A loop's phase comes from distance walked over its stride.
  Idles are live oscillators, and overlays and joint deltas compose on top. The reference composer is
  `tools/actorCompose.mjs` (`decodeFrame`, `sampleClip`) plus `site/kinematics.mjs`.
- **New since v0.16.0 (3 Dec).** A `<pack>.rigged` companion holds each mob **skinned to a joint per bone, with
  every clip baked to a glTF animation**:
  - The animations are named by clip path, at most 31 characters.
  - Extras hold the true length and the choices the bake made: overlays composed over the idle at rest,
    side 1, and the row's walk speed.
  - The bake is laid out for raylib and Blender-style players. Alpha and UV2 data move to application-named
    attributes.

  td1 pins v0.12.0 and arpg2 pins v0.15.0, so **both predate this and both wrote their own posers**.

**Pinning patterns, from weakest to strongest:**
1. **arpg2** (`mise.toml` `SKELLY_ASSETS_RELEASE = "v0.15.0"`, `mise-tasks/setup`, `tools/env.sh`):
   - Uses curl and jq.
   - Derives the packs from content, as every string in `content/*.json` that is a manifest id after renames.
   - Unpacks atomically into a cache under `/scratch`.
   - A built sibling checkout overrides the cache.
   - **No hash verification.**
2. **td1** (`build.zig.zon` `skelly.<pack>` dependencies, `D-TLQJTMBFIA3TYB5J`):
   - Zig's package manager verifies the hash and caches globally.
   - `build.zig` installs every `skelly.*` dependency into `share/td1/skelly/`, and the game finds that tree
     from its own executable.
   - The pack list is hand-kept (only `skelly.bestiary`).
   - Each checkout unpacks about 100 MB into `zig-pkg/` (`L-DIC77VMP5SRD7YDG`).
   - The manifest is not used.
3. **ahg3 and rog1** (`tools/fetch_skelly.py`, `rog1/assets/skelly-release.json`):
   - The pin file records tag, commit, manifest sha256 and each pack's sha256.
   - Files live in a per-user cache keyed by digest and shared by all worktrees, written atomically with
     retries.
   - The tree is stamped with the hashes.
   - rog1's `SkellyPinTests` checks that the pinned packs are *exactly* those holding the models content names.

   **This is the one to copy.**

**Loaders already written natively:**
- td1 `src/actor/{glb,rig,pose,kind}.zig`: a bounds-checked GLB reader of only the needed attributes, typed
  clips with named errors, CPU then GPU posing, and a per-kind instanced crowd with a baked walk palette.
- arpg2 `src/assetlib.nim` (manifest, ids, renames), `actorclips.nim` (a step-for-step port of the composer,
  tested against JS-generated fixtures) and `shaders/posed.vs` (a rigid per-bone uniform palette).

**Friction to design out:**
- COLOR_0 alpha 0 is not opacity (`B-ZOIIZSFOF7U7CJGN`).
- Colours need exact sRGB handling (arpg2 `D-TRFUED7JPRQKIYZ7`).
- Facing is +z.
- Walk speed is not in the built output (`L-3E6WBHY64IWFHSW4`).
- There is no muzzle or grip site on guns, so arpg2 hand-measures it (`B-OQOEDGVMNLLQ2B4P`).
- 73-bone bodies exceed uniform arrays.
- The wrap semantics in `sampleClip` differ from floorMod (`L-JT4AJ3B3DCWWHL4B`).
- Moving the pin requires mapping ids through renames.

**A shared native loader for mork should look like this:**
- **Layer 1 (no GPU, shared by the server, tools and tests).**
  - Pin file and verified cache fetch: ahg3/rog1 style, with packs derived from content plus manifest pack
    dependencies, a test that pin equals what content needs, and a directory under `/scratch/$USER`.
  - Manifest reader with renames applied at load.
  - A GLB reader on **cgltf**, or a minimal own reader like td1's. It must keep u32 indices and custom
    attributes and must not bake node transforms.
  - Body and clips parsing, and a composer ported from `actorCompose.mjs`, **held to fixtures generated by
    skelly's JS** (arpg2's technique).
- **Layer 2 (client only).** GPU upload, with the bone palette in a texture or storage buffer (not uniforms),
  an instanced crowd per kind, and sRGB-correct material and vertex colour handling.
- **Choosing an animation source.** Compose live from clips for fidelity (oscillator idles, overlays, phase by
  stride), or use the rigged GLB for standard skinning with the bake's fixed choices. Live composition is the
  canonical contract and serves the server too, for hitboxes and attachment sites. Rigged is the shortcut.
- **Raise upstream instead of working around.** Opaque vertex alpha, muzzle and grip sites, and walk speed
  in the manifest are skelly-side fixes that every consumer works around today.

---

## 4. Reusable patterns for mork

- **Process.**
  - Everything runnable is a mise file task in `mise-tasks/`: `setup`, `build`, `run`, `test`, `shot`, `bench`
    and `check`.
  - Host-only options go in a gitignored `mise.local.toml` (td1 `TD1_ZIG_BUILD_OPTIONS`).
  - Build output stays off /home with one root per checkout (arpg2 `tools/env.sh` and `D-DXVTYZVYLAT6WD2S`).
    Derive and export it unconditionally, because nested worktrees inherit the parent's mise env
    (`L-PR6J3LJXRYLH66PA`).
  - Use dev-proc `.work/` with decisions and learnings. Every project's learnings proved worth reading before
    upgrades.
- **Agents in parallel.**
  - One worktree per coding subagent.
  - Never use a bare `git commit` in a shared checkout (`L-QTSXJOWB2QVPDYWI`).
  - A pathspec commit silently drops untracked files (`L-UTM7ZU7IXLIR4PX6`).
  - A pre-commit `check` gate (ahg3, rog1) with a time budget for the gate itself (rog1
    `data/check_bounds.cfg`).
- **Owner decisions.** An ask-sheet with side-by-side screenshots (`/opt/coding/share/td1/spike/*.ask.json`)
  and recorded answers. Decide the stack with a **same-showcase spike on the real sim**, then mine the winner
  in slices, never merging spike code.
- **Testing doctrine, the same in all five.** Tests hold invariants (determinism, conservation, bounds,
  content validity), never tuned values. Practical aids:
  - rog1's balance probe: scale all content up and down, and the suite must pass.
  - Load-time validation of game invariants (arpg2).
  - A headless data test that loads all shipped content (td1 `data_test.zig`).
  - Release-only benches.
  - ahg3's state-hash `hash-check` for ports and performance work only (`D-BIBWX2FLPMC2KB75`).
- **Screenshots and evidence.**
  - `--shot <png> --frames N --commands <replay> --seed` steps without drawing and then draws the last 3
    frames for ImGui.
  - `mise run shot` wraps it in xvfb.
  - Web shots run in headless Chromium.
  - A low fixed frame rate speeds headless runs (ahg3 `L-A5WX5A4YFGBMX4P2`).
  - Chrome-trace frame phases (td1 `perf/trace.zig`). Read the phase that *grows*, not the largest
    (`L-OMIBBCSPBD3U6FTS`).
- **Content layout.**
  - One file per kind instance: td1 `data/creeps/*.zon`, `towers/`, `waves/`, `scenarios/`, `replays/`.
  - Ordered content is arrays of rows with ids (rog1 `D-6Y2IKA5YVXPO3ITQ`).
  - Content times resolve to ticks once at load (rog1 `D-PPD3ZKOTZAEN4EXN`).
  - Content names assets by skelly id, never by path (arpg2 `assetlib.nim`).
  - Test-only content sits beside `data/` and never ships (td1 `test/data`).
- **Server/client-ish pieces already proven.**
  - Tick-stamped commands as the only way input reaches the sim. td1 has typed commands named by stable id,
    not index; ahg3 uses the wire-friendly `tick, verb, ints`.
  - Validation that depends on world state happens at execution, not at submit.
  - Snapshots as the only read path (ahg3 `SimSession`).
  - A sim worker that leads the view (ahg3).
  - Per-step event lists (td1, arpg2).
  - Keyed RNG streams per system (arpg2, rog1).
  - A canonical SHA-256 state hash (ahg3).
  - A save or replay refused on sim-fingerprint mismatch (rog1).

---

## 5. Implications for mork's founding questions

**Language and runtime.**
- The owner's revealed preference is **one native language from sim to screen, owning the stack**. Over a
  recommended Godot, he picked "Zig + sokol" (td1). He also wants an engine-less, data-driven sim (every
  pillar).
- Lean **Zig + sokol** as the proven default here: build system, cross-compiles, compiler-enforced module
  boundaries, and agents productive once pinned.
- The real counter-candidate is **Rust**. td1's own language review names it; ahg3 already ships Rust kernels
  hash-exact; and its stability and networking or serialisation ecosystem matter more for a long-lived
  server/client game than for a TD prototype. Zig's pre-1.0 churn is the main cost of the default.
- Recommendation: settle it with td1's method, the same showcase on a skeletal mork sim, comparing Zig + sokol
  against Rust + sokol (or wgpu). Include a loopback client/server in the showcase, because that is the axis
  td1 never tested.
- Nim is not recommended: its tooling traps and thinner 3D ecosystem showed even in a one-day prototype.

**Rendering library.** Use sokol (gfx, app, imgui), with Dear ImGui for screens and tools. Skip raylib: the
evidence is in §2. Do not use Godot as the host: rog1, ahg3 and arpg1 show its import, uid and headless friction,
and a sim inside the engine loop needs a retrofit later. Lighting, shadows and voxel meshing are ours to write.
That is acceptable because sokol-shdc covers the backends.

**Sim tick and determinism.**
- Run a fixed tick (ahg3 uses 20 Hz; a shooter-feel survival game probably wants 30–60). Rendering
  interpolates. Count time in integer ticks or nanoseconds, never a float accumulator (arpg2).
- Make **sim state fixed-point or integer from the first line**, as ahg3 and rog1 did. A voxel world is
  integer-native anyway, and a server/client split makes cross-platform bit-equality valuable: lockstep or
  prediction verification, replays that survive compilers, and desync detection by state hash.
- td1 and arpg2 used floats and are deterministic only per binary. Adopting a fixed-point rule later is what
  rog1 warns is expensive.
- Enforce the rule mechanically. In Zig: the sim module has no imports, plus a check-determinism IR scan for
  floats (rog1's `inventory-grid` task). In Rust: clippy disallowed types and methods. In C#: an analyzer.

**Server/client split.**
- Build the **sim as a library that both an authoritative server and the client link**. Single-player is a
  local server on a worker thread (ahg3 shape). The client sends tick-stamped commands and receives snapshots
  and event lists, which is the exact boundary ahg3 already enforces (`SimSession`, snapshots).
- Commands carry stable ids, not indices (td1). Their validity is decided at execution.
- A canonical state hash per N ticks detects desync.
- Presentation-only randomness stays client-side.

**Content and mod format.**
- Content is data loaded at runtime, validated with named errors, and refuses invariant-breaking content.
- **Author in Jsonnet and compile to tracked JSON that the game loads** (rog1). This is language-neutral (the
  server and tools in any language read it), matches skelly's authoring, and lets mods ship plain JSON.
- ZON would tie content to Zig.
- Assets are referenced by skelly id through the manifest.
- Mods are packs of content plus skelly ids, resolved through the same id and renames path.

**Tooling from day one.**
- mise tasks (`setup`, `build`, `run`, `test`, `shot`, `shot-web` if wanted, `bench`, `check`), a pre-commit
  gate with a time budget, and build output under `/scratch/$USER/mork` per checkout.
- The ahg3/rog1 verified skelly pin and cache.
- Headless sim tests plus a load of all content.
- Replay files, `--shot`, Chrome traces and a balance probe.
- A JS-fixture test for the actor composer.
- Record each toolchain trap as a learning the moment it bites; td1's Zig learnings paid for themselves.
