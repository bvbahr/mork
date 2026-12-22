# Design

## Problem
A player on a slow link sees their own steps and builds at once, because the client predicts them. The item they take in the hand and every other body come from the server's word, so they are late. The slice has to say, from measurements and by a rule set beforehand, whether to leave that, tune how other bodies are eased, or predict more. The owner leans toward predicting zombies, so the measurement must also say what the cheapest prediction would win and what it would spoil.

Three facts of the code shape the design.

- **A frame shows two moments at once.** The own body is shown at the tick its last input is stamped for (`Schedule::horizon`). Other bodies are shown at the newest tick heard, carried on by their last velocity. On the owner's rtt-100 link (50 ms and 2 % loss each way) the stamp is 4 ticks past the heard tick, so other bodies are shown about an eighth of a second behind the own one, however well they are eased.
- **The client already extrapolates.** `Remotes::advance` carries each body on at its last velocity for up to 250 ms and closes on that goal. So "hold the last velocity" is not a new predictor but today's, stopped at the heard tick.
- **No held item is drawn.** The core fills the item each figure wields, and no C code reads it; the own figure's is never even set. The only thing a player sees of a switch is a held light, which task/own-beam (U-OWJ7KIOLKJZPX46J) has with the owner.

## Approach

### Workload
Two players on rtt-100 against 48 zombies that hunt them: the horde of slice 1 and the fight of the horde's rung 6. Each player is told 16 others every tick and the other 33 once in 15 ticks. Both players run the shipped client core through its own walk (`CoreApi::walk`), which stamps the inputs; the crowd's `walk_once_a_tick` stamps one tick ahead, which on this link is always late. They draw every zombie, at 60 frames a second paced by the clock, each frame advanced by the time that really passed. They run out and back in legs of 1 to 4 seconds, drawn from a fixed seed, and stand between, so that zombies chase, turn and stop but also have time to run straight.

A measured window is 60 s, then 20 s in which both switch hands, and a run is three of these with other link seeds. The horde is raised once and stays.

### One time line
Everything is compared by the server's tick numbers, not by wall time.

- **What the server had**: every actor's state after every tick, from a tap in the server that only test builds have (below). Between two ticks the state is interpolated, which is wrong by at most 4 mm at a zombie's acceleration.
- **The heard time** of a frame: the newest tick the client has heard, and the time since it heard it. This is the moment other bodies are shown for.
- **The judged time** of a frame: the tick of the input last sent, less one. The sim steps players before zombies, so a player's act at tick `p` meets the zombies as tick `p - 1` left them. It is an exact tick, so it adds no alignment error.

The one thing that can be misaligned is the heard time, when a pump takes a tick late. That moves error between the parts below and never changes their sum. A frame does it by itself, by up to its own length, as in any client; more than that is the host's doing. The link's delay is constant, so the earliest arrivals over a run fix when each tick should have been heard, and the lateness is reported as a figure of its own. What it has beyond one frame may take a tenth of the bound below, 35 mm or 12 ms at a zombie's pace, at the 95th percentile; past that the run is void.

