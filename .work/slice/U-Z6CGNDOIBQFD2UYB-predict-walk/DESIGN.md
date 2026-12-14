# Predict the player, not the world

The server still takes exactly one step per unstalled player tick. The client shows where the inputs it
has actually sent would put **its own** actor. A lost snapshot costs freshness, not the ability to
restart. Nothing predicted is written into the replica, the server clock, a character or a save.

## One step on both targets

Keep `core/src/movement.rs#step`, its axis order, skin, habitus and chunk-relative floats. Share the
conversion from admitted tick rate to f32 seconds with `Sim`; frame time never enters the step.
Replace `wanted_velocity`'s platform calls:

- Reduce the integer yaw by quadrant and reflection into the first eighth-turn **before** conversion.
  Evaluate sine through degree 13 and cosine through degree 14 by fixed-order Horner in f64 on
  [0, π/4], alternating reciprocal factorial coefficients, with one fixed radians-per-step constant.
  Swap and sign by octant, canonicalise cardinal zero, round once to f32. No generated table, fused
  operations, fast math or host trig. Bound the Taylor remainder by the next term; check all headings
  against an independent high-precision reference to within one f32 ulp (exact at cardinal zeros).
  For that audit use MPFR at 256 bits on the full integer turn fraction (sinpi/cospi of yaw/32768),
  round directly to binary32 and compare ordered float bits. Have a second reviewer check the oracle
  script, units, cardinals and worst cases in the evidence. It imports neither the reduction nor the
  polynomial. The cross-host pin below checks agreement, not accuracy.
- For the bounded axes, square, add and take IEEE correctly rounded `sqrt` in a fixed order, keeping
  the existing unit floor. No overflow or underflow reason to pay for general `hypot`. Use the same
  helper wherever the **step** asks for a heading; animation and the choice of a mob's input are not
  replayed. Keep the step and any factored tick rules under the determinism guard.

Pin a single digest over ordered little-endian bit patterns, not formatted numbers, padding or wire
round trips: all yaw pairs, all i8 axis pairs' normalisers, then every field after **each** step in
fixed trajectories (start with a diagonal into a wall and a jump; expand in PLAN task 2).
Use explicit fixtures, not a platform-generated oracle. Run the same core test in Linux and by name in `windows-run` beside the worldgen pin, checking it actually ran.
Review changes to the pin against the trajectories. This strengthens one shared function, not the
whole sim's guarantee (D-276Z5EFVMZJ73CIW). Wire rounding and different resident voxels remain real.

## One clock and one send path

`core/src/net/client.rs#serve` publishes Quinn's smoothed connection RTT at welcome and on incoming
datagrams, as a session-scoped atomic duration in `Shared` (clear on leave, no sample distinct from
zero). Do not measure send-to-application: it contains our own chosen lead and server stalls. Do not
read the conditioner's settings. The input must cover **both** the age of the server tick received and
the trip back. For each new `Clock` value C (newest Tick or Actors, D-GYSU6IRHWRKW2AAF), freeze once:

    lead = min(welcome.input_lead_ticks, 1 + floor(rtt_ns * tick_hz / 1e9))
    target = C + lead

Use wide arithmetic, checked tick addition and validated nonzero welcome bounds; no sample means one
tick. The first boundary strictly beyond a round trip preserves one-ahead on a LAN. Count clipping.
Base settings are 30 Hz with a 15-tick cap (`content/local/server.ts`).
Neither an RTT change alone nor a frame advances C. Never send twice for C or at/before the previous
attempted target: a shrinking lead waits, a rising one leaves gaps. Never backfill with today's keys.
Turn every frame as now. Hold unsent choices across a skipped stamp or QueueFull, mark a full attempt
spent and append nothing. Commit sequence, movement history and existing own action only on successful
command enqueue. End the session rather than reuse an exhausted sequence (`Pilot` orders numerically).

The core owns this schedule and prediction; `walk.c` supplies controls, not tick arithmetic. Expose a
checked walk operation and its result (skipped/full/sent and sequence) through the generated API;
keep explicit stamps for protocol tests through the same enqueue path, not a second production sender.
The core attaches the current placement generation; a prepared plan belongs only to that generation.
Both real and scripted walks use the production operation. Pump events first, prepare the stamp and
pre-step pose, aim, submit, then publish the pose for drawing that frame. Do not retain a borrowed view
across a mutating call. Without a placed own actor there is no walk. Script startup still waits for
real applied input and real ground, not a prediction. Without a world held there is no walk: `CoreApi::walk`
answers skipped and sends nothing, while `send_input` with an explicit stamp is unchanged.

