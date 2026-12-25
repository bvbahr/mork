---
status: accepted
importance: structural
date: 2026-12-23
read_if:
  - you change what ground is solid, or how it is drawn, walked, shot at, dug or built on
  - you write a terrain generator
  - you pick up slice/ramps, or make a mob or a vehicle meet the ground
refs:
---

# D-BBQJOQ6UQIO44Q34 Natural ground is a depth field whose facets are drawn, walked and shot; blocks are samples of it

## Context
The owner chose faceted shapes for the look (D-CY5FH4CY3BX7P2ZV), but the study only drew them over half-metre steps, up to 0.75 m from the ground that feet and shots met. A trial built them as the world's own shape (task/look-ground at b6c4fcc3; DESIGN.md of U-KZHVP37SBDUUYH37, "The ground"), and the sheet look-ground asked.

## Decision
The owner, 2026-12-23, on the sheet look-ground (ground = facets, steep = 50, cuts = rough, building = hanging, "overall looks good"):
- The facets are the real ground: natural ground is walked on, shot at and dug where it is seen.
- What is dug and built stays on the half-metre grid.
- Natural ground is walked up to 50 degrees, by players and zombies alike. That is where to start; the number is easy to change.
- Dug ground looks rough-hewn: drawn corners move by up to about 10 cm, and what is solid does not. Placed blocks are drawn square. Amended by the owner, 2026-12-25, on the sheet building-blocks (placed = yes): a block whose content gives it a finish has the slanting painted borders of that finish wherever it stands, placed by a player or laid by the generator, so that a repair does not show. Its shape stays square; the border is up to 7 cm off the block that breaks, and the aim mark shows the true one.
- How a body moves over facets is proved first, in low tunnels above all, before any of slice/ramps' work is removed.
- "we should spike vehicles on the ground. Can we use rapier?": a car is tried on it with Rapier. That spike is not the engine decision (milestone/vehicles).
- "we need to fix the ground left hanging in its own slice": U-NKRKKR4ZQKDC7326.

The owner, 2026-12-23, on the sheet rough-ground (plan = yes, ramps = stop):
- Far hills are facets too. That replaces the steps they chose on the sheet look-study, when near ground was steps as well.
- The new ground comes into the game after zombies can bash. The body's box is proved before that, on a branch.
- Slice/ramps stops. What it built stays, switched off, until the box is shown to work. A way for a player to build a slope is a goal of milestone/vehicles.
- "let's also measure and see if there are choices we can make to improve performance".

How rough the ground is follows from the place (D-NX5OKNFBX6N4WQQT).

How it is built, as the trial did it: worldgen answers how deep a place lies in the ground, at the nodes of a 2 m lattice, and the ground is linear between them. A natural block is solid where that depth at its middle is above zero. A dug or placed voxel is marked in its own word (D-WAOXUGTAMGD2HA2M) and is a whole cube or nothing.

Until the new ground is on main, main's voxels are the ground, and work there is built against them.

## Why
The owner wants the shapes they chose, and feet and shots on the ground that is seen. Facets drawn over hidden ramps would part the two by up to a metre. Ramps are nearer done, but they are eased steps, not those shapes.

## Consequences
- A new generator, so every world starts anew: one change with the relief, trees and rocks of D-EMEOATUI2UBTABFN. Every generator, a mod's too, has to answer a depth.
- When the new ground lands, slopes derived from neighbouring blocks go, and D-QZISIUP3SJF32466 and D-BS55ZLRSLFWP4UP5 with them. That each material slopes by its own amount goes too.
- One block up is walked and two are a wall (D-4DJW22T654YXHX4K) between cut or built faces. A block placed on natural ground stands 0.25 to 0.75 m up, and on gentle ground players and zombies are to walk up it all the same (sheet rough-ground). No height of step keeps both rules, so the step is to count blocks. That has to be tried, and the owner is asked again if it does not hold.
- What is seen in dug ground can be about 10 cm off what feet and shots meet.
- Our reading for the horde's straight walk (D-4CAVBY52XNUR55NB), to be tried with the body's box: near players a mob stands on the same ground as a player, by the same step. It is blocked by a rise above its step height, by natural ground too steep on the way up, or by no room for its body, and slides along each as along a wall.

Open:
- worldgen bit-exact on every platform (D-276Z5EFVMZJ73CIW), which the trial does not hold to: it works out the hills in floating point, and no hash was compared between two platforms. The depth at a node has to come from integer or owned maths. From there on the trial is exact already: a node's depth is rounded to a 256th of a voxel, and a block's middle weighs its nodes in eighths
- the surface far mobs stand on: ground nobody holds is read a block at a time, within a bound of reads, and the field needs nodes and marks
- whether a body slides on ground past the limit, and what jumping up it or going down it does
- how far facets show large diggings and buildings, which the field does not know, and how the seams between near and far lattices close
- how a player builds a slope for a car
- edits of several voxels with several players, and what the ground costs to run: neither is shown
