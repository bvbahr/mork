# Design: rivals

A few answer what somebody else does well, and work that has fallen free is taken up again. The milestone's DESIGN.md
has the shapes ("Other work", "Work that has fallen free", "Following", "A round of stakes", "The standings"). This page
rests on slice/one-day (rows, ways), slice/reasons (the one clock, turns, errands), slice/word-of-mouth (words, sight),
slice/trade-and-jobs (deals, debts, jobs, posts) and slice/use-and-ask (pages). None is built, and nothing here was run.
Every figure is reckoned.

## The shape in short

1. **Earning is a deed with an amount.** Whoever has a word of it can weigh it, and nobody else.
2. **Work changes at one hour of the day.** A person decides at any time, and begins at the next daily hour at which
   they have no job in hand. One function does it for all cases.
3. **A post that is free is offered once a day,** first to those there and then to somebody new.
4. **Who follows aims at the place where they last saw the other,** and never at where the other is.
5. **A round of stakes is one exchange among those who have the stake.**
6. **The standings are written up at content's hours.** What hangs there is the last one written, not what is true now.

## Earning

Content's `livings`, up to 16: a key, the role that goes with it, `at_least`, and what counts as earning by it. That is
one or more of: selling an item to a trader, the fee of a kind of job, being paid a kind of standing debt.

When an exchange of slice/trade-and-jobs matches one, and brings `at_least` or more, a deed of the kind content names
`earned` is written with it: by whoever got the money, with the living and the amount. The first living that matches
counts. A deed's row gets both fields, 8 bytes. Players and persons alike.

- **Who learns of it** is slice/word-of-mouth's: who is near a person, and who sees a player. The amount is part of what
  a witness sees.
- **`at_least`** keeps somebody who sells one by one from filling every memory near by with small deeds.
- *A count can add up.* An entry of `counts` may say `adds: 'amount'`, name a living, and be *by me* besides *by them*
  and *to me*. As whoever did it has a word of it, what somebody has earned themselves comes from their words like
  everything else. So people compare as far as they remember, and nothing is kept for it.
- A reason that asks by `saw` or `heard` can name a living. `word.amount` is new for `Weighing`, `Minding` and
  `Telling`.

## Other work

**`may_take`** is content's list for each person: a role, and the spot that is their work then. Up to 8. The entries for
somebody new are in their post's. Whoever has none never changes.

**A reason may `take` a role.** It is weighed only if the person's list has that role, they don't have it already, and
they aren't bound for other work. If it wins they are **bound**: the row keeps the role, the spot, and the post if it is
one. The why is written as for any reason, so they can say it from then on. Its errand, if it has one, goes on as usual.

**Bound, they take no new job.** `take_job` fails for them like a stop whose time is over.

**`take_up(person)`** happens at the daily hour (`daily_at`), if they have no job in hand, else at the next one. A job
ends at its time at the latest, so it comes to that. A job is not given up for it: goods on the way would count as
taken. In one step:
1. If they have a post, it is free from this moment on.
2. An errand, a wait and the step's sending are dropped. What they carry they keep. A round's sum is settled first, see
   "Rounds of stakes".
3. The row gets the role, the spot of work and since when. They get the last step without a rule whose hour has come, as
   somebody new does, and the clock's step counts as come. They set out from where they are.
4. Which reasons have won is cleared, and so is `step` among what asks. All else that asks stays, and the new role's
   reasons answer it.
5. If it is a post, `give_post` gives it to them.

Numbers, goods, home, debts, words and regards are the person's and stay. So does what others know them as: somebody who
looks for the one who did this work goes to whom they knew in it, until they have seen otherwise.

`person.role_days`, the whole days since they took up what they do, is new for `Weighing`. With it content keeps
somebody from changing back and forth.

## Work that has fallen free

A post's row has who has it or since when it is free. Content gives a post:

| Field | |
|---|---|
| `free_for_ms` | how long it stays free at least, at least 1 |
| `takes` | a rule in the envelope `Taking`, whole: how likely this person is to take it |
| `successor`, `successor_after_ms` | who comes if nobody does, and since when free, not less than `free_for_ms`. Without it nobody comes |
| `wages` | up to two kinds of standing debt that its house owes whoever has it |

**At the daily hour,** in this order, after the daily rules have been asked for and before anybody has a turn:
1. *Each post in content's order* that has been free for `free_for_ms` and that nobody is bound for. All living persons
   run by rules are weighed whose `may_take` has its role, who aren't bound, and whose own post, if they have one,
   stands *later* in the list. The largest above 0 is bound for it, of equal ones the lowest number. If there is none,
   and it has been free for `successor_after_ms`, somebody new comes.
2. *Each who is bound,* by number, takes it up if they can.

- **`Taking` reads** the person's numbers and goods, `person.role_days`, `day.*` and `chance`. It reads nothing of the
  one who had it. That a post is free needs no word: after content's days everybody there knows it, as they know what
  hangs at a board. This is the one place where the engine says what people know without anybody having told them.
- **It comes to an end.** Whoever leaves a post for another goes up the list, so the gap goes down it, and is filled or
  reaches the last.
- **The bound,** as the test writes it down: `free_for_ms`, or `successor_after_ms` where nobody there can, and then two
  days and the longest `within_ms` of any kind of job. If whoever is bound ends first, it counts anew from there.

**Wages belong to the post.** When it changes hands the old holder's row of such a kind has no next moment any more:
what is owed stays owed, and the row goes when that is paid. The new holder gets a row of their own. If they have an old
one with this house of this kind, that one runs again. Lending and tabs leave as many rows of the debts' table free as
all posts have wages. If none is left all the same, the person stays bound until the next daily hour, and the stats
count it.

**Somebody new** is made in one step or not at all. Asked first: a free row among those for persons run by rules, rows
and amounts for their goods by the exchange's lines (slice/goods, "What is kept back"), a name, a row for the wages.
Then they get a number never used before, the role, the post, home and work, kind, numbers, goods and `may_take` of the
post's entry, and stand at the spot it names. The goods come in by a way of the book. They have no word, no regard and
no debt, and nobody knows them by sight. If anything is wanting nobody comes, and it is asked again the next day.

- **Their name** is the next in content's `names`, by a count that is saved. One that somebody alive, or a body, still
  has is passed over. After the last the list begins again. If all are in use nobody comes.
- **A row rests before somebody else gets it,** as long as a freed slot is held (slice/one-day), in game time and
  rounded up, from a moment that is saved. That page allows two bodies in one slot within that time only because they
  are the same person.
- **What is kept by row goes with the person:** their two bits in every deed, and the bit slice/away keeps of who has
  tried in an absence. Else somebody new would never be told of what the one before them knew.

## An end, for those run by rules

The plan has ends in slice 12. Posts can't fall free without one, so this slice builds the function for persons run by
rules, `end(person, body)`, with the milestone's table as far as its tables exist by then. In this order:
1. their sum for the standings is worked out, and a row of the *ended* is written: number, name, role, when, how, sum.
   64 rows, and the oldest goes
2. jobs about them, given by them and taken by them, by `end_job`. One they had taken and not fetched hangs again
3. debts both ways, then marks that name them, rooms and claims
4. their post is free, and what they were bound for is open again
5. words, regards, whom somebody follows or looks for: that stop fails as nobody is there to be found
6. goods stay on the body, or go by the way `gone`, and the row with them

Only tests and the operator call it here. Slice 12 adds players' characters, what a body does, health, and works; pacts
come with slice 14.

## Following

A stop's `follow`, for `them` (slice/word-of-mouth, "Finding somebody"):

