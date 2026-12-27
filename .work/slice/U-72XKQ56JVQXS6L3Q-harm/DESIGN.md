# Design: harm

How a blow has a consequence for whoever it hits. What the owner answered on 2026-12-27 is marked "owner" and binds.
What is marked "ours" a review may change. Numbers of content's are first guesses. Nothing here has been built or
measured.

## The shape in short

- **One health for all:** whole, wounded, down, dead. A row holds it with the moments at which it changes by itself. One
  function writes it, for persons, players' characters and every cause.
- **You aim and fire yourself.** The server puts the others back to where the shooter saw them, by 8 ticks at most, and
  casts the line. Spread and result are the server's alone. The client shows flash, sound and kick at once.
- **A mob plants its feet, reaches, and then holds.** The reach is told as it starts and lasts long enough to step
  aside. The hold is a rule in the shared step, so client and server run the same one, and nothing jitters.
- **One clock for each victim** says when holding mobs wound, however many there are.
- **A demand is a key.** A person answers by content's rule and at once. A player gets the choice and decides.
- **Down is a few minutes in which anybody with medicine can help.** Then comes the milestone's end, and the row is the
  body.
- **Unseen fights use the seen ones' numbers.** The odds of a hit are worked out from the same spread and the same box.
- **Work is bounded by counts in each tick.** What is over a count waits a tick, in a fixed order.

## Health

Beside each person's and each character's row are 32 bytes: `health` 1, `fired` 1 (rounds since the last reload), spare
6, `changed` 8 (when it last changed), `until` 8 and `weak_until` 8. `until` is when a wounded one is whole again, when
one who is down is dead, and when a body goes, or "not yet" while its chunk is held. Weak is no fifth state: somebody
weak is wounded and has `weak_until` ahead of them. All moments are game ms and never ticks (L-GX5ZKLXHTUFOKJFP).

**One function writes it:** `hurt(who, cause, at)`, for a blow, a shot, a hold, and later a fall or hunger.

| Before | A blow makes it | By itself, at `until` |
|---|---|---|
| whole | wounded | |
| wounded, weak or not | down | whole |
| down | dead | dead |
| dead | nothing | the body goes |

- *Wounds heal by themselves and never kill later* (owner). A second blow is what puts down.
- *Being wounded costs pace,* a percent of content's in the shared step: 80, and 70 while weak. From 5.0 m/s that is 4.0
  and 3.5, and the base game's zombie walks 3.0. So a wounded one gets away (owner). The loader refuses a content whose
  wounded pace is no more than that of a mob that holds.
- *Medicine* is an item with `heals_ms`: it takes that off `until`, once for each wound. First guess: a wound takes three
  game days, medicine leaves one. Using it is an exchange by the way "used up".
- *Hunger and the like:* a need's level may have `heals_percent`, by which a wound made at that level takes longer. It
  does nothing else to a blow (ours). A need can call `hurt` in a later game, and stops where every cause stops.

**Blows on one tick.** They are gathered first, and settled in the harm step in the order of the victim's number, then
the striker's. All of a tick's strikes are judged on the state before any of them, so two who shoot each other on one
tick both hit. Each victim changes by *one* step on a tick, whatever hits.

**The guard** (ours). After a change no blow counts for a moment: 0.5 s after a wound, 3 s after going down, in seconds
of play and kept in game ms. Without it a volley would go from whole to dead before anything is seen. A blow inside it
is told and shown, uses its round and its deed, and changes nothing.

**Who is dead, and when:** whoever `hurt` made so, on that tick. `end` runs in the same step, so no table ever holds a
dead person who still has a job. If more end on one tick than have room, the rest are still down (see Budgets). One
whose time runs out ends in slice/reasons' order of a millisecond, as a due moment of their row.

**An absent character** has its floor in this function and nowhere else: `wounded` is the lowest it goes. It holds for
every cause and is counted by cause. One who is left alone (slice/away) isn't touched at all. PLAN.md's check over
thirty days takes this one line out and has to fail.

**Mobs** have a count of blows and no states: a kind's `bears`, 2 as a first guess, where an arm's-length weapon counts
1 and a gun 2. It lies in the mob's own table. A mob that folds comes out whole again (D-VBGHA6VMZZCGBCYK).

