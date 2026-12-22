# Design

## Problem
A voxel's ramp mode is state of the world, so it must be wherever the voxel's block is: stored, versioned, hashed, saved, sent, held by the client and predicted. The main risk is a copy that keeps the block and drops the mode; the second is a bound that ordinary digging runs into.

## Approach
**The mode shares the block's word.** A voxel is one `u16` already, on the wire, in the save, in the store and in every server copy. The palette is capped at 64 kinds (`MORK_BLOCK_KINDS`), so an id needs 6 bits. The 17 modes (default, off, on for 1 to `MAX_RUN` = 15 cells) need 5. The word becomes a type, `Voxel(u16)`:

| Bits | Hold |
|---|---|
| 0 to 10 | the block id |
| 11 to 15 | the mode: 0 default, 1 off, `n + 1` on with a run of `n`; 17 to 31 are no mode |

Default is 0, so an unmarked voxel is the word it is today, and a chunk without marks keeps its bytes and its hash. The worldgen pins must not move, which tests this.

What decides it:
- **The compiler finds the copies.** The array of ids becomes an array of `Voxel`, so each place that holds or copies one must be dealt with. Where a mode is dropped, the code asks for the block by name, and those places are listed below. A second array beside the first compiles wherever it is forgotten
- **No overflow.** Every voxel has its mark's room
- **An edit is one write**, so block and mode have no order between them
- **The server, the edit message and the save's size stay as they are.** The cost is the client's slots

### Making a word
- One constructor takes an id and a mode. It refuses an id above 2047, and an `On` outside 1 to 15; it never masks. Another reads a stored or received word and refuses modes 17 to 31
- A word says nothing of the palette, so an id from outside is not packed before the palette knows it. The desk and the store take the id and the mode apart, refuse an unknown id as today, then a bad length, and only then pack and write
- Content already holds a palette to 64 kinds, and worldgen's ids are checked against it on load. Both checks stay, and the 64 is held below the word's 2048 when compiling. The judge still refuses a build of a block that cannot be placed

### Sizes
Shipped capacities, with the client at 128 by 96 m, in bytes. The sparse column declares 256 marks a chunk (770 bytes).

| Whole-word copies, kept for good | Count | Today | Packed adds | Dense plane adds | Sparse adds |
|---|---|---|---|---|---|
| Server store | 1024 | 8 388 608 | 0 | 4 194 304 | 788 480 |
| Capture image | 1024 | 8 388 608 | 0 | 4 194 304 | 788 480 |
| Server resident chunks | 1000 | 8 192 000 | 0 | 4 096 000 | 770 000 |
| Loads and generation threads | 18 | 147 456 | 0 | 73 728 | 13 860 |
| Answer buffers, blocks and encoded | 256 | 4 194 560 | 0 | 2 097 408 | 394 240 |
| **Server** | | **29 311 232** | **0** | **14 655 744** | **2 755 060** |
| Client slots, predicted ones included | 31 429 | 128 733 184 | 128 733 184 | 128 733 184 | 24 200 330 |
| Worker chunk scratch | 2 | 16 384 | 0 | 8 192 | 1 540 |
| Inbox | 16 | 131 088 | 0 | 65 552 | 12 320 |
| **Client** | | **128 880 656** | **128 733 184** | **128 806 928** | **24 214 190** |

| Block-only copies, on purpose | Count | Today | Any candidate adds |
|---|---|---|---|
| Light volumes of the client's workers | 2 | 442 368 | 0 |
| Actor light boxes of the client's workers | 2 | 202 612 | 0 |
| Light check's volume and box, when it runs | 1 | 322 490 | 0 |
| Actor light box of the server's perception | 1 | 101 306 | 0 |

Passing copies are the client reader's frame (one encoded chunk and its header) and the save's stack buffer (8 192, one while writing and one while loading). They hold whole words, and packing leaves their size alone. Queued edits, overlay records and the shown state's lists carry a word in the 16 bits where they carry an id.

| One chunk | Today | Packed | Dense plane | Sparse |
|---|---|---|---|---|
| Encoded, worst | 8 193 | 8 193 | 12 290 | 8 963 |
| In the save | 8 208 | 8 208 | 12 304 | 8 978 |
| `Edit` message | 29 | 29 | 30 | 30 |

