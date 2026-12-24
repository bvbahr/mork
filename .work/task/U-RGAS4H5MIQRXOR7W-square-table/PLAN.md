# Plan

Each step is one brief and one review, and leaves the branch working with its tests. The base game has no map, so only step 2 changes anything for a player before the new ground lands. DESIGN.md has the why of each.

## Steps
- [ ] **1. The table, with nothing reading it.** States, slots, askers, order, hand-out, taking in; the piece shared with the chunks' load slots is taken out of the residency; the worker thread; the map as plain data of fixed room; sizes and refusals at load; the counts by tick. It rides in the server of a content with a map, whose ground stays today's. Then a first try of the run's scene A on the reference machine. *First, because the pace under the server's own load is what most likely proves the design wrong, and this is the least that shows it.* Tests: the table beside the plain second one, and the server's sizes.
- [ ] **2. A departure by the tick alone.** *Shown to the horde's lead before it is built.* The seat, the character and its time of play are free on the tick that sees the player gone, and only the lane's buffers wait for the threads. The tests that hold a seat open by an answer are written anew. It stands by itself and could land on main without the rest. Test: a departure with an answer out, and another who joins at once.
- [ ] **3. The seed's ground is read through a square.** Every reader takes the ground it is given, and the compiler lists those that were missed. The stand-in ground from `List::foot`. Readers that must wait refuse a content with a map until their step. Test: the voxel, the chunk, the column and the far reader agree over a border.
- [ ] **4. The server lives on it.** *The desk's refusal and the held seat are shown to the horde's lead before they are built.* Chunks and tops that go with their square, wants that are owed, the spawn's squares, the seat and character held at the gate, the desk's refusal, the squares before the first tick, the stats and the line at the start. Far mobs stand and hang until step 5. Tests: eight who come back, prompt and slow; the joins with every character taken; the wants; back and forth at a border; the desk.
- [ ] **5. Far mobs.** *Shown to the horde's lead before it is built:* a point may be "not there", marked apart from "past the allowance"; no point is read past 16 m from where the turn began; the table is asked before the edits; a falling mob hangs. Tests: the fall where four squares meet, the far mob after a restart.
- [ ] **6. The run on the reference machine,** as in DESIGN.md, point 9, both scenes with their limits. It settles whether joiners need a share of the six chunks. If they do, the share is built here and the run made again.
- [ ] **7. The client.** Its slots, its builder, its task, the list that waits. Tests: the replica over a corner, after a leap and with far chunks; the client's sizes. By hand: a real client on a server with a map walks over a border, and no chunk differs from the server's.
- [ ] **8. The close.** The suite's time on the measuring host beside main's, the documents, the harvest.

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
1. *There at a fixed tick, and the same with slow workers:* the table beside the plain second one, the departure, and the eight, prompt and slow. For the client, that its chunks are the server's however late.
2. *Eight stand in time:* in ticks by the test of the eight, and on the reference machine by step 6's run.
3. *Nothing reads a square that is not there:* the types of step 3, and the four cases named, in steps 4 and 5.
4. *Sized at load:* the blocks' counts, and content that does not fit, in steps 1 and 7.
5. *The suite's time:* 2.5 s estimated and 3 at most, written down at each step and measured in step 8.
