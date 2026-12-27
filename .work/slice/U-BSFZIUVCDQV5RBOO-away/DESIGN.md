# away: the character stays when its player leaves

The milestone's DESIGN.md, "While a player is away", has what the owner answered and what follows from it. That holds.
This page says how it is built, on slice/one-day (rows and bodies), slice/spots (rooms and their doors),
slice/word-of-mouth (who sees what), slice/use-and-ask (what one opens) and slice/trade-and-jobs (offers and debts).
CASES.md has the cases, written from the owner's words before this page was reviewed.

## The shape in short

1. **The actor stays where it is and only loses its seat.** It comes to rest on that very tick.
2. **A few bodies for many absent characters.** The nearest to a player have one. The rows have the place of all.
3. **One question, `left_alone`,** asked by whatever takes from somebody or looks into something. It reads a claim, a
   lock and a place, and no wall.
4. **A door stops players, a lock decides.** A lock is a word in the room's claim. Persons run by rules ask the lock and
   never the leaf.
5. **What went on meanwhile is worked out at the return,** and not lived through.

## Leaving

**The front of the actors' table** is one range for players and absent characters, `capacity.players` + `capacity.away`
slots. `capacity.away` is content's, 16 in the first game. Whether an actor there is a player is asked of its seat: it
has one, or it is somebody away.

A slot for each character, as persons run by rules have one, was the first way to weigh. It doesn't go: 256 characters,
64 persons and 8 players are more than the 256 actors that a client which draws can take (D-PAK4L33SHA4XJCYR).

**A departure** (D-G7T6KRHCL4YTRXLC) takes the seat from the actor on that tick. Its mode goes back to walking, its keys
are let go, and what it was building is dropped. Then it comes to rest at once: straight down from where it is, to the
first height at which its box stands clear. Others see it drop.
- *Only through ground that is held* on that tick. A seat holds a box of chunks, and some may still be loading. If the
  drop leaves what is held, or it starts inside blocks, the character is put at its *last footing* instead. That is
  where the player last stood on something, or came in, and the actor keeps it on every tick.
- If nothing is under the last footing any more, it stays there all the same.

So there is no state between playing and resting, and nothing is waited for.

**The row is written on the same tick:** the place, away since when by game time, and in which room it is. From then on
nothing moves it, not a block broken under it, nor one that new content brings.

**No hunter hunts anybody who is away.** Hunters choose among the looks, and those are seated players'. But the actor
lives on, and a sight or a target held from before would still find it. So the three places that ask today whether the
hunted actor is there (`sim.rs#held_sight`, the senses beside it, and `reduced/walk.rs`) ask for its seat instead, and
`mobs.rs` gives its look's entry back. For a hunter the player is gone, as it is today. If they come back, they are seen
anew. Slice 12 changes that.

## Coming back

**A join** looks for the character's actor. If it is out, the seat takes it over, in its slot, as it stands. No slot is
asked for. If not, one is made at the row's place, in a free slot of the range.

**If no slot is free,** the join waits, as it does today for a slot that is held back. It isn't declined as long as the
range has a body of somebody away. While a join waits, none of them comes out, and as many of them fold as joins wait,
beyond the slots already held back. Only those fold that have been out for longer than a freed slot is held, the
farthest from every seated player first. If there are too few, the next goes as its time is over.

A stay is one hold and a tick, and the freed slot is held as long again. With the tick on which each is seen, a join
waits for 100 ticks at most in the base content, where a hold is 48. That is when a full server changes all its players
at once. Freed slots go to who has waited longest (D-G7T6KRHCL4YTRXLC), and nothing else takes one. Players who leave
meanwhile keep their slots as bodies and take none. So the bound holds for every join, however many changes follow each
other.

**Which of them have a body.** Those within the interest and `come_out_margin_m` of a seated player, the nearest first.
No more come out once `capacity.away` are. Those who just left count too, so for one stay there may be more, up to the
whole range, and then the farthest fold as above. They fold too by slice/one-day's `fold_margin_m`. A tie goes by the
person's number. Whoever has no body can't be seen or opened by a player. All else holds for them alike.