**The client's cost.** A slot goes from one byte a voxel to two: 123 MiB more at the shipped view, 65 MiB (16 729 slots) at the view budgets are judged at. The newest recorded scenarios peak at 267 MiB there, against a budget of 2 GiB (D-CBCY4M2MH23FPM7A). GPU memory is untouched. If the memory is ever wanted back, packing a slot to 12 bits a voxel returns half of the increase, inside `chunk.rs` alone.

**Its time, preliminary.** Over 8112 paired mesh jobs on the loaded build host, a job took 701 µs at one byte a voxel and 704 µs at two (p50). That is thread CPU on generated fine meshes, not the time from an edit to its picture, which only the reference machine judges.

### How many voxels a player marks
No recorded world exists to count, so these are the surface chunks of 169 generated columns, each changed as named. Median and greatest; the last three columns are encoded bytes.

| Done in one chunk | Marks | Blocks alone | Packed | Blocks and a plane in runs |
|---|---|---|---|---|
| nothing | 0 | 1869, 4409 | 1869, 4409 | 1873, 4413 |
| pit dug, 3 by 3 by 2 | 6, 18 | 1873, 4401 | 1885, 4425 | 1893, 4453 |
| tunnel dug, 2 wide, 4 high | 53, 128 | 1929, 4489 | 1981, 4489 | 2153, 4877 |
| cellar dug, 10 by 10 by 6 | 267, 600 | 1757, 3885 | 1869, 4161 | 2027, 4249 |
| everything dug | 1857, 4049 | 5, 5 | 1069, 3077 | 807, 2313 |
| every other voxel dug | 929, 2026 | 7201, 8193 | 8065, 8193 | 11298, 12290 |
| wall placed, 10 by 4 | 24, 40 | 1897, 4417 | 1897, 4417 | 1929, 4433 |
| one voxel replaced in kind | 0, 1 | 1869, 4409 | 1873, 4413 | 1879, 4419 |
| floor replaced in kind, 10 by 10 | 41, 100 | 1869, 4409 | 1889, 4441 | 1915, 4497 |
| every other voxel replaced in kind | 929, 2026 | 1869, 4409 | 8117, 8193 | 5834, 8506 |

One cellar passes 256 marks and a dug-out chunk reaches 4049, so a capacity that fits play is one mark a voxel, where a sparse table takes three times the dense plane.

A mark adds runs where it parts two voxels of one block: dug beside natural air, or a block placed among its own kind. A block placed among others adds none, since the block parts them already.

### The edit
- The store compares whole words, so a mode-only edit is a change. The same block with the same mode still spends no version, buffer or message
- A change spends one version, makes one hash and sends one event, whatever part of the word it moved. A mode-only first edit takes one of the 1024 store places like any other
- Digging and placing leave off. That mode is one constant beside the word, used by the server's build, the client's prediction and the desk's block edit
- `build::judge` keeps answering with a block. Whether a player may ask for a length is the tool's rule (PLAN step 7) and joins the judge then; the store takes any mode there is
- Digging and refilling no longer returns a chunk to its generated state. Tests that use the pair as an undo must change
- Navigation treats a mode-only edit as any edit, which is waste until movement reads slopes. Sky light already ignores an edit that leaves opacity alone

### Save and hash
- The chunk hash covers the words, and so the modes. Digests and repair then notice a wrong mode with no code of their own
- The save's layout stays and its format number moves. An older save would otherwise load cleanly with every past dig read as never set
- Loading refuses a word that is none and a block the palette lacks, naming which
- A mark longer than the content's cap loads and keeps its word. The model draws it at the cap, so a cap raised again gives the mark its length back

### The cap
`ActorsContent::ramp_cap` is the one calculation. The server runs it when it loads its content, as today, and sends the result in `Welcome`, a byte beside the tick rate it depends on. The client uses that byte and never calculates.

Joining the calculation to the protocol's sources is the other way, and loses. It leans on `movement.rs` and the habitus, so every edit of movement would part builds that agree, and it is float arithmetic, whose results equal text does not promise. A number sent cannot differ.

