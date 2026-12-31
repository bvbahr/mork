# away: what holds while a player is gone

The milestone's DESIGN.md, "While a player is away", has what the owner answered and what follows from it. That holds.
This page says how it is built, on slice/one-day (rows and bodies), slice/spots (rooms and their doors),
slice/use-and-ask (what one opens) and slice/trade-and-jobs (offers and debts). CASES.md has the cases, written from the
owner's words before this page was reviewed.

Until 2026-12-28 the character was to stay in the world. The owner then chose that it is removed at once, always: "if it
turns out it's a problem, we'll revisit". What was designed for one that stays is in this page's history (15634b8f5).

## The shape in short

1. **The character goes with its player, on that very tick,** as today. What it carries goes along.
2. **Its row stays, and in it needs and health stand still.** Its accounts run on.
3. **One question, `left_alone`,** asked by whatever takes from a thing or a spot, or looks into one. It reads a claim
   and a lock, and no wall.
4. **A door stops players, a lock decides.** A lock is a word in the room's claim. Persons run by rules ask the lock and
   never the leaf.

## Leaving

**A departure** stays as D-G7T6KRHCL4YTRXLC has it: whole, on the tick that sees it, in one function
(`server/src/sim.rs#vacate_seat`). The actor goes, and hunters lose it as today. What this game adds ends in that same
function, before the row is written: an open view, being at a work (slice/making), a grip and a demand (slice/harm).

**The row stays:** place, facing, goods, numbers, health, claims, debts, regards. Nobody can see, open, strike or rob
somebody who is gone, and nobody can hand them anything. So whoever comes to them finds nobody, as with anybody who
isn't in. The exchange refuses to take from a giver who is gone, whoever asks and by whatever right, and refuses
whatever wants both to be there. What needs only the account goes on: a payment through somebody else, as
slice/trade-and-jobs has it, a fee and an outlay that come back from a job of theirs, a mark that wears off or changes,
a note. So there can be more money at the return, but no goods leave their row.

**What stands still.** A need, with its rest, and every time in health, are brought up at the departure and at every
cut. While the player is gone nothing brings them up, they ask nothing, and no deadline of theirs is due. At the return
they run on from that moment. So neither a cut nor coming and going changes what comes out. The owner's word is that
needs stand still (2026-12-27), so content has no field for it.

**What runs on:** debts, rents, jobs, allowances and marks on goods, by the one clock.

**What stands still is this list and no more:** needs with their rest, the times in health, and how long a rent has been
late in the claim's count.

**No way out of it is closed.** Whoever is about to lose a fight can leave and keep everything. The owner knows that and
chose it. If it is to change, the one function above is the place.

## Coming back

A join is today's: an actor in a free slot, at the row's place, walking (D-O6BDOCIVQ4Z5N5CU).
- *Their box is clear there:* there they stand.
- *One door's leaf and nothing else is in it:* the door turns to its other place, as if they had pressed. That is done
  only if their box is clear afterwards, no other player is in the way, theirs counting too, and the edit has room.
- *Anything else is in it,* a block, two leaves, or a leaf that can't turn: D-O6BDOCIVQ4Z5N5CU holds. They stand at the
  highest clear place on the same column. *Open:* the new ground tries the columns around too, which can put them in
  another room, a locked one too. Nobody has ruled on that, and the owner is asked before the base set takes that ground
  (review 103). Nothing here leans on it. Doors stay as they are. If it finds none they are back in the old place,
  inside whatever is there, and break their way out.
- *All of it in one step,* with the actor. The place is looked for last, once seat, slot and ground are there, and
  nothing is changed for a join that still waits. A held seat asks for the ground of both places of the leaf as for the
  map round it, so what comes out doesn't hang on who else is near.
- *A room that was locked meanwhile,* and the place is clear: they are in it (ours), as one who had hidden there. They
  can go, as anybody inside can. What is left alone in it is so for them too. In the room of somebody who is there, or
  run by rules, they are a burglar like any other.

## Rooms

**A room** is slice/spots', found from a drawing, or content names one by hand: boxes of cells and its doors. A cell
belongs to one room at most. In which room something is goes by the middle of its lowest cell: a thing's, a spot's. It
is worked out as it is placed.

**A room's place is structural,** as the milestone's page has it for all that is placed: its cells and doors are in the
content's digest beside its key. So nobody's room is somewhere else after a load. A save made with other cells is
refused by name.

**A claim** is a row for each room: who has it, or nobody, whether it is locked, and the rent. Persons, characters and
firms can have one. Who has it, and for a firm its keeper, has *the right*. Whose house the room is in doesn't matter.
Nobody else has. Content bounds how many rooms one character may have. In a new world content gives persons theirs.