| Field | |
|---|---|
| `keeps` | two distances. Nearer than the first they stand, farther than the second they go on |
| `pace` | theirs while they follow, if it isn't their usual one |
| `loses_after_ms` | how long after they last saw the other they give up |
| `until_seen` | kinds of deeds. Seeing the other do one ends the stop, and it is done |
| the stop's time | as at any stop |

**The row keeps the aim and when they last saw them.** The aim is a *place*: a way and how far along it, or a spot. The
moment begins as the stop does, and the aim is then the spot in their regard for the other. Without one the stop fails.

**Every `follow_every_ms`,** content's, spread by number like the talking, they look:

| Whom they follow | Seen when | The place it gives |
|---|---|---|
| a person | they are no further off along the ways than `near_m`, by slice/word-of-mouth's *near*, `indoors` too | where that one's row has them |
| a player | the mobs' rule of sight holds, from the follower's body, on the tick into which the look falls | the point of the ways nearest to the player, in a straight line, and of equal ones the first |

- *Seen,* and known by sight as they look now: the place is the new aim, and the moment is now. If they are farther than
  the second distance, or are going already, they go towards it up to the first distance before it. Nearer than that
  they stand. They never step back. To a player the distance is the shorter of the straight line and the ways, so that
  somebody on the other side of a hedge isn't walked around to.
- *Not seen:* the aim stays, and they go all the way to it. There they stand and look on.
- *Told of a newer place,* at a spot: that spot is the aim if its time is later than when they last saw them. The moment
  stays as it was.
- **They give up** at the millisecond `loses_after_ms` after the moment, if they haven't seen them by then. The stop
  fails with content's deed `lost`, and `next` or `end` holds.

So nothing they do rests on where the other is while they don't see them. Whoever turns off out of sight is followed to
the place where they were seen last, whichever way they took. Whoever leaves the ways is lost as soon as they are out of
sight, as the nearest point of the ways is as far as anybody goes.

**A trip to a place** is a trip as slice/one-day has it, with one field more: the point of its last way at which it
ends. At a spot that is the way's end. Whoever has arrived in the middle of a way and is sent on, sets out as somebody
who is going does: by the end that makes the whole trip shorter. A barred piece holds them as it does everybody, and
giving up the trip fails the stop.

**Which way they face.** Going, along the way. Standing in a `follow`, towards the aim, which follows from the row. So
they see somebody who stands before them, and lose one who walks round behind them.

**What they see on the way** they have as every witness has it. The slice adds no other way to learn anything. The
player isn't told that somebody follows. They can turn round.

**What it costs.** For a person: two places and the distance between them, under 1 µs. For a player: the nearest point,
by the boxes slice/one-day has for the ways' straight parts, some 5 µs, one walk of sight, and the light on the player,
worked out once for all who look on that tick or taken from the mobs' cache. At `follow_every_ms` of 2 s and a factor of
8 that is four looks a second for each follower. The loader wants at least one second of game time.

## Rounds of stakes

Content's `games`: a key, a spot, the stake in `money`, `round_every_ms` (at least a game minute), and a rule `plays` in
the envelope `Staking`, bool. A step of the day may say `plays` with a game at its spot.

**A round** comes every `round_every_ms`, by the clock and the game's place in the list, so nothing is saved for it:
1. *Who plays:* living persons run by rules who stand at the spot in such a step, on no errand, whose rule says yes, and
   who carry the stake of their own, as far as they know. By number, the first nine. With fewer than two there is no
   round.
2. *Who wins* is drawn among these, from the world's secret seed, the game and the moment.
3. *One exchange:* each of the others gives them the stake, eight legs at most. If it is refused nobody has played, and
   the stats count it.

Everybody in the round has a row of money that is at least the stake, the winner too, and money has no size. So with the
stacks' table full, or the winner at their limit, the round goes through. A refusal would be a fault.

