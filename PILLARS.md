---
read_if:
  - you are adding or changing a value, a mechanism or a content file, in C or in Rust
  - you are writing or reviewing a doc, a comment or a commit and need the reason behind zero drift
  - you are changing a lint, a check, a CI step or a time budget
  - you are changing how skelly-assets reaches the repository
---

# Pillars

Rules every change is held to, whichever language it is in. Each states its reason, because a rule
without one is followed until it is inconvenient.

## Content holds the values; code holds the mechanisms

A number a designer or a modder might want different, such as a tick rate, a port, a model name or a
rate, is content; the code that uses it is a mechanism. Then a new entry that selects an existing
mechanism needs no code edit, and changing a value needs no rebuild. See `server/src/content.rs`
and `content/server.json`.

Code owns what content cannot be allowed to say: what makes the state impossible, the wire format,
memory safety. It states those bounds and checks content against them at load, as `MAX_TICK_HZ` bounds
`tick_hz`. Content that is missing, unknown or out of bounds is an error at load, never a silent
default at run time: a fallback hides a content mistake as a bug somewhere else, and agents copy the
fallbacks they find. Content files reject unknown fields (`deny_unknown_fields`) for the same reason.

A literal in code is acceptable when it is an impossibility, a unit conversion or a limit of the
mechanism itself, and carries a named constant that says which. Anything else is content.

## Typed moddability

A mod changes content, never code, and every change is typed, checked at load and attributed. The
types live in one place per language: Rust structs with `serde` on the server, and the core's C API
for the client, whose structs and result codes are generated from the Rust source by cbindgen so the
two cannot disagree. A mod states only what it changes; restating content to change part of it freezes
the base as of that writing and is a defect in the mechanism, not in the mod.

The C client never parses content itself. It asks the core, which validates it once, in Rust.

## Zero drift

A sentence a code change can make false, without anyone touching it, will eventually be false, and
readers act on it. So code, tests and types hold what and how, and prose holds only why and when.

- Cue code by path and symbol, not by copying it into a doc.
- Replace superseded text; do not append amendments to it.
- Generated artifacts are never committed: the C header is generated into the build folder from the
  Rust source (`scripts/header.sh`), so it cannot be stale.
- Where two files must agree, a test says so. The skelly-assets pin must equal what content names
  (`tools/assets/tests/pin.rs`).
- Every commit keeps `.work/` current; a unit's records are deleted when it finishes, and what lasts
  is a decision or a learning.

## Static analysis

Each defect a tool can find is found before a test or a player finds it, and the check that finds it
runs before every commit (`mise run check`, through `.githooks/pre-commit`, which `mise run setup` says how to enable) and again in CI. The check has a time budget
(`CHECK_BUDGET_SECONDS` in `mise.toml`) and fails past it: a check that is slow gets skipped.

Rust: `cargo fmt`, and clippy with `-D warnings` and the workspace lints in `Cargo.toml`. `unsafe` is
denied by default; the few modules that must have it (the core's `ffi`, `state` and `ring`) allow it at
their top with the reason, and every block carries a `SAFETY` comment (`undocumented_unsafe_blocks`).
The server forbids it outright (`#![forbid(unsafe_code)]`).
`unwrap` and `todo!` are denied outside tests, so a failure path is written, not deferred. Panics abort
through the crash log (`core/src/panic_hook.rs`) rather than unwind across the C boundary.

C: every source compiles with `-std=c17 -Wall -Wextra -Wpedantic -Werror`, and passes gcc's
`-fanalyzer`, which finds leaks, double frees and null dereferences across calls (`scripts/lint-c.sh`).
The suite runs the client under ASan and UBSan. C has no type system to stop a call to `strcpy`, so
`client/banned-functions.txt` does, and `client/approved-headers.txt` keeps the platform surface a
short, deliberate list. Third-party C (sokol) is compiled apart, with its own flags, and is never
held to these.

Shell and CI: shellcheck on every script, actionlint on the workflow.

A lint is turned off at the narrowest place that needs it, with the reason beside it: a line, or a
module for `unsafe`. A whole workspace opts out only of a lint whose findings are noise everywhere, as
`Cargo.toml` does for four pedantic ones, and says why.

## Pinned assets

The art comes from a skelly-assets release, named by content and pinned by `assets/skelly-release.json`:
tag, the commit the tag points at, the manifest's digest and each pack's digest. A moved tag, a changed
download or a content edit that outruns the pin is an error. Downloads are cached by digest
(`tools/assets`), so a hit needs no network and one release never overwrites another's files.

## The cycle stays lean

The suite stays under 120 s (`TEST_BUDGET_SECONDS`), because a suite that is long is run less, and the
CI timeout is about twice the time a clean clone takes. A budget is raised on purpose, in review, with the reason,
never by drift.
