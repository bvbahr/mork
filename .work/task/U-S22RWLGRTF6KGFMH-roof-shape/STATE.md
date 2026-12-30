---
phase: execute
parent: U-TGB6SMWI4JWUHT5V
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - The owner has seen a pitched roof of visible steps and one of slanted blocks, whole and broken, near and far, with a body on it, and has chosen
  - A reviewed design says what the chosen roof is for a step, a shot, a look, light, a placed block, the far mesh and a mod
---

# task/roof-shape

## Purpose
Settle what a pitched roof is made of. The study's houses have slates on a slope, a world of half-metre cubes has steps, and a roof has to be broken, walked on and dug like everything else.

## Scope
In:
- pictures from the real client of both: steps that one sees, and slanted blocks. Each whole, with a hole at the eave, the ridge and the gable's edge, from above and below, near and far, with a body standing on it
- the design of the one the owner picks

Out:
- slates laid flat over hidden steps: feet and the block one digs would lie up to half a metre under what one sees
- slanted ground: that is the facets' (slice/faceted-ground)

## Context & constraints
- The owner: "we shall not do stop gap measures". So what a slanted block costs to build is no reason against it by itself.
- A body is an upright box, so on a slope of 45° it touches with its uphill edge and stands some 0.3 m clear in the middle. On the new ground's slopes it is the same, so it is one question for both: how feet are drawn on a slope.
- What a slanted block would reach, by the last review: the step on facets, whose blocks are whole boxes, and the far zombies' cheaper one; the ray that aims and shoots, and the mark on the aimed block; sight and light, which know only open and shut; placing one with its direction, by a player or a mod; its underside and cut sides; the far mesh, where a gable's wall fills the hole of a broken roof block; and eight of the 64 kinds of block a chunk can tell apart.
- The owner, 2026-12-26 (sheet new-looks, drive-calls/2026-12-26-new-looks on the shelf), chose neither steps nor slants and asked: "why can't we keep the study's?" So the study's roof is an option again. It was left out because slates over hidden steps put feet, and the block one digs, up to half a metre under what is seen. To be put to them: slanted blocks as the solid shape, with the study's slates and eaves as models on top that fall with the block under them.

