# Design: one-day

How a person run by rules gets through a day, whether somebody watches or not. The milestone's DESIGN.md has the shapes
of the tables. This page says how the first of them is stepped, walked and saved. What it says of today's code was read
at 27c6de604, not run.

## What decides the design

- **Nobody holds the ground a body walks on.** The sim holds ground within 16 m of a player. Clients are told of actors
  within 96 m across and 48 m up and down (`content/local/server.ts`). Routes are built from held ground
  (`Sim::step_navigation`), so they end long before most bodies do.
- **Far mobs walk there already.** The reduced tier reads the ground a voxel at a time, from a held chunk, an edited one
  or the generator, and counts what it reads (`reduced.rs#Ground`). One tick's walk is `reduced/walk.rs#piece`: across,
  up a step, down a step.
- **A straight walk can't do it.** The line from a bed to a workbench goes through the wall beside the door. A body that
  slides along that wall stops where the wall is nearest to its goal, and the door is elsewhere.
- **Reads are cheap but not free.** The hordes' search spends at most 500 a tick, and its ticks with tries took 0.124 ms
  at the 99th percentile on the reference machine (commit d1cab222d). That gives some 0.25 µs a read.

## The shape in short

1. **The clock moves everybody.** A row on a trip says along which way, how far it was, and since when. Where the person
   is now follows from the time.
2. **A body follows the clock and can only stop it.** Each tick it takes the place the clock has it at, if it can walk
   there. If it can't, the trip is written anew from where it stands. So a day that is watched and one that isn't are
   the same row, bit for bit, as long as nothing stands in the way.
3. **Ways are drawn with the course,** as points from spot to spot.
4. **Each person has a slot of their own** in the actors' table. So there always is one.

## The row

`server/src/society/persons.rs`: a fixed array, `world.society.capacity.persons` rows for those run by rules, and after
them one for each character (see "Characters become persons"). A row's place in the array is its own until the person
ends. Its number is never used again.

A row of this slice holds its number, who runs it, kind, role, home and work (two spots), which step of the day it has
taken up, its place and facing, its kit and hand, and what it is doing:

| Doing | Holds |
|---|---|
| **at a spot** | the spot, and from which spot it came |
| **on a trip** | bound for which spot; the leg it is on (from spot, to spot); `done_um`, how far along the leg it was at `since_ms`; `held_since_ms`, if something holds it up |
| **given up** | the same leg and how far; the reason is "no way through" |

Name, look, health, `numbers`, the why and the errand come with the slices that read them, each with its `FORMAT`.

Lengths are whole micrometres and times whole game milliseconds. A pace is content's metres a second, as somebody
watching sees it. So on a leg

> done = `done_um` + (now − `since_ms`) × pace ÷ the game time factor

in whole numbers, rounded down, never past the leg's length. The arrival is the first millisecond at which it reaches
that length.

## The step by game time

`society::step(rows, content, from_ms, to_ms)` takes the rows from one moment to a later one. It reads no ground, no
player and no tick, and has no other way to ask the world. In the order of the rows it settles what happens to each
person in between, one event after the other, each at its own millisecond:

- **A step of the day begins.** Content gives a role up to 16 steps: from which hour, at `home`, `work` or a named spot.
  If the person isn't at that spot, or on the way there, they set off.
- **They arrive** at the end of a leg. If it isn't the spot they are bound for, the next leg begins on that millisecond.
- **They give up,** once content's `gives_up_after` has passed since they were first held up. They stay where they are
  until the next step of their day.

At one moment an arrival comes before a new step. A leg has a length, so the events come to an end.

This makes the result the same however often the step is called. A tick calls it for its own time, and a run of thirty
days once an hour, with the same rows at the end. That is what the long runs of the milestone stand on.

**Who sets off in the middle of a way** has given up, or their day has moved on. Bound for one of its two ends, they go
there. Otherwise they go by the end that makes the whole trip shorter, or, if they were held up, back to the one they
came from.

## Ways

