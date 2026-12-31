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
bound for, the way they are on and in which direction, `at_um`, how far they are from the way's first point, and one of
three states:

| State of a trip | Where they are | How it ends |
|---|---|---|
| **going**, since a time | `at_um`, and on from there by (now − since) × pace ÷ the game time factor, never past the way's end | they arrive, or can't enter the next piece of the way and are held |
| **held**, since a time | at `at_um` | nothing keeps them from the next piece, or content's `gives_up_after` passes |
| **given up**: "no way through" | at `at_um` | the next step of their day |

`at_um` is where they were at that time. **Whatever changes a trip's state, direction or way writes both anew:** the
moment, and where they are at it. Lengths are whole micrometres and times whole game milliseconds, rounded down. A pace
is content's metres a second, as somebody watching sees it.

Name, look, health, `numbers`, the why and the errand come with the slices that read them, each with its `FORMAT`.

## The step by game time

`society::step(row, content, ways, from_ms, to_ms)` takes a row from one moment to a later one. It reads no ground, no
player and no tick. Of the ways it asks one thing: which is the next piece ahead that can't be entered.

**At `from_ms`,** as the ways may have changed since the last call, whoever is held and isn't kept from the next piece
any more goes on. So does one who is in the last piece already, as content may have changed the way since the save. They
walk what is left of it, and arrive at once if nothing is. Whoever goes goes on in any case, as only entering a piece
can be barred.

**Then one event after the other,** each at its own millisecond, until `to_ms`:

1. *Their trip.* Whoever goes comes to a piece they can't enter, and is held on the last micrometre before it. Or they
   come to the end of the way. There the next one begins, or they have arrived. Whoever is held gives up when the time
   is over.
2. *Their day.* They take up each step as its hour comes, also when it is the one they have: whoever has given up tries
   again when the same step comes round. Content gives a role up to 64, each from its own hour, at `home`, `work` or a
   named spot. **Days come in a cycle** of content's length, up to 16 and one if it says nothing. A step may name the
   days of it on which it holds, and holds on all of them if it doesn't. Which day it is follows from game time, the
   world's first being day 1, and isn't saved. The loader refuses a cycle of no days, a day that the cycle doesn't have,
   an empty list of days, two steps at one hour of one day, more than 16 on one day, and a role without a step.

At one moment the first comes before the second. A call takes the hours after `from_ms` and up to `to_ms`, so none
is taken twice or left out between two calls. A way is at least half a metre long and a day has at most 16 steps,
so the events come to an end. As long as the ways stay as they are, how often the step is called makes no difference: a
tick calls it for its own time, and a run of thirty days once an hour with ways that are all free. The milestone's long
runs stand on that.

**An event that should have been earlier than `from_ms` happens at `from_ms`.** That only comes up when content was
changed between a cut and a start: a faster pace, a shorter way, another hour. In a running server nothing is ever
overdue. For the day it is asked once, as the server starts: whoever has another step than the clock is at takes that
one up at the moment the rows were stepped to. The clock is at the last step whose hour has come, counted back through
the cycle, so there is one on the first morning too. Once steps can have a rule, slice 4 holds the one last asked about
against the clock instead.

**Taking up a step of the day** goes by its spot first and by the state second:

| Their state | The same spot as before | Another spot |
|---|---|---|
| at a spot | only the step changes | the first way towards it begins |
| going | only the step changes | they go by the end of the way that makes the whole trip shorter; if both do, on |
| held | only the step changes. The time held runs on | they turn |
| given up | they go again from where they are, and are held anew if they still can't enter the next piece | they turn |

*Turning* leaves them where they are at that moment. They go the other way from there.

## Ways

Content draws a way between two spots as up to 64 points, each with x, y and z in metres. It is walked in both
directions. Its length is the sum of its parts, measured across and not up. The loader refuses a way shorter than half a
metre and a person two of whose day's spots have no ways between them. The next way from any spot to any other is worked
out at load: the shortest, and by the order of keys among equals.