## Weapons

Content gives an item a `weapon`, one of two kinds. It is shared content, so client and server read the same.

| Field | Arm's length | Gun | First guess |
|---|---|---|---|
| `reach_m` | how far | how far a shot goes | 1.6 and 60 |
| `interval_s` | between two strikes | between two shots | 1.0 and 0.4 |
| `windup_s` | until the blow lands | none | 0.2 |
| `blows` | what a mob takes from it | the same | 1 and 2 |
| `uses`, `holds`, `reload_s` | | the item it fires, how many before a reload, how long that takes | 6 and 2.5 s |
| `spread_deg` | | at rest, walking, and added by each shot | 0.4, 2.5, 1.2 |
| `settles_s`, `kick_deg` | | how long the added part takes to go, how far the view is thrown up | 0.8 and 1.5 |
| `heard_m` | | how far it is heard, one more radius for `server/src/hearing.rs#loudest` | 80 |

**Rounds are goods.** A shot uses one up by an exchange, in the step that fires it. If none is there it doesn't fire,
and that is the whole of "empty". `fired` only counts towards the reload, which moves no goods. So nothing is lost when
a weapon is put away, or by a crash. Taking another weapon in hand makes the count full: it wants a reload.

**What a client sends.** Aiming is a key that is held, one more bit of the input's keys, whose byte has room
(`core/src/protocol.rs#KEYS_NAMED`). An *act* goes in the input of its tick, as a build does: strike, demand, or reload.
It has a kind and `saw`, 1 byte, and the look, 6 bytes, quantised as for a build (D-WCYUPM2IJV7XZDQD). So 7 bytes, on a
tick with an act only. It takes a tick of its own and is never merged with another (`core/src/net/server.rs#Input`).
The client shows flash, sound, kick and the own strike from the click, at once (D-XBNNKJR7UBBUIRZK). Whether interval,
reload and rounds allow the act is worked out by both by one shared rule, and the server's word counts. Where the shot
goes inside the spread, what it hits and the wound are the server's only. A refused act cuts its clip short, as a
refused build does. The spread comes from the world's secret seed, the actor and the tick. A client can't know it, so it
can't aim against it. Turning off the kick gains little, as the spread grows on the server. **A computer-run shooter**
uses the same line, the same box and the same spread, and may aim beside its target by an angle of content's, `aims_deg`
(owner: no other rule for hits).

## Hitting a moving body over a slow link

**The line.** From the shooter's eye as the server has it on the act's tick (`core/src/protocol.rs#told_position`, as
for a build), along the act's look, turned by the spread. It ends at the first solid block. Of the bodies before that,
the nearest is hit, a friend too (owner). A body is its habitus's box, 0.7 by 1.8 m for a zombie. No place on it counts
more than another (ours).

**The server goes back in time for bodies, by 8 ticks at most, 267 ms** (ours).
- `saw` is the tick at which the client drew the others, as ticks before the act's own, 0 to 8. More counts as 8.
- *What it has to cover.* An input is stamped with a lead of one round trip and a tick
  (`core/src/predict.rs#lead_ticks`). On the test link, 50 ms each way, that is 4 ticks. What is drawn is eased
  (`capi/src/remotes.rs`) at 12 a second, which lags by 83 ms, 2 or 3 ticks more. Together 6 to 7 of the 8.
- *What is kept:* place, incarnation and whether it stood, 16 bytes for each slot and tick. 9 ticks of 512 slots are
  73,728 bytes, 72 KiB, taken at the start. A slot that had another occupant then is no target.
- *Blocks and doors aren't put back.* The line asks the ground as it is on the act's tick. A door that was shut
  meanwhile stops the shot, and one that was broken lets it through. Edits are told at once and to all, so the shooter
  sees it a moment later.
- *Somebody who is hit* may have got behind a corner already: by at most 267 ms, 1.33 m at 5.0 m/s. They are told the
  direction the shot came from. This is the price.
- *A worse link than that* has to aim ahead. The client says so by a sign once its lead is over the bound.
- *A lying client* can choose any tick of the last 8, for 1.33 m at most. It gains no line through a wall.
- *Strikes at arm's length* go back alike, once, on the tick on which they land.
- *What mobs and persons do* goes by where all are now. They see no picture that is late.

