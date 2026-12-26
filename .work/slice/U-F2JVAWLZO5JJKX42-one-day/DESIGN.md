# Design: one-day

How a person run by rules gets through a day, whether somebody watches or not. The milestone's DESIGN.md has the shapes
of the tables. This page says how the first of them is stepped, walked and saved. What it says of today's code was read
at 8bdfc1be3, not run.

## What decides the design

- **Nobody holds the ground a body walks on.** The sim holds ground within 16 m of a player. Clients are told of actors
  within 96 m across and 48 m up and down (`content/local/server.ts`). Routes are built from held ground
  (`Sim::step_navigation`), so they end long before most bodies do.
- **Far mobs stand on such ground already.** The reduced tier reads it a voxel at a time, from a held chunk, an edited
  one or the generator, and counts what it reads (`reduced.rs#Ground`). `reduced.rs#check_standing` says of one place
  whether a body fits there and is borne, or that it couldn't be read.
- **A straight walk can't do it.** The line from a bed to a workbench goes through the wall beside the door.
- **Reads are cheap but not free.** The hordes' search spends at most 500 a tick, and its ticks with tries took 0.124 ms
  at the 99th percentile on the reference machine (commit d1cab222d). That gives some 0.25 µs a read.

## The shape in short

1. **The clock moves everybody.** A row on a trip says along which way, how far it was, and since when. Where the person
   is now follows from the time.
2. **A body stands where the clock has the person,** on the ground that is there.
3. **Only a block found in the way stops the clock.** What couldn't be read, for want of reads or of ground, stops
   nothing. So a day that is watched and one that isn't are the same rows, bit for bit, wherever the ways are clear.
4. **Ways are drawn with the course,** as points from spot to spot.
5. **Each person has a slot of their own** in the actors' table. So there always is one.

## The row

`server/src/society/persons.rs`: a fixed array, `world.society.capacity.persons` rows for those run by rules, and after
them one for each character (see "Characters become persons"). A row's place in the array is its own until the person
ends. Its number is never used again.

A row of this slice holds its number, who runs it, kind, role, home and work (two spots), which step of the day it has
taken up, its place and facing, its kit and hand, and what it is doing:

| Doing | Holds |
|---|---|
| **at a spot** | the spot, and the leg by which they came, if they ever made one |
| **on a trip** | the spot they are bound for; the leg they are on (a way, and in which direction); `done_um`, how far along it; and one of three states |

| State of a trip | Where they are | How it ends |
|---|---|---|
| **going**, since a time | `done_um` + (now − since) × pace ÷ the game time factor, never past the leg's end | they arrive, in the first millisecond that reaches the end |
| **held**, since a time | at `done_um` | their body finds the way clear and they go on from that moment, or content's `gives_up_after` passes |
| **given up**: "no way through" | at `done_um` | the next step of their day |

Lengths are whole micrometres and times whole game milliseconds, rounded down. A pace is content's metres a second, as
somebody watching sees it.

Name, look, health, `numbers`, the why and the errand come with the slices that read them, each with its `FORMAT`.

## The step by game time

`society::step(row, content, from_ms, to_ms)` takes a row from one moment to a later one. It reads no ground, no player
and no tick. It settles one event after the other, each at its own millisecond:

1. **They arrive, or give up.** Only one of the two can be due, since one needs a trip that goes and the other a held
   one. At the end of a leg that isn't the last, the next one begins on that millisecond.
2. **They take up the step of the day** that the clock is at, if it isn't the one they have. Content gives a role up to
   16, each from its own hour, at `home`, `work` or a named spot.

At one moment the first comes before the second. A leg is at least a metre long and no two steps share an hour, so the
events come to an end. How often the step is called makes no difference: a tick calls it for its own time, and a run of
thirty days once an hour, with the same rows at the end. The milestone's long runs stand on that.

**An event that should have been earlier than `from_ms` happens at `from_ms`.** That only comes up when content was
changed between a cut and a start: a faster pace, a shorter way, another hour. In a running server nothing is ever
overdue.

**Taking up a step:**
- They are at its spot, or bound for it: only the step changes. If they had given up, they try again from where they
  stand.
- They are at another spot: the first leg towards it begins.
- They are in the middle of a leg and going: they go by the end that makes the whole trip shorter.
- They are held or have given up: they turn back to the end they came from.

