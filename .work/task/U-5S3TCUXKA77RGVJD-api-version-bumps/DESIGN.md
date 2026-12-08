# Design

## Problem

`MORK_API_VERSION` (`capi/src/state.rs#MORK_API_VERSION`) is a `u32` counter, bumped by hand
whenever something the generated header gives changes (a record's layout, a constant, a type, a
function). Each branch that touches the header takes main's value plus one, so parallel branches
take the same number, and the lead hands numbers out in merge order.

### Evidence

Read from the history on 2026-12-09 (main at e56d85e). The scripts are scratch files:
`U-5S3TCUXKA77RGVJD-walk.sh` (each change on main's first-parent line), `-merges.sh` (each merge
into main) and `-renumber.sh` (every merge in the repo where both sides had moved the number since
their base).

**How often.** Main went from 1 to 21 in five days (2026-12-04 to 12-09) over 19 merges that
moved it. 15 merges, branch catch-ups included, met a number the other side had also moved, and a
16th collision is live: `task/pitch` and `task/validate-one-way` both hold 22 on a main of 21.
Commits that took the same step from the same value on different branches:

| step | branches that took it |
|---|---|
| 2 → 3 | instruments (63c30f2), composer (b32adbf) |
| 5 → 6 | draw (04628f0), walk (222d134) |
| 9 → 10 | 039b71f, dig (53d3659), identity (efff329) |
| 11 → 12 | d2c19d6, dig/blocks (d16b5ab), identity-followups (96802c1) |
| 12 → 13 | fit (549210d), identity-followups (8ea4ac8) |
| 18 → 19 | naming-calls (98bfbc2), locomotion (4fa540e), ci-shots (a1b8a0e) |
| 21 → 22 | pitch (fe31d79), validate-one-way (ef69de1) |

The collisions come in bursts that track how many branches run at once: one or two a day under
serial slices, three per number on 2026-12-08/09 under `parallel: 4`.

**How it was caught.** Not by any tool. Two different numbers on one line make a git conflict, so
a person settles it. The same number on both sides merges cleanly, and git keeps it, so two
different ABIs then share one number. That happened three times:

- 751c35b (sky catching up with walk): both 7, kept 7; cc23754 "Version the wire and the C API
  past walk's" moved it to 8 a minute later, PROTOCOL_VERSION with it (it had collided the same
  way, 6 and 6).
- 534e43e (pitch catching up with ci-shots): both 20, kept 20; 64deb50 moved it to 21 by hand,
  "main is at 20 since task/ci-shots; 21 is its plus one". naming-calls-2 had taken 21 meanwhile,
  so fe31d79 moved pitch to 22, which validate-one-way had taken too.
- 585606b (naming-calls-2 catching up with ci-shots): "ci-shots took 20 on main and this branch's
  renames had 20, so git kept 20 cleanly"; the merge set 21 by hand.

Each was caught by the agent reading the number, and nothing would have caught a miss: the version
check cannot fire inside this repo (below). A forgotten bump is invisible the same way: nothing
compares the number with the header.

**What it cost.** No defect shipped. The cost is attention and churn: a catch-up merge that must
be read for the number, a renumbering commit or merge note per collision (cc23754, 64deb50,
fe31d79, 79b74de → ef69de1 within validate-one-way), the lead's merge-order assignment, and
numbers quoted in records and commit messages that are stale by the next merge (locomotion's
STATE says "API version 19"). pitch alone held 19, 20, 21 and 22. CI was not rerun only for a
number: each renumbering rode a catch-up merge that needed its own run anyway.

### What the version guards, and who reads it

- **The core** reads it once: `footprint` returns `VersionMismatch` when `MorkConfig::api_version`
  differs (`capi/src/state.rs#footprint`); init runs footprint first. Only equality matters; no
  code orders versions.
- **The C client** reads it from the header (`client/src/launch.c`, `.api_version =
  MORK_API_VERSION`) and has no other check.
- **Tests**: `capi/tests/c_api.rs` sends `MORK_API_VERSION + 1` and 0 and expects the mismatch;
  `server/tests/support/mod.rs` passes it through. Neither cares about the value.
- **The header**: the constant is a literal in capi, so cbindgen writes it as `#define
  MORK_API_VERSION n` (L-MBYDBFPQBMMOMQMV). `parse_deps` brings mork-core's `repr(C)` types into the
  same header, so a change in core's types is an API change too, which makes "did I touch the
  API?" hard to judge by hand.
- **The server's handshake does not read it.** The server and the core link mork-core in Rust;
  what crosses processes is `PROTOCOL_VERSION`, with the worldgen version, the content identity and
  the build id (`core/src/announcement.rs`).

