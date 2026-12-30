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
one or more of: selling an item to a trader, the fee of a kind of job, being paid a kind of wage.

When a deal, the *done* ending of a job or a payment matches one, and brings `at_least` or more, a deed of the kind
content names `earned` is written in the same step: by whoever got the money, with the living and the amount. The first
living that matches counts. *Only somebody who took part in it where they stand* gets one: the seller at the counter,
the taker who hands in, the creditor who is paid to their face. What reaches a creditor through a job's taker, a firm,
or somebody who is away writes none, as nobody could have seen them get it. A deed's row gets both fields, 8 bytes.
Players and persons alike.

- **Who learns of it** is slice/word-of-mouth's: who is near a person, and who sees a player. The amount is part of what
  a witness sees.
- **`at_least`** keeps somebody who sells one by one from filling every memory near by with small deeds.
- *A count can add up.* An entry of `counts` may say `adds: 'amount'`, name a living, and be *by me* besides *by them*
  and *to me*. As whoever did it has a word of it, what somebody has earned themselves comes from their words like
  everything else. So people compare as far as they remember, and nothing is kept for it.
- A reason that asks by `saw` or `heard` can name a living. `word.amount` is new for `Weighing`, `Minding` and
  `Telling`.

## Other work

**`may_take`** is content's list for each person, up to 8 entries. An entry is a role with the spot that is their work
then, or a post, which has both. Those for somebody new are in their post's. Whoever has none never changes.

**There are two ways in, and each kind of work has one.** A role without a post is taken by a reason. A post is given by
the daily offer alone (see "Work that has fallen free"), so no reason can promise one twice or out of turn. The loader
refuses a reason that takes a role some post has.

**A reason may `take` a role.** It is weighed only if the person's list has that role, they don't have it already, and
they aren't bound for other work. If it wins they are **bound**: the row keeps the role, the spot, the post if the offer
gave one, and *the reason and the word behind it*, by its deed and its witness, as a why has it. The why is written as
for any reason. Its errand, if it has one, goes on as usual.

**Bound, they take no new job.** `take_job` fails for them like a stop whose time is over.

**`take_up(person)`** happens at the daily hour (`daily_at`), if they have no job in hand, else at the next one. A job
ends at its time at the latest, so it comes to that. A job is not given up for it: goods on the way would count as
taken. In one step:
1. If they have a post, it is free from this moment on. What asks them on its firm's account, a `due` or `late` of the
   firm's debts, is cleared. For that a row has these asks twice, for its own debts and for the firm's, each with the
   largest debt that came. So a firm's never pushes out one of their own. The firm's next keeper sees its debts by
   their names, as slice/trade-and-jobs has it. Their own debts go on asking.
2. An errand, a wait and the step's sending are dropped. What they carry they keep. A sitting is over, see "Rounds of
   stakes".
3. The row gets the role, the spot of work and since when. They get the last step without a rule whose hour has come, as
   somebody new does, and the clock's step counts as come. They set out from where they are.
4. Which reasons have won is cleared, and so is `step` among what asks. All else that asks stays, and the new role's
   reasons answer it.
5. If it is a post, `give_post` gives it to them.
6. The why is written anew from what they were bound with, as of now. So whatever came between, on the first day of the
   new work they say why they do it, with the story if they still have that word. The row names the deed until then, so
   it stays.

Numbers, goods, home, debts, words and regards are the person's and stay. So does what others know them as: somebody who
looks for the one who did this work goes to whom they knew in it, until they have seen otherwise.

`person.role_days`, the whole days since they took up what they do, is new for `Weighing`. With it content keeps
somebody from changing back and forth.

## Work that has fallen free

A post's row has who has it or since when it is free. Content gives a post:

| Field | |
|---|---|
| `free_for_ms` | how long it stays free at least, at least 1 |
| `takes` | a rule in the envelope `Taking`, whole: how likely this person is to take it. With it a reason's key, for the why |
| `successor`, `successor_after_ms` | who comes if nobody does, and since when free, not less than `free_for_ms`. Without it nobody comes |
| `wages` | up to two kinds of debt that its firm owes whoever has it |

**At the daily hour:**
1. *Each post in content's order* that has been free for `free_for_ms` and that nobody is bound for. All living persons
   run by rules are weighed whose `may_take` has it, who aren't bound, and whose own post, if they have one, stands
   *later* in the list. The largest above 0 is bound for it, of equal ones the lowest number. If there is none, and it
   has been free for `successor_after_ms`, somebody new comes.