### Wire
- The chunk payload keeps its two forms and its bound; buffers and size checks stay. `Edit` stays 29 bytes, 79 with the envelope, of a datagram's 1150
- So the edits themselves cost no more. Whole chunks sent for a join or a repair grow as the table shows, up to the bound they have today. Whether steady traffic stays under 500 kbit/s and a join under 8 Mbit/s is measured, not argued
- `world/voxel.rs` holds the encoding, the bound on modes and the mode of player work. It joins `PROTOCOL_SOURCES` when marks begin, and its bound is held to `MAX_RUN` when compiling
- `PROTOCOL_DIGEST` moves; the ALPN and the structural identity stay. The Agreements row of `protocol.rs` gains `voxel`

### Client
- Slots hold words, and `VoxelWidth` goes: with 64 kinds its two-byte form was never used
- The C view states what its bytes mean: two a voxel, low byte first, with the bits of the table above. `voxel_bytes` goes, as it can say only one thing. No generated header would notice a reader of the old bytes, so a test reads a marked voxel through it
- An overlay is compared with the resident voxel by the word, so a guess that changes only the mode counts
- Placing and then digging one voxel ahead of the server leaves off where the chunk has default, so the chunk keeps its shown slot until the server's word lands. It draws the same
- A refused guess needs no undo: entries lie over the replica and are never written into it, so the old block and mode show again together
- Light volumes stay block-only, so meshes do not change here

### Who reads it
Each view has one read of a voxel, answering with the word, and the model's `Ground` is that read:
- **the store** for the whole world, from the seed where a chunk is unedited
- **the server's resident chunks**, `None` for what is not held
- **the replica and the overlaid view**, each with the two reads they have today: what a prediction walks on, known only where the client is sure, and what the player aims at, with the newest edit heard. Movement takes its ground from the first and aim from the second

The world's edge is `None` in each. The adapters come with the step that first reads slopes through them.

**The mesh job is not such a view yet.** It is given up to 27 source slots, and a neighbour that is absent or refused is `NO_SLOT`. The light volume shows that neighbour as air, with opacity guessed from the column tops, so it cannot tell missing ground from open air. The incline mesher must take block and mode from the source slots, and `NO_SLOT` as `Ground`'s `None`. This task gives that code no modes, so the requirement and its test, a marked edge beside an absent neighbour, belong to PLAN step 3.

### Tests
| Test | Where | What breaks it |
|---|---|---|
| `every_id_and_mode_that_fits_reads_back_and_default_is_the_bare_id` | `core/src/world/voxel.rs` | overlapping bits; a default that would move seed hashes |
| `an_id_past_the_words_bits_is_refused_and_not_cut` | same | 0x0801 becoming block 1 with a mark |
| `a_run_of_none_or_past_fifteen_is_refused` | same | `On(0)` read as off, `On(16)` spilling |
| `an_unknown_block_is_refused_before_anything_is_written`, with 0x0801 | `core/src/world/store.rs`, `server/src/desk.rs` | packing before the palette is asked |
| `a_mode_alone_is_an_edit_and_the_same_again_is_none` | `core/src/world/store.rs` | a comparison by block |
| `a_mode_set_on_untouched_ground_takes_a_place_and_changes_the_hash` | same | the early return for unedited chunks comparing blocks |
| `an_edit_of_block_and_mode_is_one_version` | same | writing the two apart |
| `digging_and_placing_leave_off_and_so_does_the_same_material_put_back` | `server/src/sim.rs` | a build that writes a bare block |
| `marks_round_trip_in_runs_and_raw` | `core/src/world/codec.rs` | runs joined over a change of mode |
| `a_word_with_no_such_mode_is_refused`, the bound named by value | `core/src/world/codec.rs`, `core/src/protocol.rs` | a decoder that masks |
| the golden pin of every message, with a marked edit and the cap; a cap past 15 refused | `core/src/protocol.rs` | the layout moving unnoticed |
| `marks_survive_a_save_and_an_older_format_is_refused` | `server/src/storage/tests.rs` | a scrubbed mode, or the format number left alone |
| `a_save_with_no_such_mode_is_refused` | same | loading words unchecked |
| `a_retune_keeps_every_marks_word_and_changes_only_the_slope_drawn` | same | a mark clamped, refused or normalised on load |
| `the_welcome_carries_the_cap_the_server_loaded_by` | `server/src/sim.rs` | a cap calculated twice |
| `every_resident_copy_has_the_mode_of_an_edit` | `server/src/residency.rs` | an edit applied by block to a chunk held or loading |
| `an_edit_heard_shows_its_mode_before_and_after_it_is_built_in` | `core/src/replica.rs` | the queue, the job or the slot dropping it |
| `a_guess_that_changes_only_the_mode_is_laid_over` | same | the overlay filter comparing blocks |
| `a_refused_dig_gives_back_the_block_and_its_mark` | `core/src/predict/build_tests.rs` | a guess written into the replica |
| `a_chunk_meshes_the_same_whatever_its_marks` | `core/src/world/mesh.rs` | faces parted by the word; step 3 replaces it |
| `a_marked_voxel_reads_through_the_c_view_by_its_stated_bits` | `capi/src/state.rs` | byte order or bits other than stated |
| `a_player_who_rejoins_holds_the_marks_it_left`, and a chunk mended after a lost edit | `server/tests/world.rs` | a mode missing from the whole-chunk answer |

