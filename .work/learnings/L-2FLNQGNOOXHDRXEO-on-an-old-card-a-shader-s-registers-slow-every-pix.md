---
date: 2026-12-29
read_if:
  - you add code to a world fragment stage, arrays above all
  - a view costs more GPU time than the pixels that run the new code explain
  - you tidy a shader, a starting value nothing reads above all
  - you rule out registers, or time a shader with some of its lights or beams absent
refs:
  - client/src/terrain.c#TERRAIN_FS_GROUND
  - client/src/beams.h#BEAMS_GLSL_CLEAR
---

# L-2FLNQGNOOXHDRXEO On an old card a shader's registers slow every pixel, those that skip the code too

## Observation
A fragment stage keeps room for as many vector registers as it ever holds at once, in every pixel it draws, whether or not that pixel runs the code that needs them. On the reference machine's card (GCN 1, `verde`) a SIMD has 256 of them to share between the groups of pixels it works on at a time: up to 24 give ten groups, 64 give four, 84 three, 128 two, and more leaves one.

Terrain's stage with a carried light and a flashlight held 76 (three groups). A rule for natural ground that read 27 to 36 voxels into arrays took it to 256, one group, and every pixel of terrain paid for it: with a flashlight and a glowstick in a porch 9.06 ms became 11.33, though the glowstick changed not one pixel there. Skipping the rule where it can't show, so that no pixel ran it, gave back 0.15 ms. The same rule written to go through its nine columns one by one, each done with before the next, holds 64, four groups, and takes 8.90 ms.

Vector registers and groups a SIMD, before and after (c66e015b4 and c0b88ac31), as the compiler gives them without the card. In brackets what radeonsi itself says on the reference machine of the shaders it made there; those with no number were not looked at. Its "before" is of the same form with the distance bound added, which changes no register offline.

| what the driver compiles | before | after |
|---|---|---|
| a carried light and a flashlight | 256, 1 (256, 1) | 64, 4 (64, 4) |
| a carried light alone | 256, 1 | 64, 4 |
| a flashlight alone | 56, 4 | 56, 4 |
| neither | 24, 10 | 24, 10 |

After it, cracked faces hold 64 with a carried light, ladders 84 (84 on the reference machine), trim 56.

The driver compiles a stage anew where a uniform that is a whole number and tested in a branch is 0 (radeonsi, `InlineUniforms`), as `carried_count` and `beam_count` are. So a view with a flashlight alone never held the carried light's code: that it cost nothing more said nothing about the other pairs. That is how registers were wrongly ruled out at first.

What brought them down, in the order of what it gave:
- One loop that finishes a column at a time, in place of arrays for the whole square: 256 to 120.
- What only one kind of face needs is worked out inside that kind's branch, for each light anew: to 80.
- Nine picks written out became a loop: to 76.
- The 36 levels packed in five words before the loop, so that the blocks they came from can be let go, and the point worked out anew for each light: to 64.

Two more, from the beams' walk (`beam_clear`, client/src/beams.h), offline, of the plain stage with a carried light and a flashlight. Each alone left it at 84, three groups; both together give 64, four groups:
- A struct declared before a loop, filled in it and read after it, given a starting value that nothing reads. Without one the compiler keeps room for it from before the loop. It looks like something to tidy away.
- A function called in a loop left by one `return` at its end, that says in its value whether the walk is over, in place of several `return`s and an `out bool`. The compiler has no calls: it puts the function in the loop, and each early `return` becomes a flag held to the end.

## Why it matters
The price of a shader is not only what a pixel runs. Code that no pixel reaches can take two thirds of the card's work away from all of them, and no count of pixels or reads shows it.

To look at it on any machine with Mesa, without the card, `RADV_FORCE_FAMILY=verde` makes RADV compile for it, with the same compiler (ACO) radeonsi uses for GL. The stage is joined as the client joins it, its uniforms are put in blocks and its varyings given places for Vulkan, `glslangValidator -V` compiles it, and `VK_KHR_pipeline_executable_properties` gives "VGPRs" and "Subgroups per SIMD". For each pair the driver makes, the test on the count is written as `false` first. Its numbers were within 8 registers of what radeonsi itself says on the reference machine (a debug message a shader, through the GL debug callback: "Shader Stats: ... VGPRS ... Max Waves").

On the reference machine no build of one's own is needed: with `AMD_DEBUG=vs,ps,stats MESA_SHADER_CACHE_DISABLE=1` among `MORK_DEPLOY_ENV`'s words, any run's client log has a line "Shader Stats" for each stage the driver made (Mesa 25.0.7, 2026-12-31). `AMD_DEBUG=shaderdb` prints nothing there, as it speaks only to a debug callback. The lines don't name the stage: tell them apart by code size and by their order in two logs of the same run.
