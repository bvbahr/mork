# Overarching review, 2026-12-08, fourth (main at 5bafd87)

Due after the third merge since the review at 55ec36f (motion input, typed doll content, locomotion). Three Fable
reviewers, read-only: nothing was built or run. The records agent applied the fixes and wrote this file. Weighted on
`55ec36f..5bafd87`: the avatar slice's doll-load, doll-mesh and locomotion, the other session's inline pass, and the
records each touched.

How it was checked:
- Each of the four checks of the rule (code against records, records against each other, code against itself, docs
  against code) went to a reviewer, the first two to one.
- Every finding was checked against the files before its fix was applied; line numbers had shifted in places.
- Every ref of every decision and learning resolves (`dev-proc check`, after the fixes).
- Backlog items were looked up with `dev-proc find` and `rg .work/backlog` before a new one was made; where an item
  already held the work, the finding became a note on it.

Not covered: the in-flight branches (task/naming-calls, task/tick-cpu, task/suite-stamp, task/ci-shots), the shelf's
sheets, and the client manual, which the lead fixed (D1 to D3).

Each finding says which side was wrong and what was done: **record/doc fix** (applied here), **comment fix** (applied
in the code-comment commit), **backlog** (an item or a note), or **owner call**.

## Summary

| Check | Findings | record/doc fix | comment fix | backlog | owner call |
|---|---|---|---|---|---|
| 1–2. Code against records, records against each other | 13 | 11 | 0 | 3 | 1 |
| 3. Code against itself | 8 | 0 | 1 | 7 | 1 |
| 4. Docs against code | 13 | 2 | 5 | 1 | 0 |

D1–D3 (the client manual) were done by the lead; D4, D5, D8 and D10 repeat F2, F3 and F5 and are counted there. A
finding with two fixes is counted under both.

Commits: d4f4581 (records), 9f30d02 (code comments), and this report's.

## 1–2. Code against records, and records against each other

**F1. doll-mesh was held for an answer the owner had given.** The record was wrong: the owner answered
standing-close-assembly = changes on mork2's shelf at 20:20Z ("its proportions are wrong wrt the terrain?"), and the
shot showed the doll above the terrain. **Record/doc fix**: `awaiting: owner` dropped; Next is to check the doll's
assembled height against `VOXEL_METRES` (0.5 m, so 1.8 m is about 3.6 voxels) and show a grounded doll beside blocks
of known size on a new sheet on mork's shelf; the answer logged.

**F2. The milestone plan had the avatar slice twice.** The plan was wrong: the Wave C entry was the other session's
copy. **Record/doc fix**: deleted; the Wave D entry (the owner's plan-avatar call) kept, with "Primitives and a
standing crowd shot are not animation evidence."

**F3. slice/avatar's STATE, PLAN and DESIGN contradicted main.** The docs were wrong. **Record/doc fix**:
- Context: the player kind is drawn as the doll, its eye height checked at load; clip selection is figures.json,
  locomotion is on main, pitch, action and first person remain; "Doll-clips remains open" cut.
- Harvest: the manifest-resolution line ticked against D-KRHM3ETE3FE6CWUA; D-L5Z3CAXLHO5IQNRE given refs
  (`doll.rs#Doll`, `assemble.rs#assemble`, `manifest.rs#doll_files`) and ticked; the 1 cm eye check recorded as a
  consequence on D-2A5WZM4ZFZPHHUAU (ref `doll.rs#check_eye`) and ticked; the D-BRIC fixture line dropped with its
  DESIGN risk (the reference poses the doll's primitives).
- PLAN step 2 no longer lists the figures.json entry.
- Not applied: the old Log line (2026-12-08, "doll-clips stays open") is history and true when written; a new Log line
  says doll-clips is settled.

**F4. task/locomotion's STATE described the other session's work.** The doc was wrong. **Record/doc fix**: Context is
"One table, one motion input; clip selection is figures.json; work is in mork"; Out no longer names the clip-map
source. **Backlog**: the Harvest's shot-script line duplicated B-CIRWSNYZCCMJIJB7, so it became a note there (the
scripted walker and windowed watcher for avatar steps 3 and 7) and was ticked; Next names the item.

**F5. doll-mesh's STATE was stale.** The doc was wrong. **Record/doc fix**: the rob1 bench is no longer in Next (Evidence
holds the run); the mob calls are ignored on a doll at the call (`Table::start_attack`, `start_flinch`,
`set_head_yaw`), not dropped at the pump; the test is `a_doll_ignores_a_mobs_attack_flinch_and_head_yaw`;
`manifest.rs#KindFiles`.

