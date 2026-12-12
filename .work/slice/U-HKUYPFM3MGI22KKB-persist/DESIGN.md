# Design

## Problem
A restart must restore one boundary of play. A whole file per chunk replaced independently could return a roof without the character that built it. A correct shutdown alone buys nothing after an abort. The sim owns all mutable state and may neither lend it to a disk thread nor wait for one.

## One world, one commit point

Take an exclusive, nonblocking OS lock on a stable world lock file in the server data folder before inspecting the save; hold it through writer shutdown. This is separate from the key lock and survives replacement of `world.save`. Only an absent committed file means a new world. Create its initial checkpoint before serving, so a first crash cannot reroll its secret. Ignore an abandoned `world.tmp`; reclaim only under the lock. Never promote a draft or reset on a read error.

One bounded binary image, explicit little-endian fields, no native layouts:

- Fixed prefix: magic, save-format version, `WORLDGEN_VERSION`, structural identity from `MorkContentIdentity::of` of the loaded shared content. Then the two seeds, game milliseconds at the cut, clean-stop wall timestamp when applicable, play tick rate and section counts.
- Edited slots in store order: integer chunk coordinates, nonzero version and the entire block array, even if edited back to seed (D-XKHGXTMKAA3T5NQO). Give each store slot its own position for enumeration. No wire diffs, untouched chunks, hashes, light or residency. Rebuild the position index and hashes directly, then recompute sky tops against the complete store and seed with fresh session column versions. Never replay edits to recover versions (D-X64KZJS6PXJEYSZI, D-IS7LJOMNXTXGBNBB).
- Occupied character rows in table order (also the replacement tie break): full fingerprint, integer chunk plus local f32 bits (D-NSOU4ADVCOQXUYOB), yaw, played ticks, every item number and wielded slot. No seat, connection, movement grant or transient actor handle. Mob section subject to the ruling below.
- A checksum over the preceding bytes and exact end of file distinguish a damaged image from a valid one; not a trust credential. Pin a small fixture to the format version.

Read the stable prefix first. Refuse an unknown format before interpreting its body, then compare generator and structural identity separately (D-D6P6OYIFXHKOTV7Z, D-2SMYAVH65PNJUJ37). Never compare build or full handshake digest. Give the operator a plain reason and action (use matching server/content or a separate data folder); log path, field, saved and expected values, never secret material (D-WKXBE4UQWRSC7MZS). Bound counts by the loaded capacities before filling; check lengths, uniqueness, positions, versions including safe next edit, block/item ids, hand, arithmetic and checksum. Refuse corruption or inadequate capacity distinctly, never truncate or overwrite. Publish nothing to peers until the entire load succeeds.

Resolve seeds before building options, store, generation workers or welcome. Content terrain seed and supplied or random secret initialise new worlds only; on restart use both saved values, tell the operator that overrides are creation-only without printing the secret (D-FSLDFU4UE2IYJJPF, D-FM5HROUS7T3JWQNK). Resume at local tick zero with the saved `Day::game_ms` as `game_time_at_start_ms` for both perception and welcome; check narrowing. Sample the scheduler's elapsed periods including skips, even without players. Shutdown wall time is metadata only (D-ACRGUUGY43XFEXGW).

## A cut the writer owns

Size one reusable image in `Block` for the declared edited slots, characters × kit width and any approved mobs, plus dirty marks, index, fixed handoff and codec scratch. Prepare paths and writer resources at start; account for their storage. No growing queue, per-save encoding vector or steady-state path allocation. Count allocations on the writer too, including platform file operations.

The sim hands off at a completed boundary. Refresh only changed whole chunk slots in the returned image; mark on actual edits in the store, including first use, and seed the image on restore. Copy the small character table whole. Transfer exclusive ownership via a fixed slot, clearing captured marks at transfer, not on completion. Edits during writing accumulate for the next image. Only the worker encodes, checksums and writes. It creates a private same-directory draft, writes and syncs it, closes it, atomically replaces the committed name without first removing it, and syncs directory metadata where supported. Return image and result together. An error after replacement is not proof the old name survived. Target a process crash on supported local Linux and Windows filesystems, not recovery from media loss.

This trades bounded sequential writes for one commit point and no orphan collection. At base capacity `max_edited_chunks × size_of::<Blocks>()` is 8 MiB; a fully dirty cut still copies that much. Measure that boundary separately, not just ordinary tick p99. If it misses, spread preparation over ticks with copy-before-next-mutation preserving the cut, not an inconsistent walk of live state.

The scheduler, outside gameplay, requests a cut every server-local content period (10–30 s, base 20 s), advancing from capture, not write completion. Coalesce missed requests while busy and service one at the first free boundary. Track the monotonic time represented by the last successfully published image, not the time its acknowledgement arrived. Start with the initial/restored state at launch. Before admitting more simulated periods check the next boundary against that cut plus 60 s; a late wake must not skip the guard. An in-flight write does not extend it. Proposed failure policy below. Record age, bytes, capture cost, completion and failures. On stop cease stepping, drain any older image outside the tick, take a final cut including seated players and shutdown time, join the writer and propagate failure through `Server::stop` to process exit. Never acknowledge a clean stop early.

## Characters

At the cut use the playing actor's current position and yaw when present, otherwise the last kept row (including a departing seat). Project ended play plus the same saturating elapsed ticks since take-up used by `let_go`; never mutate the baseline on a save. Restore unseated. If local tick rate changed, rescale totals by the rate ratio with wide arithmetic, rounding down to complete ticks; preserve the keep threshold comparison in seconds. Use current tuning for new kits only.

Keep a fixed sorted vector of row ids ordered by full fingerprint. Binary search even for repeated takeover probes; insert/remove on creation and replacement, rebuild on load, reject duplicates. The one-off least-played scan for a new key at capacity stays; no seat can lose its row (D-U5OHKI2VEOLJ6MUD). A sorted index trades moves at creation for predictable lookup without hash growth or tombstones.

## Risks & open questions

Proposals for review, not rulings:

- **Kept table:** retain LAN capacity 256 and the automatic refusal rule. Offer an offline operator list and explicit drop by full fingerprint under the same lock, validated load and atomic replacement, preserving remaining row order. No active deletion or recovery. Alternative: evict the longest-idle kept row automatically, requiring durable last-use ordering and changing the owner's keep-for-good decision.
- **Mobs:** `slice/zombie` STATE assigns persistence to 11b though the milestone names only edits and characters. Include live mobs in actor order, kind and movement state, bounded by mob room; restore through the mob mechanism with fresh handles and no stale player target. Content spawns initialise new worlds only, so removal and desk spawns survive. Alternative: explicitly retain content respawn on each restart and defer mob continuity; reconcile zombie's record. Settle before fixing the tracer format.
- **Storage failure:** stop play and exit unsuccessfully on write error or exhausted loss window, reporting the last confirmed cut. A stuck writer must not hold shutdown forever; give the supervisor a bounded failure exit independent of the worker. Alternative: quiesce and retry with an operator-visible recovery mode, which needs a ruling on the no-pause clock. Continuing to accept edits unbounded cannot meet D-NBS3LU6YPYZ5Y76P.
