# Design: leaving and rejoining by the tick alone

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