Preserve `dig_step` → `walk_build` semantics. Resolve each valid click **once**, before spending
that frame's turn, with the click's look and the prepared pre-step origin (on a skipped stamp, the
reconciled current horizon). A later valid click replaces the pending build. Neither a skipped stamp
nor QueueFull re-aims it: send the stored target, look and operation with the next successful input,
whose movement and facing are current. The server checks it from its actual pre-step origin and can
refuse it. Only a fresh aim uses the new origin; the live reticle is not a pending build.

## A restartable snapshot

`ActorsHeader.tick` names the **post-step** state, not the tick of the last applied input. Pair the
header with its own `ActorWire` in the same frame; never combine an acknowledgement with an older pose.
Only a complete newer own sample replaces the base; coalesce to the newest per pump for replay, while
still processing ordinary actor events. Keep `applied_seq`, `applied_tick` and `refused_seq` meanings.

`capi/src/state.rs#pump_untimed` can stop after `ActorsFrame`. Hear the clock and begin remote
framing immediately, but stage all own metadata across pumps. A newer generation header immediately
blocks input (including prepared plans), script gates and own-action acknowledgement. Hold the last
publication inert; neither reset nor retire anything from the header alone. If a frame lacks self,
discard its pending pair at the next header and keep the barrier until a complete current-generation
pair. Ignore superseded generations. On the matching actor, reset before processing any new-generation
acknowledgements (formerly `remotes.rs#hear_own_build`, superseded on `main` by `slice/predict-build`'s `Event::BuildOutcome` / `hear_build_outcome`), drop the old pending action and script
first-sequence marker, and commit pose, generation, held state and acknowledgements together. Expose
the transition to C before any gates, aim or send; require fresh applied input for a waiting script.

A stalled server can keep a pose through many ticks; elapsed ticks since application do not tell how
many times the pilot aged. A held jump cannot be recovered from velocity either.

Use the remaining **eight bytes per datagram**, not per actor, in `core/src/protocol.rs`: a u32
placement generation, two i8 held axes, and a u16 packing jump, descend and nine bits of remaining
no-input steps before neutral (other bits zero). Yaw and pitch are already in the actor. Report
`stale_after_ticks - quiet_ticks` saturating at zero after `apply_due` or `stall`; zero means neutral
on the **next** empty step. Send the validated stale limit once in Welcome for subsequent applications.
Share the pilot's held-intent transition with replay. Assert the stale bound fits, reject malformed
fields, pin the protocol, and prove a full snapshot still fits: 26 + 8 + 31 × 36 = 1150 bytes at
today's ceiling. This consumes all snapshot slack. As L-LV4XWVD3MPHJB3NI warns, even before
this extension one extra byte per actor would need 26 + 31 × 37 = 1173 bytes.
Keep the datagram and actor floor, mode flags and incarnation (D-WVI7RZ4E2DOVIKAN).

Echo the generation in every reliable Input. At admission seed the pilot's neutral intent from the
entered actor's yaw **and pitch**: `Pilot::reset`'s zero facing must not overwrite a restored yaw on
the first step before input. A server placement or forced facing in-session uses one transition:
advance generation without reuse, install the new state, drop old waiting inputs and held intent,
seed neutral facing and invalidate old application metadata. Keep the session sequence high-water;
discard old-generation traffic before it can apply, including actions in flight. Exhaustion ends the
session. Repeat generation even if the first notice is lost. No teleport command is needed. A distance
heuristic misses a turn in place and mistakes loss or a ledge for a teleport.

## Rebuild, then advance

Keep authority separate from presentation. A core predictor holds the latest base, pending commands
and the last published simulation pose and horizon. For each new base at S:

1. Retire the applied prefix by sequence, including folded commands, **not** by stamp; a late command
   can still apply. A refusal names one sequence, not a prefix. Since intervening refusals can go
   unheard, on a new refusal suspend speculation through that sequence as described below. Never
   promote `refused_seq` to applied. Acknowledgements for actions remain the existing server facts
   (superseded on `main` by `slice/predict-build`, where own strikes follow first judgement and
   `Event::BuildOutcome`).
2. Start from the decoded state, held intent and remaining life. For ticks S+1 through the target,
   consume pending commands in order when due, including overdue ones on the first possible step.
   Share `server/src/pilot.rs`'s due-prefix rule via core: newest intent up to and including the first
   build, later commands wait. Store only a build **boundary**, never execute the build, hand, action
   or an effect again. With no due input hold then neutralise, preserving facing. Replay is a read-only
   cursor; speculative consumption never retires history. Assume progress, not knowledge of server
   residency or stream delivery. The next sample corrects a different fold, stall or denial.
3. Use the actual actor kind's loaded habitus and a collision-specific readiness guard around
   `Replica::block`, with the shared block table, not a mesh or regenerated seed. Leave aim unchanged
   (superseded on `main` by `slice/predict-build`, where aim reads `Overlaid::block` from
   `told_position` of the shown horizon).
   Require a verified resident plus a contiguous chain of in-flight and queued edits up to the latest
   known server version and matching terminal hash. Read those edits immediately. A gap, `needs_full`,
   failed verification (even if `server` was cleared) or unfinished repair of invalid data disqualifies
   the chunk. Neither `Entry::head` (includes uninstalled parcels) nor `asked_full` (cleared on reply)
   proves readiness. Recheck after verified installation or closure of a gap by contiguous edits.
   Match `Residency::solid` at world limits. If in-world data for the starting box or a swept collision
   query is missing or invalid, fail closed: treat the
   query as blocked and **discard** speculative movement for the frame, showing authority. Never stand
   on invented ground. Retry from the base on later pumps; no waiting on workers, rollback of terrain
   or retained chunk pointers. A known edit invalidates old guesses; rebuild against the current view.
4. Use only the server-reported mode, even when a request would be admissible. Walk and fly both use
   `step`. On a granted change rebase in that mode with the server velocity and grounded flag and
   replay outstanding movement; denial needs no inverse. Do not resend a mode choice. This delays
   switching, not movement, and preserves server admission (D-TKTNTXRXZDPJEZTA).

Advance only as far as the last attempted horizon or the next eligible target, never backward on a
lead reduction. Before submission stop just before the new target for aim; after submission take the
last step with the command actually queued or held intent. Without a new target reconcile to the old
horizon, or show the base, a replay of no steps that keeps the cursor, if it has overtaken it
(D-RQFWYSLSISYV7NTU). Rebuild once per pump at most, including retries,
not once per queued snapshot. A skipped render tick isn't a skipped simulation step.

**Snap** the simulated pose to the replay result on every rebase, with no epsilon and no correction
blend: a smoothed collision could put the eye through a wall. Keep the existing visual ledge rise in
`capi/src/remotes.rs` only for actual predicted climbs, once per newly traversed rise, never again on
its echo or replay; cancel on discontinuity. Feed the same predicted own pose to camera, own body,
interest and aim. Preserve local continuous mouse facing for eye, body and aim; an ordinary
input echo never drags it back. Keep raw actor frames, script gates, mode display, build judgement,
remote presentation and server light authoritative: the own actor's carried light is lit at the
server's pose, as before (own-light-lag, accept-tracer); a predicted light is the owner's to ask for.
No predicted edits, grants or denials here.

Deviation, deliberate for task 1: aim and dig take the shown pose as their origin, not the pose just
before the new target's step (`told_position` before the input step, as `Sim::step_player` judges a
build). The two differ by at most one step of the walk, and the server still judges every build; an
exact origin belongs with predicted edits, which are not here. (Superseded on `main` by
`slice/predict-build`: aim now casts from `told_position` of the shown horizon — or `server_pose`
while fenced or unshown — over `Overlaid::block`.)

