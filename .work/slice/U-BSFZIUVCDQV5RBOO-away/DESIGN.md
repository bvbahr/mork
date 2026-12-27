# away: the character stays when its player leaves

The milestone's DESIGN.md, "While a player is away", has what the owner answered and what follows from it. That holds.
This page says how it is built, on slice/one-day (rows and bodies), slice/spots (rooms and their doors),
slice/word-of-mouth (who sees what) and slice/trade-and-jobs (offers, debts, the exchange by right).

## The shape in short

1. **The actor stays where it is and only loses its seat.** Nothing is taken out and put in again.
2. **A few bodies for many absent characters.** The nearest to a player have one. The rows have the place of all.
3. **One question, `left_alone`,** asked by whatever takes from somebody. It reads a claim, a lock and a place, and no
   wall.
4. **A door is one thing with two places for its leaf.** A lock is a word in the room's claim. The first stops bodies,
   the second decides.
5. **What went on meanwhile is worked out at the return,** from two moments, and not lived through.

## Leaving and coming back

**The front of the actors' table** is one range for players and absent characters, `capacity.players` + `capacity.away`
slots. `capacity.away` is content's, 16 in the first game. Whether an actor there is a player is asked of its seat: it
has one, or it is somebody away. The three places of slice/one-day ("Who counts as a player") ask that.

A slot for each character, as persons run by rules have one, was the first way to weigh. It doesn't go: 256 characters,
64 persons and 8 players are more than the 256 actors that a client which draws can take (D-PAK4L33SHA4XJCYR).

**A departure** (D-G7T6KRHCL4YTRXLC) takes the seat from the actor, on that tick, and writes the row: away since when,
by game time. The actor goes on in its slot. Its movement mode goes back to walking, its keys are let go, and what it
was building is dropped.

**It comes to rest first.** Until it stands still on something, or `settle_ms` are over, the actor is still stepped,
with no keys. So nobody hangs in the air because their link broke in a jump. Then the row says *at rest*, and from then
on nothing moves it: not a block that is broken under it, nor one that has moved in with new content. If the server
stops before that, it goes on when a body next comes out.

**A join** (`admit`) looks for the character's actor. If it is out, the seat takes it over, in its slot, as it stands.
If not, one is made at the row's place, in a free slot of the range. There is no other way to get an actor, so there are
never two.

**No slot is wanting for a join** that isn't today. Seated and absent actors together are at most the range. A join that
finds no free slot but one held back after a fold waits for it, as it does today behind somebody who left.

**Which of them have a body.** Those at rest within the interest and `come_out_margin_m` of a seated player, the nearest
first, as many as `capacity.away`. It folds by slice/one-day's `fold_margin_m`, or when a nearer one needs the body and
it has been out for longer than a freed slot is held. A tie goes by the person's number. Whoever has no body can't be
seen or opened. All else holds for them alike.

**What is told.** An actor's word has one bit more: away. The client then draws it sitting on the ground, inside its own
box. Lying down would put it through walls.

## Nobody moves it

No hunter hunts anybody who is away: hunters choose among the looks, and those are seated players'. So no wall is broken
for one. Slice 12 changes that. Others walk through the body, as through all bodies. For an edit, all rows of characters
who are away are asked, with a body or not: a block that would overlap the box of one is refused, as beside a player.
256 boxes are compared for each edit. The desk's edits are asked too. What a mob breaks takes nothing in.

**A door is the exception.** It may close over somebody who lies in it, or one absent character could keep a stranger's
room open for ever. If a player comes back in a door's leaf, that door opens.

Whoever comes back inside solid blocks all the same, as new content can do, is put where D-O6BDOCIVQ4Z5N5CU says.

## Rooms, claims and locks

**A room** is slice/spots', found from a drawing, or content names one by hand: boxes of cells and its doors. A cell
belongs to one room at most. In which room something is goes by the middle of its lowest cell: a character's at rest, a
thing's, a spot's. It is worked out as it comes to rest or is placed, and kept beside the row, unsaved.

