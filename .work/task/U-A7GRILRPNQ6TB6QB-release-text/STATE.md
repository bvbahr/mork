---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'core/src/content/assets/validate.rs checks `release` through `validate_release`, which refuses as `release "<release>" is not a tag of A-Z, a-z, 0-9, ''_'', ''-'' and ''.'' that does not start with ''.''`; "release is empty" is gone from the code'
  - '`validate_release` and `validate_file_name` share one rule of a plain path component (`content::is_plain`), so the release tag and a file name are one way, not two copies'
  - 'the pin''s inline file-name check in tools/assets/src/pin.rs goes through `mork_core::content::validate_file_name`, refusing as `<name>: file "<file>" is not a plain file name`; rg finds no other inline emptiness check of a text in core/src/content or tools/ outside a validate_ function, a typed value''s try_from, or a check that is no text''s form, and the report names each hit and why'
  - 'tests pin the exact refusals: core content::assets::tests::a_release_is_a_plain_tag and tools/assets pin::tests::a_file_name_that_could_leave_the_cache_is_refused; targeted `cargo test` passes locally'
  - ci.yml's linux and windows jobs pass on task/release-text
---

# task/release-text

## Purpose
Check assets.json's release through a text check of its own that words the form it allows, as every other text is checked (D-P47MGYQK4IQPVQZO), and treat any other inline text check in content and the tools the same way.

## Scope
In: the release's check and its test; the plain-name rule it shares with `validate_file_name`, which moves to core/src/content/mod.rs; the pin's file-name check in tools/assets.
Out: what the pinned release is (v0.16.0 passes); a form for the tag beyond one plain path component (no semver: nothing records skelly-assets' tagging scheme); the pin's tag, which `agrees_with` holds equal to the checked release before any URL is built.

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
Push task/release-text and run ci.yml on it; record the run as evidence.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 execute: the release goes through validate_release, the pin's file names through validate_file_name