2. *Each who is bound,* by number, takes it up if they can.

- **`Taking` reads** the person's numbers and goods, `person.role_days`, `day.*` and `chance`. It reads nothing of the
  one who had it. That a post is free needs no word: after content's days everybody there knows it, as they know what
  hangs at a board. The engine says so without anybody having told them, as with a payment that falls due and a job that
  is over (slice/trade-and-jobs).
- **It comes to an end.** Whoever leaves a post for another goes up the list, so the gap goes down it, and is filled or
  reaches the last. Whoever leaves one for a role without a post opens one gap more, and `person.role_days` in content's
  rule bounds how often.
- **The bound,** as the test writes it down: `free_for_ms`, or `successor_after_ms` where nobody there can, and then two
  days and the longest `within_ms` of any kind of job. If whoever is bound ends first, it counts anew from there.
  Nothing else can hold up somebody who is bound. Only somebody new can fail for want of a row, a name or room for
  goods.

**Wages grow by the post and not by the debt.** They are a fourth form of debt, `wage`: its row is an amount that is
owed, due at once, late as others are, and it goes when it is paid. It has no moment at which it grows. At the kind's
moment the clock goes through the *posts*: whoever has one then is owed the instalment by its firm, in a row of the two
that is there already or in a new one. If nobody has the post nothing is owed to anybody. If the debts' table is full
this instalment isn't owed, and the stats count it, as with what grows beyond a `most`. So a change of hands touches no
debt. Whoever left has what they had earned, and whoever comes back finds the row they had.

**Somebody new** is made in one step or not at all. Asked first: a free row among those for persons run by rules, rows
and amounts for their goods by the exchange's lines (slice/goods, "What is kept back"), and a name. Then they get a
number never used before, the role, the post, home and work, kind, numbers, goods and `may_take` of the post's entry,
and stand at the spot it names. The goods come in by a way of the book. They have no word, no regard and no debt, and
nobody knows them by sight. If anything is wanting nobody comes, and it is asked again the next day.

- **Their name** is the next in content's `names`, by a count that is saved. One that somebody alive, or a body, still
  has is passed over. After the last the list begins again. If all are in use nobody comes.
- **Their place** rests before another person gets it. As a row goes, its place keeps `free_from_ms`, that moment and
  content's `rests_ms`, saved. Until then it counts as no free row. The loader wants it to be at least as long as the
  actors' table holds a freed slot (`actors.rs`), in game time at content's factor, and 10 game minutes are plenty. So
  whoever is there has a body wherever a player could see one, from the first moment on, and a cut changes nothing about
  it. Slice/one-day comes out again at once because it is the same person then.
- **What is kept by place goes with the person:** their two bits in every deed, and the moment slice/use-and-ask has of
  when they last spoke up. Otherwise somebody new would never be told of what the one before them knew.
- **The save has each person's place,** as these bits go by it. Rows are still written by number. Slice/one-day's reader
  put them side by side in that order, which was the same thing as long as nobody came after somebody else had gone.

## An end, for those run by rules

The plan has ends in slice 12. Posts can't fall free without one, so this slice builds the function for persons run by
rules, `end(person, body)`, with the milestone's table as far as its tables exist by then. In this order:
1. Their sum for the standings is worked out, and a row of the *ended* is written: number, name, role, when, how, sum.
   64 rows, and the oldest goes.
2. *Jobs that end:* those about them, those they gave, those about a debt of theirs, and those they had taken and
   fetched, by `end_job`, each once, by number.
3. *Jobs that hang again:* what is left of those they had taken. `rehang(job)` clears the taker and writes a new
   `hangs_ms` from now. Fee and outlay stay with the job, and nothing is settled.
4. *Debts* both ways. A rent that *they* paid goes by slice/away's function that gives up a claim, which takes the claim
   with it. One paid *to them* ends, and the claim stays with whoever has it, locked as it was and without a rent. Then
   their other claims, so those rooms are free and open.
5. *What is theirs is nobody's:* the owner of a thing is cleared, and a spot that content gives them has no owner once
   they are gone. Marks that name them go, and those goods are the holder's own.
6. Their post is free, and what they were bound for is open again.
7. Words, and regards both ways. Whoever follows or looks for them has a stop that fails.
8. Goods stay on the body, or go by the way `gone`, and the row with them.

After it one check, in tests, goes over every table for the number, but for the pointers that may name what is gone.

