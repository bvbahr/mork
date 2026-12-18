---
created: 2026-12-18
---

# B-MAXNXJRIXJQDKNPT The pillar and the named suite say what the suite rulings changed, no more

## Why
Review 69, finding 3 (low). Two descriptions still overstate what the suite-budget and coverage rulings changed. PILLARS.md says CI holds no budget and a slow runner cannot block a merge, yet `suite-targets` fails CI when a pinned test passes its target (`.config/test-targets.txt`). And `scripts/suite-named.sh` introduces its selection as the tests ignored under ope_0401, when it runs the night and crowd subset; the walk and doll losses are in EXEMPTIONS.md. A maintainer can misread a pinned-target failure as an abolished gate, or a passing named run as covering the disabled walk and doll courses.

## Done-when
- PILLARS.md qualifies its wording as applying to the aggregate suite budget, beside the pinned targets CI does gate
- scripts/suite-named.sh introduces its selection as the night and crowd subset and points at EXEMPTIONS.md for the accepted losses

## Notes
TODO