Content draws a way between two spots as up to 64 points, each with x, y and z in metres. It is walked in both
directions. Its length is the sum of its pieces, measured across and not up. For each person the loader looks at the
spots their day can send them to, and refuses the content if any two of them have no way between them.

**The author has to know whether a way can be walked.** So at every start the server walks each way once, with the
walker the bodies use and nobody near. One that can't be walked gets a line in the log: which way, after how many
metres, at which place. It isn't refused, as ground may be laid later. A point is needed at each bend, and wherever the
ground lies more than a metre above or below the line.

Slice 7 gets its ways from buildings' plans and the map's roads. It fills the same type, and nothing here changes.

## The body

`server/src/sim/bodies.rs`: for each person run by rules at most one body, in an array beside the rows. So two bodies
for one person can't be written down. A body is an actor of the person's kind and holds the places it has cleared ahead.
It isn't saved, and coming out or folding changes nothing in the row.

**It comes out** when the person is within the interest and `come_out_margin_m` (4 m) of a seated player's actor, across
and in height, and **folds** when it is farther than the interest and `fold_margin_m` (24 m) from all of them. The
loader wants the second larger than the first. Everybody run by rules is looked at on every tick, after the players have
stepped and before anything is told. So a player who joins, comes back or is moved is told of whoever is there on their
first tick, and no case needs a rule of its own. There is one look a tick, and it changes a person once at most: nobody
folds in the tick they came out in, or comes out in the one they folded in.

**Where it stands** is its own place, on the ground within a metre above or below. If a block is there, or nothing bears
it, it goes back along the way by which it came, half a metre at a time and at most 8 m, to the first place that is
free. That side was open to it, so it never ends up behind a wall. If there is none it stands at its own place
all the same, is held up, and is counted.

**It walks in turns,** as far mobs do. A turn clears its places for the next 15 ticks: for each the line's place at that
tick's time, by one `piece` from the place before. It doesn't slide along walls, as the line is drawn free of them.
Between turns it takes a place a tick and reads nothing. An edit in the box of its way ends the turn. Somebody who
stands at a spot takes no turns, only a look after an edit there.

**What stops it stops the clock:**
- *A block, or an edge deeper than a step.* The trip is written anew from where it stands, and `held_since_ms` keeps the
  first time. Each turn tries again. The first place it can take ends the hold, and the clock goes on from there.
- *No reads left this tick.* It stands and the clock waits, but it isn't held up. That is counted.

A row that is held up stays so when its body folds, and over a restart. Out of sight it doesn't go on, and after its
time it gives up. A trip that nothing held up when it was last seen meets nothing out of sight. A wall somebody puts
across a way is a test's means and no play (D-NVOJ2FN3W5UURZRF), so that costs nothing now. Locked doors come with
slice 10, which asks the claim and not the ground.

**The reads.** Bodies have 1,000 a tick for their turns, beside the far mobs' 500. A turn takes about 50 (estimated from
the box and 0.7 m of way) and at most 128. So 64 bodies that all walk need some 210 a tick, and 550 at the worst, and
each is served when it asks. Only when many set off on one tick do some wait up to 4 ticks. Coming out has 4,000 of its
own for a tick, about 1 ms. Whoever comes out after those are used up stands at its own place and is looked at first
thing on the next ticks.

## A slot of their own

The person in row *i* has slot *first + i*, in a range at the end of the actors' table. `vacancy` looks only at the
slots before that range, and the mobs' room becomes actors − players − persons. Players and mobs share the rest
exactly as they do today, so nothing changes for a horde.

This replaces the shares with a reserve that the milestone's DESIGN.md had. There a body due to fold was to stay out
while the reserve was used up. But a body that stays takes a slot just as a freed one that is held back does, so nothing
is gained by it. When everybody around one player goes and as many come out around another, only a second slot for each
would do. A slot of one's own needs neither.

*The hold-back.* A freed slot is given to nobody else for 48 ticks, so that no late word of the old actor is taken for
the new one (D-PLHL4VJV6T22U665). A person who has to come out again sooner takes their slot at once, with a new
generation. The hordes' lead read both sides of the wire for this case:
- A late word or departure of the old body has a tick at or below the slot's newest, and the client drops it.
- If every departure was lost, the client still tells the two apart by the incarnation, and draws the new body for the
  old one. The wire has 32 incarnations. A round of folding and coming out takes 2 ticks at least, by the one look a
  tick, so 32 rounds take 64 ticks, and by then nothing of the first is on its way any more.
