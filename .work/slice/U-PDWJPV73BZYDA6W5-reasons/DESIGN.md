# Design: reasons

How something comes between a person and their day, and how they can say what it was. The milestone's DESIGN.md has the
shapes ("What a person does, and why", "What people know"). This page rests on one-day's step (U-F2JVAWLZO5JJKX42), the
goods (U-C5XC7PZUHGLMREWF) and the rules (U-H6ENG7RWTVIE7KFY). None of them is built, and nothing here was run. Every
figure is reckoned.

## The shape in short

1. **Something asks, and then they weigh.** Seven things can make a person weigh anew. At all other times no rule runs.
2. **Turns go by game time, one person at a time.** So a tick, an hour and a restart give the same rows.
3. **The heaviest reason wins.** It sends the person on an errand, or sets one of their numbers, which can keep them
   from a step for days. The row keeps the reason, and the deed behind it.
4. **People know what they carry, what lies where they stand, and what happened to themselves.** Nothing else reaches a
   rule. What others tell comes with slice 5.
5. **Waiting is for something a rule can see.** It ends the moment that is there, or in vain, and that is a deed.

## One clock for all of them

One-day steps each row by itself, as no row there touches another. Here one person brings what another waits for. So
`society::advance(society, content, ways, from_ms, to_ms, log)` takes one event after the other *over all rows*, the
earliest first, up to `to_ms`. One-day's step of a row stays as it is and is one of its parts.

At one millisecond the order is this, and within a line by the persons' numbers:

| | Event | |
|---|---|---|
| 1 | a trip: a new way, an arrival, held, given up | one-day's |
| 2 | a need reaches a level | "Numbers" |
| 3 | a wait is over | so a load that comes on the last millisecond is in time |
| 4 | an hour of the day: a step, or the daily rules | |
| 5 | one turn | "A turn" |

**Whoever is ready tries at once.** A stop or a wait is *ready* when somebody comes to it, and when goods change that it
looks at. After every line of the table all that are ready try, the lowest number first. An exchange that succeeds makes
every stop and wait ready again that looks at those goods, lower numbers too, and the lowest is next again. One that is
refused makes nobody ready. So a load that is brought, seen and taken on one millisecond goes by the numbers, wherever
the call ends. A wait that is over isn't opened again. **From line 3 on, whoever has tried in vain and whose time is
over fails there and then,** and what follows is ready in its turn, until nobody is ready and nobody's time is over. So
a stop with no time that a turn begins is tried once and ends in the same call. `advance` never returns before that, and
what a player's exchange or the ground makes ready is tried first in the next call, at its `from_ms`.

Each row's next event is worked out when the row changes and kept beside the rows, unsaved. A tick looks through 64
times and mostly finds nothing.

**It comes to an end.** A stop is done once and a wait is fulfilled once. An errand has at most eight stops, only a turn
or an hour begins one, and turns are at least a millisecond apart. So only so much can happen at one moment.

## A turn

**What asks.** Each is a bit in the row, set until the turn:

| Asks | When | Its deed |
|---|---|---|
| `step` | the hour of a step that has a rule has come | none |
| `daily` | the hour of the daily rules has come | none |
| `arrived` | they came to the spot of a step that says `looks` | none |
| `need` | one of their needs reached one of its levels: a bit for each need and level, 16 in all | none: the reason names the need |
| `no_way` | they gave up a trip of their day | "no way through", with the place |
| `in_vain` | what they waited for in a step didn't come | content's for that wait |
| `failed` | an errand ended before its last stop was done | that of the stop where it ended |

The row has a deed for each of the last three. If one of those is asked again before the turn, the later deed stays.

**Whose turn it is.** Whoever is asked while no bit of theirs is set gets the next number of a count that only rises.
The lowest number has the turn, and further asks before it keep the place. So whoever is asked again by their own turn
stands behind all who were waiting. The count is saved, and each row's number.