**What it did to them.** The row keeps their sum for the sitting, plus or minus. `Staking` reads it as `person.staked`,
with numbers, goods, the day and `chance`, so somebody can stop. *The sitting is over* when they take up another step,
an errand begins or they change their work. If the sum isn't 0 a deed is written, `ahead` or `behind` as content names
them, with the amount, by them, seen like any deed at that spot. A new ask, `settled`, comes with it. Then the sum is 0.
An end drops it. So an evening is one deed for each, and not one for each round.

Players don't play in this slice. They can stand by and see who gets up with less.

## The standings

**The sum** is content's: for each item what one is worth in it, for each kind of debt how many hundredths of what is
owed *to* them and *by* them count, and whether a house's sum counts for whoever has its post. Whole numbers of 64 bits,
in hundredths. Counted are the goods a person carries and those in holders that are theirs, whatever the mark, but for
entrusted ones. `standing(person)` works it out from the tables and is never kept.

**Written up** at content's `written_at`, one or more hours of the day: all persons, characters whose player is away
among them, and no house, sorted by the sum and then by number, the first `rows`, 32 at most, that reach `least`. The
last two write-ups are saved: number and sum. If content names a post for it, it is written only when somebody has that
post.

*Why not what is true now.* The milestone has them worked out whenever somebody reads. But then the wall is a meter for
every purse there: somebody is robbed, and a player at the other end of the town reads it in the same second. It also
gives rivals no moment at which they are passed. The milestone's page changes with this slice.

**Where one reads it.** A thing of content's shows it, as a board shows jobs. Its first page is the last write-up:
place, name, and the sum if content says `shows_sum`. The second has the *ended* by their sum. A name read there is a
name, and nobody's face: it doesn't count as heard for slice/use-and-ask. A character without a name is "a stranger"
there. A client that hasn't opened it has nothing of it.

**What persons know of it** they read at that spot and nowhere else. While they stand there `Weighing` may read
`here.standing.place`, `.before` (their place in the write-up before, 0 for none), `.behind` (how much the next above
has more) and `.ahead` (how much the next below has less). A reason that asks by `arrived` may take as `them` the
`passer`: of those who are above them now and weren't in the write-up before, the lowest. So whoever has been passed
learns it when they next come by, and by nothing else.

## In the order of a millisecond

| Slice/reasons' line | Gets |
|---|---|
| 1, a trip | also a trip that ends at a place |
| 3, a wait is over | who has lost whom they followed. Whoever looks at that millisecond has looked before |
| 4, an hour | the standings, then the posts and who takes up work, both after the daily rules have been asked for |
| after 4 | who follows looks, before slice/word-of-mouth's looks and tellings. Then the rounds, by the games' order |

For line 3 to hold, a look due on the millisecond on which somebody would give up is taken first, there. After a player
that look falls into a tick, and giving up waits for that tick, as `advance` ends on it.

## Content

All in `society.json`:

| Field | Kind |
|---|---|
| `livings`, `games`: keys | structural |
| what counts for a living, `at_least`, stake, `round_every_ms`, `plays` | tuning |
| a person's `may_take`, a reason's `take` | tuning. The row has role, spot and post itself |
| a post's fields above | tuning, but its place in the list, as posts are |
| `names` | grows at its end only |
| a stop's `follow` | structural as stops are, its fields tuning |
| `follow_every_ms`; the kinds `earned`, `lost`, `ahead`, `behind` | tuning |
| `standings`: the sum, `written_at`, `rows`, `least`, the post, `shows_sum` | tuning |

The loader also refuses, by file, key and place: a role somebody may take from whose spots no way leads to theirs, a
post's successor whose own spots aren't joined by ways, a reason that takes a role nobody with that reason may take, a
`successor_after_ms` under `free_for_ms`, a first distance not below the second, a second distance that isn't below
`near_m` and the persons' range of sight, a game whose spot no step plays at, and wages of a post without a house.

## The save, and how large