**A way is cut into pieces.** A piece is a stretch along which the box of a body stands over the same columns of voxels.
So it ends at each bend, and wherever an edge of the box crosses a voxel's edge. The edges are those the engine's own
collider goes by, a skin of 1 mm inside the box (`movement.rs#layers`), up as well as across. That is 4 to 6 pieces a
metre. All along a piece a body fits and is borne at the same height or at none, so one look says it for each place on
it. Only the rounding of the collider's floats can differ, by a few micrometres at a piece's ends. *Every micrometre of
a way belongs to one piece,* so nobody is ever between two. For this the loader wants the persons' kinds to have one box
and one step between them. Another box comes when a game needs it.

`server/src/society/ways.rs` keeps for each piece where it ends, and the height a body stands at, if there is one: 8
bytes. How many there are follows from content, so the table is made once with the block.

**Looking at a piece.** Heights are the faces of voxels within a metre of the way's own height *at the middle of the
piece*. A piece that touches a spot goes by the spot's height. A body can stand at a face when no voxel over it is solid
in any of the columns, as high as the box is, and one right under it is. If there are two such faces, the nearer to the
way's own height counts, and of two equally near the upper one. So it doesn't matter from which end one comes, nor what
lies before.

**A piece can't be entered** when it has no such face, or when both it and the piece one comes from have one and they
are more than a step apart, up or down.

Whoever is in a piece can always walk on in it and leave it. So one who can't go on can turn, whatever happened to the
piece they are in. *At a spot* the last piece of each way that ends there stands over the same columns and goes by the
same height, so these pieces are alike in everything. Whoever stands in one stands in all of them, and changing the way
there enters nothing.

**When it is looked at:**
- *At the start,* all of them, with the save's edits on the ground and before anybody is let in. Each way that can't be
  walked from one end to the other gets a line in the log, with the metre and the place, and a count in the stats. It
  isn't refused, as ground may be laid later.
- *When a voxel changes that the look read:* any in its columns, from a layer under the lowest height it tried to the
  top of the box at the highest. `set_voxel` writes the voxel down. The persons' part of the tick finds the pieces, by
  boxes: the ways', those of their straight parts, and then the pieces'. It looks at **all of them before anybody
  steps**, so nothing ever waits. A step between two pieces is worked out from their heights when somebody asks.

Content caps how many voxels a tick changes (`sim.rs#tick_edits`), and the list has room for as many: what mobs broke in
the last tick, and what the desk and the players change in this one. If it is ever full, which only an edit from outside
a tick's requests can bring about, every piece is looked at. In the base content they are the desk's 22, a build for
each player, and what mobs break. What a look reads is remembered for the tick, as the reduced tier does, so 64 ways
through one door are read as one place.

| Reads | Count (estimated) | Time |
|---|---|---|
| One piece alone | 4 to 9 columns, 5 voxels each on level ground and 10 at worst | |
| One voxel changed, however many ways go by | the columns within a metre, some 25, so up to 250 | up to 0.07 ms, and 0.04 ms to look at 500 pieces |
| The most a tick changes in the base content, each at a place of its own on some way | up to 10,000 | up to 3 ms, most of it the desk's |
| At the start: 64 persons with 120 m of ways each | 31,000 to 46,000 pieces, up to 370 kB; 30 to 60 new voxels a metre, so up to 460,000 | up to 0.2 s with the looking |

**A restart changes nothing.** At the same moment of game time the rows are the same, bit for bit, as without it:
- *The ground.* Heights aren't saved, as they follow from the ground and content. What mobs break after the persons'
  part of a tick is looked at in the next one, before anybody steps, and a server that starts there looks at everything
  before anybody steps.
- *The moment.* The rows are saved with the moment they were stepped to, and the first step after the start goes on from
  there. It can lie before the clock the save has: when a tick overran, the clock counts the periods it missed
  (`sim.rs#Clock::end`) before the cut is made.

