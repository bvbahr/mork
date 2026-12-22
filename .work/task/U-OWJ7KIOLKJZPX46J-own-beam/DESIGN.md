# Design

## Problem
The view and the walk are shown ahead of the server's word; the player's own light is not. `light_told` (`capi/src/state.rs`) makes every light from the actors' word, the own among them, so its hand, look and place all trail by the link.

Measured with a throwaway probe: a scripted client at 60 frames a second against a real server, over loopback and over the owner's link (50 ms and 2 % loss each way; 104 ms round trip, lead 4 ticks). The machine was loaded, so the milliseconds judge no budget.

| Part | Loopback, median (p90) | Impaired, median (p90, most) |
| --- | --- | --- |
| Switch, key to the server's word | 34 ms (51), 1 tick | 138 ms (169, 288), 4 ticks |
| Flashlight, key to drawn | 56 ms (67) | 168 ms (186, 305) |
| Glowstick, key to drawn | 51 ms (68) | 153 ms (172, 268) |
| Beam behind the look, turning steadily | 36 ms (51) | 149 ms (189, 289) |
| Beam's eye behind the shown eye, walking | 0.17 m | 0.67 m (0.67, 0.83) |
| Glow's centre from the shown eye, walking | 0.18 m (0.35) | 0.61 m (0.83, 0.94) |

The link adds 100 to 115 ms to each delay. At half a turn a second the beam is 27 degrees behind, and its half angle is 30, so the trailing beam likely shows more than the switch. One change answers both.

## Approach
**The own light is a pure time shift, like the walk**: the newest hand chosen, the frame's look and the shown place, with nothing kept from the server's older word. It lives in the C API crate, with one new call in the replica. The protocol, the C calls, the shaders and the client's code stay as they are.

### What the light is made of
- **Look**: the one given to `walk`, taken every frame, also a frame that sends nothing.
- **Place**: the pose last given to `show`, whichever of the replay or its fallback made it.
- **Hand**: the newest slot offered to `walk`, read through the kit below. An offer not sent shows only while it is repeated, as the C walk repeats it. A sent one is kept with its input's number.

Before a `walk` or a `show`, while barred, and with no world held, each part is the server's, as today. A new placement, session or world forgets all three. `send_input` predicts no light.

### When it is told to the replica
`capi/src/own_light.rs` keeps the three parts. It never reads `view.player.position`: `hear_actor` puts the header's pose there for part of the pump, and a box asked for from that pose is at the wrong voxel.

1. **While events are heard**, the own word and refusals settle the hand. The place stays the last one shown.
2. **`light_told`**, when the told set has changed, takes the own actor's light from `own_light.rs`, never from its wire state. `advance` then asks for jobs from the last shown place.
3. **After `show_own_word`**, the own slot is refreshed in every pump. This is outside the told set's version gate, as a refusal, an acknowledgement or a fallback can come with no changed actor.
4. **Before `walk` returns**, sent, skipped or full, the own slot is refreshed again.

`show` is called only within steps 3 and 4, so no pose is published without its light. A refresh that changes nothing costs a comparison. The view's settled word is taken after each refresh.

**The replica's call** changes the own actor's slot alone, and does nothing if that actor holds none. Before it returns it merges the carried grids again if one was withdrawn (`merge_lights`, which returns at once when nothing changed). Without that, another player's light that the own grid was drawing would vanish for a frame. The slots and beams are therefore borrowed until the next pump *or walk*; the window reads them after both, and their docs must say so.

### When a choice ends
Only the newest choice is kept. It ends, and the server's hand is shown, at the first of these:

- **Answered**: a committed own header says an input at or past it was applied.
- **Refused**: a committed own header names it in `refused_seq`, or a `BuildOutcome::Refused` span covers it. A span holds only refused inputs, as an accepted one closes it. Every header of the pump is read, not the last alone.

A stall is no refusal: the hand waits with the input. A later refusal proves nothing about an earlier choice. **What stays uncertain** is any refusal neither proof of which arrives: a later refusal overwrote its number before a word came, or it had a build and every one of the few unreliable repeats of its outcome was lost. The choice stays shown until an input at or past it is applied, or the placement or session ends. That has no bound in time if every later input is refused too.

