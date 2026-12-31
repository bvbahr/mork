# Design: harm

How a blow has a consequence for whoever it hits. What the owner answered on 2026-12-27 is marked "owner" and binds.
What is marked "ours" a review may change. Numbers of content's are first guesses. Nothing here has been built or
measured. Times that matter to the hand are given in seconds of play. Rows keep game ms, and the loader works those out
by the game's own factor: 8 in the base game, 16 in a game whose day is an hour and a half.

## The shape in short

- **One health for all:** whole, wounded, down, dead. A row holds it with the moment at which it changes by itself. One
  function writes it, for persons, players' characters and every cause.
- **You aim and fire yourself.** The server puts the others back to the tick the shooter's picture showed, by 8 ticks at
  most, and casts the line. Spread and result are the server's alone. The client shows flash, sound and kick at once.
- **A mob plants its feet, reaches, and then holds.** The reach is told as it starts and lasts long enough to step
  aside. The hold is a rule in the shared step, and each change of it is told before it takes hold. One clock for each
  victim says when mobs wound.
- **Down is a few minutes in which anybody with medicine can help.** Then comes the milestone's end, on the tick that
  decides it, and the row is the body.
- **Unseen fights use the seen ones' functions,** only without the ground.
- **What is let in is bounded, and never what was decided.** No blow, shot or end waits once it counts.

## Health

Beside each person's and each character's row are 24 bytes: `health` 1, `treated` 1, spare 2, `exposed` 4 (see "Fights
nobody sees"), `until` 8 and `weak_until` 8. `until` is when a wounded one is whole again, when one who is down is dead,
and when a body goes, or "not yet" while its chunk is held. Weak is no fifth state: somebody weak is wounded and has
`weak_until` ahead of them. All moments are game ms and never ticks (L-GX5ZKLXHTUFOKJFP).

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
  weak pace is no more than that of a mob that holds. A person's leg ends where they are and a new one begins there at
  the new pace, so no way already gone is reckoned anew.
- *Medicine* is an item with `heals_ms`: it takes that off `until`, once for each wound. `treated` says so, and a new
  wound clears it. First guess: a wound takes six hours of play, medicine leaves an hour and a half. Using it is an
  exchange by the way "used up".

**Blows on one tick** are settled together, in the harm step, in the order of the victim's number. Every strike at
somebody who has a body as the tick begins belongs there, whoever strikes. One at somebody without is settled in
`advance`, at its own millisecond ("Fights nobody sees"). All strikes of a tick are judged on the state before any of
them, so two who shoot each other on one tick both hit. Together they take each victim *one* step on, whatever hits. On
every later tick a blow takes it one more, from down to dead too (owner: whoever goes on hitting kills).

**In the order of a tick:** departures, joins, inputs with their acts, `advance` to the tick's ms, the mobs' step, the
harm step, bodies, what is told. The harm step casts the shots and lands the strikes, settles health, completes rescues,
decides grips, and calls `end`. In `advance` a health deadline comes first in its millisecond, before slice/reasons'
other lines. So whoever's time is over is dead before a rescue on the same tick, and a blow comes before one too.

**An end** is called once, on the tick or millisecond that decides it, however many there are. None waits.

**Whoever has left** is out of the world, at once and always (the owner, 2026-12-28), so nothing strikes, holds or hunts
them. Only time could reach them, and it stands still (slice/away): as somebody down leaves, `until` becomes *what is
left*, at the departure as at a cut, and at the return it is a moment again. A wound's time does the same. `hurt` asks
besides whether the player is there, and `end` does so for *a death*. If not they refuse, and count it, as no path
should lead there. An end without a body, by replacement or by the operator, is meant for whoever is gone and goes
through. The checks are tested apart. With the time running on, the test has to notice a death that was refused. With
the check taken out of `end`, one asked for directly goes through, and the test has to fail.

**Mobs** have a count of blows and no states: a kind's `bears`, 2 as a first guess, where an arm's-length weapon counts
1 and a gun 2. The count stops at `bears`, whatever a volley adds, and there the mob is dead. It lies in the mob's own
table and is saved. A mob that folds comes out whole (D-VBGHA6VMZZCGBCYK).

## Weapons

Content gives an item a `weapon`, one of two kinds. It is shared content, so client and server read the same. Bare hands
are one too, of the first kind: they wound nobody, but make a mob let go.

| Field | Arm's length | Gun | First guess |
|---|---|---|---|
| `reach_m` | how far | how far a shot goes | 1.6 and 60 |
| `interval_s` | between two strikes | between two shots | 1.0 and 0.4 |
| `windup_s` | until the blow lands | none | 0.2 |
| `blows` | what a mob takes from it | the same | 1 and 2 |
| `uses` | | the item it fires | |
| `spread_deg` | | at rest, walking, and added by each shot | 0.4, 2.5, 1.2 |
| `settles_s`, `kick_deg` | | how long the added part takes to go, how far the view is thrown up | 0.8 and 1.5 |
| `heard_m` | | how far it is heard, one more radius for `server/src/hearing.rs#loudest` | 80 |

**Rounds are goods.** A shot uses one up by an exchange, in the step that fires it. If none is there it doesn't fire,
and that is the whole of "empty". So nothing is lost when a weapon is put away, or by a crash. *There is no reload yet.*
The interval alone says how fast a gun is, and reloading can come later without a change to goods.

**What a client sends.** Aiming is a key that is held, one more bit of the input's keys, whose byte has room
(`core/src/protocol.rs#KEYS_NAMED`). An *act* goes in the input of its tick, as a build does: strike, or demand. It has
a kind and `saw`, 1 byte, and the look, 6 bytes, quantised as for a build (D-WCYUPM2IJV7XZDQD). So 7 bytes, on a tick
with an act only. It keeps its place like a build (`core/src/held.rs#applied_at`), so a seat has one act a tick. The
client shows flash, sound, kick and the own strike from the click, at once (D-XBNNKJR7UBBUIRZK). Interval and rounds are
judged by both by one shared rule, and the server's word counts.

**Lying,** a gun can be aimed, fired and used for a demand, from the lying eye (ours). While lying down or getting up it
can't, and a blow at arm's length can't in any of the three, as slice/prone has it. It waits for a pose that shows it:
whoever is aimed at must be able to see it.

**What is the server's only:** where the shot goes inside the spread, what it hits, and the wound. The spread comes from
the world's secret seed, the actor and the tick, so no client can aim against it. **A computer-run shooter** uses the
same line, the same box and the same spread, and may aim beside its target by an angle of content's, `aims_deg` (owner:
no other rule for hits).

## Hitting a moving body over a slow link

**The line.** From the shooter's eye as the server has it after the act's tick (`core/src/protocol.rs#told_position`, as
for a build), along the act's look, turned by the spread. It ends at the ground, a block, a trunk or a rock, whichever
is first: on the new ground that is `core/src/movement/facets/ray.rs#cast_with_plants`, as trees and rocks aren't blocks
there. Of the bodies before that, the nearest is hit, a friend too (owner). A body is its habitus's box, 0.7 by 1.8 m
for a zombie. No place on it counts more than another. *Whoever lies,* by choice, down or dead, has the boxes of
slice/prone's body (U-X5CO5VDSNGVO5WH5), by the kind's own measures, which follow the drawn body along the ground. If
this slice is there first, a box 0.5 m high stands in for them (ours).

**One admission tick.** An act counts on the tick whose step takes its input, or not at all. There the server asks who
the actor is, its placement, health, weapon, interval and rounds, and fixes how far back it looks. All shots let in on a
tick are cast in that tick's harm step, against the ground after that tick's edits, before any is settled. Nothing is
put off. A strike with a wind-up lands `windup_s` later: with the place and look of the striker then, one sample of the
others, as far back from *that* tick as was fixed at the start. It doesn't land if the striker is down, dead, lying or
on the way to it, placed elsewhere, or has another weapon in hand by then. It belongs to the actor and not to the
person, so it is over with a departure, even if they are back before it would land.

