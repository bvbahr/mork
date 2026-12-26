# Design: one-day

How a person run by rules gets through a day, whether somebody watches or not. The milestone's DESIGN.md has the shapes
of the tables. This page says how the first of them is stepped, walked and saved. What it says of today's code was read
at 8bdfc1be3, not run.

## What decides the design

- **Nobody holds the ground a body walks on.** The sim holds ground within 16 m of a player. Clients are told of actors
  within 96 m across and 48 m up and down (`content/local/server.ts`). Routes are built from held ground
  (`Sim::step_navigation`), so they end long before most bodies do.
- **The ground can be read all the same.** The reduced tier does so a voxel at a time, from a held chunk, an edited one
  or the generator, and counts what it reads (`reduced.rs#Ground`). The hordes' search spends at most 500 reads a tick,
  and its ticks with tries took 0.124 ms at the 99th percentile on the reference machine (commit d1cab222d). That gives
  some 0.25 µs a read.
- **Ground changes in one place in the code.** Every changed voxel goes through `sim.rs#set_voxel`, whoever changes it.
  And a player can't place a block where any actor's body is (`build.rs#judge`).
- **A straight walk can't do it.** The line from a bed to a workbench goes through the wall beside the door.

## The shape in short

1. **The clock moves everybody.** A row on a trip says along which way, how far it was, and since when. Where the person
   is now follows from the time.
2. **The ways are checked, not the walkers.** The server looks at the ground along every way as it starts, and again
   wherever the ground changes. So it knows at any time where a way is barred, whether somebody is near or not.
3. **A body never changes its row.** It shows where the row has the person. So a day that is watched and one that isn't
   are the same, bit for bit.
4. **Ways are drawn with the course,** as points from spot to spot.
5. **Each person has a slot of their own** in the actors' table. So there always is one.

## The row

`server/src/society/persons.rs`: a fixed array, `world.society.capacity.persons` rows for those run by rules, and after
them one for each character (see "Characters become persons"). A row's place in the array is its own until the person
ends. Its number is never used again.

A row of this slice holds its number, who runs it, kind, role, home and work (two spots), which step of the day it has
taken up, its kit and hand, and what it is doing. That is being **at a spot**, or being **on a trip**: the spot they are
bound for, the leg they are on (a way, and in which direction), `done_um`, how far along it, and one of three states:

| State of a trip | Where they are | How it ends |
|---|---|---|
| **going**, since a time | `done_um` + (now − since) × pace ÷ the game time factor, never past the leg's end | they arrive, or come to a barred piece of the way and are held |
| **held**, since a time | at `done_um` | the way ahead is free again, or content's `gives_up_after` passes |
| **given up**: "no way through" | at `done_um` | the next step of their day |

Lengths are whole micrometres and times whole game milliseconds, rounded down. A pace is content's metres a second, as
somebody watching sees it.

Name, look, health, `numbers`, the why and the errand come with the slices that read them, each with its `FORMAT`.

## The step by game time

`society::step(row, content, ways, from_ms, to_ms)` takes a row from one moment to a later one. It reads no ground, no
player and no tick. Of the ways it asks one thing: which piece ahead is the next barred one.

**At `from_ms`,** as the ways may have changed since the last call:
- Whoever goes and is in a barred piece is held where they are. At a joint they are in the piece ahead.
- Whoever is held and has a free piece ahead goes on.

**Then one event after the other,** each at its own millisecond, until `to_ms`:

1. *Their trip.* Whoever goes comes to a barred piece and is held at its near end, or comes to the end of the leg. There
   the next leg begins, or they have arrived. Whoever is held gives up when the time is over.
2. *Their day.* They take up the step that the clock is at, if it isn't the one they have. Content gives a role up to
   16, each from its own hour, at `home`, `work` or a named spot.

