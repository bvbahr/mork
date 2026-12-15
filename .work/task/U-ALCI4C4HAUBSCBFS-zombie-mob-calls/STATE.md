---
phase: finalize
parent: U-45X757YODQ7ARBVM
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - The six calls (mork_core_actor_set_motion, _start_attack, _start_flinch, _set_head_yaw, _spawn, _despawn) are gone from the public header and approved-headers; no C API call steers a table actor; check, analysis and timeout 10m mise run test pass at the branch tip, times recorded
  - The core's scripted crowd reproduces crowd.c's scenario (module tests); crowd.sh runs locally in software render with the same "N spawned" and triangle and bone counts as main
  - crowd 128 and 256 on the reference machine do not regress against main (frame.p99, actors-pump p99, actors GPU share, actors-script)
---

# task/zombie-mob-calls

## Purpose
Retire the calls that steer table actors from the C API (zombie task 4): the core runs the crowd bench's scripted crowd itself, so a client steers no actor.

## Scope
In: the six calls (`mork_core_actor_spawn`, `_despawn`, `_set_motion`, `_start_attack`, `_start_flinch`, `_set_head_yaw`) leave the C API; the crowd of client/src/crowd.c becomes the core's (`capi/src/crowd.rs`), stood by `mork_core_crowd_stand`; `capi/tests/c_api.rs` follows.
Out: the core's table methods (the remote path and the crowd use them); the 3-mob client-only crowd of ordinary play, which keeps working unchanged; moving crowd.sh into the harness (S7b).

## Context & constraints
- The remote path cannot carry the bench: the wire tells state, last build, chasing and wielded (`ActorWire`), no head yaw, flinch or mob attack, and carries at most MAX_ACTORS = 31 actors per client, while the bench runs 64..4096.
- `mork_core_actors_view` hands out remote rows' handles too, so a public steering call lets a client override the server's word on any actor (B-TMKXP2T44GQ4IJ27, D-B55FU43Y54ZJ5EEM).
- The crowd lives in capi, not core: it is the client's own, stood in the client's table, and the pump that scripts it is capi's. It is scripted before the table's pump and timed as `ActorsScript`, as the C side timed it.
- The crowd's room is carved from the session block with the table, so nothing of it is on the heap (D-VJ4AJBXXRDPTBKNA); standing it is the first frame's work, where the C crowd allocated at load.
- crowd.sh's name, arguments and output lines are unchanged.

## Next
Finalize: harvest, then close.

## Evidence
- Commits: 59f98eec (criteria and harvest), baf16481 (the port and the retirement), e4a0660f and 6a8fbc88 (comments, the before and after figures), 198437c5 (the crowd in the session block, after review).
- The crowd's room (one slot a table slot) is laid with the table in the session block (`Actors::lay`, the one arithmetic that measures and fills), so standing and scripting it allocate nothing (D-VJ4AJBXXRDPTBKNA): `standing_and_scripting_the_crowd_allocate_nothing` failed with 2 allocations on the heap-held crowd and passes now.
- Module tests (`capi/src/crowd/tests.rs`): the same count and kind make the same crowd, also across tables; members 0, 1 and 127 of a mixed crowd of 128 equal what main's `crowd_spawn` drew (a C program of its draw, printed to nine digits); a crowd of one kind moves as the mixed one; shares come out as drawn; events fire on their phases; attacks and flinches start in the step that crosses them and not before; a glance turns the head to the camera; heads turn toward the camera; the crowd never touches an actor beside it (before or after it in the table, or a slot's next incarnation); a count the room or the table cannot hold, up to `u32::MAX`, is refused before any actor spawns and leaves the table as it was; an unknown kind (also of none) or a second crowd is refused.
- `capi/tests/c_api.rs`: `mork_core_crowd_stand` is refused with no session, an unknown kind (also of none), a null corner or side, a count of `u32::MAX` or beyond the table (which leaves none standing), is refused a second time; the pumps count one `ActorsScript` timing each, as the core scripts its crowd; two pumps of half a second move a row; the view shows its rows on the grid.
- Before, main's code, crowd on the reference machine (deploy, 20 s window, unsynced):

  | run | frames | fps | frame p99 (thread cpu) | frame-interval p99 (wall) | actors-pump p99 | actors-script p99 | gpu-actors p99 | drawn / triangles / bones |
  |---|---|---|---|---|---|---|---|---|
  | 128 | 2924 | 146.2 | 2848..2879 us | 7168..7231 us | 1248..1263 us | 98 us | 2000..2007 us | 129 / 278594 / 2354 |
  | 256 | 2306 | 115.3 | 4064..4095 us | 8960..9087 us | 2432..2463 us | 158..159 us | 3744..3770 us | 257 / 542274 / 4658 |