The clock itself loses less than a game millisecond at a restart, as the save has it in whole ones
(`storage/writer.rs`). So the same moment may come a tick later than without the restart.

**The author draws a point** at each bend, and wherever the ground lies more than a metre above or below the line.

Slice 7 gets its ways from buildings' plans and the map's roads, and fills the same type.

**On the new ground** a height is no voxel's face and may differ along a piece, and squares of the map aren't all there
at the start. Looking at a piece is one function, and its version for the new ground is a task of its own once that
ground is on main. It decides what holds for a piece whose square isn't there. If nobody could enter it, somebody far
from every player would stand still for days. The nearest answer is to look at the ground when the map is built, and at
the start only at what the save has changed.

## The body

`server/src/sim/bodies.rs`: for each person run by rules at most one body, in an array beside the rows. So two bodies
for one person can't be written down. A body is an actor of the person's kind. It holds nothing of its own but the tick
it came out on, and isn't saved. What is in its hand is read from the row whenever it comes out, as a new actor's hand
is empty.

**It comes out** when the person is within the interest and `come_out_margin_m` (4 m) of a seated player's actor, across
and in height. **It folds** when it is farther than the interest and `fold_margin_m` (24 m) from all of them, and has
been out for longer than a freed slot is held (see "A slot of their own"). The loader wants the second margin larger
than the first. Everybody run by rules is looked at on every tick, after the players have stepped and before anything is
told. So whoever joins, comes back or is moved finds everybody there on their first tick, and no case needs a rule of
its own.

**Where it stands** follows from the row and the ways on every tick: across where the clock has the person, and at the
height of the piece they are in, or at the way's own if that piece has none. *Going,* it faces along the way with their
pace as its speed. *Held or given up,* it faces the way they wanted to go, and *at a spot* as content's spot says, both
with no speed, as a client carries an actor on by the speed it was told (`capi/src/remotes.rs#Carry`). It reads no
ground, so coming out costs no more than going on, and it can't come out late.

**In a block or in the air** a body stands only when the ground changed where the person is, and it walks out of it when
they go on or turn:
- somebody broke the floor under them
- the desk put a block into them
- a player who came into reach in this very tick built there before the body was out. Any other player's block is
  refused
- content moved the way since the save

If play ever breaks floors on ways, the first one needs an answer.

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
- Within one horizon a slot then has two bodies at most. The wire tells 16 incarnations apart
  (`core/src/protocol.rs#INCARNATIONS`).
- A late word or departure of the old body has a tick at or below the slot's newest, and the client drops it.
- If every departure was lost, the client still sees another incarnation and draws the new body for the old one. For the
  same number to come round unseen, a client would have to miss 16 stays in a row, some 26 s of words. Even then it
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
another does too. Nothing a player sees changes: a character still leaves the world with its player, and goes on doing
so (the owner, 2026-12-28).
- *While a player is seated* their actor is what is true, and the cut writes it into the person's row, whose doing is
  then a place and a facing, as it does into the character's today (`Sim::capture`).
- *Who goes takes both rows:* replacement at a full table, and the operator's removal (`operator.rs`), which is how a
  full table is freed (D-U5OHKI2VEOLJ6MUD).

It is its own task and comes after the persons' section of the save. It changes the functions of D-G7T6KRHCL4YTRXLC
(`admit`, `vacate_seat`, the claims in `characters.rs`). A character held for its player is passed over when one is
replaced (`Characters::replaceable`), and so is its person's row. Slice 2 needs this task, since players own goods as
others do. Nothing else in this slice waits for it.

Whole micrometres can move a returning character by half of one. That is far under the skin that keeps a box off a face
(`movement.rs#SKIN`), and hordes' places are kept so already.

## The save

`FORMAT` rises by one with the persons' section: the moment the rows were stepped to, the next number, how many, and the
rows in rising order of their numbers. The cut copies the rows and needs nothing from the bodies or the ways. A second
rise comes with the characters.

