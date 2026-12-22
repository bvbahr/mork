# Design

## Problem
A player on a slow link sees their own steps and builds at once, because the client predicts them. The item they take in the hand and every other body come from the server's word, so they are late. This slice decides once, from measurements and by a rule set beforehand, whether to leave that, tune how other bodies are eased, tell a client of more zombies every tick, or predict more.

Three facts of the code shape the design.

- **A frame shows two moments at once.** The own body is shown at the tick stamped on its newest input. Other bodies are shown at the newest tick heard, carried on by their last velocity for up to 250 ms and eased toward that goal. The client also steps every body by that velocity each frame after the easing, which keeps a walking body one frame's walk past the goal instead of trailing it; every line keeps that step, as it is neither the goal nor the easing. On the owner's rtt-100 link (50 ms and 2 % loss each way) the two are about an eighth of a second apart.
- **Other actors are told in two classes.** The 16 that rank first (hunting this player, then in front, then near) are told every tick, every other one once in 15 ticks. The other player is ranked among the zombies and below those that hunt, so in a pursuit that player too can fall out of the first class. How many are told every tick is content (`told`). The 15 ticks and the ranking are code.
- **No held item is drawn.** So a switch is measured in what the client knows, not in a picture. What a held light adds, task/own-beam (U-OWJ7KIOLKJZPX46J) has measured.

## Approach

### The fight
Two players on rtt-100 stand in the middle of 48 zombies raised in the `Concentrated` layout (3 to 11 m away). Both run the shipped client core through its own walk, at 60 frames a second by the clock.

- **Ground**: a level rock floor, 32.5 by 60.5 m, laid in the air over the spawn before anyone joins. The world itself is nowhere level for the length of a leg, so players who walk by the clock left the zombies above ledges they would not walk off, and the hunt ended.
- **Route**: one player runs north and back, the other south and back, in legs of 1, 2 and 3 seconds, over and over, and stands 1.5 s after each leg. They face the way they last ran, and jump as the crowd's `Pace` does.
- **Window**: 5 s after the last zombie is raised, 60 s are measured.
- **Server and seeds**: every window has a fresh server, because a server's link is fixed when it starts. Window `w` (1, 2, 3) seeds the server's link with `10w` and the clients' with `10w + 1` and `10w + 2`.
- **Settings**: three windows with 16 other actors told every tick, as today, then the same three with 20. Both are real servers with a content value of their own, so packing, loss and delay are the real ones.

### Where a zombie should have been shown
The server's test build has a tap that keeps, after each tick it runs, every actor's state, the player each zombie hunts, and the class each client's sender holds it in. It is for scoring only: no client hears whom a zombie hunts. All comparison is by tick number.

The **judged tick** of a frame is the last tick the server ran before the one stamped on the newest input. The sim steps players before zombies, so an act that arrives in time meets the zombies as that tick left them. That is all the judged place claims: nothing in the game judges a blow yet. Every share is printed a second time, for the same zombies, against where they were one tick later: where an act lands that waits for the next input.

A zombie is **misplaced** in a frame when it is shown more than 0.35 m (its own radius) from its judged place, measured level, or more than 0.6 m (its step) too high or low. A blow at the middle of a body shown farther off than that can miss it.

### Which zombies are judged
A **close pursuer** of a player is a zombie that hunts that player and is within 5 m (a player's reach) of them, measured level, as the server had both at the judged tick. A player can act on these, and these can soon hurt them. The group does not go by class, because telling more zombies every tick moves them between classes.

The **share** of a window is the misplaced ones among all its pairs of a frame and a close pursuer, both players together. A close pursuer the client does not show counts as misplaced. A frame is left out, and counted, when the server never ran its judged tick within the recording or when the own body is shown by the server's word instead of the prediction.

### The candidates
After a window, its recording is replayed. The client's side of it holds, in order, each pump, each actor word taken with its tick, each advance with its time step, and each goal and shown pose. A replay repeats those operations with only the goal or the easing changed, so every line at a setting meets the same words, losses and turns.

| line | told every tick | goal of the easing | easing, times a second | verdict |
|---|---|---|---|---|
| 1 | 16 | today's | 12 (today's) | leave it |
| 2, 3 | 16 | today's | 24, then 1000 (none in effect) | tune the easing |
| 4, 5, 6 | 20 | today's | 12, 24, 1000 | tell more actors every tick |
| 7, 8, 9 | 16 | the last velocity, carried on to the judged tick, past today's limit of 250 ms | 12, 24, 1000 | predict mobs |

Each line is one set of values the client or the server's content can really take, the same for every body.

**What telling more costs**, by the server's own packer, in kbit/s to one player who stands and builds nothing; 500 is the gate. The same arithmetic gives 311 where slice 1 measured 303 to 309.

