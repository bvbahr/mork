# Design

## Problem
mork is some 230,000 lines of Rust and C without its tests, in a shared core, a server, a C client and the C interface between them. The owner,
2027-01-02: "we are porting mork to blood (see ../rira)", "it doesn't have to be byte-for-byte exact", "we'll likely migrate to box3d too".
Blood is pre-alpha (0.0.28). What rira learnt of it is in rira's `docs/blood.md`; its guide is `blood guide <topic>`.

## Approach
**One program in one language.** The client links the core directly, so `capi/`, its header and the rules about lent memory at that border go
away. What `capi/` holds of the game itself (who is carried, beams, cracks, walking, what a player is told) moves into the core or the client.

**Packages**, in `blood/` of this repository, on the branch `port/blood` until the port replaces the Rust:

| Package | Holds | May reach |
|---|---|---|
| `core` | world, movement, content's types and checks, protocol, replica, prediction, actors, builds | nothing (`caps: []`) |
| `sim` | the server's sim, its herds, senses, bashing, residency | nothing (`caps: []`) |
| `jobs` | the pool of threads and its rings, as no package may use a program's and both programs need them | threads |
| `loading` | the chunks round a point: made, held and let go by jobs, for the client and for the program that times it | threads, clock |
| `server` | threads, storage, the network's end, the program | files, clock, network |
| `client` | window, drawing, input, UI host, the content cache, the program | files, clock, network, C |
| `net` | the transport, a player's key and trust, behind one service | network, C |
| `physics` | the engine for loose bodies, behind one service | C |
| `bench` | programs that time a piece over recorded data | files, clock |

The sim's determinism rests on `core` and `sim` reaching no files, chance or clock (D-276Z5EFVMZJ73CIW). Without caps the compiler refuses
to let them provide one, which leaves two holes: `std.perf` reads time without a cap, and a function may ask its caller for a service. So the
check also refuses `std.perf`, `std.sys` and `std.os` in those two outside tests. What of
`core/src` reaches out today (the network, the content cache, the clock) goes to `net`, `client` and `server`.

Namespaces follow the Rust modules (`core/src/world/map/route.rs` is `core.world.map.route`, `blood/core/world/map/route.blood`), so that
whoever knows one finds the other.

**Ported, and not:**
- The new ground only. On main the base game still stands on the old ground of whole blocks, until merges 3 to 5 leave it to the tests alone.
  Here the tests that stand on its flat floor get a flat piece of the new ground, and those that count its reads aren't ported.
  The shared types brought some of the old ground and of the C interface along, as the Rust's content still asks for it: the kinds' flags and the
  rule on skin and seam in `content/habitus`, and parts of `movement`, `world/block`, `world/voxel` and `world/slope`. They go with the content's
  checks (rung 1), and the skin and seam rule on main and here together (merge 5 of task/base-on-facets), as it refuses bodies for a skin the new
  step doesn't have.
- Route finding isn't ported. It is off for every enemy that ships (D-4CAVBY52XNUR55NB) and its tests need the old ground. The enemy that
  first routes brings it.
- Content stays what it is: TypeScript compiled to JSON, and Luau for the UI. Luau stays a C++ library behind thin C.
- The client keeps OpenGL 4.3 and mork's shaders, which are proven on the reference machine. A port that also changes the renderer can't tell
  which of the two a fault comes from. SDL3 opens the window (the owner, 2027-01-02), and sokol's drawing layer goes with sokol: Blood makes the
  OpenGL calls, checked against what today's client gives the graphics card.
- `tools/` stays Rust until the game is ported. `tools/content` and `tools/assets` check content through the Rust core, and `tools/assets` also
  takes the manifest's merge, the stamp and the folders from it. So both need the core in Blood before the Rust goes.
- What exists only for Rust's or cbindgen's sake isn't ported.

**How a piece is shown to be right.** The Rust is the oracle. A small Rust example (`core/examples/oracle_*.rs`, on the port branch only) writes what a
function gives for many inputs; the Blood test reads that and compares.
- Whole-number code (worldgen, steps on the ground, packing of voxels) is ported to the same numbers, as one hash then proves it all. Where a
  float is cut to a whole number on the way, as a step's speed is, it is compared bit for bit too.
- Other floating point is compared within a tolerance, written down beforehand with its reason.
- A proof names how many of its cases are hard ones, since most of a world is air or rock and most steps are on flat ground.
- Formats on the wire and on disk may change where Blood has something simpler. No old world or old client has to be read.
- Tests that hold a rule of the game are ported. Tests of how the Rust is built inside are not.