**When a character ends** while its player is away, its actor goes in the same step as its row, by the sim's own
removal: at a replacement in a full table (D-U5OHKI2VEOLJ6MUD), at the operator's removal, and by nothing else. The
slot is held as after a fold. An actor knows the number of its person and not its place in the table, so whoever gets
that place can't get the body. Its claims end with it, and their rents. The operator's program does the same to the
save.

**What is told.** An actor's word has one bit more: away. The client then draws it sitting on the ground, inside its own
box. Lying down would put it through walls.

## Nobody moves it

Others walk through it, as through all bodies. For an edit, all rows of characters who are away are asked, with a body
or not: a block that would overlap the box of one is refused, as beside a player. 256 boxes are compared for each edit.
The desk's edits are asked too. What a mob breaks takes nothing in. A door's leaf isn't asked: it may shut over somebody
who is away, or one of them could keep a stranger's room open for ever. If a player comes back in a door's leaf, the
door turns to its other place in the same step, as if they had pressed. If it can't, they come back where
D-O6BDOCIVQ4Z5N5CU says.

## Rooms

**A room** is slice/spots', found from a drawing, or content names one by hand: boxes of cells and its doors. A cell
belongs to one room at most. In which room something is goes by the middle of its lowest cell: a character's at rest, a
thing's, a spot's. It is worked out as it comes to rest or is placed.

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
pressed is told `in_the_way`, and one that would shut by itself does so later. Persons run by rules and absent
characters don't count. So a player can keep a door from opening or from shutting by standing there. Whoever is kept in
by that can break the leaf, as any block.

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

Who loses a room with a character away in it, or things, changes nothing about where they are.

## Left alone

`left_alone(holder)`, with the holder a person, a thing or a spot:

| The holder | Left alone when |
|---|---|
| a character who is away | it is in a room that is locked, whoever has the claim |
| a thing or a spot in a room | the room is locked, and who has the claim is a character who is away |
| anything else | never |

- **Taking.** Nobody at all may take from what is left alone. That is asked of every giver in an exchange, whoever asked
  for it, on the tick it is carried out, before all other checks. To a player it is the one refusal `nothing`. An
  exchange by right is asked too. So no payment comes off somebody left alone, and no job's goods out of their room. A
  settlement isn't asked, as in the milestone's page: it changes marks there, and moves nothing out.
- **Looking.** A fifth check beside slice/use-and-ask's four, asked on every tick as they are. A thing can be opened by
  others only if it isn't left alone. The goods of a character can only if it is away *and* isn't left alone. So a view
  of somebody asleep ends on the tick they are back, and one of a room as it is locked and its player leaves.
- **Putting in** what somebody is owed goes on: it needs no view. Nothing else can be put into what can't be opened.
- **From whom at all.** A person's goods can be taken without their doing only while they are away. The exchange asks
  that of the giver on the same tick, whatever a view or a stop has said before. So nothing comes off somebody who is
  back.

**The cases,** as they come out, for CASES.md's second table too. Those marked are ours and not the owner's words:

| Where the character is | On it | In its own locked room |
|---|---|---|
| in its own locked room | left alone | left alone |
| elsewhere, in no room or one that isn't locked | can be taken | left alone (ours) |
| in somebody else's locked room | left alone (ours) | left alone (ours) |

A room of its own that isn't locked protects nothing (ours).
- *A guest in the locked room of somebody who is away* can go, and can take nothing there, not even what they put down
  themselves before (ours).
- *A guest who is away* in a room is no longer left alone once its owner unlocks it (ours).
- *Somebody inside who isn't away* isn't protected by the lock (ours).
- *What lies outside* can be taken, vehicles too. A vehicle is no room (ours).
- *A room whose owner is there* is as safe as its door.

**A character who is away and isn't left alone** can be opened by whoever is near, and then the view has a page of its
goods, as a thing's. Taking is slice/word-of-mouth's taking, with its deed, its mark and its witnesses.

**A person run by rules** can do so too:
- *Where a sleeper is for them.* As a character comes to rest, the nearest point of a way is kept beside its row: within
  `near_m`, and in the same room, or the same house outside its rooms, or outside as it is. Persons see it by
  slice/word-of-mouth's rule between persons, as if it stood at that point. Without such a point no person comes on it,
  seen or unseen.
