# Design: hordes nobody is near

A zombie that no player is near becomes part of a **horde**: one line in a table, that says what kind they are, how many, and where. The line goes on moving. When a player comes near, zombies come out of it again, out of that player's sight, and keep to it. The core has no word for zombies, so in code a horde gets a neutral name.

Figures marked *est.* are reckoned and not measured. "Costs" says which run settles them. "Reads" are single looks at a voxel of the ground. "The reach" is how far sideways the server tells a player of others: 96 m in the base game's content.

## In short
- A horde is a kind, a count, a place and where it is going. It walks straight at half a metre a second, rests, and goes on. It reads no ground, so nothing stops it.
- Within 160 m of a player it comes out, one zombie at a time. The live ones keep to its place as it goes on.
- One comes out only **outside every player's reach**, where no client is told of it, and on real ground with room for its body. Without such a place it waits, for as long as it takes.
- A zombie farther than 224 m from every player for a minute goes back into its horde, or into one near by.
- Taking one off the count and putting its body in the world is one act. So none is lost or doubled, in play or over a restart.
- A new world starts with hordes, drawn from the server's secret seed. They are saved with the world.

## What a horde is
A line in a fixed table: its number, its kind, how many are folded in it, its place, its home, where it is going, how many trips it has made, and how long it still rests. Three more numbers serve while it comes out: how long it has waited, how far its search for spots has come, and since when no player is near. That is about 80 bytes *est.*, so a table of 64 is some 5 KB. The place is in whole numbers and has no height.

- **The line lives as long as any of its zombies,** folded or out. With all of them out it still travels and rests. Each live one knows its horde's number, and how many are out is counted from them.
- **One kind to a horde.** A kind takes part through an optional entry in content (D-SAINYWY2CZTTDPCV). A kind without it stays a body for ever, as today.
- **2,048 is a limit on the members of all hordes together,** folded or out, and not a table. The 128 of one horde count both too. So a zombie always finds room in its own horde.
- **Its number is never used again.** Everything drawn for it follows from the secret seed, that number and the trip.

**Against a line for every zombie:** 2,048 lines, some 16 to 24 KB, would keep each one's place in the crowd. Nobody has seen that crowd since it folded, so nobody could tell.

### What content says
- *Of the server:* how many hordes (64), how many zombies in them all (2,048), the most in one (128). The distances (160 and 224 m), how near a horde has to be for folding into it (64 m), the wait before folding (60 s), the ground for one body (4 m²), how far from the horde's place one may come out (8 m, after 10 s 32 m), and how far from changed ground (16 m, or nought for no such rule).
- *Of the kind:* its horde's pace, how long it rests, and how far from home it goes.

Refused at load, by name:
- seeds that could pass the table or the sum, at their largest
- coming out so near that even the widest spots could lie in the reach: 160 − 32 has to be more than 96
- folding nearer than 160 + 64. Then a zombie that folds could land in a horde that is just coming out
- a kind with this entry that does not wander, since it could not keep to its horde

## How it moves
Each tick the server runs, every horde takes its step on the straight line to where it is going. When it is there it rests, 5 to 15 minutes. Then it draws the next goal, up to 600 m from its **home**, the place it was seeded at. Without a home hordes would drift off without end, and the land would empty.