The reader refuses a save, and names the row and the content field to raise or restore, when:
- there are more rows than places, or a number is out of order or not below the next one
- the moment they were stepped to is later than the save's clock, or a row's `since` later than that moment
- a kind, role, step, spot or way drawn by hand isn't in content, or two spots of a person's day have no ways between
  them any more
- a character names a person that isn't there, that rules run, or that another character names, or a person a player
  runs has no character

Structural are the names of roles, each role's steps by count and order, each spot with its key and place, and each way
drawn by hand with its key and two spots. Ways that slice/spots makes from the world have no key, and its DESIGN.md says
what a save does with them. Hours, the days of the cycle, paces, margins, times, how a spot faces and the points of ways
are tuning. `at_um` past the end of its way is cut to it. If a pace or a way changes while somebody is on a trip, they
are for once elsewhere on the same way.

These facts stand in `society.json`, a local file of the server, which enters neither of the two identities of content.
What is structural in it and the structural identity make the *save identity*. It takes the structural one's place in
the head of the save, and no client sees it (U-C5XC7PZUHGLMREWF's DESIGN.md, "Content").

Persons in content are for a new world, as `world.mobs` are. Each begins at the spot their day has them at.

## Where it runs in a tick

After the players' steps and before the hordes':
1. every piece that a changed voxel concerns is looked at
2. every row run by rules steps from the last tick's time to this one's. Ticks the server skipped are in that
3. bodies come out and fold, by where the seated players' actors stand now, and each takes its place

A client is told at the end of the same tick. What the desk and the players changed in this tick is looked at by then.
What mobs break later in the tick is looked at in the next one. Whatever puts mobs into the world before the joins has
to refuse while a seat is held for a player (D-G7T6KRHCL4YTRXLC). Bodies come out after the joins, and into slots nobody
else gets, so that rule asks nothing of them.

## The desk, the figures and the demo

- *The desk* gets one request, a person's row: doing what, where, bound for which spot, until when, held since when.
- *The stats* get bodies out, come out, folded, held and given up, pieces without a height and looked at, reads and the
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
| Three roles through two cycles of three days, one of them with a step on one day only and one with a day that has none, once a tick at a time and once an hour at a time | any difference, a step on a day it doesn't name, or somebody without a step |
| A role with one step, on one day of a cycle of three, given up the first time; the same with a cut in between, and with another day or hour for it in the content after the cut | no new try when it comes round, two for one hour, or a difference between a tick, an hour and nine days at a time |
| A day step on the millisecond of an arrival, in the middle of a way, while held, after giving up, for the same spot and for another, and at midnight; at each of them the piece ahead, behind and where they are closed and opened, and a ledge before and behind them, the first and the last piece of a way among them | an event missing, twice or in another order; a place that jumps; somebody in a piece that couldn't be entered; a time held that begins anew though they neither moved nor gave up |
| A way's last millisecond, with paces and factors that don't divide | an arrival one millisecond off the formula |
| A cut in the middle of a trip, saved and read, against the run that wasn't cut; the same with the cut after missed periods in which somebody arrives, gives up and takes up a step | any difference at the same moment of game time |
| The same with a faster pace, a shorter way and other hours in the content, for one who goes, one held and one who has given up, the way now ending before where they were, and a little beyond it | an event before the start, or one that never comes; an arrival before the rest is walked; somebody held who gives up at the spot they were bound for |

*In the sim's `Arena`,* on a laid course: a room with a doorway, a corner and a stair of one step:

| Test | Disproved by |
|---|---|
| Looking at pieces: level, a stair up and down, ledges of two voxels up and down, a hole, a low lintel, a doorway of one body's width crossed straight and aslant. The same on a sloping line. Each centimetre of the ways, and 10 µm inside both ends of each piece, is held against the mobs' own `check_standing` | a place where it is clear at the piece's height and the piece has none, or the other way round; a height or a ledge other than laid out by hand |
| A voxel set and taken at each place a look reads and just outside, one after the other, and the pieces held against a look at all of them | any difference |
| A day with a player beside each person, and the same with nobody near | any difference in rows or events, or a trip that doesn't arrive. The criterion allows 5 s |
| Each trip watched from 10, 40 and 90 m | a body in a block, off its line or above the ground, or a trip that doesn't arrive |
| A wall across a way at 5 m, watched and not; the player goes and comes back; the server stops and starts; the wall is taken down | a body or a row beyond the wall, `held since` that moved, no arrival or a second one, one not later by the hold |
| The same wall left standing | giving up at another time, or the day not going on |
| A block beside, before and behind somebody, by a player's rules; one put into them by the desk, and one by a player who joins beside them and builds at once, on the way and at a spot | somebody who enters a closed piece, or can't leave by a side that is free |
| As many voxels changed in a tick as a tick takes, by the desk, players and mobs, along 64 ways through one door and at as many places; the same with a tick skipped, and with a cut right after the mobs broke something | anybody who enters a closed piece; a piece that differs from a look at all of them; after the start, any row that differs |
| A trip over two spots without a stop, with the ground at the first closed, opened and raised as they come | somebody in a piece they couldn't enter, a height that jumps by more than a step |
| 1,000 times out and back, 64 persons at a time, at the shortest stay, while a full horde folds and another comes out | anybody without a slot |
| At every tick of all of these | a person with two bodies, a body without a row or elsewhere than its row, one that should be out and isn't |
| Every seat taken and 64 bodies of the player's kind beside a horde, none of them where a zombie would come out | another choice of any herd, another look of any hunter, another order among near players and hunters |
| The save with each of the reader's refusals | a save that loads, or a refusal without row and field |

*On the wire,* in the tests of the sender and of the client's state, which draws and lights what it was told: 40 rounds
at the shortest stay, each departure lost, one round a pump and several in one. Disproved by a person drawn or lit
twice, one still drawn when the time a lost departure may take is over, a body that is out and told and not drawn, or
one of somebody who is held or at a spot and is drawn moving.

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
  out, and one in which players and mobs change as much as they can, each at a place of its own on a way
- beside that load, with and without the bodies: how old a close hunter's word gets, at most 2 ticks more at the 99th
  percentile; and the last of the 64 is told within 1 s of the join
- the start with 8 km of ways: at most 1 s longer
- what a cut takes with 320 persons' rows, and with 1 MB more beside them. No limit is set: the figure is what later
  slices plan with

## Tasks

1. **persons-slots:** the range at the end of the table, the mobs' room, the three places. With no persons nothing
   changes. The hordes' lead sees the diff.
2. **persons-step:** content with `society.json`, rows, the ways and their pieces, `society::step` and its tests. No
   world needed. It can be built beside 1.
3. **persons-walk:** the ways looked at, at the start and after a change, on the laid course; coming out and folding,
   and the tests on the wire. After 1 and 2. This is the first time somebody can be seen going about their day, and the
   demo set comes with it.
4. **persons-saved:** the section of the save, the save identity, the restart cases, the desk's request.
5. **characters-as-persons:** after 4.
6. **persons-on-facets:** looking at a piece on the new ground, once that is on main. If it is there before 3 begins, 3
   is built on it and this falls away.
7. **one-day-measured:** the measurements, the phases in the shared world, and the owner's look.

## What could still go wrong

- *A slot taken again within its hold.* Read by two of us and a reviewer, not run. If a client does mix up two bodies,
  the person waits out the hold, and somebody who comes back within a second would see them come late.
- *Ways that cross.* Each way has its own pieces. If slice 7's ways share most of their length, they should share their
  pieces too, for the room they take.
- *The start.* Its time is estimated from the hordes' reads, which stay close together. A way goes across many chunks,
  and each new one may cost more.
- *The new ground.* The figures here are today's ground's, and none of them carries over.