A far actor is drawn in an older pose (D-YZQBGPZWBIGG2DPM), but its place follows every frame. As the box goes by the
place alone, that changes no hit. A drawn arm can be missed and the box beside a drawn body hit.

**The ground along the line.** The sim holds ground near players only, so a long line reads voxels as the far zombies'
walk does (`server/src/sim/reduced.rs#Ground`). 60 m cross some 240 voxels.

**How it is measured.** A recording client writes for each act where it drew the target. A shot counts as *right* if
server and picture agree on hit or miss with the spread at 0. The target walks, runs and turns, at 10 and 30 m, with no
link, on the test link (50 ms and 2 % loss each way) and at 150 ms each way. Written before the run: 95 % right on the
test link, 99 % without one. The same recording is scored with 0, 4 and 8 ticks, so the bound is chosen by figures.

## A mob that reaches

Content gives a kind a `grab`. Where it has none, the kind stands at its reach as today.
First guesses: `windup_s` 0.6, from the first sign until the hands close. `open_s` 0.4, how long they take whoever is
there. `within_m` 1.5 and `within_deg` 60, how far, and to each side of where it faces. `rest_s` 1.5, after a miss or
after it lost its hold.

**It begins** when its target, at the pace it has now, would be within `within_m` as the wind-up ends. So it begins at
1.5 m from somebody who stands, and at 0.6 × 5.0 + 1.5 = 4.5 m from somebody who runs straight at it. From then on it
stands with its heading fixed until the reach is over. It is a deed, told from its start with its age, as a bash is, and
the clip meets the wind-up by what is there (`core/src/actors/table.rs`, `MobState#input`).

**It takes** its target on the first tick of the open time on which that one is within reach, inside the angle, and with
no solid block between the middles of the bodies (`server/src/sim/states.rs#in_line`).

| Who | On the test link | Comes out |
|---|---|---|
| runs straight on | is at 1.5 m as the hands close | held |
| runs at it and turns aside after 0.25 s | sees it 0.17 s late, so 0.18 s are left before the hands close: 0.9 m aside, and 2.4 m ahead of it | clear |
| stands, and runs off after 0.25 s | the same 0.18 s, 0.9 m added to 1.3 m | clear |
| stands | is where it was | held |
| walks past at 2 m | is never within 1.5 m | clear |

The loader wants a `windup_s` of 0.5 at least: with less, nobody on the test link could answer what they see. At most
three have a player in hand or are reaching for them at once. The rest stand round as today. Who comes first goes by the
actors' order, as bashes do. A player let go can't be taken for 1.5 s.

## Held

**The grip is a part of the shared step's state** (`core/src/movement.rs#ActorState`): free, held, pinned or down, and
how far a push has come. All but free set the wish to go to nothing, and take away jump, build and ladder. A body in the
air falls, one on a ladder drops off it. Looking stays free, in every grip. So does striking while held or pinned,
unless one is weak or down. One mob holds, two or more pin.
- **Pushing off** is a key: the fourth value of the input's action, idle today
  (`core/src/protocol.rs#KEYS_ACTION_MASK`). It takes 0.6 s, counted in the step, so the client knows the tick on which
  it is free. The mob then stands still for `rest_s`. It isn't moved, so nothing pushes on the pile behind it.
- **Pinned** the push doesn't count. But every blow that lands on a holding mob makes it let go: the held one's own, or
  a friend's. With one left, pushing works again. So one who is alone has a way out as long as they can strike.
- **A friend** frees by a blow, or by pushing the mob off, which is the same key at arm's length.
- **A hold ends** also when the mob dies, folds, loses the line between them, or the victim ends or goes.

**Why nothing jitters.** A client runs ahead of the server's word by its lead. If a grip held from the tick on which it
is decided, each would pull the player back by up to 4 ticks, 0.67 m at 5.0 m/s. So a grip, and being freed by others,
*takes hold 6 ticks after it is decided*, and is told at once with that tick. Both sides change on the same tick of the
input. In the 0.2 s between the player slides on and can no longer get away; the mob turns with them. On a link worse
than 6 ticks the rest is one correction of a few ticks at the start, and none while it lasts. A push that ends by itself
needs no word at all.