`FORMAT` rises. A person's row gets some 64 bytes: what they are bound for, since when they have their role, the aim and
the moment, the trip's end, the sum of the sitting, the name. A deed's gets 8. New are the ended (64 of 48 bytes), the
two write-ups (2 × 32 of 16), the count of names, and for each place of a person when it fell free. In all under 20 kB.

The reader refuses: two who have or are bound for one post, one bound for a post that somebody has, a role taken up
later than the rows' moment, an aim on no way or beyond its end, somebody who follows themselves, a write-up out of
order, and an ended number that somebody alive has.

## What else was weighed

| Way | Why it lost |
|---|---|
| Take up new work on the spot | a shop is left in the middle of a sale, and jobs in hand turn into thefts |
| A post is offered the moment its time is over | the candidates would be weighed at any hour, on a road or at a counter, and two posts could take from each other |
| Candidates need a word that the post is free | right in spirit. But who dies out of everybody's sight leaves no word, and the post would stay free for good |
| Somebody new for each who goes | the owner wants the work taken up, and a rest of the district grows out of who was there |
| Follow by the ordinary looks, every ten game minutes | a player is out of sight long before the next |
| Follow where the other really is, up to a distance | the follower knows every turning |
| Bodies that walk after the player off the ways | the milestone rules it out |
| A deed for each round | twenty an evening for each player, and memories full of nothing else |
| The stake in the middle, handed out at the end | one more holder, for goods that a restart could leave there |
| The standings as they are now | see above |

## Tests, and what would disprove it

`mork.test.society` gets two livings, one who may change to either, one who may not, four posts in a house and out of
one, a successor for two of them, a follower, a game with a spot, and a board for the standings.

| Test | Disproved by |
|---|---|
| **The pair:** a scripted player sells where the one who may change sees it, and in the other run behind a wall from them. A trader sees both and doesn't tell. Cut and read at each moment between the decision and the first hour of the new work | in the second run any row of that person that differs from a run without the player's sale; in the first another role, spot, why or deed than the test names; a cut that changes a bit |
| The same with whoever may not change, at ten times the amount | any bit of their row but words, regards and what they come from |
| Bound with a job in hand at each stage, whose time ends before, at and after the daily hour | goods marked as taken; another job taken; the work taken up at another hour than the first without one |
| Taken up during an errand, a wait, a sitting, held on a way, and with each thing asking | an errand that goes on; a step of the old role; a reason of the old role weighed; an ask lost but for `step` |
| Each post falls free in turn, by an end with and without a body and by other work, at the daily hour, a millisecond before and after, with a cut at each | taken before `free_for_ms` or after the bound; taken by another than the largest; by anybody who went; a gap that moves up the list |
| Two posts free at once with one candidate for both; the one bound for it ends | one person bound twice; a post nobody is asked for any more |
| Nobody can: with a free row, without, with a row that hasn't rested, no name, the stacks at the exchange's line, the debts full | anything changed though nobody came; somebody new with a word, a regard, a bit or a debt of the one before; two bodies of two persons in a slot within the horizon |
| Wages over ten changes of hands, with an old holder who comes back to the house | a payment to somebody who had left for a time after they left; one missed; money that doesn't agree with the test's account |
| `end` in every state a person can be in, with all tables full | anything that names them but what may name what is gone; the book off by one |
| **Two turnings:** a player, and a person, goes one way or the other once out of sight. With a cut in each, somebody who tells an older and a newer place, and a barred piece | any bit of the follower that differs before they see the other again; giving up at another millisecond than `loses_after_ms` after the last sight |
| The other walks, stands, comes back towards them, goes round behind, leaves the ways, changes looks, goes indoors, and takes something in and out of sight | nearer than the first distance unless the other came nearer; farther than the second plus what they can walk between two looks at the other's pace, while seen; a word of what the rule of sight doesn't show from where the body stood |
| A person after a person, with a player beside them and without; two who follow each other | any bit that differs; a call that doesn't end |
| 1,000 rounds with one without the stake, one at their limit, one whose money has a mark they don't know, one who has a taken stake and knows it, ten at the table, the stacks full | a row that differs from the test's own count; a winner without the stake; a round not played; the tenth in it. Over 100,000 draws a share that is off by more than chance allows |
| An exchange that a planted fault refuses | anything changed, a sum of the sitting too |
| The sitting ends by a step, an errand, new work, an end; at 0; over a cut | two deeds for one sitting, or none; an ask without one |
| `standing` after each exchange of thirty days against a sum of the test's own | off by one, for anybody |
| Written up at its hour, over a cut, without the post's holder, with equal sums, somebody who has gone, and one at the last row | a page that changes between two write-ups; `before` or `passer` for whoever hasn't come by |
| What a client gets: a session that opens nothing; one that reads while somebody is robbed | a word of the standings; a page that changes |
| **The rival:** thirty days in which a rival earns more than the scripted player | the rival isn't above them in the end |
| Runs by ticks, by odd spans, by hours and with cuts, as in slice/reasons | any bit that differs |