Only tests and the operator call it here. Slice 12 adds players' characters, what a body does, and health. Works come
with slice/making, which adds them itself and doesn't wait for slice 12; pacts come with slice 14.

## Following

A stop's `follow`, for `them` (slice/word-of-mouth, "Finding somebody"):

| Field | |
|---|---|
| `keeps` | two distances. Nearer than the first they stand, farther than the second they go on |
| `pace` | theirs while they follow, if it isn't their usual one |
| `loses_after_ms` | how long after they last saw the other they give up |
| `until_seen` | kinds of deeds. Seeing the other do one ends the stop, and it is done |
| the stop's time | as at any stop |

**It begins with seeing them.** The first look is taken as the stop begins, and if they don't see the other then, it
fails. After a player that look comes at the end of the tick in which the stop began, as all looks at players do
(below). Until then they stand, have no aim, and nothing of the stop is decided. So a `meet` goes before it, which finds
them. The row keeps the **aim** and **when they last saw them**, and both come from a look and never from a word. The
aim is a *place*: a way and how far along it, or a spot.

**Every `follow_every_ms`,** content's, spread by number like the talking, they look:

| Whom they follow | Seen when | The place it gives |
|---|---|---|
| a person | they are no further off along the ways than `near_m`, by slice/word-of-mouth's *near*, `indoors` too | where that one's row has them |
| a player | the mobs' rule of sight holds, from the follower's body | the point of the ways nearest to the player, in a straight line, and of equal ones the first |

Each time they see the other *and know them by sight as they look now,* the place is the new aim and the moment is now.
That is one function, and the ordinary looks of slice/word-of-mouth call it too, and so does seeing a deed whose word
has the other's name. A deed by somebody they don't recognize changes nothing and ends no stop, whoever it was.

- *Seen:* if they are farther than the second distance, or are going already, they go towards the aim up to the first
  distance before it. Nearer than that they stand. They never step back. To a player the distance is the shorter of the
  straight line and the ways, so that somebody on the other side of a hedge isn't walked around to.
- *Not seen:* the aim stays, and they go all the way to it. There they stand and look on.
- *Told of a newer place,* at a spot: that spot is where they go now, if its time is later than when they last saw them.
  The moment stays as it was.
- **They give up** `loses_after_ms` after the moment. On that millisecond they look once more, and if they don't see
  them the stop fails with content's deed `lost`, and `next` or `end` holds.

So nothing they do rests on where the other is while they don't see them. Whoever turns off out of sight is followed to
the place where they were seen last, whichever way they took. Whoever leaves the ways is lost as soon as they are out of
sight, as the nearest point of the ways is as far as anybody goes.

**When it happens.** *After a person,* looks and giving up are events of `advance` like all others, at their own
millisecond. So any division of the time gives the same rows. *After a player* neither is an event of `advance`. A
player stands somewhere only once in a tick. So it is done between two calls, where slice/word-of-mouth has the sight of
players: `advance` has gone to the tick's end, the bodies stand there, and for each follower, by number, whose first
look, look or giving up fell into this tick, there is one look and what follows from it, as of the tick's end. So a
player is lost at the end of the tick in which the millisecond falls. The next call begins with that. All that happened
inside the tick, an arrival or an hour, came before it. So the same ticks with the same player give the same rows, with
a cut between any two. Another length of ticks is another game for a player's eyes as for their feet, and nothing is
claimed about it. A run without a world has no players to follow.

**A trip to a place** is a trip as slice/one-day has it, with one field more: the point of its last way at which it
ends. At a spot that is the way's end. From a point on a way there are up to three beginnings: by either end, and, if
the place is on the same way, along the stretch between. The shortest whole trip counts, and among equals the stretch,
then the first end. A trip of no length has arrived, once. A barred piece holds them as it does everybody, and giving up
the trip fails the stop.

**Which way they face.** Going, along the way. Standing in a `follow`, towards the aim. When they stand on the aim, as
they came there, which the row has as the trip's direction. So they see somebody who stands before them, and lose one
who walks round behind them.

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
   who carry the stake of their own, as far as they know, in one row or in several. By number, the first nine. With
   fewer than two there is no round.
2. *Who wins* is drawn among these, from the world's secret seed, the game and the moment.
3. *One exchange:* each of the others gives them the stake, eight legs at most. If it is refused nobody has played, and
   the stats count it.