### What is measured of other bodies
For each frame and each body within 12 m (a zombie's sight), the gap from the shown place to the judged one is split into three parts that sum to it:

| part | from, to | whose |
|---|---|---|
| easing | shown, to the goal the last word gives at the heard time | the client's, tunable |
| silence | that goal, to where the server had the body at the heard time | the client's and the told wire's: the body turned since its last word |
| link | there, to the judged place | the link's: only prediction removes it |

Each part is given along and across the body's motion, in height, and as a whole; facing is given in degrees and not judged. Samples are per frame, since the player sees frames, and a figure says how many bodies, turns, stops and falls are behind it. Its p50, p95, p99 and largest are printed.

They are kept apart by **who** (zombies; the other player) and by **refresh**. The client is not told an actor's class, but the spacing of its words shows it: *every tick* when its last two words are at most two ticks apart (one may be lost), else *in turn*. The maximum age is the slice of *in turn* whose word is 14 or more ticks old, which each such zombie reaches twice a second. The shares are also printed by distance from the player: the server ranks zombies by whether they hunt this player, then whether they are in front, and only then by nearness, so *in turn* does not mean far away.

The largest easing part is printed with the words behind it, as the owner once saw a zombie glide some 5 m (B-UTMPRMXBIGYPCOLT) and nobody has caught it since.

### What a prediction could win
After the window closes, the same recording is replayed. For each frame a replay sees only what the client had heard by then, so no product code changes and every candidate faces the same words, losses and turns. Each goes through today's easing rule toward its own goal, so that like is compared with like; the predictors are also scored without it, as easing toward a goal that jumps can cost more than the goal wins.

1. **Today's rule with other values**: a faster blend, no blend at all, and a carry as long as the refresh interval (500 ms). What tuning can reach.
2. **Today's rule, told more often**: the same body heard every few ticks instead of every 15, its words taken from the tap. What the told wire can reach, within its byte budget.
3. **Last velocity to the judged time**: the cheapest prediction.
4. **The movement step to the judged time**: the shared `movement::step` over the blocks the client holds, with the keys the last word implies (its facing, and its speed as a share of its pace). It stops at walls and falls off ledges.
5. **The same, turning toward its prey**: a zombie told `chasing` that faces a player within a few degrees is steered at that player, as the server steers it, and stops at its reach. For a zombie after the own player the client knows the prey's path better than anyone: it is its own prediction.

Today's rule with today's values is replayed too, and must land where the client showed the body, to the same 35 mm at the 95th percentile; else the replays prove nothing.

A turn, stop or start is a change of the mean velocity from one quarter second to the next, so that a shove in the crowd is not one. In the half second after each, and after each fall, the largest error is taken for every candidate and for today's, which is where a prediction overshoots. Frames that put a zombie inside a block or inside the own body are counted.

### Held items
- **Start**: the frame that first offers the key's hand to `walk`. The key falls at a random moment within a tick, drawn from a fixed seed, and the hand is offered each frame until an input takes it, as the C walk does.
- **Seen**: the first frame whose view says the new item (`player.wielded`). When a picture of the item exists, this is the frame it would change in. For a held light, also the first frame whose light slots or beams hold it; the difference is what a light adds.
- **Baseline**: the next frame after the key. That is when the client would show it if it showed its own choice, as the own strike already plays from the click (D-XBNNKJR7UBBUIRZK). It is read from the same recording.
- **How many**: at least 200 switches over a run, so that ten lie past the 95th percentile. A 99th is not quoted.
- **Also counted**: switches the server answered with another item than asked, or not within a second. Those are the pictures a prediction would have to take back.

The measure takes no side on own-beam. If the light is shown at once, key to light is that task's acceptance figure. If it stays the server's or glows longer, key to word and word to light still stand apart.

### The verdict's rule
Written and committed before any figure of this slice was taken (a0086e25). What was known then: the lead of 4 ticks, a zombie's 3.0 m/s, and own-beam's throwaway medians for a switch (34 ms on loopback, 138 ms on rtt-100).

A throwaway look followed (the figures are in STATE.md, Evidence). It changed no bound. It showed a result the rule had no name for, a body wrong because it is told too seldom, so **the line "tell it more often" was added after it**, and with it the owner's question 2. It also corrected how late a frame may hear a tick, above, which had left out the frame's own length.

**The bound for a body.** It is *misplaced* in a frame when it is shown more than its own radius (0.35 m) across from its judged place, or more than its step (0.6 m) too high or low. A blow at the middle of a body shown farther off than that can miss it, it can stand in a doorway shown free, and it can reach a player from where it is not shown. A body may be misplaced in one frame in twenty. The radius is content's; the one in twenty is the owner's to set (question 1).

By arithmetic a zombie at full pace is 2 to 3 ticks from its judged place, 0.2 to 0.3 m, before easing and turns. So neither answer is settled beforehand.

For zombies, each refresh class on its own, first line that holds:

| result | verdict |
|---|---|
| misplaced in at most 1 frame in 20 | **leave it** |
| over, and a replay of today's rule with other values is within | **tune the easing** to those values, once the owner has seen them move: a faster blend shows each correction as a small jump, which no figure here judges |
| over, and a replay told more often is within, with other easing values if it needs them, inside the told wire's byte budget | **tell it more often**: a backlog item for the told wire, with the interval it needs and its bytes a client |
| over, and a predictor is within; its 95th percentile after turns, stops, starts and falls is no worse than today's; and it puts zombies in blocks or in the player no more often | **predict mobs**, by the cheapest predictor that passes |
| over, and nothing passes | **leave it unpredicted**; the figures go to the design of combat, where the server could judge a blow by what the striker saw |

Telling comes before predicting because it is exact: it mends every reason a zombie strays from its last word, the routes and shoves a client cannot know included, tells nothing new, and leaves D-ZCXI4AUT53R6AEKI standing. Its price is bytes, which the wire already bounds.

The classes may get different verdicts. A verdict needs the same line in all three windows. If they differ, the figures go to the owner as a choice, not a verdict. "Predict mobs" reverses D-ZCXI4AUT53R6AEKI, so it is a recommendation until the owner accepts it. The other player is measured and never judged: nothing tells a client what a person will do next.

**The bound for a held item** is a tenth of a second at the 95th percentile, the usual limit under which a response feels immediate. An answer from the server cannot meet it on rtt-100: the lead alone is 133 ms less at most a tick. So its lateness is not in doubt, and the measurement gives the size of it. What it can overturn is the prediction: **predict held items** if the server gave another item than asked, or none, in fewer than 1 switch in 100, else **leave it**, because a picture taken back is worse than a late one. As nothing draws the item yet, this verdict is a rule for the first picture that does, not work to open now (question 3).

### What a client would predict zombies from
**It has enough today.** The record tells place, velocity, facing, on the ground or not, mode, kind (and so pace, reach and step) and `chasing`; the client holds the blocks around it, its own predicted path, and the other players as told.

**It lacks** the zombie's intent: its target, where it last saw it, its route's next corner, the push that keeps zombies apart, and for a wanderer the goal of its leg and the end of its pause. The client goes on without them. Telling them would give away:

- *the target*: whom a zombie hunts, though that player may be out of the client's sight;
- *the last-seen place or the route's corner*: where another player was, and ground the client has not seen, as routes go through dug rooms;
- *a wander's goal or pause*: raw output of the zombie's random stream. The stream is seeded from the secret seed by steps that can be run backwards, so by the code enough of its output gives the secret seed itself (nobody has tried), against D-FM5HROUS7T3JWQNK.

So a predictor may read only the told record, the held blocks and the players' own paths, and a verdict to predict says so in its decision. A wanderer is carried on as it goes and never guessed at: at 0.9 m/s the lead moves it a tenth of a metre, and it harms nobody until it hunts. That is why the workload has none.

### Where it lives and what it costs
- **A named measurement in `server/tests/world.rs`**, ignored in the suite and run through `scripts/world.sh`, as `predicted_walk::route` is. It uses the shared world's crowd, horde and clients (`support/world.rs`).
- **Its own server**, for one reason: a server's link is fixed when it starts, and the shared world's is clean. The one rtt-100 world of the measured scenario (`predict_build`) seats two builders on a laid floor with no room for zombies; to change it would move figures that runs are compared by, and make every run pay for a question asked once.
- **The tap**: the server writes each actor's id, incarnation and state after each tick into room taken when the test asks for it. It is behind a `test-hooks` feature, as the client core's and the C API's test reads are, so no shipped build has it. Without it only the 16 actors told every tick could be compared at every tick, and no replay could ask what telling the others more often would win.
- **In the suite**: the split and the predictors as plain functions over a recording, tested on hand-made tracks with known answers. No server, no time.
- **On the reference machine**: three windows of 80 s and the setup, about five minutes, once. It is long because a tail over turns needs them; for a check, one window.
- **Afterwards**: on "leave it", all of it goes, the tap too. On "tune", "tell" or "predict", it stays as that unit's acceptance, and goes when that unit closes. No budget is added to `trials.json`.

## Alternatives considered
- **More clients as witnesses instead of a tap.** Every word is the server's exact state, so enough listeners could cover the horde. But each hears only 16 at every tick, so 48 zombies need many, they are prey themselves and split the horde, and so many clients on the reference machine's four processors make the measured frames late.
- **Comparing with a client on a clean link.** It eases too and hears the far zombies as rarely, so it is no truth.
- **Aligning by wall time.** It adds the scheduling of two threads to the error. Ticks are on both sides already.
- **A phase of `scenario::world`.** See above: it would cost every run for good.
- **The demo horde's test (`server/tests/horde.rs`).** It is the same horde, but a process runs on one content set and that binary is not in the bundle the reference machine runs.
- **Judging the average, or today's easing against none.** Neither says when a player is wronged.
- **Building the predictor and measuring that.** The owner ruled that this milestone only decides (call C3), and one recording scores every candidate.

## Risks & open questions
- **The players are scripted.** Their legs decide how often zombies turn, and so the shares: with regular legs of 1.5 s, six frames in ten lay within half a second of a turn, stop or start. The figures after a turn, stop and fall do not depend on how many there are, so they are quoted beside the shares.
- **Too few falls.** Zombies fall only where the ground does. Fewer than 30 falls, and falls are reported and not judged.
- **A replayed predictor has no route or push.** In the thick of a horde it will be wrong where zombies shove. That is what the client would really have.
- **The tick.** The horde's tick can pass its budget (B-IZCKTFB64LTVZQRD). Skipped periods are numbered, so the comparison holds; they are counted and reported.

For the owner:
1. **How often may a zombie be shown more than its own radius from where a blow would find it?** Recommended: one frame in twenty.
2. **If both would bring zombies within that, are they told more often or predicted?** Recommended: told more often, for the reasons under the rule. You leaned toward predicting; that was before anyone knew whether the link or the silence between words does the harm.
3. **Should an item in the own hand change at the key, as the own strike does, and go back if the server says otherwise?** Recommended: yes, for the first picture of a held item. It does not decide own-beam's question about the light.

## Order of work
1. **The tap.** Proof: a word told of tick `n` equals the tap's state after `n` to the wire's grid; off, it allocates and writes nothing; the shipped server is built without it.
2. **The split and the predictors over a recording.** Proof: hand-made tracks (steady walk, reversal, stop, fall) give the parts and overshoots worked out by hand, and the parts sum to the whole.
3. **The window with bodies.** Proof: a run on a build host, marked as from a loaded machine, prints every figure and its counts and passes its own validity checks.
4. **The switches.** Proof: the same run gives 200 switches, none lost from the count.
5. **The runs, the verdict and the clearing away.** Proof: three windows on the reference machine under the void rule, the figures in Evidence, the decision recorded.
