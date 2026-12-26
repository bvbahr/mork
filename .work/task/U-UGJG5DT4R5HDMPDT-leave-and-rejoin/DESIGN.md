# Design: leaving and rejoining by the tick alone

**Why.** No thread's speed may decide when a seat is free, as that decides the time of play saved and the tick the next join is answered. And the player whose own knock goes on may not lose seat or character to a newcomer whose gate is asked first.

**The rule.** A tick begins in this order:
1. *The knocks are read,* those of all gates, into a list of fixed room. A gate without one is not looked at again on this tick. A hold whose player is not among them ends here (below).
2. *The desk is served,* before the joins.
3. *The departures.* For each seat whose client has gone: the character's place is kept, the actor is taken out, the character is let go as of this tick, the seat's queues are emptied, its finished answers are taken back and those a thread still has are marked as dropped. Then the seat is free, or held for its player if they are among the knocks. Nothing waits for a thread.
4. *The joins are answered,* those with a hold first, the longest held before the others and those held since the same tick in the gates' order; then the rest in the gates' order.

Knocks are read before departures, and not after. Someone who leaves in order has their end told before they knock again. So whoever finds the knock finds the departure too, and D-76SZGSFVJWX72H5A holds without a rule of its own. After a lost link the knock can come first. Then it supersedes the old session and goes on until the end of that is heard. On that tick it is among the knocks.

**What a replay promises.** The same knocks, departures, asks and desk requests on the same ticks give the same world, whatever the threads do. On which tick a departure is heard is the network's to say, and is no part of the promise: a full ring of asks can keep a goodbye from being read until a thread has answered.

*Only the lane's buffers wait for the threads.* A thread passes a dropped answer on unbuilt, or finishes the one it is at. The network's task passes it on unsent, and the sim takes back the slot and its lent buffer without learning from it. (`reclaim`, `deliver`). The next client in the seat has fewer answer slots until then, which the world never sees.

**The hand-over to a knock that goes on.** The hold is a state of the seat itself, beside free and played, and names the player. So it needs no list, there can never be too many, and one player's hold cannot push out another's.
- While held, the seat is not vacant, and the character may not be replaced. No time of play runs. A stranger is answered as if both were taken. The count of seats taken goes on holding it: it falls when the seat is free, not when it is held.
- The hold keeps the tick it began on, for the order among holds. Without it, a player who leaves and comes back again and again could take the slot another has waited for longer, each time their gate happens to come first.
- The knock is answered on the same tick, in that seat, with that character. Only one thing can make it wait: no actor's slot is free yet, because a freed one is held back from reuse for a while (`NoSlot::Held`, D-PLHL4VJV6T22U665). Then the hold stays and the knock is tried first on every tick.
- *While a hold waits, nobody else gets an actor's slot.* The desk is served before the joins, so by taking a mob out and putting one in again and again it could use up each slot as it comes free, until the player gives up. A spawn is then answered as when every slot is held back, which the desk knows already: refused as held and counted as such, but only after the refusals that come before it, for a kind that is no mob's and for the mobs' room being full. The hold-back itself is not made shorter. To serve the desk after the joins would mend this too, but it would change what the desk is told of a player who leaves on that tick, and the ground a spawn finds. Whatever else puts mobs into the world on its own, as the hordes do, does it after the joins, and then needs no such answer.
- The hold is the player's and not the gate's. It ends when they are let in, or on the first tick whose knocks have none of theirs, as when they gave up or `join_patience_ms` ran out. A gate that someone else has taken since is not their knock.
- Two gates of one player: the first in the gates' order is let in, and the second supersedes it.

**Tests** (module tests, no map; server/src/sim/leaving.rs, the horde's row in server/src/sim/herds/unfold_tests.rs):

| Test | What would disprove it |
|---|---|
| The replay: players walk, one leaves with a real answer for a whole chunk under way, and a stranger joins on the same tick. It is run twice. The test takes the answer's own job (`Job::Answer`) off the queue and builds it itself, once whole before the departure, and once begun before it, when the answer is not yet dropped, and finished some ticks after. It proves the phase the answer was in when the player left; the loads' builder has no part in it | after any tick another state of an actor, another edit, another time of play saved or another tick of admission; an answer of the first sent to the second; a slot or a lent buffer that never comes back |
| Every character's place taken, a player's second join supersedes the first, and a newcomer's gate comes first in the order on the very tick the seat comes free | the character replaced; the newcomer let in in place of the player; the player told that the server is full |
| The same with no actor's slot free until the hold-back is over, the newcomer knocking again after every refusal, and a horde that would come out: another player within its reach, room left for mobs, a refusal for want of a slot seen in its count, and proof that it has a place to come out at, since the first slot free after the player is in goes to one of its zombies | on the first tick with a slot free: the newcomer or a zombie in it, or the seat or the character given away; time of play that ran, by what is saved during the wait |
| Two seats, two actor's slots. One player waits; the other leaves and comes back on the tick the first one's slot comes free, their gate first in the order | the second in the slot; the first let in on a later tick than that one |
| Two gates of one player at once, while their seat is held | both let in on one tick; the hold gone when one of the two gives up and the other still knocks |
| One seat, two actor's slots, one mob. While the hold waits, on the tick a slot comes free, the desk asks in one batch for a mob while the mobs' room is full, takes the mob out, asks again, and asks for a kind that is no mob's | the player not let in on that tick; a spawn the desk gets; the first answered other than no room, or counted as held; the second answered other than held, or not counted; the third answered as held |
| A player who was told of damaged blocks loses the link and comes back to the same seat, and follows those chunks again before the next choice of what to tell of | the first cracks they are told of, tick by tick from their admission, are not those of a client that was never told of any |
| The player gives up while waiting. Another takes that gate, whose own old session ends on the same tick, a third knocks again on every tick, and the desk asks for a spawn on the first tick without the player's knock | a hold that is there on that tick, or a spawn refused for it; a hold that passes to the other; the other without a hold of their own; the third not let in as soon as there is room |

A `Queued` set by hand borrows no buffer and sends no job, so it does not serve for the first.

**What it touches in the horde's code:** `run_tick`, `admit_joins`, `admit`, `take_asks`, the freeing of a seat and the desk's spawn in server/src/sim.rs, and the marking in server/src/characters.rs. An actor is taken out before the joins, on the tick its client is seen gone and before the mobs step. Nothing in the tiers, the routes or the pack changes.