**How far back: 8 ticks at most, 267 ms** (ours, and provisional until the measurement).
- `saw` is the newest server tick the client had heard when it drew the frame of the click: the clock its inputs are
  stamped by (`core/src/predict.rs#Schedule`). It is sent as ticks before the act's own stamp.
- *An act can count later than its stamp,* as an earlier one may have taken that step (`core/src/held.rs#applied_at`).
  The picture's tick is stamp - `saw`, and the server goes back by the tick of admission - the picture's. Stamped 104
  with 4, and let in at 105, that is 5. The limits below hold for this number. What is over is cut, counted, and never
  a reason to refuse the act.
- *Why that clock.* The client carries another actor on from its last word at the velocity told, and follows that
  movement whole (`capi/src/remotes.rs#advance`). The easing closes only the error of an earlier guess. So one who moves
  evenly is drawn where they are on the clock's tick, with no delay to add. One who turned or stopped since their last
  word is drawn wrong until the next, each by their own error, and no tick mends that.
- *What it comes to.* The act's tick is the clock and the lead (`core/src/predict.rs#lead_ticks`): 4 ticks on the test
  link of 50 ms each way. A link of 230 ms there and back needs 7.
- *What a client may claim:* no more than the lead that the server works out from its own measure of that link's round
  trip, and 2 ticks, and never more than 8. More is cut to that. So a lying client chooses among few ticks and gains no
  line through a wall. On a worse link one has to aim ahead, and a sign says so.
- *What is kept* of each slot and tick is 28 bytes: chunk and offsets as told 18, the slot's full generation 4
  (`server/src/actors.rs#ActorHandle`), the mode 1, the ticks left of a change of stance 1, the yaw 2, and the form 2:
  slumped, pitch, roll and pivot, rounded as they are told of the fallen ("How a fallen body lies"). 9 ticks of 512
  slots are 129,024 bytes, 126 KiB. Yaw and form are read only for one who lay or was on the way: that body is 1.8 m
  long, and where it was depends on them. For one who lies by choice the form isn't told and is kept all the same, in
  the same two bytes: the ground may have been dug since, and a shot then needs no sweeps. A slot that had another actor
  then is no target.
- *Blocks and doors aren't put back.* A door that was shut meanwhile stops the shot, and one that was broken lets it
  through.
- *Somebody who is hit* may have got behind a corner already, by 1.33 m at the most. They are told from where.
- *What mobs and persons do* goes by where all are now.

