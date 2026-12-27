# first-game: slices

The order in which the engine gets what the first game needs. DESIGN.md has the shapes these slices build. The game
itself, and which of its steps needs which slice, is in the private plan. Brackets name the milestone's criteria: 1 the
owner has played it, 2 mechanisms under neutral names with public test content, 3 the standing budgets.

**When.** No slice compiles before milestone/horde is finished (the owner, 2026-12-26). Until then each may be designed
and reviewed, and its test content written.

**Order.** The largest risk goes first: that a person is still the same one after nobody has looked. Then what gives
persons a reason to act, then what a player can do with them. What rests on the new ground comes when that ground has
cleared its own list of faults.

| # | Slice | Slot | After | Criteria | Needs from others |
|---|---|---|---|---|---|
| 1 | one-day | frontier | horde finished | 2 | none |
| 2 | goods | depth | 1 | 2 | none |
| 3 | rules | depth | horde finished | 2; moddable's 2 | none |
| 4 | reasons | frontier | 2, 3 | 2 | none |
| 5 | word-of-mouth | frontier | 4 | 2 | none |
| 6 | use-and-ask | frontier | 5 | 2 | none |
| 7 | spots | depth | 1 | 2 | slice/buildings: the format, real buildings, the way from a road to a door; the new ground on main; task/map-squares: roads as lines, and the pin on a square's list |
| 8 | first-step | frontier | 6, 7 | 1, 3 | the buildings' new look, approved by the owner; clothed persons, which the owner wants (2026-12-27) and no unit makes yet (milestone/own-art) |
| 9 | trade-and-jobs | frontier | 6 | 2 | none |
| 10 | away | depth | 9 | 2 | slice/doors |
| 17 | rivals | frontier | 9 | 2 | none |
| 11 | second-step | frontier | 8, 10, 17 | 1, 3 | none |
| 12 | harm | frontier | 10 | 1, 2 | shares its rule of death with milestone/survival-loop |
| 13 | wheels | frontier | 11 | 1, 2, 3 | milestone/vehicles: the engine decision, a car that drives |
| 14 | sides | frontier | 12, 13 | 1, 2 | none |
| 15 | making | depth | 14 | 1, 2 | none |
| 16 | whole-version | frontier | 15 | 1, 2, 3 | none |

The numbers are names. The table is in the order of building, and 17, which came later, stands where it is built.

