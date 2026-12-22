# Design

## Problem
A player on a slow link sees their own steps and builds at once, because the client predicts them. The item they take in the hand and every other body come from the server's word, so they are late. This slice decides once, from measurements and by a rule set beforehand, whether to leave that, tune how other bodies are eased, tell a client of more zombies every tick, or predict more.

Three facts of the code shape the design.

- **A frame shows two moments at once.** The own body is shown at the tick stamped on its newest input. Other bodies are shown at the newest tick heard, carried on by their last velocity for up to 250 ms and eased toward that goal. On the owner's rtt-100 link (50 ms and 2 % loss each way) the two are about an eighth of a second apart.
- **Zombies are told in two classes.** The 16 that rank first (hunting this player, then in front, then near) are told every tick, every other one once in 15 ticks. How many are told every tick is content (`told`). The 15 ticks and the ranking are code.
- **No held item is drawn.** The core knows the item in each hand and no C code reads it, so a switch is measured in what the client knows, not in a picture. What a held light adds was measured by task/own-beam (U-OWJ7KIOLKJZPX46J) and is not measured again.

## Approach

### The fight
Two players on rtt-100 stand in the middle of 48 zombies raised in the `Concentrated` layout (3 to 11 m away). Both run the shipped client core through its own walk, at 60 frames a second by the clock.

- **Route**: one player runs north and back, the other south and back, in legs of 1, 2 and 3 seconds, over and over, and stands 1.5 s after each leg. They face the way they last ran, and jump as the crowd's `Pace` does.
- **Window**: 5 s after the last zombie is raised, 60 s are measured.
- **Server and seeds**: every window has a fresh server, because a server's link is fixed when it starts. Window `w` (1, 2, 3) seeds the server's link with `10w` and the clients' with `10w + 1` and `10w + 2`.
- **Settings**: three windows with 16 zombies told every tick, as today, then the same three with 20 and with 29. These are real servers with another content value, so packing, loss and delay are the real ones.

### Where a zombie should have been shown
The server's test build has a tap that keeps, after each tick it runs, every actor's state and the class each client's sender holds it in. All comparison is by tick number, so no clock is involved.

The **judged tick** of a frame is the last tick the server ran before the one stamped on the newest input. The sim steps players before zombies, so an act that arrives in time meets the zombies as that tick left them. That is all the judged place claims: nothing in the game judges a blow yet. Every share is printed a second time, for the same zombies, against where they were one tick later: where an act lands that waits for the next input.

A zombie is **misplaced** in a frame when it is shown more than 0.35 m (its own radius) from its judged place, measured level, or more than 0.6 m (its step) too high or low. A blow at the middle of a body shown farther off than that can miss it.

### Which zombies are judged
A **close pursuer** of a player is a zombie that is chasing and within 5 m (a player's reach) of that player, measured level, both as the server had them at the judged tick. A player can act on these, and these can soon hurt them. The group is defined by the server's truth and not by class, because telling more zombies every tick moves them between classes and would change what is compared.

The **share** of a window is the misplaced ones among all its pairs of a frame and a close pursuer, both players together. A close pursuer the client does not show counts as misplaced. A frame is left out, and counted, when the server never ran its judged tick within the recording or when the own body is shown by the server's word instead of the prediction.

### The candidates
After a window, its recording is replayed. The client's side of it holds what the client did in the order it did it: each pump, each actor word taken with its tick, each advance with its time step, and each goal and shown pose. A replay repeats those operations with one thing changed, so every candidate meets the same words, losses and turns.

| line | told every tick | goal of the easing | easing, times a second | verdict if it is the first to pass |
|---|---|---|---|---|
| 1 | 16 | today's | 12 (today's) | leave it |
| 2, 3 | 16 | today's | 24, then 1000 (none in effect) | tune the easing |
| 4, 5, 6 | 20 | today's | 12, 24, 1000 | tell more zombies every tick |
| 7, 8, 9 | 16 | the last velocity, carried on to the judged tick, past today's limit of 250 ms | 12, 24, 1000 | predict mobs |
| 10, 11, 12 | 16 | the shared movement step to the judged tick: a chasing zombie toward the player it faces within 10°, any other as it goes | 12, 24, 1000 | predict mobs |

Each line is one set of values the client or the server's content can really take, the same for every body.

