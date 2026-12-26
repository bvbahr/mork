# first-game: slices

The order in which the engine gets what the first game needs. DESIGN.md has the shapes these slices build. The game
itself, and which of its steps needs which slice, is in the private plan. Brackets name the milestone's criteria: 1 the
owner has played it, 2 mechanisms under neutral names with public test content, 3 the standing budgets.

**When.** No slice compiles before milestone/horde is finished (the owner, 2026-12-26). Until then each may be designed
and reviewed, and its test content written.

**Order.** The largest risk goes first: that a person is still the same one after nobody has looked. Then what gives
persons a reason to act, then what a player can do with them. What rests on the new ground comes when that ground has
cleared its own list of faults, and nothing here waits for it before slice 9.

| # | Slice | Slot | After | Criteria | Needs from others |
|---|---|---|---|---|---|
| 1 | one-day | frontier | horde finished | 2 | none |
| 2 | goods | depth | horde finished | 2 | none |
| 3 | rules | depth | horde finished | 2; moddable's 2 | none |
| 4 | reasons | frontier | 1, 2, 3 | 2 | none |
| 5 | word-of-mouth | frontier | 4 | 2 | none |
| 6 | use-and-ask | frontier | 5 | 2 | none |
| 7 | trade-and-jobs | frontier | 6 | 2 | none |
| 8 | away | depth | 2, 7 | 2 | task/leave-and-rejoin |
| 9 | spots-and-rooms | frontier | 1 | 2 | slice/buildings; the new ground on main |
| 10 | full-town | frontier | 7, 8, 9 | 1, 3 | the new ground's roads; clothed persons (milestone/own-art) |
| 11 | harm | frontier | 5, 6 | 1, 2 | shares its rule of death with milestone/survival-loop |
| 12 | wheels | frontier | 10 | 1, 2, 3 | milestone/vehicles: the engine decision, a car that drives |
| 13 | sides | frontier | 11 | 1, 2 | none |
| 14 | making | depth | 7 | 1, 2 | none |

