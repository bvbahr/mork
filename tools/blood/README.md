# Working on the port to Blood

The port lives in `blood/`, one package for each crate it replaces, and `workspace.blood` says where they are. The
Rust beside it is what each piece is held against until the piece is done.

## The commands

Run them from your own checkout; mise brings the pinned Blood with it. The client links the host's own SDL 3
(`libsdl3-dev` on Debian).

| Command | Does |
|---|---|
| `mise run blood:check` | checks the types and the capabilities of every package |
| `mise run blood:test [target]` | runs the tests, unoptimised; `core.world.codec` runs that module's and those that reach it. It leaves the slow ones out and says which, with the command that runs them |
| `mise run blood:test --tag slow --release`, `mise run blood:oracle ground 2400 core.world.ground`, `mise run blood:oracle map 4400 core.world.map` | for each merge that touches `blood/core/world`, beside the whole of `blood:test`; the oracles with `MORK_ORACLE_CONTENT` set (see below) |
| `mise run blood:build [entry]` | builds the programs in release and prints where they are |
| `mise run blood:oracle <piece> <chunks> <target>` | the Rust records many chunks, and the target's tests are held to them, in release |
| `mise run blood:bench <piece>` | times a piece against the Rust, in turns |
| `mise run blood:limits [<ssh destination>:<folder> [command...]]` | fails where the step or what it is made of takes 1.25 times the Rust's or more, or over 0.05 more than `tools/blood/ratios` keeps; for each merge that touches them, on a quiet host, behind the command that takes its locks. The ratios it prints last go into that file with the merge |
| `mise run blood:steady [seconds]` | whether the server's sim begins its ticks as punctually as the Rust's, in turns under the same load |
| `mise run check` | what a commit has to pass; it looks at what is staged, and runs the steps of the language that is |

In a shell of your own, `. tools/blood/env.sh` sets what the tasks use, and `rust <command>` runs a Rust build: one at
a time over all the port's checkouts, as they share a folder and a host. What a checkout makes lies under
`$blood_out`, outside the repository. Nothing prunes it: remove that folder together with the checkout.

`mise x -- blood guide` may refuse to read its pages; they are files, under `share/guide` in `mise where
github:anomalyco/blood`.

## Porting a piece

1. The module keeps the Rust's path and name, and its tests stand beside it in `<module>_tests.blood`.
2. `core/examples/oracle_<piece>.rs` writes what the Rust answers. Over chunks, `recorded::write` does the writing and
   `core.recorded.hold_to("<piece>")` the comparing: see `oracle_hash.rs` and `world/codec_tests.blood`. Keep the
   recording of the first few chunks in `blood/core/fixtures`, and hold the piece to a few thousand with
   `blood:oracle`, which fails where the target compared none of them. What is asked of anything else than chunks is a
   `Case`, in `core/examples/drawn` and again in `core.recorded`: see `oracle_slide.rs` and `hold_cases`. Its `kinds`
   name what has to be among the questions, and the recording fails where too few are. What is recorded of the world's
   map and its ground needs content with a world in it: name its folder in `MORK_ORACLE_CONTENT`. Only numbers are
   written of it.
3. To time it, give the example a `time CHUNKS PASSES`, and `blood/bench/main.blood` a function and a line in `run`.
   A `Case` needs only the line.
   Say what result would show the claim wrong before you run it. `blood:bench` prints the path of a folder that holds
   all the run needs: to judge, copy it to a quiet host and start its `run` there. Where a bound is for each thing
   that was timed and not for their middle, `tools/blood/each` tells them one by one from the folder's `samples`.

Break the code once for each group of tests and see it fail. A comparison with the Rust is only as good as what was
recorded: the made-up chunks first had no depth of exactly zero, and a fault there went unseen.

## Left out of the shared types

What `core.world` and `core.content` lack beside the Rust was left to whoever ports its only reader, who knows what form
it wants:

- **With the drawing**: `MorkFinish`, a palette's `finish` and its part of `MorkBlockTable.validate`, and its test.
- **With the light and the mesh**: `PackedShape` and its test.
- **With the client's sessions and workers**, if at all: `world/chunk.rs`'s `store`, `load`, `voxel`, `voxels` and
  `words`, which lay a chunk out as bytes for the C client to read.
- **Not to port**: `content::within`. A generic function has no 1 of its type in Blood, so a caller writes
  `core.content.between(name, value, 1, most)`.

## How we write it

- **Names** across namespaces are written in full (`core.world.coords.EDGE`), as Blood has no shorter way; within one,
  bare.
- **Whole numbers**: a place is `i32`; an index, a count or an axis is `u64`, which is what Blood indexes by; what is
  stored keeps the type it is stored in. A shift's count has the type of what it shifts. Arithmetic traps on
  overflow, and `.to_u8()` and its like wrap.
- **Array lengths** are written out, as a constant isn't taken there. Name the constant it stands for beside it, and
  let a test hold the two together.
- **What can't be** is an `Option` where the caller knows why (`Voxel.from_bits`), and a `core.content.Refused` with
  its words where a person has to read it. Nothing else is caught: a broken rule of our own traps.
- **Big things** (a chunk's `Blocks`, its `ChunkGround`) lie in a `Vec` and are lent, which is what a plain parameter
  does. A `Box` hides its fields, so we don't use one.
- **Reaching outside**: `core` and `sim` ask for no service and read no clock, and the check searches them for it, as
  an empty `caps` still lets a function ask its caller for one. Their tests may.
- **Threads of our own** come from `std.sys.Thread.spawn`. Blood lets no function cross to another thread, in a field
  or captured, so what a thread does stands in its type (`server.pool.Job`). A layer with state is made on the
  thread that uses it. What can fail is done before anything `linear` is held, or each way out has to give it back.
- **A program's package** is used by no other: `blood:check` lets it pass, and `blood:build` then refuses its `main`.
- **Test helpers** that another module's tests use are `pub fn` in a `_tests.blood`, and say in `needs` what they use,
  `std.test.Asserts` too.
