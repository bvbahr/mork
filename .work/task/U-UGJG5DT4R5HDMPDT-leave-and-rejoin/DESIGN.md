# Design: leaving and rejoining by the tick alone

**What is wrong today** (lines as of e7e49165; read in the code, not run):
- *The worker decides when a seat is free.* `take_asks` (server/src/sim.rs:1730) sees that the client has gone, keeps the character's place and takes the actor out. But `release` (sim.rs:2179) returns while any of the seat's answers is still `Queued` for a chunk thread. Only after that does it call `let_go`, which adds the time of play up to that tick (server/src/characters.rs:303), and free the seat. So the time of play, which decides who may be replaced, and the tick on which the next can join both hang on a thread.
- *A character can go to a stranger while its player waits.* A second join of the same player supersedes the first session and is put back to its gate (sim.rs:1602–1604). Once the first session is released, nothing marks the character or the seat as wanted. On the next tick the gates are asked in an order that rotates (sim.rs:1583–1585). A newcomer whose gate comes first gets the only vacant seat, and if every character's place is taken, `replaceable` (characters.rs:226) may name this very one: least played, and played less than `keep_character_after_s`. Then the player comes back to nothing.

**The rule.** A tick begins in this order:
1. *The knocks are read,* those of all gates, into a list of fixed room. A gate without one is not looked at again on this tick. A hold whose player is not among them ends here (below).
2. *The desk is served,* as today before the joins.
3. *The departures.* For each seat whose client has gone: the character's place is kept, the actor is taken out, the character is let go as of this tick, the seat's queues are emptied, its finished answers are taken back and those a thread still has are marked as dropped. Then the seat is free, or held for its player if they are among the knocks. Nothing waits for a thread.
4. *The joins are answered,* those with a hold first, then the others in the gates' order as today.

Knocks are read before departures, and not after. Someone who leaves in order has their end told before they knock again. So whoever finds the knock finds the departure too, and D-76SZGSFVJWX72H5A holds without a rule of its own. After a lost link the knock can come first. Then it supersedes the old session, as today, and goes on until the end of that is heard. On that tick it is among the knocks.

**What a replay promises.** The same knocks, departures, asks and desk requests on the same ticks give the same world, whatever the threads do. On which tick a departure is heard is the network's to say, and is no part of the promise: a full ring of asks can keep a goodbye from being read until a thread has answered.

*Only the lane's buffers wait for the threads.* A thread passes a dropped answer on unbuilt, or finishes the one it is at. The network's task passes it on unsent, and the sim takes back the slot and its lent buffer without learning from it. All of that is there today (`reclaim`, `deliver`). The next client in the seat has fewer answer slots until then, which the world never sees. `Seat::Leaving` goes, and so do the three places where a join is put back because somebody is leaving.

**The hand-over to a knock that goes on.** The hold is a state of the seat itself, beside free and played, and names the player. So it needs no list, there can never be too many, and one player's hold cannot push out another's.
- While held, the seat is not vacant, and the character may not be replaced. No time of play runs. A stranger is answered as if both were taken.
- The knock is answered on the same tick, in that seat, with that character. Only one thing can make it wait: no actor's slot is free yet, because a freed one is held back from reuse for a while (`NoSlot::Held`, D-PLHL4VJV6T22U665). Then the hold stays and the knock is tried first on every tick.
- *While a hold waits, nobody else gets an actor's slot.* The desk is served before the joins, so by taking a mob out and putting one in again and again it could use up each slot as it comes free, until the player gives up. A spawn is then answered as when every slot is held back, which the desk knows already. The hold-back itself is not made shorter. To serve the desk after the joins would mend this too, but it would change what the desk is told of a player who leaves on that tick, and the ground a spawn finds. Whatever else puts mobs into the world on its own does it after the joins, and then needs no such answer.
- The hold is the player's and not the gate's. It ends when they are let in, or on the first tick whose knocks have none of theirs, as when they gave up or the 5 s ran out. A gate that someone else has taken since is not their knock.
- Two gates of one player: the first in the gates' order is let in, and the second supersedes it as today.

**Tests** (module tests, no map, some 0.2 s):

| Test | What would disprove it |
|---|---|
| The replay: players walk, one leaves with a real answer for a whole chunk under way, and a stranger joins on the same tick. It is run twice, with builders that are prompt and that lag (`Loads::with_builder`), so that the answer is finished once before the departure and once after | after any tick another state of an actor, another edit, another time of play saved or another tick of admission; an answer of the first sent to the second; a slot or a buffer that never comes back |
| Every character's place taken, a player's second join supersedes the first, and a newcomer's gate comes first in the order | the character replaced; the newcomer let in in place of the player; the player told that the server is full |
| The same with no actor's slot free until the hold-back is over, and the newcomer knocking all the while | on the first tick with a slot free: the newcomer in it, or the seat or the character given away; time of play that ran |
| One seat, two actor's slots, one mob, and a desk that takes the mob out and puts one in on every tick on which a slot comes free | the player not let in on the first tick with a slot free; a spawn the desk gets meanwhile |
| The player gives up while waiting. Another takes that gate, whose own old session ends on the same tick, a third knocks again on every tick, and the desk asks for a spawn on the first tick without the player's knock | a hold that is there on that tick, or a spawn refused for it; a hold that passes to the other; the other without a hold of their own; the third not let in as soon as there is room |

Each fails first on today's code, or on the hold taken out. The artificial `Queued` of today's tests borrows no buffer and sends no job, so it does not serve for the first.

The three tests of today that keep a seat open by an answer (sim.rs:5804, 5853 and the one at 5964) are written anew: the stranger there is let in on the tick the player leaves, as far as an actor's slot is free. The one for the only actor's slot stays as it is.

**What it touches in the horde's code:** `run_tick`, `admit_joins`, `admit`, `take_asks`, `release` and `register_mob` in server/src/sim.rs, the marking in server/src/characters.rs, and the order in which an actor is taken out. That moves from after the joins to before them, on the same tick and still before the mobs step, so a mob loses its target on the same tick as today. Nothing in the tiers, the routes or the pack changes. Their lead has read it and has nothing against it.
