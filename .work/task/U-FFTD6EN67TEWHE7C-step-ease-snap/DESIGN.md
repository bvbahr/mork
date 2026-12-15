# Design

## Problem
Walking up a step, the eye jumps the whole step up for one frame, drops back to almost the lower step the next, then eases up (the owner's playtest of main, 2026-12-15).

The camera places the eye from two fields of the view, `player.position` less `player.step_lag` (`client/src/camera.c:56`). Since predict-walk (8ebd791d, merged at 94509a84) the two are written at different times:

- `step_lag` is copied from the actors once per pump, right after the events are applied (`capi/src/state.rs:1939`).
- `position` is written by `show` (`capi/src/state.rs:2216`), which also gives the pose to `Remotes::show_own`. `show_own` is where a climb seeds the lag (`capi/src/remotes.rs:205`, `hear_step` at `:131`). `show` runs after that copy in two places:
  - in the pump, via `show_own_word` (`state.rs:1949`, `:2202`, `:2204`);
  - in `walk` (`state.rs:1478`), which the window calls after the pump (`play_step`, `client/src/window_main.c:1325`). This is the path a predicted climb takes in play.

The window's frame runs pump (`window_main.c:1312`), then walk, then camera (`:1344`), then the actors' pump (`:1353`). The actors' pump draws the body at the lag and then lets the lag decay (`remotes.rs:356-361`). So in the frame that shows a climb, the camera gets the higher position with the old lag, which is 0, and the eye sits a full step up. In the next frame it gets the full lag, already decayed by one frame (about 0.84 of the step at 60 fps and 200 ms), and the eye drops to almost the lower step. From then on it eases. The body is drawn with the right lag in every frame, so only the eye jumps.

Before predict-walk, both fields were written while the events were applied: the position from the server's word, and the lag by `Remotes::tell`. Both came before the copy, so the eye eased (8ebd791d^ `state.rs:1638`, `:1716`). This matches the owner's memory that the jump came with prediction.

Reproduction: `state::tests::the_eye_rises_up_a_step_without_dropping_back` (capi) runs frames the way the window takes them and records the eye's height above the lower step on each frame. It covers two cases: a server word that climbs, and a climb the walk shows after the pump. Results on main:

- heard: `[0.0, 0.0, 0.25, 0.0399, 0.0764, 0.109, … 0.25]`
- walked: `[0.0, 0.25, 0.0399, 0.0764, … 0.25]`

## Approach
`show` writes the view's lag together with its position: right after `self.actors.show_own(..)`, it sets `self.view.player.step_lag = self.actors.own_step_lag()`. The camera then always reads a position and a lag of the same pose, on both paths (the pump's word and the walk's prediction), and on the fenced fallback.

The copy in the pump (`state.rs:1939`) stays where it is. It carries the lag changes no `show` makes:
- the decay the actors' pump applied since the last frame;
- `reset_own` on a teleport or a facing;
- `tell` before the predictor shows the pose.

Its comment should say that `show` writes the lag of a pose it shows. Nothing changes in `remotes.rs` or the C client.

Test first: the reproduction test above. It fails on main as shown. Only the change above to `show` makes both cases pass. That change was tried locally and then reverted: the test then reads `[0,0,0,0.0399,…]` (heard) and `[0,0,0.0399,…]` (walked), and all 76 capi lib tests pass.

## Alternatives considered
- Moving the pump's copy after `show_own_word`. This fixes only a climb heard in a server word. A climb the walk predicts, the path used in play, still jumps. The walked case of the test fails for this change.
- Having the camera ask the core for the lag when it places the eye (a new C call). This adds API for something the view snapshot already carries. The bug is that one writer of the snapshot does not write the lag, not that the snapshot is the wrong place for it.
- Letting the actors' pump decay the lag before it draws, rather than after. This shifts the ease by a frame and leaves the stale lag in place.

## Risks & open questions
- Other actors' step ease: not affected. Only the own entry is lagged, and `tell` clears any lag on the others (`remotes.rs:307`). Their blend is unchanged.
- Jumps and falls: `hear_step` leaves the lag as it is for a move not grounded at both ends, so they are unchanged.
- Teleports: `hear_step` ends the lag when `show` shows a teleport. With the fix, the eye loses the lag in that same frame rather than one frame later, which is a one-frame improvement of the same kind. `reset_own` still reaches the view through the pump's copy.
- Third person: the camera does not read `step_lag` there, and the actors draw the own body lagged only when seen from its eyes. Not affected.
- Aim versus the drawn crosshair (B-F72HWL3DLI2HOHJE): not affected. The aim reads the position, not the lag.
- Whether the ease feels smooth is the owner's call, in single-player play.