The retune test saves marks of off and of 3 and 5 cells, made while everything is inert, and reopens the world with a player's reach of 5 m, 6 m and 5 m again. Reach is tuning, so the save opens, and 6 m is legal over the test player's eyes at 1.6 m. `ramp_cap` gives 5, 0 and 5, since at 6 m the aim reads all 16 voxels above that a step holds. The words are equal each time. The slope drawn from the 5-cell mark is 5 cells, none, then 5. Unmarked ground follows a run set in the block table directly, since content refuses one while the gate is closed.

### Order of work
Each commit builds and passes, and whatever its build writes is refused or read as what it is by every other.
1. **The word**: `world/voxel.rs`, its constructors and tests. The slope model takes it, and draws a mark at the cap
2. **One width**: client slots go to two bytes and `VoxelWidth` goes, alone, so that its cost can be measured by itself
3. **The word everywhere**, through core, server and C API. Nothing writes a mark, and every decoder and the save's loader still refuse any word that is not a bare known id. Saves keep their format, as they hold the same thing. The protocol digest moves with the text of its sources, though the wire does not
4. **Marks**, in one commit: edits write them on both sides, decoders and loader accept them, the save's format number moves, and `voxel.rs` joins the protocol's sources, which moves the digest again. So a build of commit 3 neither loads nor joins what this one writes, nor the reverse
5. **The cap** in `Welcome`, and the retune test
6. **Whole paths**: rejoin and repair

**Evidence.** The reference machine judges the game's budgets through `mise run deploy`: `scenarios` for resident memory and frames, `scenario-world` for the time from an edit to its picture, traffic and the tick. The measuring host judges only the suite's time. `mesh_job::bench` against `main` helps explain a figure and accepts nothing.

### Rollout
Worlds saved before this cannot be resumed, both demo worlds among them. The refusal leaves the old files as they are. Each demo server, the clean and the impaired one, starts on a new data folder of its own. The lead does this and tells the owner.

## Alternatives considered
- **A dense plane, a byte a voxel**: no overflow either, but 14 MiB more on the server, half again of each save and of the worst encoding, and as much on the client. Nothing but care finds a copy that forgets it. It encodes smaller where marks alternate within one material or a chunk is dug out, and larger in ordinary work
- **A sparse table with a declared capacity**: the least client memory, and it fails in play. Past the capacity a dig is refused where digging worked a moment ago, or leaves ground that slopes by itself once the gate opens
- **Packed on the server, with a pool of planes for the marked chunks a client holds**: saves most of the client's memory, but the pool can run out in a much-dug base, and needs its own pins, releases and tests
- **A client byte holding block and mode by multiplication**: 17 modes leave room for 15 kinds, and the base content has 12
- **A diff against the seed**, or **modes normalised to the content's default**: ruled out by the slice

## Risks & open questions
- **A second mark** has the id's five unused bits, and the split is stated in one file. A larger palette draws on the same bits. Beyond them the word widens inside its type, at the dense plane's cost
- **The tool** (PLAN step 7) needs a request, a rule in the judge and an entry kind in the prediction table, and no new storage
- **Placing a block on natural ground and digging it back squares that ground**, once the gate opens, though it was never dug. It follows from the settled rule that dug air carries off, and the tool can undo it
- **Commit 3 is wide**, though mechanical. Its check is that no pin of worldgen, a message or a save moves, but one: the pin of the messages encodes a chunk of `MorkBlockId::MAX`, which is no word any more. That sample takes a valid bare id, and its pin moves with it