**Locked** is a word in the claim. It is set and taken back only by whoever has the right, at a door of the room, on
either side, whether the door is open, shut or broken. It holds from that tick, also while somebody still stands in a
doorway. Nothing else changes it.

## Doors

**A door is a row:** open, shut or broken, and when it last changed. There is one for each door of a room, in a table
that content sizes, and it is saved. Its leaf is eight blocks, two wide and four high (slice/buildings). Shut, it stands
in the opening. Open, it lies flat on the wall beside it, inside or outside, where the plan says. Both are solid, as the
owner decided for doors that stand open (D-PYB3BRO67XFTAJRG). They are two blocks, as an open one lets light and sight
pass and a shut one doesn't. That is one block id more for each sort of door.

**A door doesn't turn onto a player.** While one who is there stands where the leaf would go, it stays as it is. Who
pressed is told `in_the_way`, and one that would shut by itself does so later. Persons run by rules don't count. So a
player can keep a door from opening or from shutting by standing there. Whoever is kept in by that can break the leaf,
as any block.

**The row and the voxels change in one step,** and only where the ground of both places is held. Both places of a leaf,
16 voxels, belong to the door. No edit of a player or the desk puts a block there, client and server alike.
- *All or none.* Whether there is room for all 16 in the store, the chunks' versions and the tick's list is asked first.
  If not, the door stays as it is, row and blocks, and who pressed is told as for any block that can't be placed.
- *How many a tick.* A seat changes one door a tick at most: by a press, by breaking it, or by coming back in a leaf.
  Those that turn by themselves or by persons, and those that mobs break, are `doors_a_tick`, 4, together. A mob's last
  blow beyond that is struck again on the next tick. The rest come on later ticks. The tick's list has room for the
  seats and these, 16 voxels each.
- *Where no ground is held no door changes.* One that is due to shut or to mend does so when its ground is held again.
  Until then a client that is sent the ground from afar sees it as it is, open.
- Whoever breaks one block of a leaf breaks the door: all eight go, and the row says *broken*. Then the opening is
  open for everybody. `door_mends_ms` later the leaf is back, shut, by the same rule.

**Pressing** opens a shut door and shuts an open one. Whoever wants to open one that is open by then changes nothing.
*To pass* is the right to go to the other side:

| The other side is | They may pass |
|---|---|
| in no room, or in a room that isn't locked | always |
| in a locked room | with the right to it, or if they are in it already |

A door between two rooms is asked for the side one wants to go to, so nobody gets through their own room into another's.
From within a doorway one may go to either side. A door opens to whoever may pass, and else the answer is `locked`.
Shutting is anybody's. The loader wants every room to have a door to a place in no room. So no lock ever keeps anybody
in, a guest can go, and the lock stays as it is.

**A door of a room shuts by itself,** `door_shuts_ms` after it was opened. Somebody can follow another in, or stand in a
door to keep it open. That is how doors are. So three things are kept apart. *Who may open* a shut door is the table
above. *Who can get in* is whoever finds the opening free, as behind somebody else, beside somebody who holds the door,
or through a broken one. *What is left alone* hangs on the claim and not on the leaf, so whoever got in can take nothing
of it. That strangers can get in is what the owner chose (2026-12-27).

**Persons run by rules** ask the claim, and never whether the leaf is open:
- The voxels of a door are left out when a piece of a way is looked at (slice/one-day). So a leaf neither blocks a piece
  nor changes its height.
- Before the piece with the doorway they go on if they may pass, or if the door is broken. For them it is broken until
  `door_mends_ms` after the break, by the clock, whether the leaf is back by then or not. Else they are held there, and
  slice/one-day's rule for a way that is blocked goes on from there. When the lock changes, or the door is broken or
  that time is over, those are asked anew whose way goes through it.
- Who is already in the doorway goes on or turns, as in any piece, whatever happens to the lock.
- *The leaf is only for show.* If one with a body enters a doorway and the door is shut, it is opened as by a press. If
  that can't be, as a player stands in the way or the store is full, they go through it all the same, as bodies go
  through each other. Whether it was open then never comes back into what they do.

So they go the same ways, seen and unseen, and nothing a player does with a leaf holds one up but breaking it.

**Their own locks.** A step of the day may say `locks`: as it is taken up, their room is locked, and with the next step
that doesn't say so it isn't. They do it where they stand, as nobody would see the difference.

**Mobs** see a leaf as any solid block and break it like a wall. A door that turns is an edit like a player's, so
whatever the hordes keep about walls learns of it.

## Getting a room, and losing it

A trader's list gets `lets`: a room, a price, and the kind of standing debt that is its rent, if any. One step pays,
writes the claim and the rent, or does nothing.
- **A rent belongs to its room.** The debt's row names the room and the claim names the row. So two rooms of one trader
  have two rents, though a pair has else one standing debt of a kind. Paying goes to one of them.
