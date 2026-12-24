# Plan

Each step is one brief and one review, and leaves the branch working with its tests. Nothing changes for a player, as nobody reads a square yet. On this branch the base game has a map, so its server makes squares and holds them, some 13 MB with 264 actors. DESIGN.md has the why.

## Steps
- [ ] **1. The table.** States, slots, askers, order, hand-out, taking in; the piece shared with the chunks' load slots, taken out of the residency; the worker thread; the map as plain data of fixed room; sizes and refusals at load; the counts. Tests: the three of DESIGN.md, point 5.
- [ ] **2. The run on the reference machine,** as in DESIGN.md, point 6: the scene, its clients, what it writes down, five passes. If the pace fails, P and K are changed here and it is run again. Then the suite's time beside main's, the documents, the harvest.

## Children
None.

## Verification
1. *There at a fixed tick, and the order from the sim alone:* the table beside the plain second one, and the eight, prompt and slow.
2. *The pace under the server's own load:* step 2's run, by its six limits.
3. *Sized at load:* the block's count, and content that does not fit.
4. *The suite's time:* 1.2 s estimated, written down in step 1 and measured in step 2.

## The parts that left
In the order they are built. Each is designed and reviewed for itself, just before. CARRIED.md has what was thought out for them. The criteria quoted are this unit's old five, C1 to C5, and where each went is at the end.

### 1. A departure by the tick alone
*A unit of its own. It needs nothing of the table and can land on main alone.*

**Purpose.** When a player leaves, a worker's speed may not decide what happens in the world. And a player who takes over their own session may not lose their character on the way.

**What is wrong today** (lines as of e7e49165; read in the code, not run):
- *The worker decides when a seat is free.* `take_asks` (server/src/sim.rs:1730) sees that the client has gone, keeps the character's place and takes the actor out. But `release` (sim.rs:2179) returns while any of the seat's answers is still `Queued` for a chunk thread. Only after that does it call `let_go`, which adds the time of play up to that tick (server/src/characters.rs:303), and free the seat. So the time of play, which decides who may be replaced, and the tick on which the next can join both hang on a thread.
- *A character can go to a stranger while its player waits.* A second join of the same player supersedes the first session and is put back to its gate (sim.rs:1602–1604). Once the first session is released, nothing marks the character or the seat as wanted. On the next tick the gates are asked in an order that rotates (sim.rs:1583–1585). A newcomer whose gate comes first gets the only vacant seat, and if every character's place is taken, `replaceable` (characters.rs:226) may name this very one: least played, and played less than `keep_character_after_s`. Then the player comes back to nothing.

**The rule.** At one point of the tick, before the joins, in this order:
1. *The knocks are read,* those of all gates, into a list of fixed room. A gate without one is not looked at again on this tick.
2. *The departures.* For each seat whose client has gone: the character's place is kept, the actor is taken out, the character is let go as of this tick, the seat's queues are emptied, its finished answers are taken back and those a thread still has are marked as dropped, and the seat is free. Nothing waits for a thread.
3. *Holds are looked over* (below).
4. *The joins are answered,* those with a hold first, then the others in the gates' order as today.

Knocks are read before departures, and not after. Someone who leaves and at once joins again has left before they knock. So whoever finds the knock finds the departure too, and D-76SZGSFVJWX72H5A holds without a rule of its own.

*Only the lane's buffers wait for the threads.* A thread passes a dropped answer on unbuilt, or finishes the one it is at. The network's task passes it on unsent, and the sim takes back the slot and its lent buffer without learning from it. All of that is there today (`reclaim`, `deliver`). The next client in the seat has fewer answer slots until then, which the world never sees. `Seat::Leaving` goes, and so do the three places where a join is put back because somebody is leaving.

**The hand-over to a knock that goes on.** If the player of a departure is among the knocks just read, their seat and their character are held for them in the same step, before anyone else is answered.
- While held, the seat is not vacant, and the character may not be replaced. No time of play runs. A stranger is answered as if both were taken.
- The knock is answered on the same tick, in that seat, with that character. Only one thing can make it wait: no actor's slot is free yet, because a freed one is held back from reuse for a while (`NoSlot::Held`, D-PLHL4VJV6T22U665). Then the hold stays and the knock is tried first on every tick.
- The hold is the player's and not the gate's. It ends when they are let in, or on the first tick whose knocks have none of theirs, as when they gave up or the 5 s ran out. A gate that someone else has taken since is not their knock.
- Two gates of one player: the first in the gates' order is let in, and the second supersedes it as today.

At most as many holds as gates, so the room is known at load.

**Tests** (module tests, no map, some 0.2 s):

