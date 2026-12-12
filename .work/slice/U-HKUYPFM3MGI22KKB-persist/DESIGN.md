# Design

## Problem
A restart must restore one boundary of play. A whole file per chunk replaced independently could return a roof without the character that built it. A correct shutdown alone buys nothing after an abort. The sim owns all mutable state and may neither lend it to a disk thread nor wait for one.

## One world, one commit point

Take an exclusive, nonblocking OS lock on a stable world lock file in the server data folder before inspecting the save; hold it through writer shutdown. This is separate from the key lock and survives replacement of `world.save`. Only an absent committed file means a new world. Create its initial checkpoint before serving, so a first crash cannot reroll its secret. Ignore an abandoned `world.tmp`; reclaim only under the lock. Never promote a draft or reset on a read error.

One bounded binary image, explicit little-endian fields, no native layouts:

- Fixed prefix: magic, save-format version, `WORLDGEN_VERSION`, structural identity from `MorkContentIdentity::of` of the loaded shared content. Then the two seeds, game milliseconds at the cut, clean-stop wall timestamp when applicable and section counts.
- Edited slots in store order: integer chunk coordinates, nonzero version and the entire block array, even if edited back to seed (D-XKHGXTMKAA3T5NQO). Give each store slot its own position for enumeration. No wire diffs, untouched chunks, hashes, light or residency. Rebuild the position index and hashes directly, then recompute sky tops against the complete store and seed with fresh session column versions. Never replay edits to recover versions (D-X64KZJS6PXJEYSZI, D-IS7LJOMNXTXGBNBB).
- Occupied character rows in table order (also the replacement tie break): full fingerprint, integer chunk plus local f32 bits (D-NSOU4ADVCOQXUYOB), yaw, exact played duration, every item number and wielded slot. No seat, connection, movement grant or transient actor handle. Mob section subject to the ruling below.
- A checksum over the preceding bytes and exact end of file distinguish a damaged image from a valid one; not a trust credential. Pin a small fixture to the format version.

Read the stable prefix first. Refuse an unknown format before interpreting its body, then compare generator and structural identity separately (D-D6P6OYIFXHKOTV7Z, D-2SMYAVH65PNJUJ37). Never compare build or full handshake digest. Give the operator a plain reason and action (use matching server/content or a separate data folder); log path, field, saved and expected values, never secret material (D-WKXBE4UQWRSC7MZS). Bound counts by the loaded capacities before filling; check lengths, uniqueness, positions, nonzero chunk versions, block/item ids, hand, arithmetic and checksum. Refuse corruption or inadequate capacity distinctly, never truncate or overwrite. Publish nothing to peers until the entire load succeeds.

Every nonzero `u32` chunk version loads, including `MAX`. In `ChunkStore::edit`, after the no-op check but before changing a block, require a checked successor. `MAX-1` can become `MAX`; that chunk then refuses actual changes with a distinct exhaustion error, without a dirty mark, hash, residency, sky or event change. Same-value writes still do nothing. Never wrap to generated state or publish a version that restart cannot read.

Resolve seeds before building options, store, generation workers or welcome. Content terrain seed and supplied or random secret initialise new worlds only; on restart use both saved values, tell the operator that overrides are creation-only without printing the secret (D-FSLDFU4UE2IYJJPF, D-FM5HROUS7T3JWQNK). Resume at local tick zero with the saved `Day::game_ms` as `game_time_at_start_ms` for both perception and welcome; check narrowing. Sample the scheduler's elapsed periods including skips, even without players. Shutdown wall time is metadata only (D-ACRGUUGY43XFEXGW).

## A cut the writer owns

Size one reusable image in `Block` for the declared edited slots, characters × kit width and any approved mobs, plus dirty marks, index, fixed handoff and codec scratch. Prepare paths and writer resources at start; account for their storage. No growing queue, per-save encoding vector or steady-state path allocation. Count allocations on the writer too, including platform file operations.

The sim hands off at a completed boundary. Refresh only changed whole chunk slots in the returned image; mark on actual edits in the store, including first use, and seed the image on restore. Copy the small character table whole. Transfer exclusive ownership via a fixed slot, clearing captured marks at transfer, not on completion. Edits during writing accumulate for the next image. Only the worker encodes, checksums and writes. It creates a private same-directory draft, writes and syncs it, closes it, atomically replaces the committed name without first removing it, and syncs directory metadata where supported. Return image and result together. An error after replacement is not proof the old name survived. Target a process crash on supported local Linux and Windows filesystems, not recovery from media loss.