**What it does to a held one** (first guesses): the first wound comes after 5 s if one mob holds and isn't pushed off,
and after 2 s if pinned. Each further blow takes 4 s, and 10 s on somebody who is down. There is *one clock for each
victim*. It starts with the first grip, and a second mob only shortens the first wait. So 3 or 30 wound alike: pinned at
0 s, wounded at 2, down at 6, dead at 16. Friends have 10 s before the last blow. That mobs go on at whoever is down is
ours. Content can turn it off by kind.

**Doorways.** Mobs and players still pass through each other (owner). A mob in a doorway holds whoever comes through, as
its reach covers a way 1 m wide. One behind the wall has a block between the middles and takes nobody. The player is
held where they are, so not inside a frame that wouldn't let them stand.

**Persons are held alike.** Their leg ends at that point, as for one who is stopped, and a new one begins there when
they are free. Hunters look for persons with a body by the same senses as for players. At most 16 persons are among the
looks at once, those nearest to a hunter first, and the hordes' lead sees the cost before it is merged.

**Judged with thirty and not with eight** (L-4GY3E24AXSQUKAF7): some 30 mobs round a player who stands and round one who
walks, at 40 starts. With a mob struck or pushed off each second, the crowd that was at rest has to stay at rest.

**From the backlog** (B-YHDP2UFC2B7ZGML2) this slice takes contact, the strike, the wound, and that one can't run
through a horde untouched. Bodies that stop one another, a crowd that slows without a hold, and mounds stay there.

## Demanding

**The key, while aiming** at a person or a player (owner). With a gun that is within 15 m, with an arm's-length weapon
within 3 m: `asks_m`, content's. Aiming alone asks for nothing. A content may have a reason for whoever is aimed at,
such as to step back or to say something, by the ask `aimed_at`. It moves no goods.

The act names no one: whoever the line meets is asked, judged as a shot without spread. It is a deed of the kind
`demand`, and is seen and told on as every deed (slice/word-of-mouth).

**One open demand for each victim.** The row has who asks and until when: 16 bytes for each of 8 players and 64 persons,
1,152 bytes. A second asker is refused with `busy` and makes no deed, so two robbers can't both be answered. The same
pair can't ask again for `again_ms`, a minute of play. If the asker goes, falls or stops aiming, it is over.

**What it asks for** is the purse only (owner): all of the item `money` the victim carries, by one exchange, marked and
witnessed as slice/word-of-mouth's `taking`. Money has size 0, so it always fits. An empty purse is handed over too, and
counts as paid (ours).

**A person answers at once,** between two calls of `advance`, and not in slice/reasons' turn, which can be seconds off.
Their role has rules in an envelope of its own, `Threatened`. It is what `Willing` reads, and also the asker's weapon,
the own one, how many stand by each side, both healths and the distance. The heaviest reason wins, as everywhere.
- `yields`: hands up, and the purse goes over one second later if they are still aimed at.
- `runs`: along the ways, away from the asker, to the nearest place content calls safe.
- `fights`: stands and strikes with what they carry, until nobody is in reach or a later question ends it.

Each reason has a line, said aloud (slice/use-and-ask), so one hears why. The same question is asked again after every
change of the own health, and when a mob reaches. A person who is alone and wounded can so give up in a fight. After
`calm_ms` without a blow, 20 s of play, the day goes on by the next turn. A blow also ends being at a work: the work
stays at its bench, broken off, by slice/making's rules.

**A player decides** (owner). They see who asks and for how much, and a key that hands over. To run or to fight they do
just that. After 10 s the question goes away, and nothing is handed over by itself. The robber sees hands up, or
doesn't.

**A person who robs** asks by a stop, `demand`, with the same act. What they do on a refusal is their role's rule. Once
paid they leave that player alone for the rest of the game day (owner): neither a demand nor a blow, unless the player
strikes first. That is one bit for each person and character, 64 × 272 bits, 2,176 bytes, saved, and cleared as the day
turns. So a payment shortly before midnight buys little.

## Down

- **How long:** five minutes of play as a first guess, 40 game minutes at the base game's factor of 8. Enough for
  somebody to be fetched.