**F6. D-BRIC4XEFD4VCJ7SO's `RoleMap` ref pointed at a re-export.** The record was wrong. **Record/doc fix**:
`core/src/content/figures.rs#RoleMap` and `#FiguresContent`.

**F7. The project log kept two merge counters.** The records disagreed: the other session counted from eed9da3, an
inline pass that was not an overarching review under the rule (Fable reviewers, read-only). **Record/doc fix**: a
project log line says merges count from 55ec36f, review 4 is at 5bafd87, and the count restarts there.

**F8. The horde's crowd baseline moved under it.** The records were wrong: crowd.c picks kinds uniformly, so a third of
the crowd is now the 14,914-triangle doll. **Backlog**: notes on B-H4A3HQP4RZLBSDJG (about 1.98M triangles,
gpu-actors p50 about 23 ms, a new baseline) and B-RETNLXFQNLMZ63M3 (the crowd run names its kinds, mobs only for the
horde baseline). **Record/doc fix**: D-CBCY4M2MH23FPM7A says shared-world draws up to nine dolls (avatar DESIGN
section 6, about 1 ms estimated, measured at task 7).

**F9. Deploy over localhost SSH is refused.** The lead confirmed it (`ssh localhost`: publickey). **Owner call** (below).
The sentences in avatar STATE, doll-mesh STATE, locomotion STATE and the project log stay; each will name the owner's
sheet once it exists.

**F10. B-TMKXP2T44GQ4IJ27 had a due date that passed, and the avatar Harvest an old call name.** The records were
wrong. **Record/doc fix**: "due before slice/avatar task 3 merges" struck; `mork_core_actor_set_motion`.

**F11. D-KRHM3ETE3FE6CWUA left out the fixture generator.** The record was wrong. **Record/doc fix**: ref
`tools/fixtures/reference.mjs`; the consequence that the generator reads the placed manifest by the same rule.

**F12. B-7ITDDRXCNE5WEZ4V was cited after it became task/tick-cpu.** The records were wrong. **Record/doc fix**:
D-CBCY4M2MH23FPM7A, B-5MJ655G37MPYXPNP and B-LCRKFUSRH743OFQ5 cite task/tick-cpu U-GPEZZEPWABPVJMLV.

**F13. figures.json is Local but authored in a content pack.** The code is outside the split content/sets/common
describes. **Backlog**: a note on B-TGJ3WLXDKC3CF33B.

## 3. Code against itself

**H1. Doll mechanism tests run on the base set, with four copies of one helper.** The code is wrong, against
D-4YGMDV6C6WHJW46H. **Backlog**: B-TUZO3ZKYZIM5XKAT.

**H2. Figure coverage is checked at three stages with three subsets; `RoleMap::validate` runs three times.** The code
is wrong, and B-GE4IO7DBECSNTNTK's claim that the model-pack rule lives only in tools/content is stale
(`Manifest::resolve` checks it too). **Backlog**: a note on B-GE4IO7DBECSNTNTK.

**H3. "Figure" means two things.** In rigs.rs a Figure is a mob or a doll; figures.json and `FiguresContent` hold dolls
only. **Owner call** (below).

