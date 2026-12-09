# Design

## Problem

`MORK_API_VERSION` (`capi/src/state.rs#MORK_API_VERSION`) is a `u32` counter, bumped by hand
whenever something the generated header gives changes (a record's layout, a constant, a type, a
function). Each branch that touches the header takes main's value plus one, so parallel branches
take the same number, and the lead hands numbers out in merge order.

### Evidence

Read from the history on 2026-12-09 (main at e56d85e). The scripts are scratch files in the
session scratchpad: `U-5S3TCUXKA77RGVJD-walk.sh` (each change on main's first-parent line),
`-merges.sh` (each merge into main) and `-renumber.sh` (every merge in the repo where both sides had
moved the number since their base).

**How often.** Main went from 1 to 21 in five days (2026-12-04 to 12-09), and 18 merges moved it.
15 merges, branch catch-ups included, met a number the other side had also moved. One more
collision is live: `task/pitch` and `task/validate-one-way` both hold 22 while main is at 21.

| step | branches that took it |
|---|---|
| 2 → 3 | instruments (63c30f2), composer (b32adbf) |
| 5 → 6 | draw (04628f0), walk (222d134) |
| 9 → 10 | 039b71f, dig (53d3659), identity (efff329) |
| 11 → 12 | d2c19d6, dig/blocks (d16b5ab), identity-followups (96802c1) |
| 12 → 13 | fit (549210d), identity-followups (8ea4ac8) |
| 18 → 19 | naming-calls (98bfbc2), locomotion (4fa540e), ci-shots (a1b8a0e) |
| 21 → 22 | pitch (fe31d79), validate-one-way (ef69de1) |

The collisions come in bursts that follow how many branches run at once: one or two a day under
serial slices, three per number on 2026-12-08/09 under `parallel: 4`.

**How it was caught.** The 15 settling merges split two ways:

- **10 had the same number on both sides.** git merges two identical edits of a line cleanly, so
  none of them conflicted. In 8 the merger saw it and set a new number inside the merge (a0d0c17,
  cf4f58d, 0607156, 19fa120, aa61246, 4c290a4, 585606b, fe31d79). In 2 the merge kept the shared
  number and was committed stale, and a later commit fixed it: 751c35b (both 7) by cc23754 "Version
  the wire and the C API past walk's", and 534e43e (both 20) by 64deb50.
- **5 had different numbers** and conflicted in git, so a person had to settle the line
  (313d5e8, 033774d, 7a06b19, 80aa8e7, 59d038c).

No tool caught any of them. Each was caught because an agent read the number, and nothing would
have caught a miss: the version check cannot fire inside this repo (below). A forgotten bump is
invisible the same way, because nothing compares the number with the header.

**What it cost.** No defect shipped. The cost is attention and churn:
- every catch-up merge has to be read for the number;
- each collision needs a renumbering, in the merge or in a commit after it (cc23754, 64deb50,
  fe31d79, and 79b74de → ef69de1 within validate-one-way);
- the lead assigns numbers in merge order;
- records and commit messages quote numbers that are stale by the next merge (locomotion's STATE
  says "API version 19").

pitch alone held 19, 20, 21 and 22. No CI run was spent only on a number: each renumbering rode a
catch-up merge that needed its own run anyway.

**How often the header text moves.** 107 non-merge commits touched `capi/src` against the 18
version changes, and `capi/src/ffi.rs` alone carries 263 `///` lines, which cbindgen copies into
the header. This matters to any option that derives the value from the header's text.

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
  same header, so a change in core's types is an API change too. That makes "did I touch the API?"
  hard to judge by hand.
- **The server's handshake does not read it.** The server and the core link mork-core in Rust;
  what crosses processes is `PROTOCOL_VERSION`, with the worldgen version, the content identity and
  the build id (`core/src/announcement.rs`).

In this repo the check can never fire. Every C binary links exactly one Rust static library
(D-25NNWIRHCCKJBMSL), and `scripts/build.sh` regenerates the header (`scripts/header.sh`) and builds
the library from the same checkout before any C compiles, so the header and the library cannot
come from different sources. The check matters only to a client compiled against one header and
linked to a library built from another: a replacement client on a prebuilt core
(D-3HPAQES75JLJC2T7), which does not exist yet. That reader needs three things from the version:
it differs whenever the header differs, it is equal when the header is equal, and init reports a
mismatch. Whether the number is ordered or readable does not matter to it, and the check never
orders versions.

### PROTOCOL_VERSION is a different thing, with higher stakes

It versions the wire between a client's core and a server, both Rust, compared in the hello and
the announcement (`core/src/protocol.rs`, `core/src/announcement.rs`). `MORK_API_VERSION` versions
the in-process seam between C and Rust. They often move in one feature (cc23754, pitch), but
neither implies the other: the naming calls renamed the header and left the wire alone, and the
datagram ceiling changed the wire and left the header alone.

The protocol counter has the same friction, less often but with more at stake. It collided in 3
merges (751c35b, 19fa120, f4b529d). All three had the same number on both sides and merged cleanly
in git, and 751c35b was committed stale. Its check does fire: client and server are separate
processes, often separate builds. The build id is not compared ("a build is not compared",
`core/src/announcement.rs`, the disagreement test). So two builds from colliding branches would
agree to talk and misread each other's messages. It cannot be derived the way the C API can,
because the wire is hand-written codecs with no generated artifact to hash. It is out of scope here
(Harvest).

## Root cause

Two things combine:

1. **The author picks the number, but its place is decided at merge.** A branch cannot know where
   its ABI lands in main's order, because that depends on which branches merge first. Any ordered
   counter written on a branch is a guess, and parallel branches guess alike.
2. **Nothing ties the number to what it describes.** The header is generated from the source on
   every build, so the source is the truth, and the counter is a second, hand-kept copy of one
   fact about it ("which header is this?"). D-25NNWIRHCCKJBMSL refused to commit the header for
   this reason: a copy drifts. The counter is such a copy, with no check.

It was a counter because the foundation (67713c6, 2026-12-04) needed a version on day one, and a
counter is the smallest thing that works for one branch. D-4SQBHPR4NLSROU5T and
B-CIGVZOGUCJ4RVU6V already name "an ABI digest instead of a hand-bumped MORK_API_VERSION", deferred
to the first release. With four parallel branches, the cost has arrived first.

When the ABI changes, the header text changes, and nothing else must change with it. Every item the
rule names (a record's layout, a constant, a type, a function's signature, an enum's values) is in
the header, because the header is what a C compiler sees. A field whose meaning changes under the
same name and type is a contract change only through its doc comment, which the header also
carries (D-3HPAQES75JLJC2T7 makes the header the documented contract).

## Approach

**The build stamps the API digest (named so by the owner; it was the API version): the generated header's checksum, put into the header and the
library by the build that makes both.** (Option E below.) Nothing is committed, nothing is pasted,
and no one assigns a number. `MORK_BUILD_ID` already reaches the core this way (`core/build.rs`,
`core/src/identity.rs#BUILD_ID`).

1. **`scripts/header.sh`** runs cbindgen and its checks as now. It then takes `cksum` of the
   header (POSIX CRC-32, already used by `scripts/build.sh`). It refuses a value of 0, which stands
   for an unstamped library. Before the include guard's closing `#endif` it inserts the define,
   with its doc comment:

   ```c
   /* The digest of what crosses the C API: the checksum of this header, taken by the build that made
      it and the core beside it. A client built against another header gets
      MorkResult_DigestMismatch at init. */
   #define MORK_API_DIGEST 3735928559u
   ```

   The `u` suffix makes it an `unsigned int` in C at any value. Because the checksum is taken
   before the line is inserted, the value never depends on itself.
2. **`scripts/build.sh`** reads the value from the header it has just generated and exports it as
   `MORK_API_DIGEST` beside `MORK_BUILD_ID`, for the one `cargo build` that makes the static
   library. The header stays the only place the value comes from.
3. **`capi/build.rs`** (new, like `core/build.rs`) passes the variable through with
   `cargo::rerun-if-env-changed` and `cargo::rustc-env`. Plain cargo, clippy and test do not stamp,
   so the value is 0 there.
4. **`capi/src/state.rs`**: `pub const MORK_API_DIGEST: u32 = stamped(env!("MORK_API_DIGEST"));`,
   where `stamped` is a small `const fn` that parses the decimal and fails to compile on anything
   else. cbindgen skips this constant (checked below), so the define comes only from header.sh.
5. **An unstamped library fails closed.** Its version is 0, and a stamped header never is, so a C
   client linked against a plain-cargo library always gets `DigestMismatch`. Rust callers (the
   capi and server tests) read the same constant as the library, so they agree with it either way.
6. **Tests**: `capi/tests/c_api.rs` sends `MORK_API_DIGEST.wrapping_add(1)` (the value can be
   `u32::MAX`) and `!MORK_API_DIGEST` in place of 0, because 0 is the unstamped value itself.
7. **Docs and records**:
   - the comment at `capi/src/state.rs#MORK_API_DIGEST` and `capi/src/ffi.rs`
     (`mork_core_footprint`);
   - PILLARS.md, "The core's C API is a contract": "The header is generated by every build, which
     stamps it and the core with the header's checksum as `MORK_API_DIGEST`; init refuses a
     client whose header differs, so the two sides cannot disagree without saying so";
   - D-4SQBHPR4NLSROU5T's consequence "an ABI digest … are backlog" loses the digest;
   - B-CIGVZOGUCJ4RVU6V's note is split: the digest is done, while pinned code values and a
     release-time compatibility scheme stay;
   - a decision record says why (Harvest).

What this does to the cases in the evidence:
- Two branches that change the API differently each build their own value, and nothing in git
  conflicts, because there is no line.
- A merge builds its own header and its own value.
- A forgotten bump cannot happen.
- A stale value cannot be committed, because none is committed.

Checked against cbindgen 0.29.4's source (`src/bindgen/ir/constant.rs`, `Literal::load`, read
through crawl4AI; the pin in mise.toml):
- A const whose value is a call reads the callee as a tuple-struct name and then loads the
  argument. `env!(..)` is a macro expression, which `load` answers with "Unsupported
  expression". cbindgen logs that as a skip and writes nothing, so it agrees with
  L-MBYDBFPQBMMOMQMV.
- An integer literal gets a C suffix only from a Rust suffix (`u32` → `u`, `u64` → `ull`, `i64` →
  `ll`) or when it does not fit `i64` (`ull`). A bare `3735928559` would print bare, and C would
  type it `long`. That is harmless for `api_digest = MORK_API_DIGEST`, but it is why header.sh
  writes the `u` itself.

The coder confirms both on the first generated header: header.sh's existing `#define` scan, and
one `MORK_API_DIGEST` define with a `u` suffix.

E keeps what D-25NNWIRHCCKJBMSL and D-4SQBHPR4NLSROU5T ask of the header: it is generated by every
build and never committed, and no copy of it, or of a fact about it, is committed either. The
version becomes a build parameter of the library, as the build id already is, and nothing builds a
C binary except build.sh.

## Alternatives considered

**E. The build stamps the checksum into the header and the library.** Chosen; see Approach.
- *Cost*: a post-edit of one line in header.sh, a read and an export in build.sh, a 5-line
  `capi/build.rs`, a small `const fn`. The library's version becomes a build parameter, and an
  unstamped build fails closed. A changed header recompiles capi and its dependents, as a changed
  build id recompiles the core.
- *Removes*: number assignment, the lead's merge-order rule, every collision (no line to merge),
  forgotten bumps, stale numbers in records. It also removes the hazard A has with the cbindgen pin
  (below), because both sides always come from one build.
- *Risks*: none of A's conflicts; the doc-comment question is moot, because nobody handles the
  value.
- *Loses*: an API change no longer shows as a diff. That is a release-time property; see A.

**A. The checksum committed as capi's literal, checked by header.sh.** Recommended in the first
draft; lost to E.
- *Cost*: about 10 lines of shell, one literal, the same doc edits.
- *Its merit*: an API change shows as a one-line diff, which a reviewer of a released API wants.
- *Why it lost*:
  - It contradicts root cause 2: the literal is a committed copy of a fact about the uncommitted
    header, and its check catches only a forgotten paste.
  - It does not remove the collisions; it turns all 15 into git conflicts, each settled by
    building and pasting the printed value. Doc comments move the value (263 doc lines in
    ffi.rs, 107 commits to capi/src against 18 version changes), so the line would conflict far
    more often than today.
  - Its catch is later than it looks here: coders validate on CI, the pre-commit hook is opt-in and
    not set in this clone (`core.hooksPath` unset), and a clean auto-merge runs no hook, so a stale
    value is found on CI, not before.
  - The committed value would be the output of the pinned cbindgen. The pin holds only under mise,
    and `scripts/env.sh` supports running outside it. A would need header.sh to refuse any other
    cbindgen; E has no such hazard.
- A's tripwire is worth reconsidering at the first release, with B-CIGVZOGUCJ4RVU6V's compatibility
  scheme.

**B. Keep the counter; a CI check that fails when the header changed without a bump; a written
merge-time rule.** CI would also generate the header at the merge base and compare.
- *Cost*: a second cbindgen run on a second checkout in CI, the rule in AGENTS.md, and the lead
  still assigns numbers.
- *Removes*: the forgotten bump.
- *Lost*: it does not remove the collision. Two branches that both went from 18 to 19 each pass
  against their base and merge cleanly at 19, as 10 of the 15 did.

**C. Drop the number for a layout handshake** (the client passes `sizeof` and `offsetof` of each
`repr(C)` record and the core compares).
- *Cost*: new API surface, listed by hand per type, which is itself a hand copy that drifts.
- *Lost*: it guards less than today. Enum values, constants, a function's arguments and a field's
  meaning have no size.

**D. Keep the counter with a written rule** ("take main's value plus one at catch-up; the lead
renumbers at merge").
- *Cost*: nothing to build.
- *Removes*: nothing; it writes down what the lead already does.
- *Lost*: it keeps the 10 clean same-number merges, 2 of them committed stale, and the forgotten
  bump, and it grows with parallelism.

**F. Delete the version until the first release.** The check cannot fire in this repo today, so
removing the field, the result code and the check costs nothing at run time.
- *Lost under D-3HPAQES75JLJC2T7*: the C API is held now to the standard of a public contract that
  a client we did not write must be able to build on. A seam with no version is not that. Removing
  the version and adding it back later changes `MorkConfig` and the results twice. E keeps the
  guard for less than F's churn.

Set aside inside E and A:
- *Computing the checksum in Rust* (a capi `build.rs` running cbindgen as a library): it adds
  cbindgen and its parser to every build (D-4DCUEZRCVRYPM5K4), moves header generation out of
  the scripts D-25NNWIRHCCKJBMSL chose, and two places would compute one hash.
- *A layout hash over `size_of`/`align_of` in a const fn*: it needs a hand list of types and misses
  enum values and signatures, as C does.
- *Renaming the constant to a digest* (`MORK_API_DIGEST`, `api_digest`): see owner question 3.

## Risks & open questions

- **A plain-cargo static library cannot serve a C client.** This is intended, since it fails
  closed. Nothing links one today: the C test and the clients link build.sh's library, and
  `lint-c.sh` compiles C without linking. A future path that links C must stamp too.
- **Releases.** A replacement client may want compatibility across additive changes once the API
  is "stable once nailed" (D-3HPAQES75JLJC2T7). Neither a counter nor a checksum gives that, since
  both are compared for equality. It stays a release-time design in B-CIGVZOGUCJ4RVU6V, together
  with pinned code values and A's reviewable diff. E does not close it off: a release number can
  sit beside the checksum.
- **The live collision.** pitch and validate-one-way both hold 22. The lead settles that one by
  hand; whichever catches up after E lands drops its number.
- **cbindgen upgrades** reformat the header and move the value. That is correct (the text a client
  compiles against changed), and both sides move together under E.

## Review

The Fable review of the first draft (2026-12-09, through the lead) agreed with the diagnosis and
the direction and rejected recommendation A as written. Each finding:

1. **High, option E missed: accepted.** E is now the Approach, and A is an alternative weighed
   against it. I checked the plumbing against `core/build.rs` and `scripts/build.sh`, and checked
   in cbindgen 0.29.4's `Literal::load` that it skips a const whose value is a call on `env!`. A
   contradicted root cause 2, and its merit (a reviewable diff) moves to the release with
   B-CIGVZOGUCJ4RVU6V.
2. **High, A's cost understated: accepted.**
   - The evidence is restated: 18 merges moved the version, not 19; the 15 collisions are 10 with
     the same number (2 committed stale, 8 fixed inside the merge, 585606b among them, so it was
     not silent) and 5 that conflicted.
   - A turns all 15 into conflicts with a paste, and doc comments move it: 263 `///` lines in
     ffi.rs, 107 commits against 18 changes.
   - "Fails on the branch before CI" was false and is gone: the hook is opt-in and unset here, and
     a clean merge runs none.
   - STATE's purpose said three branches took 22; two hold it, and STATE now says so.
3. **Medium, the pinned cbindgen as committed truth under A: accepted.** It is part of why A
   lost. E has no such hazard, because the header and the library always come from one build.
4. **Medium, records: accepted.**
   - E commits no fingerprint, so it needs no argument under D-25NNWIRHCCKJBMSL or
     D-4SQBHPR4NLSROU5T, and the Approach says so.
   - B-CIGVZOGUCJ4RVU6V's note is split: the digest is done, while code-value pinning and the
     release compatibility scheme stay.
   - D-3HPAQES75JLJC2T7's "stable once nailed" is kept in Risks.
5. **Low, details: accepted.**
   - The test sends `!MORK_API_VERSION` instead of 0, which E needs anyway because 0 is the
     unstamped value.
   - cbindgen prints an unsuffixed literal above `i32::MAX` bare, which C types `long`, so
     header.sh writes the `u` suffix itself.
   - The rewording of PILLARS.md's paragraph is given in the Approach.
6. **Low, delete the version until release: accepted** as option F, rejected under
   D-3HPAQES75JLJC2T7.

The lead's further notes:
- **The PROTOCOL_VERSION backlog item: accepted.** All three of its collisions had the same
  number on both sides and merged cleanly in git, and one was committed stale. Its check fires
  for real between processes, and the build id is not compared, so its stakes are higher. The
  Harvest item says so.
- **The decision record: accepted.** "Version" now names one derived tag (`MORK_API_VERSION`) and
  three hand counters (`PROTOCOL_VERSION`, `WORLDGEN_VERSION`, `STRUCTURAL_SCHEMA`).
- **Doc comments in the checksum** are the lead's detail and moot under E.

### Questions for the owner

1. **Act now, or wait for the first release?**
   - *Now (recommended).* 15 collisions in five days, 2 of them committed stale, and the rate
     grows with parallel branches. E costs about 20 lines and removes the friction. B-CIGVZOGUCJ4RVU6V
     deferred the digest on the foundation's day, before the drive ran four branches at once.
   - *At the first release.* No defect has shipped, and the check cannot fire inside this repo.
     Meanwhile the lead keeps assigning numbers by hand, every catch-up is read for the number, and
     stale values can still be committed.
2. **Stamped by the build (E) or committed and checked (A)?**
   - *E now (recommended).* Nothing to merge, paste or keep equal: the build that makes the header
     makes the library. It needs no exception to "the header is never committed", and it does not
     depend on which cbindgen ran.
   - *A.* An API change shows as a one-line diff, which a released API's reviewers want. But all
     15 collisions become git conflicts settled by a paste, doc edits move the value, a stale value
     is caught only on CI, and the committed value depends on the pinned cbindgen. Worth
     reconsidering as a tripwire at the first release.
3. **Keep the word "version" for a checksum?**
   - *Keep (recommended).* The C contract does not change (pass the header's constant, get
     `VersionMismatch` on disagreement), and "version" already names an equality-compared tag in
     this repo's other versions. The decision record says that "version" now names one derived tag
     and three hand counters.
   - *Rename to digest* (`MORK_API_DIGEST`, `api_digest`, `DigestMismatch`). This is more exact,
     but it renames a field and a result code in the C API, and every record that quotes them,
     for no change in behaviour.

### The owner's call (2026-12-09, drive-calls/2026-12-09-api-version)

1. Now.
2. Stamped by the build (E).
3. Renamed to digest: "being clear and precise is worth the rename. mork owes no-one backwards
   compat". `MORK_API_VERSION` is `MORK_API_DIGEST`, `MorkConfig::api_version` is `api_digest`,
   `MorkResult_VersionMismatch` is `MorkResult_DigestMismatch` (code 8 kept). "Version" still names
   the three hand counters (`PROTOCOL_VERSION`, `WORLDGEN_VERSION`, `STRUCTURAL_SCHEMA`). The
   Approach above uses the new names; the evidence keeps the old one, which is what the history
   says.