**How a piece is shown to be fast.** The standing budgets decide (D-CBCY4M2MH23FPM7A), not a ratio: the hardest siege fills 7.5 to 7.8 ms of the
tick's 8 on the reference machine, so a tick that is a quarter slower fails.
- Compared are the two as they ship: the Rust in release, without overflow checks and without `test-hooks`; Blood in release, with its checks.
  Both for any 64-bit x86, as the server is today (`vehicles/jolt-gate.md`, 2026-12-31), though Blood's default asks for AVX2.
- For each piece of the tick its cost is given as time in the siege's tick: the time of one call times the calls. What it takes more than the
  Rust's is a debt in the milestone's Evidence, which another piece has to pay back before rung 4 closes. A piece past 1.25 times the Rust's time is
  looked into before the next is built on it. Both figures were written down before anything was measured.
- Work off the tick has its own limits: a batch of map squares within its 133 ms (D-U34ZZSUJOSCJPX7D), and a chunk within 1.25 times the
  Rust's time, as players who travel already keep the workers busy.
- The client's main thread and the graphics card are held to the frame's budget, system by system.

**The Rust that is copied** is main at c0f097262, and the looks' and prone's open branches where a rung says so. Merges 2b to 5 of
task/base-on-facets change main under the port's hands, mostly its tests, its measured parts and the old ground that isn't ported. What main's
history since c0f097262 shows in the folders that are ported is taken over at the end of each rung.

**What a caller asks first.** A place that comes from outside (the wire, a save) is asked `is_valid` and `in_world` once, at the server's door.
Behind it, arithmetic across chunks goes through `core.actors.position` alone, which answers `None` past the world. A public function that
takes a place says what it does with one that wasn't asked, as they differ: a step stays where it is, a ray misses, and a chunk past the world
gets another place's ground.

**Memory.** Everything of mork's own keeps its declared capacity and is made at the start (D-PSG42SGCEEZ762OS). Each piece that runs
every tick or frame is merged with a test that counts `std.perf.heap_allocs()` over it, as no measured run sees them all.

**Physics.** Box3D is tried first in the place Jolt was chosen for (D-SELCD3GEJU4FD2IF), through the same gate (`vehicles/jolt-gate.md` and
`vehicles/strikes.md` on the shelf), with the tables of Rapier and Jolt beside it and with places in 64 bits, which it has as an option. Players
and zombies keep mork's own exact steps (D-J3CV5RMLEPKLVQIS), which client and server must agree on.

## Alternatives considered
- **Piece by piece inside the Rust, through the C interface.** Something would always run, but every border would be built twice and thrown away,
  and main would hold two implementations of one thing, which the tracer rule forbids.
- **A repository of its own.** It would split content, art and records from the code that uses them.
- **Writing it anew from the design.** What mork knows about ground, steps and hordes is in the code's rare cases and its tests, not in the records.
- **Only repairs in Rust from the start.** It was the lead's advice, as what is still mended there is written twice. The owner chose to finish the
  new ground first: main gets it to play on meanwhile, and the port gets a finished thing to copy and figures to be measured against.
- **The first game on a branch beside main, which stays Rust until the port is done.** Nobody could play the port from main for most of its
  life, and repairs would go on in two languages all that time.

## Risks & open questions
- **Speed in the tick**, above. Blood has no signed whole number of 128 bits, and the step uses them throughout, so that arithmetic is written and
  timed before the rest of the step.
- **The transport.** A player is known by the key shown in the TLS handshake, and a server's key is pinned (D-PGXHPDFUMPM7NPDX). Blood's `quic`
  gives neither side the other's key and doesn't build for Windows. quinn would leave Rust in the game. So a QUIC library in C is looked for
  beside widening `quic`. An unencrypted or unaudited one needs the owner's word.
- **Windows.** Blood programs are built and run on CI's Windows, alone, with SDL3 and with Luau (rung 0). From Linux they don't link without
  Microsoft's libraries, so the packages for Windows are built on a Windows runner. Still open: mork's world has been drawn there only under wine
  (U-FWBHAC5ORBAEMFJ4), and a driver without OpenGL 4.3 gives an older one without an error, so the client has to look at what it got.
- **Main moves on meanwhile**, by the new ground's merges and by repairs, and by nothing else (the lead's reading of the owner's answer, STATE.md).
- **The first game stands still in code** until the port has a server and a save, and its lead works under another user. What it needs of the
  engine is asked of that lead before rung 2's design is fixed, so that the port's tables and save don't have to be changed for it.
- **The language is young.** The compiler's version is pinned; each fault found stands in `tools/blood/README.md`, or at the code that goes round it.