A slice's "Done when" asks for nothing that a slice outside its "After" builds. Each slice is opened as a unit when its
turn comes, with its own design where it says so. Ones without a line between them may be built side by side, two at a
time (the host's `parallel`).

**Ladder.** What the owner can see, in order.

| Rung | Slices | State (2026-12-26) |
|---|---|---|
| 1. A few persons go about a day on a small course; one leaves, comes back, and the day went on | 1 | not begun |
| 2. A load doesn't arrive, somebody's day changes, and somebody can say why | 2 to 6 | not begun |
| 3. The same at full size, on the new ground: **the owner plays the game's first step** | 7, 8 | waits for the new ground and its houses |
| 4. A job taken before somebody else takes it, paid, and money spent, on the small course | 9 | not begun |
| 5. **The owner plays the second step** | 10, 17, 11 | not begun |
| 6. A car found, loaded and driven: **the third step** | 13 | waits for milestone/vehicles |
| 7. Blows and robbery, sides, making: **the owner plays the fourth step, the fifth and the sixth** | 12, 14, 15 | not begun |
| 8. **The first version as a whole** | 16 | not begun |

Slices 9, 10 and 17 don't wait for the new ground. If it is late, rung 4 comes before rung 3. If wheels are late, harm
goes before them, and what sides and making need no vehicle for is built meanwhile. They stay open until they are
played. Rungs 1, 2 and 4 are shown to the owner on a demo server as they come. They are no substitute for playing.

## How it is judged

These hold for every slice from the one that first makes them possible.

- **Public test content.** A pack `mork.test.society` has a handful of persons, three goods and a course, with words of
  no game. Every test and demo here runs on it, and CI never needs the private content.
- **The long run.** The persons' step runs without a world, on game time (DESIGN.md, "What a person does"). Thirty days
  of the test content take at most a minute on the reference machine. It runs outside the suite and daily, since the
  suite has only some 22 of its 158 seconds free. Slice 4 brings it.
- **The run's own log.** A test that asks where something came from reads a log that the run writes as it goes, and not
  the tables, which forget. The log is the test's and never the server's.
- **Pairs.** Where a slice claims that something *causes* something, two runs with one seed differ in that thing alone,
  and the outcome differs.
- **Seen and unseen.** What a slice settles for persons out of sight is also played with a body, many times, and the
  outcomes agree within bounds that the slice writes down before the first run.
- **A fault planted.** Each check on the save or the book is shown to fail on a save or a run with one fault put in.
- **What a cut costs.** Each slice that adds a table measures what the cut takes on the sim thread at the first game's
  capacities, on the reference machine.
- **The tick.** Each slice that adds work to a tick reports it on the reference machine beside the horde's loads.

## 1. one-day: persons with a day of their own, seen or not [2]

A unit of its own: U-F2JVAWLZO5JJKX42, with its criteria, design and tasks.

## 2. goods: amounts, holders and the two ways to move them [2]

A unit of its own: U-C5XC7PZUHGLMREWF, with its criteria and design. The marks for goods that aren't the holder's own
come with what makes them: *taken* in slice 5, *entrusted* in slice 9.

## 3. rules: content's CEL, typed and without heap [2; moddable's criterion 2]

A unit of its own: U-H6ENG7RWTVIE7KFY, with its criteria, design and steps. Its server half serves milestone/moddable's
criterion 2, and that milestone is told.

## 4. reasons: a plan that breaks for a cause [2]

Goal: a person changes their day because of something, and the row says what.

Done when:
- In a pair of runs a load arrives in one and doesn't in the other. Who waited for it does something else that day in
  the second and only there, and the why names the deed.
- Every choice in thirty days of the long run has a reason from content and, where the reason has a cause, a deed that
  the run's log holds too.
- A need that isn't met breaks a day, and the why says which need it was. It runs by game time alone, seen or not.
- With everybody due at once nobody waits longer than `choices_per_tick` allows by count.
- A step whose rule says no isn't taken up, and the person stays with the one they have. It is asked once each time its
  hour comes, also when it is the only step of the day, under an errand, and with a restart right after the no.
- An errand with three stops goes to each once and in order, goes on after a restart at the stop it was at, and waits no
  longer than content allows. Then the day goes on with the step they have. A step that was refused meanwhile isn't it,
  and one that was taken up is, with a restart in between too.
- A number that a daily rule sets is set once in each day, also over a restart and when the server starts late in it. In
  runs that differ in one fact, a wish stays as long as it can be reached, and another one takes its place when it is
  reached, and when it can't be any more.
- Thirty days take at most a minute on the reference machine, and two runs with one seed are alike, bit for bit.

Steps: deeds. Needs. Reasons to break a plan, weighed by rules. Steps with a rule, and the daily one. Errands with their
stops: fetch, bring, go to, wait. The long run and its log.

## 5. word-of-mouth: who saw it, who heard it [2]

Goal: what happens is known by those who saw it, and travels by meeting.

Done when:
- Goods taken with nobody by are known as taken by nobody but the taker after thirty days, in every seed run.
- Every word that anybody ever had leads back, telling by telling in the run's log, to somebody who was there and could
  see it by the server's own rules of sight. The witness it names is that one.
- A witness who didn't know the doer has the looks, and no rule that reads their word can get the name. The doer changes
  their looks: the word still has the old ones, and the witness doesn't recognize them.
- Two persons, one with a word of the taking and one without, judge the same thing in the taker's hands differently.
  With another look given to the thing neither knows it.
- With one person's memory full, the least weighty word goes. With the deeds' table full, what goes is what DESIGN.md
  says, no word names a deed that isn't there, and whoever lost their story still gives their reason.
- Goods taken from one holder a hundred times take one row, keep saying whose they are when they are swapped for other
  goods, in a chest, over a save and an end, and stop at content's time after the last. Two lots of them put together in
  either order stop at the same time. Taken from two holders they take two rows. Back with whose they are, they are just
  theirs.
- Three who saw one deed and tell a fourth are three words there. One who tells it three times is one, and a rule that
  asks for two witnesses isn't met.
- Of two accounts by one witness that differ, which the test puts in, the nearer one stays, whichever comes first, and
  of two alike the first. Who heard both has a reason for it once, however often they meet, and no rule gets a name
  from it.
- In a pair of runs somebody takes one turn or another after they were last seen. Whoever is sent to them goes alike in
  both, to where they last saw them or were told they were, until they see or hear something newer. An older account
  that comes later changes nothing. Not finding them is a reason.
- A count that content names agrees with the words a person has, on both sides of the span's end and over a restart.
- A deed seen by a body and the same deed settled out of sight reach the same number of persons, within the slice's
  bounds.

Steps: taking, and the mark on what was taken. Witnessing: by the mobs' rules of sight for bodies, and by place for
persons out of sight. Those rules judge players only today, each on every fourth tick, and each costs the light on a
body. So sight is asked for the deed: once, for its doer, by the bodies near. Telling, and two accounts of one deed.
Forgetting. Counts. Regards. Where somebody is thought to be. Whose a thing seems to be.

## 6. use-and-ask: point at somebody and hear why [2]

Goal: a player asks a person what is the matter and gets the true reason.

Done when:
- A player points at a person and at a chest, and each opens its screen. Out of reach or out of sight it doesn't.
- After slice 4's failed load the person says why their day went otherwise, and a second person who heard of it says so
  too. The test reads both from the client's side.
- A client that has opened nothing has received nothing about anybody's goods, words or regards, except the lines that
  were said near it. The test looks at what was sent, not at what is shown.
- After slice 4's failed load the person says content's line for it by themselves when a player comes near, before
  anybody has asked. Two players near by get the same line, and one out of earshot gets nothing. Said ten times over a
  day it comes no oftener than content allows, and with 64 persons who all have something to say a player gets no more
  lines at once than content allows.
- What a player was told is in their notes: who said it, when, and what was said. It is still there after a rejoin, a
  restart, the end of who told it and the end of the deed. Two persons who said different things about one deed are two
  notes. The one that is one too many pushes out the oldest, and a new character of the same player has none.
- Each refusal reaches the screen as a reason. For a holder that isn't open to the player, in reach and in sight at that
  moment, it is the one refusal that gives nothing away, however often they ask.
- A person whom content gives a second text for a reason says that one to whom they don't trust, and the true one to
  whom they do. In the long run nobody else says anything that disagrees with their own words or their why.
- What somebody does at a spot gives a thing there another look, for everybody who sees it and after a restart, and a
  later step takes it back.
- The owner has seen rung 2 on the demo server.

Steps: aim at persons and things. A holder's and a person's part of the read-only view model, and their intents.
Speaking up, and where its line is drawn. The second text. A look changed at a spot. The notes, with their table. The
screens, in the base game's Luau (D-XWZZ4ZLC54CTEBWR). A player's name, asked once.

## 7. spots: places in buildings that rules can name [2]

Goal: a building's plan says where the bed, the counter and the board are, and which cells are a room.

Done when:
- Every spot of every plan can be reached on foot from outside, both ways, by the check that already walks the plans.
- A spot's name is the same after a restart, on every platform, and whichever square is asked for first. A generator
  that lists a square's buildings in another order fails the test that pins its version.
- A plan with two spots on one cell, a spot nobody can stand at or a room with a gap is refused at load by name.
- A save made before a hand-placed spot was moved, renamed or taken away is refused, and one made before its hours were
  changed isn't.
- The way from any place to any other that content's days can ask for is there as one line with its length, also over
  several roads and up to a door. A person walks it, and one out of sight takes as long for it, within the slice's
  bounds. The trips out of sight ask for no square of the map.

Steps: agreed with the lead of slice/buildings first: spots and rooms in the plans' format, which needs the format and
not the new look. The roads as lines come from the ground's map and the way to a door from slice/buildings (agreed with
mork-core-2 on 2026-12-26 for the roads). The map gives one road's course, heights and length, and the way over several
is this slice's. A design of its own for the ways: how many pairs, what they cost at load, and what it weighs against.
It is measured once the roads have their bends and wider spacing. For the reckoning: a square built to the map's caps
took up to 48.8 ms on the reference machine (task/map-squares).