- *The ask `asleep`* comes with a look about: somebody who is away is in sight and isn't left alone. `them` is that
  character, known or not.
- *Once for each absence.* Beside the character's row is one bit for each person run by rules. It is set as `asleep` is
  asked of that person about it, whatever comes of it, and then it isn't asked again. All are cleared as the player
  leaves, and one person's as somebody new gets their row. It is saved.
- *The stop `take_from`* at `them` takes items from a list of content's, in its order, as many as they can carry. It
  goes to the point beside the character's row, and finds whoever lies there by number, known by sight or not. If the
  character is back, elsewhere or left alone by then, the stop fails like any other.

Only a content that has such a reason has such thieves.

## What went on meanwhile

**Needs.** A need says `away_to`, a level up to which it grows while the player is away. At it or above, it stands
still, its rest too. It is never lowered to it.

| `away_to` | Comes to |
|---|---|
| 0 | it stands still |
| what grows in a day | one comes back hungry, never at one's weakest |
| not said | it runs as for everybody |

It is brought up at the departure, at every cut and at the return, by slice/reasons' formula, with its rest, from the
moment it was last brought up. At the return only for the time since. Where that would reach the level, the need is at
the level with no rest, as at its most. So neither a cut nor coming and going changes what comes out. While away it asks
nothing of anybody, and reaching a level gives no turn.

The owner has been asked which it is for the first game (the sheet about being away, 2026-12-27). Until then its content
says 0. *That one eats what lies in the room* is the one answer this doesn't cover. Which loaf was there when, and
whose, can't be told at the return. If it is the answer, eating gets a design and a step of its own, in which absent
characters eat as the clock goes.

**What was taken** is kept in the characters' row: the newest eight, each with kind, item, amount and time, and how many
more there were. Blows join them in slice 12. It is a page of its own beside the notes, "while you were away", and no
note: notes put like lines together and let old ones go. The welcome says that there is something on it, and the client
opens it. It is emptied when its player closes it, by a message, and by nothing else. So it is there again if the link
broke before, and a second absence adds to what wasn't read. It says what and when, and not who. That something is
missing from elsewhere nobody says.

**Debts, jobs and allowances** go by the one clock, away or not.

## In the order of a tick

1. departures: seats go, actors come to rest, rows are written
2. joins: actors taken over or made, or the join waits
3. players' inputs, doors among them
4. persons' step (`advance`)
5. bodies come out and fold: persons', then absent characters'
6. doors: those due to shut or mend, and those that persons open
7. what is told

Between 1 and 2 a player who leaves and is back on the same tick keeps the actor. Nothing is told between the two, so
others see it drop at most.

## Content

| Field | Where | Kind |
|---|---|---|
| `capacity.away` | `server.json` | tuning |
| `door_shuts_ms`, `door_mends_ms`, `doors_a_tick`, `rooms_each` | `society.json` | tuning |
| rooms by hand, with their cells and doors | the same | structural |
| which persons have a room in a new world | the same | new worlds only |
| a trader's `lets`; a debt kind's `ends_claim` with `late_for_ms` and `arrears`; a step's `locks`; a need's `away_to` | the same | tuning |
| the stop `take_from`, the ask `asleep` | the same | as stops and reasons are |
| which block is a door's leaf open, and which shut | shared content | with the block |

The loader refuses, by file, key and place: a room by hand without a door, or with none to a place in no room; a cell in
two rooms; a door's voxels shared by two doors; a room let by two; a persons' room that no way leads to; and an actors'
capacity below players + away + persons and one mob.

## The save

`FORMAT` rises. A character's row gets: away since, one bit for each person, the eight entries and how many more: 168
bytes for each of 256, so 42 kB. Claims are a section of their own, by the room's key: 64 rows of 32 bytes. Doors are
another: 128 rows of 16 bytes. A debt's row gets the room. A seat isn't saved: after a load everybody is away, since the
moment of the cut if they weren't before. Who was seated at the cut is written as a departure on that tick would leave
them, at rest. The reader refuses a claim of somebody who isn't there, a locked room without a claim, and a rent and a
claim that don't name each other.

