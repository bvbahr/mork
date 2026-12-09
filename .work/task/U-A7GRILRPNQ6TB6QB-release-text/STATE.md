---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'core/src/content/assets/validate.rs checks `release` through `validate_release`, which refuses as `release "<release>" is not a plain tag: A-Z, a-z, 0-9, ''_'', ''-'' and ''.'', the first not ''.''`; "release is empty" is gone from the code'
  - '`validate_release` and `validate_file_name` share one rule of a plain path component (`content::is_plain`), so the release tag and a file name are one way, not two copies'
  - 'the pin''s inline file-name check in tools/assets/src/pin.rs goes through `mork_core::content::validate_file_name`, refusing as `<name>: file "<file>" is not a plain file name`, and `Pin::validate` holds the pin''s tag to `mork_core::content::validate_release`, so a parsed pin has both its URL segments checked one way; the pin quotes every refused value one way (`{:?}`), as the content refusals it sits beside do; rg finds no other inline emptiness check of a text in core/src/content or tools/ outside a validate_ function, a typed value''s try_from, or a check that is no text''s form, and the report names each hit and why'
  - 'tests pin the exact refusals: core content::assets::tests::a_release_is_a_plain_tag and tools/assets pin::tests::a_file_name_that_could_leave_the_cache_is_refused, a_tag_that_is_no_plain_tag_is_refused and a_short_or_uppercase_digest_is_refused; targeted `cargo test` passes locally'
  - ci.yml's linux and windows jobs pass on task/release-text
---

# task/release-text

## Purpose
Check assets.json's release through a text check of its own that words the form it allows, as every other text is checked (D-P47MGYQK4IQPVQZO), and treat any other inline text check in content and the tools the same way.

## Scope
In: the release's check and its test; the plain-name rule it shares with `validate_file_name`, which moves to core/src/content/mod.rs; the pin's file-name check and its tag in tools/assets; one way of quoting a refused value (`{:?}`) in the pin and in assets.json's checks.
Out: what the pinned release is (v0.16.0 passes); a form for the tag beyond one plain path component (no semver: nothing records skelly-assets' tagging scheme); the pin's `repository`, which has no form check and is no inline text check.

## Context & constraints
The release is skelly-assets' tag ("v0.16.0" in content/shared/assets.libsonnet and assets/skelly-release.json): the pin must name the same tag, and tools/assets places it in `https://github.com/<repo>/releases/download/<tag>/<file>` and in `refs/tags/<tag>`. So its form is one plain path component, the rule `validate_file_name` already holds a file name to; the release words it as a tag. The pin had a looser copy of the file-name rule ('.', '..', '/', '\' refused, a leading dot or a space let through) in the same words as core's.

### Origin
Promoted from backlog: B-OVJLJJFFHS25BXEV assets.json's release is checked through a text check of its own, as the other texts are

### Why
assets.json's release is checked inline in core/src/content/assets/validate.rs as "release is empty", where every other text goes through its own validate_<noun> check and words the form it allows (task/count-least, its review's Nit 3). One way per thing.