Between two turns lie `turn_every_ms` of game time, content's, at least 1. The moment of the last turn is saved. So a
turn comes at a moment that doesn't depend on how often the step is called.

This takes the place of the count for each tick that the milestone's page had. Such a count gives a run by hours other
rows than one by ticks, and the long runs would then test another game than the one played. It still bounds a tick: with
100 ms, a factor of 8 and 30 ticks a second there are at most 3 turns in one, and 64 persons who are asked at once have
all had theirs after 6.4 s of game time, 0.8 s on the clock.

The loader wants `capacity.persons × turn_every_ms` to be *less* than the shortest gap between two hours that can ask:
any two of a role's steps, over midnight and from the last day of the cycle to the first too, and the daily hour with
each of them. So everybody has had their turn before their next hour.

**What happens in it,** in this order:
1. *Daily:* each number with a daily rule gets its new value. All of these rules read the numbers as they were before.
2. *Step:* its rule is asked. Yes, and it is taken up. No, and they stay with the step they have.
3. *Reasons:* those of the role's are weighed whose ask is among the bits. Each gives a whole number. The largest is the
   candidate, and of equal ones the first in content's list. 0 or less is no.
4. The candidate wins if it weighs *more* than the errand they are on. The errand of a step weighs 0, and so does none.
   Winning ends that errand and sets the numbers the reason sets. Then the reason's own errand begins. If it has none,
   they go on with the step they have at once, as after any errand, with what that step still has to come. A wait of the
   step that is under way goes on, as they aren't sent anywhere.
5. The bits the turn began with are cleared, and nothing is weighed later on their account. What asked during it has a
   new place in the count. A candidate that didn't win changes nothing.

**A reason** names one ask, and what it does: an errand, numbers it sets, or both. At `need` it names the need and the
level, and at `in_vain` and `failed` it may name the deed's kind. As it has one ask, its cause is that ask's deed or
none, whatever else asked in the same turn. Content that wants one answer to two asks writes two reasons.

**Setting a number** is how something lasts longer than an errand. A reason sets `stays_away` to 3, a daily rule takes
one off each day, and the step's rule is `person.numbers.stays_away == 0`. Needs can't be set.

**A reason wins once between two hours of the day.** A bit for each of the role's reasons says which have won, and the
next hour whose step comes up clears them, taken up or not. Otherwise an errand that fails at once would send the same
person off again at every turn. Its second-best reason may win the next time: sent somebody to look, then pay more.

## The why

The row has a reason's key number, the deed or none and, if it was a word that asked, that word's witness, since when,
and until when it is told. Two things write it: a reason that wins, and a step's no for which content has a reason. The
second only does if they are on no errand and no reason won in the same turn. A new one replaces it. It is told while
the errand lasts, and for content's `told_for` after it began. So somebody who is back at their counter in the afternoon
can still say why the morning went otherwise. A step's own errand, and a day that goes as planned, have no why. A new
step doesn't end one.

What is told is content's text for the reason. A reason about a need names the need, so the why says which one it was. A
no has no deed: on the second day that somebody stays away the text says why, and not what happened. A deed that lasts
as long as a number can come with slice 6, if play misses it.

## Numbers

A role's persons have the `numbers` that content declares: up to 16 names, each with a least and a most, both whole.
What each person begins with is content's.

**A need** is a number that also has:
- `per_day`, how much it grows in a game day, up to its most
- up to four `levels`, each of which asks when it is reached from below. How many is structural, and where they lie
  isn't

Four of the 16 may be needs. The row keeps each one's value and its *rest*, the part of a unit that has already grown,
counted in units of one part in as many as a day has milliseconds. One moment in the row says as of when, for all four.
Later the value is
`value + (rest + ms × per_day) ÷ day_ms`, and the remainder is the new rest, all in whole numbers of
128 bits. At its most a need has no rest and doesn't grow. A level is reached at the first whole millisecond at which
the value is there, which is the same division rounded up. So nothing is lost or won by looking often.

