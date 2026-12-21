# Design

## Problem
The view and the walk are shown ahead of the server's word; the player's own light is not. `light_told` (`capi/src/state.rs`) makes every light from the actors' word, the own among them: which item is in the hand, where the eye is and where it looks. So everything about the own light is one lead plus the wait for an attempt behind the player.

Measured with a throwaway probe: a scripted client at 60 frames a second against a real server, over loopback and over the owner's link (50 ms and 2 % loss each way; the core reported 104 ms round trip and a lead of 4 ticks). Written down first: the link is not the cause if the two differ by less than 70 ms, or if the impaired switch falls outside 100 to 250 ms. The machine was loaded, so the milliseconds judge no budget; the ticks and the difference carry the claim.

| Part | Loopback, median (p90) | Impaired, median (p90, most) |
| --- | --- | --- |
| Switch, key to the server's word | 34 ms (51), 1 tick | 138 ms (169, 288), 4 ticks |
| of which key to input sent | 0 ms (17) | 0 ms (17, 86) |
| Flashlight, key to drawn | 56 ms (67) | 168 ms (186, 305) |
| Glowstick, key to drawn | 51 ms (68) | 153 ms (172, 268) |
| Beam behind the look, turning steadily | 36 ms (51) | 149 ms (189, 289) |
| Beam's eye behind the shown eye, walking at the test set's pace | 0.17 m | 0.67 m (0.67, 0.83) |
| Glow's centre from the shown eye, walking | 0.18 m (0.35) | 0.61 m (0.83, 0.94) |

- **The link is the cause of all four**, and adds about 100 to 115 ms to each. What it does not add is the box or grid job, about two frames, and the wait for the next tick heard.
- **The trailing beam is the worse of the two things the owner may have meant.** At half a turn a second the beam is 27 degrees behind, and its half angle is 30: the middle of the view is at the cone's edge. The switch happens once a press; this happens at every turn. We need not know which he meant, as one change answers both.

## Approach
**Recommended: the own light is made from what the player is shown.** The hand is the one chosen, the look the frame's own, the place the shown pose. All of it lives in the C API crate with one new call in the replica. No protocol, C API, shader or client change.

### What is predicted
- **The look** is the one given to `walk`, taken every frame, also a frame that sends nothing. The core already gets it at the frame's rate, so the beam turns in the frame the view does. Taking it only with a sent input would leave it stepping at the tick's rate.
- **The place** is `view.player.position`, whatever put it there: a replay, or the server's pose when the replay gives up. It has no rule of its own, so light and camera cannot part.
- **The hand** is the newest slot offered to `walk`, read through the content's spawn kit, which both peers hold. It shows from the first frame it is offered. An offer not sent shows only while it is repeated, as the C walk repeats it until it goes; a sent one is kept with its input's sequence number.

A new file, `capi/src/own_light.rs`, holds these three and says what the own actor is lit as. `walk` tells it to the replica before it returns, sent or skipped. `light_told` uses it in place of the own actor's word: **a word that put the server's pose back for one pump would ask for a box at the wrong voxel and make the light jump every tick**. The replica's new call moves only the own actor's slot, and does nothing if that actor holds none. Because a `walk` can now change what the frame draws, it refreshes the view's settled word as the pump does.

Until a `walk` has been called, while barred, and with no world held, the own light is the server's word as today. An input sent by an explicit stamp (`send_input`) predicts no light either.

### Taking a choice back
A sent choice ends when:

- the own word says an input at or past its own was applied: the server's hand is then the answer, whatever it is
- the refused input is that very one
- the placement changes, the session starts afresh or the world ends

Until then a word with the old hand changes nothing, so there is no flicker. A newer refusal does not say what became of an older choice, so that one waits for the next input applied. A refused choice is seen for about one round trip and then goes out once. A newer choice replaces an older one; only the newest is kept.

### What stays the server's
- **Everything others see and everything the sim judges.** The input sent is byte for byte today's. Zombies judge the light on the body from the server's hand, place and look.
- **`view.player.wielded`** stays the server's word, as its doc says.
- **A point light being put away stays lit until the server has put it away.** The glow drawn is the brighter of the server's hand's and the chosen one's; the beam is the chosen one's alone. For that round trip a zombie still sees the glow on the player, and D-DN5S2O3ILYK6OQWP forbids a picture darker than the sim, or hiding becomes a lie. So from glowstick to flashlight the beam is there at once, and the glow fades from the picture when it does from the game.

What the player sees that a zombie does not yet: the new light, and the light a step ahead. Both err toward a picture brighter than the game, the safe side. A beam points away from its carrier, so putting it away early hides nothing about the player's own body.

### D-HAFDQYA55JPRKLSW's reason
It held that a predicted light would light terrain the server has not yet put the player near. True, and since then the camera stands there too. What a predicted light can show beyond the server's word is bounded:

- **No new knowledge reaches the client.** Light falls only on chunks the server already sent, and other actors are told whether lit or not. The light sends nothing and has no effect in the sim.
- **The distance is the shown pose's.** At most the actor's highest speed times how far the replay runs ahead: 0.67 m measured here, 2.5 m walking at the most lead the server takes (15 ticks), and the replay gives up at 30 ticks past the last word, 5 m. Flight doubles these, and flight through blocks doubles them again.
- **What is wrong is wrong only by the correction**, not by the lead. The probe saw 7 corrections in 1,370 words, 0.18 m at the most. The light goes back in the frame the camera does.

