# Design: reasons

How something comes between a person and their day, and how they can say what it was. The milestone's DESIGN.md has the
shapes ("What a person does, and why", "What people know"). This page rests on one-day's step (U-F2JVAWLZO5JJKX42), the
goods (U-C5XC7PZUHGLMREWF) and the rules (U-H6ENG7RWTVIE7KFY). None of them is built, and nothing here was run. Every
figure is reckoned.

## The shape in short

1. **Something asks, and then they weigh.** Seven things can make a person weigh anew. At all other times no rule runs.
2. **Turns go by game time, one person at a time.** So a tick, an hour and a restart give the same rows.
3. **The heaviest reason wins** and sends the person on an errand. The row keeps the reason, and the deed behind it.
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
| 2 | what they do at a stop, and a wait that is fulfilled | "Errands", "Waiting" |
| 3 | a need reaches a level | "Numbers" |
| 4 | a wait is over | so a load that comes on the last millisecond is in time |
| 5 | an hour of the day: a step, or the daily rules | |
| 6 | one turn | "A turn" |

Each row's next event is worked out when the row changes and kept beside the rows, unsaved. A tick looks through 64
times and mostly finds nothing. A player's exchange and a change of ground come between two calls, as in one-day.

**It comes to an end.** An errand has at most eight stops, a step has one errand or one wait, and turns are at least a
millisecond apart. So only so much can happen at one moment.

## A turn

**What asks.** Each is a bit in the row, set until the turn:

| Asks | When | Its deed |
|---|---|---|
| `step` | the hour of a step that has a rule has come | none |
| `daily` | the hour of the daily rules has come | none |
| `arrived` | they came to the spot of a step that says `looks` | none |
| `need` | one of their needs reached one of its levels | none: the reason names the need |
| `no_way` | they gave up a trip of their day | "no way through", with the place |
| `in_vain` | what they waited for in a step didn't come | content's for that wait |
| `failed` | an errand ended before its last stop was done | that of the stop where it ended |

The row keeps since when it has been asked, by the first bit that was set, and a deed for each of the last three. If one
of those is asked again before the turn, the later deed stays.

**Whose turn it is.** Whoever has been asked longest, and of two alike the lower number. Between two turns lie
`turn_every_ms` of game time, content's, at least 1. The moment of the last turn is saved. So a turn comes at a moment
that doesn't depend on how often the step is called.

This takes the place of the `choices_per_tick` that the milestone's page had. A count for each tick gives a run by hours
other rows than one by ticks, and the long runs would then test another game than the one played. It still bounds a
tick: with 100 ms, a factor of 8 and 30 ticks a second there are at most 3 turns in one, and 64 persons who are asked at
once have all had theirs after 6.4 s of game time, 0.8 s on the clock.

The loader wants `capacity.persons × turn_every_ms` to be at most a game minute, and the hours of a role's day at least
a minute apart, the daily one among them. So everybody has had their turn before the next hour can ask.

**What happens in it,** in this order:
1. *Daily:* each number with a daily rule gets its new value. All of these rules read the numbers as they were before.
2. *Step:* its rule is asked. Yes, and it is taken up. No, and they stay with the step they have. If content gives a
   reason for the no, that becomes the why, unless they are on an errand.
3. *Reasons:* of the role's reasons, those are weighed that name one of the things that asked. Each gives a whole
   number. The largest wins, and of equal ones the first in content's list. 0 or less is no.
4. The winner sends them on its errand if it weighs *more* than the errand they are on. The errand of a step weighs 0.
   Otherwise everything stays as it is. All bits are cleared either way, and nothing is weighed later on that account.

**A reason wins once between two hours of the day.** A bit for each of the role's reasons says which have won, and the
next hour whose step comes up clears them, taken up or not. Otherwise an errand that fails at once would send the same
person off again at every turn. Its second-best reason may win the next time: sent somebody to look, then pay more.

## The why

The row has a reason's number, the deed or none, since when, and until when it is told. It is written by the winner of a
turn and by a refused step that has a reason. A new one replaces it. It is told while the errand lasts, and for
content's `told_for` after it began. So somebody who is back at their counter in the afternoon can still say why the
morning went otherwise. A step's own errand, and a day that goes as planned, have no why.

What is told is content's text for the reason. A reason about a need names the need, so the why says which one it was.

## Numbers

A role's persons have the `numbers` that content declares: up to 16 names, each with a least and a most, both whole.
What each person begins with is content's.

**A need** is a number that also has:
- `per_day`, how much it grows in a game day, up to its most
- up to four `levels`, each of which asks when it is reached from below

The row keeps the value and since when it has had it. At a later moment it is the value and the whole part of the time
since × `per_day` ÷ a day, no more than the most. When it is lowered, the part of a unit that has already grown is kept:
`since` moves to when the last whole unit was reached. At its most nothing grows, and `since` is the moment it is
lowered. So nothing is lost or won by looking often. Four of the 16 may be needs.