## Next
Criterion 1 is met: the owner chose slanted blocks with the study's slates on 2026-12-27 (D-PYB3BRO67XFTAJRG). Criterion 2 is met by `DESIGN.md` beside this file, but for the owner's two answers at its end (where the open door's leaf lies; a straight ridge). The third review found it ready for step 1a after changes, which are in it.

Steps 0, 1a and 1b of its section 9 are done (Evidence), and 1a's four findings (`step-1a-review.md` in the folder below) are fixed, the last with `5f4e76849`. The review of 1b (`step-1b-review.md` there) found it ready after four fixes, which `4c4f5a981` (the ray) and `4514837c8` (the tests) are.

**1c is in `task/building-plans`** (`06b585c8e`), whose map has the gentler bends. It is built, its four reviews are answered (below) and its pictures and figures are complete (Evidence); its pictures are in `step-1c/` of the folder below, and the lead accepts them. What 1b needed while a shape was drawn as a cube is out again.

The loft house stands where it stood on that map, and the street's three runs hold their gates (Evidence). Step 1d comes in three parts, each reviewed before the next. **The first, what makes blocks, is built and reviewed** (DESIGN, 1d as built), the review's points answered (below): the plan's words, the porch and the chimney, on `trial-slate-house` only. The loft house stands where it stood, so `glow-roof` keeps its spot. **The second, trim, is built** (DESIGN, section 6), timed and compared with the study's pictures (Evidence), and its review and the last look answered (below); it is in `task/building-plans` since `c1ffda064`. The beam's walk is cheaper since task/beam-table (D-MWGTGN6IT2ARCEVZ, Evidence), which was asked for before main. Then the open door's leaf, which waits for the owner's word on how it stands (sheet house-door-ridge). The slanted house stays in `trial-slate-house`, and playable buildings have roofs in steps. When the leaf or another plan of `trial-slate-house` goes in, the porch's pin in `core/src/world/ground/pinned_tests.rs` (task/chunk-pin) moves once and is rewritten in the same commit; if one of its three other spots moves too, that is a fault.

Reviews, in `gpc21:/opt/coding/share/mork/roof-shape/`: `design-review.md`, `design-review-2.md`, `design-review-3.md`. Each step has to show these findings of the third as answered, by the tests in the design:
- step 0: "Before 1a" 4 (the walk is measured moving): answered, `town-street-walk` fails under 50 m and walked 89.8 m
- 1a: answered. "Before 1a" 1 (no illegal word by an edit plan): `no_edit_brings_a_word_the_ground_cannot_hold_wherever_in_a_plan_it_stands`, `no_edit_and_no_save_brings_…`, `no_job_makes_a_chunk_with_…`. 2 (foretelling keeps the word): `a_foretold_panel_keeps_the_side_it_was_judged_to_have`, `a_panel_that_was_never_judged_writes_nothing_…`, `a_client_on_a_roof_foretells_what_the_server_comes_to`. 3 (what bears the feet): `a_shape_beside_the_feet_does_not_count_…`, `a_body_beside_a_panel_or_a_post_is_not_on_it`, `a_step_up_is_the_same_from_every_floor_that_bears_the_feet`, `a_body_halfway_up_a_slant_steps_onto_a_block_beside_it`. 5 (players place no shapes yet): `no_actor_places_a_slant_a_post_or_a_panel_on_either_ground`
- 1b: answered. "Before its own step" 2 (one ray, both ways the same): `a_ray_meets_a_slant_as_the_table_says_in_both_walks`, `what_lies_at_exactly_the_reach_is_met_and_nothing_past_it`, `a_ray_that_begins_on_a_face_or_an_edge_is_in_the_voxel_over_it`, `a_ray_through_a_corner_takes_its_axes_in_one_order_and_turned_round_the_same_way_back`, `a_million_rays_meet_what_exact_fractions_say_and_none_passes_from_loft_to_sky`. 3 (a panel's backing, where a block goes): `a_panel_goes_against_the_upright_side_of_a_cube_or_a_slants_back`, `a_panel_goes_on_no_floor_no_ceiling_and_no_natural_ground`, `a_block_against_a_shape_goes_where_the_look_came_from`. And of 5 above: `a_shape_never_stands_in_for_ground_made_whole`
  - The review of 1b itself: answered. 1 (planes the ray meets at once, whatever its direction) and 2 (directions that are no powers of two, and the voxels visited): `planes_met_at_once_are_so_along_a_way_of_thirds`, `the_corner_of_a_post_touched_along_a_way_of_thirds_is_not_met`, `a_ray_through_edges_and_corners_goes_back_by_the_voxels_it_came_by`, `eyes_anywhere_see_as_from_the_nearest_place_of_a_fine_grid`, and the million rays; all five fail with the ray before it. 3 (a zombie handed over goes just as its tiers say, height and footing too): `goes_as_its_tiers_say`, in the tests of `server/src/sim/shaped_tests.rs`. 4 (which places across a wall were beaten): `broken_through` there. Three more faults, one for each of 3 and 4 and a drop of 5 cm, are caught
- 1c: answered. "Before its own step" 1 (the way to the surface itself, not to a point moved off it): `a_bone_in_a_slants_toe_is_dark_from_under_it`, the review's own example, `the_walk_meets_a_slant_where_its_solid_is`, `a_closed_loft_is_dark_from_every_side_and_a_block_out_lights_it`. 4 (split faces and faces before a wedge): no light bits are kept, every pixel asks the slants on its own way, so there is nothing to agree on across a split or a join: `a_torch_in_the_yard_lights_the_near_slope_whole`, `shapes_in_a_hillside_are_drawn_as_a_ray_meets_them`
  - The review of 1c itself (`step-1c-review.md` there, at `f8e5e288d`): answered. 1 (a hand's lamp through a wall): `a_carried_lamp_lights_no_slope_through_a_wall`, `a_carried_lamp_lights_a_slope_as_one_that_stands_there`. 2 (a hill's seal beside a slant): `a_slant_against_a_hills_buried_side_seals_it_only_with_its_back`. 3 (a coarse wall against fine slants): `a_coarse_wall_shows_against_shapes_that_leave_it_open`. 4 (the light check): `a_slant_s_pixel_is_no_brighter_than_what_reaches_it`, `a_pixel_on_a_ridge_is_judged_by_its_own_slope`, `a_wall_seen_past_a_slant_is_judged_both_ways`, `a_slope_seen_edge_on_is_skipped`, and once on drawn pixels (DESIGN, 1c as built). 5 (a still foot): `a_foot_on_a_slant_goes_dark_when_the_slant_is_made_a_cube`. The easing: `a_figure_that_lands_on_a_slope_is_soon_drawn_on_it`
  - The review of those fixes (at `5223c037c`): answered. 1 (the mask and one corner): not so, the mask is the standing light's rule for each corner, `a_carried_light_reaches_each_corner_of_a_slope_as_a_standing_one_does` over every arrangement, and the review's own example in `a_light_past_the_voxel_over_a_slope_lights_its_lower_corner_too`; no code changed. 2 (a slant lit from its side alone, and frames without slopes): `a_slant_shut_in_but_for_its_side_is_judged_both_ways`, `a_pixel_left_out_is_counted_by_why`, the run `glow-roof`. 3 (several lamps): `two_lamps_on_a_wall_past_a_slant_are_judged_each_by_itself`, `a_lamp_all_round_a_wall_past_a_slant_is_its_least`
  - The second look at the light check (`46dd9837b`, `54eec3d84`): `a_slope_with_no_slant_of_its_own_is_counted_as_that`, `a_slant_s_pixel_is_judged_by_the_voxels_over_and_before_it`; `glow-roof` fails under 300,000 slopes judged or 7,000 lit by a carried lamp in a view
  - The closing review (`step-1c-closing-review.md` there, at `6d098308c`): answered. 1 (a fine face with a cube before it was left out): `a_face_with_a_cube_before_it_is_counted_as_that`. 2 (no test of the rows): `chunks_laid_by_rows_lie_as_if_laid_voxel_by_voxel`. 3 (views counted, not named): `light_check_requires_every_viewpoint_judged_and_each_needed_kind_present`. The first two were seen to fail with their faults put in
- 1d, its first part (`step-1d-review.md` there): answered. 1 (a chimney's foot on the deck where its shoulder is 0): `a_chimney_that_cannot_stand_is_refused`; seen to fail with the fault back. 2 (the columns asked for): the claim is narrowed (DESIGN, 1d), `only_a_house_too_wide_for_the_cache_asks_for_more_ground_with_a_porch_and_a_chimney`. 3 (flat roofs): gables only for now, in the design, the TypeScript and a refusal's test. The smaller ones: each refusal by itself, `each_is_refused_alone`; the zombie's way held to the deck, the doorway and a grounded end, `a_zombie_goes_in_over_a_porch_and_out_again_near_a_player_and_far_from_any`; a body let down, `a_zombie_is_let_down_on_a_deck_beside_its_posts_and_never_on_one_or_on_a_chimney`; `plain_plans_stand_as_they_did_before_porches_and_chimneys`, whose digest of 94 houses was taken by running it on `d761a5ea8`, the code before 1d
- 1d, its second part: answered. 5 (a chunk with only trim, its light): `a_chunk_of_air_draws_its_trim_in_the_light_of_the_next`, `every_piece_is_drawn_once_however_the_house_lies`. 6 (the fullest chunk with ends bare): `trim_a_page_or_a_mesh_job_could_not_hold_is_refused`; its runs with gaps are far plates, step 2. 7 (trim is tuning; actual words against the placed plan): `what_a_house_wears_moves_the_full_identity_alone`, `a_broken_slant_takes_what_hangs_on_it_and_no_more`, `a_broken_wall_post_or_glass_takes_what_hangs_on_it_and_no_more`
  - The review of it (`step-1d2-review.md` there): answered. 1 (cracks): a pipeline of their own, `a_damaged_block_s_cracks_show_on_its_slate_or_pane_alone_over_a_chunk_s_corner`, `cracked_chunks_are_listed_apart` in the culler's test. 2 (the panes' role): `a_look_without_a_colour_for_the_trim_or_a_block_for_its_panes_is_refused`, `a_block_that_only_shares_the_panes_kind_in_one_look_is_no_pane`. 3 (the planned word): the mesh's volume had the mode already, `the_same_block_laid_another_way_bears_nothing`. 4 (the check by a beam): each pixel of trim says its triangle's normal, and the check goes to the one point the shader goes to, `trim_on_a_slope_in_a_beam_is_held_to_its_light_and_none_inside_the_slant`. What hangs on what: `each_kind_of_piece_hangs_on_what_the_design_says`. The tests: every block by itself (the two named above), `many_blocks_broken_at_once_take_just_what_hangs_on_them`, `a_gutter_with_its_middle_out_shows_the_ends_beside_the_gap`, `a_mesh_job_lays_trim_in_a_chunk_of_air`, `a_chunk_edited_before_one_joins_is_drawn_as_by_those_who_saw_it`, `a_page_of_trim_has_its_count_and_the_ways_its_triangles_face`, `the_colours_list_counts_in_the_trim_s_bytes`
  - The last look (`step-1d2-last-look.md` there, at `747bb925e`): merge after one mend, answered with `459c0256f`. The check's lower bound still walked a beam to the point itself, so trim drawn wrongly dark a hair inside a slope passed; both bounds go to the shader's point now, and the test named above, which draws each depth dark too, failed at 1/1024 of a voxel before
- 2: answered. 4 (joined faces, no second sample): faces join only where their light lies in one plane, `a_joined_course_is_lit_as_its_slopes_are_up_to_its_ends`. 6 (far runs with gaps): the gutter with its middle out, and the room of a page counted with every end bare. 8 (the mesher's counts equal the script's): the counts in `from_afar.rs`, four states of the house at sixteen places; the script, corrected where it was wrong, came to the same and is gone.
  - The review of step 2 (`step-2-review.md` there, at `587dc56a8`): ready after three fixes, made. 1 (a far window open from behind): `a_pane_shuts_its_opening_from_both_sides_at_every_distance`. 2 (the sides of a post split differently): `the_sides_of_a_post_are_split_alike`, and posts are in `no_edge_passes_a_corner_at_any_pair_of_levels`. 3 (a carried light at a course's end): `a_joined_course_is_lit_as_its_slopes_are_up_to_its_ends`. Each was seen to fail with its fault in

## Evidence
- Step 2 as merged, the whole of the measured scenarios on the reference machine (`20261230T152531Z-scenarios`, `98b8785b0`): 19 of 20 limits hold. `first-frame` broke, 1.01 s of 0.5, as the driver compiled the changed shader (scene-build 789 ms); `frame-unsynced` run again with its cache filled takes 50 ms there and is in its first frame 0.29 s after the window is made (B-ZHI5U2NBNGWSKYWR). The terrain's upload at p99 and every system's worst (2.65 of 3 ms) are under their limits.
- What drawing buildings from afar as they are costs, on the reference machine, `164f47e85` (cubes) against `587dc56a8` (joined faces and far trim) in the order A B B A (2026-12-30), GPU time in ms, both visits of a side. "Slate" is the town with the slate house alone at every place, a throwaway set.

  | Street | Run | Terrain mean, before | after | Terrain p99, before | after | Frame p99, before | after |
  |---|---|---|---|---|---|---|---|
  | as it is | walk | 3.30, 3.30 | 3.54, 3.53 | 3.87, 3.87 | 4.29, 4.29 | 5.57, 5.57 | 6.02, 6.02 |
  | as it is | night, lit | 4.30, 4.36 | 4.70, 4.71 | 4.35, 4.42 | 4.77, 4.76 | 5.93, 6.02 | 6.34, 6.34 |
  | as it is | day | 3.38, 3.38 | 3.79, 3.79 | 3.40, 3.39 | 3.81, 3.82 | 4.99, 4.99 | 5.38, 5.42 |
  | slate | walk | 3.50, 3.50 | 3.85, 3.85 | 4.16, 4.16 | 4.80, 4.80 | 5.89, 5.89 | 6.46, 6.46 |
  | slate | night, lit | 4.61, 4.70 | 5.24, 5.25 | 4.66, 4.78 | 5.30, 5.30 | 6.20, 6.31 | 6.84, 6.84 |
  | slate | day | 3.71, 3.69 | 4.24, 4.25 | 3.74, 3.72 | 4.28, 4.27 | 5.30, 5.28 | 5.84, 5.85 |

  All under the gates of 7 and 14. A mesh job in the walk takes the same: 286 and 287 µs before, 284 and 289 after; with the slate house 288 and 290, then 289 and 287. The upload of terrain is up to 0.02 ms a frame dearer at the mean. In the night view of the first two visits 5,006 pages were live before and 5,382 after, with the slate house 5,287 and 5,775. The review's fixes came after: 28 triangles a house more, and a clamp for carried light on joined slopes.
- What all trim costs near by, on the reference machine at `bb86556de` (2026-12-28), GPU time in ms: the town's street with the slate house at every one of its places, without and with trim in turn, three runs of each, none thrown out. The sets were throwaway ones: `trial-town-street` and `trial-town-street-night-lit` with `trial-slate-house`'s plan alone in the town.

  | Street | Span | Without, mean of each run | With, mean of each run | Trim | p99 without | p99 with |
  |---|---|---|---|---|---|---|
  | day | frame | 4.84, 4.84, 4.85 | 5.26, 5.27, 5.27 | +0.43 | 4.86 to 4.91 | 5.25 to 5.31 |
  | day | terrain | 3.26, 3.26, 3.27 | 3.66, 3.67, 3.67 | +0.41 | 3.26 to 3.30 | 3.68 to 3.70 |
  | night, flashlight lit | frame | 6.87, 6.87, 6.90 | 7.34, 7.34, 7.31 | +0.45 | 6.85 to 6.97 | 7.30 to 7.42 |
  | night, flashlight lit | terrain | 5.28, 5.29, 5.31 | 5.74, 5.73, 5.70 | +0.43 | 5.31 to 5.38 | 5.70 to 5.81 |

  So it is under the mark of 0.7 ms, and at night at least 1.19 ms of the terrain gate are left with everything in. In view 4,640 pages without and 5,003 with, 6,732 and 8,088 runs drawn. A beam was listed in every frame of the night runs. Those exit 1 with trim and without it, for the window's own span alone, 1.50 to 1.52 ms at p99 of its 1 (`task/air-and-sun`).
- What trim costs a mesh job, on the reference machine (2026-12-28), a thread's own time in µs. A street without trim, `mesh_job::street`, run in turn with `task/building-plans` at `1e7e17dca`: p50 275 and 275 there, 276 and 276 here; mean 437 and 438 there, 439 and 446 here, so at most 2 % more. The slate house's four chunks, `mesh_job::loft_house`, 1,000 jobs each, two runs that agree:

  | Trim's triangles | p50 without | p50 with | p99 with |
  |---|---|---|---|
  | 414 | 1,210 | 1,306 | 1,378 |
  | 527 | 1,310 | 1,447 | 1,517 |
  | 960 | 1,590 | 1,808 | 1,871 |
  | 1,017 | 1,857 | 2,095 | 2,161 |
- Trim's light, judged pixel by pixel on the reference machine (2026-12-28). `glow-slates` at `fa9fd684a`, a glowstick in hand at midnight: 916,610 and 685,185 pixels of trim in its two views, none darker or brighter than it may be. `glow-roof` there: 915,821 and 658,572 of slope, none either. By a flashlight's beam, a throwaway set of five views round the slate house, the first run found up to 53 pixels of trim a view called too bright: the check walked to the point itself, a hair inside its slant, where the shader walks from off its face. With the check cured, in the commit after (`trim_on_a_slope_in_a_beam_is_held_to_its_light_and_none_inside_the_slant`, seen to fail without the cure), 12,212 to 109,514 pixels of trim a view and none too bright or too dark. That set's runs exit 1 for two causes, of which the check names the first alone: it leaves out more than a tenth of the pixels ("too many pixels skipped"), as natural ground's facets lie in the ground's own voxel, which its walk takes for shut; and some of terrain's pixels are darker, the dark strip at walls (B-X5YOHU53PHIWSSTY), which `task/never-darker` cures.
- The same with trim drawn first, at `459c73604` (2026-12-28): the five night views judge 12,212 to 109,514 pixels of trim each, none too bright or too dark; 4 to 198 of terrain's are darker, and the run exits 1 as before. `glow-slates` (916,615 and 685,189 of trim) and `glow-roof` (915,825 and 658,573 of slopes) pass with nothing darker or brighter.
- Before a dressed house with a flashlight, on the reference machine (2026-12-28): trim drawn first (D-WC3EV4QWY32RNZYO) takes terrain from 8.76 to 7.23 ms at 4.5 m and from 17.05 to 11.15 close up; the porch's side is 8.07, 7.48 of it without trim. So those views were over terrain's 7 ms with one flashlight, which was accepted for the joint branch and not for main; the cheaper walk is the next line. The street by night with every house dressed is 5.70. All views, the pixels and moves counted and how each view is set up: `gpc21:/opt/coding/share/mork/roof-shape/step-1d2/flashlight-timings.md`. In 16 views by day, cracks, ladder and porch among them, the order changes at most 4 pixels a view.
- The beam's walk made cheaper (task/beam-table, 2026-12-29): the views, before and after, are in D-MWGTGN6IT2ARCEVZ, and what boxes cost new ground in D-AHGQ7ATNXARUGNTS. All 26 light views at `3cd2bdc4c`, whose shader is the joined one's: none with a pixel darker or brighter than it may be, and the darkened ones caught theirs. 23 of them passed in software, and `glow-beam-own` and the two coarse beam views on the reference machine alone (B-TTUUL6LEQQEJ2JLK). The join `c80079f1c`: the gate passed, 3,604 tests of 3,604, the suite in 135 s of its 158, and the named suite 4 of 4. Still to do before main: the suite's time on deb15
- The same light checks with the stricter lower bound, at `5764987bd` with `586699c78` joined (2026-12-28): `glow-slates` passes with 916,615 and 685,188 pixels of trim, and the five night views judge 12,212 to 109,514 each; none of trim is too dark or too bright anywhere. 4 to 198 of terrain's are darker, and the five views' run exits 1, as before.
- The gate at `747bb925e`, 1d's second part before the last look's mend (2026-12-28): exit 0, 3,421 tests passed. The suite took 342 s of its 158 s on the loaded host, not judged there. Trim's 29 new tests took 2.0 s together, the slowest 0.23 s. `a_body_passes_a_post_and_a_panel_…` took 1.21 s in it and builds one ground instead of three since `068c6666c`.
- Cracked slates, panes and wall blocks side by side, by day and by flashlight, stages 2 and 3, and whole ridge caps over cracked slates: `cracks-by-day-and-by-flashlight.jpg` and `cracks-window-and-ridge.jpg` in `step-1d2/` there.
- `mesh_job::street` on the reference machine, `a21a68a45` against ours at `c42c45a63`, three visits a side in turn (2026-12-28), thread CPU time in µs: mean 330, 334, 329 and 332, 331, 331; p99 1,668, 1,702, 1,668 and 1,660, 1,656, 1,661; p50 171, 172, 170 and 176, 175, 175. Mean and p99 are the same; the median is about 4 µs up, and one build a side cannot tell our code from the jumps between builds. A load of the slate house's content: the plans 135 µs and 13,582 bytes, all its trim 3.4 ms and 864,212 bytes, the house again without panes 58 µs and 2,502 bytes.
- `window-smoke`, the gate's last client step, fails when the terrain's shader holds a condition the discard check cannot read ("the terrain's fragment stage may discard"): tried with the `#if defined` of before `520eaf26f`.
- The dressed house beside the study's pictures, by day, from 28 m and by night: `beside-the-study.jpg` and `gable-by-day-and-by-flashlight.jpg` in `step-1d2/` of the folder above. What differs: our chimney is on the left, theirs on the right; our deck is 10 blocks wide with posts at 0, 5 and 9 and covers the left window and the door, the study's 9 with a post beside the doorway; only the window under the porch has shutters; our door has no leaf yet.
- What 1d's first part costs a map square, `map_squares::whole::whole_square` on the reference machine, medians in ms (2026-12-27 and 28), today's plans, none with a porch or a chimney:

  | Version | Runs | Access stage, standing and failing | Whole, standing and failing | The game's slowest |
  |---|---|---|---|---|
  | before, `29a12cbd8` | 3 | 223.4, 223.4, 223.3 and 398.1, 399.7, 399.5 | 432.3, 432.3, 432.0 and 566.0, 566.2, 565.5 | 7.70 to 7.71 |
  | 1d, `2fc2a7753`, kept | 3 | 231.3, 232.2, 231.3 and 415.5, 417.1, 415.7 | 443.2, 443.1, 443.2 and 586.4, 586.2, 586.4 | 7.78 to 7.79 |
  | tried, `f135a7b68` | 3 | 247.0, 247.0, 246.3 and 446.3, 445.8, 444.4 | 454.7, 453.8, 453.8 and 611.5, 609.9, 609.9 | 7.80 to 7.86 |

  So 1d is 2.5 and 3.6 % dearer at the made-up worst and 1 % at the game's own, which is accepted. Before and 1d were run in turn (B A A B B A); a pair of single runs before them had said 3.4 and 5.1 %. The work counted is the same in all three.
- The same with a porch and a chimney on every plan (`MORK_MAP_OUTWORKS=1`, 1d as kept, `00ea3dd13`, one run, 2026-12-28): the worst failing 609.4 ms; the game's slowest 8.98 and its 20 dearest 7.71, against 7.79 and 6.22 to 6.25. The made-up standing square says nothing there (254.8 ms): its porches lie before the next gates, so all 1,326 tries end at their access and none stands. Houses standing on squares among the dearest both with and without: 62 → 49, 62 → 53, 61 → 50, 67 → 55, 59 → 47.
- `herd_unfold::bench` after 1d's first part, on the reference machine at `2d9cebccd`, two valid runs (2026-12-28): a chunk with a house p50 128 and 130 µs, p99 214 and 242, against `HOUSE_CHUNK`'s 172; without one p99 10.2 and 20.9; `facets_cold_chunks` p99 0.417 and 0.492 ms of its 0.5. What made it dearer is not known: buildings, ground and content all changed since the price was set. The price is not changed; the lead has the figures.
- 1d's first part after its review, with `9488a1796` merged, the gate at `51bfc4416` (2026-12-28): exit 0, the whole suite, 3,333 passed, 89 s of tests; the run took 178 s of its 158 s budget on the loaded host, not judged there. Two runs before it failed: `check` took 66 s of its 60 cold, and a new test tried houses on odd floors, which debug assertions refuse (`4ffdc0553`). The slowest new test takes 1.15 s alone, 2.08 s in the suite.
- 1d's first part, the gate at `f70a24be7` (2026-12-28): the whole suite, 3,312 passed, 121 s on the loaded host; analysis and the Windows build pass. Its 14 new tests take 1.8 s together, the slowest 0.29 s. Then `99d0f280a` was merged (`12abf834c`): both sides touched `server/src/sim.rs` only, ours with one line; clippy and the 145 tests round buildings, ground and squares pass, the whole suite is not run on it.
- Pictures of the porch and the chimney by day, drawn by software at `12abf834c`: `gpc21:/opt/coding/share/mork/roof-shape/step-1d/`. The light check fails on both views, by at most 0.68 levels, for the ground's dark strip along walls (B-X5YOHU53PHIWSSTY) and not for the porch or the chimney: without both it counts 1,284 and 1,871 dark pixels with the same two worst, with both 543 and 1,220.
- **Not to be tried again:** testing a voxel against the building's `envelope_pad` before its plan is looked up (`f135a7b68`, taken back). It reads as less work and was dearer, as the table says. In the compiled code the path of a voxel that is turned away is then the same as before 1d, so its cost comes from somewhere else, which is not found.
- Porches counted before 1d (2026-12-27, throwaway code at `435599294`: a deck 9 wide and 3 deep at every plan's front door, and a chimney on pitched plans; 1,203 squares of three seeds, set `trial-slate-house`). Buildings standing without and with: towns 3,525 and 3,488 (1.0 % fewer), villages 5,500 and 5,357 (2.6 %), farms 5,077 and 4,722 (7.0 %), squares without a settlement 5,850 and 5,533 (5.4 %); the street's own town 53 and 54. The chimney by itself costs 0, 0.02, 0.6 and 0 %. Placing a square's buildings takes 0.90 and 1.00 ms, on the loaded host.
- The trial, `trial/roof-shape` at `4ae5c3a63`: twelve pictures with the study's roof, the steps and the slants side by side, near, far, at night, with three holes, and with a body on them; `gpc21:/opt/coding/share/mork/roof-shape/report.md`. The slants take fewer triangles than the steps (4,360 to 4,636 near by).
- Its review, `gpc21:/opt/coding/share/mork/roof-shape/review.md`: slants win near by, at 30 m and with holes; steps win with somebody on them. From afar a slanted roof falls back to steps wherever its height or depth lies half a metre off the grid of whole metres, so a roof has to stand on even heights, or the far mesh needs another rule.
- The study's slates and trim on breakable houses, `trial/study-house` at `1d1034e42` (never to be merged), its pictures and the sheet's review in `gpc21:/opt/coding/share/mork/study-house/`. On the reference machine, two runs agreeing, GPU time: slates add 0.34 ms to the models' part near by and nothing to the whole frame; a fully dressed house adds nothing measurable alone and 0.75 ms near by in the study's yard. A street is not measured. Not there yet: the sagging ridge and the boarded gap, solid posts and doors, and a far house without steps sticking out past the gable.
- Step 0, the bare street on the reference machine at `c3d23eff4`, GPU time p99 in ms, one valid run each (2026-12-27); the gates are terrain 7 and frame 14:

  | Run | Frame | Terrain | Actors | Upload | Frames timed | Proof |
  |---|---|---|---|---|---|---|
  | day, standing (`frame-unsynced trial-town-street`) | 5.36 | 3.87 | 0 | 0.06 | 3,430 | |
  | night, flashlight lit (`town-street-night-lit`) | 7.74 | 6.27 | 0 | 0.06 | 2,440 | a beam published and listed in all 2,444 frames |
  | the walk (`town-street-walk`) | 5.63 | 3.94 | 0.22 | 0.25 | 3,276 | 89.8 m within 540 measured ticks |

  So at night 0.73 ms of the terrain gate are left for trim and the exact slope light.
- The bare street at its new place, as the map's bends moved the town (`51dceb332`, 2026-12-27), same machine, one run each, GPU time p99 in ms. It is a little lighter than the old one, so figures from the two places don't compare; before and after are both taken here from now on:

  | Run | Frame | Terrain | Actors | Upload | Frames timed | Proof |
  |---|---|---|---|---|---|---|
  | day, standing | 5.09 | 3.52 | 0 | 0.06 | 3,594 | |
  | night, flashlight lit | 7.04 | 5.44 | 0 | 0.06 | 2,679 | a beam published and listed in all 2,683 frames |
  | the walk | 5.70 | 3.97 | 0.22 | 0.24 | 3,179 | 89.8 m within 540 ticks, no correction |
- The same street with 1c in it (`06b585c8e`, 2026-12-27), one run each, before → after: day 5.09 → 5.23 for the frame and 3.52 → 3.65 for the terrain, night 7.04 → 7.23 and 5.44 → 5.63, the walk 5.70 → 5.82 and 3.97 → 4.16 (89.8 m, no correction). No slant stands there, so it is what the slope light costs all ground, 0.13 to 0.19 ms as measured before. `glow-roof` passes there too: 915,822 and 658,572 slopes judged, none wrong. The whole suite passes, 3,255 tests.
- Step 1a's marks on the reference machine at `344c5aef5` (2026-12-27), thread CPU time p99:

  | What | Figure | Mark |
  |---|---|---|
  | 256 zombies, half on the roof and half in the loft, three runs of 1,000 | 430.8, 429.9, 429.4 µs | 1.3 ms |
  | A player's step from the eave to the ridge, 10,000 | 3.9 µs | 50 µs |
  | A replay of 12 there, 10,000 | 28.4 µs | 500 µs |
  | The facet body's bench on ground without shapes over `f2e149bf6`, A B B A | 256 hunters +2.1 to +2.5 % and +0.9 to +1.7 % against a wall; every other figure at most +2.9 % | 3 % |

  The first form, `2cea19c47`, missed the last: +4.0 to +5.5 % on strewn ground, +6 to +8 % against a wall, in both pairs. `344c5aef5` is the answer to it.
- 1a's tests were run against 33 faults put in by hand, one at a time. Three got through at first (feet between the planes on a slant over a loft, a mirrored house, the spelled-out plan's turn) and the tests were made to catch them; now each is caught.
- Step 1b's rays on ground without shapes, on the reference machine (2026-12-27), thread CPU time p50 of 10,000 passes of 256: `082746f4e` twice over its parent `5f4e76849`, run earlier the same day (twice, agreeing within 0.6 %). The mark is 3 % dearer:

  | Ground | Aim | Blow | Step that takes hold of a ladder | Of it the look for the ladder |
  |---|---|---|---|---|
  | rough | -12.6 and -12.7 % | -34.9 and -35.0 % | +0.4 and +0.4 % | +0.6 and +1.2 % |
  | rough strewn | -12.3 and -12.2 % | -34.4 and -34.3 % | +0.4 and +0.4 % | +1.1 and +1.5 % |
  | calm strewn | -11.4 and -11.3 % | -33.6 and -33.6 % | +0.2 and +0.2 % | +1.2 and +1.6 % |
  | pressed against a wall | -5.1 and -5.3 % | -25.0 and -25.1 % | +0.3 and +0.0 % | +0.7 and -0.0 % |

  So all of it is inside the mark. Before the review's fixes, at `3d4c4a534`, the look alone was 3.0 and 3.4 % dearer at a wall, which the lead accepted; the exact ray took that back. At p99 the step that takes hold is at most +1.2 % at a wall; the look alone, told by taking one step from another, is at most +4.3 %. The first form of all, before `1532a6c4a`, missed the mark: aims +3.6 to +7.3 %.
- 1b's tests were run against 21 faults put in by hand, one at a time: six in the ray, ten in placing, the mark, content and the zombie's blows, five in the client's mark. One got through at first (the mark hidden by the cube) and now is caught. A seventh in the ray showed code that did nothing, which went.
- Step 1c on the reference machine (2026-12-27), its parent `f8d8a19a9` and ours in turn A B B A. The mesh jobs and the walk at `d67d580c7`, thread CPU time in µs; the rest at `b7567fe03`:

  | What | Parent | Ours | Mark |
  |---|---|---|---|
  | The client's mesh job on `town-street-walk`, mean of 16,476 | 444, 447 | 345, 350 | 3 % over |
  | The same jobs without a client, `mesh_job::street`, mean | 604, 604 | 546, 543 | 3 % over |
  | `mesh_job::bench`, sloped ground, mean | 739, 740 | 673, 674 | 3 % over |
  | The same at a cap of 5, mean | 1,404, 1,405 | 1,349, 1,351 | 3 % over |
  | Its walls, finished, on facets, p50 and mean | 2,679 and 2,985, 2,692 and 2,984 | 2,793 and 2,971, 2,717 and 2,970 | |
  | The loft house's four chunks with slants, p50 | 1,162, 1,215, 1,469, 1,579 | 1,212, 1,241, 1,479, 1,548 | 1.5 × |
  | Night street, frame and terrain p99, ms of the GPU | 7.65 and 6.18, 7.74 and 6.27 | 7.94 and 6.46, 8.05 and 6.56 | 14 and 7 |
  | Day street | 5.41 and 3.93, 5.42 and 3.93 | 5.53 and 4.04, 5.55 and 4.06 | the same |
  | The walk | 5.63 and 3.90, 5.63 and 3.90 | 5.70 and 4.00, 5.70 and 3.97 | the same |
  | The exact slant alone, terrain p99, night street | | 0.13 and 0.19 ms dearer | 0.1 ms, missed and accepted |

  The first form's mesh job was 8 to 11 % dearer in the client. By part, µs a job over 30,000: laying the volume 390 in the parent and 428 in the first form, 280 now; every other part (faces 14, flood 32, mesh 32 to 34, finish 4, store 2) within 3. The laying went voxel by voxel and is now cut by rows from the buffers.
- The slowest tests of 1a to 1c made cheaper with nothing proven less (`edb45115f`, whose message has the times and the faults put back before and after). The last suite before it had them at 85, 69, 35, 26, 20 and 20 s under its load.
- 1c's whole suite at `eceb924d9` (2026-12-27): 3,141 passed; analysis and the Windows build pass. It took 173 s of its 158 s on the loaded host, which counts for nothing: no counted run was taken. The slowest tests of this unit in it are the million rays, 5.0 s, `what_is_drawn_of_shapes_is_what_a_ray_meets`, 3.8 s, and the shapes in a hillside, 3.0 s.
- All 15 runs with a light check pass at `eceb924d9`, none with a pixel darker, a slope without its slant or a buried face. `glow-roof` judged 915,814 and 658,557 slopes, 14,174 and 13,625 of them lit most by the glowstick. Eight ran here by software; the other seven (`glow-unlit`, the two of `glow-cave` by night and the four of `glow-beam`) timed out or never settled here under load, and passed on the reference machine.
- Pictures of the mark on a slant, a post, a panel and a whole block by day and night: `gpc21:/opt/coding/share/mork/roof-shape/step-1b/`. At night its lines are hard to see, on a dark slate most, as on whole blocks.
- 1b's whole suite: 3,032 passed, 39 skipped; check, analysis and the Windows build pass.
- With `task/building-plans` at `1909c78e9` merged in (`f8d8a19a9`): the whole suite, check and analysis pass, one after the other.
- 1a's whole suite: 3,008 passed, 38 skipped; check and analysis pass. Its first run found one test that still took a facing's code for no mode; it now holds a save to both refusals.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