*Turning* keeps the way, turns the direction round, and makes `done_um` the leg's length less what it was. The trip
goes, from that moment. So a hold never outlives the direction it was met in.

Two calls more come from outside: `hold(row, at_ms, done_um)` and `release(row, at_ms)`. In this slice only a body makes
them.

## Ways

Content draws a way between two spots as up to 64 points, each with x, y and z in metres. It is walked in both
directions. Its length is the sum of its pieces, measured across and not up. The loader refuses a way shorter than a
metre, a pace of more than half a voxel a tick, and a person two of whose day's spots have no ways between them. The
next leg from any spot to any other is worked out at load: the shortest, and by the order of keys among equals.

**The author has to know whether a way can be walked.** So at every start the server checks each place of each way in
both directions, as a body would, with nobody near. One that can't be walked gets a line in the log and a count in the
stats: which way, after how many metres, at which place. It isn't refused, as ground may be laid later. A point is
needed at each bend, and wherever the ground lies more than a metre above or below the line.

Slice 7 gets its ways from buildings' plans and the map's roads. It fills the same type, and says when a whole map's
ways are checked.

## The body

`server/src/sim/bodies.rs`: for each person run by rules at most one body, in an array beside the rows. So two bodies
for one person can't be written down. A body is an actor of the person's kind and holds the stretch of time ahead that
it has checked. It isn't saved.

**It comes out** when the person is within the interest and `come_out_margin_m` (4 m) of a seated player's actor, across
and in height. **It folds** when it is farther than the interest and `fold_margin_m` (24 m) from all of them, and has
been out for longer than a freed slot is held (see "A slot of their own"). The loader wants the second margin larger
than the first. Everybody run by rules is looked at on every tick, after the players have stepped and before anything is
told. So whoever joins, comes back or is moved finds everybody there on their first tick, and no case needs a rule of
its own.

**One place, checked.** Across, a body is exactly where the clock has it. In height it stands on the ground: at the
height of the place before, or one step up, or one step down, whichever `check_standing` takes first. At its first place
it looks a metre up and down from the way's own height, the nearest first. The answer is one of three:
- **free**, at that height
- **blocked**: read, and no height will do. A block is there, or an edge deeper than a step
- **unread**: the reads ran out, or the ground isn't there yet. The body then goes on at the way's own height and is
  looked at again. An unread place changes no row: who goes goes on, and who is held stays held.

**A turn** checks the places of the coming ticks, up to the body's next turn. It gets them from `society::step` on a
copy of the row, so an arrival, the next leg and a new step of the day are in them already, and nothing it checked can
turn out to be the wrong way. Turns are due every 15 ticks, and whose is due goes by the row's number, so that 64 bodies
never ask at once. In between a body reads nothing. What it checked is kept by time and not by tick, as a server that is
late skips ticks and their time with them.

**Held.** If a turn finds a place blocked, the body goes on to the last free one before it. There the row is held, at
that place and at that moment. While it is held, each turn asks whether the next place would be free if it went on now.
If so it does.

**Set back.** If the place where somebody stands is itself blocked, as they come out or because a block was put into
them, they go back along their leg, half a metre at a time and at most 8 m, to the first free place. The row is held
there. Somebody at a spot becomes somebody on the last leg to it, held, and walks the rest once it is free. A wall a
voxel thick blocks more than a metre of the way for a body, so no step of half a metre passes over one, and the first
free place is on the side they came from. If there is none, or no leg they came by, they have no body, which is counted,
and are looked at again each turn. So **a body never stands in a block that has been read.**

**Edits.** One in the box of what a body has checked ends its stretch before that place, by comparing boxes and without
a read, and the next turn is due at once. The same for the place that holds it up. If the reduced tier's list of edits
ran over (`dropped`), every stretch counts as touched.

A trip that nothing held up when it was last seen meets nothing out of sight. A wall somebody puts across a way is a
test's means and no play (D-NVOJ2FN3W5UURZRF), so that costs nothing now. Locked doors come with slice 10, which asks
the claim and not the ground. Bodies, mobs and players walk through each other, as mobs and players do today, and
somebody may come out where a mob stands.

**The reads,** on today's ground:

| | Each | In one tick |
|---|---|---|
| Turns that are due | at most 128: 0.5 s of way is 0.7 m, and a body's box along it some 50 to 100 voxels (estimated) | at most 5 of 64 bodies, so 640 |
| Turns after an edit | the same | what is left of 1,000 with the ones above |
| Coming out, setting back | the first place, and on to the first turn | 4,000, about 1 ms |

The loader refuses a kind and pace whose turn could ask for more than 128. So on ground that is there, every turn that
is due is served in full. When more come out in one tick than 4,000 reads serve, the rest stand unread and are looked at
first on the next ticks.

**On the new ground** far mobs walk another way: `clear_faceted` steps over prepared chunks, a chunk made ready counts
as 16 reads, and 64 such chunks are kept for all. So everything here that asks the ground goes through one function,
"check this place". Its version for the new ground is a task of its own once that ground is on main. It decides whether
bodies share those chunks with the mobs, asks for the map's squares as mobs do (D-XTTCPLC6TUQITMYH), and measures before
it sets its figures. That record has a mob stand while its square isn't there. A person's clock goes on.

## A slot of their own

The person in row *i* has slot *first + i*, in a range at the end of the actors' table. `vacancy` looks only at the
slots before that range, and the mobs' room becomes actors − players − persons. Players and mobs share the rest exactly
as they do today. A spawn of its own names the slot and doesn't ask for a vacancy.

This replaces the shares with a reserve that the milestone's DESIGN.md had. There a body due to fold was to stay out
while the reserve was used up. But a body that stays takes a slot just as a freed one that is held back does, so nothing
is gained by it. A slot of one's own needs neither.

**No hold before the same person comes out again.** A freed slot is given to nobody else for the told wire's horizon, 48
ticks in the base content, so that no late word of the old actor is taken for the new one (D-PLHL4VJV6T22U665). Somebody
whom a joining player stands beside can't wait for that. Folding can: so *a body stays out for longer than that
horizon*, whatever content sets it to. The hordes' lead and I read the rest on both sides of the wire:
- Within one horizon a slot then has two bodies at most. The wire tells 32 incarnations apart.
- A late word or departure of the old body has a tick at or below the slot's newest, and the client drops it.
- If every departure was lost, the client still sees another incarnation and draws the new body for the old one.
- One look a tick changes a person once at most. So there is a tick between folding and coming out in which the server
  sees the gap and sends the departure.

A body folds by the sim's own removal of an actor, which also drops what is kept by slot (`spacing.forget`). The comment
on `ActorTable`, D-PLHL4VJV6T22U665 and D-WVI7RZ4E2DOVIKAN say that every slot is held, and D-SRAKWAAKX66M42PW gives the
mobs' room. All change with this task.

**What it costs:**
- *A slot for each person, near or not.* A client that draws takes a server of 256 actors at most (D-PAK4L33SHA4XJCYR).
  8 players and 64 persons leave 184 mobs.
- *Room for mobs in a set that gets persons,* unless its `capacity.actors` rises by as many. Without that an older save
  of the set, with more mobs than now have room, is refused, and says so. The sets of this slice raise it.

## Who counts as a player

Three places go by the actor's kind today, or by not being a mob, and would take a body for a player. The slot says it:
an actor before the persons' range that isn't a mob is a player's.

| Place | Then |
|---|---|
| `herds/unfold.rs#PlayerPositions::gather`, for hordes that come out and that fold | players only |
| `sim.rs#take_looks` | players only |
| `sim.rs#tell`, `Stance::Player` | players; a body is `Stance::Other` |

So a person can be of any kind, the player's too, and there is no second list to keep in step. Three things a body does
change for a horde, and should:
- No zombie comes out in the place where a person stands (`overlaps_any_body`), as with any actor.
- A lit lamp in a person's hand lights what is around it for a hunter's eyes. In this slice nobody carries one.
- Their words take room in what a client is told, some 150 of its 1,536 bytes a tick with 64 near. Players and hunters
  rank before them, so the words of the best ranked are never fewer. What is left over for repeating a close hunter's
  word early gets smaller. That is measured.

No zombie hunts a person yet: hunters choose among the looks, and those are players'. Slice 12 changes that, and its
cost is shown to the hordes' lead first.

## What a client is told, and when

