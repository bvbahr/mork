# Design: use-and-ask

A player points at somebody or something, sees what there is to see, and hears why. The milestone's DESIGN.md has the
shapes ("What a client is told", "What people know", "Nothing twice"). This page rests on slice/reasons
(U-PDWJPV73BZYDA6W5) for the why, on slice/word-of-mouth (U-CV3EBJ4RGD67UOMG) for words and marks, and on slice/goods
(U-C5XC7PZUHGLMREWF). None of them is built, and nothing here was run. Every figure is reckoned.

## The shape in short

1. **One thing is open at a time, and the server says what.** A client asks to open what it points at. Until the server
   grants it, the client has nothing about it, and it hears no more once it is shut.
2. **What is open is state, and what was asked has an answer.** The view goes out again when what the player may see of
   it changes, and only the newest counts. Each thing asked gets one answer of its own, which nothing replaces.
3. **What somebody says is made into words on the server.** The client gets finished text. So it can't tell a second
   text from a first, and content's lines for what hasn't happened stay where they are.
4. **Asking changes nobody.** An answer comes from the person's own why and words, by the rules others are told by, and
   leaves a note with the player.
5. **A thing's look is a block.** So it reaches everybody by what the world's blocks have already, and it is no secret.

## Pointing

The client walks its look as it does for a build (`core/src/build.rs#aim`), and also asks which told actors' bodies the
line meets before the block. The nearest is what is pointed at. A kind that `talks` and a block that `opens`, both in
the shared content, show that there is something to press. That is all a client knows by itself.

`Open` has a number of the client's own, rising within the session, and what it is for: an actor's slot and the tick it
was drawn at, a voxel, the notes, or giving one's name. The last two are always there for a player who plays. For the
others the sim answers on the tick it takes it:

| It asks | By |
|---|---|
| Is it there? | the slot has held the same actor since that tick, and it is a person whose kind `talks`; or a thing stands at the voxel |
| Is it in reach? | the player's reach from the eyes to the nearest point of the body or the voxel, by the server's places |
| Is it in sight? | a line from the player's eyes to the middle or the head of it, with no block between. Light doesn't matter, as one can feel for what is within reach |
| May they? | a thing that content calls `shut` opens for its owner and the roles it is `open` to, and for nobody else |

**Any no is the one refusal `nothing`,** also for a slot or a voxel that has nothing. **All four are asked again** every
tick, before a view is made and before anything is done. When one fails, the opening is over and a view not yet taken by
the task is thrown away. The client hears `nothing`. So whoever loses a post loses its chest on the next tick, without
pressing anything.

**An opening is bound** to the person or the thing itself, by its own number, and not to the slot or the voxel. Every
message about it has the client's number, `Shut` and `Do` too, and all three are taken in the order they were sent. The
client drops a view for another opening than its last. The sim does nothing for one, but answers a `Do` for it with
`nothing`. A rejoin begins with nothing open.

## What is open

A client's place in the sim has what is open, what was last sent of it, and the last answer. A view is one of four, each
with fixed room:

| | Has | At most |
|---|---|---|
| **A person** | what they are called, their name if the player has heard it, and the topics one can ask | 8 topics |
| **A thing** | what it is called, a page of its goods and one of the player's own, and how many pages each has | 16 rows a page |
| **The notes** | a page of them, newest first, and how many | 8 notes |
| **A name** | the character's own, or that they have none | |

A person's goods are never in it.

**It is made from what the player may see, first.** Each tick the sim works out that and nothing more: keys, amounts and
numbers, without the text, some 500 bytes. If it is the same as what was last sent, nothing happens. So a mark, a regard
or a word the player can't know of changes neither a number nor when something is sent. Only when it differs does the
revision rise, and the text is filled in.

The lane has one slot for a view beside the chunk answers. The sim fills it anew as long as the task hasn't taken it. So
a slow link gets fewer views and never an old one last, and the sim never waits.

## Doing something

`Do` has the opening's number, a number of its own that rises within the session, and one of these:

| | Says what it was shown | Refused with a reason if |
|---|---|---|
| `take` an item, own or taken, an amount | how much of it there was | there is less, one can't carry it, the table is full |
| `put` the same | how much the player had | the player has less, the thing is full |
| `ask` a topic | | that topic isn't offered |
| `page` of a list | | there is no such page |
| `name` oneself | | see "A name" |

**Each `Do` gets one `Answer`,** by its number: done, a reason, what was said, or `nothing`. The lane has one slot for
it, which is only filled when it is empty, and the next `Do` is taken from its ring only then. The ring being full holds
back that client's stream, as with chunk asks. So a client that doesn't read does nothing more, and no answer is lost. A
number that isn't higher than the last one ends the session, as the stream can't bring one twice.  What wasn't answered
as a session ends is never sent again. The next one asks what is so.

First come the four checks, and any no is `nothing`. Then, if the amount shown isn't the one that would be shown now, it
is refused as `changed`. That goes by what the player may see, so nothing hidden comes out by it. Only then come the
other reasons.

**Taking** is slice/word-of-mouth's: the exchange decides whether it is one, marks it, writes the deed and asks who saw
it. The view says whose a thing is only if content's text for it does. A baker's shelf says so, and a sack in a yard
doesn't.

**What a player knows of marks.** They hold no words. So goods are shown as taken, and from whom if they have the name,
if *their own character* did the mark's deed. A mark holds the last taking and nothing earlier (slice/word-of-mouth), so
a loaf out of somebody's chest looks the same whether or not it had been stolen before. All others with a mark are their
own to them, and the server adds them to the own ones before it sends or compares anything. Paying goes by the same
(slice 9).

## Asking

Topics are content's, up to 8, each with a key, the player's words for it, a rule whether this person offers it, and
what answers it:

| Answered by | What is said |
|---|---|
| `why` | the text of their why. Without one, content's line for a day like any other |
| `news` | the word they would tell this player: by `tells`, with the player as the listener, the largest that gives a line this player has no note of from them. Without one, content's line for nothing new |
| `text` | a line of content's for this topic, by role and person |

**The text of a why** is up to three, all from the reason:
- `text` needs nothing.
- `story` has places to fill, and is said if the person still has *the word that the why rests on*, by its deed and its
  witness. Without that word it is `text`, even if another witness's word of the same deed is there.
- `instead` is the second text. It is said to whom they don't trust, by content's rule `trusts`, which reads their
  regard for the player and their own numbers. Content's list of who may have one is short, and the loader refuses any
  other person's or role's.

**Places to fill** in a story or a line of news: `{doer}`, `{to}`, `{thing}`, `{item}`, `{amount}`, `{spot}`, `{ago}`,
`{witness}` and `{teller}`. Each comes from the *word* and from nothing else. Without a name `{doer}` is content's text
for the look, "somebody in a brown coat". The loader refuses a place that the deed's kind doesn't have. `{ago}` is one
of content's few spans, such as "this morning", so no figure gives away the millisecond.

A story or a line of news has at most six *different* places, as a note has room for six numbers. The same place twice
counts once. The loader refuses a seventh.

A line has room for 200 bytes when it is filled in. The loader works out the longest each can get, by the longest name,
look and spot, and refuses more.

**What the player says of themselves:** a person who knows the player by sight has a regard, and `to.*` in `tells` and
`trusts` read it. Being asked doesn't make them know anybody. That would be a deed with `introduces`, and comes when
play asks for it.

## Speaking up

A reason can have an `aloud` line, without places to fill. Each tick a few persons are looked at in turn, by number, so
that everybody is within half a second. One may speak if they have a body, their why's reason has a line, and it is
`aloud_every_ms` since they last spoke.

**Who hears it** is every player who
- is within content's `earshot_m` in a straight line, and at the same `indoors` spot, or neither is at any. Other walls
  don't count
- and has had *fewer* than `lines_at_once` lines in the last `line_shown_ms`, and has room for one in the lane's ring

