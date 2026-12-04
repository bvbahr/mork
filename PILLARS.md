---
read_if:
  - you are adding or changing a value, a mechanism or a content file, in C or in Rust
  - you are writing or reviewing a doc, a comment or a commit and need the reason behind zero drift
  - you are changing a lint, a check, a CI step or a time budget
  - you are changing how skelly-assets reaches the repository
---

# Pillars

Rules every change is held to, whichever language it is in. Each states its reason and names the
file that enforces it, because a rule without a reason is followed until it is inconvenient, and a
fact copied out of its enforcing file is wrong the day that file changes.

## Content holds the values; code holds the mechanisms

A number a designer or a modder might want different is content; the code that uses it is a
mechanism. Then a new entry that selects an existing mechanism needs no code edit, and changing a
value needs no rebuild. The content types and their bounds are in `core/src/content.rs`; the files
are under `content/`.

Code owns what content cannot be allowed to say: what makes the state impossible, the wire format,
memory safety. It states those bounds and checks content against them at load. Content that is
missing, unknown or out of bounds is an error at load, never a silent default at run time: a
fallback hides a content mistake as a bug somewhere else, and agents copy the fallbacks they find.

A literal in code is acceptable when it is an impossibility, a unit conversion or a limit of the
mechanism itself, and carries a named constant that says which. Anything else is content.

## Typed moddability

A mod changes content, never code, and every change is typed, checked at load and attributed. The
types live in one place per language, and the C client's are generated from the Rust source so the
two cannot disagree (`scripts/header.sh`). A mod states only what it changes; restating content to
change part of it freezes the base as of that writing and is a defect in the mechanism, not in the mod.

The C client never parses content itself. It asks the core, which validates it once, in Rust.

## Zero drift

A sentence a code change can make false, without anyone touching it, will eventually be false, and
readers act on it. So code, tests and types hold what and how, and prose holds only why and when.

- Cue code by path and symbol, not by copying it into a doc. Counts, lists, flags and durations
  belong to the file that enforces them.
- Replace superseded text; do not append amendments to it.
- Generated artifacts are never committed, so they cannot be stale.
- Where two files must agree, a test says so.
- Every commit keeps `.work/` current; a unit's records are deleted when it finishes, and what lasts
  is a decision or a learning.

## Static analysis

Each defect a tool can find is found before a test or a player finds it, so the check runs before
every commit and again in CI (`mise-tasks/check`, `.githooks/pre-commit`, `.github/workflows/ci.yml`).
It has a time budget, enforced where it runs, because a check that is slow gets skipped.

What each language is held to is configured, not described: Rust in `Cargo.toml` and
`clippy.toml`, C in `scripts/lint-c.sh` and the lists under `client/`, shell and CI by the tools
`mise-tasks/check` runs. Memory safety is the reason `unsafe` and the C banned-function list exist:
Rust denies `unsafe` except in modules that say why at their top, and C has no type system to stop a
bad call, so a list does. Third-party C is compiled apart and is not held to these.

A lint is turned off at the narrowest place that needs it, with the reason beside it. A whole
workspace opts out only of a lint whose findings are noise everywhere, and says why where it does.

## Pinned assets

The art comes from a skelly-assets release, named by content and pinned by `assets/skelly-release.json`
so that a moved tag, a changed download or a content edit that outruns the pin is an error, not a
surprise in play. Downloads are cached by digest (`tools/assets`), so a hit needs no network and one
release never overwrites another's files.

## The cycle stays lean

A suite that is long is run less, so the suite has a budget that counts the tests and not the builds
before them (`scripts/budget.sh`, `mise.toml`). A budget is raised on purpose, in review, with the
reason, never by drift.