**Using up** one of a good lowers a need by what content says for it, down to its least. It goes through the exchange,
by a way out of the world.

**A daily rule** gives a number its new value, once a day at content's hour for all of them. The row keeps the number of
the day it was last asked for. At a start, whoever has an earlier day there than the last time that hour came is asked
now. So it is asked once in each day however a restart falls, and if content moves the hour it isn't asked twice on one
day. In a new world, and for somebody new, the last time counts as done: they begin with content's numbers. A daily rule
can't be on a need. What it gives beyond the number's bounds is cut to them and counted in the stats.

**A wish** is such a number: 1, 2, 3 are wishes in content's own list, and the rule says which it is from now on.
`person.numbers.wish == 1 && person.goods.token >= 60 ? 2 : person.numbers.wish`

## Steps

A step of the day may have, besides one-day's hour, days and spot:
- `rule`, and `refused`: the reason for the why when it says no
- `looks`: arriving at its spot asks
- one of two: an `errand` that it sends them on, or something it `waits` for

A role needs a step without a rule, and the loader refuses one that has none.

**Which step the clock is held against.** The row keeps the step they have and the step last asked about. Both are
written when an hour comes: at a step without a rule both, at one with a rule only the second. At a start the second is
held against the clock's step. If they differ, content has changed, and the clock's step is taken up or asks. If not,
nothing happens. So a no stays a no over a restart, and a turn that was still to come is still to come, as its bit is
saved. A role with one step has nothing to compare, and is asked at its next hour.

**Somebody new** gets the last step without a rule whose hour has come. The clock's step counts as asked.

**A step's wait** begins when they stand at its spot and are on no errand. **A step's errand** begins as the step is
taken up, wherever they are, or after the errand they are on. Each begins once for each time the step is taken up. If a
reason breaks it off, it isn't begun again.

## Errands

Content's `errands`: a key, and one to eight stops. A stop is a spot (`home`, `work` or a key), what to do there, how
long to try at most, and what follows if it fails: the `next` stop or the `end`.

| Do | Done when |
|---|---|
| `fetch` an item, at least and at most so many | they have been given it by the spot |
| `bring` the same | they have given it to the spot |
| `use` an item, at least and at most so many | it is used up, from what they carry |
| `wait` for a rule, or with none | the rule says yes. Without one, when the time is over |

- **How many.** As many as there are up to the most, and as fit by size: a good that adds room counts by its size alone.
  If that is less than the least, or the exchange refuses it, the stop isn't done yet.
- **They try on arriving, and again whenever goods change** at the spot or on themselves. `Society` already notes whose
  goods its functions changed (goods, "The kit"); this reads the same list. Nobody asks in between.
- **It fails** when the time is over, or when they give up the way there. Either writes a deed. At `next` they go on. At
  `end` the errand is over, and `failed` asks with that deed. At the last stop `next` is refused by the loader.
- *Going to a spot* is waiting without a rule for no time.
- **After the last stop** they go on with the step they have, by one-day's table for taking up a step. Nothing is asked.
- **The hours go on meanwhile.** A step is taken up, or asks, at its own time. Only the walking waits.
- **A heavier reason ends an errand** where it is. What they carry they keep. Nothing resumes it.

The row has the errand, its weight, which stop, since when they have been there, and until when they try. The deadline
is written as they arrive, so a changed content doesn't move it.

*A person as a stop, and following,* need to know where somebody is. They come with slices 5 and 17. `home` and `work`
are the person's own.

## Waiting

A step's wait has a rule, an hour `by`, and the kind of deed it is when it ends in vain. The moment is written as the
step is taken up: the first `by` after the step's hour.

- The rule is asked as they arrive and whenever goods at the spot change. On yes the wait is over, and nothing follows.
- In vain it is at `by`, if they stand there. Whoever comes later, or comes back from an errand later, has the rule
  asked once. On no it is in vain at that moment. So nobody knows of a missing load before they have looked.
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

Three envelopes:

| Envelope | Gives | If it fails |
|---|---|---|
| `Willing`: a step's rule, and a wait's | bool | false |
| `Weighing`: a reason's | int | 0 |
| `Daily`: a number's | int | the number stays |

| Name | What | Who may read it |
|---|---|---|
| `person.numbers.*` | content's numbers, as they are now | all |
| `person.goods.*` | how many they carry | all |
| `here.goods.*` | how many lie at the spot they stand at, 0 on the way | all |
| `day.of_cycle`, `day.minute` | the day, from 1, and the minute of it | all |
| `chance` | 0 to 99, from the world's secret seed, the person's number and the moment | `Weighing`, `Daily` and a step's rule |
| `asked.step`, `.arrived`, `.need`, `.no_way`, `.in_vain`, `.failed` | what asked, as truth values | `Weighing` |