When one is lowered, all four are brought up to that moment first, and the rest stays. If a level lies above the new
value, its bit is cleared: whoever ate before their turn isn't sent off hungry. If no other bit is set, there is no
turn.

**A cut brings the needs up to its moment** in what it writes. So a changed `per_day` counts from the load on, and never
for what has already grown. Two rows are compared with their needs brought up to one moment.

**Using up** one of a good lowers a need by what content says for it, down to its least. It goes through the exchange,
by a way out of the world.

**A daily rule** gives a number its new value, once a day at content's hour for all of them. The row keeps the day whose
hour last came for it, written as the hour comes and not at the turn. So a turn after midnight still counts for the day
before. An hour comes for somebody only if its day is later than that one. So it is asked once in each day, however a
restart falls. In a new world, and for somebody new, the last time counts as done: they begin with content's numbers. A
daily rule can't be on a need. What it gives beyond the number's bounds is cut to them and counted in the stats.

**A wish** is such a number: 1, 2, 3 are wishes in content's own list, and the rule says which it is from now on.
`person.numbers.wish == 1 && person.goods.token >= 60 ? 2 : person.numbers.wish`

## Steps

A step of the day may have, besides one-day's hour, days and spot:
- `rule`, and `refused`: the reason for the why when it says no
- `looks`: arriving at its spot asks
- one of two: an `errand` that it sends them on, or something it `waits` for

A role needs a step without a rule, and the loader refuses one that has none. A single day of its cycle may have only
one with a rule.

**Which step the clock is held against.** Each time a step comes is a day and the step's place in it, and those have one
order, as content can't change the order of steps under a save. The row keeps the step they have, and the *last that
came*, written as its hour comes. A step comes for somebody only if it is later than that. "A start" has what becomes of
them.

**Somebody new** gets the last step without a rule whose hour has come. The clock's step counts as come.

**What a step sends them to do** is kept in the row as one of four: *none*, *to come*, *under way*, *spent*. Taking up a
step sets *to come*, or *none* if it has neither errand nor wait. Only what is to come can begin. A wait begins when
they stand at the step's spot and are on no errand, also if they stood there already. An errand begins as the step is
taken up, wherever they are, or right after the errand they are on. It is spent once it is over, in whatever way, and
before the day goes on. So nothing of a step happens twice, and nothing is left out that another errand held up. If an
errand breaks a wait off before `by`, it is spent too, and nothing was in vain.

## A start

The section holds a digest of `society.json`. If it is the same, nothing is decided at a start: whoever had a turn to
come still has it, at its place in the count, and the first call goes on where the last one ended.

**If content has changed,** this happens once, at the moment the rows were stepped to and before anything else:
1. A step's turn that was to come is dropped, and the last step that came is the one before it. A level's bit is cleared
   if the level now lies above the need's value. If nothing asks somebody any more, they leave the count.
2. *A round of turns.* It holds what was still to come, so a daily turn of yesterday sets its numbers and has its
   reasons before today's hour is looked at.
3. The hours are looked at as they now are. If the last time the daily hour came is on a later day than the one in the
   row, it comes now. If the clock's step is later than the last that came, that comes now. Else nothing does: a no
   stays a no, and whoever took up a step whose hour has moved back stays with it.
4. *A second round.* So nobody has an hour's turn to come when the next hour does, however near it is.

In a round everybody who is asked as it begins has one turn, in the count's order and with no time between. After each,
whoever is ready tries, as after line 5. Whoever is asked again by that waits for a turn like any other. The last turn
was then at this moment.

*A level is known by its place in the list,* as a step is, and the loader wants the levels to rise. If the second moves
from 20 to 15, somebody at 20 whose turn was to come still has it: they are past the second level, as it now is. Nobody
who is past a level that moved below them is asked for it on that account.

