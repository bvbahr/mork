# Overarching review 11, 2026-12-09 (main at 57817a6, since review 10 at ff1c1b3)

Reviewer: openai-codex/gpt-6.2-astra through pi, read-only. The lead checked findings 1, 3 and 4 against the code (ui-analyze.sh keys on dep_pin alone; test.sh budgets the undrawn steps on CI); 2, 5 and 6 are record wording.

1. **A warm store can hide an incomplete Luau pin.** `scripts/env.sh:54–65` gives a dependency a new source folder when its selected paths change. `scripts/ui-analyze.sh:12–28` uses that folder to build, but keys the analyzer on the **commit alone** and accepts a cache hit before checking the source. At the same commit, a path selection that omits analyzer sources can therefore pass on a warm host and fail on a cold one. The analyzer key is wrong, not the sparse-pin rule. CI’s outer key includes `client/deps.pin` (`.github/workflows/ci.yml:69–83`), but that does not protect the shared host store.  
   **Backlog — Key the Luau analyzer on its source-folder identity.** Use the checkout-independent identity from `dep_dir luau` in the analyzer description; check that changing only the selected paths cannot reuse the previous analyzer.

2. **The build-flake learning turns a test precondition into a gameplay rule.** `.work/learnings/L-E6KBK27TNMYCECM4-…md:14–17` says walking players’ builds are denied. `server/src/sim.rs:673–689` checks residency, then judges the build from the actor’s position at the start of the applying tick; `core/src/build.rs:195–204` judges whether the aim meets the target. Neither rejects movement itself. Standing still is the right control for `server/tests/allocation.rs:184–199`, not a condition other clients must satisfy.  
   **Record fix —** “A moving player can build. If the player has moved since the scripted client aimed, the server may judge the same look from a different position and deny the build. `steady_ticks` waits for a still, grounded player, settled residency and a current client view so its allocation check does not also test moving aim.”

3. **The readable-font handoff sends the remaining measurement to the wrong host.** `.work/task/U-JTTGTG5UFUWOTXUR-readable-font/STATE.md:32,52` leaves the cost of drawing text to the milestone measure but names the build host. `AGENTS.md:20–22` reserves that host for judging suite time; `scripts/deploy.sh:2–11` is the route for measuring the game on the reference machine. The handoff is wrong.  
   **Record fix —** Replace the last sentence of the Harvest line with: “The frame cost is not yet measured. At the milestone measure, run the frame scenario through deploy on the reference machine; the build host judges suite time only.”

4. **The font’s CI evidence labels the wrong part of the suite as budgeted.** `.work/task/U-JTTGTG5UFUWOTXUR-readable-font/STATE.md:40` calls the 92 seconds the *drawn* steps. `scripts/test.sh:99–103` applies the CI budget to the **undrawn** steps. The total and the CI-budgeted subtotal answer different questions; the record makes a passing run look like evidence about the opposite workload.  
   **Record fix —** “CI 48209368737: 130 s for the whole suite; 92 s excluding drawn steps, within CI’s 105 s budget. This was not a judged build-host run.”

5. **Two live font records still describe debugtext as the current renderer.** `.work/task/U-JTTGTG5UFUWOTXUR-readable-font/DESIGN.md:3–5` says “Today”; the unit’s `STATE.md:19` makes the same present-tense claim. In fact, `client/src/window_main.c:171–179,221–224` sends both status text and the crosshair to `client/src/screen_text.c:31–54`, which draws on ImGui’s background list; `client/src/ui_render.c:64–75` installs the embedded font. The historical comparison is useful, but the stated current state is wrong.  
   **Record fix —** Use this opening in both records: “Before this task, the status text and crosshair used sokol debugtext and the UI used Dear ImGui’s default font. At the owner’s request, both now use Intel One Mono through Dear ImGui. Readability in play awaits the owner’s judgement.”

6. **Review 10 corrected the crowd work order, but the limits rationale still says the instrument lacks framing.** `.work/slice/U-X5SCOV2KF2G6VDXU-limits/DESIGN.md:55–57` cites lost framing as an open reason to prioritize actors. The same design at lines 65–69, `content/sets/trial.libsonnet:18–23`, and `scripts/crowd.sh:11–14` agree that the framed, single-kind run exists. What remains is measuring and judging it, as the corrected `B-RETNLXFQNLMZ63M3:8–11` says. The rationale is stale; no new work item is needed.  
   **Record fix —** “Actors first: `trial-actors` restores the framed, single-kind crowd. The horde milestone still needs a measured run and a judgement of the combined actor and upload GPU time.”

## Applied (on main, 2026-12-09)
- 1: B-BDVKRZ4LN3FNCF6B (p2).
- 2: L-E6KBK27TNMYCECM4 retitled and reworded: a moving player can build; standing still is steady_ticks' control, not a rule on players.
- 3: readable-font STATE.md: the perf line and Next send the frame cost to the milestone measure on the reference machine.
- 4: readable-font STATE.md: the CI evidence line as given.
- 5: readable-font DESIGN.md and STATE.md Purpose: "Before this task …".
- 6: limits DESIGN.md's "Why this order": actors first, `trial-actors` restores the framing, the measured run and judgement remain.

## For the owner
Nothing.
