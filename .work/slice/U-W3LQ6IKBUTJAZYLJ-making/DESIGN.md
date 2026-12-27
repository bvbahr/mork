# Design: making

Goods are turned into others by hand, at a bench, for a time. The milestone's DESIGN.md has the shape ("A work"). This
page rests on slice/goods (exchange, settlement, book), slice/word-of-mouth (marks, takings), slice/use-and-ask (opening
a thing, looks), slice/reasons (the one clock, errands), slice/away (what is left alone) and slice/rivals (`end`). None
is built, and nothing here was run. Every figure is reckoned.

## The shape in short

1. **A bench is a thing,** and has one work at a time or none.
2. **A work is a holder with a clock.** What goes in lies in it until the end, so nothing is used up before something is
   made.
3. **Its time runs by itself, or only while somebody is at it.** Content says which.
4. **What was made comes into the world as it is taken out,** in one exchange. A refusal leaves everything as it was.
5. **Whose it is follows whose the bench is,** and only at a bench of nobody's is it the maker's.
6. **For persons it is three more things to do at a stop.** No new kind of day.

## Benches and recipes

A kind of thing may have `makes`, up to 8 recipes. Such a thing is a **bench**. Content places it as any thing, and it
stands at a spot, `at`, from which it is in reach. Persons go to that spot. At most one bench stands at a spot.

| A recipe | |
|---|---|
| `takes` | up to three items with amounts, or none |
| `tool` | one item, or none. One of it has to lie in the bench, and isn't used up |
| `gives` | one to eight items with amounts |
| `takes_ms` | game time, at least 1 |
| `by_hand` | the time runs only while somebody is at it. Else it runs by itself |
| `deed` | a kind of deed, or none, written as a work is begun and as it is emptied, by whoever does it |

- **A better bench is a tool.** It is a good, large and dear, that is carried there and put in like any other. The
  recipe that gives more asks for it. So nobody has to make a thing or take one away, which no slice does, and it can be
  carried off again by its owner or by somebody else.
- **A recipe that takes nothing** is digging, or cutting wood. Its time is what it costs.
- What is known by whom isn't asked: a bench shows all it can do to whoever may open it.

## A work

`works` has a row for each bench with a work: the bench, the recipe, the maker, who is at it, how much time is left, and
since when it runs if it does. `Holder` gets the variant `Work`, by the bench's number, last in the order. It has no
limit for room, and no exchange takes from it.

**`begin(who, bench, recipe)`** is one exchange and the row, or nothing:
1. The bench has no work.
2. What it takes comes from *whoever begins*, from what they carry. The legs are own goods first and then, for a player
   or if the stop says so, those they know to be taken. What is entrusted for a job is never used. A mark goes in with
   its goods.
3. The tool comes from the bench's own goods, one of it. If there are some with marks, an own one first and else the
   first in the table's order.

That is seven legs at most. The tool lies in the work while it lasts, so one tool doesn't serve two benches. It has only
been moved within the bench, so that alone is never a taking and writes no deed, and its mark stays.

**Its time.** Whoever is *at it* is one person or character. For a work by hand it runs from when somebody is until
nobody is, and `left_ms` goes down by what lay between. Another can go on with it. Of two the first is at it, and the
other can't be. A work that runs by itself has nobody at it.

**It is done** on the millisecond on which nothing is left. Whoever was at it is so no longer. A work that is done
stands there until it is emptied, for as long as it takes.

**`empty(who, bench)`** needs one that is done. First an exchange: all that the recipe gives, by the way `made`, to
whoever empties it. It is refused as any exchange is: no room, the stacks' table full, more than the world may have of
an item. Then nothing has changed and the work waits. If it is taken, three things follow in the same step and can't
fail: the tool goes back into the bench by a settlement with the mark it had, whatever else the work holds goes out by
the way `used_up`, and the row goes. So neither a refusal nor a cut finds both what went in and what came out, or
neither.

**`break_off(who, bench)`** needs one that isn't done. All that went in is handed to the bench by a settlement, whether
there is room in it or not, and the row goes. There it lies as any goods in a bench. The time is lost.

Emptying takes all or nothing. What a recipe gives has to fit somebody who carries nothing, and the loader asks that.
Whoever has too much on them puts some of it down, in the bench too.

## Whose it is

- **At a bench with an owner** the work is the owner's, whoever begins it. That is what slice/word-of-mouth says of
  goods in a holder of theirs. So a shop's keeper bakes for the shop, a hand at the shop's bench too, and a stranger who
  works there works for the shop. What a stranger puts in is the owner's from then on.