An errand and a wait that are under way go on. Their stops, and which step has which, are structural, and the time they
have is in the row. A wait's rule is asked anew.

## Errands

Content's `errands`: a key, and one to eight stops. A stop is a spot (`home`, `work` or a key), what to do there, how
long to try at most, and what follows if it fails: the `next` stop or the `end`.

| Do | Done when |
|---|---|
| `fetch` an item, at least and at most so many | they have been given it by the spot |
| `bring` the same | they have given it to the spot |
| `use` an item, at least and at most so many | it is used up, from what they carry |
| `wait` for a rule, or with none | the rule says yes. Without one, when the time is over, and with no time at once |

- **How many.** As many as there are up to the most, and as fit by size: a good that adds room counts by its size alone.
  If that is less than the least, or the exchange refuses it, the stop isn't done yet.
- **They try on arriving, and again whenever goods change** at the spot or on themselves. `Society` already notes whose
  goods its functions changed (goods, "The kit"); this reads the same list. Nobody asks in between.
- **It fails** when the time is over, or when they give up the way there. Either writes a deed. At `next` they go on. At
  `end` the errand is over, and `failed` asks with that deed. At the last stop `next` is refused by the loader.
- *Going to a spot* is waiting without a rule for no time.
- **After the last stop, or where it ends,** they go on with the step they have, by one-day's table for taking up a
  step. It starts from where they are and what their last trip was for, and an errand's trips are in the same fields as
  the day's. Nothing is asked.
- **The hours go on meanwhile.** A step is taken up, or asks, at its own time. Only the walking waits.
- **A heavier reason ends an errand** where it is. What they carry they keep. Nothing resumes it.

The row has the errand, its weight, which stop, since when they have been there, and until when they try. The deadline
is written as they arrive, so a changed content doesn't move it.

*A person as a stop, and following,* need to know where somebody is. They come with slices 5 and 17. `home` and `work`
are the person's own.

## Waiting

A step's wait has a rule, an hour `by`, and the kind of deed it is when it ends in vain. The moment is written as the
step is taken up: the first `by` after the step's hour.

- The rule is asked as it begins and whenever goods change at the spot or on themselves. On yes the wait is over, and
  nothing follows.
- **A wait's rule reads goods and nothing else,** at a stop too: their own and those where they stand. So it can't
  become true without something that asks it. The loader refuses any other name in it.
- In vain it is at `by`, if they stand there. Whoever only comes there later, from an errand they were already on, has
  the rule asked once. On no it is in vain at that moment. So nobody knows of a missing load before they have looked.
- If the next step is taken up before `by`, the wait is dropped, and nothing was in vain.

## Deeds

The table is the milestone's: kind, who did it, to whom or what, where, when, and the deed it came from. Kinds are
content's names. Two have a job the engine needs, and content says which: `no_way`, and `gave_up_waiting` for a stop
whose time is over. Each step's wait names its own. A stop may name one that is written as it is done: a load brought.

**Who may read one.** In this slice a deed reaches only the row of who did it, as the cause of their why. No rule reads
a deed. That somebody else's load failed is written as *their* deed, and whoever waited has a deed of their own that
says what they saw: it wasn't there. The two aren't joined, as nobody in the world has joined them yet.

**What goes.** Nothing is swept as it goes. When a deed is to be written and the table is full, all go that no row and
no word names. If there are none, the milestone's order holds. A person names at most four: the why's and three that
ask. The loader wants room for four for each person and one more, so in this slice no deed goes that somebody still
names. A deed that a later one came from isn't kept by that.

## What a rule may read

Four envelopes:

| Envelope | Gives | If it fails |
|---|---|---|
| `Willing`: a step's rule | bool | false |
| `There`: a wait's | bool | false |
| `Weighing`: a reason's | int | 0 |
| `Daily`: a number's | int | the number stays |