If that is nobody, the person doesn't speak and is looked at again in their turn. Else all of them get the same line,
and it counts for each at once, before the next person is looked at. So two players side by side hear the same as long
as both have room, and one with a stalled link hears less and holds nobody up.

`Line` has the speaker as content calls them, "the baker", the text, a number and the tick. The client shows it until
`line_shown_ms` after that *tick*, and not at all if it comes later. So lines that were held up don't come in a heap.

When somebody last spoke is kept beside the society and not in the person's row. No rule reads it. So opening, asking
and hearing change nothing in the society, to the bit. It is saved, so that a restart doesn't let everybody speak anew.

## Notes

An answer that was said becomes a note. What was overheard doesn't. A row, 48 bytes: the character, who said it, the
line's key, up to six numbers that fill its places, and when.
- **The numbers are what was said at that moment,** the span and the look too, and nothing is looked up again but the
  words for them. Names are numbers into the world's own list of names, where a name stays that a note uses. So it holds
  when that person is gone.
- *The text is made when it is shown.* If content words a line otherwise, old notes read otherwise too. A key that is
  gone, or one with other places than the save's content had, is refused at load as any structural change is.
- *The same line by the same person with the same numbers* gets the new time and is no second note.
- Each character has room for `notes_each`, 32 for the first game. The oldest goes first. A new character begins with
  none, and all go with their character.

## A name

A character has a name of 1 to 24 letters, marks, digits, spaces, `-` and `'`, in at most 96 bytes, with no space at
either end and none double. The server asks with a view of its own when a character without one plays, and a player can
go about without giving one: then they are "a stranger". It is given once. Two may have the same, as people do. The name
goes to a client only inside a line somebody says. Content's persons have theirs from content, and somebody new gets one
from content's list by the secret seed.

## A thing's look

A thing stands at a voxel, and content gives its kind up to 8 looks, each a block. Which one it has is in the thing's
row, and **the row is what counts.** The block there is made the same by the ordinary edit:
- in a chunk that is held, on the tick the look changes
- in one that isn't, before the sim decides how to answer anybody who asks for it. A look that isn't what the seed gives
  makes it an edited chunk, so nobody is told to generate it. A copy that is just being read or generated is compared
  again as it arrives

So versions, digests, column heights and the edits on the wire see nothing but an edit. Far from all players only the
row changes.

**A look is no secret.** Whoever may follow a chunk gets its blocks, and a changed client can follow one it isn't near.
So a look says only what anybody could see who walked past, and content's own page says that. What must be kept is in
the thing, and goes out when it is opened.

A step or a stop of an errand has `leaves`: a kind of thing at that spot, and the look it gets when the step comes, or
when it ends. Nobody can build at a thing's voxel. A build there is refused as a new `Denied`, which the client can
predict, as the block says that it `opens` or is `fixed`.

A thing that is no single block comes with the vehicles. Then the look is a number that says more than a block, and the
row stays.

**Block ids are scarce.** There are 63 for everything, the shipped packs use 16, and what is planned for roofs, doors
and posts takes about as many again (the lead of slice/buildings, 2026-12-27). A look that has a direction takes four.
So the first game keeps to 16 ids for all its things' looks together, and gives none a direction: by a first count a
chest, a bed, a counter and a well with one look each, a board, a shelf, a stove, a workbench and a wreck with two,
which is 14. Whoever needs more tells that lead first.

## On the client

`UiViewModel` gets `open` (nothing, a person, a thing, the notes, the name), the last answer, and the lines overheard
with when they end. All have fixed room, some 6 kB. The script gets them as tables of its own types, and new intents:
`take`, `put`, `ask`, `page`, `name`, `close`. A window for each is in the base game's Luau, and one node is new:
`entry`, a line of text that the host holds, with a most in bytes, which only `name` takes.