On session end clear predictor, RTT, schedule, pending actions and local turn state. Start each join
from its first own sample, including after server restart: `Character::state` restores position and
yaw, not an old fall, flight grant or input queue. On a new generation clear speculation, unsent
one-shots, accumulated turns, step lag and send horizon before aiming; reseed local yaw and pitch
(with the camera limit) before fresh controls. Keep the connection sequence and one-attempt-per-clock
rule. Do not confuse an explicit scripted initial pitch with stale input: apply it after the seed.
Never infer a reset from a normal correction. Session-local counters separate resets from corrections.

## Bounds and failure

Let H = twice `MAX_INPUT_LEAD_TICKS`: one maximum lead and one maximum window of missing actor frames.
At `core/src/content/server.rs`'s current bounds, lead and stale limit are each 256 ticks (remaining
life 0–256 fits nine bits), so H is 512. Derive capacities from the bounds, not these examples.
One client session ring of H entries (seq, stamp, `MoveInput`, build bit), one base, one previous
publication, one pending header, one plan and constant cursor/state scratch suffice. Use the existing
session block and footprint calculation; no per-actor history, voxel copies, dynamic queues or per-frame
allocations. A full ring, an ambiguous refusal or a hole in the sent sequence invalidates speculation:
clear the ring, remember the highest affected sequence as a fence, count and expose the fallback.
Continue sending and retaining newer commands. Resume from a complete sample whose applied prefix
covers the fence (a later applied command passes even a refused one); advance the fence on further
overflow. A target farther than H from the base likewise shows authority until within range, without
running catch-up beyond H. A clock stall cannot grow the ring. Preserve responsiveness of look.