| told every tick | this fight (48 zombies, 2 players) | 120 zombies, 8 players | 248 zombies, 8 players |
|---|---|---|---|
| 16 | 266 | 311 | 400 |
| 20 | 299 | 344 | 432 |

20 is the most whose fullest tick (1510 bytes) fits today's 1536 with 256 actors. It also takes nearly all the spare slots: the packer promises to drop nobody up to 313 slots today and up to 257 at 20, and 256 actors fill 256.

### The verdict's rule
A window **counts** when all of this holds:

- the replay of today's easing and goal gives the share the client really showed: for the close pursuers to 0.1 percentage points and on the same side of 1 in 20, for the other zombies below to 0.1 points;
- on average at least 40 of the 48 zombies hunt someone, and each player has at least 4 close pursuers of their own, as less is not the fight the question is about;
- close pursuers turn, stop or start at least 100 times, so that no single one of them decides a share;
- at most 1 frame in 100 is left out, and `scripts/world.sh` did not void the run.

A window that does not count is run once more with the same seeds. If it fails again, its setting is **unknown**, and so is every line at that setting.

A line **passes** when in each of its three windows at most 1 close pursuer in 20 is misplaced, and the share among all other zombies within 12 m of the player (a zombie's sight) is no higher than with today's easing and goal on the same recording. That second condition guards against the easing and the goal only. What 20 told every tick does to the others against today's 16 is shown and not judged.

**The verdict**: go through the lines in order.

- The first line that passes is the verdict if every line before it failed. An unknown line before it makes the verdict *inconclusive*; one after it changes nothing.
- If none passes, the verdict is *none of these is enough* when all failed, and *inconclusive* when some are unknown. The owner gets the shares, and what a next unit would have to try: a new order of telling, or the movement step (Alternatives).

**What the owner's answers change.** Question 1 sets the 1 in 20, here and in the replay's check. Question 2 sets whether lines 4 to 6 come before 7 to 9 or after them. If question 4 is answered no, all zombies within 12 m of the player, hunting or not, take the close pursuers' place in the shares and in the replay's check, the second condition falls away, and a window's other checks stay.

**Before a verdict ships**: the owner sees a faster easing move, as it shows each correction as a small jump; what the server does when the slots run out is looked at before 20; and "predict mobs" reverses D-ZCXI4AUT53R6AEKI, so it is a recommendation until the owner accepts it.

**Shown beside the shares, and never judged:**

- the shares by class, and of zombies whose last word is 14 or more ticks old. The class is the one the sender held at the newest tick heard, so it is the same for every line replayed on a recording;
- the distances' 50th, 95th and 99th percentile and the largest, of the judged group, of each class and of the old words;
- the share if the client showed each zombie exactly where the server had it at the newest tick heard: what is left there is the link's doing;
- for each line, the largest distance in the half second after a turn, stop or start, where a prediction overshoots;
- the other player, whom nothing lets a client foresee, by the same classes and with the same tails: one good figure over both classes would hide a poor floor. A group with no samples is said to have none.

A turn, stop or start compares a zombie's mean level velocity over the 8 ticks before a tick with that over the 8 after. A turn is more than 45° with both above 1 m/s; a stop or start is a change between above 1.5 and below 0.3 m/s. It is counted at the first tick where it holds, and not again within half a second.

### Held items
Both players swap between two different items every 1.2 to 1.8 s, drawn from a fixed seed so that the key falls anywhere within a tick, and none in a window's last second. They do so at both settings, since a flashlight lights the other player and light decides whom a zombie sees. The answer is taken from the three windows with 16 told alone, which gives some 230 switches.

- **Time**: from the frame that takes the key to the first frame in which the client has heard that the input carrying it was applied, and that the hand holds the asked item. Attempts are told apart by that input's sequence number. The baseline is 0 ms, since the frame that takes the key could show the client's own choice.
- **Left out, and counted**: a switch that another overtook before its answer.
- **Answered otherwise**: the hand holds another item once the input was applied, the input was refused or dropped, or nothing came within a second. Such a switch counts as slower than any answered as asked, whatever its cause, so a failure is never hidden. Refusals and drops are listed with their number.

**Rule**: if the 95th percentile (nearest rank) over the three windows is above 100 ms, the usual limit under which a response feels immediate, an item is shown from the key. If not, leave it. With fewer than 150 switches left the answer is inconclusive, and so it is where the server refused any of the two players' inputs: a client hears only of the last refusal, so an earlier one can pass for an answer when the item asked for was still in the hand. The verdict then says how many, and why comes first. The owner's no to question 3 overrides the rule; the times are reported either way.

This answer stands alone: it takes the last run of each window, whether or not that counts for the zombies, unless `scripts/world.sh` voided it. Some 200 switches prove nothing about how rare wrong answers are. As nothing draws the item yet, a yes is a rule for the first picture that does, not work to open now.

### What a client would predict zombies from
Only what it knows already: a zombie's place, velocity, facing, kind and mode as told, the blocks it holds, and the players' paths. A verdict to predict does not add a zombie's prey, the place it last saw it, its route or a wanderer's next goal: those would give away where players are and ground the client has not seen. So what the secret seed drives stays as hidden as today (D-FM5HROUS7T3JWQNK).

### Where it lives and what it costs
- **One named test in `server/tests/world.rs`**, ignored in the suite and run through `scripts/world.sh`, with the crowd and horde of `support/world.rs`. The measured scenarios have no impaired server with room for zombies, and each of their runs would pay for a question asked once.
- **The tap** sits behind a test-only feature and writes into room taken when a test asks for it, so no shipped server has it.
- **In the suite**: the shares, the events and the replay as plain functions, tested on hand-made tracks. No server.
- **On the reference machine**: six windows, about eight minutes, once.
- **Afterwards**: all of it goes, the tap too, unless the verdict or the owner opens a next unit. Then it stays as that unit's acceptance and goes when the unit closes. No budget is added to `trials.json`.

## What was set when
The bounds (0.35 m, 0.6 m, 1 in 20, 100 ms) were committed before any figure of this slice (a0086e25) and have not moved. A throwaway look (STATE.md, Evidence) brought the lines for telling more, and the review the fixed list and the close pursuers as the judged group. In the look about 1 in 5 zombies within 3 m was misplaced, whomever it hunted. Those that hunt the player rank first and are told more often, so their share may be lower.

## Alternatives considered
- **A new order of telling** (nearest first, or a shorter turn for the close ones). It needs code the told wire does not have. Content alone cannot stand in for it: 29 told every tick, the most the wire holds, takes 505 of the 500 kbit/s with 256 actors.
- **The shared movement step as a predictor, steered at the prey.** It needs the blocks and the own path of every frame recorded, and in the look steering won little over the last velocity.
- **Simulating more frequent words from the tap.** It assumes a delivery that the wire may not manage.
- **More clients as witnesses instead of a tap, or a client on a clean link.** They hear the zombies told in turn as rarely, and they are prey themselves.

## Risks
- **The fight is scripted.** The shares hold for this fight: 24 hunters a player, where 248 zombies on 8 players would be 31. The verdict says so.
- **The ground is level.** A line that passes there need not pass on rough ground, where bodies also climb, drop and turn round ledges. The verdict says that too.
- **1 in 20 is a tolerance, not a measured limit of what a player notices.** The one-tick-later share shows how firmly a verdict stands.

## For the owner
Answered 2026-12-22 (slow-link-bodies sheet), before any run: 1, at most one in twenty; 2, telling first; 3, **no**, the hand changes when the server confirms, so the times are reported and decide nothing; 4, yes, on their own. The rule above stands as written, with lines 4 to 6 before 7 to 9.

1. **How often may a zombie that is on you be drawn in the wrong place, more than half its width to the side or more than a step (0.6 m) too high or low?** Recommended: at most one frame in twenty.
2. **If both would do, should the server tell you of more zombies every tick, or should your own game guess where they go?** Telling takes more of the link (299 instead of 266 kbit/s in a fight with 48 zombies, 344 instead of 311 in a world of 128 zombies and players, 432 instead of 400 with 256, of the 500 a player may be sent) and nearly all the spare slots in a world of 256. Guessing takes some of your processor and is wrong for a moment at each turn. Recommended: telling first, because it also puts right what your game cannot foresee, such as a zombie that is shoved or changes its prey. You leaned to guessing earlier.
3. **When you switch what you hold, should your hand change at the key press?** The server may say otherwise, and then it changes back. Recommended: yes.
4. **Must the zombies close to you and hunting you meet the bound on their own**, so that many far ones drawn well cannot hide a few near ones drawn badly? Recommended: yes. If no, every zombie within 12 m is judged together.

## Order of work
1. **The tap.** Proof: each word a client takes for tick `n` equals the tap's state after `n`, to the wire's grid; the shipped server is built without it.
2. **The shares, the events and the replay.** Proof: hand-made tracks (steady walk, reversal, stop) give shares, events and shown places worked out by hand.
3. **The window, with the switches.** Proof: one window at each setting on a build host, marked as from a loaded machine, runs the whole route and prints every figure, every count and whether it counts.
4. **The runs and the verdict**, after the owner's answers. Proof: six windows on the reference machine, the figures in Evidence, the decision recorded, and what is no longer needed removed.