Whether a screen is open is the client's, as with the other panels (D-VZPQDJVWHHPG62Y5): it opens with the first view
for its opening, and Escape shuts it at once. A draw list keeps the opening and the revision it was built for. One for
another opening is inert, and a press in one carries what *it* showed. While it is open the mouse is the screen's and
the walk's keys stay the player's. Walking off shuts it, since it is out of reach then.

Text from the server is display text and nothing else: the host marks it as `Text`, and refuses control characters and
bytes that aren't UTF-8 before a script sees them.

## On the wire

| Message | Way | Bytes at most |
|---|---|---|
| `Open`, `Shut` | to the server, on the control stream | 40 |
| `Do` | the same | 140, for a name of 96 |
| `View` | to the client, same stream | 2,400 |
| `Answer` | the same | 300 |
| `Line` | the same | 300 |

`Answer`, `Line` and `View` go in this order before chunk answers and are charged to the pacer. The protocol's digest
changes. Each bound is worked out from the longest form there is, and a test checks it. A `Do` for an item content
hasn't gets `nothing`.

## Content

| Field | Where |
|---|---|
| a reason's `story`, `instead`, `aloud`; `topics`; a deed kind's line for `news`; what looks, spots, spans, roles and things are called | `society.json`, the server's alone |
| `trusts`, a topic's rule | rules there, in an envelope `Asked`: `person.numbers.*`, `to.regard`; bool, and no if it fails |
| `aloud_every_ms`, `earshot_m`, `lines_at_once`, `line_shown_ms` | `society.json` |
| `notes_each` | `server.json` |
| a thing's `looks`, `shut`; a step's `leaves` | `society.json` |
| a kind's `talks`, a block's `opens` and `fixed` | shared content |
| the words on the screens' buttons and refusals | the client's translations, as today |

What people say is in the one language the server's content is written in.

## What it costs

| | Reckoned |
|---|---|
| Notes, 256 characters × 32 × 48 bytes | 393 kB in the image. It is the largest table so far |
| An open view: the four checks, and what the player may see worked out | 3 µs a tick for each player |
| Filling in a view with 32 rows or a line | under 10 µs, when something changed |
| Speaking up: 64 persons in 10 ticks, against 8 players | under 1 µs a tick |
| `news`: up to 32 rules, and a look at 32 notes for each | 15 µs, one a tick for each player at most |
| Eight players: the last sent, a view, an answer and a ring of lines | 60 kB |

No heap, as everything has its room from the start.

## What else was weighed

| Way | Why it lost |
|---|---|
| Lines in the shared content, and a key on the wire | a changed client reads every line there is, and sees that a person used the second one |
| A view as a stream of changes | smaller, and one lost order leaves a wrong screen that nobody notices |
| Views as datagrams | a view of 2 kB takes two, and it must not be lost |
| What is near goes out with the actors, for a quick screen | then a changed client looks into every pocket |
| Different refusals for shut, dark and not there | whoever walks along a wall would learn where the chests are |
| Notes that hold their text | 200 bytes each, 1.6 MB, copied with every cut |
| The answer as a part of the view | a slow link would lose the first of two |
| A digest of the rows a view is made from | it would tell that something hidden has changed |
| A look as an actor's record | things would take places in the told set |
| Asking makes the person know the player | whoever asks around would be known to all for it, before they did anything |

## Tests, and what would disprove it

