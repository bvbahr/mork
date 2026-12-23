---
phase: finalize
parent: U-B532JDNQTHES4YSY
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - 'The cause is found and named: which of a gap in the told set, a re-entry into interest, or something else.'
  - A remote that was out of word long enough to be several metres away is placed at once, not eased, with a test.
---

# task/remote-slide

## Purpose
Another actor that the client has had no word of for a while is drawn where it now is, not slid across the metres in between.

## Scope
In: how the client places another actor on its first word after a gap, or after its return to interest.
Out: the wire's format, which actors the server tells of, and the easing of an actor told steadily.

## Context & constraints
- `teleported` allows an actor its kind's fastest speed times the ticks since its own last word, so the longer the gap, the farther a move that is eased. To be shown by a test before it is taken as the cause.
- The sender's refresh tells some actors only every dozens of ticks, and these are at rest or nearly: they stay eased.
- D-PLHL4VJV6T22U665 (the told wire), D-RCY6ZJRXVPRCO5TQ (no prediction of zombies on a slow link), L-KMP27S4MQWK2VSNJ (a replay steps bodies after easing).

### Origin
Promoted from backlog: B-UTMPRMXBIGYPCOLT A remote zombie eased across about 5 m on the told wire

### Why
The owner played the horde demo (8ebe72a6) and passed it. They also saw a zombie lerp between two points about 5 m apart at one point. A zombie walks about 0.1 m a tick, so a 5 m ease means the client eased over a gap in what it was told. Told step 4d snaps a teleport, and that check may not catch a gap left by a stale or untold remote, or a remote re-entering interest. Such a slide would show in every crowd.

### Done-when
- The cause is found and named: which of a gap in the told set, a re-entry into interest, or something else.
- A remote that was out of word long enough to be several metres away is placed at once, not eased, with a test.

### Notes
- Server counters, clean server: told 167,373 of 167,384 actor-ticks in interest, untold 11, shed 0. It is not known which server the slide was seen on.
- Read first: D-BWD3ZZNLOFHRNKOO; `capi/src/remotes.rs#teleported` (told 4d).
- Sheet: drive-calls/2026-12-16-horde-play, question horde-wire, the owner's comment.


## Next
Merged bd5db79b; close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Merged 246a9943 (counted 2 of 3 since the review at 9c8fa4d8; branch CI run 51143809507, main's CI green). Cause: an actor on the floor of the told set is told every 15 ticks, so two lost words leave it silent for 45, 3.5 m of a chasing zombie's walk, up to 4.8 m before it expires; the teleport check allowed that as a walk. Neither a gap in the told set nor a re-entry was needed. No cause found on a clean link; which demo server showed the slide is not known.
- Placed at once past snap_m (3 m) after a missed turn: the tests in capi/src/remotes/tests.rs, among them a_skipped_period_is_not_a_silence, an_aged_word_is_judged_and_placed_where_easing_would_take_the_body and a_missed_turn_does_not_count_against_later_words, each seen to fail on the rule it guards against. Left: a late word followed at once by the punctual one (B-CZQEKSOLQAD3G7FQ). Not seen in the demo or on a real impaired link.
- The owner, 2026-12-22 (sheet zombie-slide): snap-distance = three, so snap_m stays 3; late-message = own-work, so B-CZQEKSOLQAD3G7FQ stays work of its own.
- Merged bd5db79b (counted 1 of 3 since the review at 04bb9a2e): branch CI 51247799077 and main's 51250384781 green. With it the text of snap_m says that a teleport is placed too.

## Harvest
- [x] code, with the answer on `snap_m`: its description (core/src/content/client.rs) says every word but the one after a missed turn is eased, and leaves out that a teleport is placed too (overarching review 77, finding 2)
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [x] decision: …   → record decision
     - [x] learning: …   → record learning
     - [x] backlog: …    → record backlog
     - [x] process: …    → retrospective (change the process, or drop it)
-->
