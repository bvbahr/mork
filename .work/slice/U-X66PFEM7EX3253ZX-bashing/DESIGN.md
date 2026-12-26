# Zombies bash what blocks them

Right after slice/tiers. It stands on that slice's straight walk, whose states, sample and obstruction it uses (`server/src/sim/states.rs`; the design behind them is in history, `dp dig U-QQ76ELLU6Y3NYRXD`). The owner answered its questions on 2026-12-23 (sheet drive-calls/2026-12-23-walk-and-bash; the end of this file). Nothing was built or run for it. "Estimate" marks a figure nobody has measured. Sizes are in slice/tiers' unit.

**What the first playable is:** a wall between you and the horde breaks block by block, and they come through.

**Left out:** zombies hurting players, noise from bashing (only players make noise, D-TDBHLMSH64FG3TOK), repair, drops and rubble, collapse of what a broken block held up, bashing by far zombies. **Players' digging is not touched:** today a dig removes a block at once, and this slice leaves it so.

## What is settled already
- Every built block is a target, and a hit does damage only above a threshold (the owner, B-Q3WXZ457HJEKWNX6).
- Terrain is a target like a building. What a wall is made of decides whether it holds: brick is too hard for an ordinary zombie and wood just is not (the owner, 2026-12-25).
- A broken block is an ordinary edit of the shared world (D-3SOHCVQ423MB7P2D).

From deadvox come the threshold, durability that hits wear down together, and bashing only with no way past. Its slower bashing towards a mere noise is left out, to start with one rule.

## Design

### 1. When it hits
All of these must hold in the same tick, after its step:
- it is *blocked*: not `hunt.stuck_m` on from where it stood for `hunt.stuck_s`, with an obstruction that is there now;
- its last hit is `bash.interval_s` ago.

There is no limit on what a single tick moves it. There was one, the same speed taken tick by tick, so that a zombie that has just begun to slide past would not hit. But the pack's push moves a held zombie one to three centimetres in a tick and back again, and more than half of those at a wall never hit at all. Without it, one that slides off can still hit, once, until it is 0.15 m from the place it is measured from.