| Test | Disproved by |
|---|---|
| Open a person and a chest at the reach, a finger past it, behind a wall, through a window, with the slot given to another meanwhile; a person whose kind doesn't talk | a view where there should be none, or none where there should |
| A chest is open and its player loses the role, is carried off, or a block goes up between; they press nothing | a view after that tick |
| The same client doing the same in two runs that differ only in what it can't know: a mark, a regard, a word, somebody else's goods. Once with nothing open, once with a person, a chest and the notes | a message more, a tick, a length, a revision, a byte or a refusal that differs |
| Shut, too far, behind a wall, nothing there, no such slot: asked a thousand times each | an answer, or its length, that differs |
| Open one, shut it, open another alike before the first view is there; a press on the first arriving after | the first one's view shown, or the second one's goods moved |
| The task stands still while two are asked, the second also on an opening that is over; then goes on; ends in between; a number sent twice with plenty of goods there | an answer missing, two for one, the wrong order, one after a rejoin, goods moved twice |
| A load that doesn't come: the why, by the one it happened to; the same by another who was told | another text than the test lists |
| Two witnesses told somebody, one with the name. The why rests on the other's word. Then that word alone is forgotten | the name; then anything but the plain text |
| A person with a second text, before one they trust, one they don't, and a stranger. The bytes of both | the wrong one, anything on the wire that says which it is |
| Everybody asked everything each hour of thirty days, each answer held against the person's own why and words | a place filled with something that isn't in them, but for the second texts |
| Lines, by who is listed to hear which: two players side by side, one out of earshot, one at another indoor spot; 64 persons at once; one below the limit and at it; one with a stalled link; over a day and a restart | another list of lines and hearers, one shown after its time |
| Two runs with the same players, bodies, movement and times. In one of them they open, ask and hear | any bit of the society that differs, regards, words and turns among them |
| A line with six different places, one of them twice, and one with seven. Notes: told twice alike, told differently by two, one too many, one with six places; then a rejoin, a restart, the end of who told it, the deed gone; a new character; content with another wording, and with another place in the line | another list than the test's own; a load that should have been refused |
| Two players take the last loaf in one tick; one presses on an amount that is out of date | two loaves, goods for what no longer held |
| Out of one chest, a loaf that had been stolen before and one that hadn't, in a pair of runs: put into the first owner's chest, paid with, over a restart. A loaf that was given | anything the player sees that differs; the given one shown as taken |
| A look changed far from everybody, near somebody, in a chunk nobody holds that is then asked for, once and once more while it is being generated, over a restart; digests and heights | a client whose block isn't the row's look; a player's build in that voxel |
| Every form of every message at its longest, there and back; the notes opened from play; the last of 30 kinds of goods found and moved, both ways | one over its bound; a row nobody can reach |
| Names: every length and each kind of letter, four-byte ones too, bytes that aren't text, a control character, one with places to fill in it | one that gets through, a name that is filled in a second time |
| Every screen at its fullest under the script's budget, with the longest line | text cut off, a node refused |

**Planted faults:** the refusal says `shut`; the right to open asked only at the start; a view for the last opening
shown in this one; an answer put into the view; the revision raised by a mark; the story filled from the deed's row; the
news weighed for another person's regard; what was overheard noted; a mark shown to whoever holds the goods; the look
written to the block and not to the row; a line let through at the limit.

## Steps

1. **open-and-shut:** pointing, `Open`, the view's slot, a thing's goods, `take` and `put`, the refusals, with the
   screen. After slice/goods and slice/word-of-mouth's marks.
2. **looks-as-blocks:** a thing at a voxel, its look, `leaves`. Beside 1.
3. **ask-why:** the person's view, topics, lines filled in on the server, the second text. After slice/reasons.
4. **notes-and-names:** the notes, a character's name, `entry`. After 3.
5. **news-and-aloud:** `news`, after slice/word-of-mouth's telling, and speaking up.
6. **rung-2:** the test content's village on the demo server, for the owner to see.

## What it asks of others

- *The world's side* (mork-core): edits by the sim for a thing's look, before it is decided how a chunk is answered. A
  voxel nobody can build at.
- *The client's side:* one more panel, `entry`, and a line against told actors' bodies.
- *Slice/reasons:* the why keeps the word it rests on, by deed and witness.
- *Slice/word-of-mouth:* a mark names the last taking and nothing earlier.
- *The milestone's page:* a note has the line's key and numbers, and not the text.

## What could still go wrong

- *A crowd at a door.* A body in front takes the look. Pressing again after a step aside is what one does.
- *The same answers all day.* A person has one why and a few words. How soon that wears thin only play shows.
- *The notes' size.* If the image's cut gets too slow, characters that are away can keep theirs in a file of their own.
