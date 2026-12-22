# slice/told-close: design

## What changes

1. **Players first.** A player within 32 m of a client's player ranks above every zombie. Today a player who hunts nobody ranks below every zombie that hunts the client.
2. **The shorter turn.** A zombie that hunts the client's player within 6 m, and is not among the 16 told every tick, is told again when its last word is 3 ticks old. This uses only bytes the tick has left over.

The change is in the server and its content. The wire and the client stay as they are: every record is an actor's whole state with its tick, and the client keeps the newest by tick.

The classes, their charges, admission and the turn of once in 15 ticks are not touched. So what is promised today is still promised by the same code, and the shorter turn is extra.

Figures marked *sums* come from a script that applies the packer's sizes to a settled crowd: nobody joins, leaves or changes rank. It is a calculation, not a run of the server.

## 1. Who gets the shorter turn

- **Hunting**: the mob's target is this client's player. `Sim::tell` already asks this of every ranked actor (`server/src/sim.rs#tell`).
- **Close**: nearer than `close_hunter_m`, 6 m, by the 3D distance `Interest::rank` already works out.
- **Near players** that found no place in the 16 get the shorter turn too, ahead of zombies when both have waited equally long. This needs 17 near players, so no current scenario has it.

Why 6 m: the fight counts a pursuer as close within 5 m, level. A player walks at 5.0 m/s and the zombie chases at 3.0 m/s, so they close at up to 8 m/s, or 0.8 m in the 3 ticks of a turn. 6 m therefore starts the shorter turn before the zombie comes within 5 m. The 0.2 m left over allows a little for height.

No new search: the order is sorted by tier, then distance. Near players and close hunters are the first entries of it. `rank` counts them as it goes, and `Interest` gives that prefix as `soon()`. The count must compare the same shortened distance bits the sort uses, and strictly ("nearer than"), so that the prefix is exact and a distance of 0 turns the rule off.

Turned down:
- *Every hunter, at any distance.* At 255 others the spare room would be shared by far more zombies, and the close ones would wait longer: with 248 sharing, 11.9 ticks on average against 4.0 with 38 (sums).
- *Every close zombie, hunting or not.* The owner asked for hunters.
- *A test of level distance, as the fight has it.* It is a second distance to work out, and it breaks the prefix.

## 2. The turn

**Length: 3 ticks**, the owner's example. It is content.

**Due.** The sender keeps, for each slot, the last tick it sent that actor (`sent`), written wherever a record is sent. A member of `soon()` held on the floor is due when `tick - sent >= 3`. `since` cannot serve: it is the tick the actor's state began, not the last time it was sent.

**Stagger.** None has to be assigned. Due actors go longest unheard first, then by rank. Those sent together come due together, but when they do not all fit, the rest go in the next tick, and the group spreads out. An actor's ordinary turn also sets `sent`, so it is not sent again right after.

**What it gives way to: everything else.** `collect` sends in this order: the client's own actor, the 16, the class whose turn it is, first tellings, departures, early repeats of departures, and only then the due actors, one at a time, while both hold:
- the tick stays within B, 1536 bytes;
- the tick takes no more parts than it took without them.

**Why no extra part.** The client trusts its told set only when it has every part of the last 15 ticks. At 2 % loss that is 74 % of the time with one part a tick and 55 % with two (0.98^15, 0.98^30). A second part for spare words would withhold predicted placements more often. It would also cost 62 bytes.

**Sums.** A record is 36 bytes. Part 0 is charged 116 and holds 30 records; a second part is charged 62 and holds 31. The own actor and the 16 are 17 records. Departures (3 bytes) are left out.

| Others | Records in the fullest tick | Bytes | Room without a new part | Bytes when that is full |
|---|---|---|---|---|
| 49 | 17 + 3 = 20 | 116 + 720 = 836 | 10 | 1196 |
| 127 | 17 + 8 = 25 | 116 + 900 = 1016 | 5 | 1196 |
| 255 | 17 + 16 = 33 | 178 + 1188 = 1366 | 4 | 1510 |

836, 1016 and 1366 are the fullest ticks slice/widen recorded.

What the turn then comes to (sums). The kbit/s are (bytes + 303) × 0.24. The 303 are the other datagrams of a player who stands and builds nothing, from widen's record.