**From step 3 on a hit is the end of a swing.** When all of these hold, less `bash.windup_s` of the interval, it begins a swing, and clients are told. The hit is due when the wind-up ends, and all of it is asked again then: if it no longer holds, the swing missed and does nothing. Swings begin at least an interval apart, a missed one too. A swing told only once it has hit would leave the client two bad pictures: an arm that jumps more than a metre to be there with the damage, or one that arrives almost half a second after it (measured on task/moving-zombie's strike). A player also sees what is coming, which the hit on a player will need as well.

The hit is dealt in that tick, but a block it breaks falls only after the tick's last mob has stepped. A player's light is worked out once a tick, so a wall gone between two mobs' looks would have the later one see with the light of one world through the walls of another. A block due to fall is not hit again. There is never a pending hit: a swing under way promises none. One whose hit the tick has no room for (section 4) lands in the next tick instead, where all of this is asked once more: were it a miss, zombies that swing in step would stay in step, and the last of them would wait for as long as those before it have walls to break. Its next hit is an interval after the tick it lands in, not after the one it was due in. So no two hits are closer than the interval, and zombies in step fall out of it.

**It only knows what it perceived.** Every rule here uses the remembered place, never where the player really is.

### 2. Which block
- **Stopped by a block:** the solid blocks its body would enter one block further on, along the stopped axis on which its goal is farther off. That is 2 or 3 wide and 4 high. An axis counts only if the remembered place lies that way along it, and either farther off than a hunter walks to or as the farther off of the two axes: the pack's push is in the step, and it alone must not pick a wall.
- **With a block inside its body:** the solid blocks its body overlaps, and no others. Nothing ahead of it frees it.
- **Within reach, with a block between:** the obstruction on the line to the remembered place, and nothing else, since only the line has to open for it to be at you. Without this it would stand still at a window with you behind it.
- **A ladder** lets a body through, so it is a target only where it is in the way: its top, when that is what a zombie stands on above its place (section 3).
- **Among several:** first those it can break, or it would beat on brick with wood beside it for good; of them the one with the least durability left, if any is damaged; then the one nearest the middle of its body; then by position. Neighbours finish one block together, and every run picks the same one.

It goes on until its body fits. In a tall wall one block thick that is about 8 blocks (2 wide, 4 high), 12 if it stands badly.

### 3. Above and below
Without a rule nothing happens here: a zombie right under your remembered place has arrived, and one that sees you overhead walks to and fro. The rule applies to a hunter more than its step height above or below its place that is one of
- *at it:* within its kind's `hunt.arrive_m` of it across, 0.25 m for the zombie.
- *held near it by its pack:* within its reach (1.5 m) of it across, and getting nowhere with no block in its way. It goes on pressing toward the place.

It hits what lies *between*: the blocks that its own body, set at the place across, would meet in the first layer it cannot pass there.
- **Place above:** the layers from its head up, no higher than the place. The block is no more than its reach (1.5 m) from the top of its head, and nothing solid is over the middle of its head below that layer. A ceiling higher than 3.3 m above its floor is out of its reach.
- **Place below:** the layer it rests on, a ladder's top counted as a block.
- Ground the server does not hold is nothing to hit.
- Section 1 holds with this state in place of *blocked* and these blocks as the obstruction. Where its body would pass, or nothing is within reach, it does not hit, and it forgets as anywhere.

One at its place stands still while the place is above, or while something lies between. Over an open way down it has not arrived: it walks on to the place itself, seen or not, until it drops, and a block that stops it on the way is hit as anywhere. Standing within 0.25 m, it could be left on the rim of the pit you are in.

Why so:
- The second case is there because the first alone fails with more than one. Only one body fits in 0.25 m, and the pack's push moves it out again: two, three or four zombies under a roof never landed a hit in 60 s, where one alone broke through in 8.
- *At the place, not about its own body.* The blocks over its own head are up to 0.25 m off, or 1.5 m in a pack. One alone opened those and stopped, with you standing on the rest. The rim of a trench over you in the open is left whole, and so is an awning beside the platform you stand on.
- *A whole body, not one block,* so that they go on until the hole lets one through.
- You are 5 cm narrower to each side than the game's zombie. Where you press yourself against a wall its body does not fit, and it digs there: that block is in its way.

It cannot climb through a hole in a ceiling. What it gains is that the floor goes from under you.

### 4. Strength, damage and breaking
**Content.** All of it is required where it applies and refused at load if missing or out of bounds; there are no defaults.
- Actor kind: `bash: { strength, interval_s, windup_s }`, optional, needs `hunt`. Absent means it never bashes. The wind-up is no longer than the interval; it is the moment the damage lands, and the model's strike is timed to it (section 6), so that the arm and the damage arrive together.
- Every block: `toughness: { threshold, durability }`, or `null` for one nothing can damage, which another game may want. It does not follow from whether the block is solid: a built ladder has a toughness too. A content test says of every block of the base set whether zombie_1 breaks it or it holds.
- Server, when a kind bashes: `world.bash: { damaged_blocks, breaks_per_tick, damage_lasts_s }`.

**A hit does damage only if strength is greater than the threshold;** equal does nothing. It then takes its whole strength off the durability.

| Block | Hits to break | One zombie alone, through a tall wall one block thick (8 blocks) |
|---|---|---|
| lamp | 1 | – |
| glass | 2 | 16 s |
| dirt, grass | 4 | 32 s |
| wood | 8 | about 1 min |
| brick, concrete, stone | hold | never |

These are starting numbers for one hit a second, and arithmetic, not play. A crowd is faster. Which blocks hold, and why, is D-SZX7757CNX3HFAQY.

**Damage** is one table on the server, sized at freeze: place, damage, tick of the last hit, in the order of the last hit. Nothing is added to the voxels (D-WAOXUGTAMGD2HA2M). A block not hit for `damage_lasts_s` is whole again. A full table forgets sooner: it drops the block hit longest ago, and counts it. Any change of a voxel clears its damage, in `Sim::set_voxel`.

**Breaking** is `set_voxel` to air, so saving, light, far mobs standing there and the word to clients follow as for any edit. A tick's breaks are made together, once its mobs have stepped (section 1). At most `breaks_per_tick`, 4 to start; the room for a tick's edits and the smallest outbox grow by it. `set_voxel` is told the cause (player, desk or bash) and each is counted; clients are not told. If the store of edited chunks is full, the block stays and it is counted.

### 5. Keeping at it, and changes of tier
A zombie forgets a player it neither sees nor hears after `hunt.give_up_s`. That was 5 s when this was designed, where a block of a wall takes one zombie 8, so **a hit that does damage sets the unseen count back to zero** (the owner's answer 1). The shipped zombie remembers for 60 s now, by their wish; the rule stays, since a wall may hold one zombie for longer. The remembered place does not move. Once it stands there it has nothing to hit, and forgets once its memory runs out. A hit that does nothing does not count, so at a wall that holds it gives up like anywhere else.

| | Near to far | Far to near | Restart |
|---|---|---|---|
| Target, place, unseen count | kept, goes on counting | kept | gone: a saved mob has none |
| Tick from which it may hit again | kept, as a tick | kept, so a crossing never brings a hit forward | gone |
| Stuck sample | anew | anew, so half a second before its first hit | anew |
| Swing under way | gone | none | gone |
| Damage on blocks | kept, wears off | kept | gone. Broken blocks are saved |

A far zombie deals no hits and so renews nothing; it may forget there. "Far" also covers one near a player whose ground is not loaded yet or whose place is still to be checked: it waits, as slice/tiers has it.

### 6. What a client shows
- **The broken block:** an ordinary edit.
- **The swing:** the model's attack clip. The actor record already carries a player's last build as a kind and an age; a bash is a third kind there, so the record does not grow. Its age counts from the swing's start. When the hit lands is the kind's wind-up, in content; the clip gives the pose and its own moment of the hit, and is started so that the two meet, waiting on its first pose where the wind-up is the longer. So another model needs no code.
  - *Who sees it from its start:* a client is told of it in the tick it begins if the zombie is among the 16 it hears of every tick, or hunts its player from within `close_hunter_m` and the tick has room (D-PLHL4VJV6T22U665). Any other comes in its turn, up to half a second later, and may be shown from partway in or only as it hits. In a crowd of more than 16 that is so for a zombie which hunts someone else beside you. The warning is for the one it hunts. In the besieged R256 half of the others' swings were told by the middle of the wind-up and 6 to 11 in a hundred only at the hit; an early word on them would take some 2 kbit/s. It is left so while zombies hurt nobody, and asked again with their strike at a player.
- **Cracks**, right after the first version (the owner's answer 5), three stages:
  - *The stage* goes by thirds of the durability. It is kept from the hit, since the block may later stand where the sim holds no ground while a player still sees it.
  - *Which:* a client is shown the 64 damaged blocks nearest its player. Every second tick a datagram gives up to 8 of them. Four places are kept for those told before, or a steady flow of new stages would starve them, and what is left over goes to whoever waits. So a crack is told again within 32 ticks, and the last of 64 new ones comes 37 ticks after its hit at the latest.
  - *How long:* a client drops a crack it has not been told of for 120 ticks, 4 s at the shipped rate. That outlives two lost rounds. It is counted in ticks because the rounds are.
  - *Never on a new block:* each chunk's cracks come with the chunk's version after that tick's edits, and a client takes them only for a chunk it knows to be whole at that very version. An edit of a voxel drops its crack at once, and so does the repair of its chunk.
  - *Which budget pays:* the digests. They give up the bytes that a tick's cracks take, so the two together never send more than a full batch of digests. The price is that a lost edit in a chunk where nothing else happens is found some 20 s later, while there are cracks.
  - *How they are drawn:* a chunk with cracks is drawn by the terrain's own shader built once more with cracks on, in place of the plain one. A second layer over the wall would have to be pulled forward, and would then paint over ladders and over zombies close to it. They are judged inside terrain's 7 ms.
  - *Accepted:* coarse far faces show none, since one spans several blocks. With 64 or more damaged blocks near, a healed one keeps its place for up to 120 ticks. The picture runs a few frames behind what the client knows, so a crack may go just before its block does, or show for those frames on a block that has just been replaced.
  - The whole plan, with its tests and runs: the shelf's `briefs/cracks-plan.md`, reviewed twice.
- **Prediction:** none. A client never guesses a hit, a crack or a break.

## What it costs

**The tick.** Direct work only, all estimates, for 256 hunters at walls of eight hits a block: hits 0.01 ms, 0.3 ms if all fall in one tick; breaks 0.2 ms, 0.6 at the cap. **What the whole tick takes is unknown.** Each break also makes the light of every player be worked out anew at their next look, hashes its chunk, and may search a column for its new top. A pursuit with one edit in every tick took 9.9 ms raw on slice/tiers' prototype. Such a wall at 256 hits a second loses one block a tick, which is just that. So step 2 measures it before anything is built on it. First remedy if it misses: breaks fall together on every fourth tick, which cuts how often light starts anew and delays a break by a tenth of a second.

**The downlink**, to one client that has everything in its interest:

| | Payload | On the wire, with some 58 B a packet for QUIC, UDP and IP (estimate) |
|---|---|---|
| One break a tick, its column's top changed | 15 + 16 + 14 = 45 B, 10.8 kbit/s | 24.7 kbit/s |
| Four a tick in four columns, at the cap | 15 + 4 × 30 = 135 B, 32.4 kbit/s | 46.3 kbit/s |
| Cracks, 8 in 8 chunks, 15 a second | at most 93 B, taken from the digests | 0.4 kbit/s more, 7 if it never shares a packet |

Together some 25 to 32 kbit/s at a wall of wood and 47 to 53 at the cap, if nothing shares a packet.

**Memory:** 2,048 places at 72 B, the index by voxel among them, 144 KiB. **Edited chunks:** every chunk a horde breaks into is stored whole for good, out of 1,024 for the world. The runs count them.

## The runs
**B256, the tick.** Four sites with 64 hunters and two players each, as P256. The hunters are the game's own zombie, with the push of its pack: a kind without it does less work and hits almost three times as often.
- *Wall:* before any hunter is spawned, a square ring about each pair, inner side 4 m, twelve blocks thick and six high: three layers of wood, and three of glass as tough as they are, which only this run's content set has.
  - Six high, since a wall of three is no wall for long: the first trial's hunters broke it into stairs and were over it in eleven seconds. They break only what their body needs, four layers, so the two on top leave them no room to step up.
  - Glass on top, so that they see the players through it as they saw them over the low wall. Wood below, so that a break still takes a column's top.
  - Six hits to a block, in this run's content set, where the game's wood takes eight. The hunters land some 170 hits a second. At eight to a block that breaks one in just about half of the ticks, which is the floor below, so chance would decide a fifth. At six it clears the floor by three standard deviations of a fifth's 200 ticks, and the tick has more to do, not less.
  - Twelve thick, so that it outlasts the run whatever the hunters' push does: without it they were through six in 30 s.
- *Admission:* as P256's: a hunter is kept if it sees a player from outside the ring, on ground laid level as R256's is. The run starts at noon, since at dusk, the base world's start, a zombie does not see that far. The hunters' ring reaches 11 m, so they are spawned between the wall and there, a few at each site in turn: site by site, the first wall would be half gone when the last was reached.
- *Keeping it up:* the hunters see the players through the glass, so the siege does not depend on section 5's rule. The players stand still and each lays and digs a block inside the ring every 2 s, which is heard as well.
- *Load:* bashing and the players' edits throughout; the desk lays P256's burst away from the ring in the first fifth.
- *Start:* the judged ticks begin once the last hunter raised has had the time one zombie takes to break a block of the ring, 6 s at six hits. Before that a fifth would judge hunters that are still arriving.
- *What it is not:* the worst light. It is a siege by day, and nobody carries a lamp, as in P256.
- *Checks in each fifth of the 1,000 ticks:* at least 200 hunt; at least 100 are blocked; at least 100 hits a second; a break in at least half of the ticks. If a ring is breached before the end, the run is void and the wall is made thicker. The floors stood before the trial runs, and none was moved for them.
- *Reported:* the tick's p99 and its light, step, look and edit stages.

**R256 besieging, the downlink.** The crowd stands gathered in one ring with 248 hunters round it, all in every client's interest, with breaks, swings, cracks and client traffic on. The busiest client is judged at 500 kbit/s, by the same fifths. B256 cannot say this: it puts 66 actors in an interest.
- *The ring* is 20 m within and six blocks thick, of twelve hits a block, else as B256's. B256's own ring, with all 248 about it, had room at its face for no more than a hundred, and kept them all more than 6 m from the players, so none was told early: a download without what a siege adds to it. Eight blocks of six hits stood for the judged ticks but not for the wait before them, and at their outer face only a hunter straight before a player was within 6 m. Thinner and tougher holds half as long again and has more hunters close from the start, which is harder on the download. It breaks fewer blocks than shipped walls would, which lightens the download by a few kbit/s; the worst below makes that good.
- *The players* stand in pairs, one at the middle of each side, a metre from the wall and three from each other. So each has hunters of its own and of the other's within `close_hunter_m`.
- *What makes it a siege:* in each fifth at least 200 hunt, every client is told of every actor, and every client has, on average, at least one swing a second begun by a hunter of its own within `close_hunter_m`. One hunter held at a wall swings once a second, so that is a siege which never leaves a player. In each fifth a block breaks, the players' builds land as in B256, and no datagram is dropped. A judged run skips no tick, as a slow server sends less a second. A run that misses any of these, or is breached, is void.
- *Start:* the judged ticks begin once every client has had such swings at that rate over a fifth's length. The horde reaches some players well after others, and two runs were void for a player it had not reached yet. Starting later is the harder judgement: the download was lowest in the first two fifths.
- *Warned in time:* on no tick does a client's word of a close hunter's swing wait while the tick has room for it. The server keeps, for each client and tick recorded, what was left waiting and whether there was room, by what it ranked the actors by on that tick. Judging it from what the clients heard did not do: a swing never told is not heard of, and whom a hunter hunted, and from where, had to be guessed between two words. Reported: how long the words waited where there was no room.
- *Not B256's floors.* They were first taken over as they stood, and two runs missed them (about 95 blocked, a break in 0.29 to 0.38 of the ticks) while the download stayed under 431 kbit/s. They are floors on the tick's work. A horde about one place comes together at the middle of each side, so fewer of it reach the wall than at four sites, and that is the game's siege, not a fault of the run. Blocked hunters, hits and breaks are reported.
- *The worst it could be,* reported for each fifth and not judged: over all clients, the most that anything but actors took, with actors at the whole of their budget in every tick, and with zombies breaking blocks at the server's cap in every tick, whatever the walls are of. It is some 482 by the runs so far, and cracks should leave it at 482 to 489. The owner is told how near it is.

## Criteria
In STATE.md, as the owner gave them. Both runs of the fourth are taken on the reference machine's performance governor.

## Steps
Each one merges and leaves the game playable.

1. **Toughness and the damage table** (0.5). A module only: nobody hits yet.
2. **Zombies bash** (1.2). Sections 1, 2, 4 and 5. **B256 runs on the candidate on the reference machine before it merges.** The owner can play it: walls fall, without swings.
3. **Swings** (0.4). The wire and the client. **The besieged R256 runs on the candidate, with client traffic, before it merges.** The owner tunes the numbers here.
4. **Above and below** (0.5).
5. **The gate** (0.4). B256 again and the besieged R256, with steps 1 to 4 in. The first version is whole here.
6. **Cracks** (0.7), right after, in two parts: how they are told and held, then how they are drawn. B256 and the besieged R256 again, with cracks on, before the first part merges; the GPU's runs before the second. The owner judges the look.

3.7 in all, 3.0 to the first version (estimates).

Every step that adds a content entry refuses old saves, step 1 too: the source of the block and actor content types is part of what a save is checked against. Later changes of numbers refuse nothing. Steps 3 and 6 change the protocol, so clients must match.

## Tests, and the fault each catches
All are module tests.

| Test | Fault |
|---|---|
| Strength one below, equal to and one above the threshold; a thousand hits at equal; two zombies' hits add up | An off-by-one threshold; a weak kind that grinds through; a crowd that does not help |
| Damage is gone after its time and not a tick sooner; any edit clears it; a full table forgets the oldest and counts it | Old damage on a new wall, or growth |
| No hit from: a hunter that has slid 0.15 m; one moving within reach behind glass; one in the air; one whose obstruction went this tick | Bashing while passing an opening, or at nothing |
| Through a wall of wood, only blocks its body needed are gone; behind glass at reach, the glass goes; two at one wall finish the same block first | Useless breaking, standing at a window, thinly spread damage |
| At a wall of brick nothing breaks, and the pack gives up and wanders; with wood beside the brick the wood goes | A wall that holds only for one, or that holds them for good; a zombie that beats on brick beside a way in |
| The hit lands a wind-up after its swing is told; one no longer blocked by then deals nothing, and its next swing keeps the interval | Damage before the arm, a hit from afar, faster hits after a miss |
| The player moves on unseen behind the wall: every hit and step still goes to the remembered place | It tracks a hidden player |
| Hits with effect keep the target, hits without do not, arrival ends it | Endless sieges |
| Over the reach and back in mid-siege, both ways; memory running out while far; a restart in mid-siege | Extra or early hits, wrong forgetting, a target from nowhere |
| Above and below: a ceiling in reach, one too high, a floor over a cellar, a ladder's top over a cellar, a player gone from the roof unseen | Section 3 not followed |
| A pack under a roof and one over a cellar make a hole a body fits through in no more than twice the time of one zombie alone; a pack held on the rim of a trench over a player in the open, and one zombie at the place with part of its body on the rim, leave the ground whole; the one goes down to a player in a pit, seen or not; a sloping roof falls, an awning beside the platform does not; nothing is hit where the ground at the place is not held | The pack's push keeps each of them from hitting; digging where nothing lies between |
| More breaks than the cap all happen in the ticks after; a full store changes nothing and is counted | A starved zombie, a hole that is not saved |
| `a_tick_with_every_datagram_and_the_most_edits_drops_nothing_at_min_outbox`, with desk, players, bashing and cracks at once | The smallest outbox is too small |
| `sim/restart.rs`, with one block damaged and one broken | A break not saved, or damage that is |
| The replay test, comparing the damage table and the breaks of each tick | An order that depends on threads |
| Cracks: 64 shown with new ones in every round, two rounds lost in a row, reordering, a block replaced before a late datagram | Flicker, starved cracks, cracks on new blocks |
| Content: each entry missing or out of bounds; a retuned toughness opens an old save, a kind that gains `bash` does not | Silent defaults, needless wipes |
| The allocation test, extended (it starts a server already) | Bashing allocates in a steady tick |

## Risks
- **The tick may not hold 8 ms** with a break in nearly every tick. Step 2 finds out.
- **Jostling:** neighbours' pushes may keep a zombie moving just enough that it does not hit. It happened, by a limit on each tick's movement that is gone now (section 1). B256's floor on hits shows it, and `stuck_m` is content.
- **The feel is in the numbers.** Eight blocks for one hole may drag.
- **A horde that breaks terrain changes the world for good,** above all at hills between it and you: it will tunnel for as long as its hits do damage.

## Decisions this amends
- **D-WVI7RZ4E2DOVIKAN:** a third kind, a mob's bash, in the last-build byte.
- **D-4LRBHAGACUTIZZP6:** a block's content gains its toughness, tunable as solidity is.
- **D-6SOY4R5SXJMLFWWL:** bashing gets its own share of a tick's edits.
- **D-SAINYWY2CZTTDPCV:** `bash` joins the entries by which a kind selects its mechanisms.
- **The horde milestone's goal 2** gains half a sentence: "and hitting a wall that gives way keeps it going".

No cornerstone is touched.

## The owner's answers, 2026-12-23
1. Hidden and silent behind a wall they are hitting: they go on as long as their hits do damage. "i think we might tune the 5 seconds memory to a higher value, like 60 seconds."
2. How long a wall holds: start with section 4's table, and tune it on the demo.
3. Above and below: yes, it breaks the ceiling or the floor between.
4. A damaged block is whole again after a minute without a hit, and after a restart. Damage that stays until somebody mends it is kept in the backlog, by their word.
5. Cracks come right after the first version.
6. The goals: "use performance, not powersave", for the two measured figures.

2026-12-25, after playing it, to the second: "brick walls damage resistance should be high enough that ordinary zombies can't break it. Wooden walls should have just low enough for ordinary zombies to break it".

**The lead's to choose:** the table's size, 4 breaks a tick, 64 cracks shown, B256's floors, the entry names.