At one moment the first comes before the second. A leg is at least a metre long and no two steps share an hour, so the
events come to an end. As long as the ways stay as they are, how often the step is called makes no difference: a tick
calls it for its own time, and a run of thirty days once an hour with ways that are all free. The milestone's long runs
stand on that.

**An event that should have been earlier than `from_ms` happens at `from_ms`.** That only comes up when content was
changed between a cut and a start: a faster pace, a shorter way, another hour. In a running server nothing is ever
overdue.

**Taking up a step of the day** goes by its spot first and by the state second:

| Their state | The same spot as before | Another spot |
|---|---|---|
| at a spot | only the step changes | the first leg towards it begins |
| going | only the step changes | they go by the end of the leg that makes the whole trip shorter; if both do, on |
| held | only the step changes. The time held runs on | they turn |
| given up | they go again from where they are, and are held anew if it is still barred | they turn |

*Turning* keeps the way, turns the direction round, and makes `done_um` the leg's length less what it was. They go from
that moment. Who turns inside a barred piece begins at the end of it that they now face, at most 25 cm away. So they
never go through what bars it, and can always leave the way they came, if that is free.

## Ways

Content draws a way between two spots as up to 64 points, each with x, y and z in metres. It is walked in both
directions. Its length is the sum of its parts, measured across and not up. The loader refuses a way shorter than a
metre and a person two of whose day's spots have no ways between them. The next leg from any spot to any other is worked
out at load: the shortest, and by the order of keys among equals.

**A way is cut into pieces** of at most 25 cm, each within one straight part of it. A spot is a piece too, of no length.
`server/src/society/ways.rs` keeps 4 bytes for each: the height a body stands at, and whether the piece must be looked
at. How many there are follows from content, so the table is made once with the block.

**Looking at a piece.** The box a body fills as it crosses the piece is taken whole, from one end to the other. It is as
wide and high as the largest of the persons' kinds. Heights are the faces of voxels within a metre of the way's own
height. A body can stand at a face when no voxel in the box above it is solid and one right under it is. If there are
two such faces, the nearer to the way's own height counts, and of two equally near the upper one. So a piece's height is
the same from both directions, whatever lies before it.

**A piece is barred** when one of these holds:
- there is no such face
- its height is more than a step from that of the piece before it, by the smallest step of the persons' kinds
- it has to be looked at

**When it is looked at:**
- *At the start,* all of them, with the save's edits on the ground and before anybody is let in. So nothing of this is
  saved, and a way that was barred is barred again. Each way with a barred piece gets a line in the log, with the metre
  and the place, and a count in the stats. It isn't refused, as ground may be laid later.
- *When a voxel in its box or in the layer under it changes.* `set_voxel` marks it by comparing boxes, ways first and
  then their pieces, and reads nothing. There is a mark for each piece, so no list can run over. The persons' part of
  the next tick looks at what is marked, with at most 1,000 reads a tick, on from where the last tick ended. **Until
  then it is barred.** So however much changes at once, somebody may wait a few ticks and nobody walks through a wall.

| Reads | Count (estimated) | Time |
|---|---|---|
| One piece | up to 9 voxels across, 5 up on level ground and 10 at worst: 45 to 90 | |
| One voxel changed on one way | 6 pieces, so 270 to 540 | up to 0.14 ms, once |
| At the start: 64 persons with 120 m of ways each | 31,000 pieces, so 1.4 to 2.8 million, and 124 kB | up to 0.7 s |

**The author draws a point** at each bend, and wherever the ground lies more than a metre above or below the line.

Slice 7 gets its ways from buildings' plans and the map's roads, and fills the same type.

**On the new ground** a height is no voxel's face, and squares of the map aren't all there at the start. Looking at a
piece is one function, and its version for the new ground is a task of its own once that ground is on main. It decides
what holds for a piece whose square isn't there. Barred would be wrong: somebody far from every player would stand still
for days. The nearest answer is to look at the ground when the map is built, and at the start only at what the save has
changed.

## The body

