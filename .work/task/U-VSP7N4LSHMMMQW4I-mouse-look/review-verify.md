Read-only verify of the review fixes on task/mouse-look; nothing was built or run, and line numbers are the branch's, counted from `diff2.patch`.

## Verdicts

| Id | Verdict | Where |
|---|---|---|
| S1 | fixed, with two new Should (V1, V2) | `client/src/camera.c:126-141`, `client/src/dig.c:33`, `client/src/window_main.c:323-324` and `:355`, `client/src/walk.c:46-49`; the `turn.h:6-8` comment is now true |
| S2 | harvested | STATE.md known limits and a Harvest backlog line; no code change, and the client cannot tell these events apart. It is on the owner's play list. |
| S3 | fixed (a diagnostic plus the recorded limit, as asked), with nits V3, V4 | `window_main.c:387-405`, `:454-475`, called at `:847` |
| S4 | partly | The play list is in the Evidence. Criterion 1 still has no run behind it until the owner plays. |
| N1 | fixed | `window_main.c:449` |
| N2 | harvested, and the comment now says so | `window_main.c:411-412` |
| N3 | harvested | STATE.md Harvest |
| N4, N5 | harvested | One combined Harvest line |
| N6 | fixed | `client/src/mouse.c:6`, the `client/src/walk.h` `walk_step` comment, the `pointer_event` comment |

## What you asked about S1

- **Dig aim against the server: no disagreement is possible.** The server never judges a build from its own yaw. `judge` walks `build.look()` from the actor's position (`core/src/build.rs:207`), and that look is the one the client aimed along (`dig.c:55`, `capi/src/state.rs:1101-1109`). A local-versus-echo yaw difference cannot move a break to another block.
- **The click aims at what was on screen.** `dig_step` runs before `walk_step` spends the frame's turn (`play_step`), so the aim uses the yaw and pitch of the last frame shown. Before the fix the yaw part was the echo, a round trip behind the picture, so this is strictly better.
- **Other readers of the echo for the own player: none left in the client.** The path camera and remote dolls use `wire.state.yaw` (`capi/src/remotes.rs:247`), which is right: that is the actor others see.
- **Scripted and headless runs: sound.** The walk's yaw is 0 unless turn keys are scripted, and the same value is sent. The local float differs from the echo's truncated u16 by at most 1/65536 of a turn. Headless `dig_step` now aims by the walk's yaw, consistent with the look it sends.
- **Wrap edge: harmless.** `turns` can be exactly 1.0 after `floorf`; the camera gets 2π and the wire wraps to 0.

## New findings

**V1. Should — the local yaw never takes the server's, so a saved facing is lost on every rejoin.** `client/src/walk.c:15-18` and `:96-104`; `server/src/characters.rs:47,52`.
- The server keeps a character's yaw between sessions and spawns the actor with it. `walk_init` starts `turns` at 0, and the first input overwrites the server's yaw with 0.
- Failure: leave facing east, rejoin, and you face +z; others see the doll snap round on your first input.
- The overwrite predates the branch. The fix makes it invisible and permanent: on main the eye at least showed the saved yaw for a tick.
- It also makes the new STATE sentence "the two agree but for the echo's tick and round trip" false at join.
- Fix: seed `walk->turns` from `view->player.yaw` once, on the first step where `player.tick > 0`, before the first input goes.
- No later re-sync is needed today: the only writers of an actor's yaw are the input (`core/src/movement.rs:256,258`) and the spawn. Any future teleport or respawn that sets a facing needs the same seed, which is worth a line in `walk.h`.

**V2. Should — `MorkPlayer.heading_radians` is now dead in the C API.** `capi/src/state.rs:512-513,1458`.
- Its only C readers were the two sites the fix replaced. Its doc ("the unit a view and the actors' poses take") no longer describes any use.
- Fix: remove it and regenerate the header and digest, or have V1's seed read it. Do not leave it unused.

**V3. Nit — `take_pointer` restarts the count on every click.** `window_main.c:398-402`.
- Failure: under a refused grab, a player clicking more often than every 30 frames (twice a second at 60 Hz, which is what someone does when clicks do nothing) never lets the count run out, so the line never prints.
- Fix: set `asked_at` only when `!app.pointer.asked`.

**V4. Nit — the threshold is in frames, not time.** `window_main.c:391`.
- 30 frames is 0.5 s at 60 Hz and 0.125 s at 240 Hz. I found no false positive: a focus loss clears `asked`, as does a screen with buttons.
- `app.frames` does not advance in `not_started_frame`, and `watch_pointer` does not run there either, so the two stay consistent.

**V5. Nit — the crosshair's colour is one frame behind the camera in yaw during a turn.** It shows the aim computed before the frame's turn was spent. Pitch already behaved this way on main.

## Not checked

- Sokol's Win32 deferred lock against the 30-frame window.
- The generated header and API digest.
- Whether any shot comparison is sensitive to the sub-step yaw difference in `--eyes` runs with scripted turn keys.