**What telling more costs**, by the server's own packer, in kbit/s to one player who stands and builds nothing; 500 is the gate. The same arithmetic gives 311 where slice 1 measured 303 to 309.

| told every tick | this fight (48 zombies, 2 players) | 120 zombies, 8 players | 248 zombies, 8 players |
|---|---|---|---|
| 16 | 266 | 311 | 400 |
| 20 | 299 | 344 | 432 |
| 29, the most the wire holds | 386 | 431 | 505, over |

20 is the most whose fullest tick (1510 bytes) fits today's 1536 with 256 actors. It uses up spare room: today 57 zombies can die within a second and a half before the server may have to drop a far one from what it tells, with 20 it is one. So 29 cannot win. It is run because it nearly shows what telling every close pursuer every tick would do, which needs a new order of telling and so a unit of its own.

**Lines 10 to 12 are built only if they can decide**: when lines 1 to 9 fail and 29 told every tick fails with every easing too. They need the blocks the client held and its own predicted path at each frame, so the recorder then keeps those as well, the three windows with 16 are run again, and only these lines are judged on them.

### The verdict's rule
A window **counts** when all of this holds:

- the replay of today's easing and goal gives the share the client really showed, to 0.1 percentage points, a fiftieth of the bound;
- on average at least 40 of the 48 zombies chase, and each player has at least 4 close pursuers, as less is not the fight the question is about;
- close pursuers turn, stop or start at least 100 times, so that no single one of them decides a share;
- at most 1 frame in 100 is left out, and `scripts/world.sh` did not void the run.

A window that does not count is run once more with the same seeds. If it fails again, the answer is *inconclusive*.