- The one tick between them lets the server see the gap and send the departure.

So a person's own slot needs no hold. The comment on `ActorTable` and D-PLHL4VJV6T22U665 say that every slot is held, and
change with this task. All of it is read and not run: the first tests of the task are this case on each side of the
wire. A body folds by the sim's own removal of an actor, which also drops what is kept by slot (`spacing.forget`).

*Whoever holds the old body's handle has lost it.* A hunter must find the person anew, as it must with anybody who went
out of its sight.

*The price* is a slot for each person run by rules, near or not. The table takes 16,384 at most, and 64 are planned for.
A game with thousands of persons will need another rule.

## Who counts as a player

Three places go by the actor's kind today and would take a body for a player:

| Place | Today | Then |
|---|---|---|
| `herds/unfold.rs#PlayerPositions::gather` | every actor of the player's kind, and it stops the server above 64 | the actors of the taken seats |
| `sim.rs#take_looks` | the same, one entry a seat | the same |
| `sim.rs#tell`, `Stance::Player` | whatever isn't a mob | an actor that has a seat; a body is `Stance::Other` |

The sim keeps one bit for each slot, set where a seat's actor stands, and all three ask it. A person can then be of any
kind, the player's too. Tests that put a player's actor into the table without a seat get one. The hordes' lead sees
this change before it is built.

## Characters become persons

A character's place, facing, kit and hand move into a person's row that a player runs. The characters' table keeps the
key's fingerprint, the time played and the person's number. A new character gets a new number, and one that replaces
another does too. Nothing a player sees changes: a character still leaves the world with its player until slice 10.

It is its own task and comes after task/leave-and-rejoin, which rewrites the same functions (`admit`, `release`, the
marking in `characters.rs`). Slice 2 needs it, since players own goods as others do. Nothing else in this slice waits
for it.

Whole micrometres can move a returning character by half of one. That is far under the skin that keeps a box off a face
(`movement.rs#SKIN`), and hordes' places are kept so already.

## The save

`FORMAT` rises by one with the persons' section: the next number, how many, and the rows in rising order of their
numbers. The cut copies the rows and needs nothing from the bodies, as the row is always right. A second rise comes with
the characters.

The reader refuses a save, and names the row and the content field to raise, when:
- there are more rows than places, a number is out of order or not below the next one, or a character names a person that
  isn't there
- a kind, role or spot is beyond what content has, or two spots of a leg have no way between them

`done_um` past the end of its way is cut to it, since a way may be drawn anew. Structural are the names of roles, each
day's steps by count and order, and each spot with its key and place. Hours, paces, margins and the points of ways are
tuning. If a pace changes while somebody is on a trip, they are for once elsewhere on the same way.

Persons in content are for a new world, as `world.mobs` are. Each begins at the spot their day has them at.

## Where it runs in a tick

After the players' steps and before the hordes':
1. the bodies whose cleared places are used up take their turn; whoever can't go on has their trip written anew
2. `society::step` to this tick's time
3. bodies come out and fold, by where the seats' actors stand now
4. each body takes its place

A client is told at the end of the same tick. The edits of the desk and the players are in by then and not yet taken off
the reduced tier's list.

## The desk, the figures and the demo

- *The desk* gets one request, a person's row: doing what, where, bound for which spot, until when, held up since when.
- *The stats* get bodies out, come out, folded, held up, given up, stood beside, no place found, reads and the most in a
  tick, turns that waited; and a stage of the tick for persons.
- *The demo* is a set over the base on the doorway's seed, whose house has a door a body can walk through: three
  persons, one of whom lives in the house and works round its corner, on a day of 12 minutes.

## What else was weighed

