---
created: 2026-12-30
---

# B-SIOEKUYYQ5KZKCAQ Two viewpoints of one name pass with one picture

## Why
A picture run takes the viewpoints it must have from the compiled set, by name, and passes when each name has a picture. Nothing refuses a set that gives two viewpoints one name: `ViewContent` checks how a name is spelled, not that it is used once. Then one picture answers for both, and if both are taken the client writes them to the same file, so one is lost and the run still passes (review 102:2). No set does it today: none of the 114 compiled at 988bf7762.

## Done-when
- Content with two viewpoints of one name is refused, with a message that names it, and a test of the view's content sees it refused
- The tests that build a view of several viewpoints give each its own name (`a_measured_window_is_the_last_viewpoints_and_bounded` in `core/src/content/view.rs` calls both `v`)

## Notes
- Small: it fits into merge 3 of task/base-on-facets (pictures, demos and windows), and comes before that merge moves any viewpoint.