- After, the branch with the crowd on the Rust heap (baf16481's code; two runs of each count, the second run b; the run b of 128 was lost to a later 128 run overwriting its logs, its frames and fps are not kept):

  | run | frames | fps | frame p99 | frame-interval p99 | actors-pump p99 | actors-script p99 | gpu-actors p99 | drawn / triangles / bones |
  |---|---|---|---|---|---|---|---|---|
  | 128 | 2923 | 146.1 | 2880..2911 us; b 2848..2879 | 7232..7295 us | 1264..1279 us; b 1264..1279 | 85 us; b 85 | 2000..2007 us; b 2000..2006 | 129 / 278594 / 2354 |
  | 256 | 2306; b 2311 | 115.3; b 115.5 | 4096..4159 us; b 4096..4159 | 8960..9087 us | 2464..2495 us; b 2432..2463 | 148..149 us; b 146..147 | 3744..3771 us; b 3744..3770 | 257 / 542274 / 4658 |

  Judged: no regression. The load is the same (identical drawn, triangle and bone counts, the same fps), the script's p99 is lower (98 to 85 us at 128, 158 to 148 us at 256), and every other p99 is within one or two histogram buckets of before (frame p99 +0..1.1 %, actors-pump p99 +0..1.3 %), which a repeat of the same code moves as much (frame p99 at 128 reads 2880 and 2848). The means of frame and actors-pump read about 3 % (128) and 8 % (256) above before in those runs while their p50 and p99 do not move; the back-to-back runs above show that spread between runs of one code.
- The branch tip (198437c5, the crowd in the session block), and the drift looked into (S3): crowd 256 on the reference machine run back to back, main's base (9f014f6a, the branch's merge base), the tip, the base again, each after the host waited for quiet; crowd 128 at the tip once. The summary prints p50, p95 and p99 only, so the low tail shows in p50 and the mean:

  | run | frames | fps | frame p50 / p99 | frame mean | actors-pump p50 / p99 | actors-pump mean | actors-script p99 / mean | gpu-actors p99 |
  |---|---|---|---|---|---|---|---|---|
  | 256 main | 2312 | 115.6 | 3936..3967 / 4096..4159 us | 3840 us | 2272..2303 / 2432..2463 us | 2226 us | 172..173 / 73 us | 3744..3772 us |
  | 256 tip | 2312 | 115.6 | 3904..3935 / 4064..4095 us | 3762 us | 2272..2303 / 2432..2463 us | 2180 us | 148..149 / 61 us | 3744..3770 us |
  | 256 main again | 2306 | 115.3 | 3904..3935 / 4096..4159 us | 3771 us | 2272..2303 / 2432..2463 us | 2184 us | 172..173 / 71 us | 3744..3771 us |
  | 128 tip | 2918 | 145.9 | 2688..2719 / 2816..2847 us | 2694 us | 1136..1151 / 1216..1231 us | 1141 us | 71 / 37 us | 2000..2007 us |

  Judged: the drift was not real. Two runs of main's own code differ as much from each other (frame mean 3840 vs 3771 us, actors-pump mean 2226 vs 2184 us) as the tip does from either (3762 us, 2180 us), the percentiles agree to the bucket, and the tip is at or below main on every row, the script's mean and p99 included (73 and 172 us on main, 61 and 148 at the tip). The higher means of the earlier after runs (below) were the host's between runs, not the branch's.
- Local `MORK_SOFTWARE_RENDER=1 scripts/crowd.sh 128` on the branch: exit 0, "actors: 128 spawned over 31 m", "actors: 129 drawn, 278594 triangles, 2354 bones", the same as main's run on the reference machine.
- Times at the branch tip after review 1: `mise run check` 5.9 s (32 s cold before the first change); `mise run analysis` 12.3 s (9.7 s before); `timeout 10m mise run test` 2 min 24 s wall, passing (the suite 95 s of its 151 s budget, unmeasured on the build host); `dev-proc check` ok.
- `rg` for the six names and `MORK_MAX_WINDUP_SECONDS` over the tree: only the core's table (its method names and `MORK_MAX_WINDUP_SECONDS`) and `.work` documents remain.
- Review 1's two Musts fixed (198437c5); the re-review's verdict: merge. Branch CI run 49588083944 passed.
- Merged on main as d09d5e41; on the merged result `mise run check`, `mise run analysis` and `timeout 10m mise run test` pass (the suite 94 s of its 151 s budget).
- S3, the back-to-back crowd 256 runs above (main, tip, main again), judged the earlier drift the host's between runs, not the branch's.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: the crowd bench is the core's scripted crowd; the C API steers no actor → D-SMS3YQGY5HXLLELU (structural)
- [x] process: lead rewords zombie PLAN task 4 to its intent → reworded and marked done with d09d5e41
- [x] backlog: (owner, non-blocking) should ordinary play keep its 3 client-only crowd mobs? → B-VLZ5LCHCK444K56M (they come from content/local/client.ts's `world.actors: 3`)
- [x] process: lead to repoint B-H4A3HQP4RZLBSDJG (crowd.c → capi/src/crowd.rs) → repointed
- [x] process: lead to repoint the zombie PLAN's task 4 and the avatar slice's STATE and DESIGN, which name the four calls and client/src/crowd.c (→ mork_core_crowd_stand, capi/src/crowd.rs) → PLAN repointed; the avatar slice is closed, and the shared-world milestone's dated review files are snapshots of their day, left as they read

## Log
- 2026-12-15 initialized
- 2026-12-15 phase initialize → execute
- 2026-12-15 blocked: the remote path cannot carry the bench's flinch, attack and head yaw
- 2026-12-15 unblocked by the lead: the core runs the bench's crowd; criteria and harvest replaced
- 2026-12-15 crowd ported into capi, six calls retired; before and after crowd 128 and 256 measured, no regression
- 2026-12-15 code review 1 applied: the crowd in the session block, the draw pinned, the pump's script seen from C, crowd 256 run main, tip, main
- 2026-12-15 phase execute → finalize
- 2026-12-15 harvested: D-SMS3YQGY5HXLLELU, B-VLZ5LCHCK444K56M; B-H4A3HQP4RZLBSDJG and the zombie PLAN's task 4 repointed