- **Giving a room up** is an entry on the accounts page. The claim ends and the rent's row goes. What was due by then is
  still owed, as a new debt of the kind that the rent's kind names as its `arrears`. The loader wants that to be a loan.
- **Losing it.** With `ends_claim` the kind says how long rent may be late, as time *in which its player is there*:
  `late_for_ms`. The claim counts it, while the debt is late and they are seated. It is set back when nothing is due any
  more, and by nothing else. At its end the claim ends, as if given up. So an absence never costs a room, and coming and
  going puts nothing off. For persons run by rules and firms all time counts.
- **Whoever let the room ends:** the rent ends with all their debts. What was due is owed to nobody, and the claim and
  its lock stand, without a rent from then on (ours). So nobody loses a room by somebody else's death, and nobody's
  absence is a time in which it could happen.

Whoever loses a room with things in it, those stay where they are.

## Left alone

**`left_alone(holder)`** is yes for a thing or a spot in a room that is locked, while who has the claim is a character
whose player is gone. Else it is no. It hangs neither on where that character left nor on whose the things are.

- **Taking.** Nobody at all may take from what is left alone. That is asked of every giver in an exchange, whoever asked
  for it, on the tick it is carried out, before all other checks. To a player it is the one refusal `nothing`. An
  exchange by right is asked too, so no job's goods come out of such a room. A settlement isn't asked, as in the
  milestone's page: it changes marks there, and moves nothing out.
- **Looking.** A fifth check beside slice/use-and-ask's four, asked on every tick as they are: a thing can be opened
  only if it isn't left alone. So a view of a chest ends as its room's owner leaves with the room locked.
- **Putting in** needs a view, and there is none.

What comes out, for CASES.md's second table too. Those marked are ours and not the owner's words:
- A room of one's own that isn't locked protects nothing (ours).
- Others' things in it are left alone too, also for those who put them there (ours), as nobody can tell by looking.
- What lies outside can be taken, vehicles too. A vehicle is no room (ours).
- A room whose owner is there is as safe as its door.
- That something is missing is told by nobody. One sees it, and asks about (D-FM5HROUS7T3JWQNK).

## In the order of a tick

1. departures: what they were at ends, actors go, rows are written
2. joins: actors are made, a leaf turns if it must
3. players' inputs, doors among them
4. persons' step (`advance`)
5. bodies come out and fold
6. doors: those due to shut or mend, and those that persons open
7. what is told

## Content

| Field | Where | Kind |
|---|---|---|
| `door_shuts_ms`, `door_mends_ms`, `doors_a_tick`, `rooms_each` | `society.json` | tuning |
| rooms by hand, with their cells and doors | the same | structural |
| which persons have a room in a new world | the same | new worlds only |
| a trader's `lets`; a debt kind's `ends_claim` with `late_for_ms` and `arrears`; a step's `locks` | the same | tuning |
| which block is a door's leaf open, and which shut | shared content | with the block |

The loader refuses, by file, key and place: a room by hand without a door, or with none to a place in no room; a cell in
two rooms; a door's voxels shared by two doors; a room let by two; and a persons' room that no way leads to.

## The save

`FORMAT` rises. Claims are a section of their own, by the room's key: 64 rows of 32 bytes. Doors are another: 128 rows
of 16 bytes. A debt's row gets the room. A character's row gets nothing. After a load everybody is gone, and whoever was
seated at the cut is written as a departure on that tick would leave them. The reader refuses a claim of somebody who
isn't there, a locked room without a claim, and a rent and a claim that don't name each other.

## What it costs

| | Reckoned |
|---|---|
| `left_alone` for a giver, or an open view | three reads: the room, its claim, the seat |
| Doors due to shut or mend: 128 rows | under 0.5 µs a tick |
| A door that turns: one edit of 16 voxels, at most twelve a tick | as 192 blocks of players' building |

Beside a full horde the whole of it is to stay under 0.1 ms at p99, and the tick under its 8 ms.

## What else was weighed

- *A character that stays,* open to robbery outside a locked room. The owner's first answer, taken back on 2026-12-28.
- *One that stays for a minute after a fight.* It was recommended, and the owner chose without it.
- *Outside the door at the return,* for who left in a room that is locked by then. The owner was told that one comes
  back in the same place, and hiding in there gives the same.