A person near a player has a body on the tick the player arrives. From there on they are told of as any actor is: ranked
after players and hunters, those in front first and then the nearest, some 40 records a tick. So with a handful near a
joining player they are told on that tick, and with 64 within two or three, long before the ground under them has come.
Beside a full horde the lowest ranked can wait longer, as zombies do today. The slice measures how long.

## Characters become persons

A character's place, facing, kit and hand move into a person's row that a player runs. The characters' table keeps the
key's fingerprint, the time played and the person's number. A new character gets a new number, and one that replaces
another does too. Nothing a player sees changes: a character still leaves the world with its player until slice 10.
- *While a player is seated* their actor is what is true, and the cut writes it into the person's row, as it does into
  the character's today (`Sim::capture`).
- *Who goes takes both rows:* replacement at a full table, and the operator's removal (`operator.rs`), which is how a
  full table is freed (D-U5OHKI2VEOLJ6MUD).

It is its own task and comes after task/leave-and-rejoin, which rewrites the same functions (`admit`, `release`, the
marking in `characters.rs`), and after the persons' section of the save. Slice 2 needs it, since players own goods as
others do. Nothing else in this slice waits for it.

Whole micrometres can move a returning character by half of one. That is far under the skin that keeps a box off a face
(`movement.rs#SKIN`), and hordes' places are kept so already.

## The save

`FORMAT` rises by one with the persons' section: the next number, how many, and the rows in rising order of their
numbers. The cut copies the rows and needs nothing from the bodies, as the row is always right. A second rise comes with
the characters.

The reader refuses a save, and names the row and the content field to raise or restore, when:
- there are more rows than places, or a number is out of order or not below the next one
- a kind, role, spot or way isn't in content, or two spots of a person's day have no ways between them any more
- a character names a person that isn't there, that rules run, or that another character names, or a person a player
  runs has no character

Structural are the names of roles, each day's steps by count and order, each spot with its key and place, and each way
with its key and two spots. Hours, paces, margins, times and the points of ways are tuning. `done_um` past the end of
its way is cut to it. If a pace or a way changes while somebody is on a trip, they are for once elsewhere on the same
way.

Persons in content are for a new world, as `world.mobs` are. Each begins at the spot their day has them at.

## Where it runs in a tick

After the players' steps and before the hordes':
1. edits are held against what bodies have checked, then the turns that are due
2. each row steps to this tick's time. A row whose stretch ended at a blocked place steps to that moment, is held, and
   then steps on
3. bodies come out and fold, by where the seated players' actors stand now
4. each body takes its place

A client is told at the end of the same tick. The edits of the desk and the players are in by then and not yet taken off
the reduced tier's list. What mobs break later in the tick reaches bodies on the next one. task/leave-and-rejoin changes
only what comes before the players' steps. Its rule that no slot is given out while a hold waits needn't cover the
persons' range.

## The desk, the figures and the demo

- *The desk* gets one request, a person's row: doing what, where, bound for which spot, until when, held since when.
- *The stats* get bodies out, come out, folded, held, given up, set back, without a place, unread places, reads and the
  most in a tick; and a stage of the tick for persons.
- *The demo* is a set over the base on the doorway's seed, whose house has a door a body can walk through: three
  persons, one of whom lives in the house and works round its corner, on a day of 12 minutes.

## What else was weighed

| Way | Why it lost |
|---|---|
| Hold ground around each body and use routes | 64 bodies want some 27 chunks each, and 6 are loaded a tick. Twice the ground of eight players, to walk a line somebody can draw |
| Steer towards the next point with the mobs' walker, `reduced/walk.rs#piece` | it slides, climbs without going forward, and ends elsewhere than the clock. Then watched and unwatched drift apart, and the row needs mending at every fold and every cut |
| Stop the clock while a place is unread | safer beside a wall. But then a full tick, or a map square that is late, changes somebody's day |
| Move the body along the line without asking the ground | walks through doors that are shut and floats where the ground isn't as drawn |
| Persons as mobs | the save, the tiers and the brain would each have a second truth about where somebody is and why |
| The hordes' rule for coming out | it looks for a spot nobody can see, and a person has one place |

## Tests, and what would disprove it

*Without a world*, for `society::step`. Each compares the rows and the list of events with their milliseconds:

