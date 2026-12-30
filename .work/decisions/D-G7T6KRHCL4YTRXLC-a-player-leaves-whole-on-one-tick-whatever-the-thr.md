---
status: accepted
importance: structural
date: 2026-12-27
read_if:
  - you change how a player is taken out of the world, or when a seat or a character is freed
  - you change the order in which a tick reads joins, serves the desk and answers joins
  - you let something put actors into the world before the joins are answered
refs:
  - server/src/sim.rs#Sim::vacate_seat
  - server/src/sim.rs#Sim::take_knocks
  - server/src/sim.rs#Sim::admit_joins
  - server/src/sim.rs#Sim::spawn_for_desk
  - server/src/sim.rs#Seat
---

# D-G7T6KRHCL4YTRXLC A player leaves whole on one tick whatever the threads do, and the seat is held while their own knock goes on

## Context
The tick on which a departed player's seat came free hung on when a chunk thread finished its last answer, so a replay with a slow thread parted from the first run: another time of play saved, another tick for the next join. And a player whose second join ended their own first session could lose their character to a newcomer whose gate was asked first.

## Decision
A departure is done whole on the tick that sees it. An answer a thread still has is marked dropped, and only its slot and buffer wait for the thread. The knocks of all gates are read before anything else in the tick. A player who leaves while their own knock is among them has seat and character held, and is answered before everybody else, the longest held first. The hold ends on the first tick without their knock. While one waits, the desk is refused a mob as if every free slot were held back.

On the new ground a seat is held in two more cases, for a player who comes back: the squares of the map round the character's place are not there yet, or the only free actor's slots are held back. The held seat asks for the squares, and both are waited for side by side. There the desk gets a slot while more are free now than seats are held.

## Why
- The hold is a state of the seat and names the player, so it needs no list and there can never be too many. It is the player's and not the gate's: a gate somebody else has taken since is not their knock.
- It keeps the tick it began on. Otherwise a player who leaves and comes back again and again could take the slot another has waited for longer.
- Knocks are read before departures, since after a lost link the knock can come first. After an orderly end the departure is always heard by the time the knock is (D-76SZGSFVJWX72H5A).
- Serving the desk after the joins would also keep a slot for the player, but would change what the desk is told of someone who leaves on that tick, and the ground a spawn finds.
- On the new ground the wait for squares lasts seconds and not a tick or two. With the desk refused all that time, whoever comes back again and again would keep it from placing anything, and it takes nothing from them while a slot is left for each held seat.

## Consequences
- A replay promises the same world for the same knocks, departures, asks and desk requests on the same ticks. On which tick a departure is heard is the network's to say.
- Whatever puts mobs into the world on its own does it after the joins, as the hordes do. Anything before them needs the desk's refusal too.
- A stranger who knocks on the tick a leave is heard is judged with the seat already free. If no character can be replaced, or no spawn has room, they are told so at once where they waited before.