- **What one can do:** look round, call for help aloud, and give up, which ends it at once (ours). A further blow kills,
  whoever strikes it (owner).
- **Getting up:** anybody at hand uses medicine on them (owner): `get_up` at the opening one gets by pointing at them,
  4 s, broken off if either is struck. They are then wounded with a new time, and weak for four minutes of play. Weak
  means no strike, no demand and no push. Nobody gets themselves up.
- **Being robbed:** whoever is at hand opens them as they would a sleeper (slice/away) and takes by the same exchange,
  up to what they can carry. That asks no demand, as nobody can answer. The deed is `taking`.
- **Persons help too:** a look about has the ask `down`, and a stop `get_up`. Whether anybody does is their role's rule.

## The end

Slice/rivals' `end(person, body)` is the one function, in its order. This slice adds players' characters and the body.
Pacts come with slice 14, works with slice/making. Here too go the open demand, the bits of "left alone", the grip, and
the hunters' looks.

**The body is the dead one's row.** It lies where they fell and keeps what they had. It is opened like somebody who is
down, and each good is there once, as it is one exchange.
- *It stays* while a player holds its chunk, and one game day after (owner). `until` is set when the last one lets go
  and cleared when one is back, so a restart changes nothing.
- *Then* goods go by the way `gone`, and the row is free. No other body pushes it out.
- *Its actor.* A person's body has the person's slot. A character's shares slice/away's 16 slots at the front. If they
  are full the nearest to a player are out, and the others keep their rows and their time.
- *A slot that changes hands* waits the 48 ticks of the told wire, as slice/one-day has it for folding. A death ends no
  actor: the same one lies down.

**Rows beyond one for each character: 16** (`capacity.bodies`, ours), so 272 rows, and 16 more holders in slice/goods. A
player who dies needs a free row for the next character. If there is none the join waits, says so, and gets in when a
body goes.

**A new character** begins as at a first join, at a place that content names, with the facing the client's walk takes
from its spawn (B-W4TQ5CVEYA62KRNH). The player sees how it ended, and presses a key. It is placed by the sim's own
relocation (`server/src/sim.rs#place`). Nothing of the old one goes over.

**Mobs' bodies** are actors that lie there, with ten game minutes by the same rule (owner). They hold a mob's slot, so
they are bounded: 40 in the first game, and then the oldest goes, even while a player is near. That is against the
owner's word that a body stays while its chunk is held (D-HQ4LCC5R2F3YULII), so the owner is asked. Of
256 slots, 8 players, 16 absent and 64 persons leave 168 for mobs. With 40 bodies 128 are left alive, which is the first
game's load of hunters. The loader works this sum out and says it.

## Somebody who leaves

Whether a character stays is open and with the owner. It is asked in **one place, the departure**
(`server/src/sim.rs#vacate_seat`), which calls one function with three answers. `hurt` keeps the floor in every case,
for it asks only whether the player is there. The default here is the first, as slice/away is written so.

| | Stays | Removed at once | Removed a minute after a fight |
|---|---|---|---|
| A dropped link, not yet noticed | still a player: struck, held, killed | the same | the same |
| Held | the hold ends, hunters let go of one at the floor | gone, the hold ends | stays held, and can die for that minute |
| Down | `until` stands still, and runs on at the return. Can be robbed and got up | `until` stands still, and nobody can reach them | dies if it runs out in the minute, else stands still |
| In a fight | can be struck down to wounded, and robbed | gone, a way to escape | struck like a player for the minute |
| Whole or wounded | lies there, robbed, never killed | comes back as it was | after the minute as "at once" |
| PLAN.md's check over 30 days | valid | trivially true | valid after the minute; the minute is played, not away |

In a fight means: a blow given or taken, a grip, or an open demand within the last minute of play. The third answer
needs that moment, 8 bytes in the actor, and the word "away" to begin only after the minute. Somebody down who stays: a
further blow doesn't kill them, by the floor. They stay down.

## Fights nobody sees

**Persons against persons.** A fight is in the two rows and not in the bodies: who strikes whom, and when next. The
clock of slice/reasons runs it. When a strike is due:
- *Both have a body:* it goes as an act into the harm step, with line, box and spread, and can hit whoever stands there.
- *Otherwise:* it is drawn, by `chance` from the world's secret seed (slice/reasons), against the odds of a hit.

