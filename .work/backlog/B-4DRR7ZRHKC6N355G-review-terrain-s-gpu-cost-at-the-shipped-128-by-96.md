---
created: 2026-12-18
---

# B-4DRR7ZRHKC6N355G Review terrain's GPU cost at the shipped 128 by 96 default, which has 4 % headroom

## Why
At 128 by 96 the shipped default's base visit on the reference machine holds gpu-terrain p99 at 6716 of 7000 us, 4 % headroom, so the next terrain cost lands over the budget. A cost review of terrain meshing and the coarse steps (72 and 96 m) belongs before anything else grows the default. Found in task default-view (U-M7BYMJOWAFPI6CPZ); its Evidence table has the runs.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- 2026-12-28: on task/building-plans (6f79981de) the same view takes 5.50 to 5.56 ms of 7 at p99, three runs on the reference machine, with four words a quad. That is a margin of a fifth, so the review asked for here is no longer pressing; the item can go once that branch is on main and the view has been timed there.
