# Plan

Each step is one brief and one review, and leaves the branch working with its tests. The base game has no map, so nothing changes for a player until the new ground lands. DESIGN.md has the why of each.

## Steps
- [ ] **1. The seed's ground is read through a square.** Every reader takes the ground it is given, and the compiler lists those that were missed. The map becomes plain data of fixed room. The stand-in ground from `List::foot`. Readers that DESIGN.md says must wait are marked, and refuse a content with a map until their step. *First, because a reader that cannot wait would prove the design wrong.* Test: the voxel, the chunk, the column and the far reader agree over a border.
- [ ] **2. The table, alone.** States, slots, askers, order, hand-out, taking in; the piece shared with the chunks' load slots is taken out of the residency; the worker thread; sizes and refusals at load. Tests: the table beside the plain second one, and the sizes.
- [ ] **3. The server lives on it.** Chunks, wants, the spawn's squares, the seat held at the gate, the desk, the squares before the first tick, the stats and the line at the start. Far mobs stand and hang until step 4. Tests: eight who come back, prompt and slow, the join given up, back and forth at a border, the desk.
- [ ] **4. Far mobs.** *Shown to the horde's lead before it is built:* a point may be "not there", marked apart from "past the allowance"; the far reader takes the table; a falling mob hangs. Tests: the fall where four squares meet, the far mob after a restart.
- [ ] **5. The run on the reference machine,** as in DESIGN.md, point 9, with its limits. The first try is made as soon as step 3 works, without mobs' reads, to learn early if the pace fails. The one that counts comes after step 4.
- [ ] **6. The client.** Its slots, its task, the walk that waits. Test: the replica over a corner and after a leap. By hand: a real client on a server with a map walks over a border, and no chunk differs from the server's.
- [ ] **7. The close.** The suite's time on the measuring host beside main's, the documents, the harvest.

## Children
None. After this unit, in this order, each on this branch's line and each designed for itself:
1. what a chunk of the new ground holds: nodes, facets, and the road's surface, in place of the stand-in
2. how a body, a ray and a dig read it, near and far
3. the far tier's allowance on it, with the horde's lead
4. buildings at places, and the lone ones
5. caves that keep off roads and places
6. light and looks: tunnels, a road's edge
7. how a hunt goes over it: routes on facets
8. a teleport, or a respawn away from the spawn, if the game wants one: it asks before it looks for a place

## Verification
By success criterion. DESIGN.md, point 8, has for each test what would disprove it, and its seconds.
1. *There at a fixed tick, and the same with slow workers:* the table beside the plain second one, and the eight, prompt and slow. For the client only that its squares are equal, see DESIGN.md's open questions.
2. *Eight stand in time:* in ticks by the test of the eight, and on the reference machine by step 5's run.
3. *Nothing reads a square that is not there:* the types of step 1, and the four cases named, in steps 3 and 4.
4. *Sized at load:* the block's count, and content that does not fit, in step 2.
5. *The suite's time:* 2.2 s estimated and 3 at most, measured in step 7 and written down at each step.