| Test | What would disprove it |
|---|---|
| A player leaves with an answer queued, and a stranger joins on the same tick, once with a thread that is done and once with one that is not | a different tick for the seat or the admission, or a different time of play; an answer of the first sent to the second; a slot or a buffer that never comes back |
| Every character's place taken, a player's second join supersedes the first, and a newcomer's gate comes first in the order | the character replaced; the newcomer let in in place of the player; the player told that the server is full |
| The same with no actor's slot free until the hold-back is over | the seat or the character given away meanwhile; time of play that ran |
| The same, and the player gives up while waiting, and another takes that gate | a hold that is there a tick later; a hold that passes to the other |

The three tests of today that keep a seat open by an answer (sim.rs:5804, 5853 and the one at 5964) are written anew: the stranger there is let in on the tick the player leaves, as far as an actor's slot is free. The one for the only actor's slot stays as it is.

**What it touches in the horde's code:** `run_tick`, `admit_joins`, `admit`, `take_asks` and `release` in server/src/sim.rs, the marking in server/src/characters.rs, and the order in which an actor is taken out. That moves from after the joins to before them, on the same tick and still before the mobs step, so a mob loses its target on the same tick as today. Nothing in the tiers, the routes or the pack changes. To be shown to their lead before it is built.

**Criteria:** the departure's half of C1, "a replay with slow workers gives the same world and the same moves", for a server as it is today; the hold's half of C3, a join given up while it waits leaves nothing held.

**Open:** nothing from the check but what this text answers, and it has not been reviewed.

### 2. The server on the table
*Needs this unit and part 1. On this branch's line.* First the seed's ground is read only through a square, with the stand-in ground. Then the residency, the wants, the seat held for whoever comes back, the spawn's squares, the desk, and what is made before the first tick.

**Criteria:**
- C1 for the sim: "A square of the map handed out at one tick is there a fixed number of ticks later for the sim, and a replay with slow workers gives the same world and the same moves"
- C2 whole: "Eight who join at once and far apart stand on ground within the time a request for a seat lives, on the reference machine under the server's own load, and no square is late". Its run comes after part 3, so that the far mobs' reads are in it. It decides whether joiners need a share of the six chunks.
- C3: "Nothing reads or edits ground in a square that is not there", shown for one that turns back and forth at a border and a join given up while it waits
- C4 for what it adds: the spawn's squares, what is owed, the holds
- C5, some 1.4 s

**Carries over:** CARRIED.md, "For all of them" and "Part 2". **Open:** fair turns for owed wants, with the tests the check asks for. The desk's refusal and the holds are shown to the horde's lead first.

### 3. Far mobs
*Needs part 2. Shown to the horde's lead before it is built.* A point may be "not there", apart from "past the allowance"; no point is read past 16 m from where the turn began; the table is asked before the edits; a falling mob hangs. Then the run of C2.

**Criteria:**
- C1 for the far mobs: "there a fixed number of ticks later for the sim and the far mobs alike"
- C3, shown for a body that falls where four squares meet and a far mob after a restart
- C5, some 0.2 s

**Carries over:** CARRIED.md, "Part 3", and the run in "Part 2". **Open:** nothing known.

### 4. The client's squares
*Needs the stand-in ground of part 2.*

**Criteria:**
- C1's last part: "a client whose square is late only shows it late"
- C3 for the client: no chunk is made without its square
- C4 for the client: its slots, its builder and its lists are in the session's block, and content without a map pays nothing
- C5, some 0.5 s

**Carries over:** CARRIED.md, "Part 4". **Open:** what wakes the list that waits, with the tests the check asks for.

### 5. After these, as before
1. what a chunk of the new ground holds: nodes, facets, and the road's surface, in place of the stand-in. The pace is run again on it
2. how a body, a ray and a dig read it, near and far
3. the far tier's allowance on it, with the horde's lead
4. buildings at places, and the lone ones
5. caves that keep off roads and places
6. light and looks: tunnels, a road's edge
7. how a hunt goes over it: routes on facets
8. a teleport, or a respawn away from the spawn, if the game wants one: it asks before it looks for a place

### Where the old criteria went

| Old | Here | Departure | Server | Far mobs | Client |
|---|---|---|---|---|---|
| C1 fixed tick; same world with slow workers; a client only shows it late | the table | a departure | the sim | far mobs | shows it late |
| C2 eight stand in time, no square late | no square late, with nobody waiting | | designed and built for | the run | |
| C3 nothing reads a square that is not there | | a join given up holds nothing | a border, a join given up | the fall, the restart | its chunks |
| C4 sized at load, refused by name | the table, its worker, the map | the holds | what it adds | | its own |
| C5 the suite's time: 3 s for all | 1.2 s | 0.2 s | 1.4 s | 0.2 s | 0.5 s |

Together that is 3.5 s, over the 3 s that the whole was given. The eight in the sim are run twice over now, here and in part 2 (0.8 s each). When part 2 brings its test, this unit's gives way to it, and it is 2.7 s.