Each slice is opened as a unit when its turn comes, with its own design where it says so. Ones without a line between
them may be built side by side, two at a time (the host's `parallel`).

**Ladder.** What the owner can see, in order.

| Rung | Slices | State (2026-12-26) |
|---|---|---|
| 1. A few persons go about a day on a small course; one leaves, comes back, and the day went on | 1 | not begun |
| 2. A load doesn't arrive, somebody's day changes, and somebody can say why | 2 to 6 | not begun |
| 3. A job taken before somebody else takes it, paid, and money spent | 7 | not begun |
| 4. The same at full size, on the new ground: **the owner plays the game's first and second step** | 8, 9, 10 | waits for the new ground |
| 5. A car found, loaded and driven: **the third step** | 12 | waits for milestone/vehicles |
| 6. Blows, robbery, sides and making: the steps after | 11, 13, 14 | not begun |

If wheels are late, harm goes before them. Rungs 1 to 3 are shown to the owner on a demo server as they come, on
hand-built ground. They are no substitute for playing rung 4.

## How it is judged

These hold for every slice from the one that first makes them possible.

- **Public test content.** A pack `mork.test.society` has a handful of persons, three goods and a course, with words of
  no game. Every test and demo here runs on it, and CI never needs the private content.
- **The long run.** The persons' step runs without a world, on game time (DESIGN.md, "What a person does"). Thirty days
  of the test content take at most a minute on the build host. It runs outside the suite and daily, since the suite has
  only some 22 of its 158 seconds free. Slice 4 brings it.
- **Pairs.** Where a slice claims that something *causes* something, two runs with one seed differ in that thing alone,
  and the outcome differs.
- **Seen and unseen.** What a slice settles for persons out of sight is also played with a body, many times, and the
  outcomes agree within bounds that the slice writes down before the first run.
- **A fault planted.** Each check on the save or the book is shown to fail on a save or a run with one fault put in.
- **The tick.** Each slice that adds work to a tick reports it on the reference machine beside the horde's loads.

## 1. one-day: persons with a day of their own, seen or not [2]

Goal: three persons go through a day on a hand-built course. A player follows one, leaves, comes back later, and finds
them where the day has taken them.

Done when:
- One day is run twice, once with a player beside each person and once with nobody near. At every full hour each person
  is at the same spot doing the same step, and no arrival differs by more than 5 s.
- Over 1,000 times out and back no person ever has two bodies, and no body is without a row.
- A server stopped and started in the middle of a trip gives the same rows, bit for bit, and the same arrival.
- On the course every trip of a person who is watched from 10 to 90 m away arrives, around a corner and through a
  doorway. If the straight walk doesn't do it, the slice's design weighs ways drawn with the course against routes, and
  says what it measured.
- The developer's desk shows any person's row: where, doing what, until when.
- 64 persons with bodies in one player's interest keep the tick within the standing 8 ms on the reference machine, and
  what a cut takes on the sim thread is reported at DESIGN.md's full sizes.
- The owner has seen it on the demo server.

Steps: a design of its own for coming out, folding and walking to a spot, reviewed. The persons' table, its save and
its content. The step by game time. Bodies. The desk's window. The demo.

## 2. goods: amounts, holders and the exchange [2]

Goal: goods and money have one place each and can't be lost or doubled.

Done when:
- 100,000 drawn exchanges between persons, chests and spots, with refusals, full tables and ended persons among them,
  leave the book balanced after each one.
- An exchange that is refused at any of its legs leaves every row as it was.
- Each of these planted faults is caught: a leg skipped, an amount raised by one in the save, a row there twice, a
  holder that isn't there.
- A stack that is another's keeps saying so through a sale, a chest, a save and a death, and stops at content's time.
- The kit's slot empties with the last of its good, and today's kit tests hold unchanged.

Steps: stacks, things as holders, ways and the book, with content and save. The exchange. Ownership. The kit's tie.

## 3. rules: content's CEL, typed and without heap [2; moddable's criterion 2]

Goal: a rule in content decides, and a wrong rule can't get past the load.

Done when:
- Every rule of the test content gives the same answer as a published CEL implementation, over a table of cases with
  the edges in it: whole numbers against fractions, overflow, division by zero, and `&&` and `||` where one side fails.
- A rule with a wrong type, an unknown name or a construct outside the strict part is refused at load, and the message
  names file, key and place.
- Running rules allocates nothing, by the test that already watches the sim thread's heap.
- A rule that fails as it runs gives its envelope's stated answer and is counted.
- 1,000 rules of the length the first game uses take a share of the tick that the slice's design sets before measuring.

Steps: read the language's current specification. A design of its own that weighs an existing crate against a small one
of ours, reviewed. The checker and the flat form. Envelopes. Its server half serves milestone/moddable's criterion 2,
and that milestone is told.

## 4. reasons: a plan that breaks for a cause [2]

Goal: a person changes their day because of something, and the row says what.

Done when:
- In a pair of runs a load arrives in one and doesn't in the other. Who waited for it does something else that day in
  the second and only there, and the why names the deed.
- Every choice in thirty days of the long run has a reason from content and, where the reason has a cause, a deed.
- With everybody due at once nobody waits longer than `choices_per_tick` allows by count.
- Thirty days take at most a minute, and two runs with one seed are alike, bit for bit.

Steps: deeds. Reasons to break a plan, weighed by rules. Errands: fetch, bring, go to, wait. The long run.

## 5. word-of-mouth: who saw it, who heard it [2]

Goal: what happens is known by those who saw it, and travels by meeting.

Done when:
- A deed nobody saw is known to nobody but its doer after thirty days, in every seed run.
- Every word in a run leads back, from person to person, to somebody who was there and could see it by the server's own
  rules of sight.
- A witness who didn't know the doer has a description, and no rule that reads their word can get the name.
- With one person's memory full, what goes is the least weighty word, and what content keeps for good stays.
- A deed seen by a body and the same deed settled out of sight reach the same number of persons, within the slice's
  bounds.

Steps: witnessing, from the mobs' sight for bodies and by place for persons out of sight. Telling. Forgetting. Regards.

## 6. use-and-ask: point at somebody and hear why [2]

Goal: a player asks a person what is the matter and gets the true reason.

Done when:
- A player points at a person, a chest and a board, and each opens its screen. Out of reach or out of sight it doesn't.
- After slice 4's failed load the person says why their day went otherwise, and a second person who heard of it says so
  too. The test reads both from the client's side.
- A client that has opened nothing has received nothing about anybody's goods, words, debts or regards. The test looks
  at what was sent, not at what is shown.
- Each refusal reaches the screen as a reason.
- The owner has seen rung 2 on the demo server.

Steps: aim at persons and things. A holder's and a person's part of the read-only view model, and their intents. The
screens, in the base game's Luau (D-XWZZ4ZLC54CTEBWR). A player's name, asked once.

## 7. trade-and-jobs: stock, debts, and work taken by one [2]

Goal: a lack makes a job, somebody takes it, and it is paid once.

Done when:
- Two persons who take one job in the same tick: one has it, and the other is told that somebody was faster.
- With a rejoin and with a restart put in at every stage of a job, the fee is paid exactly once or given back exactly
  once.
- Each ending is reached in a test and told to the taker: done, giver gone, goods gone, too late.
- In a pair of runs a shelf is emptied. A job for it appears in that one, and the shelf is full again within the time
  the test content allows.
- What a shop buys in a day stops at content's limit, by whoever sells, and starts anew the next day.
- A debt that can't be paid changes what the debtor does, and one that is sold is owed to the buyer.
- A scripted player gets from nothing to a set sum through a client's own intents, with a rejoin and a restart on the
  way, on the real server.
- The owner has seen rung 3.

Steps: stock in steps and prices. Limits. Debts. Jobs with their fee set aside. The trade, board and debt screens.

## 8. away: the character stays when its player leaves [2]

Goal: what the owner answered on 2026-12-26, and nothing beyond it.

Done when:
- A table of cases is run through and gives only what DESIGN.md states: in the own locked room, in the same room
  unlocked, in somebody else's locked room, and outside; a person run by rules takes, a player takes, a mob strikes.
- In none of them does the character end, over thirty days of the long run with its player away.
- A player who leaves while a mob strikes them comes back alive, at the lowest health if it came to that, without what
  was taken.
- After a restart the character is where it was, with what it had, before anybody has joined.
- At the return the player is told every deed that touched the character, and nothing else.
- With every seat taken, absent characters take none, and neither the actors' table nor a tick pays for one nobody is
  near.

Steps: claims and locks as rows, on content's own spots until slice 9. The one question whether something is left
alone, asked by the exchange, by harm and by hunters. The telling at the return.

## 9. spots-and-rooms: places in buildings that rules can name [2]

Goal: a building's plan says where the bed, the counter and the board are, and what a door locks.

Done when:
- Every spot of every plan can be reached on foot from outside, both ways, by the check that already walks the plans.
- A spot's name is the same after a restart, on every platform, and whichever square is asked for first.
- A plan with two spots on one cell, a spot nobody can stand at or a room with a gap is refused at load by name.
- A door that is locked keeps persons and players without the right outside, and opens for who has it.
- The road from a place to the next, and from the road to a door, can be asked for as a line, and a person walks it.

Steps: agreed with the lead of slice/buildings first: spots and rooms in the plans' format, doors in use (slice/doors),
and who builds the server's way to ask for roads.

## 10. full-town: the first version's size on the new ground [1, 3]

Goal: the game's first two steps can be played where they are meant to be.

Done when:
- The private content loads at its full size and runs a day without a refused table.
- With every person it has, eight players and the horde's 128 hunters in one place, the tick, the downlink and the
  frame hold their standing budgets on the reference machine. The numbers of this load are fixed before the first run.
- The long run of the private content holds the limits written for it, with the engine's own tables and rules.
- **The owner has played the first step, and the second,** and what they say is worked in or laid down as work.

## 11. harm: health, giving up, death and what is left [1, 2]

Goal: a blow has a consequence for whoever it hits, player or not.

Done when:
- A person and a player with the same health and the same wound go the same way under the same blows.
- An end does all that DESIGN.md's table says in one tick, for a giver, a taker, a debtor and a creditor each, and the
  book balances after it.
- A body holds what the dead had, can be searched once for each good, and goes at content's time.
- The same fight, seen and unseen, ends alike within bounds set before.
- A person gives up, runs or fights by content's rule, and says why.

Steps: a design of its own, together with milestone/survival-loop's needs (B-W4TQ5CVEYA62KRNH). It decides what aiming
at a moving body over a bad link needs, which no decision covers yet.

## 12. wheels: a vehicle that is owned, loaded and driven by others too [1, 2, 3]

Goal: what milestone/vehicles makes drive becomes a thing with an owner, a load, fuel and faults.

Done when:
- A vehicle that is loaded, driven, left, stolen and found keeps its load, fuel, faults and owner, through a restart too.
- A person drives a road seen and unseen, and arrives at the same time within the slice's bounds.
- A car nobody saw comes into sight on its road, at speed, with its load.
- As many vehicles as the first version has, with their collisions, keep the tick within 8 ms on the reference machine.
- **The owner has played the third step.**

Steps: begun when milestone/vehicles has decided the physics engine and tried two cars over a bad link.

## 13. sides: what a group holds against somebody [1, 2]

Goal: groups, a price on a head, fines, and pursuit of who was named and no other.

Done when: a deed with a witness brings pursuit and the same deed without one doesn't, in a pair of runs; a fine takes
what the design says and leaves the rest as a debt; a price is paid once, and never to the dead's own next character.

## 14. making: a bench, a recipe and time [1, 2]

Goal: goods are turned into others by hand, at a spot, for a time.

Done when: what goes in and comes out is in the book by content's ways; a making broken off by leaving, a restart or an
end gives back or uses up what the design says, once.

## What is not here

- What the persons look like and wear is milestone/own-art's.
- How a vehicle moves, and predicting it, is milestone/vehicles'.
- Loot in buildings nobody has entered is milestone/survival-loop's (B-EBVNDH3P7QDR55NL).
- Typed patches and mods of other people are milestone/moddable's.
- Sound, and people who hire others.