| Name | What | Who may read it |
|---|---|---|
| `person.goods.*` | how many they carry | all |
| `here.goods.*` | how many lie at the spot they stand at, 0 on the way | all |
| `person.numbers.*` | content's numbers, as they are now | all but `There` |
| `day.of_cycle`, `day.minute` | the day, from 1, and the minute of it | all but `There` |
| `chance` | 0 to 99, from the world's secret seed, the person's number and the moment | all but `There` |

- `chance` is worked out and never saved. It is whole numbers only.
- **Goods get short names in content.** `counted: { sack: 'mork.test.society:sack' }`, at most 16. An item's key has a
  colon and is no CEL name, and rules would otherwise be bound to one pack's prefix. With 16 numbers and twice 16 goods
  an envelope stays under the 64 names it may have.
- **Only what a rule reads is filled in.** The load knows which names those are. The rules' page foresees both this and
  names from content (its section 10), and this slice builds them. The envelope's fixed names stay the macro's.
- There is no name for another person, another spot or a deed. A game that wants one is refused by name.

## Content

All of it is in `society.json`, a local file of the server.

| Field | Kind |
|---|---|
| `numbers`: key → least, most, and for a need `per_day` and `levels`, or a `daily` rule | keys, which are needs, and how many levels, structural |
| `daily_at`, `turn_every_ms` | tuning |
| `counted` | tuning |
| `uses`: item → need and by how much, and the way out | tuning |
| `deed_kinds`, and the two with a job | keys structural |
| `errands`: key → stops | keys, and each one's stops by count, order, spot and what is done, structural |
| `reasons`: key → one ask (a need with its level, a deed's kind), rule, errand, the numbers it `sets`, `told_for`, text | keys structural |
| a role's `reasons`, by order | structural, at most 16 |
| a step's `errand`, and whether it `waits` | structural, as the steps are in one-day |
| a step's `rule`, `refused`, `looks`, and a wait's rule, `by` and deed | tuning |
| a person's `numbers` | new worlds only |

A reason that a step's `refused` names has a text and `told_for` only.

The loader also refuses, by file, key and place: a name that isn't there, a reason with an ask that does nothing, one
that sets a need or a value outside its number, a level outside its number or not above the one before it, a least above
a most, a stop at a spot that holds nothing for goods, a stop no way leads to from the role's spots or from another
stop, and an errand without stops.

## The save

`FORMAT` rises. The section of the persons gets the digest of `society.json`, the moment of the last turn and the count
of asks, and each row about 180 bytes more: 16 numbers, four rests and their moment, the bits that ask with the levels',
their number in the count, three deeds, the last step that came with its day, what the step sends them to do, the day of
the daily rules, which reasons have won, the step's wait, the errand and the why. With one-day's fields that is within
the 256 the milestone reckons with. The deeds follow: next number, count, rows.

The reader refuses, with the row and the field to raise or restore: a number outside its table, a rest of a unit or
more, a moment of the needs, a turn or a deed later than the one the rows were stepped to, two rows with one number in
the count, a bit nothing in content has, a stop past the errand's last, a why whose reason content doesn't have, and two
deeds of one number. A why of another role's reason is no fault, as people can change their work later on. Nor is a
cause that is gone. If content has lowered a number's most, the value is cut to it at the load and the log says so, as
bounds are tuning.

## The long run

`server/src/society/long_run.rs`, in tests only: content, rows, ways without a world, and `advance` once a game hour. It
can bar a piece of a way and take goods away at a moment, which is how a pair of runs is made to differ in one thing.

**The log** is a trait with one method for each thing that happens: a turn with who asked, each weight, what won, its
deed and the step it was in; a step taken up or refused; a deed; an exchange; a stop done or failed. The server's does
nothing and costs nothing. The test's writes all of it down.

| What | Reckoned |
|---|---|
| Events of 64 persons in 30 days, 16 steps and some 20 turns a day each | 70,000 |
| Rules, up to 18 a turn | 700,000, so 0.3 s at the rules' own limit of 0.4 µs |

So the minute is no tight limit, and one seed of thirty days belongs in the suite if it takes less than 2 s there. A
hundred seeds run daily with the measured scenarios. PLAN.md has it all outside the suite.

## What else was weighed

| Way | Why it lost |
|---|---|
| So many choices a tick | a run by hours differs from one by ticks, see "A turn" |
| No limit at all: everybody weighs at the moment something asks | right for 64 persons. But slice 12's ways around and a later game's 320 persons would then all fall in one tick, and putting an order in afterwards changes every run |
| Weigh all reasons every game minute | simple. 64 × 1,440 turns a day for nothing, and a reason comes up to a minute late |
| A plan made ahead, with goals and costs for each act | it finds ways nobody wrote. Nobody can say then in a sentence why, and that is what the slice is for |
| A stack of errands, each going on after the heavier one | the row grows, and somebody goes on with an errand whose reason is long gone |
| A deed for each lack and each need | the table fills with what only the person themselves can tell, and the reason says it already |
| The waiting person's deed points at the carrier's | right, and nobody there knows it. A screen would tell the player what no one in the world does |

## Tests, and what would disprove it

`mork.test.society` gets: a fourth good, `loaf`, that is used up; a need `hunger` with three levels; a `wish`; a carrier
who brings sacks to the shelf each morning, a keeper who waits for them until noon, and two who fetch a loaf.

| Test | Disproved by |
|---|---|
| **The pair:** the carrier's shelf is empty at the start of one run | before the wait is over, a decision of anybody but the carrier that differs. After it, a keeper with the load who doesn't keep the planned step; one without it who does anything but the errand the test names; a why whose deed isn't that keeper's own "it wasn't there" of that day; anybody else whose day changed without a reason in the log |
| The same with the carrier's way barred, and with the load coming one millisecond before noon, at noon and one after | in vain at noon exactly, or not one after |
| Bringing, seeing and taking at one millisecond, by three persons in all six orders of their numbers, the bringing begun by a trip's end and by a turn, with a cut there | another outcome than the one the test lists for that order; one that depends on the cut |
| Thirty days by ticks of 267 ms, by odd spans drawn anew, by hours, and cut and read at 200 drawn moments | any bit of a row, a deed or the log that differs |
| Everybody asked at one moment, at the tightest gap the loader allows. The first fails at once and is asked again, and the last has a step with a rule | a turn later than persons × `turn_every_ms`, or out of order; the last one's step not asked before the next hour. A gap one millisecond tighter that loads |
| Every why of thirty days against the *decision* in the log that wrote it | another reason, deed or moment than that decision's; a decision with the deed of another ask. One turn with `failed` and `in_vain` at once is built for it |
| A lighter and an equal reason during an errand | a why or a won bit that changed |
| A need by a second account of the test's own, in fractions, at rates that don't divide a day, lowered at drawn moments a million times over, with `per_day` changed at a load | a value or the millisecond of a level that is ever another one |
| Two needs, one long past its level: the other reaches one; both reach one on a millisecond; one is lowered before the turn; a restart between | a reason of the need that didn't ask, a break after it was lowered, a why that names the wrong one |
| A step with a rule, yes and no; alone on one day of the cycle; under an errand; with a restart at each millisecond between its hour and its turn, and right after. Each with the hour moved to before and after the cut, with the next step's hour moved to before it too, and to a millisecond after it with everybody asked | asked twice or not at all for one day, a refused step taken up. A role with no step without a rule that loads |
| An errand of three stops with a restart at each stop, on each way, and in each wait; each stop failing with `end`, and each but the last with `next`; a heavier reason during each; a step taken up and one refused meanwhile | another order of stops or another deadline than the test lists; an errand resumed; anybody who, after success, `end` or giving up, isn't on the way to the spot of the step they have, or there. `next` at the last stop that loads |
| A step's errand held up by another, and one that is over, both at the same spot, with a cut before and after each change | the first left out, the second begun again |
| A wait fulfilled by goods on themselves only, and one begun where they already stand | in vain |
| A stop with no time and an empty shelf, begun by a turn; a wait begun after its `by`; with a cut there and an exchange between the calls | a stop that is still open after the call |
| A reason that only sets a number, won on the way to a stop, during a step's wait, and with a step's errand held up; with a cut | without an errand held up, anybody who isn't then on the way to the spot of their step, or at it; with one, anything but its first stop, once, from where they are; a wait broken off |
| A level's turn to come, with the levels moved up past the value and down below it over the restart | a break for a level that wasn't reached, or none for one that was |
| A changed start with a delivery by the first turn that the second person's reason reads, an errand that fails at once, and a daily turn to come that a reason answers, with and without today's hour due | the second who doesn't see it; a second turn in one round; the reason left out, or won twice for one day |
| A start with the same content while turns, errands and waits are to come | any bit that differs from a run without it |
| An errand that fails at once, and is the only answer to `failed` | more than one start of it before the next hour |
| Two who fetch the last loaf on one millisecond | both have it, or the higher number has |
| A reason that sets a number to 3, with a daily rule that takes one off | a step refused on other than the days the test lists, over a restart on each of them |
| The daily rule with a restart before, at and after its hour and its turn, with the hour moved both ways. A turn for 23:59 still to come at a cut just after midnight, and the hour moved to 00:00 | asked twice for one day, or not at all |
| A wish reached; one that can still be reached; one that can't be any more. Each again after a restart | another wish than the one the test lists for that case |
| The deeds' table at the least the loader allows, for thirty days | a named deed that is gone |
| The section with each of the reader's refusals | a save that loads, or a refusal without row and field |

**Planted faults,** each of which must turn a test red: turns counted by the call and not by time; an ask by one's own
turn put before the others; the rest of a need dropped when it is lowered; the hour before the deadline at one
millisecond; an exchange that makes only higher numbers ready; `won` never cleared; the last step that came written only
when it is taken up; the daily day written at the turn; the turns of a changed start spaced as others are; a spent
errand begun again; `here.goods` read at the spot they are bound for; the why written by a candidate that didn't win.

**No heap:** `advance` with a turn, an errand and a deed, under the counting allocator.

**Measured on the reference machine:** the persons' stage with 64 bodies and everybody asked at once stays within
one-day's 0.5 ms at the 99th percentile, thirty days of the long run take at most a minute, and what the cut takes with
the deeds' table is written down.

## Steps

Each is one merge that builds and passes.

1. **numbers-and-turns:** numbers, needs, daily rules, names from content in the rules, the one clock, turns, steps with
   a rule. The long run with its log. After one-day's persons-step and the rules' step 4.
2. **errands:** stops, waiting, deeds, the why. After goods-table, with the long run's own holders.
3. **reasons-saved:** the section, the reader's refusals, the restart cases, the desk's request with why and errand.
   After one-day's persons-saved and goods-of-persons.
4. **reasons-measured:** the hundred seeds in the daily run, the measurements, the demo's course with a load that can
   fail, the decisions to record.

## What it asks of others

- *The milestone's page and plan:* turns by game time in place of a count for each tick, and which deeds go first.
- *One-day:* `society::step` for one row stays, and is called by `advance`. Its section says that the second step of the
  row is held against the clock from here on.
- *Goods:* the list of whose goods changed has every holder, and not only persons whose hand did.
- *The rules:* a list of names for each rule, and filling by it.

## What could still go wrong

- *Too few reasons, or too many.* Whether a day that breaks reads as somebody deciding, or as somebody twitching, shows
  only in play. `told_for`, the weights and "once between two hours" are the places to turn.
- *One second-best reason.* Whoever has two answers to a lack takes them in the order of their weight and never both at
  once. A person with much to do may look slow.
- *Needs while a player is away* stand still (the owner, 2026-12-27; slice/away).