- **At a bench of nobody's** it is the maker's as long as they live, and then nobody's.
- *A bench in a room that is let* has no owner in content, as with all things there. Its safety is the room's.

**Who may** begin, be at it, empty and break off is asked by one function: whoever may open the bench, unless it is left
alone (slice/away). So all four can be done by somebody whose work it isn't:

| Done by somebody neither its owner nor of a role it is open to | What comes of it |
|---|---|
| emptying it | what comes out is *taken* from whose it is, and the deed `taking` is written |
| breaking it off | the same with what went in, as it is handed to the bench |
| being at it | nothing. It helps |
| beginning one | the tool is used, and the work is the owner's |

At a bench of nobody's "its owner" is the maker, and nobody else has a role there. *If the work is nobody's* the goods
are the own ones of whoever empties it, and no deed `taking` is written.

**What is made has no past.** A sack that was stolen makes loaves with the mark own. Whoever saw the theft still has
their word of it, and the goods no longer tell. That is so by content's own time, as a recipe takes some. A game that
wants to know loaves by their grain has no way to say it here.

## A player

**A bench opens as a thing does,** with its goods and the player's own, and one page more: what is in work, and what can
be made.

| | A row |
|---|---|
| the work, if there is one | the recipe, what it will give, how much time is left, and which of three: runs, stands still, done. Whether it is the player's own |
| each recipe | what it takes, the tool, what it gives, how long, whether by hand |

Whose it is otherwise isn't said. A player's own is one they began at a bench of nobody's, or whose bench is theirs.

`Do` gets `begin` a recipe, `work`, `empty` and `break_off`. Each says which recipe was shown, and gets `changed` if the
bench no longer has what was shown. After the four checks these reasons are told: goods missing, tool missing, somebody
is at it, no room, and `not_now` for what is the world's and not the player's (table or amount full, which the stats
count by reason).

**By hand, and not in a menu.** After `work` the screen closes and the character is at it. Their hand is empty then, for
others to see too. It ends when the bench is out of reach or out of sight, by the same two checks as for an opening,
asked each tick, and when they use their hand: a strike, a build, another slot chosen. Looking round and talking don't
end it. It begins again only by `work`. The client is told once how much is left and that it runs, and once that it
doesn't any more. Between the two it counts by itself. Nothing is sent for each second.

A player's start and end lie at a tick's end, as all they do. A work that is done within the tick is done, and leaving
on that tick comes after it.

**Leaving the game** ends being at it, on the tick of the departure and before the row is written. After a crash the
reader does the same for all characters, at the moment of the save. A work that runs by itself goes on, as the one clock
does.

## A person

| Do at a stop | Done when |
|---|---|
| `begin` a recipe | the work has begun |
| `work` | the work at this bench is done |
| `empty` | they have what was made |

- They try as at any stop: as they arrive, and whenever the goods or the work at this bench change. The stop's time
  bounds each. `begin` waits so for a free bench and `empty` for one that is done. Of several the lowest number is next.
- With the stop `work` they are at it while they stand there. If somebody else is, or there is nothing begun, they wait.
  If the stop's time is over, a heavier reason wins or the work is done, they are so no longer. If it runs by itself,
  `work` is waiting beside it.
- `begin` and `empty` go by what they know, as `fetch` does: own goods, and taken ones only if the stop says so. They
  begin and empty at a bench of somebody else only if the stop says `theirs_too`. So nobody run by rules robs a stove by
  mistake.
- *A day of work* is an errand of a step: fetch, begin, work, empty, bring. Whoever makes three a day has a recipe that
  gives three. There is no going round in circles within an errand.
- **What rules may read** at that spot: `here.work`, 0 none, 1 stands still, 2 runs, 3 done, and `here.work_minutes`,
  what is left, rounded up. For `Weighing`, `There` and `Willing`.

## In the order of a millisecond

| Slice/reasons' line | Gets |
|---|---|
| before 1, after the allowances | works that are done, by the bench's number |

So a work is done before anybody goes away from it on that millisecond, and whoever waits for it tries on the same one.
A stop whose time is over on it still succeeds. Being at it begins and ends with the stop's own event, in its line. The
next work to be done is kept beside the rows, unsaved, and worked out when one changes.

Any division of the time gives the same rows, but for what players do. `left_ms` is written only when somebody is at it
or no longer, or it is done, and never by a cut: the row keeps since when it runs.

## Its look