### The kit
The held content keeps the spawn kit beside the items' lights, in the measured content block. A session starts its own copy from it, and **each answered choice writes the hand the server told into the slot chosen**. A restored character whose kit differs is then wrong in a slot until a choice of that slot is itself answered, usually one round trip. A choice replaced before its answer teaches nothing, so a slot always pressed in passing stays unlearned. The uncertain refusal above, taken for an answer, teaches the slot the wrong item until its next answer. Stopping the prediction on a mismatch instead would let one such refusal bring the delay back for the session.

### Quick switching
Flashlight, glowstick, flashlight, each in its own input: the picture shows the three in the order pressed. The server holds the same three at the ticks they were stamped for. Its word of the glowstick arrives while the second flashlight is still unanswered and changes nothing, so there is no flicker.

Two cases are not an exact shift, and neither flickers. Late inputs may fold, so the server never holds the glowstick the picture showed. A key replaced before its input was sent shows for a frame or two and never reaches the server.

## What the player sees that the sim does not yet
Others see, and zombies judge, only the server's word; the input sent is byte for byte today's, and `view.player.wielded` stays the server's.

D-DN5S2O3ILYK6OQWP says the picture is never darker than the sim, or hiding becomes a lie. **Here that is owed between the picture and the sim at the tick the input is for, not at the same instant.** The shown walk already lives so: a player shown stepping into shadow is still judged in the light for the lead.

The cost is real. Looking down with the flashlight lights the player's own legs, in the picture and in the sim. Look up, or put it away, and the legs go dark at once, while a zombie may still judge them lit until the input applies. The probe's 138 ms (169, 288) from key to word is a ceiling on that for the links it saw, as the word's way back is in it; a late or refused input takes longer. A sighting made in that time stands. A glow moved ahead leaves its old place dark in the same way, 0.67 m behind here.

The never-darker check judges the picture against the sim's rules for the light *shown*. It stays green and does not measure this shift.

### The owner's question
**On a slow link, should your light follow what you do at once, even before the server has caught up?**

- **Recommended: at once.** View, movement and switching answer together. For a moment a zombie may still see you by a light you no longer see, a flashlight pointed at your feet among them, and what it spotted counts.
- **Rival: the glow a little longer.** The same, but a glow put away stays drawn until the server has put it away. It guards against a glow gone too soon and nothing else: a flashlight put away, a turn and a step can each still leave the player more visible than shown.
- **As today.** The own light waits for the server, and the old rule stays whole.

**If the rival is chosen**, only the Hand part changes. It keeps every sent choice not yet ended, not the newest alone, and draws the brightest point light among them and the server's hand, and the newest cone. Its put-away test turns round, and the scenario's candle is drawn only once the brighter glowstick has ended.

## D-HAFDQYA55JPRKLSW's reason
It held that a predicted light would light terrain the server has not yet put the player near. That is so, and **wherever the camera stands, the light does too: its distance from the server's word is bounded by the walk's prediction alone**, with no bound of its own.

- **Measured** on this link: 0.67 m walking. The corrections, which are what was wrong rather than early, were 7 in 1,370 words, 0.18 m at most.
- **Usual**: the lead grows with the round trip up to the server's allowance, 15 ticks as shipped. Walking level at 5 m/s that is 2.5 m; flight and falls go further.
- **Hard limit**: a replay ends when its target is more than `REPLAY_RING_TICKS` past the newest own word. That is 512 ticks, 17 s at 30 Hz, twice the 256 that `MAX_INPUT_LEAD_TICKS` lets any content allow. A refusal or a chunk not held ends it sooner, but neither is certain to. So if ticks arrive and own words do not, player and light can be shown far from the server's word.

What the light can reveal does not grow with that distance. It falls only on chunks the server has sent, other actors are told whether lit or not, and it has no effect in the sim.

## Cost
New each pump and walk: the own pose, a few numbers. A walk that withdraws the glow also merges grids again, work that moves from `pump` to `actors-script`. The beam's box (75 kB) and the glow's grid (28 kB) are asked for by what they are today, a voxel entered or a chunk changed, only earlier; a correction or a step back can ask for one more of each. The terrain draws the same light.

`frame-walk` (a walking glowstick) and `frame-beam` (a standing flashlight), on the reference machine against main, judge it.