## 8. first-step: the first version's size on the new ground [1, 3]

Goal: the game's first step is played where it is meant to be.

Done when:
- The private content for this step loads at its full size and runs a day without a full table.
- With every person it has, eight players and the horde's 128 hunters in one place, the tick, the downlink and the frame
  hold their standing budgets on the reference machine. The numbers of this load are fixed before the first run. A
  client draws at most 256 actors (D-PAK4L33SHA4XJCYR), so 120 are left for persons and absent characters. Everybody run by
  rules has a slot of their own, near or not (U-F2JVAWLZO5JJKX42).
- The long run of the private content holds those of its limits that concern what is built so far. Which these are is
  written down before the run.
- **The owner has played the first step,** and what they say is worked in or laid down as work.

## 9. trade-and-jobs: stock, debts, and work taken by one [2]

Goal: a lack makes a job, somebody takes it, and it is paid once.

Done when:
- Two persons who take one job in the same tick: one has it, and the other is told that somebody was faster.
- With a rejoin and with a restart put in at every stage of a job, the fee is paid exactly once or given back exactly
  once.
- Each ending in DESIGN.md's table is reached with the stacks' table full and giver, taker and destination at their
  limit. Fee and goods are where the table says, and the taker is told which ending it was.
- A job to collect a debt pays its taker when the debt is paid to them, and has nothing left to do when it is paid
  otherwise or sold. The same pair for a job about a person, for one about a thing, and with both on one tick.