**Planted faults,** each of which must turn a test red: the aim set though they weren't seen; the moment set by a word;
the nearest point taken from the player's place now; a post offered while somebody is bound for it; a row's bits kept;
the winner drawn before it is known who plays; the sum of a sitting kept over a step; `earned` written for a refused
deal; wages that go on for the old holder; a write-up at each reading.

**No heap** in a look of a follower, a round, taking up work, somebody new, and a write-up.

**Measured on the reference machine:** eight who follow eight players, all looking on one tick beside 128 hunters: the
persons' stage stays within slice/one-day's 0.5 ms at the 99th percentile, and what the light adds is written down. The
daily hour with four posts free and 64 candidates for each stays within a tick's room: 256 rules, some 0.1 ms.

## Steps

Each is one merge that builds and passes, and brings its own part of the save.

1. **earning:** livings, amounts, counts that add up. After slice/trade-and-jobs' step 4.
2. **other-work:** `may_take`, `take`, bound, `take_up`.
3. **ends-and-posts:** `end`, posts that are offered, wages, somebody new. After slice/away's rooms-and-locks, or
   without rooms if that isn't there yet.
4. **following:** trips to a place, following a person, then a player. After slice/word-of-mouth's step 5.
5. **stakes.**
6. **standings:** the sum, the write-ups, the page, what persons read of it. After slice/trade-and-jobs' step 7.
7. **rivals-measured:** thirty days with ends in turn, the measurements, the test course with one person of each sort
   for the owner, the decisions to record.

## What it asks of others

- *The milestone's page:* standings that are written up; work begun at the daily hour; `free` weighed once a day.
- *Slice/one-day:* a trip's end at a place, and the rest of a row before another person gets it.
- *Slice/reasons:* `settled` as an ask, `take` as what a reason does.
- *Slice/word-of-mouth:* an amount and a living in the deed's row, counts that add up, *by me*.
- *Slice/use-and-ask:* a name goes to a client by the page of the standings too, and somebody new has theirs by a count
  and not by the seed, so that no two there have one.
- *Slice/trade-and-jobs:* rows of the debts' table kept back for wages, and a standing debt without a next moment.
- *Slice 12:* `end` is there for those run by rules, and gets the rest.
- *mork-core-2:* the light and a walk of sight for each follower's look, shown to them before step 4 is merged.

## What could still go wrong

- *A follower who stops and goes.* Two distances and a look four times a second may still look like a machine. It shows
  in the first minute of play, and the places to turn are `keeps` and `pace`.
- *The nearest way is behind a wall.* Inside a house the nearest point can be on the street outside. The follower then
  waits there, which reads well, or walks round to a back door, which may not.
- *The district runs down.* If those there take every post, nobody is left without one, and nobody new comes. The long
  run counts how many have none. People who come though no post is free are asked for by the game and in no slice
  yet, and neither are people who leave for good by their own decision. `end` without a body is what that needs.