`server/src/sim/bodies.rs`: for each person run by rules at most one body, in an array beside the rows. So two bodies
for one person can't be written down. A body is an actor of the person's kind. It holds nothing of its own but the tick
it came out on, and isn't saved.

**It comes out** when the person is within the interest and `come_out_margin_m` (4 m) of a seated player's actor, across
and in height. **It folds** when it is farther than the interest and `fold_margin_m` (24 m) from all of them, and has
been out for longer than a freed slot is held (see "A slot of their own"). The loader wants the second margin larger
than the first. Everybody run by rules is looked at on every tick, after the players have stepped and before anything is
told. So whoever joins, comes back or is moved finds everybody there on their first tick, and no case needs a rule of
its own.

**Where it stands** follows from the row and the ways on every tick: across where the clock has the person, at the
height of the piece they are in, facing along it, with their pace as its speed. It reads no ground, so coming out costs
no more than going on, and it can't come out late.

**In a block** a body stands in two cases only, and stays there until it can go on or turn:
- the desk put a block into it. A player can't
- content moved the way since the save

A floor that is broken from under somebody bars their piece. They are held where they are, at the height they had, in
the air. If play ever breaks floors on ways, that needs an answer.

A wall somebody puts across a way is a test's means and no play (D-NVOJ2FN3W5UURZRF), and nothing is balanced around it.
Locked doors come with slice 10, which asks the claim and not the ground. Bodies, mobs and players walk through each
other, as mobs and players do today, and somebody may come out where a mob stands.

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
- If every departure was lost, the client still sees another incarnation and draws the new body for the old one. For the
  same number to come round unseen, a client would have to take in 32 stays at once, over 50 s of words. Even then it
  would mix up the same person with themselves.
- Folding is the only thing that ends a body in this slice, so no other way round the stay exists. Slice 12, where
  people die, has to keep to it.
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
| `sim.rs#tell`, `Stance::Player` | players; a body is `Stance::Other`, as a mob that hunts somebody else is |

So a person can be of any kind, the player's too, and there is no second list to keep in step. Three things a body does
change for a horde, and should:
- No zombie comes out in the place where a person stands (`overlaps_any_body`), as with any actor.
- A lit lamp in a person's hand lights what is around it for a hunter's eyes. In this slice nobody carries one.
- Their words take room in what a client is told, some 150 of its 1,536 bytes a tick with 64 near. Players within 64 m
  and the mobs that hunt this client rank before them, and keep their places. A player farther off ranks by where they
  are, among mobs and bodies, and can wait longer for a word when more is near. What is left over for repeating a close
  hunter's word early gets smaller. Both are measured.

No zombie hunts a person yet: hunters choose among the looks, and those are players'. Slice 12 changes that, and its
cost is shown to the hordes' lead first.

## What a client is told, and when

Somebody near a joining player has a body before that player is told of anybody. From then on they are told of as any
actor is: after near players and this client's hunters, those in front first and then the nearest, some 40 records a
tick. So a handful near a joining player are in the first word of actors they get, and 64 within two or three ticks.
Nothing on the wire puts an actor's word before the ground under it, and beside a full horde the lowest ranked wait. The
slice holds that wait to a second, for all 64 beside the horde's standing load.

## Characters become persons

A character's place, facing, kit and hand move into a person's row that a player runs. The characters' table keeps the
key's fingerprint, the time played and the person's number. A new character gets a new number, and one that replaces
another does too. Nothing a player sees changes: a character still leaves the world with its player until slice 10.
- *While a player is seated* their actor is what is true, and the cut writes it into the person's row, whose doing is
  then a place and a facing, as it does into the character's today (`Sim::capture`).
- *Who goes takes both rows:* replacement at a full table, and the operator's removal (`operator.rs`), which is how a
  full table is freed (D-U5OHKI2VEOLJ6MUD).