*Why it goes through* with the stacks' table full and everybody at their limit: the winner has money already, so there
is no new pair of holder and item, and rows for marks give way by themselves. And money neither takes room nor gives
any: the loader wants its size and its `adds_room` to be 0, and only the first was asked for until now. So a refusal
would be a fault.

**What it did to them.** The row keeps their sum for the sitting, plus or minus. `Staking` reads it as `person.staked`,
with numbers, goods, the day and `chance`, so somebody can stop. *The sitting is over* when they take up another step,
an errand begins or they change their work. If the sum isn't 0, and they haven't ended, a deed is written, `ahead` or
`behind` as content names them, with the amount, by them, seen like any deed at that spot. A new ask, `settled`, comes
with it. Then the sum is 0. So an evening is one deed for each, and not one for each round.

Players don't play in this slice. They can stand by and see who gets up with less.

## The standings

**The sum** is content's: for each item what one is worth in it, for each kind of debt how many hundredths of what is
owed *to* them and *by* them count, and whether a firm's sum counts for whoever has its post. Whole numbers of 64 bits,
in hundredths. Counted are the goods a person carries and those in holders that are theirs, whatever the mark, but for
entrusted ones. What somebody has entrusted or set aside for a job counts for nobody until the job ends.
`standing(person)` works it out from the tables and is never kept.

**Written up** at content's `written_at`, one or more hours of the day: all who are alive, characters whose player is
away among them, and no firm, sorted by the sum and then by number, the first `rows`, 32 at most, that reach `least`.
With them, in the same step, the first `rows` of the *ended* by theirs. If content names a post for it, it is written
only when somebody has that post. The whole write-up is saved, with each one's place, number, name as it was then, and
sum. Of the one before it the numbers are. So nothing on it changes until the next one: not by a death, nor by somebody
who gives their name.

*Why not what is true now.* If they were worked out whenever somebody reads, the wall would be a meter for every purse
there: somebody is robbed, and a player at the other end of the town reads it in the same second. It would also give
rivals no moment at which they are passed. The milestone's page has it the same way.

**Where one reads it.** A thing of content's shows it, as a board shows jobs. Its pages are the last write-up, 16 rows
each, so that they fit slice/use-and-ask's bound with the longest names: first who is alive, then the *ended*. A row is
place, name, and the sum if content says `shows_sum`. A name read there is a name, and nobody's face: it doesn't count
as heard for slice/use-and-ask. A character without a name is "a stranger" there. A client that hasn't opened it has
nothing of it.

**What persons know of it** they read at that spot and nowhere else. While they stand there `Weighing` may read
`here.standing.place`, `.before` (their place in the write-up before), each 0 for whoever isn't on it, and only with
`shows_sum` also `.behind` (how much the next above has more) and `.ahead` (how much the next below has less). The
loader refuses a rule that reads these two without it, so nobody gets more from the page than a player does. A reason
that asks by `arrived` may take as `them` the `passer`: of those who are above them now and weren't above them in the
write-up before, the lowest *whom they know by sight and whose name stands there once*. Whoever knows somebody by sight
is taken to know what they are called. Without such a one, or if they weren't on both write-ups themselves, `them` is
nobody. So whoever has been passed learns it when they next come by, and by nothing else.

## In the order of a millisecond

| Slice/reasons' line | Gets |
|---|---|
| 1, a trip | also a trip that ends at a place |
| 4, an hour | in this order: what falls due, with wages for whoever has the post at that moment; the standings; the hours of the day and the daily rules; the posts; who takes up work |
| after 4 | who follows a person looks, then gives up, before slice/word-of-mouth's looks and tellings. Then the rounds, by the games' order |

So on the day of a change the old holder has the wage of that hour, and the standings are those of before it. Following
a player comes between two calls, after all of this.

## Content

All in `society.json`:

| Field | Kind |
|---|---|
| `livings`, `games`: keys | structural |
| what counts for a living, `at_least`, stake, `round_every_ms`, `plays` | tuning |
| a person's `may_take`, a reason's `take` | tuning. The row has role, spot, post and reason itself |
| a post's fields above | tuning, but its place in the list, as posts are |
| `names` | grows at its end only |
| a stop's `follow` | structural as stops are, its fields tuning |
| `follow_every_ms`, `rests_ms`; the kinds `earned`, `lost`, `ahead`, `behind` | tuning |
| `standings`: the sum, `written_at`, `rows`, `least`, the post, `shows_sum` | tuning |