**The odds come from the same numbers.** At the start, for each weapon and each metre up to its reach, the loader lays
256 fixed points over the spread and counts how many meet the box. So nobody writes odds beside a weapon, and they can't
drift apart. A person aims `aims_deg` beside in both. What a draw can't know is a post in the way. Unseen, a line is
clear if both are on one piece of a way or at one place, and else there is no strike. Bodies that come out or fold in
the middle of a fight change it from the next strike on. Where only one has a body, the draw decides and the body shows
its side. That can only be at the edge of what is held, 96 m from any player, or when no slot was free.

**Persons against mobs.** With a body, a mob reaches for them as for a player. Without one nothing walks there, so
content gives a way `meets`: how often by day and by night for each hundred metres. It is drawn once for each piece that
is begun without a body, and never for one with a body, so nobody pays twice. What a meeting does is drawn too: with a
gun two rounds are used and 97 of 100 end without a wound, without one they run, and 95 of 100 do (first guesses). A
meeting makes one step at most. So only one who is wounded already goes down by it.

**Alike within bounds.** The same fight runs 4,000 times seen and 4,000 times unseen, with other seeds: gun against gun,
gun against knife, two against one, at 5 and 20 m on open ground. Written before the run:
- Share of each outcome (nobody hurt, wounded, down, dead, ran, gave up): 5 points of 100.
- Rounds used, mean: 10 %. Time to the end, median: 20 %.
- Meetings, wounds for each hundred metres, against a seen way with content's own number of mobs on it: half to double.

The standard error between two shares is 1.1 points at most, so 5 is no accident. The last bound is wide, as a seen
street has a horde one day and none on another.

## A thing across a way

A placed thing may have `bars`: roles, and whether only those who aren't on foot (the milestone's "Barred for some"). It
names the piece of a way it lies on.
- *Whoever isn't named* passes, as if nothing were there. A player walks round it or over it, by the ground.
- *Whoever is named and knows* sets out by the shortest way without that piece. If there is none they don't set out.
- *Whoever is named and doesn't know* goes, is held at the piece, and then knows. Their errand is chosen anew there.
- Knowing is one bit for each person and such thing, 64 × 32, 256 bytes. It comes by being held or by a word, and goes
  when they pass there and it is gone.

It is a stop in the row's clock, so seen and unseen come out alike to the millisecond.

## The wire

**An actor's record** goes from 36 bytes (`core/src/protocol.rs#ACTOR_BYTES`) to 37. The new byte tells the others
health 2 bits (whole, wounded, down, dead), aiming 1, hands up 1, held 1, hits taken modulo 4 for the flinch 2, and has
1 idle, which is 8. The deeds `shot`, `strike`, `reach` and `push` stand beside the four tags there are, for one more
bit of the deed's kind byte, where slice/away takes one too (D-WVI7RZ4E2DOVIKAN). In 1,536 bytes there is then room for
41 records and not 42, before the header. That others are weak isn't told: they look wounded. Bodies of the dead rank
last (`server/src/actors.rs#rank`).

**One's own state** is 3 bytes in the header, only for whom it is: grip 2 bits, push in ticks 5, ticks until the grip
takes hold 3, health with weak 3, rounds until the reload 5, idle 6. That is 24. Moments ("whole again in two hours") go
on the control stream when they change. A shot's result is told to the shooter alone, as a build's outcome: nothing,
ground, or a body. Others work out the line of a shot from yaw and pitch, and it is only to be looked at.

**What poses have to meet,** for the looks lead:

| Pose | Touches | Lasts | Seen from |
|---|---|---|---|
| reaching | nothing yet: both hands forward at the height of the chest, open to 1.5 m | 0.6 s and 0.4 s open | 1.5 to 5 m, from the front, by the one it is meant for |
| holding | the hands on the victim's upper arms, from any side, up to three at once | until pushed off, seconds | the victim's own eyes, under 1 m |
| being held, pushing off | the forearms against the holder's chest | 0.6 s | own eyes, and a friend at 2 m |
| lying, down | back and one hand on the ground, on a slope too. The head can turn | minutes | a helper kneeling at 0.5 m |
| lying, dead | the ground with the whole body, without moving | a game day | 0.5 m, by whoever opens it |
| getting somebody up | a knee on the ground, the hands at their chest | 4 s | 2 m |
| hands up | nothing. Both open hands above the shoulders, to be told from reaching at 15 m | to 10 s | 3 to 15 m |