In this repo the check can never fire: every C binary links exactly one Rust static library
(D-25NNWIRHCCKJBMSL), and `scripts/build.sh` regenerates the header (`scripts/header.sh`) and
builds the library from the same checkout before any C compiles. The header and the library
cannot come from different sources. The check matters only to a client compiled against one
header and linked to a library built from another: a replacement client on a prebuilt core
(D-3HPAQES75JLJC2T7), which does not exist yet. For that reader the version needs three
properties: it differs whenever the header differs, it is equal when the header is equal, and the
init check reports a mismatch. Whether the number is ordered or readable does not matter to it,
and the check never orders versions.

### PROTOCOL_VERSION is a different thing

It versions the wire between a client's core and a server, both Rust, compared in the hello and
the announcement (`core/src/protocol.rs`, `core/src/announcement.rs`), and the player sees its
decline. `MORK_API_VERSION` versions the in-process seam between C and Rust. They often move in
one feature (cc23754, pitch), but neither implies the other: the naming calls renamed the header
and left the wire alone, and the datagram ceiling changed the wire and left the header alone. The
protocol counter has the same friction, smaller: 3 settling merges against the API's 15, one of
them silent (751c35b). It cannot be derived the same way, because the wire is hand-written codecs
with no generated artifact to hash. It is out of scope here (Harvest).

## Root cause

Two things combine:

1. **The number is a name the author picks, but what it names is decided at merge.** A branch
   cannot know its ABI's final position in main's order, because that depends on which branches
   merge first. Any ordered counter written on a branch is therefore a guess, and parallel
   branches guess alike.
2. **Nothing ties the number to what it describes.** The header is generated from the source on
   every build, so the source is the truth, and the counter is a second, hand-kept copy of one
   fact about it ("which header is this?"). D-25NNWIRHCCKJBMSL refused to commit the header for
   this reason: a copy drifts. The counter is such a copy, with no check, so neither a collision
   nor a forgotten bump is caught.

It was a counter because the foundation (67713c6, 2026-12-04) needed a version on day one, and a
counter is the smallest thing that works for one branch. D-4SQBHPR4NLSROU5T and
B-CIGVZOGUCJ4RVU6V already name "an ABI digest instead of a hand-bumped MORK_API_VERSION" as the
replacement, deferred to the first release. With four parallel branches, the cost has arrived
before the release.

When the ABI changes, the header text changes, and that is all that must change with it. Every
item the rule names (a record's layout, a constant, a type, a function's signature, an enum's
values) is in the header, because the header is what a C compiler sees. A change the header does
not show, such as a field whose meaning changes under the same name and type, is a contract change
only through its doc comment, which the header also carries (`documentation` is on by default;
D-3HPAQES75JLJC2T7 makes the header the documented contract).

## Approach

**Derive the version from the header, and check it where the header is made.** (Option A below.)

- `MORK_API_VERSION` stays a literal in `capi/src/state.rs`, because cbindgen exports only literals
  (L-MBYDBFPQBMMOMQMV). Its value becomes the header's checksum: POSIX `cksum` (CRC-32, already
  used by `scripts/build.sh`) of the generated header with its own `#define MORK_API_VERSION` line
  removed. Removing that one line keeps the value from depending on itself.
- `scripts/header.sh`, which every build and `mise run check` (through `scripts/lint-c.sh`) run,
  computes the checksum after its other checks and compares it with the value in the header. A
  mismatch removes the header and fails, as its other checks do, and prints the line to write:
  `header: the C API changed; set MORK_API_VERSION in capi/src/state.rs to <n>`. The build does not
  write the source itself: a build that edits what it builds from would make the check pass on
  whatever it found.
- The rest stays: the field `api_version`, `MorkResult_VersionMismatch`, the equality check in
  `footprint`, and the C client's line. The C contract is unchanged: pass the header's constant,
  get an error on disagreement.

The sketch of the check, for the coder (not run):

```sh
# The version is the header's own checksum, so a client and a core built from different headers
# always disagree, and parallel branches never pick the same number for different APIs.
stated=$(sed -nE 's/^#define MORK_API_VERSION ([0-9]+)$/\1/p' "$header")
derived=$(grep -v '^#define MORK_API_VERSION ' "$header" | cksum | cut -d' ' -f1)
if [ "$stated" != "$derived" ]; then
    rm -f "$header"
    echo "header: the C API changed; set MORK_API_VERSION in capi/src/state.rs to $derived" >&2
    exit 1
fi
```

What this does to the three cases:

- **Two branches change the API differently** from one base: their checksums differ, so the line
  conflicts in git. The merger takes either side, the build prints the right value, and writing it
  settles the conflict. No one assigns numbers, and merge order does not matter.
- **Two branches make the same change**: same header, same checksum, a clean merge, and a correct
  one.
- **A forgotten update, or a stale value after a clean merge** (one side changed docs, the other a
  type): the merged header matches neither side's checksum, so check and build fail on the branch
  before CI, and CI fails if they ran nowhere else.