The loader also refuses, by file, key and place: a role somebody may take from whose spots no way leads to theirs, a
post's successor whose own spots aren't joined by ways, a reason that takes a role nobody with that reason may take or
that a post has, money with `adds_room`, a kind of wage that isn't of that form, a `successor_after_ms` under
`free_for_ms`, a `rests_ms` under the actors' hold, a first distance not below the second, a second distance that isn't
below `near_m` and the persons' range of sight, a game whose spot no step plays at, and wages of a post without a firm.

## The save, and how large

`FORMAT` rises. A person's row gets some 80 bytes: their place, what they are bound for with its reason and deed, since
when they have their role, the aim and the moment, the trip's end, the sum of the sitting, the name. A deed's gets 8.
New are the ended (64 of 144 bytes with the name), the write-up (64 of 120) and the numbers of the one before, the count
of names, and when each place is free. In all some 30 kB.

The reader refuses: two persons in one place, two who have or are bound for one post, one bound for a post that somebody
has, a role taken up later than the rows' moment, an aim on no way or beyond its end, somebody who follows themselves, a
write-up out of order, and an ended number that somebody alive has.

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

`mork.test.society` gets two livings, one who may change to either, one who may not, four posts in a firm and out of
one, a successor for two of them, a follower, a game with a spot, and a board for the standings.

| Test | Disproved by |
|---|---|
| **The pair:** a scripted player sells where the one who may change sees it, and in the other run behind a wall from them. A trader sees both and doesn't tell. Cut and read at each moment between the decision and the first hour of the new work | in the second run any row of that person that differs from a run without the player's sale; in the first another role, spot, why or deed than the test names, on the first day of the new work too with another reason won in between; a cut that changes a bit |
| Earning by each living: a deal, a job handed in, a wage paid to one's face, a debt paid through a taker, to a firm and to somebody away | no deed for the first three, or with another amount; one for the others |
| The same as the pair with whoever may not change, at ten times the amount | any bit of their row but words, regards and what they come from |
| A keeper bound for other work with a debt of the firm's, the larger, and one of their own both asking | a reason of the new role won for the firm's; their own forgotten |
| Bound with a job in hand at each stage, whose time ends before, at and after the daily hour | goods marked as taken; another job taken; the work taken up at another hour than the first without one |
| Taken up during an errand, a wait, a sitting, held on a way, and with each thing asking | an errand that goes on; a step of the old role; a reason of the old role weighed; an ask lost but for `step` |
| Each post falls free in turn, by an end with and without a body and by other work, at the daily hour, a millisecond before and after, with a cut at each | taken before `free_for_ms` or after the bound; taken by another than the largest; by anybody who went; a gap that moves up the list |
| Two posts free at once with one candidate for both; the one bound for it ends | one person bound twice; a post nobody is asked for any more |
| Nobody can: with a free row, without, no name, the stacks at the exchange's line. A row freed at that very millisecond, one whose rest ends then, a player beside it who does something at once, the lowest number replaced, each with a cut and without | anything changed though nobody came; somebody new with a word, a regard, a bit, a debt or a silence of the one before; anybody else's bits changed by the cut; two persons in one slot within its hold; somebody there without a body, or a deed with other witnesses after a cut |
| Wages over ten changes of hands, unpaid and paid, a change on the very millisecond they fall due, three weeks without a holder, an old holder who comes back, the debts' table full | an instalment for another than who had the post as it came; one for the empty weeks; one missed or double against the test's account; a post that isn't taken within the bound |
| `end` in every state a person can be in, with all tables full: with things and a spot of theirs, a rent from either side, a job about a debt of theirs, one about them that they had themselves taken, one taken a millisecond before its hanging time was over | the check over every table finds the number; a claim whose rent is gone though both sides are there, or a tenant's claim gone with whoever let the room; a fee settled twice or for a job that hangs; a job that hangs and is over at once; the book off by one |
| **Two turnings:** a player, and a person, goes one way or the other once out of sight. With a cut in each, somebody who tells an older and a newer place, and a barred piece | any bit of the follower that differs before they see the other again; giving up at another millisecond than `loses_after_ms` after the last sight, and after a player at the end of another tick than the one it falls in |
| The other walks, stands, comes back towards them, goes round behind, leaves the ways, changes looks, goes indoors, and takes something in and out of sight and with another look on. At the follower's pace, slower and faster. A few metres ahead on one long way | nearer than the first distance unless the other came nearer; once they have come within the second distance, and as long as they see one no faster than themselves who goes on ahead, farther than it and what is walked between two looks; from farther off, or after a faster one, a look at which they are seen farther than the second distance and that isn't followed by going towards them; giving up on one who is seen; a walk round by the way's end; a stop ended by a deed they didn't recognize; a word of what the rule of sight doesn't show from where the body stood |
| A follow begun without seeing them; one seen by an ordinary look a millisecond before giving up; a look, an arrival, an hour and giving up within one tick, after a player | one that begins; one that gives up; another order than the page's |
| A person after a person, with a player beside them and without; two who follow each other | any bit that differs; a call that doesn't end |
| 1,000 rounds with one without the stake, one at their limit, one whose money has a mark they don't know, one whose stake is spread over three marks, one who has a taken stake and knows it, and ten more who can all play, the stacks full | a row that differs from the test's own count; a winner without the stake; a round not played; another nine in it than the first by number. Over 100,000 draws a share that is off by more than chance allows |
| An exchange that a planted fault refuses | anything changed, a sum of the sitting too |
| The sitting ends by a step, an errand, new work; at 0; by an end; over a cut | other than one deed and one ask for each of the first three; any for the last two |
| `standing` after each exchange of thirty days against a sum of the test's own | off by one, for anybody |
| Written up at its hour, over a cut, without the post's holder, with equal sums, a body that is being robbed, somebody at the last row and one below it, somebody who gives their name, dies, or is the 65th to die, right after | a page that changes between two write-ups, by whoever dies too; one who was dead as it was written among the living; `passer` or `before` for whoever hasn't come by or wasn't on it |
| Passed by a stranger, by one of two with one name, by somebody known who stood below them on the page before, by one who wasn't on it; in two runs that differ in the hidden sums only | `them` for the first two; anybody but that one for the others; anything of a person's that differs between the two runs |
| What a client gets: a session that opens nothing; one that reads while somebody is robbed | a word of the standings; a page that changes |
| **The rival:** thirty days in which a rival earns more than the scripted player | the rival isn't above them in the end |
| Runs by ticks, by odd spans, by hours and with cuts, as in slice/reasons | any bit that differs |