| Test | Disproved by |
|---|---|
| Three roles through three days, once a tick at a time and once an hour at a time | any difference |
| A day step on the millisecond of an arrival, in the middle of a leg, while held, after giving up, for the spot they are bound for, and at midnight; a hold and a release put in at each of them | an event missing, twice or in another order; `done_um` that jumps, but for a turn |
| A leg's last millisecond, with paces and factors that don't divide | an arrival one millisecond off the formula |
| A cut in the middle of a trip, saved and read, against the run that wasn't cut | any difference |
| The same with a faster pace, a shorter way and other hours in the content | an event before the start, or one that never comes |

*In the sim's `Arena`,* on a laid course: a room with a doorway, a corner and a stair of one step:

| Test | Disproved by |
|---|---|
| A day with a player beside each person, and the same with nobody near | any difference in rows or events. The criterion allows 5 s |
| The same with the reads cut to nothing, and with ground that isn't there | the same |
| Each trip watched from 10, 40 and 90 m | a body in a block, off its line, or higher than a step above the ground |
| A wall across a way at 5 m; the player goes and comes back; the server stops and starts; the wall is taken down | a body beyond the wall, `held since` that moved, no arrival or a second one, one not later by the hold |
| The same wall left standing | giving up at another time, or the day not going on |
| A block where somebody stands as they come out, at a spot and on the way, and one put into a body that is out | a body in the block or behind it, a row that says another place than the body's |
| At every tick of all of these | a person with two bodies, a body without a row, one that should be out and isn't |
| 64 bodies out while a full horde folds and another comes out | anybody without a slot |
| Every seat taken and 64 bodies of the player's kind beside a horde, none of them where a zombie would come out | another choice of any herd, another look of any hunter, another rank among players and hunters |
| The save with each of the reader's refusals | a save that loads, or a refusal without row and field |

*On the wire:* in the tests of the sender and of the client's told set, 40 rounds at the shortest stay a body may have,
with every departure lost, and a client that hears several rounds in one go. Disproved by two bodies, one that stays
after it has gone, or one that is never shown.

*In the shared world,* with real joins and real ground: a client joins at 2, 10 and 60 m from a person, after a restart
too. Disproved by the ground under the person arriving before the person. In another phase a client watches somebody go
from the room round the corner, and the server stops and starts in the middle. 1,000 times out and back run in the
scenario with the bad link. No test starts a server of its own.

**Measured on the reference machine,** against limits set now:
- 64 bodies in one player's interest, all walking, alone and beside the horde's standing load: the persons' stage at
  most 0.5 ms at the 99th percentile, and the tick within its standing 8 ms
- the tick on which all 64 come out: at most 1.5 ms for the stage
- beside that load, with and without the bodies: how old a close hunter's word gets, at most 2 ticks more at the 99th
  percentile, and how long the last of the 64 waits for its first word (no limit, reported)
- what a cut takes with 320 persons' rows, and with 1 MB more beside them. No limit is set: the figure is what later
  slices plan with

If the first fails, the reads are the first suspect, and longer turns the first remedy.

## Tasks

1. **persons-slots:** the range at the end of the table, the mobs' room, the three places. With no persons nothing
   changes. The hordes' lead sees the diff.
2. **persons-step:** content, rows, `society::step` and its tests. No world needed. It can be built beside 1.
3. **persons-walk:** coming out, folding, walking, held and set back, on the laid course, and the tests on the wire.
   After 1 and 2. This is the first time somebody can be seen going about their day, and the demo set comes with it.
4. **persons-saved:** the section of the save, the restart cases, the desk's request.
5. **characters-as-persons:** after task/leave-and-rejoin and 4.
6. **persons-on-facets:** the check of a place on the new ground, once that is on main. If it is there before 3 begins,
   3 is built on it and this falls away.
7. **one-day-measured:** the measurements, the phases in the shared world, and the owner's look.

## What could still go wrong

- *A slot taken again within its hold.* Read by two of us and a reviewer, not run. If a client does mix up two bodies,
  the person waits out the hold, and somebody who comes back within a second would see them come late.
- *Unread places.* A body that goes on unread can for a moment stand in a wall. On ground that is there that takes more
  than 4,000 reads of coming out in one tick. The count in the stats shows whether it happens in play.
- *The new ground.* The figures here are today's ground's, and none of them carries over.
