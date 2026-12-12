---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'server time drives day and night from content values (D-ACRGUUGY43XFEXGW): the server''s tick-derived time of day reaches every client, and the sky''s light follows it'
  - night is black where neither sky light nor a light source reaches, no darker than the sky's night floor wherever any sky light reaches, and moonlit blue under open sky; the sim's light model and the picture agree, and the picture is never darker than the sim (D-DN5S2O3ILYK6OQWP, D-XYRAJCMSOPZD7246)
  - 'the spawn kit, from content, holds a glowstick: the first wielded item and the first carried light, its light from content, seen by every client'
  - the shadow-casting flashlight (D-ZS43UVPNS5JBWJAV) as the other carried light
  - night shots with and without the glowstick pass the never-darker check; scenario tests prove the server's time, the kit and the carried light; the frame budget is measured on the reference machine for the night scene
  - 'the tracer first (AGENTS.md''s Drive): a narrow end-to-end increment of full quality merges and goes to the owner''s play before the slice deepens'
---

# slice/night

## Purpose
The game rests on darkness (D-DN5S2O3ILYK6OQWP), and mork has no time of day: this slice makes night fall on the
server's clock and gives players the first lights they carry, the milestone's criterion 7.

## Scope
In: time of day from content and the server's tick; the sky's level in the sim's model and the picture; black and
moonlit night; items, the kit and the spawn kit; carried point and cone lights in the core's model and the picture;
choosing the hand; the GPU never-darker check; the night frame run (DESIGN.md, PLAN.md).
Out: perception (slice 12), saving game time and kits (11b), wielded items' models, a moving sun, weather, brightness and gamma (B-JY4HKYVLDYMUESVT).

## Context & constraints
Design and plan in DESIGN.md and PLAN.md; four owner calls there (day-length, unlit-black, cone-shadows,
criteria-wording); the reference machine's budgets are confirmed on its Radeon (owner, 2026-12-10, D-CBCY4M2MH23FPM7A) and judge the night's measured runs. The
criteria say "wielded" and "carried light" (owner, 2026-12-10, night sheet; D-WBK5FRXWG7ZVCJJW keeps "held" for chunks).


