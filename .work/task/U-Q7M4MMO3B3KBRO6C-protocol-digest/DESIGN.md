# Design

## Problem

`PROTOCOL_VERSION` (`core/src/protocol.rs`, 13 on main at 8ecdf3a) is a `u32` counter, bumped by
hand with every change to the wire. The client's core sends it in `Hello`, the server's core in
`Announce`, and either declines a peer whose number differs (`Decline::ProtocolVersion`,
`MorkAnnouncement::protocol_disagreement`). It has the API counter's flaw (L-QX5IJODVWULNBLJC):
a branch cannot know where its change lands in main's order, so parallel branches take the same
next number, and git merges two identical edits of the line cleanly. It collided in 3 merges
(751c35b, 19fa120, f4b529d), all of that kind, and 751c35b was committed stale.

Unlike the C API's check, this one fires for real: a client and a server are separate processes and
often separate builds. The build id is told, never judged (D-SD7M4DRPYS7VCG7N). So two builds from
branches that collided would agree to talk and misread each other's bytes, and a forgotten bump
does the same with no collision at all.

The C API's remedy (D-MCHY5XMDLE43RFHO) was the checksum of the generated header. The wire has no
generated artefact: its messages are hand-written codecs, `Message::encode_into` and
`Message::decode` with their helpers in `core/src/protocol.rs`, the chunk payload in
`core/src/world/codec.rs`, the column heights payload in `core/src/world/sky.rs`, and the hashes
the digests compare in `core/src/world/hash.rs` and `sky.rs`.

### What moved the counter

Each of the 10 changes on main's first-parent line that moved the number after the first two
(which made it) changed
`protocol.rs` (scratch `U-Q7M4MMO3B3KBRO6C-bumps.sh`). Some changed the wire only through it
(datagram-ceiling, pitch); others also changed `net/` (input-stream: a new stream, whose session
`protocol.rs`'s module doc describes). On main, 30 non-merge commits touched `protocol.rs` against
14 that moved the number; `world/codec.rs` 4, `world/sky.rs` 6 (`-churn.sh`).

## Approach

**The wire's identity is `PROTOCOL_DIGEST`, a `u64` the compiler derives from the source text that
lays the messages out; a golden test pins every message's encoding in that same text, so a layout
change made anywhere else must edit it too.** Nobody assigns a number, nothing is stamped, and plain
cargo builds carry the real value.

1. **The digest.** In `core/src/protocol.rs`:

   ```rust
   pub const PROTOCOL_DIGEST: u64 = source_digest(&[
       include_bytes!("protocol.rs"),
       include_bytes!("world/codec.rs"),
       include_bytes!("world/hash.rs"),
       include_bytes!("world/sky.rs"),
   ]);
   ```

   `source_digest` is a `const fn`: FNV-1a through `world::hash::fnv1a_step`, the step "every digest
   the two ends compare is built from", over each text with a NUL after it, skipping `\r`, so a
   checkout that ends lines with CR LF gives the value one with LF does. `include_bytes!` makes cargo
   recompile the core whenever one of the files changes, with no `build.rs`, no environment variable
   and no stamp. The text includes the constant's own expression, never its value, so it does not
   depend on itself.

   Every byte counts, comments and tests included, as with the header's checksum. That is
   conservative: two builds whose `protocol.rs` differs only in a comment refuse each other. The
   comments are where the session's meaning is written (which stream carries what, what a field
   means), and a change there is the only trace some protocol changes leave in these files
   (input-stream), so a narrower digest would miss them.

2. **The golden pin.** The four files do not hold every fact the layout depends on: a type's width
   (`MorkBlockId`, `ChunkPos`) or a bound (`MORK_MAX_ASSET_PACKS`, `MORK_BUILD_ID_BYTES`, `MAX_Y`)
   lives elsewhere. A new test in `protocol.rs`,
   `every_message_is_pinned_so_that_a_change_to_the_wire_moves_its_digest`, folds the encodings of
   the existing `samples()` (which hold one or more of every tag; the test asserts that each tag is
   there) with `fnv1a_step` and compares the result with a literal, as
   `worldgen_is_pinned_across_builds` pins `WORLDGEN_VERSION`'s terrain. A change that moves any
   byte of any sample fails it; the fix re-pins the literal, which is in `protocol.rs`, so the digest
   moves with it. No file list has to be complete for layout; it only has to hold the meaning.