**Planted faults,** each of which must turn a test red: the aim set though they weren't seen; the moment set by a word;
the nearest point taken from the player's place now; a post offered while somebody is bound for it; a row's bits kept;
the winner drawn before it is known who plays; a post given by a reason; the sum of a sitting kept over a step; `earned`
written for a refused deal; wages reckoned after the change of hands; a write-up at each reading; the ended page read
live; a fee that writes no `earned`; persons put side by side at the load; the moment of the last sight begun by a word;
`.behind` filled in though the page has no sums; `passer` only from those who are new on the page; a place given again
without its rest.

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
- *Slice/one-day:* a trip's end at a place, each person's place in the save, and a place that rests before another
  person gets it.
- *Slice/reasons:* `settled` as an ask, `take` as what a reason does, and one more deed that a person's row can name.
- *Slice/goods:* money has no `adds_room`.
- *Slice/word-of-mouth:* an amount and a living in the deed's row, counts that add up, *by me*, and its looks move a
  follower's aim.
- *Slice/use-and-ask:* a name goes to a client by the page of the standings too, and somebody new has theirs by a count
  and not by the seed, so that no two there have one. Pages of 16 rows.
- *Slice/trade-and-jobs:* `due` and `late` kept apart for a keeper's own debts and the firm's, the form `wage` in place
  of a standing debt for wages, `rehang`, and the deed of earning in a deal, a payment and the ending *done*.
- *Slice/away:* its function that gives up a claim, called when whoever pays the rent ends. When whoever gets it ends,
  only the rent goes.
- *Slice 12:* `end` is there for those run by rules, and gets the rest.
- *mork-core-2:* the light and a walk of sight for each follower's look, shown to them before step 4 is merged. They
  want a bound for these looks in one tick, of their own and beside the mobs' share. Who is beyond it looks on the next
  tick, by number.

## What could still go wrong

- *A follower who stops and goes.* Two distances and a look four times a second may still look like a machine. It shows
  in the first minute of play, and the places to turn are `keeps` and `pace`.
- *The nearest way is behind a wall.* Inside a house the nearest point can be on the street outside. The follower then
  waits there, which reads well, or walks round to a back door, which may not.
- *The district runs down.* If those there take every post, nobody is left without one, and nobody new comes. The long
  run counts how many have none. People who come though no post is free are asked for by the game and in no slice
  yet, and neither are people who leave for good by their own decision. `end` without a body is what that needs.