| Others | In `soon()`, of them past the 16 | Average wait | Longest wait | kbit/s today | kbit/s with it |
|---|---|---|---|---|---|
| 49 (the fight) | 22, 6 | 3.0 ticks | 3 | 266 | 280 |
| 49 | 25, 9 | 3.0 | 3 | 266 | 287 |
| 127 | 22, 6 | 3.0 | 3 | 311 | 325 |
| 127 | 40, 24 | 3.3 | 4 | 311 | 360 |
| 127 | 120, 104 | 8.3 | 15 | 311 | 360 |
| 255 | 38, 22 | 4.0 | 6 | 400 | 435 |
| 255 | 60, 44 | 6.3 | 8 | 400 | 435 |

- The fight has 16 to 21 close hunters a player (STATE.md). With the other player in the 16, that is 1 to 6 past it, and 9 if all 24 of a player's share came close.
- In the largest crowds the turn grows longer instead of passing the limit.
- **At most 500 kbit/s**: B caps a tick, and a full 1536 bytes every tick is 441 kbit/s. This is a calculation, for that standing player only. The world scenario stops at 128 actors today, so it gets a phase at 256 that measures it (section 7).
- **At least each 0.5 s**: the class turn still sends every floor member once in 15 ticks, whatever the extra words do.

Turned down:
- *A second set of classes with a turn of 3.* It would reserve bytes, so in a full crowd it would take them from admission. Widen's figures already show that every other actor each 5 ticks does not fit at 255.
- *Turn by slot number.* When room is short the same slots would lose every time.
- *Telling more than 16 every tick.* Out of the unit's scope.
- *A turn of 1 or 2 now.* Both fit in the fight (up to 339 kbit/s with 9 past the 16). At 255 they gain nothing, as the room is already used up at 3. The owner's example is tried first.

## 3. Players first

`Interest::rank` gets a fourth tier, 3, above hunting (2). It fits: the tier has two bits. It holds another player nearer than `near_player_m`, 32 m, nearest first. A player farther away ranks as today.

**Why 32 m.** In the fight the players' seats are 4 voxels (2 m) apart, and they walk apart at 5 m/s each for up to 3 s, so they are at most about 32 m apart. Without any limit, a player 96 m away would take a place from a zombie at arm's length. The distance is a choice, not a measured best.

- **More near players than places**: the nearest 16 have them. The others are in `soon()`.
- **Which zombies lose a place**: each near player takes one, from the lowest ranked of the 16. In a fight that is the farthest of the 16 nearest hunters. It goes to the floor, and if within 6 m it gets the shorter turn. With 8 players at most 7 of the 16 places go to players, and 9 stay for zombies.

Turned down:
- *Places kept for players only.* They would stand empty when no player is near.
- *Every player in the interest first.* See the 96 m case above.

## 4. Cost

- **Bytes**: section 2.
- **CPU**: slice/tiers measured telling at 0.56 ms a tick with 120 mobs and eight clients. The change adds at most 5 records to a tick of 24 or 25 there. If all of telling's cost were records, that is about 0.12 ms more. On top come a walk over `soon()` and a sort of those due, for each client. This is an estimate. The tick is already over 8 ms in horde phases for other reasons, so the lead compares `world.tick` in the world scenario with and without the change.
- **Memory**: `sent` is 8 bytes a slot for each client: 1,088 bytes at 136 slots. It is allocated in `Sender::new` and counted in `Sender::bytes`. The list of those due reuses `needs`, which has room for every slot and is free once the plan is settled. The outbox already has room for every part filled. Nothing is allocated in a tick (D-PSG42SGCEEZ762OS).
- **Wire, client, protocol version**: no change.

## 5. Content

In `world.told` of `content/local/server.ts`, checked in `core/src/content/server.rs`:

| Name | Value | Refused |
|---|---|---|
| `close_hunter_m` | 6 | more than `interest.horizontal_m` |
| `close_turn_ticks` | 3 | 0, or more than the floor interval (15 at 30 Hz) |
| `near_player_m` | 32 | more than `interest.horizontal_m` |

`close_hunter_m: 0` turns the shorter turn for zombies off, and `near_player_m: 0` turns players first off. So one build runs all four ways of the proof, and no build flag is needed. The 15 ticks, the 16 and the 1536 stay as they are.

## 6. The decision

D-PLHL4VJV6T22U665 does not itself say that spare bytes buy no refresh. Only the module doc of `server/src/told.rs` does. The amendment is made only if the fight keeps the change.

Add to **Decision**, after "The sender keeps its mandatory sends within the budget on every tick by construction, not on average.":