3. **The handshake carries the digest.** `Message::Hello { protocol_digest: u64 }`,
   `MorkAnnouncement::protocol_digest: u64`, compared for equality as the number was. The
   announcement's wire order keeps the build id first and the digest second. In the `repr(C)` record
   the digest moves after the three `u32`s, so that it sits on an 8-byte boundary with no padding
   (20 bytes of build id, three `u32`s, then the `u64`s).

   `Hello` grows from 4 to 8 bytes and the announcement by 4, so the layout the ALPN names changes:
   `ALPN` becomes `mork/handshake2` and its golden test follows. A peer on `handshake1` fails to
   connect, once (D-HH3NYQT5LVTDT3SP's consequence). It would be declined anyway, because a counter
   of 13 never equals a digest.

4. **One term.** "Version" names only the hand counters (D-MCHY5XMDLE43RFHO); this one is not one
   any more. `PROTOCOL_VERSION` becomes `PROTOCOL_DIGEST`, the field `protocol_digest`, the decline
   `Decline::ProtocolDigest` (C: `MorkDecline_ProtocolDigest`, code 1 kept), its content key
   `protocol_digest` and its UI name `protocol-digest` (`content/ui/types.luau`,
   `client/src/ui_view_model.c`), the test helper `hello_as_version` `hello_with_digest`. The words
   a player reads stay as they are: "another version of the game's network protocol" is what the
   player needs to hear, and content owns them.

5. **What the test of criterion 2 shows.** A test in `protocol.rs` asserts that
   `source_digest` over this build's texts is `PROTOCOL_DIGEST`, so the constant is that function of
   those files, and that the same texts with one message definition changed
   (`Hello`'s `protocol_digest: u64` read as `u32`) give another value, while a text with `\r\n`
   for `\n` gives the same one. The scenario tests in `server/tests/scenarios/handshake.rs` already
   show that a peer with another value is declined at the hello and at the announcement; they move
   to the digest.

What this does to the cases in the evidence:
- Two branches that each change the wire each derive their own digest; a merge derives a third.
  Nothing in git conflicts, because there is no line.
- A forgotten bump cannot happen; a stale number cannot be committed.
- A layout change made outside the four files fails the pin, whose re-pin moves the digest.

## Alternatives considered

**B. Compare the build id in the announcement.** Declines every pair of builds from different
commits, or both "dev". It reverses D-SD7M4DRPYS7VCG7N ("never declines a join"), which held that
declining on the commit splits players over changes that cannot affect play, and two unstamped
builds would both say "dev" and agree whatever their wire. Barring different commits from talking
is the product call the brief reserves for the owner; it is not needed to fix the collision.

**C. A behavioural digest only: hash the encodings of the samples at run time.** Exact for layout;
comments and tests never move it. It misses every change that leaves the sample bytes alone: a
decoder's new bound, a field's new meaning, a new stream (input-stream would have passed unseen),
and the payload codecs, whose bytes the samples carry opaque. Kept as the pin (Approach 2), where
its exactness backs the text digest instead of replacing it.

**D. The digest in `core/build.rs`, from the files on disk.** The same value at more cost: a build
script that reads sources, `rerun-if-changed` lines that are a second list to keep in step, and a
second way of compiling the same function for the test. `include_bytes!` in a `const fn` does it in
the crate, with cargo's own dependency tracking.

**E. Stamp it from the build scripts, as `MORK_API_DIGEST`.** Plain cargo builds (tests, every
`cargo run` of a server) would carry 0 and agree with each other whatever their wire: fail-open,
where the C API's 0 fails closed because a stamped header never matches it. The wire's digest must
be right in every build, so the compiler derives it.

**F. The whole core's source.** Simpler to state, but nearly every commit touches the core (183 on
main against 30 to `protocol.rs`), so it all but compares the commit, which is B.

**G. Keep the counter, with a CI check or a merge-time rule.** As for the API (its options B and
D): a check that the number moved with the wire still lets two branches that both went 13 → 14
merge cleanly at 14, and a rule writes down what the lead already does.

Set aside inside the approach:
- *`u32`, to keep the ALPN.* A CRC-32 or a fold of the FNV-1a would leave `Hello` at 4 bytes. The
  wire's other digests (chunk and column hashes, both content identities) are 64-bit FNV-1a, and the
  ALPN moves once whichever is chosen's first merge lands; `u64` keeps one family on the wire.
- *Stripping comments or tests before hashing.* It needs a Rust lexer in a `const fn` (strings
  hold `//`), and the comments carry meaning (Approach 1).

## Risks & open questions

- **Meaning outside the four files.** A change in `net/` that changes the session (a stream, an
  order) without touching `protocol.rs`'s description of it is not caught by either guard. The
  module doc of `protocol.rs` is where the session is described, and its doc comment on
  `PROTOCOL_DIGEST` says that a change to the session is written there; reviews hold it.
- **More refusals than the counter made.** Builds whose `protocol.rs` differs only in a comment or a
  test refuse each other: about twice as often as the number moved. The owner's demo client and server
  are built from one commit, and mork owes no backwards compatibility
  (AGENTS.md), so the cost falls on nobody today.
- **Const evaluation cost.** About 90 KB of text folded at compile time, a few hundred thousand
  steps, under rustc's `long_running_const_eval` lint (2 million); a `protocol.rs` several times
  larger would meet it, and the lint says so at compile time.
- **Releases.** Equality is all the handshake needs; compatibility across additive changes is
  release-time design, with the API's (B-CIGVZOGUCJ4RVU6V).