**A claim** is a row for each room: who has it, or nobody, and whether it is locked. Persons, characters and houses can
have one. Who has it, and for a house its keeper, has *the right*. Nobody else has. Content bounds how many rooms one
character may have.

**Getting one:** a trader's list gets `lets`: a room, a price, and the kind of standing debt that goes with it, if any.
One step pays, writes the claim and the debt, or does nothing. If the kind says `ends_claim`, the claim ends as its debt
is late. For somebody who is away it doesn't: at their return the debt gets a new moment at which it is late, and only
then. Giving a room up is an entry on the accounts page. In a new world content gives persons their rooms.

**Locked** is a word in the claim, set and taken back only by whoever has the right, standing at a door of the room, on
either side. Locking shuts all of the room's doors. Nothing else changes it: not an open door, nor a broken wall.

**A door** is a leaf of eight blocks, two wide and four high (slice/buildings). Open, it lies flat on the wall beside
the opening, where the plan keeps the cells free. Shut, it stands in the opening. So a press moves eight blocks in one
edit, all or none. The two are different blocks:
- *open:* lets light and sight pass, as the wall behind it doesn't, and stops nobody. So a door can always be opened,
  whoever stands or lies where the leaf goes.
- *shut:* solid, and lets neither light nor sight pass. That is one block id more for each sort of door.

A door is one thing for blows too: whoever breaks one of its blocks breaks the leaf, and then the opening stays open and
the claim locked. The plan says where a door is, and the blocks whether it is open, shut or gone. A press turns it:
- not locked: for everybody
- locked: for who has the right, and for whoever stands in the room. So nobody is ever locked in, a guest can go, and
  the lock stays as it is
- else the answer is `locked`, which is what pulling at a door tells anybody

A door doesn't shut on a player who stands in it. A door that belongs to a room shuts by itself `door_shuts_ms` after it
was turned. The open ones are a list of 32, and with more the oldest shuts. It isn't saved: a door found open at a start
is put on it.

**Persons run by rules** don't look at the leaf. On a way through a door of a room they ask the claim: not locked, or
they have the right, or they are inside. Else they are held at the door, and slice/one-day's rule for a way that is
blocked goes on from there. A change of a lock asks those anew whose way goes through it. A body that comes to a leaf
turns it as a press does. So what they do is the same seen and unseen, and only the leaf differs.

**Their own locks.** A step of the day may say `locks`: as it is taken up, their room is locked, and with the next step
that doesn't say so it isn't. They do it where they stand, as nobody would see the difference.

**Mobs** see a leaf as any solid block, and break it as they break a wall. A door that turns is an edit like a player's,
so whatever the hordes keep about walls learns of it. How many a second there may be is shown to the hordes' lead.

## Left alone

`left_alone(holder)`, with the holder a person, a thing or a spot:

| The holder | Left alone when |
|---|---|
| a character who is away | it is in a room that is locked, whoever has the claim |
| a thing or a spot in a room | the room is locked, and who has the claim is a character who is away |
| anything else | never |

Nobody at all may take from what is left alone. That is asked of every giver in an exchange, whoever asked for it, on
the tick it is carried out. It comes before all other checks, and to a player it is the one refusal `nothing`. An
exchange by right is asked too, so no payment comes off somebody asleep, and no job's goods out of their room. A
settlement isn't asked, as in the milestone's page: it changes marks there, and moves nothing out.

*Putting something in* is allowed to whom the holder is open to. It harms nobody, and stays there till the claim's
player is back.

**The cases,** as they come out. Those marked are ours and not the owner's words:

| Where the character is | On it | In its own locked room |
|---|---|---|
| in its own locked room | left alone | left alone |
| elsewhere, outside | can be taken | left alone (ours) |
| in somebody else's locked room | left alone (ours) | left alone (ours) |
| in a room that isn't locked | can be taken | |
| no room of its own | by where it is | |

- *A guest in the locked room of somebody who is away* can go, and can take nothing there, not even what they put down
  themselves before (ours).
- *A guest who is away* in a room is no longer left alone once its owner unlocks it (ours).
- *Somebody inside who isn't away* isn't protected by the lock (ours).
- *What lies outside* the room can be taken, vehicles too.
- *A room whose owner is there* is as safe as its door.