This trades bounded sequential writes for one commit point and no orphan collection. At base capacity `max_edited_chunks × size_of::<Blocks>()` is 8 MiB; a fully dirty cut still copies that much. Measure that boundary separately, not just ordinary tick p99. If it misses, spread preparation over ticks with copy-before-next-mutation preserving the cut, not an inconsistent walk of live state.

## Admission and shutdown

Keep two clocks outside gameplay. Request a cut every server-local content period (10–30 s, base 20 s) from **capture**. Coalesce missed requests while busy; service one at the first free boundary. Independently, the **deadline** is the last confirmed cut's represented monotonic boundary plus 60 s. Anchor the initial/restored image at sim launch. Stamp a cut with the scheduled boundary through which periods are included (`Clock::end` including skips), never a later copy, write or acknowledgement time. Only successful publication advances the confirmed stamp. Record age, bytes, capture cost, completion and failures.

At each due wake consume ready results and sample monotonic now immediately before `Clock::begin`. Admit a tick only if **now and its scheduled boundary are both strictly before the deadline**. Admission covers one `run_tick` including operator requests and joins: a late wake cannot sneak in an edit on an old tick number. Recheck at finish against the admission deadline, before carrying skips into further play. An admitted tick that overruns is the last: its actions count at admission, not as another interval of play. At or beyond expiry fail closed, even if a result arrives late; no catch-up, new requests or successful stop. A blocked sim must not keep the server open: an independent supervisor watches the same confirmed deadline, closes admission and signals stop on expiry.

On normal stop cease stepping, drain any older image outside the tick, take a final cut including seated players and shutdown time, then join on confirmed completion. Give the drain and final write a finite supervisor deadline even with play stopped. Propagate failure through `Server::stop` to process exit. On terminal error or timeout report the last confirmed cut and exit nonzero; arm a hard process-exit fallback before any potentially blocking cleanup, independent of the worker, runtime and unconditional joins in today's `Server::stop`. Hold the lock until writer termination or process death. Never acknowledge a clean stop early.

## Characters

At the cut use the playing actor's current position and yaw when present, otherwise the last kept row (including a departing seat). Project ended play plus elapsed ticks since take-up using the same addition as `let_go`; only release commits that addition to the live row. Restore unseated. Use current tuning for new kits only.

Keep duration independent of tick rate, in memory and on disk. Store whole seconds plus a canonical fraction with fixed denominator the least common multiple of all integer rates through `MAX_TICK_HZ` (pin with the format). Split elapsed ticks by the current rate, add the remainder in exact units of that denominator, carry whole seconds and saturate only at duration capacity. Use fixed-width limbs sized from the bound, no heap arithmetic; reject out-of-range fractions. Compare full durations for replacement and against the seconds threshold for keeping (equal is kept). Reload never converts old play to new ticks.

Keep a fixed sorted vector of row ids ordered by full fingerprint. Binary search even for repeated takeover probes; insert/remove on creation and replacement, rebuild on load, reject duplicates. The one-off least-played scan for a new key at capacity stays; no seat can lose its row (D-U5OHKI2VEOLJ6MUD). A sorted index trades moves at creation for predictable lookup without hash growth or tombstones.

Retain LAN capacity 256 and newcomer refusal when no row is replaceable. The escape is an offline operator list and explicit removal by full fingerprint under the world lock, validated load and atomic replacement, preserving remaining row order and all other state. No automatic kept-row eviction, active deletion or recovery.

## Policy branches pending STATE's two answers

- **Mobs:** If persisted, size the section by mob room. Split creation from restoration in `Block::allocate`: only creation calls `spawn_content_mobs`. Restore live kind and movement state in actor order after terrain, validating kinds and capacity. Share actor registration and fresh hunt setup with `Sim::spawn_mob`, not its search for a standing position. Use fresh handles, no stale targets. An empty section restores none. If respawning, omit the section and run content placement once against the loaded world on every start; reconcile zombie's assignment.
- **Storage failure:** With retry, report a periodic error and retry at most once at the next free boundary still inside the unchanged deadline, refreshing the returned image with accumulated changes. A second failure or expiry is terminal. With immediate exit, the first error is terminal. Both fail startup or final-write errors without serving or claiming clean shutdown; neither waits in gameplay, resets age on error nor pauses for recovery.