The decision's other half, that nobody had asked for more, ended with the owner's comment.

### Cost
| What moves | When | Against today |
| --- | --- | --- |
| The own actor's pose, a few numbers | each frame | new; no job, no allocation |
| Beam pose | each frame | the uniforms are already sent every frame |
| Beam box, 75 kB, one job | each voxel the eye enters | the same number, asked for a round trip earlier |
| Glow grid, 28 kB, one job | each voxel the eye or body enters | the same number, as above |
| Terrain draw | each frame | the same light and the same walk |

A correction can cost one box and one grid more. In a switch from glow to beam the terrain draws both for a round trip: a grid over the view costs about 2 ms (L-QT67UVKE6JXLTGUE) and the own beam 2.2 to 2.4 ms (L-PHS43FAQOWGSQ7D2). That is a few frames a press, and no budget run presses keys. The budgets this could move are `pump`, `actors-script` and `terrain-upload` (3 ms each) and `gpu-terrain` (7 ms). `frame-walk` (a walking glowstick) and `frame-beam` (a standing flashlight) on the measuring host, against main, settle it; more is not needed.

### Tests
| Name | Place | What breaks it |
| --- | --- | --- |
| `the_own_light_told_alone_moves_its_own_slot_and_no_other` | `core/src/replica.rs`, beside the beam tests | telling it takes a slot, moves another's, or lights another incarnation |
| `a_choice_shows_until_the_server_answers_its_input` | `capi/src/own_light.rs` | an older word ending it, an applied one not ending it, its own refusal not ending it, a later refusal ending it |
| `an_offer_not_sent_shows_only_while_it_is_repeated` | same | a choice nobody sent left lit |
| `a_glow_put_away_stays_until_the_server_puts_it_away` | same | a picture darker than the sim |
| `the_own_beam_turns_in_a_frame_that_sends_nothing` | `capi/src/state.rs` | the look taken only with a sent input |
| `a_word_heard_leaves_the_own_light_where_the_player_is_shown` | same | `light_told` using the server's pose or look for the own actor; also asserts no box is asked for |
| `a_replay_that_gives_up_takes_the_own_light_back_with_the_player` | same | a light with a place of its own |
| `a_new_placement_takes_the_look_and_the_hand_from_the_server` | same | a choice or a look carried across a reset |
| `another_players_light_is_the_servers_word` | same | the prediction reaching past the own actor |
| `the_own_light_answers_without_the_servers_word`, a phase | the impaired walk scenario in `server/tests/scenarios/walk.rs` | any part still waiting for the link |

The phase stops hearing actors (`ignore_actors`, which that file uses already), chooses the flashlight and turns. The beam must show, along the look, while the server's hand in the view is still the old one. It then hears actors again and must settle on the server's hand. So it judges order, not time, and holds on a loaded host. It needs no new server.

The `glow-beam-own` check run already holds the own beam's picture to the sim's walk, and must stay green.

**The owner judges it** on the impaired demo server with a client given the same 50 ms and 2 %: press 1 and 2 standing still, flick the view with the flashlight, walk past a corner with it, then with the glowstick. The question to put: does the light keep up, and does the glow that stays a moment after pressing 2 bother him.

### Order of work
1. **Replica**: the call that tells the own light alone, with its test. Nothing uses it yet.
2. **Place and look**: `own_light.rs`, `walk` and `light_told`, their tests. The beam now follows the view.
3. **Hand**: the choice, its end and the brighter-glow rule, their tests.
4. **The scenario phase**, and the docs that say the own light is the server's: the module doc of `core/src/replica/beams.rs`, `LitActor`, `light_told`.

Then `glow-beam-own`, the two frame runs, and the owner. `task/ramp-modes` changes `capi/src/state.rs` and `core/src/replica.rs` too, in chunk and test code away from these functions. Both units touch no function in common today; whichever merges second rebases. This unit edits nothing under `core/src/predict` or in `core/src/protocol.rs`.

## Alternatives considered
- **Turn the look alone, in the C client.** The smallest change: overwrite the beam's look before the uniforms are sent. It leaves the switch at 168 ms. The never-darker check judges the core's look, so it would then judge a beam that was not drawn.
- **Hand and look, the light left at the server's place.** This answers the complaint as worded and is the real rival. It keeps the decision as written, but saves only one field: the same file, call and tests are needed. In exchange the beam starts 0.67 m behind the eye, so a player walking past a corner sees shadows on walls in plain view. With the look now exact, that is what would show next.
- **Switch the glow off at once.** Snappier, and a round trip in which the player looks hidden and is not.
- **Tell the kit on the wire.** Needed once a kit can change in play. Today every character's kit is the spawn kit, so it would be protocol for nothing.
- **Shorten the lead.** The delay is the link's; no lead goes below the round trip.

## Risks & open questions
- **The spawn kit stands in for the player's.** A character saved under a content with another spawn kit may show the wrong item for a round trip. The unit that lets a kit change must tell the kit and replace this reading.
- **Walking, the beam's eye still waits for its box** at each new voxel, about two frames. That is today's behaviour and keeps the walk inside its box; at 5 m/s it is under 0.2 m.
- **On a step up, the eye is lowered smoothly and the beam's eye is not**, as today. Left alone until seen.
- **For the owner, on the running build**: whether the glow may stay the round trip after it is put away. The recommendation is yes.
