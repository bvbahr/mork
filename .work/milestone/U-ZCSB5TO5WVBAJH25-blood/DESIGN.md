# Design

## Problem
mork is some 230,000 lines of Rust and C without its tests, in a shared core, a server, a C client and the C interface between them. The owner,
2027-01-02: "we are porting mork to blood (see ../rira)", "it doesn't have to be byte-for-byte exact", "we'll likely migrate to box3d too".
Blood is pre-alpha (0.0.28). What rira learnt of it is in rira's `docs/blood.md`; its guide is `blood guide <topic>`.

## Approach
**One program in one language.** The client links the core directly, so `capi/`, its header and the rules about lent memory at that border go
away and are not ported. What they did for the game moves into the client or the core.

**Packages**, in `blood/` of this repository, on the branch `port/blood` until the port replaces the Rust:

| Package | Holds | May reach |
|---|---|---|
| `core` | world, movement, content, protocol, replica, prediction, actors, builds | nothing (`caps: []`), so the compiler proves that the sim reads no clock, file or chance |
| `server` | sim, navigation, residency, storage, the network's end | files, clock, network |
| `client` | window, drawing, input, sound, UI host | files, clock, network, C |
| `net` | the transport, behind one service | network, C if need be |
| `physics` | Box3D behind one service | C |

Namespaces follow the Rust modules (`core/src/world/map/route.rs` is `core.world.map.route`, `blood/core/world/map/route.blood`), so that
whoever knows one finds the other.

**Ported, and not:**
- The new ground only. The old ground of whole blocks leaves main anyway (merge 5 of task/base-on-facets), and carrying both doubles the work.
- Content stays what it is: TypeScript compiled to JSON, and Luau for the UI. Luau stays a C++ library behind thin C.
- The client keeps OpenGL 4.3 and mork's shaders: they are proven on the reference machine and on Windows, and a port that also changes the
  renderer can't tell which of the two a fault comes from.
- `tools/` stays Rust until the game is ported: it starts programs and reads their logs, whatever those are written in.
- What exists only for Rust's or cbindgen's sake isn't ported.

**How a piece is shown to be right.** The Rust is the oracle. A small Rust example (`core/examples/oracle_*.rs`, on the port branch only) writes what a
function gives for many inputs; the Blood test reads that and compares.
- Whole-number code (worldgen, steps on the ground, packing of voxels) is ported to the same numbers, as one hash then proves it all.
- Floating point is compared within a tolerance, written down beforehand with its reason.
- Formats on the wire and on disk may change where Blood has something simpler. No old world or old client has to be read.
- Tests that hold a rule of the game are ported. Tests of how the Rust is built inside are not.

**How a piece is shown to be fast.** Each hot piece has a bench in Blood beside the Rust's, run in turns on the same machine, both with overflow
checks as they ship. Written down before any was run: at most 1.25 times the Rust's time for what runs in the server's tick, as the hardest siege
already fills 7.5 to 7.8 ms of the tick's 8 on the reference machine, and at most 1.5 times for what runs on workers. What misses after an honest
try is brought to the owner with its figures.

**Memory.** Everything of mork's own keeps its declared capacity and is made at the start (D-PSG42SGCEEZ762OS). Tests hold it with
`std.perf.heap_allocs()` over steady ticks.

**Physics.** Box3D takes the place Jolt was chosen for (D-SELCD3GEJU4FD2IF) if it passes the same gate (`vehicles/jolt-gate.md` and
`vehicles/strikes.md` on the shelf), with the tables of Rapier and Jolt beside it. Players and zombies keep mork's own exact steps
(D-J3CV5RMLEPKLVQIS), which client and server must agree on.

## Alternatives considered
- **Piece by piece inside the Rust, through the C interface.** Something would always run, but every border would be built twice and thrown away,
  and main would hold two implementations of one thing, which the tracer rule forbids.
- **A repository of its own.** It would split content, art and records from the code that uses them.
- **Writing it anew from the design.** What mork knows about ground, steps and hordes is in the code's rare cases and its tests, not in the records.

## Risks & open questions
- **Speed in the tick**, above. It is tried first, on the step over the ground.
- **The transport.** Blood's `quic` is early and unaudited. The other ways are quinn behind thin C, or a small protocol over UDP. A spike decides.
- **Threads.** The sim wants a thread of its own with a steady tick. Blood has pools and scoped tasks. The same spike tries it.
- **Windows.** Blood builds there are experimental, and the targets are Linux and Windows (D-ZUBHZMHMKQ6HQSFA). Tried before the second rung ends.
- **Main moves on meanwhile.** Content and art come in by merging main into the branch. Rust that changes on main after the port began is listed by
  `git log <base>.. -- core server capi client` and ported when its module is.
- **The language is young.** The compiler's version is pinned; each fault found goes to the milestone's Harvest with its way round.
