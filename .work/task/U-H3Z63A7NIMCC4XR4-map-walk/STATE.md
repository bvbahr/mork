---
phase: finalize
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-24
success_criteria:
  - From a checkout of the trial's branch one command starts the real client in a world laid out by the map's squares, on this host and on the owner's, and puts one at a place, a tunnel, a deep cut or a crossroads by name
  - One can go from one place to the next along the road between them, through a tunnel on the way, and tell the kinds of road, country and place apart
  - The wider spacing DESIGN-map.md names can be walked beside the one chosen
  - The owner has said from the client what they think of the distances, the cuts, the tunnels and the straight roads, and DESIGN-map.md holds their answers
---

# task/map-walk

## Purpose
Let the owner walk the map before the real generator is built on it. Its numbers were tuned on maps seen from above, and one sees 184 m on foot, so what is most likely wrong with it (DESIGN-map.md, "What is most likely wrong") can only be judged from inside. Changing a rule after the generator exists costs far more.

## Scope
In:
- a trial on a branch that is never merged: the look study's client over ground made from the map's squares
- a stand-in for what stands at places and alone, enough to tell a town from a village and a farm
- both spacings, and a car's speed to try the distances at
Out:
- the generator itself, its table of squares, its pace, joining and the wire (the slice's next task)
- facets as the ground's own shape, and the step on them (task/facet-body)
- how a place or a road is to look (milestone/own-art)

## Context & constraints
- The code of the squares is task/map-squares', reviewed and not on main. The client is task/look-ground's, whose branch point is far behind main; it is thrown away too.
- The ground's height comes from the squares' own code, not from the sketch, so that what the owner judges is what the generator will make.
- The look's client smooths a world of voxels into facets. So a slope is drawn nearly as it will be, and is walked in steps of half a metre as today.
- Squares are built where they are asked for, and a chunk may wait for one. How long says nothing of the pace.

## Next
Done: the owner's answers are in DESIGN-map.md, "What the owner answered". The trial's branch stays on the remotes while task/woods-and-rocks takes its pictures on it.

## Evidence
- The trial is branch task/map-walk at 178e0a44, `client/look/play.sh map <where>` and `map-wide <where>`. It was started on this host under software rendering only: not on a real GPU, not with mouse and keyboard, not on the owner's host.
- The ground is the squares' own: 312 chunks over 81 squares (344 with the wider spacing) differ in no voxel from the field worked out from the squares' code apart from the generator.
- A body stepped by the core's own step walks every road near the start both ways, 116 walks and 111 km, without a stop and at most 0.9 m off the road's height, at a walk and at 15 m/s. Tunnels and deep cuts rest on one road there, which has both.
- Nineteen pictures lie beside the sheet.
- The owner walked the map from the client and answered all seven questions on 2026-12-24 (shelf, map-walk/map-walk.answers.jsonl): distances right, the wider spacing, cuts and short tunnels kept, daylight fading into tunnels, gentle bends to be tried, no waiting for a slow square.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: the edge of a road follows the 2 m facets and looks like a saw; a road needs a surface and an edge of its own (milestone/own-art)
- [x] backlog: the floor and walls in the middle of a 30 m tunnel are black; the owner wants daylight near the mouths and black deep inside
- [x] learning, dropped: the wider spacing leaves roads and junctions as they are and only changes which junctions hold a place, so the two look alike on a short walk. The spacing is chosen, so nobody will compare them again
- [x] perf: nothing on main changed; the trial's client was never timed