- **Pace: 0.5 m/s.** A live zombie wanders at 0.9 m/s with pauses, which is about 0.52 m/s *est.* if all its legs lead the same way. So the live ones keep up, and catch up while it rests.
- **On an empty server** it moves the same (the owner's C2). While the server is stopped nothing moves.
- **What stops it: nothing.** There is no sea, in today's world or in the map's design, and no edge sideways (D-NSOU4ADVCOQXUYOB). It crosses a cliff, a house or a player's wall. Nobody sees a line in a table, and what comes out is put on real ground. So walls and pits no longer hold a zombie that has folded.
- **What draws it: nothing in this slice.** The loudest noise carries 14 m. What should draw a horde later only has to set its goal.

**The live ones keep to it.** One that is more than 8 m from its horde's place wanders toward it, leg by leg. Nearer than that it mills about, as today. A hunt comes first, and after it the zombie goes back toward its horde (question 2).

**A player who stays in one spot** is therefore passed, and zombies do not gather there. In a model of these rules on open ground, with no engine in it, one player stood still for 30 days, in six worlds. Hordes came out near them 557 to 1,797 times. At most 187 zombies were live, and on the last day the number still went back to nought. Ground that holds some of them is another matter ("What is most likely wrong").

## Folding
Each zombie is looked at **once a second**. One that is found farther than **224 m from every player at sixty looks in a row** folds. Distance is measured as the server measures the reach: the greater of the two ways sideways. A player who dashes in and out between two looks does not count. That harms nothing: a player is told of it only 128 m farther in.

- **Why 224 m:** it is the 160 m of coming out and the 64 m of the next rule. Whoever folds is farther than 224 m from every player and within 64 m of the horde. So that horde is farther than 160 m from every player on that tick, and is not coming out. Nothing goes round in a circle.
- **Where it goes,** the first of these that holds:
  1. into its own horde, if that is within 64 m
  2. into the nearest of its kind within 64 m whose line has room
  3. into a line of its own, if one is free. It keeps the home of its old horde, and others left behind with it join it by the second rule
  4. nowhere. **It stays live,** walks on toward its horde, and is asked again. The report counts these. Nothing is ever put into a horde farther off
- **Room in the sum.** One that belongs to a horde is counted already. By the second and third rule its membership moves in the same act, so it needs room only in the line. One without a horde, like the 48 of today's demo, needs room in the sum as well. Where it begins a line is then home.
- **A newcomer sets its horde's wait and search back to the start.** Otherwise it would inherit the 32 m of a horde that waited its 10 s and has only just been left. This never disturbs a horde that is coming out, for the reason given at 224 m.
- **Why a minute:** who loses the connection and is back soon finds the zombies where they were. In single-player the server stops with the game, and the live ones are saved as they stand.
- **Not in the air.** One that falls folds after it has landed. One with a block in its body folds like any other, and comes out on free ground.
- **What is lost:** its exact place, which way it faced, what it hunted, and that it was stuck. What becomes of wounds is for survival-loop to say. The smallest answer is that they heal.

## Coming out
This is the owner's policy (call 5), step by step.

1. **Which hordes.** Each whose place is within 160 m of a player and that has zombies left in it.
2. **Who goes first.** The hordes take turns, each trying one spot, so none can hold up the others. A tick ends the round after **64 tries or 500 reads**, whichever comes first, and the next tick goes on with the next horde. Tries need a bound of their own, since most refusals read nothing.
3. **Where it should stand.** Spots lie on a spiral about where the horde is on that tick, one for every 4 m², tried from the middle outwards. That is 50 spots within 8 m, so a horde of 48 stands there whole. Neighbours are 1.7 m apart, where a body is 0.7 m wide and a pack keeps 0.5 m.
4. **How far beside.** 8 m from the horde's place at most. After 10 s of waiting 32 m, which is 804 spots, and each zombie placed out there is counted as an exception. Of a horde of 128, some 78 wait their 10 s.
5. **What a spot must be,** the cheapest first:
   - outside every player's reach ("Out of sight")
   - clear of other bodies
   - more than 16 m from ground that anybody changed
   - real ground that bears the body, with nothing in it ("Legal ground")
6. **A free slot** in the table of live bodies. If there is none, nothing is tried on that tick, and the waiting counts on.
7. **It comes out** through the same door as every other zombie (D-SRAKWAAKX66M42PW), and the count goes down in the same act.
8. **Otherwise it waits,** without end, as part of the horde and still travelling. After the last spot the search begins again from the middle, turned a little. The report shows how many wait, the longest wait, how many came out as exceptions, and what refused them: a player, a body, changed ground, the ground, no slot.

The wait and the search stand still while no player is within 160 m. They start anew after a minute of that, once nobody is left inside, or when a zombie folds into the horde. So a restart, which leaves the server empty for some seconds, does not clear them.

**Two players from opposite sides:** every spot is tested against every player. If they cover all of it between them, it waits.

**How much time there is,** from the 160 m until the horde's nearest spot is in the player's reach, with both coming toward each other:

| Player | A fresh horde, 8 m | One left after it widened, and met again within the minute, 32 m |
|---|---|---|
| On foot, 5 m/s | 10 s | 5.8 s |
| 20 m/s | 2.7 s | 1.6 s |
| 30 m/s | 1.8 s | 1.0 s |

On free ground a horde of 48 needs about half a second at most *est.* What waits its 10 s in a fresh horde comes out beside or beyond its place for a player who keeps on toward it on foot, and behind one who has driven straight past. For one who stops, turns or comes back it may be any side, always outside the reach.

### Out of sight
**The rule: strictly farther sideways than the reach from every player, at the tick it is put there, however high or deep they are.** Players have joined and moved by then on that tick, and are told only after it. The server tells of others in a box, 96 m sideways and 48 m up or down, its edge included. So no client is told of a zombie where it comes out, and this needs no look at the ground. It holds on any hill, by day and at night, at the longest view of 184 m, and with a camera behind the player, which is to come (B-VQSGKBTRW4UB5PSD).

**The screen shows it a little later.** For a player who walks toward it, on a link that loses its first word once at most, it is first drawn some 92 to 96 m off *est.* On a link of 100 ms there and back the first word is under way for about 1 m of walking. If the tick had no room for it, or it was lost once, up to half a second more goes by, 3 m on foot. At 20 m/s the same delays are 3 and 10 m. It is so today with every zombie at the edge.

What these figures do not cover:
- *Joining.* Who joins may first see a zombie that is already live well inside 91 m, wherever it stands.
- *Repeated losses.* Each one more adds up to another half second.
- *Going away.* A client may go on drawing one it already knew beyond the reach, until it hears that it is gone.

**It turns up from one frame to the next** (L-4EDSCURSHCKOCKRP), 10 pixels tall at 720p and 14 at 1080p. At the default view of 128 m a third of it is fog there, and at 184 m none. From a height it shows at 48 m. That stays until the owner has seen it with hordes, in step 1's demo.

**The price of the rule.** Whoever is suddenly in the middle of a horde finds nobody of it near, after joining or after dying, until they or the horde have moved some way. Only those that were live already are there.

**The approved rule, worked out.** Call 5 allowed more: also nearer, outside the player's field of view or where hill or wall hides the spot.
- *Reads.* One line of 96 m crosses 244 voxels on average, and 480 to the farthest corner. To accept a spot, every part of the body has to be hidden. Fifteen lines are some 3,700 reads on average and 7,200 at the farthest, 3 to 6 ms *est.* for one zombie and one player. Even that is no proof, since an opening can lie between two lines.
- *Night* must not count as cover, since a player has lamps and a brightness setting. *A hill* hides, since the lines read the ground. *The longest view* changes nothing, as no client has been told of one that comes out outside the reach.
- *The field of view should go.* It lets one appear right behind a player, who may turn at any moment.

### Legal ground
The generator says at which heights ground may bear something at a spot. There the server asks the check a far zombie's own ground gets (`server/src/sim/reduced.rs`): nothing in the body, something under it. It reads the world as it is, edits included, and needs no loaded chunk.

- **Cost:** a zombie's body fills 16 to 36 voxels. With what bears it and a second height, 20 to 60 reads are likely *est.* One that needs over 128 is refused.
- **Something under it** means that it touches ground. One may come out on an edge.
- **Not the topmost block of a column,** which may be a roof. By the land's height they stand on the ground and on ground floors, in houses too. Under an overhang the height may be wrong, and then the spot is refused.
- **Changed ground.** A spot is refused if a chunk within 16 m of it was changed by anybody. That covers most bases, but not the untouched middle of a very wide yard.

## Hordes in a new world
Content names them: a kind, how many hordes, the least and most in one, the area about the start, and how far from the start they keep. A horde may be given its place instead, as the demo's first is. The rest is drawn from the **secret** seed and the horde's number, so no client can work out where they are (D-FM5HROUS7T3JWQNK).

- **The area** is a square of 4 km about the start, since the world has no end. Land beyond it holds none.
- **How full.** Reckoned for a straight walk at 5 m/s, with hordes that stand still. It is an average and not a promise:

  | Hordes | Of | Area | Zombies, about | One in reach every *est.* |
  |---|---|---|---|---|
  | 40 | 8 to 48 | 4 km | 1,100 | 7 min |
  | 20 | 8 to 96 | 4 km | 1,000 | 15 min |
  | 40 | 8 to 48 | 2 km | 1,100 | 2 min |

  On the new map they gather at places, so towns are fuller and the country between is emptier than this.
- **A world that exists already** gets none (D-REPCQO4RHZF3I3F3). The save's format changes, so older worlds are refused anyway (D-D6P6OYIFXHKOTV7Z).

## Saving
The table goes whole into the one image that holds the world (D-AFK5LZ6EBNA5JZ4Z), the wait and the search included, with the number the next horde will get. A live zombie's record grows by its horde's number. Times are saved as what is left or has passed, since the count of ticks starts anew with the server.

- **A restart while a horde comes out** needs no rule. Bodies and counts are saved at the same tick, and the search goes on where it was. Only the looks before folding start anew.
- **After a kill** the world is as the last finished save has it, bodies and hordes alike. No more than a minute is ever lost.
- **A save with more hordes or zombies than content has room for** is refused and says what to raise, as with bodies.

## The same every time
Everything follows from ticks, whole numbers, the table's order and draws from the secret seed. The new code joins the part of the server that is checked for clocks and chance (D-F7KKKDRXO7MCKKZR).

- **Time is counted in ticks that were run.** A slow host skips numbers of its clock, and a look that went by those numbers would be missed. Only the hold on a freed slot goes by them, as today. So a replay is given the numbers of the ticks that ran, beside the inputs.
- **Ties:** hordes go in the table's order, zombies in the order of their slots. Of two hordes equally near the first in the table counts. Zombies that fold on one tick do so one after the other, so the second may join the line the first one began.
- **Trips that end on one tick** each draw from their own horde's stream, so their order does not matter. With the map one horde a tick may search for a goal, the first in the table. The others rest on.

## The tick
After the players have moved and before the far zombies get their turns, the hordes take their step, then a thirtieth of the zombies has its look, then hordes near a player come out. Who comes out stands until its ground has been checked, like any zombie new to the server. The part has its own line in the tick's times.

**Hordes come out after the joins, and that has to stay so.** A freed slot is held back for a while, and a player who joins, or comes back to their character (task/leave-and-rejoin), may have to wait for one. After the joins, hordes can never take the slot such a player waits for, however fast zombies fold and come out.

### Costs
Beside L512 (504 zombies and 8 players), whose tick was 2.2 to 2.4 ms at its slowest hundredth, of 8 ms:

| Part | A tick *est.* | Why |
|---|---|---|
| 64 hordes step, and are measured against 8 players | under 5 µs | 64 additions, 512 comparisons |
| A thirtieth of 504 has its look | under 5 µs | 17 × 8 comparisons, and 64 more for each that folds |
| Coming out | about 0.5 ms | 64 tries and 500 reads at most. A read was 0.8 µs in L512's mean, but these lie far apart and share less |
| The new ones' first check | none new | inside the bound far zombies have |
| Saving | some 5 KB of table, and 4 bytes a zombie | – |

- **500 reads** place eight zombies a tick at 60 reads, and three at 128. A height, a look at the 1,024 chunks that may be changed and a look at the 504 bodies are not reads. So the third line is the weakest figure here.
- **Step 1 measures the pass by itself:** on cold ground with spots far apart, on ground where every spot is blocked, and with every try refused before its first read.
- **Step 4 measures it under load,** in the world scenario on the reference machine at the performance setting, on a table of exactly 504 zombies and 8 players:
  1. *L512 with 2,048 folded,* 16 hordes of 128 out of everybody's reach.
  2. *Coming out with a full table.* Two groups of players go to and fro between hordes, and folding waits 2 s there and not 60. So zombies leave and come out all the time while the table is nearly full. This also serves B-3RKDRXTYZE6LHFDJ.
  3. *No legal ground.* The crowd is live but for a few slots, since nothing is tried without a free one. The hordes near players stand on ground built so that no body fits. The 16 m rule is off in this phase. Otherwise that ground would be refused before its first read, and only the cheapest refusals judged.
- **What is judged:** in the first phase every tick, in the other two every tick on which a try was made. Ticks that placed one and ticks that refused every try are reported apart, at least 1,000 of each.
- **What would disprove it:** the tick's p99 over 8 ms in the first phase or in either kind of tick. 0.1 ms for the new part in the first and 0.5 in the other two are provisional, and step 1 sets them.
- **On ground of facets** the check counts other things than voxels. The far zombie's bound has to be set anew there (slice/faceted-ground, PLAN.md, point 5), and this one with it.

## The bond to the map
| Asked of the world | Today | With the map |
|---|---|---|
| A goal for this horde | a drawn point within 600 m of its home | the place of a square, town, village or farm, within 1.5 km of its home |
| The heights at a spot where ground may bear something | the land's height, a few voxels up and down | a few heights by the map's evaluator, each then checked like any other |

- **The search for a goal is bounded.** It draws eight squares within 1.5 km and takes the first with something in it. If there is none, the horde goes to a drawn point, as today.
- **What the map's builder should offer:** where a square's place is and what it is, without its roads. A town takes its region's nine squares to know. What an answer costs is *not known*.
- **Heights, and not the height.** The map's evaluator answers for a point in three dimensions, since a tunnel has land over it.
- **Squares that are not ready.** A square is there from its tick on, and not when a worker is done (D-XTTCPLC6TUQITMYH). A spot is 192 m from a player at most, and the player has asked for squares within 368 m. So a horde asks for none itself. When eight join at once, a square may take 12 s, and the horde waits for it like for any ground.
- **Going over to the map** is a step with its own size: goals, seeds, heights, waiting for squares, the read bound, and the distances in content. The slice can be built on either world.

## Where the approved plan is overtaken
| Plan | Now | Why |
|---|---|---|
| Ground checked "against held blocks", tops of columns as candidates | The world's ground itself | Far zombies read it without loaded chunks since the owner's word of 2026-12-22. Tops are roofs |
| "Regional" hordes, "density per region" | A horde has a place. Seeds have a number and an area | There are no regions in the code, and the world has no end |
| Unseen by field of view and line of sight | Outside every player's reach | "Out of sight", question 1 |
| Outside a player's "volume" | Two distances and a wait | "Folding" |
| 512 live | 256 bodies in any world one can play, 512 in the measured crowd | A client that draws refuses more (D-PAK4L33SHA4XJCYR) |

## Tests
Module tests on a small table:

| Test | Catches |
|---|---|
| Fold 40, move with nobody near, come out: folded and live add up on every tick | a zombie taken off the count and not placed, or the other way round |
| A save and a fresh start at many ticks, among them just before 10 s and just before the only legal spot | one saved as both or as neither; a wait or a search that begins again |
| **A player in the middle of every horde, so that each try fails before its first read: the tick ends after 64** | a round without end |
| No ground near: nothing before 10 s beyond 8 m, nothing ever beyond 32 m | giving up, or a zombie in a block |
| At every placement, no player within the reach or exactly on its edge, with one on a tower, one in a cellar and one who has just joined | the rule applied to the horde's place, to the nearest player, or before a join |
| Live table full, then one slot free | a count that goes down though nothing was placed; one horde that takes every slot |
| A player knocks while zombies of a full table fold and come out on every tick | the player not in on the first tick with a slot free of its hold |
| A horde with no legal spot beside one with many | a turn that never passes on |
| Over houses, under overhangs, 15 and 17 m from changed ground | zombies on roofs or in a small base |
| 59 looks and 60, back and forth at 224 m, and a dash between two looks | folding by a glance; folding and coming out in a circle |
| Leave while one falls | a fold in the air |
| All lines in use and only a horde far off with room; and, apart from it, none near with room | a zombie put across the world, or lost |
| The sum at 2,048. A member goes to a line near by, and to a new one: both work and the sum stays. One without a horde does neither, and stays live | a sum that is passed; a member kept live though it is counted already |
| **A horde widens, the player leaves, a zombie that was far off all the time folds into it, the player is back within the minute: nothing beyond 8 m before 10 s** | a newcomer that inherits the wait |
| **A player who stands still while hordes come, rest beside them and go, many times over** | a ring of zombies that stays; a horde whose line is gone when its last one is out |
| Led away by a hunt for 500 m, then left | a new home far from the old |
| An hour of ticks with nobody on, and a stop of an hour | movement from a clock |
| Two runs of one seed and one list of inputs: one with slow workers, one with periods skipped, and trips that end on one tick | an order or a clock in the draws; a look that is missed |
| Seeds only in a new world, the same for the same seed, others for another | seeding at every start; places a client could work out |
| Each thing refused at load | content that breaks a distance |

In the world scenario, end to end:
- **no legal ground,** the third phase above: nothing comes out, and nobody is lost
- **two players from opposite sides** of one horde
- **the live table full**, then a slot freed
- **a kill in the second phase,** and a start: live and folded add up to the last save's count
- **crossing the edge on foot,** on a clean link and through 100 ms with 2 % lost. It would disprove the figures above if one were first drawn nearer than 91 m, other than one whose first word was lost twice in a row, about 1 in 2,500 *est.*
- **joining beside live zombies.** They are drawn wherever they stand. What is judged is that none of them came out within the reach of the one who joined

## What is most likely wrong
- **The live table fills.** 248 zombies for eight players far apart are 31 each. Part of a horde of 48 then passes unseen. Smaller hordes or a shorter wait before folding would help.
- **Zombies held up.** A live one walks straight and slides along what it meets. In a closed yard, a room or a pit it stays when its horde goes on, and is live as long as a player is near. How many that are is *not tried*. If it were 2 in 100 each time they come out, the model has 29 to 209 of 248 held up after a month about a player who never leaves. The report counts live ones farther than 64 m from their horde. If they add up, the smallest cure is that such a one, outside every reach, may begin a line of its own nearer than 224 m.
- **A pit, a pen or a siege ends for those that fold,** once everyone has been gone for a minute: their horde walks on, through the walls. So a player alone and besieged, on a server that runs on, can find them gone after logging in again. It comes with folding itself. One that finds no room, with its horde gone on, no line free and none near with room, stays live and stays there.
- **Small hordes add up.** Each group left behind takes a line. If they fill the table, the smallest cure is that a small one joins the next it comes to rest beside.

## Decisions
**Leans on:** D-JVZKFAZKHJMQBQBJ (tiers by place), D-SRAKWAAKX66M42PW (one door for new bodies), D-REPCQO4RHZF3I3F3 and D-AFK5LZ6EBNA5JZ4Z (saving), D-ACRGUUGY43XFEXGW (time runs while the server does), D-FM5HROUS7T3JWQNK (secret seed), D-SAINYWY2CZTTDPCV (a kind's optional entries), D-XHG43SCZO5D6CRO3 (wandering), D-4CAVBY52XNUR55NB (straight walk), D-V7BDVW6K5X63QNOG (no column tops on the tick), D-PAK4L33SHA4XJCYR (256 drawn), D-XTTCPLC6TUQITMYH and D-TE7AWNQDQ62GY3AB (the map).

**Amends,** when built: D-JVZKFAZKHJMQBQBJ's line "outside every player's volume" becomes two distances and a wait. D-REPCQO4RHZF3I3F3 gets hordes beside the mobs.

**Cornerstones:** none stands in the way. The table is fixed at load, and when it is full that is counted and nothing grows (D-PSG42SGCEEZ762OS).

## For the owner
Four choices. The first option is what we recommend.

**1. Where may a zombie come out?** A zombie must never appear before your eyes.
- **a. Only outside every player's reach, more than 96 m away. Recommended.** It holds on any hill, at any hour, with any camera. The price: join or respawn in the middle of a horde, and nobody new is near you at first. So on a shared server, a player who is alone can mostly shake off a siege by logging out for more than a minute. Only a zombie that finds no horde with room stays where it is.
- b. Also nearer, behind hills and walls, whichever way you look. A town you log into has its zombies in the next street. It is one more step to build, and the dearest part of all. Now and then one could be seen through a gap, and a camera behind you may see over the wall.
- c. As you approved it: like b, and also in the open outside your field of view. One could then stand right behind you out of nowhere.

We build *a* first in any case, so you can play it and add *b* afterwards.

**2. A horde on its way comes upon you and does not notice you. What does it do?**
- **a. It walks on, and is gone after some minutes. Recommended.** The world has a life of its own, and hiding works. It also keeps zombies from gathering about somebody who stays at home. They walk straight on and slide along what they meet. They do not find a way round a house, so one that is caught in a yard stays there.
- b. It stops where it came out, and mills about until you leave. Simpler. But every horde that passes stays, until no more can come out.

**3. Where do hordes go?**
- **a. From place to place: towns, villages, farms. Recommended.** You learn where they are likely to be. Until the new map is there, and where no place is near, to random points about their home.
- b. Always to random points about their home, on the new map as well. Then towns and farms do not draw them.
- c. Slowly towards players. More fights, and nowhere is quiet. That belongs with noise and night, in survival-loop.

**4. How many?** All of it is content and can be changed later, for new worlds.
- **a. 40 hordes of 8 to 48, over 4 by 4 km. Recommended.** About 1,100 zombies. On average you meet one about every 7 minutes on foot.
- b. 20 hordes of 8 to 96. Rarer and larger, one about every 15 minutes.
- c. 40 hordes of 8 to 48 over 2 by 2 km. One about every 2 minutes. None starts farther than about 1 km from the start, though they may walk beyond it.

**Not asked, but good to know:**
- They stand in a demo set at first. The base game gets them when zombies can hurt you.
- A world one can play has 256 bodies at most, as you ruled: 248 zombies beside 8 players.
- None comes out within 16 m of ground that anybody changed. In a very wide yard, whose middle nobody ever touched, one can.
- At 96 m they turn up from one frame to the next, as today. Step 1's demo shows whether that wants fading in.
- Your demo world starts over with step 1, since the save changes.

## The lead's to choose
- **The numbers:** 64 hordes, 128 in one, 160, 224 and 64 m, 60 looks, 4 m² a body, 16 m from changed ground, 64 tries and 500 reads a tick. All but the last two are content.
- **The 2,048 count those that are out as well.**
- **Who is left behind begins a line with its old home,** and hordes never merge.
- **The name in code.** "Band" fits any game, but the generator has an overhang band. "Troop" is free as far as we looked.