## What it costs

| | Reckoned |
|---|---|
| Which absent characters are near: 256 rows against 8 players | 2 µs a tick |
| An edit: 256 boxes | under 0.5 µs |
| `left_alone` for a giver, or an open view | two reads |
| Doors due to shut or mend: 128 rows | under 0.5 µs a tick |
| A door that turns: one edit of 16 voxels, at most twelve a tick | as 192 blocks of players' building |
| A body that sits: not stepped, told as any actor | its word on the wire |

Beside a full horde the whole of it is to stay under 0.1 ms at p99, and the tick under its 8 ms.

## What else was weighed

- *The actor taken out and a body put in its place.* Two actors for one person within a tick, another slot, and others
  see somebody vanish and come.
- *Falling on after the player has left.* Then there is a state between, with a place that isn't settled, that a save
  and a room have to know. A drop at once has none.
- *More slots, so that no join ever waits.* As many again as there are players, off the mobs' room, for a wait that only
  a full server that changes all its players has.
- *Protection by whether the room is closed.* It needs a search for each question, and a wall somebody broke would undo
  it while nobody can mend it (the milestone's page).
- *A leaf that is the same block shut and open.* A block is opaque or not whichever way it is turned, and an open leaf
  on a wall has to let light pass. So one would see and shine through a shut door.
- *Doors that persons far from any player open too.* Then a leaf would have to change where no ground is held, for
  somebody who doesn't see it, and it would be shut again before anybody comes.
- *An amount a need may grow in an absence.* It begins anew with each one, and brings somebody already hungry to their
  weakest.
- *Running an absent character's needs by the clock.* The same numbers as at the return, for work on every tick.

## Tests, and what would disprove it

- **The table of cases,** CASES.md, each with a person who takes and with a player who does, and each once more after a
  restart. It counts only if the same taker takes the same thing where it may be taken.
- **Coming and going** at every step of a tick: the old seat, another seat, beside another player, twice in one tick,
  while the seat is held. One actor each time, the same one if it was out, and a second client's words show no gap.
- **A full change of players:** 16 bodies out and all seats taken, all leave and eight others join on one tick, and
  again as soon as those are in. All are let in within 100 ticks, in the order they came, and nobody is declined.
- **Leaving** in a jump, in flight high above what is held, while the ground under one still loads, inside a block, over
  nothing, and across a room's edge. The row, the actor and the room agree on that tick, and after a cut on it.
- **An end while away,** by replacement and by the operator, with a body out, in a room with a rent. Neither body,
  goods, claim nor rent is left, and the newcomer at that place in the table has none of them.
- **A hunt under way** as its player leaves, near and far hordes both: within one tick nobody has them as a target, and
  their look's entry is free. In ten minutes behind a wall of wood nothing breaks it. With the player back they go for
  both. A run in which the player stays shows that the same hunters would have.
- **Hordes** with only absent characters near: none comes out for them, and one that was out folds.
- **An edit** at, over, around and under an absent character, with a body, without one, and with all bodies in use. A
  player walks through one that lies in a doorway.
- **A door:** opened and shut with a player, a person and somebody away where the leaf goes; an open place inside and
  one outside; one block of it broken, open and shut, by a player and by a mob; mended; pressed by two on one tick;
  twenty due on one tick; eight players coming back in eight leaves; the store and a chunk's versions full; due while
  its ground isn't held. After each, row and voxels agree on every tick, no block of anybody's is gone, and a client
  that was there shows the same. No light and no sight through a shut one.
- **A lock,** by who gets to the other side and not only by the answer: with the right, a guest, a stranger, a keeper
  who has just lost the post. Before a shut door the stranger stays outside. Through one that is open, held open or
  broken a player gets in, and then takes nothing that is left alone, whoever is away. On every side of a door, one
  between two rooms, and a broken one. Locked while somebody stands in the doorway, and with a stranger who won't go.
- **Persons at doors,** in a pair of runs, with a player near and without: the same ways at the same times, also where
  the player keeps pressing, and stands in a leaf's way. In it a lock changes before, in and behind the doorway, and at
  least one is held.
- **Rent:** two rooms of one trader, one late. Late through ten absences and as many returns of a minute. Given up with
  something due. Only the right claim ends, after the time that was played.
- **While away:** a job, a debt and a rent run out. Nothing leaves the locked room or the character, the marks change,
  the claim stands. Goods for a job in there can't be handed over, and lie there still.
- **A view left open** on a sleeper and on a chest, as the player comes back or the room is locked: it ends on that
  tick, and a taking sent with it is refused.
- **Taking from a sleeper** in a pair of runs, with a player near and without: the same is taken. At least one is taken,
  and one isn't. Ten looks and a restart don't add one.
- **Needs:** 0, a day's level and none, from below and above the level, over a millisecond, a day and thirty. With ten
  cuts on the way, one exactly as the level is reached, ten short absences, and `per_day` changed between: the same
  number and rest as by hand.
- **The page:** eight alike, nine and forty takings, a link that breaks before it is closed, a second absence before it
  was read. The count is right, and nothing says who or elsewhere.
- **The cost,** on the reference machine: 256 characters at rest in one square, all bodies in use, a horde beside, doors
  turning on every tick. And the same 256 far from everybody, which has to cost no more than the row's 2 µs.

It is disproved if one of the owner's cases comes out otherwise, or if the full case costs more than 0.3 ms a tick at
p99, three times what is reckoned.

## Steps

Each is one merge that builds and passes, and brings its own part of the save. The table of cases is there already.

1. **actor-stays:** the range, leaving, coming to rest, joins that wait, taking over, ending, which have a body, edits,
   hunts that end, the bit on the wire, and needs with `away_to` where a set has needs. After slice/one-day, its
   `Characters become persons` and slice/goods. Nobody can be robbed yet.
2. **doors:** the rows, the voxels, pressing, breaking, mending, persons at a door. With doors by hand, after the leaves
   of slice/buildings.
3. **rooms-and-locks:** rooms by hand, claims, locks, `lets` and rents, all that may end them. After
   slice/trade-and-jobs. Rooms from drawings come with slice/spots.
4. **left-alone:** the question in the exchange and in a view, a sleeper's goods opened and taken, `asleep` and
   `take_from`, and the page that tells of it. In one merge, so that nobody is robbed without being told.
5. **away-measured:** the pairs of runs, the cost, the demo and the decisions to record.

## What it asks of others

- *Slice/buildings:* where the open leaf stands, told by the plan, and its cells kept free. A second block for the shut
  one, opaque and solid. Doors stand open in the plans, by the owner's word, so a world begins so.
- *Slice/one-day:* who counts as a player goes by the seat and no longer by the slot alone. A piece of a way knows the
  doors it goes through, and leaves their voxels out.
- *Slice/trade-and-jobs:* `lets` in a trader's list, giving up on the accounts page, `ends_claim` and `arrears`, and a
  standing debt that names a room and is one of its own by that.
- *Slice/use-and-ask:* a fifth check for an opening, and the page.
- *Slice/word-of-mouth:* the look about sees absent characters too.
- *The hordes' lead:* the front range, hunts that end by the seat, and doors as edits, before steps 1 and 2 are merged.
- *The milestone's page:* not every character has a slot of its own, and a door's leaf may shut over somebody.

**Records that change** with the step that does it: D-PEN2IMC2LDAPWBO2 (the exception, bounded to absence),
D-G7T6KRHCL4YTRXLC (the actor stays, and a join waits where it was declined), D-U5OHKI2VEOLJ6MUD (an end takes the
body), D-SRAKWAAKX66M42PW (the mobs' room), D-PLHL4VJV6T22U665 (who holds a slot).

## What could still go wrong

- *Doors that annoy.* One that falls shut in a chase, or a person who opens one in a player's face. Play shows it, and
  `door_shuts_ms` is content's.
- *A room let to somebody who never comes back.* It is theirs for ever, by the owner's answer. If rooms get scarce in
  play the owner is asked.
- *Bodies in the way of the eye.* A square where many log out looks like a camp. That may be right for this game.