The kind says which of the thing's looks a bench has with no work, with one, and with one that is done. Two of them may
be one, and block ids are few: slice/use-and-ask counts two for a workbench. The look changes in the step that changes
the work. Whether it runs or stands still isn't in the look. `leaves` can't name a bench, and a bench has no `known_as`.

So from outside one sees at most that something is on, as slice/use-and-ask says of all looks. What it is only shows to
whoever opens it.

## An end

`end` clears a person as maker, and as whoever is at it. Benches with an owner go by slice/rivals' step for what is
theirs: the owner is cleared. A work without maker and owner is nobody's, and it runs on or waits. Whoever comes can
empty it, break it off or go on with it, and the bench can be used again. Persons run by rules do so with a stop that
says so.

A house doesn't end, so a work of a house's stays its own over every keeper.

## Content

All in `society.json`:

| Field | Kind |
|---|---|
| a kind's `makes`, the recipes' keys, a bench's `at` | structural |
| a recipe's `takes`, `tool`, `gives`, `takes_ms`, `by_hand`, `deed`; a kind's looks for its work | tuning |
| the stops `begin`, `work`, `empty` | structural as stops are |
| the ways `made` and `used_up` | jobs of ways, as `newcomer` is |

*Tuning and a work in the save.* What went in lies in the row's holder and stays what it is. `left_ms` stays. What it
gives is what the recipe gives when it is emptied. If `by_hand` has changed, nobody is at it as the save loads, and one
that runs by itself now runs from that moment. If a recipe's tool has changed, whatever lies in the work and is the tool
*it began with* goes back: so the row keeps that item.

The loader refuses, by file, key and place: a recipe that gives nothing, or an item twice; one item as `takes` and
`tool`; what a recipe takes or gives that doesn't fit `person_room` with nothing else in it; a tool that doesn't fit the
kind's `room`; a kind with `makes` and no `room`; a bench without `at`, two at one spot, one whose spot isn't within a
person's reach and sight of it; a stop with a recipe its bench hasn't; a bench in `leaves`, or with `known_as`; a recipe
that takes money or gives it.

*Money can't be made,* so whatever a recipe does, money comes in only by content's own ways, where the design of a
game's economy looks for it.

## The save, and how large

`FORMAT` rises. A work's row is 48 bytes, one for each thing at most: 128 rows, 6 kB. Its stacks are ordinary rows. Each
counts against the exchange's line as it is begun, up to seven of them.

The reader refuses: a work at a thing that is no bench or whose kind hasn't the recipe, goods in a work that has no row,
a maker or somebody at it who isn't there, somebody at two works, somebody run by rules at one without standing at its
spot in the stop `work`, more time left than there ever was, one that runs with nothing left, and one that runs by hand
with nobody at it. It doesn't compare what lies in a work with its recipe, as that is tuning.

`standing` of slice/rivals counts what lies in a person's works as in any holder of theirs.

## What it costs

| | Reckoned |
|---|---|
| `begin`: seven legs | slice/goods' dearest exchange, 14 to 58 µs |
| `empty`: an exchange of eight legs and up to eight settlements | under 150 µs. Some 40 a game day |
| A step of the clock with 128 works | one comparison |
| Eight players at it: two checks each | 2 µs a tick |

No heap in any of it.

## What else was weighed

| Way | Why it lost |
|---|---|
| What it takes is used up as it begins | a work broken off, or a bench whose maker ends, has to make goods again out of nothing, or loses them |
| What it gives comes into the bench when the time is over | nobody is there to be refused, so with the table full it would be lost, or tried again on every tick |
| What it takes comes from the bench | two steps for a player instead of one. And in a shop's bench everything is the shop's, so whose was it? |
| A better bench is another thing | somebody has to make a thing, and take away the old one, with its work, goods and look |
| Several works at one bench | each needs a name to a player. Two benches do the same |
| How many at it make it faster | a rule for how much, and shares that change at every coming and going. It can come |
| A number for skill | nobody has asked. Rules can read `numbers`, and a recipe can't |
| A player holds a key down for the whole time | half an hour with a finger on a key |
| The marks of what went in, on what comes out | one row for each of them, and a loaf that is a third stolen |
| A bound on how many a day | time is the bound. A trader's allowance bounds what is bought |

## Tests, and what would disprove it

`mork.test.society` gets a bench of nobody's, one of a house's and one in a room, a recipe by hand, one that runs by
itself, one with a tool, one that takes nothing, and a person whose step is a day of work.