A line **passes** when in each of its three windows at most 1 close pursuer in 20 is misplaced, and the share among all other zombies within 12 m of the player (a zombie's sight) is no higher than with today's easing and goal on the same recording. **The first line that passes is the verdict.** If none does, the answer is *inconclusive* and goes to the owner with every share. If 29 passed with some easing, it says that the next unit is the order of telling; if not, that more telling alone does not do it.

Three things a verdict does not settle: a faster easing shows each correction as a small jump, so the owner sees it move before it ships; 20 told every tick needs an answer for the lost spare room; and "predict mobs" reverses D-ZCXI4AUT53R6AEKI, so it is a recommendation until the owner accepts it.

Telling comes before predicting in the list because it also mends what a client cannot foresee (routes, shoves, a change of prey) and sends the same fields, only more often. If the owner answers question 2 with predicting, lines 7 to 12 move ahead of 4 to 6, and 10 to 12 are built when lines 1 to 3 and 7 to 9 fail.

**Shown beside the shares, and never judged:**

- the shares by class, and of zombies whose last word is 14 or more ticks old. The class is the one the sender held at the newest tick heard, so it is the same for every line replayed on a recording;
- the distances' 50th, 95th and 99th percentile and the largest;
- the share if the client showed each zombie exactly where the server had it at the newest tick heard: what is left there is the link's doing;
- for each line, the largest distance in the half second after a turn, stop or start, where a prediction overshoots;
- the other player, whom nothing lets a client foresee.

A turn, stop or start compares a zombie's mean level velocity over the 8 ticks before a tick with that over the 8 after. A turn is more than 45° with both above 1 m/s; a stop or start is a change between above 1.5 and below 0.3 m/s. It is counted at the first tick where it holds, and not again within half a second.

### Held items
In the three windows with 16 told, both players swap between two different items every 1.2 to 1.8 s, drawn from a fixed seed so that the key falls anywhere within a tick, and none in a window's last second. That gives some 230 switches.

- **Time**: from the frame that takes the key to the first frame in which the client has heard that the input carrying it was applied, and that the hand holds the asked item. Attempts are told apart by that input's sequence number. The baseline is 0 ms, since the frame that takes the key could show the client's own choice.
- **Left out, and counted**: a switch that another overtook before its answer.
- **Answered otherwise**: the hand holds another item once the input was applied, the input was refused or dropped, or nothing came within a second. Each is listed with its cause.

**Rule**: if the 95th percentile over the three windows is above 100 ms, the usual limit under which a response feels immediate, an item is shown from the key. If not, leave it. A switch answered otherwise without a known cause makes it inconclusive. The link alone makes a yes likely; the run gives its size. Some 200 switches describe a 95th percentile. They do not prove that wrong answers are rarer than 1 in 100, and nothing here claims it. As nothing draws the item yet, a yes is a rule for the first picture that does, not work to open now.

### What a client would predict zombies from
Only what it is told already: place, velocity, facing, kind, mode and whether the zombie chases; the blocks it holds; and the players' paths as it knows them. It is not told a zombie's prey, the place it last saw it, its route or a wanderer's next goal, and a verdict to predict does not change that: those would give away where players are and ground the client has not seen. A predictor that reads only this shows a player nothing they were not told, so what the secret seed drives stays as hidden as today (D-FM5HROUS7T3JWQNK).

### Where it lives and what it costs
- **One named test in `server/tests/world.rs`**, ignored in the suite and run through `scripts/world.sh`, with the crowd and horde of `support/world.rs`. The measured scenarios stay as they are: they have no impaired server with room for zombies, and every run would pay for a question asked once.
- **The tap** sits behind a test-only feature and writes into room taken when a test asks for it, so no shipped server has it.
- **In the suite**: the shares, the events and the replay as plain functions, tested on hand-made tracks. No server.
- **On the reference machine**: nine windows, about eleven minutes, once.
- **Afterwards**: on "leave it" or "inconclusive" all of it goes, the tap too, unless the owner opens a next unit that needs it. On any other verdict it stays as that unit's acceptance and goes when the unit closes. No budget is added to `trials.json`.

## What was set when
The bounds (0.35 m, 0.6 m, 1 in 20, 100 ms) were committed before any figure of this slice (a0086e25) and have not moved. A throwaway look followed (STATE.md, Evidence), and after it the line for telling more. After the review came the close pursuers as the judged group, the fixed list of candidates and the live settings. In the look about 1 in 5 zombies within 3 m was misplaced, so judging the close ones does not favour today's state.

## Alternatives considered
- **Simulating more frequent words from the tap.** It assumes a delivery that the wire may not manage: all zombies every 3 ticks would take 582 kbit/s with 128 actors and 980 with 256.
- **Judging each class on its own.** A zombie ten metres off, told in turn, would then decide a verdict about a fight it is not in.
- **Splitting each distance into the easing's part, the silence's and the link's.** The lines and the reference share answer the same question without it.
- **More clients as witnesses instead of a tap, or a client on a clean link.** They hear the zombies told in turn as rarely, and they are prey themselves.

## Risks
- **The fight is scripted.** The shares hold for this fight: 24 hunters a player, where 248 zombies on 8 players would be 31. The verdict says so.
- **1 in 20 is a tolerance, not a measured limit of what a player notices.** The one-tick-later share shows how firmly a verdict stands.

## For the owner
1. **How often may a zombie that is on you be drawn beside where it really is, by more than half its width?** Recommended: at most one frame in twenty.
2. **If both would do, should the server tell you of more zombies every tick, or should your own game guess where they go?** Telling takes more of the link: 299 instead of 266 kbit/s in a fight with 48 zombies, 344 instead of 311 in a world of 128 zombies and players, 432 instead of 400 with 256, of the 500 a player may be sent. Guessing takes nothing more, and is wrong for a moment when a zombie turns, is shoved or changes its prey.
3. **When you switch what you hold, should your hand change at the key press, and change back if the server says otherwise?** The server says otherwise only when it refused or dropped that key press. Recommended: yes.
4. **Must the zombies close to you and hunting you meet the bound on their own**, so that many far ones drawn well cannot hide a few near ones drawn badly? Recommended: yes. If no, every zombie within 12 m is judged together.

## Order of work
1. **The tap.** Proof: each word a client takes for tick `n` equals the tap's state after `n`, to the wire's grid; the shipped server is built without it.
2. **The shares, the events and the replay of lines 1 to 9.** Proof: hand-made tracks (steady walk, reversal, stop) give shares, events and shown places worked out by hand.
3. **The window, with the switches.** Proof: one window at each setting on a build host, marked as from a loaded machine, runs the whole route and prints every figure, every count and whether it counts.
4. **The runs and the verdict**, after the owner's answers. Proof: nine windows on the reference machine, the figures in Evidence, the decision recorded, and what is no longer needed removed.