**H4. Two role vocabularies, and `gait_phase` in two units.** The code is wrong: the mob's travel role is walk, the
doll's a gait; the mob's `gait_phase` wraps over the clip's cycles, the doll's is a turn over a span. **Backlog**:
B-RGCSSBQX57QJH62L.

**H5. server/tests repeat helpers.** The code is wrong: `lay_roof` hand-rolls `support::fill`; join, hold, landed,
STILL and FORWARD are copied three times; `load_actors` reads MORK_OUT itself. **Backlog**: a note on
B-RP6QHI6TQCLNHFD5.

**H6. The doll-close shot rests on a hash.** The code is wrong: actor 0 is the player kind only while there are three
kinds; the count is stated twice; bundle-run.sh lists it among the measurements. **Backlog**: B-XJETWKXIM5GP4IO6.
**Comment fix**: frames.sh's header names the frame runs that source it, ui-screen.sh included (the finding's list
missed it).

**H7. `Table::input_of` is pub and ungated.** The code is wrong against the core's own gating of test surfaces.
**Backlog**: B-UBMNFYIX2FMYCVAR.

**H8. Three more terms for the glossary.** "Motion" has three senses, heading/yaw/facing change names across
boundaries, and manifest.json is two files. **Backlog**: a note on B-BCBM5NPZW5TPH7GH, with the suggested words.

## 4. Docs against code

**D1–D3.** The client manual; the lead fixed it before this pass.

**D4, D5, D8, D10.** Same as F2, F3 (and its Harvest items), and F5 with F4.

**D6. The doll's ignored calls cited tasks 4 to 6 in the public header.** The comments were wrong: the design rules
it out. **Comment fix**: the three in capi/src/ffi.rs and three in core/src/actors/table.rs say "A doll ignores it: its
action and its pitch come from the server's state, never from this call." `mork_core_actor_set_motion`'s doc names
its argument errors and carries the crowd-bench note.

**D7. tools/fixtures/dolls.mjs said doll-load step 7 settles a role's clip.** **Comment fix**: figures.json picks it,
no reference does, mork's tests hold it (core/tests/doll_gaits.rs, D-BRIC4XEFD4VCJ7SO).

**D9. The avatar PLAN kept doll-load's finished plan.** The doc was wrong. **Record/doc fix**: the merge note and the
"Task 1: doll-load" section deleted. **Comment fix**: core/tests/doll.rs cites "the reference's figure, within 1 mm",
and dolls.mjs and reference.mjs no longer cite "doll-load step 8" (found while applying the fix).

**D11. The avatar DESIGN spoke of work as pending.** The doc was wrong. **Record/doc fix**: the loader-requirements
caveat cut; the closer shot delivered and its answer named (twice); the eye height in the present tense.

**D12. Code comments.** **Comment fix**: `Airborne`'s hold ("the gait phase holds and the pose fades to the idle"),
D-BRIC4XEFD4VCJ7SO in full in figures.rs, "each actor a figure" in table.rs.

**D13. manifest.rs gave sizes that drift, and glb.rs relies on the pin.** **Comment fix**: "megabytes to kilobytes".
**Backlog**: B-SMU5YBYMKADEXV74 (a `colourMultiplier` other than 1 is an error at load).

## Not judged at this review

- **The whole suite on rob1.** PILLARS asks for it at each overarching review; it waits for task/suite-stamp's
  wait-quiet to merge, so that a measured run waits for other load to fall before it starts.
- **The two in-flight reviews.** task/tick-cpu's and task/suite-stamp's review items belong to their own branches and
  are not repeated here.

## Calls for the owner

1. **Deploy over localhost SSH is refused** (F9): measured runs go `mise run deploy` → SSH to localhost, which is
   refused (publickey). Restore the key, or let measured runs on rob1 go without the SSH hop.
2. **figures.json naming** (H3): "figure" is a mob or a doll in the code, but figures.json and `FiguresContent` hold
   dolls only and refuse a mob. The reviewer recommends dolls.json and `DollContent`.