- One taker has two jobs for the same goods from one giver, one done and one lapsed, with part of the goods stolen from
  them. Each settlement touches its own goods, and the stolen ones are the giver's wherever they turn up.
- A fee and an amount are changed in the content while a job is open: the save loads, and the job pays what
  was agreed.
- In a pair of runs a shelf is emptied. A job for it appears in that one, and the shelf is full again within the time
  the test content allows.
- An allowance shared by two holders stops at content's limit, whoever sells and whichever of the two buys, starts anew
  after content's time, and is neither forgotten nor renewed by a restart.
- A debt that can't be paid changes what the debtor does. One that is sold at other terms is owed to the buyer at those
  terms, once.
- A house lends, takes in and gives a job by its keeper and by nobody else, and to a player through a client's own
  intents. The test gives its post to another: it has the same goods and debts as before, and whoever had it can do
  nothing for it on the next tick. With nobody, over a restart too, no request gets at its goods, a job it gave is paid,
  the fee of one that lapses lies in its chest, with that and the stacks' table full as well, and what falls due is
  owed.
- What is due on a day of the cycle is due on that day, once, also when the server starts after it.
- A scripted player gets from nothing to a set sum through a client's own intents, with a rejoin and a restart on the
  way, on the real server with the test content.
- A player's character has the needs that persons have, sees them, and meets them from its own goods by the same
  function. An unmet one does what content says.
- A board opens as a chest does, and a client that hasn't opened one has received nothing about jobs, prices or debts.
- The owner has seen rung 4.

Steps: stock in steps and prices. Allowances. Posts and houses. Debts. Jobs with their fee set aside, and the mark on
what is entrusted. The trade, board and debt screens.

## 10. away: the character stays when its player leaves [2]

Goal: what the owner answered on 2026-12-26, and nothing beyond it.

Done when:
- A table of cases comes out as the owner's answer says, where it says something. It is written from the answer's
  words, before the code, by somebody other than who builds it: in a locked room of one's own, one lying elsewhere with
  a locked room, a room left open, no room, a thing left outside. In each a person run by rules takes, and a player
  does.
- The cases the answer leaves open come out as DESIGN.md has them and are named to the owner as ours: a guest in
  somebody's locked room, others' goods in one's own, and somebody else inside it, who isn't protected.
- A player who leaves and rejoins at every step of a tick, onto the old seat, another seat, and beside another player,
  has one body, and the same one if it was out.
- After a restart the character is where it was, with what it had, before anybody has joined.
- A player builds at, over and around one who lies there, away and with nobody near in between: it doesn't move. The
  same with as many bodies out as there may be, so that it has none.
- With a job, a debt and a claim running out meanwhile, nothing leaves the locked room or the character. Goods for a job
  that its taker left in the room of somebody who is away can't be handed over while they lie there, and lie there still
  when the job has lapsed.
- What a need does while the player is away is settled first: whether it runs on, and in what state they come back.
  Nobody has asked the owner yet.