> - Bytes a tick's mandatory sends, first tellings and early departure repeats leave may repeat the word of an actor told in turn: a near player, or a zombie that hunts the client's player up close. A repeat never opens another part, is charged to no class, and is promised to nobody.
> - Players near the client's player rank before zombies.

Add to **Why**:

> - Repeats are optional because the once-in-an-interval word is what expiry and completeness are derived from. A repeat replaces none of those words, so losing or omitting one breaks no guarantee. It opens no part because each part more makes the told set read incomplete more often on a lossy link.

In `server/src/told.rs`, "Spare bytes buy no refresh." becomes:

> What is left after those repeats the word of the actors `Interest::soon` names, longest unheard first, once their last is `close_turn_ticks` old, and never in a part the tick would not have had.

If only one half is kept, only its bullet goes in. D-RCY6ZJRXVPRCO5TQ says the ranking puts hunters first already; the lead corrects that if players first is kept.

## 7. The proof in the fight

**The run.** Widen's fight: 2 players on rtt-100 (50 ms and 2 % loss each way), 48 zombies, 60 s windows. One build, on the reference machine, four settings:

| Setting | `close_hunter_m` | `near_player_m` |
|---|---|---|
| none | 0 | 0 |
| turn | 6 | 0 |
| players | 0 | 32 |
| both | 6 | 32 |

Three windows of each, with the same three seeds, in this order, fixed here:

| Seed | Order |
|---|---|
| 1 | none, turn, both, players |
| 2 | players, both, turn, none |
| 3 | turn, none, players, both |

So each pair the rule compares (turn and none, both and players, players and none, both and turn) runs in both orders, and a slow drift of the machine cannot favour one side in every window. A window that does not count is run again once, after the twelve, on its own seed. Widen's six windows took 518 s, so twelve take about 17 minutes, plus any run again.

**Kept from widen**: what counts as close (hunts this player, within 5 m, level), what counts as misplaced, the conditions for a window to count, one more run of a window that does not, the check of the clients' words against the server's, and the key presses, since a flashlight affects whom zombies hunt.

**Changed**:
- Lines 2 to 9, the setting of 20 told and the held item's verdict go. Today's line stays, to check the recording.
- The verdict reads what the clients showed, not the replay.
- `uncounted` drops one condition: that the replay and the client fall on the same side of 1 in 20. A setting that comes out near 5 % could fail it by chance. The condition that the two agree within 1 in 1000 stays, and holds for the other player's share too, which is a verdict now and is not checked today.
- A window with no samples in a share the verdict reads does not count; it is not a share of zero.

**The rule, fixed before any run.** A window's share is misplaced samples over all samples, over both players.

*A lowers a share against B* when both hold:
1. A's worst window is below B's best window;
2. the difference of the two averages over windows is at least the larger of the two spreads (worst less best window).

For scale: today's windows are 11.0, 12.3 and 13.1 %, a spread of 2.1 points.

- **The turn helps** when it lowers the close pursuers' share in both comparisons: turn against none, and both against players.
- **Players first helps** when it lowers the other player's share in both comparisons: players against none, and both against turn.

| Turn helps | Players first helps | Kept |
|---|---|---|
| yes | yes | both, if "both" also lowers the close pursuers' share against none; otherwise the owner chooses |
| yes | no | the turn |
| no | yes | nothing before the owner answers: the unit's first criterion, fewer close pursuers misplaced, is not established by these two verdicts, so they choose with what players first costs those pursuers in hand |
| no | no | nothing |

- **Harm**: if the setting to be kept raises the close pursuers' share, or that of the other zombies in sight (within 12 m), against none, by the same rule turned round, it is not merged before the owner answers.
- **Unknown**: if a window does not count twice, its setting is unknown. A comparison that needs it is undecided, and nothing that rests on it is merged.
- **The aim** of 1 in 20 is reached when every window of the kept setting is at most 5 %. If the change helps but misses the aim, it is kept, and the owner is told the figure reached.
- No number is changed after seeing a result and judged on the same run. Another turn or distance is a new run, with its values written down first.

**Reported to the owner**: for each setting and window, the close pursuers' share, the other player's, the other zombies'; the close pursuers' share split into told every tick and in turn, and by the age of the last word (0, 1–2, 3–5, 6–14, 15 or more ticks); what players first costs the close pursuers (players against none, and both against turn); bytes, parts and kbit/s.

