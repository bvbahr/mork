---
created: 2026-12-08
priority: '2'
---

# B-EPYUG7LLOO2XZHAF Honor the doll's twist-last joints before applying its pose limits

## Why
Doll forearms twist last in skelly-assets, whereas the shared layer helpers assume flex-twist-abduct for every joint. Applying doll limits through that order would pose the arm incorrectly; storing the pronates flag without consuming it is not sufficient. Fix before a doll layer starts enforcing those limits.

## Notes
From task/doll-load U-M3P4GC6S3AP4HBLA. Inspect core/src/actors/layers.rs#joint_angles and #joint_rotation against DollRig::pronates and the reference localRotation. Cover both orders with reference-derived tests; do not alter the mob convention. Avatar pitch/action layers must account for this prerequisite.
- task/pitch sidesteps it: the doll's loading refuses to bend a pronating bone; the order in joint_angles and joint_rotation is unchanged. Due before avatar step 5, the action layer (.work/slice/U-LZQRHTQUBT7L3MAF-avatar/PLAN.md), the first likely to clamp the arms.