- At the return the player is told what was taken off the character, up to the bound, and how much more there was. They
  are not told who it was, nor of anything that happened elsewhere.
- With every seat taken, absent characters take none, and neither the actors' table nor a tick pays for one nobody is
  near. No horde comes out or stays out for one. Others walk through one that lies in a doorway.
- Hunters beside a wooden wall with an absent character behind it leave it and the wall alone. With its player back they
  go for both.
- A door that is locked keeps persons and players without the right outside, and opens for who has it.

Steps: the slot of an absent character settled first. A slot of its own for each character, as persons run by rules
have, is the first way to weigh. Claims, locks and rooms placed by hand. The one question whether something is left alone, asked by the exchange.
The body that stays, and is taken over again. The telling at the return. Hunters leave every absent character alone
here, since without health a hunt would never end. From slice 12 on blows and hunters ask the same question as the
exchange, and hunt one that isn't left alone until it is at its lowest health.

## 17. rivals: others who learn, follow and step in [2]

Goal: a few answer what a player does well, and work that has fallen free is taken up again.

Done when:
- In a pair of runs a scripted player earns with some work, once where a person whom content lets change theirs can see
  it and once out of everybody's sight. Only in the first does that person take it up, and the why names the deed. A
  restart before the first hour of the new work changes nothing.
- Whom content doesn't name for it does nothing different, however well the player does.
- Who follows a player keeps content's distance and has no word of anything that couldn't be seen from where they were.
  In a pair of runs the one followed takes one turn or another once they are out of sight: the follower goes alike in
  both, and gives up content's time after they last saw them, over a restart too, and also if somebody tells them
  something newer meanwhile. A person who follows a person does the same seen and unseen, within the slice's bounds.
- Everybody in the test content who has a post ends in turn, and one takes other work instead. The post is free for
  content's time at least, over a restart too. Then it is taken within a bound written down before the run, by somebody
  there or, with none who can, by somebody new. With no free row either it stays free. Who went never comes back, and
  thirty days of it hold the limits set before the run.
- Over 1,000 rounds of stakes, with one who hasn't the stake and wants to play, one at their limit and the stacks'
  table full, who has what agrees with a count of the test's own. Whoever hasn't the stake never wins, a refused round
  changes nothing, and every round that nothing stands against is played. The same seed draws the same.
- The standings show persons by the sum that content names, and agree with the tables after each exchange of a long run.
  In a run where a rival earns more than the scripted player they pass them.

Steps: earning as a deed, and a role taken up. Posts that have fallen free. Following. Rounds of stakes. The standings,
and where they are read. The test course gets one person of each sort.

## 11. second-step: trade and work at full size [1, 3]

Goal: the game's second step is played, over days, with the server running on between.

Done when:
- What slice 8 asks of load, long run and budgets holds with the content of this step.
- The scripted player of slice 9 gets to its sum with the private content, on the new ground.
- **The owner has played the second step,** and what they say is worked in or laid down as work.

## 12. harm: health, giving up, death and what is left [1, 2]

Goal: a blow has a consequence for whoever it hits, player or not.

Done when:
- A person and a player with the same health and the same wound go the same way under the same blows.
- An end does in one tick all that DESIGN.md's table says of what there is by then, for a giver, a taker, a debtor, a
  creditor, somebody a job is about and whoever has a post, with every table full, and the book balances after it. Each
  later slice that adds a row to that table adds it to this test, and so does whichever of this one and 17 comes
  second.
- A body holds what the dead had, and each good can be taken from it once. While a player holds its chunk it stays,
  however long and however many others there are. After the last one leaves it stays for content's time and then goes,
  with a restart in the middle of that time too. A person's and a mob's go by a time of their own each.
- With as many bodies as rows, nobody new comes, a player who died is told to wait and gets in when a body goes.
- **No character ends while its player is away,** over thirty days of the long run, for each cause there is: a blow, a
  wound got before the leaving, hunger, a fall. Each is also timed to end it on the tick before the leaving, on that
  tick and on the one after: only the first does. A server with the check taken out fails it.
- A player who leaves while hunted comes back alive, at the lowest health if it came to that. One whose link moves to a
  new session within the hold is still hunted.