Client cost is one bounded scan plus at most H single-actor collision steps per pump, normally the
lead plus snapshot skew. Visit pending entries once, not a scan of the ring per simulated tick. Measure
attempted steps, high-water and missing-data fallbacks. Server cost
is constant metadata per seat and input, unchanged pilot capacity (`input_lead_ticks + 2`), four
extra wire bytes per input, eight per Actors and one stale limit per welcome. Include widened command,
event, pilot, network and session storage in footprint/zero-allocation checks. No extra server step,
transport stream or polling clock. Count actual bandwidth and frame/tick cost, not just payload bytes.

## Evidence that distinguishes correction from travel

At each fresh base rebuild through the **previously shown horizon** before extending. Compare that
result with the previous unlagged publication at the same tick, using chunk-relative displacement in
metres, not the difference between successive rendered positions. Count every nonzero displacement
and separately those whose `told_position` differs (wire-visible); include mode/velocity-only changes
separately. Report comparable rebases, corrections per comparable rebase and per second, mean and max
nonzero distance and a fixed 32-bin power-of-two distance histogram in offset quanta (first bin through
one quantum, last overflow; give p95 as a bin bound). If S equals the old horizon the decoded base
itself is the comparison; never extrapolate backwards. Count resets, missing matches when S overtakes
the horizon, stalls in prediction, fence/coverage losses and fallback entries/exits separately; report
visible fallback jumps separately, never as clean matches. Use saturating fixed counters and sums,
no trace buffer. Print coverage, movement, RTT, lead, lateness, refusals and actual link drops beside
these counts. Quantisation alone can move a replay slightly; do not hide that noise or count normal
forward travel. Synthetic equal-horizon traces must give known zero and nonzero results.

Count each fresh base selected for replay in the measured window as eligible **before** checking
coverage, except initial seeds and resets (reported separately). Tag by scripted phase, independently
of prediction success: active travel and manoeuvres through release-to-rest, versus stationary holds.
For each phase report duration, authoritative path length, eligible and comparable counts, unmatched
reasons and correction statistics; publish moving totals and comparable/eligible separately from idle.
Require eligible and comparable samples in every moving phase on both runs. Flag sparse coverage and
repeat with longer phases rather than generalise from isolated matches or pool in idle time.

Run the same moving script clean and conditioned, then offer the same impaired settings in play on a
second demo server beside the clean one (`impaired-play: second-server`, owner 2026-12-13).
`prediction-latency` is settled as `rtt-100` (owner 2026-12-13): parameterise the **two sending
endpoints** (`core/src/net/conditioner.rs`) with 50 ms added each (100 ms round trip) and 2% loss
independently per direction. Record both seeds, settings, commit, content, rate, actual
sample window and counts. Pump continuously through warm-up; require own authority current against a
sampled server tick, ground, local collision data and applied input before counting. Require ticked
server observations, not just scheduled keys: travel, changed yaw and direction, blocked advance
against the known wall under drive, grounded rise onto the ledge, jump takeoff and landing, and
applied release followed by rest. Missing a manoeuvre invalidates the run. Report clean and impaired
separately. A stationary, starved or fallback-only run proves nothing.
Input-to-applied latency is not correction evidence. No invented feel threshold: the owner plays the measured build.
