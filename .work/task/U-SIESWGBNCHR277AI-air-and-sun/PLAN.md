# Plan: task/air-and-sun

The trial is designed in DESIGN.md. What is thought out for the steps after it is in CARRIED.md.

## Pinned
- **The build from before the unit** is `6ab033418`. Pictures, contrast and the played night are compared with it.
- **For all timings** the old build is the commit of main that the trial starts from, since `6ab033418` has no crack runs. The cracks came with `dbffe653e`; the horde's shadows by the limb are chosen and still to come (task/rough-crowd), and with them the start is written here, before the first run.
- **The scenes** of the pictures and of the night are written on the pinned build and committed before the first shot. The trial changes only the values this unit moves.

## 1. Timers
The span around terrain and sky, the sky's own, and the window's pass. They come after the cracks, whose drawing changes the same files, and are the first commit of the trial's branch, so that they can be laid on the old build as well. The sky is a clear colour today, so its timer has nothing to time before the trial draws one. Terrain's limit is written down today, but no ordinary scene is held to it, so DESIGN.md's scenes are entered with their limits.
- *Files:* `client/src/gpu.h` and its source, `window_main.c`, `figures.c`, `capi/src/timings.rs`, the harness's lists of timings, `tools/harness/trials.json`.
- *Proof:* the harness's tests find the new timings in a log, and a log over a limit fails.

## 2. The trial, not merged
**Conditions before its first run:**
- The rougher shadows are on main, and the trial's branch starts there. The cracks and their two runs are there since 2026-12-25.
- Terrain is drawn by three pipelines since the cracks, and the chunks with a damaged block have their own (D-ZS43UVPNS5JBWJAV). The light goes into what all three share, and a picture with a cracked wall in it shows that no border is seen between them.
- The timers are in both builds.
- The sets that do not exist yet are written: the picture that is mostly sky, the window of 1080 lines, and the shipped view with the crowd by night.

**What it touches:**
- *Terrain's shader,* only what comes after the albedo: the face share, the `lit_surface` call and the final `fade`. Not `cracked`, not the albedo's lines, not the block's number, not the vertex stage. mork-lead-1 is told the lines.
- *Other files:* `client/src/sky.h`, `sky.c`, `light_check.h`, `actors_render.c`, `world_target.c`, `window_main.c`.
- How the numbers reach the shader may be rough. What the shader does with them is DESIGN.md's arithmetic.

**What it brings:**
- All scenes of the table, on the reference machine.
- One page for the owner, side by side: the pinned build, the study's values and the proposed ones, over a day and at night, with zombies at the five distances, and a room lit by a torch. The contrast figures go with it.
- A build to play, and the night on it and on the pinned one.

**What follows:** what is too dear is cut in DESIGN.md's order and measured again. The owner's rulings are recorded with their values. The branch is deleted once values and figures are in the records.

## 3. The steps that land
Each leaves main shippable, and gets a short design and a review before it is built. In this order, as far as is known now:
1. states and the sun's height as content, with today's colours
2. shade, its floor and its signal, on terrain, slopes and actors
3. sky and haze, with the fog's beginning in both views
4. the tone curve, which needs only the first
5. the three states and the close: all scenes and the night once more against the pinned builds, and the owner's word

A step that changes a shader runs the wall of cracks and the standing scene again.