- *Protection by whether the room is closed.* It needs a search for each question, and a wall somebody broke would undo
  it while nobody can mend it (the milestone's page).
- *A leaf that is the same block shut and open.* A block is opaque or not whichever way it is turned, and an open leaf
  on a wall has to let light pass. So one would see and shine through a shut door.
- *Doors that persons far from any player open too.* Then a leaf would have to change where no ground is held, for
  somebody who doesn't see it, and it would be shut again before anybody comes.

## Tests, and what would disprove it

- **The table of cases,** CASES.md, each with a person who takes and with a player who does, and each once more after a
  restart. It counts only if the same taker takes the same thing where it may be taken.
- **Coming and going** at every step of a tick: with a view open, at a work, in a doorway, twice in one tick, while the
  seat is held. The row holds what it held, once. A guest's view and work in a room that is left alone from then on end
  on that tick, and nobody else's change.
- **Standing still:** needs and health over a millisecond, a day and thirty away, with ten cuts on the way, and one gone
  a millisecond before a deadline: the same number and rest as by hand. A run in which the time does go on fails.
- **Coming back** in a door's leaf, eight on one tick in eight leaves, under a new block, and in a room locked since. In
  two leaves at once, in a box that both places of a leaf touch, and where nothing clear is near. With the slot held
  back or the ground not there yet: the door hasn't moved until they are in, and it comes out the same with somebody
  near who has the ground.
- **A door:** opened and shut with a player and with a person where the leaf goes; an open place inside and
  one outside; one block of it broken, open and shut, by a player and by a mob; mended; pressed by two on one tick;
  twenty due on one tick; eight players coming back in eight leaves; the store and a chunk's versions full; due while
  its ground isn't held. After each, row and voxels agree on every tick, no block of anybody's is gone, and a client
  that was there shows the same. No light and no sight through a shut one.
- **A lock,** by who gets to the other side and not only by the answer: with the right, a guest, a stranger, a keeper
  who has just lost the post. Before a shut door the stranger stays outside. Through one that is open, held open or
  broken a player gets in, and then takes nothing that is left alone. On every side of a door, one
  between two rooms, and a broken one. Locked while somebody stands in the doorway, and with a stranger who won't go.
- **Persons at doors,** in a pair of runs, with a player near and without: the same ways at the same times, also where
  the player keeps pressing, and stands in a leaf's way. In it a lock changes before, in and behind the doorway, and at
  least one is held.
- **Rent:** two rooms of one trader, one late. Late through ten absences and as many returns of a minute. Given up with
  something due. Only the right claim ends, after the time that was played.
- **While away:** a job, a debt and a rent run out. Nothing leaves the locked room or the row, the marks change, the
  claim stands. Goods for a job in there can't be handed over, and lie there still. A debt to them is paid through
  somebody, a job of theirs lapses and a mark wears off, with a cut in each: money, fee and note are there at the
  return. The trader who let the room dies, and a restart follows: it is locked still, and nothing is taken.
- **A view left open** on a chest as the room's owner leaves with it locked: it ends on that tick, and a taking sent
  with it is refused. As the owner is back, the same chest can be opened by whoever is inside.
- **An end while away,** by replacement and by the operator, in a room with a rent. Neither goods, claim nor rent is
  left, and the newcomer at that place in the table has none of them.
- **The cost,** on the reference machine: doors turning on every tick, 64 rooms locked, views open, a horde beside.

It is disproved if one of the owner's cases comes out otherwise, or if the full case costs more than 0.3 ms a tick at
p99, three times what is reckoned.

## Steps

Each is one merge that builds and passes, and brings its own part of the save. The table of cases is there already.

1. **doors:** the rows, the voxels, pressing, breaking, mending, persons at a door, coming back in a leaf. With doors by
   hand, after the leaves of slice/buildings.
2. **rooms-and-locks:** rooms by hand, claims, locks, `lets` and rents, all that may end them, and what stands still.
   After slice/trade-and-jobs. Rooms from drawings come with slice/spots.
3. **left-alone:** the question in the exchange and in a view.
4. **away-measured:** the pairs of runs, the cost, the demo and the decisions to record.

## What it asks of others

- *Slice/buildings:* where the open leaf stands, told by the plan, and its cells kept free. Doors stand open in the
  plans, by the owner's word, so a world begins so. The leaf's look when open is theirs. The block of the shut one,
  opaque and solid, is step 1's own (agreed with the looks lead, 2026-12-30).
- *Slice/one-day:* a piece of a way knows the doors it goes through, and leaves their voxels out.
- *Slice/trade-and-jobs:* `lets` in a trader's list, giving up on the accounts page, `ends_claim` and `arrears`, and a
  standing debt that names a room and is one of its own by that.
- *Slice/use-and-ask:* a fifth check for an opening.
- *The hordes' lead:* doors as edits, before step 1 is merged.

**Records that change** with the step that does it: D-U5OHKI2VEOLJ6MUD (an end takes the claims and rents).

## What could still go wrong

- *Leaving to get out of things.* A fight, a robbery, a horde at the door. The owner revisits it if play shows it.
- *Doors that annoy.* One that falls shut in a chase, or a person who opens one in a player's face. Play shows it, and
  `door_shuts_ms` is content's.
- *A room let to somebody who never comes back.* It is theirs for ever, by the owner's answer. If rooms get scarce in
  play the owner is asked.