### Notes
- From task/count-least (its review's Nit 3); found by overarching review 20 to have named a path that does not exist.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Ready for the lead's review and merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Release check: `AssetsContent::validate` calls `validate_release` (core/src/content/assets/validate.rs). Before: `release is empty`. After: `release "" is not a plain tag: A-Z, a-z, 0-9, '_', '-' and '.', the first not '.'`. `rg 'release is empty' core tools` finds nothing.
- One rule: `content::is_plain` (core/src/content/mod.rs) is the plain-path-component rule. `validate_file_name` moved there from actors/validate.rs, is now public, and calls it; `validate_release` calls it too.
- Pin: tools/assets/src/pin.rs calls `validate_file_name("file", …)` under `PinError::Invalid`. Before: `a: file '../a.tar.gz' is not a plain file name`, with a looser rule that let `.hidden` and spaces through. After: `a: file "../a.tar.gz" is not a plain file name`, under core's rule. `Pin::validate` now checks the tag through `validate_release`, which is public and re-exported from `content`. Before: no check. After: `release ".." is not a plain tag: …`. Quoting is one way (`{:?}`). Before: `commit 'abc' is not 40 lowercase hex digits`, `manifest: sha256 'abc' is not 64 lowercase hex digits`, `asset pack 'two words' is not 1..33 printable ASCII characters`. After: `commit "abc" …`, `manifest: sha256 "abc" …`, `asset pack "two words" …`. Other hits of `rg 'is_empty\(\)' core/src/content tools`, each left as it is: dolls.rs ClipName try_from is a typed value that checks itself when built (D-P47M) and words its form (`clip "x" is not motions/clip`); mod.rs validate_entry_key, player_text.rs, ui.rs validate_script_source and validate_asset_pack_name are already validate_ functions; tools/content lib.rs:46 is a compiled set's file path (subfolders allowed) that already words its form (`is not a file inside the folder`), so it is a different value from a file name; tools/content lib.rs:164 checks that a marker file is empty, not a text's form; placing.rs:31 and cache.rs:67 are a path and an env var, neither a form check.
- Tests: `cargo test -p mork-core --lib content::a` passed 5 of 5, including `a_release_is_a_plain_tag`. `cargo test -p mork-assets --lib` passed 13 of 13. Among them, `a_file_name_that_could_leave_the_cache_is_refused` checks the exact refusal for `../a.tar.gz`, `a/b`, `.`, `..`, `a\b`, `.hidden` and an empty name; `a_tag_that_is_no_plain_tag_is_refused` does the same for the tags `..` and `v1/x`; and `a_short_or_uppercase_digest_is_refused` pins the commit and sha256 refusals. Three other core content tests fail on this host because the shared build folder holds a stale compiled content set (missing `text_px` and `door_height`). This change does not cause that, and CI runs them green.
- CI at commit 9f57fa1f: run 48280144092 passed on both linux and windows (the suite but its drawn steps took 96 s of 105). The earlier run, 48278649135, passed every test but failed linux on the suite's time budget (the suite but its drawn steps, 107 s of 105 s; main's run 48276783687 took 97 s). That was runner noise and not this change.
- CI after the review's fixes, with origin/main merged in, at commit fd0ab90d: run 48282644767 passed on both linux and windows (the suite but its drawn steps took 97 s of 105).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: amend D-P47MGYQK4IQPVQZO in three edits. (1) refs: add `core/src/content/mod.rs#validate_file_name`, `core/src/content/mod.rs#is_plain`, `core/src/content/assets/validate.rs#validate_release`. (2) The bare-value bullet: "(a key, a file name, a text, bytes)" becomes "(a key, a file name, a release, a text, bytes)", and after its first sentence add: "Bare values held to one rule share it as a predicate (`is_plain`: a file name, a release), and each keeps its own `validate_<noun>` for the message." (3) The loaders bullet becomes: "Loaders outside content keep their own error type under the same names (`Doll::validate_eye_height` returns `LoadError`), and for a value content already checks they call content's check under that type rather than copy its rule (the pin's file names through `validate_file_name` and its tag through `validate_release`, as `PinError::Invalid`)."
- [x] learning: "assets.json's release is a skelly-assets git tag. The pin must name the same tag (`Pin::agrees_with`), and tools/assets places the pin's tag in the download URL (`Pin::url`) and in `refs/tags/<tag>` (`verify_tag`), unencoded. So the form mork checks is one plain path component. It assumes no semver: nothing records skelly-assets' tagging scheme." Refs: `tools/assets/src/pin.rs#url`, `tools/assets/src/cache.rs#verify_tag`, `core/src/content/assets/validate.rs#validate_release`.
- [x] backlog note on B-VOT7QAKPXBHPKKGN: a run went over at 107 s with every test passing (48278649135)
- [x] perf: none. The change only checks values at load and adds no work on a hot path.

## Log
- 2026-12-09 initialized
- 2026-12-09 execute: the release goes through validate_release, the pin's file names through validate_file_name
- 2026-12-09 review applied (M1, S1-S3, N1-N4): plain-tag wording, the pin's tag checked, one quoting, Harvest corrected
- 2026-12-09 harvested: D-P47M amended (release, is_plain, loaders call content's checks) with refs; learning L-VUQYAXAFO2PZ3GRW; B-VOT7 noted. perf: none, load-time checks only
- 2026-12-09 phase execute → finalize