The change is small and one coder can make it in one commit: header.sh's check; the literal set to
the current checksum; the comment at `capi/src/state.rs#MORK_API_VERSION` and `capi/src/ffi.rs`
(`mork_core_footprint`); `capi/tests/c_api.rs` sends `MORK_API_VERSION.wrapping_add(1)`, because
the value can now be `u32::MAX`; PILLARS.md's "The core's C API is a contract" says the version is the
header's checksum; D-4SQBHPR4NLSROU5T's consequence and B-CIGVZOGUCJ4RVU6V's note on the digest
are settled; a decision record says why (Harvest).

## Alternatives considered

**A. Checksum of the generated header, committed as the literal and checked by header.sh.**
Chosen. Cost: about 10 lines of shell, one literal, the doc and record edits above; no new tool
(cksum is POSIX and already used) and nothing measurable added to a build, since the header is
generated anyway. Removes: number assignment, the lead's merge-order rule, silent same-number
merges, forgotten bumps, stale numbers in records (a checksum invites no one to quote it). Risks:
any change to the header's text moves it, doc comments and a cbindgen upgrade included, so the line
conflicts a little more often than the ABI changes, and a replacement client is told "mismatch"
after a doc-only change (acceptable for an equality check before any release; the open question
below offers the stricter form). A 32-bit checksum lets two different headers share a value once
in about 4 billion pairs, far below the human error it replaces. The value cannot say "newer" or
"older", which nothing reads today.

**B. Keep the counter; a CI check that fails when the header changed without a bump; a written
merge-time rule.** CI would generate the header at the merge base as well and compare. Cost: a
second cbindgen run on a second checkout in CI, the rule in AGENTS.md, and the lead still assigns
numbers. Removes the forgotten bump. Does not remove the collision: two branches that both bumped
from 18 to 19 each pass against their base, merge cleanly at 19, and the check on main sees "header
changed and number changed" relative to the base before them. Catching that needs the check to
compare against main's previous header on every merge, which is A's guarantee with more machinery.
Lost.

**C. Drop the number for a layout handshake** (the client passes `sizeof` and `offsetof` of each
`repr(C)` record, or a table of them, and the core compares). Cost: a new API surface listed by
hand per type, which is itself a hand copy that drifts. It guards less than today: enum values,
constants, a function's arguments and a field's meaning have no size. A renamed field with the
same layout passes, which is harmless in binary but is what a replacement client trips over when
it recompiles. Lost: it weakens what the version guards.

**D. Keep the counter with a written rule** ("take main's value plus one at catch-up; the lead
renumbers at merge"). Cost: nothing to build. Removes nothing; it writes down what the lead already
does. It keeps the silent same-number merge (three cases) and the forgotten bump, and it scales
with parallelism, which is rising. Lost: it is a shortcut whose cost grows with the drive.

Considered and set aside inside A:

- *Computing the checksum in Rust* (a capi `build.rs` running cbindgen as a library) would let the
  Rust side compute the value itself without a committed literal. It adds cbindgen and its parser to
  every build's dependencies (D-4DCUEZRCVRYPM5K4) and moves header generation out of the scripts
  D-25NNWIRHCCKJBMSL chose, and the value would still have to reach the header, which cbindgen
  only writes from literals. Two places would compute one hash. Lost.
- *A layout hash over `size_of`/`align_of` in a const fn*: needs a hand list of types and misses
  enum values and signatures, as C does. Lost.
- *Renaming the constant to a digest* (`MORK_API_DIGEST`, `api_digest`): more exact, since the
  value is no longer counted. It renames a C field and a result code for every client, and
  "version" already means an equality-compared tag in this repo's other three versions, so A keeps
  the name. This is an owner call on words (D-WBK5FRXWG7ZVCJJW).

## Risks & open questions

- **Doc comments in the checksum (owner call).** A hashes the header as generated, comments
  included, so a doc-only edit moves the version. The alternative strips comments before hashing,
  through a second cbindgen run with `documentation = false` or a filter over cbindgen's `/* */`
  layout, so that only what a compiler sees counts. Lean: keep the comments in. The header is the
  documented contract (D-3HPAQES75JLJC2T7), a comment that changes meaning is a contract change,
  and one rule with no filter is the simpler mechanism. Before a release a false mismatch costs
  nothing.
- **Releases.** When the API is "stable once nailed", replacement clients may want compatibility
  across additive changes, which neither a counter nor a checksum gives today (both are equality).
  That is a release-time design, B-CIGVZOGUCJ4RVU6V's "at the first release", and A does not close
  it off: a release number can sit beside the checksum.
- **cbindgen upgrades** reformat the header and move the value. That is correct (the text a client
  compiles against changed), and it happens with the pinned upgrade in mise.toml, in one commit.
- **The live collision.** pitch and validate-one-way both hold 22 now. The lead settles that one by
  hand. If A lands first, the next catch-up of each takes the derived value instead.
- **cksum's portability.** It is POSIX and runs where header.sh runs (Linux hosts and CI; the
  Windows job cross-builds on Linux). It gives the same CRC everywhere, which a `sha256sum` cut
  would also give, but `cksum` already prints a decimal `u32`.