## Evidence
- 1 — Met: day (bad293bb); `server/tests/night.rs` compares client and server skies at every tick and sees night fall on the server's clock.
- 2 — Met: night-tune (92c72a4f) and the glow-shade CPU tests cover black, the sky floor and moonlight; check (82180da1) found no darker terrain or actor pixels in the settled sky and glow shots.
- 3 — Met: kit (a2437ca4) and glow-shade (aa98af73); the spawn, reconnect and replacement scenarios and `every_client_sees_the_glowstick_wielded_and_night_hunt` cover the kit and the light seen by both players.
- 4 — Met: beam (CI 49022812562), `every_client_sees_a_change_of_hand` and the own and watched beam shots over near and coarse terrain verify the flashlight and its occlusion.
- 5 — Met: check's night shots with and without glow and the scenarios above pass; beam measured the mixed lights (`frame-beam`) and eight flashlights (`frame-beams`) at dusk, and night-budget (U-WUACTFNRSGA34CLA, merged 9368959c) added `frame-beam-night`, PLAN §7's midnight scene with a watched glowstick and the own flashlight, synced: four valid visits on the reference machine, worst p99 terrain 5.57/7, actors 0.48/4, GPU 8.19/14, main 2.43/8 ms ([extracts](http://10.11.1.21:8765/_/s/bmpqdrma7t)).
- 6 — Met: day, kit and glow merged and reached the demo at 6737cff7 (milestone `tracer-night.md`); the owner's glowstick play led to night-tune (Log, 2026-12-10).
- Task 1 (day, U-5RFBKF3TATFB4GUA) merged at bad293bb: pi review, three verifies; the owner's terrain rule met over ten interleaved runs (mean -0.03 ms p99, highest 6.66 of 7). Harvest D-IBRULKICUTKAUGUH, L-T3JN3IRE76XQBCEZ, L-Q3SNOLQFDSZW5XB5, B-WFJSH6YEFUK3QFE3.
- Task 2 (kit, U-IYXAFHTWF2HGBZOM) merged at a2437ca4 (CI 48488545529), closed ab7c37a9: fallback review, pi timing out on this host. Perf: base set's server block +1,280 B (D-P4LVRTC4GUFM4IHU), no allocation in steady ticks; an actor 35 → 36 B, a full actors datagram 1,146 → 1,142 B, steady send rate 771 → 769 kbit/s, inside run-to-run spread (L-LV4XWVD3MPHJB3NI); terrain GPU p99 mean Δ −0.29 ms against main, highest 5.44 of 7 ms over ten interleaved runs on the reference machine; the cone and its range bound wait for task 6 (B-7HLZBAHHXMOUANL6).
- Task 3's core half (glow, U-5DWCWPASYBQVMSTS) merged at 716e4523 (CI 48503730947), closed fe5a390b: the generic flood and the light slots the workers fill; the drawing is task/glow-draw's (U-RPLKHXZCGF4SVGVI) and task/glow-shade's (U-YDHYHDBS33R24GMJ). Perf: the mesh-job A/B on the reference machine, ten interleaved runs before main's merge of task/kit (branch p50 892-894 us, main 937-941) and four after (branch 891-895, main 865-869), judged by the lead inside the benchmark's layout swing (L-OKVYIDJNZLCOUX5O): the branch's own time held while main moved with code outside the mesh job, so the generic flood is not shown slower. A light job's own cost, measured only on the build host under load (about 0.8 ms of worker CPU with a carried light, 0.5 ms without; `light_job_cost`), is carried to task/glow-shade, whose perf line measures it on the reference machine.
- task/glow-draw (U-RPLKHXZCGF4SVGVI): a carried light's C API, the light slots and their memory (D-SQ2DTK2XMIEMFHXM); merged 082de421, CI 48522890294. No heap a frame holds by reading only: the frame's light feed (`pump_actors`, `light_slots`, `light_slots_taken`) is counted under an allocation counter by `server/tests/night.rs#a_watchers_frames_allocate_nothing_while_a_carrier_walks_across_a_load_and_a_release`, on main with task/glow-shade (review 30, finding 3); its publication count against the server's ticks is B-DFD5E7ISSGPXTMQH.
- task/glow-shade (U-YDHYHDBS33R24GMJ): carried lights drawn in the terrain and actor shaders, overlapping lights of one colour merged on the CPU (D-DM4OXZNMGQ7R2LQA); merged aa98af73, CI 48561770839 green on both jobs at c5454bb6; its review, never-darker CPU tests, the allocation test above, shots and reference-machine runs in its closed STATE (`dev-proc dig U-YDHYHDBS33R24GMJ`). One carrier costs the frame inside main's spread; seven in view sit at the GPU and terrain budgets rather than inside them, which the owner took as merge-then-gpu, the GPU follow-up B-WW25B7AYDF52GNDP; the session block's 876 KB of merged buffers accepted (owner, session-876k). The merged picture is never darker than the lights apart and can be slightly brighter between overlapping lights' voxels (review 31, finding 1; the owner's merge-brighter, B-63OB62Q6TRLYZ7JJ). Each figure's light is read back by `every_client_sees_the_glowstick_wielded`, a lamp beside the carrier lighting its figure and not the watcher's (review 30, finding 4).
- task/night-tune (U-C6Q227MPER5U6YTO): night's look tuned after the owner's play, look D: an even light curve, carried light blended across voxel corners, and the sky's floor (2 by night) wherever sky light reaches; merged 92c72a4f, CI 48661884470, closed on close/night-tune. Decisions D-XYRAJCMSOPZD7246, D-IKUFEJPLYD5D3JUI, D-POPK6KKQKG2YHS3Z; learnings L-RJ3XMHKN6IFQEDKE, L-FH5GKM55Y3M6E3HQ, L-T5XY2DZ3AMN4UOUG; backlog B-FTZBBZF4TODASCPB (the corner grid), B-DO4C37PNOMGWN74Z. Perf on the reference machine: one carrier costs nothing measurable; seven put terrain's p99 at its 7 ms budget or just over (6.98 and 7.10, main 6.02 and 6.08), GPU 12.80 and 12.93 of 14, accepted by the owner (ship-blend). Its reviews, shots and measurements in its closed STATE (`dev-proc dig U-C6Q227MPER5U6YTO`).
- task/check (U-FBJNSHRLHO5E46EF): the never-darker check on the GPU, every terrain and actor pixel of a check run's shots judged against the core's light, fresh from the replica, settled frames only; merged 82180da1, CI 48766476312 passed, drawn in software: every sky and glow viewpoint 0 outside and 0 darker, and both darkened sets fail as they should. Every sky and glow set passes on the reference machine at the tip's shader and under llvmpipe, the darkened runs failing as they should. Decisions D-YFHP4XFISQ2KNXGW, D-XDQ52J3CWCCNGQVL, D-SGIRYXJVJZWNP2F5; learnings L-PVU7ITZVPDPI4CKO, L-AGHWREHTL34TKUEY, L-PQ2UN7CDNJBJLQHO, L-7AXGZLQWRJYLKZRV; backlog B-SNPNB7R6DVM4DI5W (a guard for the standing product, which the check does not judge), B-XOSUYHHCYGKILRNI, B-H6XZJUZCOXHGH222, B-HK3OLOIETZ2RL25M, B-6XZFVQURLEJKCXY5. Perf: a standing run draws main's light product, the check's split only in its own shader variant, so the standing frame run's GPU on the reference machine is the merge base's (terrain p99 4.10 against 4.10 over five interleaved rounds; a product grouped otherwise had cost 0.13 ms, L-PVU7ITZVPDPI4CKO); the frame thread's mean about 0.04 ms over the base's, inside its p99 spread, filed as B-XOSUYHHCYGKILRNI; settled() costs a counter; a check run's judging, 3.8–17 ms a shot for open views and 78–122 ms for a full one on llvmpipe, 20–58 and 143–218 ms on the reference machine, falls only in check runs. Its rounds, bisection and reviews in its closed STATE (`dev-proc dig U-FBJNSHRLHO5E46EF`).
- task/cave-fog (U-FCCEKJST2FFYWIZF): fog fades a lit place toward the sky by its sky light, the owner's darken on drive-calls/2026-12-11-cave-fog, so a cave lit by blocks or a glow fades into the dark by day too; outside never-darker (D-UHPLHWSKSBGO7K5L). CI waived for main's run on the merge push. Learning L-5GIKIV5HAOJP4F54 (its horizon shots at the shipped fog await the owner on drive-calls/2026-12-11-terrain-cull, question fog-horizon); backlog B-7DFWEFYU63FJGLLT, and a note in B-XOSUYHHCYGKILRNI. Perf on the reference machine: one more light-curve evaluation per terrain and actor fragment. The standing frame run against the merge base over three interleaved rounds keeps terrain's p99 at the base's (4.10 ms) and its mean about 0.02 ms higher. `scenarios` against main over two interleaved rounds keeps the crowd's actors at main's p99 (1679 µs every run, GPU share 1830 to 1840 µs) and the other drawn figures within about 0.2 ms of main's two rounds, above and below. Every frame budget is held; join breaks as on main, and one branch run on a terrain-upload spike known on main (fix-spike).
- task/beam (U-5DSCAMANDQYKV3QI): the wielded flashlight lights the world for every client. Every beam casts shadows. The shared hand-change test passed, and own and watched night shots on near and coarse terrain had zero darker pixels. CI 49022812562 passed on b364edf0. Both four-visit rounds met the owner's limits for `frame-beams` alone: terrain p99 24 ms and whole-GPU p99 27 ms, each independently in at least three of four valid visits (D-CBCY4M2MH23FPM7A). Other scenes keep the ordinary limits. Loading misses and timing scatter: B-ZUUK5KMW4SSQJQCZ.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] process: replaced or dropped all 37 night DESIGN cites and four script task references (review 37, finding 8); nine cache cites belong to another slice.
- [x] decision: D-GYSU6IRHWRKW2AAF (one clock), D-KVS3DS6QHWFJRKUP (carriers, actor light and publication); the kit, hand, beam and check already have D-P4LVRTC4GUFM4IHU, D-TKTNTXRXZDPJEZTA, D-ZS43UVPNS5JBWJAV, D-YFHP4XFISQ2KNXGW and D-XDQ52J3CWCCNGQVL.
- [x] perf: reviewed the children's frame, allocation and worker evidence above; seven carriers brought inside budget by draw order, blending then accepted at the limit, eight beams judged separately. Remaining work: draw-order guard B-NN2IDHGQDW4H4W6O, corner grids B-FTZBBZF4TODASCPB, frame CPU B-XOSUYHHCYGKILRNI and beam scatter B-ZUUK5KMW4SSQJQCZ. No new measurement here; criterion 5 remains open.

## Log
- 2026-12-10 initialized
- 2026-12-10 DESIGN.md and PLAN.md written (the designer, on main at 7550d478)
- 2026-12-10 DESIGN.md and PLAN.md revised for pi's design review (revise first: M1-M8, S1-S4, N1-N3)
- 2026-12-10 revised again for pi's verify: the clock over Tick and Actors datagrams, the GPU check on settled frames, the beam's pose and the cone job's inputs
- 2026-12-10 design reviewed by pi (review, two verifies): ready for the owner's sheet and task 1; the cone-shadows wording fixed as the last verify asked
- 2026-12-10 phase initialize → execute
- 2026-12-10 owner's night sheet (2026-12-10): day-length 8x, 'tunable in mods/settings' (it is: GameTimeFactor is shared content in time.json, set by the content a server runs, so a mod or a server's own composition changes it); unlit-black always; cone-shadows walk-all (the walk measured first in task 6, the call comes back with numbers if it misses the budget); criteria-wording restate, in the owner's word 'wielded' (applied to the criteria, DESIGN and PLAN: `wielded` replaces `in_hand`)
- 2026-12-10 task 3's core half (glow) merged at 716e4523 and closed; its evidence line written at overarching review 28
- 2026-12-10 review 30: DESIGN's C API brought in line with what glow-draw shipped (`MorkResult_BadState`, a 64-bit sequence, `MorkLightSlots`' fields cued by symbol, the corner a world voxel); its light slots follow D-SQ2DTK2XMIEMFHXM, an actor of a kind the client lacks unlit, a change from the design the owner reviewed
- 2026-12-10 review 30, finding 13: a carried light is published in the colour its job was asked for, beside that job's level and grid (`a_light_swapped_while_its_job_runs_is_published_as_the_job_was_asked_for`); a colour-only change still costs a whole light job, left as it is (a rare event, about 0.8 ms of worker CPU on the build host)
- 2026-12-10 owner, glow sheets: slot-memory = accept (1.77 MB of slots); own-light-lag = accept-tracer (revisit in play); slotless-default = sky-only (owner will eyeball it, may revisit); unknown-kind-light = unlit (D-SQ2DTK2XMIEMFHXM stands); box-size unanswered, the owner asked its implications (answered in chat 2026-12-10)
- 2026-12-10 task/grid-gpu closed: seven carriers within the GPU and terrain budgets by drawing near to far (D-U7L7SO3U36QOEKYE), picture unchanged
- 2026-12-10 owner, eyeball-main sheet (2026-12-10): night-look tune, glowstick tune: 'the pitch blackness is a bit too janky with a light source eg glow stick' (shot owner-glowstick-2047.png on the sheet's folder); task/night-tune (U-C6Q227MPER5U6YTO)
- 2026-12-10 task/night-tune: unlit-black revised (look D): black only where neither sky light nor a light source reaches, sky light that reaches at least the night's floor of 2 (D-XYRAJCMSOPZD7246); the shader blend shipped over the corner grid (D-POPK6KKQKG2YHS3Z)
- 2026-12-10 task/night-tune closed, its harvest recorded
- 2026-12-12 drive: every child task closed (beam last, 2026-12-12); finalize goes to a coder: retarget the DESIGN cites, verify, harvest
- 2026-12-12 phase execute → finalize
- 2026-12-12 criterion 5 met by night-budget's measured night scene; slice verified