**The data limit at 256.** The world scenario gets a phase `r256`, on a server of its own as the roof's phases are: eight standing clients at the full view and 248 mobs that hunt them, crowded as in `r128.concentrated`, once every client is told all of them. Its busiest connection joins the figures `world.steady` holds to 500 kbit/s. Only that is judged there: the tick's budget is set for 128. It runs with the change and without it.

**What to expect.** Widen found 1.0 to 1.7 % misplaced among those told every tick and 39 to 45 % among those told in turn, so the turn aims at the right group. How far 3 ticks brings it down is not known. The other player was still misplaced in 37 to 54 % of frames with 20 told every tick, so players first should lower that share but not bring it near 1 in 20.

## Tests

In `server/src/actors.rs`:

| Test | Fault it catches |
|---|---|
| A near player ranks above a nearer hunter; one beyond the distance ranks as today | tiers mixed up, distance ignored |
| With more near players than places, the nearest have them | players ordered by slot |
| `soon()` is exactly the near players and the close hunters, compared with a plain filter over random crowds, with actors on both sides of each distance | a prefix that is off by one or uses other distance bits |
| A hunter of another player, a bystander and a far hunter are not in `soon()` | "hunting" or "close" read wrongly |
| A distance of 0 leaves the order as today and nobody in that half of `soon()` | the setting "none" is not today's |

In `server/src/told/tests.rs`. The `Rig` ranks with nobody hunting today, so it gets hunters and players as inputs:

| Test | Fault it catches |
|---|---|
| The same random joins, leaves and moves with the turn on and off give the same told set, classes, departures, untold and shed each tick | extra words that disturb admission or charges |
| In those runs every tick is within B, and every told actor is heard within 15 ticks | extra words that displace mandatory ones |
| No tick has more parts with the turn on than off | a part opened for spare words |
| 49 others with 6 past the 16: once settled, none waits more than 3 ticks | a wrong due test |
| 255 others with 22 past the 16: none waits more than 6 ticks | the same ones losing each time |
| An extra word never goes to an actor sent less than 3 ticks before, in its class's turn, among the 16, or as extra. Its class's own word may follow an extra one sooner, and does | `sent` not written on every path; or an ordinary turn dropped because of an extra word |
| No record appears twice in a tick | a class member sent again as due |
| A slot given to a new actor is timed from the new one's first word | `sent` kept from the old one |
| `Sender::bytes` counts `sent` | memory missing from the total |

Elsewhere:

| Test | Fault it catches |
|---|---|
| Content refuses each value in section 5's last column and accepts the limits | a turn of 0, or one longer than the floor's |
| `server/tests/allocation.rs`: steady ticks with close hunters past the 16 allocate nothing | a list that grows in a tick |
| The fight's rule on made-up shares: each row of the table, players first helping while the close pursuers get worse, no samples, an overlap, a gap smaller than the spread, an unknown setting, harm | a verdict that says "helps" for noise |
| World scenario, existing checks: no actor shed or untold, floor interval, `world.steady` at most 500 kbit/s with the new phase `r256`, `world.tick` | the real server parting from the module tests |

## Steps

Each builds and passes the suite alone.

1. **Players first.** `near_player_m` with its checks, tier 3 in `Interest::rank`, `Sim::tell` saying which actors are players, the ranking tests. The module doc of `actors.rs`.
2. **The shorter turn.** `close_hunter_m` and `close_turn_ticks` with their checks, `Interest::soon`, `sent`, the last stage of `collect` (its closing `debug_assert` must count the extra records), the sender's tests, the allocation test, the module doc of `told.rs`.
3. **The fight and the phase `r256`.** The four settings, their order, the ages, the rule and its tests, and what is dropped from `widen.rs` and `widen/rule.rs`. Reviewed and committed before any measured run, as it holds the rule.
4. **The runs, by the lead.** The fight, then the world scenario with and without the change. The verdict goes into STATE.md.
5. **The outcome.** What did not help is taken out with its content and tests. D-PLHL4VJV6T22U665 is amended for what stays. At the unit's close the fight and its tap go, as STATE.md's Harvest says.

## Open

- **For the owner, does not hold up the work**: is 32 m the right meaning of "near" for players? A larger distance shows far players better and can cost a close zombie its place.
- **Not checked**: that a run of 17 minutes goes through. `scripts/world.sh`, `bundle-run.sh` and `deploy.sh` name no timeout; widen's 518 s went through. The CPU cost is estimated only.