- The same fight, seen and unseen, ends alike within bounds set before.
- A person gives up, runs or fights by content's rule, and says why.
- A thing across a way holds up whom content says, here by role and on foot, and lets the others pass. Who knows of it
  goes the way round and arrives, seen and unseen within the slice's bounds. Who doesn't is held there, and knows
  then.
- **The owner has played the fourth step.**

Steps: a design of its own, together with milestone/survival-loop's needs (B-W4TQ5CVEYA62KRNH). It decides what aiming
at a moving body over a bad link needs, which no decision covers yet.

## 13. wheels: a vehicle that is owned, loaded and driven by others too [1, 2, 3]

Goal: what milestone/vehicles makes drive becomes a thing with an owner, a load, fuel and faults.

Done when:
- A vehicle that is loaded, driven, left, stolen and found keeps its load, fuel, faults and owner, over a restart too.
- Somebody who knows the owner takes it for the owner's, somebody who heard of the theft knows better, and with another
  look neither knows it.
- A person drives a road seen and unseen, and arrives at the same time within the slice's bounds.
- A car nobody saw comes into sight on its road, at speed, with its load.
- As many vehicles as the first version has, with their collisions, keep the tick within 8 ms on the reference machine.
- **The owner has played the third step.**

Steps: begun when milestone/vehicles has decided the physics engine and tried two cars over a bad link.

## 14. sides: what a group holds against somebody [1, 2]

Goal: groups, what they hold against somebody, and pursuit of who was named and no other.

Done when:
- A deed with a witness brings pursuit and the same deed without one doesn't, in a pair of runs.
- What a group imposes takes what content says, leaves the rest as a debt, and does so once. With the debts' table full
  it takes nothing, and the matter stands until there is room.
- A job about a person, wanted dead or alive as content says, is paid once, whoever fulfils it.
- An offer that is taken holds both to its terms, and one that isn't lapses, each with a restart on the way. A deed
  against it changes nothing as long as the other side neither saw it nor was told, and ends it once when they were,
  however often they are told. Each side is played by a player too.
- Whom content names for it passes on other looks than the witness told. One who passes that on in good faith is accused
  of nothing by it. Whoever asks along the chain comes to the two between whom it changed, as long as each still has the
  account they passed on. If one of them has heard it from the witness since, the asking ends without an answer. A rule
  gets the name of who changed it only where somebody saw that done. Where the witness knew the doer the name stays, in
  every seed run, and no word ever names a witness who wasn't there.
- Who looks into a deed goes from one person to the next, nearest first, and ends with a name, or with nobody left to
  ask.
- **The owner has played the fifth step.**

Steps: groups and what they hold against somebody. Pacts. Looking into a deed. Another account passed on. Pursuit.

## 15. making: a bench, a recipe and time [1, 2]

Goal: goods are turned into others by hand, at a spot, for a time.

Done when:
- What goes in and comes out is in the book by content's ways.
- A work meets a leaving, a restart and a death, each at its start, in the middle and when it is done. Each time its
  goods are where DESIGN.md says, once, and the time left is what it was. It can be broken off at its start and in the
  middle, and what went in comes back. Once done it can only be emptied, and gives what was made.
- A finished work with the stacks' table full, and one whose maker is at their limit, waits and is emptied later. One
  whose maker is dead is emptied by somebody else, and its spot can be used again.
- A scripted player earns a set sum with it on the real server.
- **The owner has played the sixth step.**

## 16. whole-version: every step, together [1, 2, 3]

Goal: the first version that the private plan describes, as a whole.

Done when:
- The standings show the ended beside the living, and still agree with the tables after each exchange of a long run.
- An end does all that DESIGN.md's table says in one tick, with every table full.
- For each way to earn that the private content has, a scripted player gets from nothing to a set sum on the real
  server, with a rejoin and a restart on the way.
- The long run of the whole private content holds all limits written for it, or the owner has let one go by name.
- The standing budgets hold with everything the version has, on the reference machine.
- **The owner has played every step,** and says that the first version is one.

## What is not here

- What the persons look like and wear is milestone/own-art's.
- How a vehicle moves, and predicting it, is milestone/vehicles'.
- Loot in buildings nobody has entered is milestone/survival-loop's (B-EBVNDH3P7QDR55NL).
- Typed patches and mods of other people are milestone/moddable's.
- Sound, and people who hire others.
