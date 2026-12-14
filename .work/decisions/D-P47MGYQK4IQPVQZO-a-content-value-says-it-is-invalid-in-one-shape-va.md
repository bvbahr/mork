---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you add or change a count check in a loader outside content
  - you add or change a content type or a check on a content value
  - you name a function that judges whether a value is valid
refs:
  - core/src/content/mod.rs#validate_file_name
  - core/src/content/mod.rs#is_plain
  - core/src/content/assets/validate.rs#validate_release
  - core/src/actors/rig.rs#resolve_pose_clip
  - core/src/actors/rig.rs#positive
  - core/src/actors/doll.rs#resolve_rig
  - core/src/actors/rigs.rs#load_mob
  - core/src/world/block.rs#MorkBlockTable
  - server/src/server.rs#start
  - core/src/content/mod.rs#at_least
  - core/src/content/mod.rs#Content
  - core/src/content/mod.rs#between
  - core/src/content/mod.rs#validate_entry_key
  - core/src/content/habitus.rs#validate_against_tick
  - core/src/content/actors/validate.rs#validate_against_tick
  - core/src/content/player_text.rs
  - core/src/content/mod.rs#validate_sha256
---

# D-P47MGYQK4IQPVQZO A content value says it is invalid in one shape: validate, validate_against, or a free validate_<noun>

## Context
Content values said they were invalid in several shapes: `validate()` returning a Result, `fault()` returning an Option on the block table, free `check_*` functions on repr(C) structs, and `check_for_tick` taking its other value as an argument. A reader could not tell from a name whether it validated, and every new content type picked a shape anew. task/validate-one-way (U-GWO54BGVJROQGWDS) folded them into one.

## Decision
- A content struct checks itself with `validate(&self)` returning `Result<(), String>`. Its message names only its own fields, and the caller adds the prefix.
- A check that needs another value is `validate_against_<that>`.
- A bare value (a key, a file name, a release, a text, bytes) has a free `validate_<noun>` that returns the whole message; numbers use `between`, `within` (from 1, never `between` from 1) or `at_least` (no upper end, never the type's maximum as `most`), and a count of entries is a number, named by its list's field; a list that must not be empty is a count, never refused in words of its own. A text's length is no count: the text's own check words it. Bare values held to one rule share it as a predicate (is_plain: a file name, a release), and each keeps its own validate_<noun> for the message.
- A table of player texts names a field by the field itself (`named_text!`), not by a hand-kept list or the variant that selects it.
- A typed bare value validates on construction through `serde(try_from)` and has no validate of its own.
- "check" is the pump's word and names no validation.
- Loaders outside content keep their own error type under the same names (`Doll::validate_eye_height` returns `LoadError`) and judge counts through the same helpers, `within` and `at_least`, mapping the reason into their error behind the clip's, the file's or the kind's prefix (`clip <name>: frames 0 is outside 1..`, `<rig path>: bones 65 is outside 1..=64`, `<name>: bones 65 is outside 1..=64`). A value a pose divides by keeps the loaders' `positive`, which returns the value: it refuses 0 and the infinities, an open lower end and finiteness that no helper states. A content value whose check lives outside core/src/content (`MorkBlockTable::validate`, `MorkBlock::validate`, `MorkShape::validate`) uses the helpers too, and its caller adds the prefix (`Server::start`; the client's palette is built from the shared content its load checked, `SharedContent::table`). For a value content already checks, a loader or tool calls content's check under its own error type rather than copy its rule (the pin's file names through validate_file_name, its tag through validate_release and its digests through validate_sha256, as PinError::Invalid). The stamp, a loader outside content, judges a folder against content by `Stamp::validate_against_assets`, under this record's names.
- A config the C caller supplies that fails validation is `MorkResult::BadArgument`; an entry point that loads invalid content from disk returns `MorkResult::BadContent` and writes the reason to `why` (overarching review 7).
- A size check on a session block (`capi/src/actors.rs#check_session`) judges no content value and is outside the rule.

## Why
One way of doing one thing (PILLARS): a name says what a function does, and the caller's prefix keeps messages short and composable. A pair of values that are validated together (the easing's blend and carry) is a data clump and takes a record of its own, as `MorkPumpLimits` and `MorkHabitus` do.

## Consequences
- A new content type has one shape to follow. The overarching review greps for the old shapes (`fault(`, free `check_*`, `.check(`).
- Revisit if a validation must report several faults at once; today the first one is enough.