- `chance` is worked out and never saved. It is whole numbers only. A wait doesn't read it, or it could be waited for.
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
| `numbers`: key → least, most, and for a need `per_day` and `levels`, or a `daily` rule | keys, and which are needs, structural |
| `daily_at`, `turn_every_ms` | tuning |
| `counted` | tuning |
| `uses`: item → need and by how much, and the way out | tuning |
| `deed_kinds`, and the two with a job | keys structural |
| `errands`: key → stops | keys, and each one's stops by count, order, spot and what is done, structural |
| `reasons`: key → what asks (a need with its level), rule, errand or none, `told_for`, text | keys structural |
| a role's `reasons`, by order | structural, at most 16 |
| a step's `rule`, `refused`, `looks`, `errand`, `waits` | tuning; the steps are structural as in one-day |
| a person's `numbers` | new worlds only |

The loader also refuses, by file, key and place: a name that isn't there, a reason that asks for nothing, a level
outside its number, a least above a most, a stop at a spot that holds nothing for goods, a stop no way leads to from the
role's spots or from another stop, and an errand without stops.

## The save

`FORMAT` rises. The section of the persons gets the moment of the last turn, and each row about 170 bytes more: 16
numbers, four times for the needs, what asks and since when, three deeds, the step last asked about, the day of the
daily rules, which reasons have won, the step's wait, the errand and the why. With one-day's fields that is within the
256 the milestone reckons with. The deeds follow: next number, count, rows.

The reader refuses, with the row and the field to raise or restore: a number outside its table or past its most, a
need's `since`, a turn or a deed later than the moment the rows were stepped to, a bit nothing in content has, a stop
past the errand's last, a reason that isn't the role's, and two deeds of one number. A cause that is gone is no fault.
If content has lowered a number's most, the value is cut to it at the load and the log says so, as bounds are tuning.

## The long run

`server/src/society/long_run.rs`, in tests only: content, rows, ways without a world, and `advance` once a game hour. It
can bar a piece of a way and take goods away at a moment, which is how a pair of runs is made to differ in one thing.

**The log** is a trait with one method for each thing that happens: a turn with who asked, each weight and what won; a
deed; an exchange; a stop done or failed. The server's does nothing and costs nothing. The test's writes all of it down.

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
| **The pair:** the carrier's shelf is empty at the start of one run | a difference before the load is due; a keeper who does the same in both; a why without the deed, or with one that isn't theirs; anybody else whose day changed without a reason in the log |
| The same with the carrier's way barred, and with the load coming one millisecond before noon, at noon and one after | in vain at noon exactly, or not one after |
| Thirty days by ticks of 267 ms, by odd spans drawn anew, by hours, and cut and read at 200 drawn moments | any bit of a row, a deed or the log that differs |
| Everybody asked at one moment, with the lowest number asked again at once | somebody whose turn comes later than persons × `turn_every_ms`, or out of order |
| Every why and errand of thirty days against the log | a reason that didn't win there, a deed the log doesn't have, an errand without either |
| A need by a second account of the test's own, in fractions, lowered at drawn moments a million times over | a value that is ever another one |
| A need with nothing to use up: at each level and at its most | no break at a level, a break without one, a why that names another need |
| A step with a rule, yes and no; as the only one; under an errand; with a restart at each millisecond between its hour and its turn, and right after | asked twice or not at all, a refused step taken up |
| An errand of three stops with a restart at each stop, on each way, and in each wait; each stop failing with `next` and with `end`; a heavier, an equal and a lighter reason during each | a stop left out or twice, a time that begins anew, an errand resumed, a lighter one that wins |
| An errand that fails at once, and is the only answer to `failed` | more than one start of it before the next hour |
| Two who fetch the last loaf on one millisecond | both have it, or the higher number has |
| The daily rule with a restart before, at and after its hour, and with the hour moved over the restart both ways | asked twice in one day, or not at all |
| A wish reached; one that can't be reached any more; a pair of runs that differ in one good | a wish that changes in the run where it can still be reached, or stays in the other |
| The deeds' table at the least the loader allows, for thirty days | a named deed that is gone |
| The section with each of the reader's refusals | a save that loads, or a refusal without row and field |

**Planted faults,** each of which must turn a test red: turns counted by the call and not by time; the remainder of a
need dropped when it is lowered; the hour before the deadline at one millisecond; `won` never cleared; a step asked
about written only when it is taken up; `here.goods` read at the spot they are bound for.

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

- *The milestone's page and plan:* turns by game time in place of `choices_per_tick`, and which deeds go first.
- *One-day:* `society::step` for one row stays, and is called by `advance`. Its section says that the second step of the
  row is held against the clock from here on.
- *Goods:* the list of whose goods changed has every holder, and not only persons whose hand did.
- *The rules:* a list of names for each rule, and filling by it.

## What could still go wrong

- *Too few reasons, or too many.* Whether a day that breaks reads as somebody deciding, or as somebody twitching, shows
  only in play. `told_for`, the weights and "once between two hours" are the places to turn.
- *One second-best reason.* Whoever has two answers to a lack takes them in the order of their weight and never both at
  once. A person with much to do may look slow.
- *Needs while a player is away* are the owner's to say, and slice 10 asks it.