It is its own task and comes after task/leave-and-rejoin, which rewrites the same functions (`admit`, `release`, the
marking in `characters.rs`), and after the persons' section of the save. Slice 2 needs it, since players own goods as
others do. Nothing else in this slice waits for it.

Whole micrometres can move a returning character by half of one. That is far under the skin that keeps a box off a face
(`movement.rs#SKIN`), and hordes' places are kept so already.

## The save

`FORMAT` rises by one with the persons' section: the next number, how many, and the rows in rising order of their
numbers. The cut copies the rows and needs nothing from the bodies or the ways. A second rise comes with the characters.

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
1. the pieces that are marked are looked at, as far as the reads go
2. every row run by rules steps from the last tick's time to this one's. Ticks the server skipped are in that
3. bodies come out and fold, by where the seated players' actors stand now, and each takes its place

A client is told at the end of the same tick. What the desk and the players changed in this tick is marked by then. What
mobs break later in the tick is looked at in the next one. task/leave-and-rejoin changes only what comes before the
players' steps. Its rule that no slot is given out while a hold waits needn't cover the persons' range.

## The desk, the figures and the demo

- *The desk* gets one request, a person's row: doing what, where, bound for which spot, until when, held since when.
- *The stats* get bodies out, come out, folded, held and given up, pieces barred, marked and looked at, reads and the
  most in a tick; and a stage of the tick for persons.
- *The demo* is a set over the base on the doorway's seed, whose house has a door a body can walk through: three
  persons, one of whom lives in the house and works round its corner, on a day of 12 minutes.

## What else was weighed

| Way | Why it lost |
|---|---|
| Hold ground around each body and use routes | 64 bodies want some 27 chunks each, and 6 are loaded a tick. Twice the ground of eight players, to walk a line somebody can draw |
| Steer towards the next point with the mobs' walker, `reduced/walk.rs#piece` | it slides, climbs without going forward, and ends elsewhere than the clock. Then watched and unwatched drift apart, and the row needs mending at every fold and every cut |
| Let each body check the ground ahead of it | this page had it so for two rounds. Then only who is watched meets a wall, a tick short of reads lets somebody walk through one, and the row needs calls from the body, a way back out of blocks and a budget for coming out |
| Move the body along the line without asking the ground | walks through what is shut and floats where the ground isn't as drawn |
| Persons as mobs | the save, the tiers and the brain would each have a second truth about where somebody is and why |
| The hordes' rule for coming out | it looks for a spot nobody can see, and a person has one place |

## Tests, and what would disprove it

*Without a world*, for `society::step`. Each compares the rows and the list of events with their milliseconds:

| Test | Disproved by |
|---|---|
| Three roles through three days, once a tick at a time and once an hour at a time | any difference |
| A day step on the millisecond of an arrival, in the middle of a leg, while held, after giving up, for the same spot and for another, and at midnight; pieces barred and freed at each of them, ahead, behind and where they are, the first and the last of a leg among them | an event missing, twice or in another order; `done_um` that jumps, but for a turn; a time held that begins anew though nothing was free between |
| A leg's last millisecond, with paces and factors that don't divide | an arrival one millisecond off the formula |
| A cut in the middle of a trip, saved and read, against the run that wasn't cut | any difference |
| The same with a faster pace, a shorter way and other hours in the content | an event before the start, or one that never comes |

*In the sim's `Arena`,* on a laid course: a room with a doorway, a corner and a stair of one step:

| Test | Disproved by |
|---|---|
| Looking at pieces: level, a stair up and down, a ledge of two voxels, a hole, a low lintel, a doorway of one body's width crossed straight and aslant | a height or a bar other than laid out by hand, or another from the way's other end |
| A day with a player beside each person, and the same with nobody near | any difference in rows or events, or a trip that doesn't arrive. The criterion allows 5 s |
| Each trip watched from 10, 40 and 90 m | a body in a block, off its line or above the ground, or a trip that doesn't arrive |
| A wall across a way at 5 m, watched and not; the player goes and comes back; the server stops and starts; the wall is taken down | a body or a row beyond the wall, `held since` that moved, no arrival or a second one, one not later by the hold |
| The same wall left standing | giving up at another time, or the day not going on |
| A block beside, before and behind somebody, by a player's rules; one put into them by the desk, on the way and at a spot | somebody beyond a block, or one who can't leave by a side that is free |
| As many voxels changed in a tick as a tick takes, along 64 ways through one door; the same with a tick skipped and with 1 read a tick | anybody past a piece that wasn't looked at; a piece that is never looked at |
| 1,000 times out and back, 64 persons at a time, at the shortest stay, while a full horde folds and another comes out | anybody without a slot |
| At every tick of all of these | a person with two bodies, a body without a row or elsewhere than its row, one that should be out and isn't |
| Every seat taken and 64 bodies of the player's kind beside a horde, none of them where a zombie would come out | another choice of any herd, another look of any hunter, another order among near players and hunters |
| The save with each of the reader's refusals | a save that loads, or a refusal without row and field |

*On the wire,* in the tests of the sender and of the client's state, which draws and lights what it was told: 40 rounds
at the shortest stay, each departure lost, one round a pump and several in one. Disproved by a person drawn or lit
twice, one still drawn when the time a lost departure may take is over, or a body that is out and told and not drawn.

*In the shared world,* with real joins and real ground:
- a client joins at 2, 10 and 60 m from a person, after a restart too. Disproved by a first word of actors without them
- a client watches somebody go from the room round the corner, and the server stops and starts in the middle. Disproved
  by a trip that doesn't arrive, or not at its time
- in the scenario with the bad link, 10 rounds out and back with everybody of the set. Disproved by a client that, at
  rest, draws anybody twice, not at all, or who has gone

No test starts a server of its own.

**Measured on the reference machine,** against limits set now:
- 64 bodies in one player's interest, all walking, alone and beside the horde's standing load: the persons' stage at
  most 0.5 ms at the 99th percentile, and the tick within its standing 8 ms. The run has the tick on which all 64 come
  out, and ticks that use up their 1,000 reads
- beside that load, with and without the bodies: how old a close hunter's word gets, at most 2 ticks more at the 99th
  percentile; and the last of the 64 is told within 1 s of the join
- the start with 8 km of ways: at most 1 s longer
- what a cut takes with 320 persons' rows, and with 1 MB more beside them. No limit is set: the figure is what later
  slices plan with

## Tasks

1. **persons-slots:** the range at the end of the table, the mobs' room, the three places. With no persons nothing
   changes. The hordes' lead sees the diff.
2. **persons-step:** content, rows, the ways and their pieces, `society::step` and its tests. No world needed. It can be
   built beside 1.
3. **persons-walk:** the ways looked at, at the start and after a change, on the laid course; coming out and folding,
   and the tests on the wire. After 1 and 2. This is the first time somebody can be seen going about their day, and the
   demo set comes with it.
4. **persons-saved:** the section of the save, the restart cases, the desk's request.
5. **characters-as-persons:** after task/leave-and-rejoin and 4.
6. **persons-on-facets:** looking at a piece on the new ground, once that is on main. If it is there before 3 begins, 3
   is built on it and this falls away.
7. **one-day-measured:** the measurements, the phases in the shared world, and the owner's look.

## What could still go wrong

- *A slot taken again within its hold.* Read by two of us and a reviewer, not run. If a client does mix up two bodies,
  the person waits out the hold, and somebody who comes back within a second would see them come late.
- *Ways that cross.* Each way has its own pieces, so 64 ways through one door are looked at 64 times. If slice 7's ways
  share most of their length, they should share their pieces.
- *The start.* Its time is estimated from the hordes' reads, which stay close together. A way goes across many chunks,
  and each new one may cost more.
- *The new ground.* The figures here are today's ground's, and none of them carries over.
