---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - claude
created: 2026-12-09
success_criteria:
  - 'rig.rs''s two frames checks (`resolve_pose_clip`, `resolve_overlay`) are `at_least("frames", n, 1)`, refusing as `clip <name>: frames 0 is outside 1..`'
  - 'doll.rs''s rig bone bound is `within("bones", n, MAX_BONES)` behind the rig file''s path, refusing as `<rig path>: bones 65 is outside 1..=64`'
  - 'rigs.rs''s mob bone bound is `within("bones", n, MAX_BONES)` behind the kind''s name, so a mob of no bones is refused too, as `<name>: bones 65 is outside 1..=64`'
  - 'every other hit of `rg ''is_empty\(\)|== 0|u32::MAX|usize::MAX''` in core/src/actors and outside core/src/content is judged: moved onto the helpers where it bounds a loaded or supplied number with a reason, or named here with why it is not one'
  - 'tests: one test per moved check pins the exact refusal; the tests that read the old wording take the new; targeted local tests pass'
  - ci.yml's linux and windows jobs pass on task/loader-counts
  - the report shows each refusal before and after, and Harvest carries the D-P47MGYQK4IQPVQZO amendment as exact record text
---

# task/loader-counts

## Purpose
Move the actor loaders' hand-made count checks, and any other outside core/src/content, onto content's number helpers (between, within, at_least), so a count is refused one way and in one wording everywhere.

## Scope
In: rig.rs's frames checks, doll.rs's and rigs.rs's bone bounds, and any other hand-made count or "no upper end" check outside core/src/content that a sweep of `is_empty()|== 0|u32::MAX|usize::MAX` finds; their tests.
Out: what the loaders accept beyond the mob's new lower end; wire decoders and footprint arithmetic that refuse with no reason (an `Option` or a `MorkResult` code); runtime guards that judge no loaded value.

## Context & constraints
D-P47MGYQK4IQPVQZO (amended by task/count-least) gives numbers `between`, `within` (from 1) and `at_least` (no upper end), in core/src/content/mod.rs. Loaders outside content keep their own error type (`LoadError`) and add the clip or file prefix to the helper's reason, as `read_clips` does for the role map.

### Origin
Promoted from backlog: B-M7PGMWDHOTERB7YD The actor loaders count frames and bones through content's helpers

### Why
One way per thing: content checks every count through between, within or at_least (D-P47MGYQK4IQPVQZO), but the actor loaders check their own: rig.rs's two "has no frames" checks, doll.rs's bone bounds by hand, and rigs.rs's bone bound worded otherwise and with no lower end. task/count-least's scope was core/src/content only.

### Notes
- rig.rs's frames checks become at_least("frames", n, 1); doll.rs's and rigs.rs's bone bounds become within("bones", n, MAX_BONES). Each maps the reason into its LoadError with the clip or file prefix, and the tests take the new wording. Amend D-P47M's loader bullet to say loaders outside content use the same number helpers as well as the same names.
- From overarching review 20.
- B-M7PG was on the lead's local main (a7b3c678, the overarching review's commit) and not yet on origin/main, so the branch starts there: `dev-proc new --from` needs the item.


## Next
Push, run ci.yml on task/loader-counts, record its result.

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
- 2026-12-09 phase initialize → execute