| Test | Disproved by |
|---|---|
| Every work met by a leaving, a crash with the last cut, a cut and an end, each a millisecond after its beginning, in the middle, a millisecond before it is done, on that one, and after | a good that is there twice or not at all by the test's own account; time left that differs from the run without it by more than the time nobody was at it |
| Broken off at the same five moments | what went in isn't in the bench, with its marks; taken once it is done |
| Emptied with the stacks' table full, by somebody at their limit, with the world's amount at its line; then room is made | anything changed by the refusal, the look or a mark too; not emptied after it |
| Its maker ends, at a bench of nobody's and of a house's. Then somebody else empties it, breaks it off, goes on with it, and begins a new one | a mark or a deed `taking` at the first, none at the house's; a bench that stays taken |
| Each of the four acts by the maker, the owner, somebody of a role, a stranger, seen and unseen, with stolen goods in it they know of and don't | another mark, deed or witness than the page's table; a tool that has another mark than before |
| A tool: one for two benches; carried off between two works; while one runs; broken off; the recipe has another in new content | two works with it; a tool used up, or missing |
| Two at one work, a person and a player, two persons, one goes and the other goes on; at one that runs by itself | time that runs double, or not; another than the first at it |
| A player at it walks out of reach, behind a door, strikes, builds, changes the slot, looks round, talks, opens a chest beside it, and the bench is closed to them | it runs on after the first five and the last; it ends by the others |
| What is sent to a player at it over ten minutes | a message between the first and the last |
| In a room left alone: each of the four by a stranger, by a rule and by a request | anything but `nothing`; a work that runs by itself and stops there |
| The two runs that differ in what the player can't know: whose the work is, stolen goods in it | a byte that differs |
| Done, a stop's time over, an hour, a heavier reason and somebody waiting, all on one millisecond | another order than the page's |
| A person's day of work for thirty days, alone, with a second one for the same bench, with the grain missing on one day | other goods in the book than recipes times works; somebody at two benches; a day that stands still |
| Runs by ticks, by odd spans, by hours and with cuts | any bit that differs |
| **A scripted player** buys what a recipe takes, makes, and sells, on the real server, with a rejoin and a restart on the way | less than the set sum in the set time, or money that no way accounts for |

**Planted faults,** each of which must turn a test red: what went in goes out before the exchange is asked; the time
counted from the beginning and not from when somebody is at it; `left_ms` written by a cut; a maker kept after their
end; emptying that asks nobody whether it is left alone; a tool among what is used up; a stranger's emptying without its
deed; one that is done and can be broken off.

**No heap** in all four acts and a work that gets done.

**Shown to the owner:** the test course with the three benches. What they judge is whether being at it feels like work
and not like waiting, and whether one sees from the bench how far it is.

## Steps

Each is one merge that builds and passes, and brings its own part of the save.

1. **works:** benches, recipes, the four functions, the clock, the ends. Called by tests and at a desk. After
   slice/rivals' step 3, or without ends if that isn't there yet.
2. **persons-at-work:** the three stops, what rules read, a day of work.
3. **players-at-work:** the page, the four acts, being at it. After slice/use-and-ask's step 3 and slice/away's
   rooms-and-locks.
4. **looks-and-measures:** the looks, the scripted player, thirty days, the owner's course.

## What it asks of others

- *The milestone's page:* a work is at a bench, which is a thing, and broken off it is handed to the bench. Whoever is
  at it lets it run, and not only whose it is. What it is at a bench with an owner is the owner's.
- *Slice/goods:* the holder `Work`, a settlement of one item's rows, the jobs `made` and `used_up` for ways.
- *Slice/reasons:* three things to do at a stop, and that a change of a work makes whoever waits there ready.
- *Slice/use-and-ask:* a page and four acts, an empty hand while at it, and `not_now`.
- *Slice/away:* `left_alone` is asked for the four acts, and a departure ends being at it.
- *Slice/rivals:* `end` clears maker and who is at it, `standing` counts works.
- *Slice 12:* whether a blow ends being at it.
- *Slice 13:* a work whose outcome is a thing that runs again, and not goods. The row has room for it, and that slice
  writes it.
- *mork-looks-2:* how somebody looks who is at a bench. Until there is something they stand there with empty hands.

## What could still go wrong

- *Standing at a bench is dull.* Half an hour at one is what the private rules have for the longest. The owner plays it
  on the test course, with several lengths, before any is set. Shorter times and several works are content's to choose.
- *Somebody lets the character stand there and goes for a coffee.* It costs them the time, their hunger and the risk. If
  that is too cheap, content makes the recipes shorter and dearer.
- *A shop's stolen grain is clean after an hour.* Told above. If play shows that it matters, a mark can go along where
  all that went in has the same one.