Until they exist the clips of today stand in, tilted for lying. A horde at arm's length is over its limit on screen
until a new mob comes (B-P7NVUMM65PAO6QLC). Flash, blood or dust at arm's length come on top, and are agreed first.

## Budgets

**Work in a tick is bounded by counts,** as for the hordes that come out (D-4GUZFDUFPUG3O4KZ), and no clock is read. At
most 4 shots, 16 strikes that land, 16 reaches that ask for a line, 4 ends and 4 persons who answer a threat. The rest
wait a tick, in the order of tick and actor. Whoever would end stays down until a tick has room. An act that waited is
judged by the tick it saw, but never more than 8 back from now. Eight players with a gun of 0.4 s come to 20 shots a
second, two in three ticks. A guess to be measured: 4 lines of 240 reads at a quarter of a microsecond are 0.24 ms. We
don't say what is left of the 8 ms, for the whole load on the new ground hasn't been run. Our own limit, written before:
**harm adds 0.5 ms at most to the tick's p99** in the load scenario on the reference machine, with the same run before
and after, 128 hunters round 8 players, all holds in use, and a shot from every player as fast as it goes.

| Table | Rows | Bytes | Saved |
|---|---|---|---|
| health | 64 + 272 = 336, of 32 | 10,752 | yes |
| left alone for the day | 64 × 272 bits | 2,176 | yes |
| what is known of things across ways | 64 × 32 bits | 256 | yes |
| fights between persons | 32 of 32 | 1,024 | yes |
| | | **14,208** | |
| places kept | 512 × 9 of 16 | 73,728 | no |
| open demands | 72 of 16 | 1,152 | no |

An open demand is over after a restart, and so is every grip. The 16 more character rows grow the older slices' tables
too; step 1 says by how much. `FORMAT` rises with each step that adds a table.

**When something is full:** character rows, and the player who died is told to wait. Slots of the front, and the
farthest body has no actor. Mobs' bodies, and the oldest goes. Fights, and the person who would begin one runs instead.
Hands on one victim, and a further mob stands. The exchange's stacks, and a taking is refused as anywhere; a shot needs
none.

## Tests

- **Health:** one table of cases for person and character, each cause on each state. Two, three and thirty blows on one
  tick, in every order: the same end. The guard's edge, a tick before and after.
- **The end** with every table full, for giver, taker, debtor, creditor, target of a job and holder of a post. The book
  balances, and slice/rivals' walk over every table finds the number nowhere it must not be.
- **Never while away:** thirty days, each cause, and the tick before, on and after the departure. A hunted one comes
  back alive; one whose link moves to a new session is still hunted. With the floor out it fails.
- **Bodies:** two who take one good on one tick; a restart in the middle of the day after; as many bodies as rows, then
  a join that waits and gets in.
- **Aim:** the recordings above. A door shut and a wall broken between seeing and firing, a slot that changed hands, a
  friend in the way, a client that says 200 ticks.
- **Hold:** the five cases, with 0, 50 and 150 ms each way, in a doorway, on stairs, on a ladder, in the air. The
  corrections of a held player are counted: one at most at the start on the worst link, none after it.
- **Thirty round one,** as above: wounds come by the clock and no sooner, and what was at rest stays at rest.
- **Demand:** two on one tick at one victim; the asker who goes; again too soon; the purse emptied meanwhile; paid, and
  met again before and after midnight, with a restart between.
- **Across a way:** by role and on foot; one who knows and one who doesn't, seen and unseen.
- **Played by the owner:** one robbed alone on an empty road; one of two down, on a poor link; a crowded doorway.
- **Planted faults:** a second function that writes health, odds beside the spread, a clock for each mob, a grip without
  its delay, a demand by aiming alone. Each has to be caught.