## Tests
| Name | Place | What breaks it |
| --- | --- | --- |
| `the_own_light_told_alone_moves_its_own_slot_and_no_other` | `core/src/replica.rs` | taking a slot, moving another's, lighting another incarnation |
| `a_merged_leader_put_away_leaves_the_others_drawn` | same | no merge before the call returns |
| `a_merged_member_put_away_leaves_the_leaders_grid` | same | a stale merged grid |
| `the_own_beam_turns_in_a_walk_that_sends_nothing` | `capi/src/state.rs` | the look taken only with a sent input |
| `a_word_heard_asks_for_no_box_at_the_servers_place` | same | the header's pose or the wire state used mid-pump |
| `a_refusal_with_no_actor_word_takes_the_own_light_back_in_that_pump` | same | a refresh behind the version gate, or only in `walk` |
| `the_word_of_the_tick_shown_changes_nothing` | same | anything but a pure shift |
| `a_new_placement_forgets_the_look_the_place_and_the_hand` | same | a part carried across a reset |
| `another_players_light_is_the_servers_word` | same | prediction past the own actor |
| `a_choice_ends_by_its_answer_or_its_own_refusal` | `capi/src/own_light.rs` | an older word or a later refusal ending it; a refusal span or an earlier header of the pump missed; a stall taken for a refusal |
| `an_offer_not_sent_shows_only_while_it_is_repeated` | same | an unsent choice left lit |
| `an_answer_teaches_the_slot_what_it_holds` | same | a restored character wrong after its slot's own answer; a replaced choice teaching a slot; a slot taught wrongly by a missed refusal not set right by its next answer |
| `a_light_put_away_is_dark_at_once_and_older_words_do_not_bring_it_back` | same | flicker in flashlight, glowstick, flashlight, on separate ticks and folded. **Waits for the owner** |

**The scenario phase**, `the_own_light_answers_without_the_servers_word`, joins the impaired walk scenario in `server/tests/scenarios/walk.rs`. The support client gets a public way to `play_controls` with a hand. With actors ignored throughout, so the told hand and place stay the old ones:

1. Offer the flashlight until it is sent, and keep its number. The own beam is published.
2. Walk until the clock's tick is claimed, then walk again at once with another look. That outcome is skipped, asserted, and the beam read from the replica without a pump has the new look. The support client's `beams()` pumps, so it is not the one read here.
3. Walk until the shown eye is in another voxel, then stand. The published beam's eye is the shown eye, and its box is centred there.
4. Offer the candle, not the glowstick the player spawned with. Its grid is published around the shown eye, by its own level, and the beam is gone.
5. Hear actors again. An own word covers the candle's number, its hand is the candle, and the light settles as shown.

It judges order and place, never time. The `glow-beam-own` check run stays green.

**The owner judges it** on the impaired demo server with a client given the same link: press 1 and 2, flick the view, walk past a corner, look at the feet and put the light away.

## Order of work
Each part is a commit that builds and passes.

1. **Replica**: the call, its merging and its three tests.
2. **Look and place**: `own_light.rs`, the pump's order, the borrow docs, their tests. The beam now follows the view.
3. **Kit and hand**: the spawn kit in the held content, the choice, its end and the learned slots. *Waits for the owner's answer*, the kit too, as nothing else reads it.
4. **Scenario**, and the docs that call the own light the server's (`core/src/replica/beams.rs`, `LitActor`, `light_told`). *After 3.*

Parts 1 and 2 are the same under the first two answers, and merge only once one of them is given. `task/ramp-modes` also changes `capi/src/state.rs` and `core/src/replica.rs`, in chunk and test code away from these functions; whichever merges second rebases. Nothing under `core/src/predict` or in `core/src/protocol.rs` changes.

## Alternatives considered
- **Turn the look alone, in the C client**: leaves the switch as slow as it is, and the never-darker check would judge a beam that was not drawn.
- **Hand and look, the place left the server's**: nearly the same code, and the beam starts 0.67 m behind the eye, so corners throw shadows in plain view.
- **Tell the kit on the wire**: right once a kit can change in play; until then learned slots cost no protocol.

## Risks & open questions
- **The owner's question above.** If the light stays as today, this change falls whole.
- **Walking, the beam's eye waits for its box** at each new voxel, as today. The probe saw about two frames; that is no guarantee, as a job can wait for chunks, column tops or room in the queue.
- **On a step up, the eye is lowered smoothly and the beam's eye is not**, as today.