| Way | Why it lost |
|---|---|
| Hold ground around each body and use routes | 64 bodies want some 27 chunks each, and 6 are loaded a tick. Twice the ground of eight players, to walk a line somebody can draw |
| Steer towards the next point and slide along what is in the way | where the body is then differs from where the clock has it, so watched and unwatched drift apart, and the row needs mending at every fold and every cut |
| Move the body along the line without asking the ground | walks through doors that are shut and floats where the ground isn't as drawn |
| Persons as mobs | the save, the tiers and the brain would each have a second truth about where somebody is and why |
| The hordes' rule for coming out | it looks for a spot nobody can see, and a person has one place |

## Tests, and what would disprove it

Module tests without a world, for the step:

| Test | Disproved by |
|---|---|
| Three roles through three days, once a tick at a time and once an hour at a time | any difference in any row |
| Steps that begin on the millisecond of an arrival, in the middle of a way, for the spot they are at, and at midnight | another order, a leg begun twice, a jump |
| A leg's last millisecond, with paces and factors that don't divide | an arrival one millisecond off the formula |

Module tests in the sim (`Arena`), on a laid course: a room with a doorway, a corner and a stair of one step:

| Test | Disproved by |
|---|---|
| A day with a player beside each person, and the same with nobody near | rows that differ at any full hour. The criterion allows 5 s. Without anything in the way the design promises none |
| Each trip watched from 10, 40 and 90 m | one that doesn't arrive, or a body off its line by more than a tick's way |
| A wall across a way at 5 m; the player goes and comes back; the server stops and starts; the wall is taken down | a body beyond the wall, a second arrival, `held_since_ms` that moved |
| The same wall left standing | giving up at another time, or the day not going on |
| A block where somebody stands as they come out, and one put into a body that is out | a body in the block, or behind it |
| A player who joins at 2, 10 and 60 m, after a restart too | a first told tick without the person |
| 1,000 times out and back over a link with loss and delay, among them 40 rounds of 2 ticks with every departure lost | two bodies, a body the client keeps after it has gone, one it never shows, a slot not found |
| 64 bodies out while a full horde folds and another comes out | anybody without a slot; the horde's figures other than without bodies |
| Every seat taken and 64 bodies of the player's kind beside a horde | another herd's choice, another look, a hunter told less often than without them |
| The save with each of the reader's refusals | a save that loads, or a refusal without row and field |

In the shared world scenario: one phase in which a client watches somebody go from the room round the corner, and
another in which the server stops and starts in the middle. No test starts a server of its own.

**Measured on the reference machine,** against limits set now:
- 64 bodies in one player's interest, all walking: the persons' stage at most 0.5 ms at the 99th percentile, and the
  tick within its standing 8 ms
- the tick on which all 64 come out: at most 1.5 ms for the stage
- what a cut takes with 320 persons' rows, and with 1 MB more beside them. No limit is set: the figure is what later
  slices plan with

If the first fails, the reads are the first suspect, and longer turns the first remedy.

## Tasks

1. **players-by-seat:** the bit for each slot and the three places. No person yet. Shown to the hordes' lead first.
2. **persons-step:** content, rows, `society::step` and its tests. No world needed. It can be built beside 1.
3. **persons-walk:** slots of their own, coming out, folding, walking and held up, on the laid course. After 1 and 2. This
   is the first time somebody can be seen going about their day, and the demo set comes with it.
4. **persons-saved:** the section of the save, the restart cases, the desk's request.
5. **characters-as-persons:** after task/leave-and-rejoin.
6. **one-day-measured:** the measurements, the phases in the shared world, and the owner's look.

## What could still go wrong

- *A slot taken again within its hold-back.* Read by two of us, not run. If a client does mix up two bodies, the
  person waits out the hold, and somebody who comes back within a second would see them come late.
- *The new ground.* Where a square of the map isn't there yet, the ground can't be read (D-XTTCPLC6TUQITMYH). A body
  then comes out where the row has it and doesn't walk until it can be looked at, as when the reads run out. The walker is
  the far mobs' own, so what task/hordes-on-facets changes in it changes it here too.
- *Reads on that ground* may cost more than on today's. The limits above are measured on whichever is on main.