**It is disproved if** a held player on the test link is corrected while held; if fewer than 95 of 100 shots are right
there with 8 ticks; if thirty mobs wound faster than three; if seen and unseen lie outside the bounds; or if the tick
grows by more than 0.5 ms.

## Steps

Each is one merge that builds and passes, with its own part of the save.

1. **health-and-end:** the row, `hurt`, healing, down, the end for characters, bodies, the new character. An operator's
   command strikes. After slice/goods, slice/one-day, slice/rivals' step 3. *Seen:* one is struck down, dies, lies
   there, and comes in anew.
2. **strikes:** weapons, rounds, the act, the places kept, mobs and players as targets, mobs' bodies. After 1. *Seen:* a
   shooting ground with moving targets and a slow link.
3. **holds:** the reach, the grip in the shared step, pushing off, the clock. After 1; a friend's blow needs 2. *Seen:*
   thirty in a yard and one in a doorway.
4. **got-up-and-robbed:** medicine, the opening on somebody down or dead, taking. After slice/use-and-ask,
   slice/word-of-mouth and slice/away's step 4.
5. **demands:** the key, the player's choice, `Threatened`, yielding and running, the day's bit. After 2 and
   slice/reasons.
6. **persons-fight:** persons who strike, seen and unseen, the odds, meetings, mobs that hunt persons. After 3 and 5.
7. **across-a-way:** things that bar. After slice/reasons and slice/word-of-mouth, and needs nothing of the others here.
8. **harm-measured:** thirty days, pairs, load, the owner's course, decisions to record.

## What it asks of others

- *The engine's lead,* before step 1 is begun: the grip and the pace in the shared step, the fourth action, the bytes on
  the wire, 6 ticks of delay, persons among the looks, and mobs' bodies in slots.
- *The looks lead:* the poses, in the order reaching, holding, lying, hands up; what flash and hit may cost.
- *Slice/away:* one function at the departure, and hunters that stop at the floor, as PLAN.md's section 10 has it.
- *Slice/one-day:* a body that lies, and a leg that ends where somebody is held.
- *Slice/goods:* 16 more holders, and `die` for played persons. *Slice/making:* a blow ends being at a work.
- *Slice/reasons:* the envelope `Threatened`, asked out of turn, and the asks `aimed_at` and `down`.
- *Slice/word-of-mouth:* the deeds `demand`, `blow` and `killing`. Whoever is struck and lives has a word of it.
- *Slice/use-and-ask:* pointing at somebody who lies, and `get_up`.

**Records that change** with their step: D-HQ4LCC5R2F3YULII (the times, the bound on mobs' bodies), D-PEN2IMC2LDAPWBO2
(the floor), D-WVI7RZ4E2DOVIKAN (the record's bytes). New: the 8 ticks back, the grip in the shared step, one health.

## What was weighed and turned down

| Instead | Why not |
|---|---|
| No going back: aim ahead of what one sees | at 5.0 m/s and 6 ticks a target is 1 m beside its picture, more than a body's width |
| The client says whom it hit | a changed client hits everybody. The server decides (D-B55FU43Y54ZJ5EEM) |
| Putting blocks back too | a table of edits by tick, for a door shut in a quarter of a second |
| Hit points | nobody can say what 40 of 100 does, and the owner chose one wound and one more |
| The server alone holds a player | every held player is pulled back at each word, for as long as it lasts |
| A clock for each mob | thirty mobs kill in a second, and what one can do no longer counts |
| Persons' fights always drawn, seen or not | a second rule for hits, and a player in the line is never hit |
| A shove that moves the mob | a push in a pile goes on through all of it |

## What can still go wrong

- *A reach may be dull or unfair.* Everything hangs on 0.6 s. The owner plays 0.5, 0.6 and 0.8 before it is set.
- *Easing may be more than reckoned.* Then 8 ticks are short, and step 2's figures show it before anything stands on it.
- *Two robbers with guns* put a player down in half a second. Only the guard is against it.
- *Persons who go down unseen* may die too often, as nobody comes. The long run counts deaths for each month, and
  content sets a target.
- *Hordes that hunt persons* leave the players alone and empty a place in one night. The 16 looks bound the work and not
  the deaths. The step's long run has a horde beside a place.
