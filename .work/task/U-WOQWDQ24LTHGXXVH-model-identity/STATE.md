---
phase: finalize
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - a configured actor model is identified by its pack and id, as manifest.rs#doll_files and the fixtures' reference match it, and the manifest's resolve refuses a model with more than one candidate
  - a test shows reversing the manifest's entries changes nothing, and one shows a duplicate refused; the 'in asset pack q, not in p' refusal and its test still hold or are restated
  - mise run check and the full mise run test pass; CI green on both jobs
---

# task/model-identity

## Purpose
Make which model is drawn independent of manifest order (D-KRHM3ETE3FE6CWUA: an ambiguous model is an error).

## Scope
In: `Manifest::resolve` (core/src/actors/manifest.rs) matches a model by asset pack and id and refuses more than one candidate; its unit tests.
Out: the asset tool's and fixtures' lookups, which already go through `resolve` or match pack and id (tools/fixtures/reference.mjs#dollOf); the decision record, which the lead files.

## Context & constraints
A kind's model is always `<asset pack>/<name>` (`KindModel`, core/src/content/actors.rs), so every configured model names its asset pack: pack and id is a sound identity. `Manifest::doll_files` finds a doll's parts by pack and id, and the fixtures' `dollOf` a doll by pack and id; `resolve` matched id alone. The pinned release has no duplicate today, and capi's `a_model_the_manifest_lists_twice_is_no_reason_to_decline` twins entries within their own asset pack, so it holds unchanged.

### Origin
Promoted from backlog: B-4TXX7Z7E422W6WE4 A configured actor model that the manifest lists more than once is refused

### Why
Manifest::resolve (core/src/actors/manifest.rs) takes the first mob and the first doll with the model's id, so which of two entries is drawn, or whether the model resolves at all when the id recurs in another pack, depends on manifest order. D-KRHM3ETE3FE6CWUA makes an ambiguous model an error. The pinned release has no duplicate today.

### Notes
Settle what identifies a model first: pack and id, as manifest.rs#doll_files and tools/fixtures/reference.mjs match it, or id alone, as resolve does. Then refuse more than one candidate, with a test that reversing the entries changes nothing. Matching on pack changes the "is in asset pack q of the release, not in p" refusal and its test. From overarching review 21.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Review and CI on both jobs; the lead files the Harvest's decision.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- criterion 1: `Manifest::resolve` filters mobs and dolls by asset pack and id and answers only for exactly one candidate; two or more (both kinds, or one listed twice) are `LoadError::Broken` naming the count; none in the asset pack is `Unusable`, naming the asset packs that do have the id (`Manifest::elsewhere`)
- criterion 2: `manifest::tests::a_model_is_its_asset_packs_entry_whatever_the_manifests_order` (p/wanderer and q/wanderer each find their own entry; every outcome is the same with the three lists reversed); `a_name_in_neither_list_in_both_or_in_another_asset_pack_is_refused_by_name` keeps "is in asset pack q of the release, not in p" and adds "listed 2 times as a mob" and "in asset packs p, q ..., not in r"; 7 of 7 manifest tests pass in 0.00 s
- criterion 3: `mise run check` passes in the commit hook (44 s of 60 s). `mise run test` on deb15 at 1b57d4b0, three runs under other agents' load (load average 16 to 25 on 8 cores): the Rust step failed each time on `mork-server::world a_join_among_seven_idle_players_misses_no_tick` ("the view distance did not open", its step limit; 676 of 677 pass), the second run also on `mork-harness::trial a_trial_reruns_a_void_rung_walks_to_its_limit_and_writes_its_report`; both pass alone, and the whole `world` binary alone passes 25 of 25. The steps after the Rust tests, which the failed runs never reached, were run one by one under `mise exec` and pass: doc tests, client, unit and ui linux, ui analyze, the three window steps, client, unit and ui asan. CI not yet run (the lead pushes)
- Merged to main after CI 48515770634 on c885f650 (linux and windows green; non-drawn steps 89 of 105 s); reviewed by the lead (one file, the refusals and the reversal test read); the suite's only failures were world timing tests under load, passing alone.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [x] decision (D-Z32GZN23UEAK2S5L): …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-Z32GZN23UEAK2S5L): an actor model is identified by its asset pack and id, as `Manifest::doll_files` and tools/fixtures/reference.mjs#dollOf match it; `Manifest::resolve` agrees and refuses more than one candidate (lead's call, 2026-12-10); refs core/src/actors/manifest.rs#resolve
- [x] perf (no gap): no performance surface beyond one load: `resolve` runs once per actor kind at fetch and load, over the trimmed manifest's entries; it now scans every entry instead of stopping at the first, which is negligible at kilobytes. No gaps.

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 resolve matches pack and id, refuses duplicates; tests added
- 2026-12-10 full suite run: timing tests fail under load only; rest pass
- 2026-12-10 phase execute → finalize