**A character who isn't left alone** can be opened by whoever is near, and then the view has a page of its goods, as a
thing's. Taking is slice/word-of-mouth's taking, with its deed, its mark and its witnesses. The view closes on the tick
on which its player is back, as the four checks are asked each tick.

**A person run by rules** can do so too. A new ask, `asleep`: somebody who is away lies near. It comes with a look
about, once for each stay of that character, and `them` is the character if known. Whom a person sees so goes by the
rows, as between persons: no farther than `near_m` in a straight line and, if either is in a house, only within the same
room, or the same house outside its rooms. No body or ground is asked. So nobody is robbed because a player came by, or
saved. A stop `take_from` at `them` takes items from a list of content's, in its order, as many as they can carry. Only
a content that has such a reason has such thieves.

## What went on meanwhile

**Needs.** They aren't run while the player is away. A need says `away_most`, how much it may grow in one absence. At
the return it is brought up by the time that has passed, by slice/reasons' formula, and by no more than that.

| `away_most` | Comes to |
|---|---|
| 0 | it stands still |
| as much as in a day | one comes back hungry, never at one's weakest |
| not said | it runs as for everybody |

The owner has been asked which it is for the first game (the sheet about being away, 2026-12-27). Until then its content
says 0. If the answer is that one eats what lies in the room, that is one more function at the return, before the need
is brought up: as many as would have been wanted go out of the room's holders by the way for used up goods.

**What was taken** is kept in the characters' row: the newest eight, each with kind, item, amount and time, and how many
more there were. Blows join them in slice 12. At the return each becomes a note, the oldest first, and one more for the
rest, and the row is empty again. The welcome says that there are new notes, and the client opens them. They say what
and when, and not who. That something is missing from elsewhere nobody says.

**Debts, jobs and allowances** go by the one clock, away or not.

## In the order of a tick

1. departures: seats go, rows are written
2. joins: actors taken over or made
3. players' inputs, doors among them, and the actors that come to rest
4. persons' step (`advance`)
5. bodies come out and fold: persons', then absent characters'
6. what is told

Between 1 and 2 a player who leaves and is back on the same tick keeps the actor. Nothing is told between the two, so
others see no change.

## Content

| Field | Where | Kind |
|---|---|---|
| `capacity.away` | `server.json` | tuning |
| `settle_ms`, `door_shuts_ms`, `rooms_each` | `society.json` | tuning |
| rooms by hand; which persons have a room in a new world | the same | keys structural; new worlds only |
| a trader's `lets`; a debt kind's `ends_claim`; a step's `locks`; a need's `away_most` | the same | tuning |
| the stop `take_from`, the ask `asleep` | the same | as stops and reasons are |
| which block is a door's leaf open, and which shut | shared content | with the block |

The loader refuses, by file, key and place: a room by hand without a door, a cell in two rooms, a room let by two, a
persons' room that no way leads to, and the actors' capacity below players + away + persons and one mob.

## The save

`FORMAT` rises. A character's row gets: away since, whether at rest, the eight entries and the count: 160 bytes for each
of 256, so 40 kB. The claims are a section of their own, by the room's key: 64 rows of 24 bytes. A save with a claim on
a room that content no longer has is refused by name, as with houses. A seat isn't saved: after a load everybody is
away, since the moment of the cut if they weren't before. The reader refuses a room with more than one claim, a claim of
somebody who isn't there, and a locked room without one.

## What it costs

| | Reckoned |
|---|---|
| Which absent characters are near: 256 rows against 8 players | 2 µs a tick |
| An edit: 256 boxes | under 0.5 µs |
| `left_alone` for a giver | two reads |
| A sitting body: not stepped, told as any actor | its word on the wire, some 40 bytes, as it doesn't move seldom |
| A door | one edit of sixteen voxels: eight cleared, eight set |

## What else was weighed

- *The actor taken out and a body put in its place.* Two actors for one person within a tick, another slot, and others
  see somebody vanish and come.