**The ground along the line.** This is built for the new ground, whose reader for places far from players is
`ReducedFaceted` (`server/src/sim/reduced.rs` has the old ground's until it goes). There whole chunks cost, not reads:
12 units to ready one in open land and 147 with a part of a house (`server/src/sim/cost.rs`; a unit is about a
microsecond on the reference machine). A line of 60 m crosses some 8 to 15, so a cold one down a street is about 1.2 ms.
So while somebody aims, the chunks along their look are made ready, for 200 units a tick at most, shared by all who aim,
the nearest chunks first (first guess). If a line still comes to one that isn't, it ends there as *unread*: no hit, no
wall, counted, and told as a miss. Somebody who turns and fires at once is the usual case, and a silent miss is felt. So
the limits are set before the run: 1 shot of 100 after half a second of aiming, 5 of 100 after a turn. Step 2 begins
with a bench of that line on the reference machine, warm and cold, in a town and in the hills.

**How it is measured.** A recording client writes each drawn box at the click. The server's answer is compared with the
picture: *which body is first* on the line, or none. Without spread, half of the shots go just inside an edge and half
just outside. The targets walk evenly, turn, stop, are told seldom, and stand one before the other, at 10 and 30 m,
without a link, on the test link (50 ms and 2 % loss each way) and at 150 ms each way. Each is scored alone, with 0, 4
and 8 ticks. Written before the run: on the test link 95 % alike for those who move evenly, 85 % for those who turn or
stop.

## A mob that reaches

Content gives a kind a `reach`. Where it has none, the kind stands at its reach as today. First guesses: `windup_s` 0.6,
from the first sign until the hands close. `open_s` 0.4, how long they take whoever is there. `within_m` 1.5 and
`within_deg` 60, how far, and to each side of where it faces. `rest_s` 1.5, after a miss or after it lost its hold.

**It begins** when its target, at the pace it has now, would be within `within_m` as the wind-up ends. So it begins at
1.5 m from somebody who stands, and at 0.6 × 5.0 + 1.5 = 4.5 m from somebody who runs straight at it. From then on it is
*planted*: it wishes to go nowhere, keeps its heading, and gets no push from its neighbours, for whom it is still one
(`server/src/spacing.rs#moved`: a `Bound` without a lane keeps its input and drops the push). Only a mob that stands on
the ground is planted. From 3.0 m/s it comes to rest within some 0.2 m.
It is a deed, told from its start with its age, as a bash is, and the clip meets the wind-up
(`core/src/actors/table.rs`, `MobState#input`). That one may wait on its first pose if it is shorter than the wind-up.
So the loader wants a reaching clip that is no shorter, or the warning is lost.

**It takes** its target on the first tick of the open time on which that one is within reach, inside the angle, no more
than 1 m higher or lower, and with nothing solid between the middles of the bodies: ground, block, trunk or rock, as for
a shot.

**The five cases** are run by the shared step on the test link, with the reach decided on tick 0. The client hears it as
it makes its input for tick 4. A frame and 0.25 s to react later, the first input that answers is for tick 13. The hands
close on tick 18, so 5 ticks of evasion come before, 0.60 m from rest at 40 m/s² (`core/src/movement.rs#walking`).

| Who | On tick 18 | Comes out |
|---|---|---|
| runs straight on from 4.5 m | 1.5 m before it, and nearer on the next tick | held |
| runs at it and turns aside on tick 13 | 2.1 m before it and 0.6 m aside, and farther aside from then on | clear |
| stands at 1.5 m, and runs off on tick 13 | 2.1 m away | clear |
| stands at 1.5 m | where it was | held |
| walks past at 2 m | never within 1.5 m | clear |

*A lost word.* A hunter this close may be told again after 3 ticks (`close_turn_ticks`), but nothing promises it, as
that repeat is left out when a datagram is full (`server/src/told.rs`). So a mob that reaches for a player, or holds
them, has a rank of its own for that player, above all others (`server/src/actors.rs#rank`; the engine's lead,
2026-12-28). With it, it takes one of the 16 places told on every tick, from the tick it begins, and costs no byte more.
If the first word is lost the second comes a tick later: 4 ticks are left and the third case stays clear. Step 3
measures, with full datagrams, the ticks from the first frame that shows it to the first input that answers. The loader
wants a wind-up of 0.5 s at least.

**Which mobs reach.** At most three have one victim in hand or are reaching for them. The rest stand round as today. Who
comes first goes by the actors' order, as bashes do. One who got free is safe from *the mob that held them* for its
`rest_s`, and from no other. A sprint shows why. Free from all for 1.5 s, a runner gets 7.5 m on, so a crowd 12 m deep
holds them once or twice. Free from the one alone, the next rank reaches while they come: whoever stands 3 m ahead or
more takes them, so they are held anew every 3 to 4.5 m, three or four times, and with two at hand they are pinned.

## Held

**The grip is a part of the shared step's state** (`core/src/movement.rs#ActorState`): how many hands hold, 0 to 3, how
far a push has come, and one *change to come*. One hand holds, two or more pin. With any, the wish to go is nothing, and
jump, build and ladder are taken away. A body in the air falls on, one on a ladder drops off it. One that the
ground doesn't bear slides on, so on a steep bank it can slip out of the hands. Looking stays free. So
does striking, unless one is weak or down.

**A change is told before it takes hold.** It is a number of hands more or fewer, -3 to 3, and the ticks until then, 0.2
s or 6 ticks when it is decided. Both are in the header of every tick, so each word has all that a replay needs.
- *It is applied before movement* on its tick, to the hands there are then, which never go below 0 or above 3.
- *There is one at a time.* While one is to come the server decides no other. On the tick after it took hold it looks
  who holds by then and who should, and the difference is the next change. A holder who dies meanwhile holds on for up
  to 0.4 s, as does a second one who comes late.
- *A push goes on* while a change is to come. When it is through, one hand goes, on that tick, with no word needed. If a
  second mob was about to take hold, that one then holds alone.
- *Health acts at once,* with a correction, and is part of the same word. Going down, the end and a departure take away
  all hands and the change to come. A wound or getting weak changes the pace from the next tick on.

**What a word that comes late does.** A client that hears tick t has gone on to t + its lead. A change decided on t
takes hold on t + 6. This is by how much a runner of 5.0 m/s is corrected:

| | Lead 4 | Lead 4, one word lost | Lead 6 | Lead 6, one word lost |
|---|---|---|---|---|
| held, let go, pinned | in time | in time | 1 tick, 0.04 m | 2 ticks, 0.13 m |
| wounded, without notice | 4 ticks, 0.13 m | 5 ticks, 0.17 m | 6 ticks, 0.20 m | 7 ticks, 0.23 m |
| down, without notice | 0.43 m | 0.60 m | 0.77 m | 0.93 m |

Those are once for each change, and *only for a run on the ground* that nothing breaks off. The numbers are rounded, so
a test allows 0.02 m more. A jump, a ladder or a fall that a grip breaks off costs more, as the client has begun it and
the server hasn't: at 8 m/s about a quarter of a metre in the first tick. No bound is promised there. It is measured,
for each of the three, and the owner sees it. Without notice each grip would cost what going down does.

- **Pushing off** is a key: the fourth value of the input's action, idle today
  (`core/src/protocol.rs#KEYS_ACTION_MASK`). One press starts it, on the tick that takes its input, if exactly one hand
  holds and one isn't weak. It then runs by itself for 0.6 s, whatever is pressed. Two hands stop it and set it back to
  nothing. The mob then stays planted for `rest_s`. It isn't moved, so the pile behind it stays at rest.
- **Whoever lies by choice** (slice/prone) is held as they are, and all of this is ours. While a hand holds, a wish to
  lie down or get up does nothing, and a change already begun runs to its end. Getting up because an edit took the room
  is no wish: it goes through, and the hold stays. The down never get up so, they slump. Pushing off works lying too:
  else a single mob would be the end of anybody who can't strike there. The mob then rests for 1.5 s and its next reach
  takes 0.6 s to close. The key to get up is held for 0.5 s (slice/prone's `hold_ms`) and the rise takes 1 s, so one is
  on one's feet 0.6 s before the hands can close, less the time to react. Pinned and lying, only friends help. The
  loader refuses a content in which `rest_s` and `windup_s` together are less than `hold_ms`, a `lying.up_s` and 0.35 s.
- **Pinned** one can't push. Every blow that lands on a holding mob makes it let go: the held one's own, or a friend's,
  with bare hands too. With one left, pushing works again.
- **How far apart.** In the 6 ticks of notice and the stopping after it the victim gets 1.0 + 0.3 m on at most. The
  holder closes up to 0.8 m again as soon as the grip has hold. If they are more than 3 m or 1 m of height apart, or a
  block is between them, or the mob dies or folds, its hand goes, as a change like any other.

**What it does to a held one** (first guesses): the first wound comes after 5 s if one mob holds and isn't pushed off,
and after 2 s if pinned. Each further blow takes 4 s, and 10 s on somebody who is down, from any mob at arm's length.
There is *one clock for each victim*. It starts with the first grip, and a second mob only shortens the first wait. So 3
or 30 wound alike: pinned at 0 s, wounded at 2, down at 6, dead at 16. That mobs go on at whoever is down is ours, and
content can turn it off by kind.

**Doorways.** This slice tries holds without hard collision between living bodies, and the owner's courses, a crowd and
a doorway, show whether that is enough. A mob in a doorway holds whoever comes through, as its reach covers a way 1 m
wide. One behind the wall has a block between the middles and takes nobody.

**Persons are held alike,** without notice, as nobody predicts them. Their leg ends at that point, and a new one begins
there when they are free. Hunters find persons by hearing and touch. *By sight only from step 6 on, if it can be paid:*
16 more targets beside 8 players make the tables of looks and verdicts three times as large, and each target's light is
worked out on every tick on which it is looked at. So there is a cap on how many new targets are lit in a tick, and a
measurement at night with 24 targets comes before the merge. If that fails, hearing and touch stay.

**Judged with thirty and not with eight** (L-4GY3E24AXSQUKAF7): some 30 mobs round a player who stands, one who walks
and one who sprints through, at 40 starts. With a mob struck or pushed off each second, the crowd that was at rest has
to stay at rest.

**From the backlog** (B-YHDP2UFC2B7ZGML2) this slice takes contact, the strike and the wound. Bodies that stop one
another, a crowd that slows without a hold, solid corpses (B-W4TQ5CVEYA62KRNH) and mounds stay there.

## Demanding

**The key, while aiming** at a person or a player (owner). With a gun that is within 15 m, with an arm's-length weapon
within 3 m: `asks_m`, content's. Aiming alone asks for nothing. The act names no one: whoever the line meets is asked,
judged as a shot without spread. It is a deed, `demand`, seen and told on as every other (slice/word-of-mouth).

**One open demand for each victim,** 24 bytes: its number, who asks, the amount, and until when. A second asker is
refused with `busy` and makes no deed. On every tick it is asked again whether *both* are up and there, and whether the
asker has the same weapon in hand and the key down, faces the victim within 10 degrees by their ordinary look, and has
them in range. *Whoever a mob holds is asked for nothing* (ours): a new demand is refused with `busy`, and a hand that
closes ends an open one, also in the second before it is paid. So nobody is told as held and with their hands up.
Whether the line is clear is asked every sixth tick: a demand gets the one of the six turns with the fewest as it opens,
so none has more than 12 of the 72. If not, it is over. All of it is asked once more in the step that pays. So whoever
goes down has no demand open, and is robbed as one who is down. *When somebody last asked anybody* is kept beside the
asker, 8 bytes, and they can't ask again for `again_ms`, a minute of play. For who has just come in, and for all after a
load, that minute begins anew. So leaving shortens nothing, and nothing of it is saved.

**What it asks for** is the purse only (owner): all of the item `money` the victim carries, by one exchange, witnessed
and marked as slice/word-of-mouth's `taking`. Money has size 0, so it always fits. An answer names the demand's number
and the amount it was shown. If either is another by then, nothing is paid and the new amount is shown. An empty purse
closes the demand as paid (ours), without an exchange, as that refuses a leg of nothing.

**A person answers within half a second,** between two calls of `advance`, and not in slice/reasons' turn, which can be
seconds off. A demand, a blow, a change of the own health and a mob that reaches all set one bit, "asked", with its
tick. A second cause changes nothing, so at most 64 wait. Four are answered in a tick, the longest waiting first, by how
things stand *then*. Nothing is asked if by then no cause is left. It is done at the end of the harm step, so a cause
from that tick counts already. All 64 at once take 16 ticks, so the last is answered 15 ticks after the first, 0.5 s at
30 a second. What the person was doing goes on until the answer. Their role has rules in an envelope of its own,
`Threatened`. It is what `Willing` reads, and also both weapons, both healths, how many stand by each side, and the
distance.
- `yields`: hands up, and the purse goes over one second after the answer if the demand still stands.
- `runs`: along the ways, away from the asker, to the nearest place content calls safe.
- `fights`: stands and strikes with what they carry, or goes nearer first if it doesn't reach that far.

Each reason has a line, said aloud (slice/use-and-ask). The same question is asked again after every change of the own
health, and when a mob reaches. After `calm_ms` without a blow, 20 s of play, the day goes on by the next turn. A blow
also ends *being at* a work. The work and what went into it stay as they are, for only slice/making's `break_off`
settles them.

**A player decides** (owner). They see who asks and for how much, and a key that hands over. To run or to fight they do
just that. After 10 s the question goes away, and nothing is handed over by itself. *A player who was paid can break
their word* and ask again after `again_ms`, or shoot. Nothing makes the victim give in, the first time or later.

**A person who robs** asks by a stop, `demand`, with the same act. What they do on a refusal is their role's rule. Once
paid they leave that player alone for the rest of the game day (owner): neither a demand nor a blow, unless the player
strikes first. That is one bit for each person and character, 64 × 272 bits, 2,176 bytes, set in the settlement that
pays, saved, cleared as the day turns and when either ends.

## Down

- **Lying there** is slice/prone's mode `Prone`, set at once with the health: the same eyes, boxes, sight and light. No
  wish to move and no action gets through, and once got up one rises by `GettingUp`. That mode isn't saved, so health
  sets it again at a load, a return and a placement. Dead ones lie by the same function, mobs too. *It needs the lying
  body for every kind that can be down or dead,* also one that can't lie down by choice. Which way they lie: "How a
  fallen body lies".
- **How long:** five minutes of play as a first guess.
- **What one can do:** look round, call for help aloud, and give up, which ends it at once (ours). A further blow kills,
  whoever strikes it (owner).
- **Getting up:** anybody at hand uses medicine on them (owner): `get_up` at the opening one gets by pointing at them, 4
  s, over if either is struck or moves. *It counts at its end:* both are still the actors they were, in reach and in
  sight, the one still down and the other up, there is room to stand, and the medicine is there. If there is no room it
  is refused with that reason, at the beginning too, and nothing is used up. Then one exchange uses it up and one call
  of the health's function gets them up. Of two helpers on one tick the lower number does it, and the other keeps
  theirs.
- **After it** they are wounded with a new time, and weak for four minutes of play. Weak means no strike, no demand and
  no push. Nobody gets themselves up.
- **Being robbed:** whoever is at hand opens them, and the view has a page of their goods, as a thing's. A person's
  goods can be opened only while they are down or dead, which is one more check beside slice/use-and-ask's. Taking is
  slice/word-of-mouth's, with its deed, mark and witnesses, up to what one can carry. That asks no demand, as nobody can
  answer.
- **An opening is for one person in one state.** As they get up or die it shuts, with whatever was being done in it, and
  every taking asks slice/use-and-ask's four checks anew. The body is opened by an opening of its own. By then its goods
  are under slice/rivals' marks: they have no living owner, so a taking there leaves no mark that names one.
- **Persons help too:** a look about has the ask `down`, and a stop `get_up`. Whether anybody does is their role's rule.

## How a fallen body lies

Taken over from slice/prone (2026-12-31), whose WALLS.md has the body, its room and what a look costs. Whoever is down
or dead, of any kind, lies by that body, and nobody's legs go into a wall (the owner, 2026-12-31). The engine's lead
agreed to this section on that day; what is named as code they have read, the prices are reckoned.

**Which way.** Health changes at once, whatever the room, and nobody is moved to find some. The server alone looks for
room, in the harm step, after health is settled: at the yaw they have, then 45° left, 45° right, 90° left and so on, 8
in all. A heading is five looks. On slice/prone's trial each of 11,420 falls found one. *Slumped* is who finds none:
legs drawn up, inside the width one stands on, a pose and boxes of this slice's own. After that nobody turns or crawls.

**One line, first come first served,** by the tick on which they joined it, and within a tick players, persons, mobs.
- *Who joins:* whoever falls. Whoever lies and has the ground changed near them, or comes to rest somewhere else, as
  somebody struck in the air does when they land (ours). A load, a return and a placement are a fall anew, from the yaw
  that was kept. Nobody is in it twice.
- *250 looks a tick* are a first guess, 50 headings. The most who can fall on one tick are 50: 26 whom a strike hits and
  24 who are held. That is 2,000 looks and 8 ticks, 0.27 s, if each needs all its headings and nobody else waits, and a
  tick or two as a rule. It is no bound. Persons whom somebody unseen strikes come on top, and so do those who lay
  already and come out together, 64 at most as a player joins, or everybody at a load. The line has one place for each
  of the 512 slots. 250 cost 0.15 to 0.58 ms, and the worst siege leaves 0.2 to 0.5, so the run beside the siege
  decides. If it doesn't fit, this number goes down first.
- *Meanwhile* whoever has just fallen is slumped, from the first tick, and whoever lay already keeps their form. *But if
  an edit puts something where that form lies,* they are slumped on that very tick, before it is told: the pieces' boxes
  against the 0.5 m cube of each changed voxel, which reads no ground. So no form goes through a new wall. An edit
  changes the ground in its own cube alone, so there is no margin. The engine's lead read the code for this: the edits
  are those of `Sim::edits.chunks` (`TickEdits`), not `reduced.notes`, which is empty again before mobs break things.
  One that puts nothing there (`Mark::Nothing`) is left out. Only an overlap counts, not faces that touch. By a post or
  a panel somebody is slumped without need now and then, until their turn. When that list was full (`TickEdits::keep`
  says no) every lying body counts as touched.
- *A search that is cut off* goes on at the heading where it stopped. A heading counts only on the tick on which it was
  asked, so none is taken by ground that has gone. An edit begins nothing anew. Who finds none, and had the ground
  changed meanwhile, goes to the end of the line once more. So edits without end hold up nobody but those beside them.

**Ground that nobody holds.** Persons have bodies up to some 100 m from a player, and the sim holds 16 m. There the same
pieces ask the reader for places far off (`ReducedFaceted`, whose view is a `facets::Ground` as any other).
- The box to be made ready is 1.85 m to each side of the feet, 3.2 under and 2.7 over, once for all headings: 8 chunks
  and 4 columns of plants at most. It is paid out of the 200 units a tick that lines of aim have. While somebody waits
  here the two take turns at being first, tick by tick. The dearest chunk is 147 units and a build that isn't covered
  isn't begun, so whoever came second each time might never get one.
- Cold that is 124 units in open land and 1,204 with parts of a house in all eight: some 8 ticks, and 16 at most while
  somebody aims, for the first in line.
- *Not read yet is no wall.* They stay slumped and in line, and the others go on past them.
- That reader keeps two boxes from being dropped today, `kept` and `turn`, and both are taken. This needs a third, until
  the search is done.

**It is told, not worked out by each side.** Whoever is down or dead aims at nothing, so in `Prone` their pitch's two
bytes hold the form. The reader keeps the two bytes and reads them last, after the four bits of health.

| Bits | What | Steps | Refused |
|---|---|---|---|
| 1, the highest | slumped | | with any other bit set |
| 7, signed | pitch, positive where the ground rises along (-sin yaw, -cos yaw), towards the legs | 50/63 of a degree | -64 |
| 4, signed | roll, positive where it rises along (cos yaw, -sin yaw) | 50/7 of a degree | -8 |
| 4 | the pivot as found, downwards from the height of the feet | 5 cm, 0 to 0.75 m | |

- Halves round away from zero, and what is out of range is held to the end. The pivot is found from 0.02 m over the feet
  to 0.75 m under them, and what is over them is told as 0, as is a place without ground. Both sides lower it from the
  uphill corner by the same sum, with the told yaw, pitch and roll (WALLS.md, section 1).
- Slopes come from a table by these bits, never from a tangent worked out anew. Both sides share one list of examples.
- The server rounds first, and draws, hits and keeps the rounded numbers. That moves a body up or down, and with the
  pitch its legs reach up to 0.9 cm more or less far. That stays inside the pieces, which are asked at their full length
  on the level, so no leg gets into a wall by it. How far is reckoned, not shown: at the feet 2.5 cm by the pivot, and
  by pitch and roll 1.2 and 1.7 on level ground, 2.9 and 3.8 on slopes near 50°. That is 5 to 9 cm if all meet, and
  lowering it from the uphill corner adds to that. The step's test finds the true bound.
- *The picture heads for the told form from its first tick.* While the clip of a fall runs, picture and hit differ, for
  everybody who falls and by no more than that clip.

**Yaw and look.** While somebody is down, dead or being helped up the step takes no yaw from the input, on either side.
Each told yaw is the yaw, in `Held` too, so a word that came late or was lost leaves nothing behind. Their look is
level, pitch 0: the step and `Held::accept` set it, and `Held::from_wire` reads it so. The camera is free all that time,
and others see nothing of it. The first input after standing sends the look again.

**Getting up** is begun by health, never by an action.
- *On the tick of the rescue* the harm step sets all of it together: health, `GettingUp`, and the full number of ticks,
  and so it is told. The next step counts the first one down. So `lying.up_s` is 127 ticks at most, what the word can
  say. It is the time for getting up by choice too. The loader refuses a kind that can be helped up without it.
- *Being helped up* is a word of its own in health, free or held. So whoever hears of them midway knows the rules: no
  turning, no moving, no lying down again. The step gets it with health, and there is no new mode.
- *The form* they were told in is kept while they rise, tilted by the rise's share, for the hit as for the picture. The
  two bytes hold the ticks left and a short pitch then, as in every change, and the short pitch -256, refused today,
  says slumped. Only an edit that takes the room makes it so, and the rise goes on. Who first hears of them midway works
  the form out. If the ground under them changed without taking the room, that can differ from the kept one until they
  stand, `lying.up_s` at most, 1 s in the first game.
- *A blow meanwhile* sets down and `Prone` together too, and is a fall anew.
- `GetUp` by a kind without `prone` stays refused.

**Building:** no block goes where the down lie or would stand. The dead stop none. One who is built over lies there
slumped, and is reached again when it is dug away.

## The end

Slice/rivals' `end(person, body)` is the one function, in its order, all in one step. This slice adds players'
characters and the body. Here too go the open demand, the bits of "left alone", the hands, and the hunters' looks.

**The body is the dead one's row.** It lies where they fell and keeps what they had, and each good is there once.
- *It stays* while a player holds its chunk, and one game day after (owner). `until` is set when the last one lets go
  and cleared when one is back, so a restart changes nothing.
- *Then* goods go by the way `gone`, and the row is free.
- *Its actor* stays and lies down. A person's has the person's slot. A character's has the slot at the front that its
  player had.

**The front of the actors' table** is one range for players and these bodies, `capacity.players` + `capacity.lying`
slots, 16 more in the first game. An actor there with a seat is a player, and one without is a body.
- *Which are out:* those within the interest and `come_out_margin_m` of a seated player, the nearest first, a tie by the
  person's number. No more come out once `capacity.lying` are. Whoever has just died counts too, so for a moment there
  may be more, up to the whole range. They fold by slice/one-day's `fold_margin_m`. Without an actor a body can't be
  seen or opened. Its row, its goods and its time go on alike.
- *If no slot is free,* a join waits, and so does a new character. It isn't declined as long as the range has a body.
- *One queue, in the seats.* Today only who comes back waits in a held seat, and a newcomer waits at the gate in no
  order. Here everybody who waits has a seat: a join takes a free one and holds it, also for a player without a
  character yet, and one who asks to begin anew has theirs. Without a free seat a join is declined, as today. Each seat
  has the tick since when a row and goods are there for it. The earliest is served first, a tie by the seat. If one of
  those is missing again, they begin at the end. *The ground is waited for side by side,* as today, and a slot that is
  due to a seat is kept for it until the ground is there too. There are as many slots as seats and bodies out, so one
  that is kept takes none from anybody. So nobody who waits for a row holds up those who only want a slot. Whoever no
  longer knocks, or whose link goes, is out of the queue on that tick. `end_holds` then frees a seat that has no
  character too.
- *Making room:* only those count who have a row and goods and no slot yet. While there is one no body comes out, and as
  many fold as there are, beyond the slots already held back: only those that have been out for longer than a freed slot
  is held, the farthest from every seated player first. If there are too few, the next goes as its time is over.
- *How long:* a slot freed on tick 0 can be had on tick 49, where a hold is 48. A body stays out for 49 ticks at least.
  With the tick on which each is seen that is 100 ticks at most *for each who waits, from when row and goods are there*.
  How long somebody waits for those is not in it. With the ground beside it the longer of the two counts, and not their
  sum. A join has to be in within `join_patience_ms`, 150 ticks, or it is turned away. One without a row or goods is
  declined at once, so only who has a seat already waits for those. Eight leave and eight come: 49. Eight die and begin
  anew, all bodies new: 98.

This was designed and reviewed in slice/away for characters that stay, and moved here on 2026-12-30.

**The player is let go of the dead one in that same step.** The account is the player's row in the characters' table,
which the milestone's DESIGN.md splits from the person it plays: key, time played, and whom. There "whom" then says
"ended", how and when, and the number the dead one had, 4 bytes. That is a word about the past and leads to no row: the
number is never used again, and `Ended` and `Begin` need it when the body and the row of the ended are long gone. That
row isn't the body's, so it stays when the body goes, and is saved. There is one for each key, as many as there are
characters, 256. It goes as every other does today: a stranger who finds the table full takes the place of whoever
played least (`server/src/characters.rs#replaceable`). Whose row went so comes back as a stranger does, and gets the
same new character. The seat has no actor, holds no chunk, and can only ask to begin anew. So the last players' bodies
run out their time too. Who leaves now and comes back finds the same.

**A new character is an ordinary newcomer** (D-HQ4LCC5R2F3YULII) and no relocation: `server/src/sim.rs#place` moves the
actor a seat has, and here is none. Before anything is changed all is asked at once: a place that content gives
newcomers, a free person's row, a slot at the front, and room for all starting goods by slice/goods' line for joins.
Then in one step the row, the actor, the kit and the account's word are written, and placement and inputs begin anew. So
nobody gets a kit twice, and none is lost: a cut has all of it or nothing.

Without a row the player is told to wait, as bodies lie in all places, and gets in as one goes: a death frees no row,
and that can take a day of the game. Of several the one who asked first is first, before anybody who joins without a
character. Without room for goods they are told that. With both there they wait for a slot as a join does, in the same
queue. **Rows beyond one for each character: 16** (`capacity.bodies`, ours), so 272 rows, and 16 more holders in
slice/goods. The facing is the one the client's walk takes from its spawn (B-W4TQ5CVEYA62KRNH).

**Mobs' bodies** are actors that lie there and do nothing, for ten game minutes by the same rule (owner): 75 s of play
in the base game, 38 at a factor of 16. They never fold into a herd. They hold a mob's slot, so they are bounded: 40 in
the first game, and then the oldest goes, even while a player is near (the owner, 2026-12-28). *Which is the oldest* is
said by a byte in each one's row, its place in the order they died in, 1 to 40 and 0 for the living. Several on one tick
go by their slots. It is saved, as the time a body goes doesn't tell it: that isn't set while a player is near. Of 256
slots, 8 players, 16 characters' bodies and 64 persons leave 168 for mobs. With 40 bodies 128 are left alive, which is
the first game's load of hunters. Herds come out into free slots, so each body is one mob fewer where the fight was.
While they lie they are no neighbours in the spacing, hear and see nothing, are looked at by none, and don't count among
the living as herds come out. The loader works this sum out.

## Somebody who leaves

They are gone at once, also out of a fight, a grip or a robbery, and lying on the ground (the owner, 2026-12-28). It is
done in **one place, the departure** (`server/src/sim.rs#vacate_seat`):
- *Held:* the hold ends with its one clock for wounds, and the mob's rest begins.
- *At a strike, a push or somebody's rescue,* on either side: it is over, and no medicine is used. Back again they begin
  anew, and can act after one interval of their weapon.
- *Threatened, or threatening:* the demand is over, without an answer.
- *Down:* `until` stands still, and nobody can reach them. They come back lying there, with the time that was left.
- *Hunted:* the hunters lose them, as today. Back again they are found as anybody is.
- *A second session of the same player* ends the first, so it is a departure and a return too, as today.
- *A dropped link that the server hasn't noticed* is still a player: struck, held, killed.

A blow of an earlier tick stands. One of the same tick comes too late, as departures are first. That one can escape like
this the owner knows, and revisits if play shows it. A minute in which one stays would begin in that one place.

## Fights nobody sees

**Persons against persons.** A fight is in the two rows and not in the bodies: who strikes whom, and when next. The
clock of slice/reasons runs it. A strike has its own millisecond, and its spread is drawn from the secret seed, the
person and that moment. So it comes out alike however often `advance` is called. When one is due:
- *Both have a body:* it goes into that tick's harm step, and can hit whoever stands there.
- *Only the one who is struck has:* hit or miss is worked out as for two without, but the blow is settled in the harm
  step with the others of that tick. So they are not gone before a shot of the same tick.
- *Only the one who strikes has:* as if neither had. No line of a player or a mob can meet somebody without a body, so
  the harm step has nothing for them.
- So each victim has one place where all blows of a tick are settled, and who can be seen among the strikers changes
  nothing. Against a health deadline it goes by the millisecond in `advance`, and in the harm step the deadline is
  first.
- *Neither has:* it is settled in `advance` at its own millisecond, together with others of that millisecond, by **the
  same function without the ground.** It takes the places of the two rows, the shooter's spread as it is by then,
  `aims_deg`, and the target's own box, draws the one direction as a seen shot does, and asks whether it meets the box.
  There is no table of odds, so none can drift from the weapon. At some 50 ns each, 64 persons who all fire each 0.4 s
  come to 160 strikes a second, 8 µs, and to a few seconds in a long run of thirty days if they never stopped. Rounds go
  by the same exchange, wounds by the same `hurt`.

Three things stay different. An unseen line is clear if both are on one piece of a way or at one place, and else there
is no strike. Nobody else on the line is hit. And somebody who runs is on their leg and not where a body would step.

**Persons against mobs.** With a body, a mob reaches for them as for a player. Without one nothing walks there, so
content gives a way `meets`, how often for each hundred metres by day and by night. *It is paid by the way gone without
a body.* Each row has `exposed`, how much is left until the next meeting, drawn anew after each one. It goes down with
each metre without a body, faster where and when content says more, and stands still while a body is out. A fold, a cut
and the next piece carry it on. So nobody is charged twice, and nobody gets by free. A meeting goes by the same states:
with a gun and two rounds, two are used and 97 of 100 end without a wound. With fewer rounds or no gun they run, and 95
of 100 do (first guesses). A meeting makes one step at most.

**Alike within bounds.** Each pairing at each distance runs 4,000 times seen and 4,000 times unseen, on open ground, and
is judged alone: gun against gun, gun against arm's length, two against one; at 5 and 20 m; standing and running; with
one shot and with six. Written before the run:
- Fights in which nobody ever struck are counted by themselves and must be alike by 2 points of 100.
- Share of each outcome among the others (nobody hurt, wounded, down, dead, ran, gave up): 5 points. Rounds used, mean:
  10 %. Time to the end, median: 20 %.
- Meetings, wounds for each hundred metres, against a way wholly seen with content's own number of mobs: half to double.
  The same way, with a body that comes and goes ten times: between the two.

## A thing across a way

A placed thing may have `bars`: roles, and whether only those who aren't on foot (the milestone's "Barred for some"). It
names the piece of a way it lies on.
- *Whoever isn't named* passes, as if nothing were there. A player walks round it or over it, by the ground.
- *Whoever is named and knows* sets out by the shortest way without that piece. If there is none they don't set out.
- *Whoever is named and doesn't know* goes, is held at the piece, and then knows. Their errand is chosen anew there.
- Knowing is one bit for each person and such thing, 64 × 32, 256 bytes. It comes by being held or by a word, and goes
  when they pass there and it is gone. All of it is in the row's clock, so seen and unseen come out alike.

## The wire

**An actor's record stays at 36 bytes** (`core/src/protocol.rs#ACTOR_BYTES`). The kind's byte of the last deed has five
idle bits (D-WVI7RZ4E2DOVIKAN), and this takes them all. Four say one of 14: whole or wounded, each with nothing,
aiming, hands up, held, or held and aiming; being helped up, free or held; down; dead. Two are left over. One makes room
for more tags of a deed: `strike`, `reach`, `push` and `flinch` beside the four there are. A shot is a `strike` with a
gun in hand, which the record tells too. A flinch is a deed of whoever was struck. That others are weak isn't told: they
look wounded. Bodies of the dead rank last (`server/src/actors.rs#rank`).

**One's own state is 4 bytes in the header:** health with weak and being helped up 3 bits, hands 2, the change to come
3, ticks until it 4, push in ticks 7, ticks until the next act 8. That is 27, and five are left for a reload. The loader
refuses a content and a tick rate that don't fit: 0.2 s of notice in 15 ticks holds up to 75 a second.

**What fits.** A datagram has 1,150 bytes (`core/src/protocol.rs#MAX_DATAGRAM_BYTES`), and the headers are 66 and 12.
With 70 the first part still holds 30 records and a later one 31, as today. *Then the first part is full to the last
byte.* So slice/prone keeps the record at 36 bytes too: while somebody lies down or gets up the ticks left take bits of
their pitch, and for the down and dead the form takes all of them. No shot reads that pitch, as an act brings its own
look, and nobody aims then. Of 1,536 bytes a tick, two parts' headers and envelopes and the 17 records of every tick
take 794, up from 790. The 742 left are 20 records of the floor's turn, as before, so *the floor doesn't fall*: 20 × 15
ticks are 300 slots for 256. The next bit costs a 37th byte: 19 a turn, and 29 in the first part, under the code's own
bound of 30. Moments ("whole again in two hours") go on the control stream when they change. A shot's result is told to
the shooter alone, as a build's outcome: nothing, ground, or a body. Others work out its line from yaw and pitch, only
to be seen.

**A seat without an actor.** Today the welcome names an actor, and every word of actors hangs on one. Four things on the
control stream, which loses nothing and keeps its order, make the rest:
- *The welcome* names an actor or none. With none `Ended` follows it.
- *`Ended`:* on which tick, how, and the number of the person who ended, which is never used again. From then on the
  client foresees nothing, sends no input, and leaves out any word of actors for that tick or a later one. The server
  sends it none. What it sees meanwhile is the client's own, a dark screen with the choice.
- *`Begin`,* from the client, once, with that number. One that names another than the account's last to end is dropped,
  so a late one can't end the choice after the next death. Asked again while one waits or plays it changes nothing. The
  answer is `Waits` with what is missing, a row, goods, ground or a slot, and again when that changes. If the link goes
  the ask goes with it, and whoever is back asks anew.
- *`Begun`:* the actor, the tick, where they stand, and the *placement*. That number goes on counting in the seat and
  never begins again, so inputs made for the old actor are dropped as after any relocation. A word of actors with a
  placement the client hasn't been told of yet is left out until `Begun` is there. The old slot is the body's, and told
  as any other actor.

**What poses have to meet,** for the looks lead:

| Pose | Touches | Lasts | Seen from |
|---|---|---|---|
| reaching | nothing yet: both hands forward at the height of the chest, open to 1.5 m | 0.6 s and 0.4 s open | 1.5 to 5 m, from the front, by the one it is meant for |
| holding | the hands on the victim's upper arms, from any side, up to three at once | until pushed off, seconds | the victim's own eyes, under 1 m |
| being held, pushing off | the forearms against the holder's chest | 0.6 s | own eyes, and a friend at 2 m |
| lying, down or dead | the ground, on a slope too | minutes, or a game day | 0.5 m, by who helps or opens it |
| slumped, down or dead | the ground, inside the width one stands on, the legs drawn up | the same, seldom | the same |
| holding one who lies | the hands on their back or shoulders, the holder bent or on its knees | until pushed off, seconds | a friend at 2 m |
| lying and aiming | the elbows on the ground, the gun ahead, to be told from only lying at 15 m | as long as they aim | 3 to 15 m |
| getting somebody up | a knee on the ground, the hands at their chest | 4 s | 2 m |
| held and aiming | one hand on the gun, ahead or at the holder, the other forearm against the holder's chest | seconds | 3 to 15 m |
| hands up | nothing. Both open hands above the shoulders, to be told from reaching at 15 m | to 10 s | 3 to 15 m |

Until then today's clips stand in. A horde at arm's length by night takes 3.1 ms of the 4 that actors have, with the new
mob on the new ground (slice/horde-night, 2026-12-30). Flash, blood or dust there come out of what is left, and are
agreed first.

## Budgets

**What a tick lets in** is bounded, as for the hordes that come out (D-4GUZFDUFPUG3O4KZ), and no clock is read. What was
let in is done on that tick, and ends have no bound.

| Work | Who makes it | At most in a tick |
|---|---|---|
| players' acts | 8 seats | 8, one each |
| persons' strikes with a body | 8 persons with a body may fight at a time; a ninth runs | 2; a further one is due a tick later, before it is drawn |
| blows at arm's length that land | one under way for each of 8 players and 8 persons, since `windup_s` is below `interval_s` (the loader sees to it) | 16, of 1.6 m |
| persons' demands that are opened | 64 persons | 2, of 15 m; a further one is due a tick later. A player's is their act |
| demands whose line is asked again | 72 open at most, spread evenly over six ticks | 12, of 15 m |
| demands that are paid, asked once more | 8 players who hand over, and 4 persons, as 4 answer in a tick | 12, of 15 m |
| reaches that ask for a line of 1.5 m | 3 for each of 8 players and 16 persons | 72, a few reads each |
| looks for room for the fallen | 50 who fall on one tick, those near an edit, those who come out lying | 250 looks, a first guess; the rest wait |
| answers to a threat | one bit for each of 64 persons, whatever the causes | 4, the longest waiting first; no blow waits for them |

8 persons with a gun of 0.4 s are 20 strikes a second against 60 let in, so nothing piles up. Lines are counted when
they are cast: 10 of 60 m at most in a tick, 16 of 1.6 m, 26 of 15 m and 72 of 1.5 m. The most is rare. 8 players and 8
persons who fire each 0.4 s, and not in step, come to 1.3 long lines a tick, and to five or fewer in about 99 ticks of
100. What a line costs on the new ground nobody has measured, warm or cold. Step 2's bench says it, and until then this
table bounds numbers and not time.

What is left of the 8 ms isn't known until the whole load has run on the new ground. Our own limit, written before:
**harm adds 0.5 ms at most to the tick's p99** in the load scenario on the reference machine, the same run before and
after: 128 hunters round 8 players, all hands in use, everybody firing as fast as it goes, over warm, cold and built-on
ground. The tick with the most lines and the tick on which all 72 end are measured by
themselves, and each has to stay under 8 ms in all.

| Table | Rows | Bytes | Saved |
|---|---|---|---|
| health | 64 + 272 = 336, of 24 | 8,064 | yes |
| left alone for the day | 64 × 272 bits | 2,176 | yes |
| mobs' blows, place among the dead, and when the body goes | 168 of 12 | 2,016 | yes |
| fights between persons | 32 of 32 | 1,024 | yes |
| what is known of things across ways | 64 × 32 bits | 256 | yes |
| | | **13,536** | |
| places kept | 512 × 9 of 28 | 129,024 | no |
| open demands | 72 of 24 | 1,728 | no |
| when somebody last asked | 72 of 8 | 576 | no |

Demands and hands are over after a restart. A saved mob gets its 12 bytes in `server/src/storage/codec.rs#read_mob`,
which refuses a count above `bears`, a dead one below it, one that is dead without either a time or "not yet", and two
with one place among the dead. Step 1 measures the whole cut at capacity, in bytes and ms. `FORMAT` rises with each step
that adds a table. **When something is full:** character rows, and the player who died is told to wait. Fights, and the
person who would begin one runs instead. The stacks, and a taking is refused as anywhere.

## Tests

- **Health:** one table of cases for person and character, each cause on each state. Two, three and thirty blows on one
  tick, in every order: the same end. On ticks in a row: one step each. A deadline, a rescue, a blow and a departure on
  one tick, before and after a cut. Medicine twice on one wound.
- **The end** with every table full, for giver, taker, debtor, creditor, target of a job and holder of a post, and 72 at
  once. The book balances, and slice/rivals' walk over every table passes.
- **Never while away:** thirty days, down and wounded, with cuts, and the tick before, on and after the departure. The
  same time is left as on leaving. Replaced and removed by the operator, each goes through, wounded and down too.
- **Leaving at something:** as striker and struck, helper and helped, holder's victim and asker, gone and back before it
  would have ended: nothing of it comes to pass, and nothing can be done sooner than by staying. Hunters have lost one
  whose link moves to a new session, and find them again.
- **The front,** with eight rows and their goods free: 16 bodies out and all seats taken, all leave and eight others
  join on one tick, and again as soon as those are in; and all eight die on one tick beside 16 bodies. Each has a slot
  within 100 ticks of asking, in the queue's order, and nobody is declined. Once more on ground that has to be made
  first: all are in before `join_patience_ms` is over. And eight without a character join a fresh server at once: all
  stand on their ground as soon as they do today, some 110 ticks, as the queue adds nothing while slots are free. One
  gives up waiting, one loses the link, one waits for a row meanwhile: the others are no later. The bodies come out
  again as they were. *With all 272 rows taken* eight die: all are told to wait, none is in, and each row that goes lets
  the first in. Meanwhile another player there still sees the bodies come out.
- **Anew:** a cut and a lost link at each boundary between dying and standing there again: one kit, one character, and
  the client shows the same as the server has. `Begin` sent twice, and once more after the next death, words of actors
  before and after `Begun`, inputs for the old actor. As many bodies as rows, the last one emptied, all players dead, a
  full table of stacks.
- **Bodies:** two who take one good on one tick; theft, rescue and death at once over the last medicine; a restart in
  the middle of the day after; a mob's body that is loaded lies there still. The 41st falls with all 40 near players,
  before and after a restart, and three on one tick: the oldest go.
- **Aim:** the recordings above. Eight shots on one tick; one late, one after a change of weapon, one whose shooter
  dies, a door and a wall on that tick, a slot that changed hands, a client that says 200 ticks. A trunk, a rock and a
  bank in the line.
- **Lying:** a shot at one who lies on a slope and turns, crawls, lies down or gets up is judged by where the body was
  on the picture's tick; it fails if yaw or slope are today's. Held while lying, and on every tick of both changes:
  pushed off alone, up again before the next reach. Down and dead on a slope, and down after a load.
- **What the third review asked for:** a seen and an unseen attacker on one victim in one tick, with a health deadline
  between, the victim with a body and without: the same health when the two change places. All demands wanted on one
  tick, until 72 are open, and 12 paid on another: no more lines than the table says. The last of 64 answers, 15 ticks
  after the first. A mob's hand that closes in the second before a purse goes over: nothing is paid. Back after the body
  and the row of the ended are gone: `Ended` names the number, and a `Begin` for an earlier death does nothing. Pushed
  off while lying, C held from the first tick it counts, and a press too early: up before the hands close.
- **Fallen,** each with what makes it fail:
  - down with no room at one's own yaw, on the test link, slumped first and turned by 180° a tick later, with that word
    lost: one yaw on both sides after the next word, and no old look turns the body back. Fails if the yaw is taken
    once.
  - the longest rise the loader lets in, with the word of the rescue's tick lost, and the one after it: the same ticks
    left on both sides. Struck in the middle of it: down, and laid anew. Fails if health and mode change on two ticks.
  - somebody helped up and somebody wounded who gets up by choice, each first heard of midway: only the second can turn.
  - a wall gone, or put there, before a delayed shot, and the last in the line: drawn, told, kept and hit are one form.
    Shot at on each of a fall's first ticks: the hit goes by the form told on that tick.
  - a search cut off after seven headings, then an edit that shuts the eighth and opens the first: laid at the first. A
    block through the legs of a dead one while the line is long: slumped on that tick, drawn and hit so. One laid flush
    against them, or dug away: they keep their form. More edits than the tick's list holds: all who lie are asked. Edits
    on every tick beside more bodies than a tick can serve: whoever has none near is laid when their turn comes.
  - 64 dead who come out as one player joins, and 50 who fall on that tick: all are laid, in the order of the line.
  - how far rounding moves the feet's lower edge, over all pitches, rolls and pivots at once: the number for this page.
  - every word of 16 bits is read or refused, and told again alike. The list of examples, on both sides, with halves,
    both ends, and a slope across the body for each sign.
  - silence, then a word, all through a rescue, the camera looking up: no replay differs. Fails with the look last held.
  - an edit under one who is helped up: hit and picture alike; who comes then sees them apart until they stand at most.
  - a kind with `lying` alone is helped up and stands after `up_s`, the eyes without a jump. `GetUp` is refused.
  - down in a mob's hold: lies or slumps, and never gets up by itself. Helped up under a low roof: refused, the medicine
    still there. Struck in a jump: laid where they land.
  - a person dies at 90 m, by a house and in the open, ground cold: slumped, then laid, and never by ground not read.
    The same while eight aim without a pause over cold ground, by a house in all eight chunks: laid all the same.
  - *the bench,* on the reference machine: 50 fall on one tick at walls beside the siege, near and at 90 m. The tick
    stays under 8 ms, or the 250 go down.
- **Hold:** the five cases, and every change of the table above at lead 4 and 6 with each of its words dropped in turn:
  a holder who dies during the notice, a second mob during a push, a friend's blow on the tick a push is through. In a
  doorway, on stairs, on a ladder, in the air. On the ground the corrections are no larger than the table's; in a jump,
  on a ladder and in a fall they are written down. The five cases also at every phase of a tick, from a jump, and with
  two words lost. Thirty round one, as above: wounds come by the clock and no sooner. The step is alike on the old
  ground and the new, the slower pace is rounded alike on both sides, and a replay stays in its limits on the reference
  machine: 500 µs for 12 ticks, 3 ms for the longest. Held on a steep bank. Thirty hunters and seven players near, with
  full datagrams: the one that reaches is told on every tick from its first.
- **Demand:** two on one tick at one victim; an answer after the asker went, turned away or was replaced, after new
  money came in, and at midnight; an empty purse; asked again too soon; paid, and met again, with a restart between.
- **Clocks:** the same unseen fights and ways with `advance` called each tick, each second and each hour, and with cuts;
  things across a way among them.
- **Planted faults:** an end without its own check, a spread of its own for unseen fights, a clock for each mob, a grip
  without notice, a demand by aiming alone, a mob's body loaded alive.

**It is disproved if** a player who runs on the ground over the test link is corrected by more than the table says; if
shots agree less than written there with 8 ticks; if thirty mobs wound faster than three; if seen and unseen lie outside
the bounds; or if the tick grows by more than 0.5 ms.

## Steps

Each is one merge that builds and passes, with its own part of the save. The owner plays the third, fourth and fifth.

1. **health-and-end:** the row, `hurt`, healing, down, the end for characters, bodies, the new character. An operator's
   command strikes. The range at the front with its queue, the seat without an actor on the wire, and what ends at a
   departure, are here too. After slice/goods, slice/one-day and slice/rivals' step 3. *Seen:* one is struck down, dies,
   lies there, and comes in anew.
2. **strikes:** weapons, rounds, the act, the places kept, mobs and players as targets, mobs' bodies. After 1. *Seen:* a
   shooting ground with moving targets and a slow link.
3. **holds:** the reach, the grip in the shared step, pushing off, the clock. After 1 and 2, as blows make mobs let go.
   *Seen:* thirty in a yard and one in a doorway.
4. **got-up-and-robbed:** medicine, the opening on somebody down or dead, taking. After slice/use-and-ask and
   slice/word-of-mouth.
5. **demands:** the key, the player's choice, `Threatened`, yielding and running, the day's bit. After 2 and
   slice/reasons.
6. **persons-fight:** persons who strike, seen and unseen, meetings, mobs that hunt persons. After 3 and 5.
7. **across-a-way:** things that bar. After slice/reasons and slice/word-of-mouth alone.
8. **harm-measured:** thirty days, pairs, load, the owner's course, decisions to record.

## What it asks of others

- *The engine's lead* has read this page and agreed (2026-12-28) to the grip and the pace in the shared step, the 4
  bytes and the last idle bits, the rank of a reaching mob, planted mobs, mobs' bodies in slots and the 8 ticks back.
  Open: persons among the looks. They see the diffs of steps 2, 3 and 6 before a merge.
- *The looks lead:* the poses, in the order reaching, holding, lying, hands up; a reaching clip of 0.6 s at least. A
  lying pose for each kind that can be down or dead and has none, the zombie first. This slice brings its measures for
  slice/prone's boxes, in step 1 for persons and in step 2 for mobs, and the slumped pose with its boxes for each.
- *Slice/away:* that time stands still in the row of somebody who is gone. Whichever comes first builds it.
- *Slice/one-day:* a body that lies, a leg that ends where somebody is held. *Slice/use-and-ask:* pointing at one who
  lies. *Slice/prone:* the boxes and the lying body for whoever is down or dead, of any kind, the time to rise in
  `lying`, and value 3 of the action. *Slice/goods:* 16 more holders, and `die` for played persons. *Slice/making:* a
  blow ends being at a work.
- *Slice/reasons:* the envelope `Threatened`, asked out of turn, the ask `down`, and health's deadlines first in a
  millisecond.
- *Slice/word-of-mouth:* the deeds `demand`, `blow` and `killing`. Whoever is struck and lives has a word of it.

**Records that change** with their step: D-HQ4LCC5R2F3YULII (the times, the bound on mobs' bodies), D-G7T6KRHCL4YTRXLC
(a join waits where it was declined), D-SRAKWAAKX66M42PW (the mobs' room), D-PLHL4VJV6T22U665 (who holds a slot),
D-WVI7RZ4E2DOVIKAN (the idle bits are used up). New: the 8 ticks back, the grip in the shared step, one health.

## What was weighed and turned down

| Instead | Why not |
|---|---|
| No going back: aim ahead of what one sees | at 5.0 m/s and 4 ticks a target is 0.67 m beside its picture, about a body's width |
| A moment after each change in which no blow counts | the owner's word is that whoever goes on hitting kills |
| A table of odds for unseen shots | spread, box and aim change with each strike, and one direction drawn is as cheap |
| The server alone holds a player | every held player is pulled back at each word, for as long as it lasts |
| A clock for each mob | thirty mobs kill in a second, and what one can do no longer counts |

## What can still go wrong

- *A reach may be dull or unfair.* Everything hangs on 0.6 s. The owner plays 0.5, 0.6 and 0.8 before it is set.
- *Bodies told seldom are drawn wrong* when they turn, and no going back mends it. Step 2's figures show how often.
- *One shooter who goes on kills within a second:* three shots at 0.4 s. A lying body has a low box, so one must aim
  down at it. The owner sees it in play.
- *Persons who go down unseen* may die too often, as nobody comes. The long run counts deaths for each month.
- *Hordes that hunt persons* leave the players alone and empty a place in one night. The step's long run has a horde
  beside a place.