- *Protection by whether the room is closed.* It needs a search for each question, and a wall somebody broke would undo
  it while nobody can mend it (the milestone's page).
- *A leaf that is the same block shut and open.* A block is opaque or not whichever way it is turned, and an open leaf
  on a wall has to let light pass. So one would see and shine through a shut door.
- *A door that is a thing with its own collision.* Then the client has to predict against rows it doesn't have. A block
  it has.
- *Running an absent character's needs by the clock.* The same numbers as at the return, for work on every tick, and
  a level reached would ask somebody who isn't there.

## Tests, and what would disprove it

- **The table of cases,** written from the owner's words by somebody who doesn't build it and hasn't read this page,
  before the first line of code. Each with a person who takes and with a player who does.
- **Coming and going** at every step of a tick: the old seat, another seat, beside another player, twice in one tick,
  while the seat is held. One actor each time, the same one if it was out, and a second client's words show no gap.
- **After a restart:** place, goods, claim and lock before anybody has joined.
- **An edit** at, over, around and under an absent character, with a body, without one, and with all bodies in use.
- **Bodies:** 40 absent characters in one square and `capacity.away` of 16, with a player walking through them, and all
  seats leaving and joining at once. No join waits longer than for a held slot.
- **A door:** opened with somebody standing, and somebody away, where the leaf goes; shut on both; one block of it
  broken, open and shut; no light and no sight through a shut one.
- **A lock:** on every side of a door, for who has the right, a guest, a stranger, a keeper who has just lost the post,
  a person run by rules seen and unseen. A person held at it goes on when it is unlocked.
- **While away:** a job, a debt and a rent run out. Nothing leaves the locked room or the character, the marks change,
  the claim stands. Goods for a job in there can't be handed over.
- **A pair of runs,** with a player near a sleeping character and without: persons do the same, and take the same.
- **Needs:** 0, a day's and no bound, over a millisecond, a day and thirty, with a restart on the way.
- **The hunters** behind a wall of wood: nothing for ten minutes, and both the wall and the character after the return.
- **The telling:** eight, nine and forty takings, and nothing about who or about elsewhere.

It is disproved if one of the owner's cases comes out otherwise, or if a full server with 256 characters asleep in one
square costs a tick more than what is reckoned here three times over.

## Steps

Each is one merge that builds and passes, and brings its own part of the save.

1. **cases-of-away:** the table of cases, by somebody else. No code but the test's.
2. **actor-stays:** the range, leaving, coming to rest, taking over, which have a body, edits, the bit on the wire. It
   needs only slice/one-day.
3. **rooms-and-locks:** claims, doors that turn, locks, persons at a door, `lets`. After slice/spots and the leaves of
   slice/buildings; with rooms by hand before.
4. **left-alone:** the question in the exchange, a sleeper's goods opened and taken, `asleep` and `take_from`.
5. **the-return:** needs, what was taken, the notes, the claim's new moment. Then the measurements, the demo and the
   decisions to record, the exception to D-PEN2IMC2LDAPWBO2 among them.

## What it asks of others

- *Slice/buildings:* the open leaf's cells kept free, as they are today, and an open leaf that stops nobody. A second
  block for the shut one, opaque and solid. Doors stand open in the plans, by the owner's word, so a world begins so.
- *Slice/one-day:* who counts as a player goes by the seat and no longer by the slot alone. A piece of a way knows the
  doors it goes through.
- *Slice/trade-and-jobs:* `lets` in a trader's list, giving up on the accounts page, `ends_claim`.
- *Slice/word-of-mouth:* the look about sees absent characters too.
- *The hordes' lead:* the front range, and doors as edits, before steps 2 and 3 are merged.
- *The milestone's page:* not every character has a slot of its own. A guest's case and the door's as above.

## What could still go wrong

- *Doors that annoy.* One that falls shut in a chase, or a person who opens one in a player's face. Play shows it, and
  `door_shuts_ms` is content's.
- *A room let to somebody who never comes back.* It is theirs for ever, by the owner's answer. If rooms get scarce in
  play the owner is asked.
- *Bodies in the way of the eye.* A square where many log out looks like a camp. That may be right for this game.
