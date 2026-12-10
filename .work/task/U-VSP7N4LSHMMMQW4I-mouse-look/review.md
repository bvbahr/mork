# Review: task/mouse-look (U-VSP7N4LSHMMMQW4I)

No Must findings; four Should, the first two of which decide whether the mouse feels right in play. Nothing was built or run: I read the diff, main's tree, and the pinned sokol (`sokol_app.h` at 53d67d8a, X11 and Win32 paths). Branch line numbers are counted from the diff hunks.

## Should

**S1. Yaw from the mouse reaches the screen only through the server; pitch is local.** `client/src/camera.c:127-141`, `capi/src/state.rs:1452-1459`, `client/src/turn.h:6-7`
- `camera_facing` takes yaw from `view->player.heading_radians`, which is the server's echo of the own actor (`wire.state.yaw`, no client prediction), and pitch from `walk_pitch_radians`.
- `walk_step` sends yaw once per server tick (30 Hz in `content/local/server.libsonnet`).
- Failure: on the LAN demo a sideways mouse movement shows in 30 Hz steps, one round trip late, while a vertical one shows on the next frame. A diagonal flick visibly shears. Arrow keys at a fixed rate hid this; a mouse will not.
- This predates the branch, but it is the first thing the owner's feel check will hit.
- It also makes `turn.h`'s sentence "the camera is placed apart, from what the scheme made of it" half wrong: the yaw is what the server made of it.
- Fix: either place the eye's yaw from `walk->turns` in a run seen from the eyes, or record it as a backlog item and correct the comment before the demo.

**S2. On X11, sokol sends locked `MOUSE_MOVE` events with stale deltas, and the client adds them all.** `client/src/window_main.c:399-404`; sokol `_sapp_x11_on_genericevent` (`sokol_app.h:13888-13910`)
- Sokol writes `mouse.dx` or `mouse.dy` only when that valuator's mask bit is set, never zeroes them first, and fires `MOUSE_MOVE` for any raw motion with a non-empty mask.
- Failure: a wheel notch or two-finger scroll while locked arrives as raw motion on the scroll valuators only, so each one repeats the last movement's turn. A touchpad scroll would spin the view.
- Also: a driver that reports only the changed axis would repeat the other axis's last value.
- I read this from the code and did not run it. Check in play on Linux: scroll the wheel while locked.
- The client cannot tell these events apart. If it reproduces, fix it in the pinned sokol (bump or carried patch) or add a backlog item.

**S3. Clicks are swallowed whenever `sapp_mouse_locked()` is false, so a lock that never arrives disables break and place.** `client/src/window_main.c:393-398`
- `sapp_lock_mouse` only records a request on X11 and Win32; the lock is applied after the frame. `sapp_mouse_locked()` is the real state.
- On X11 it stays false if `XGrabPointer` does not return `GrabSuccess` (sokol retries every frame).
- Failure: under a foreign grab or a session where the grab keeps failing, the cursor stays visible, every click "takes the pointer" again, and nothing can be broken or placed. On main those clicks dug.
- A related case: X11 without XInput2 locks but delivers no movement at all, so the pointer is hidden and the view is dead. That is sokol's limit and rare.
- Fix: at least record the limitation in the unit; a stderr line when a requested lock is not held after a few frames would make it diagnosable.

**S4. The pointer path has no evidence yet.** STATE.md, Evidence, criterion 1
- STATE.md says it was not exercised in a window. `mouse_checks` covers only the arithmetic.
- Everything in the next section labelled sound is from reading. The owner's play should explicitly cover:
  - the locking click breaks nothing;
  - Escape frees the pointer;
  - alt-tab away and back leaves it free;
  - a screen with buttons frees it;
  - the scroll-wheel case in S2;
  - Windows.

## Nit

- **N1.** `window_main.c:421-426`, called at ~797: `free_pointer_for_ui` is not gated on `for_play()`, while the Evidence says "only under `for_play()`". It is a harmless no-op in scripted runs (the request is already false). Gate it or reword the evidence.
- **N2.** `window_main.c:405-410`: Escape is swallowed even when the pointer is free. Nothing else binds it today; whoever gives Escape a second meaning must know.
- **N3.** `window_main.c:411-413`: keys held when focus is lost stay held, since no `KEY_UP` arrives. This predates the branch, but pointer lock makes alt-tab mid-walk more likely. Backlog candidate.
- **N4.** `core/src/content/client.rs` `MouseContent` doc: "counts" are raw device units. That holds for mice on Win32 and X11, but an X11 touchpad's raw units differ, so one `full_turn_counts` will not feel the same across devices.
- **N5.** Windows under Remote Desktop reports absolute raw positions; sokol marks that path untested, and the deltas would be large. Worth knowing, not fixing.
- **N6.** `client/src/mouse.c:6` has `float down =mouse->…`; `walk.h`'s `walk_step` comment and the `pointer_event` comment have unwrapped long lines.

## Checked, no findings

- **Lock calls on events versus per frame:** both only set sokol's request flag, so the per-frame call while a screen is up costs nothing.
- **Deltas while unlocked:** ignored by the `sapp_mouse_locked()` guard; sokol zeroes them at lock and unlock on both platforms.
- **Focus:** sokol unlocks itself when unfocused and would relock on return; the client's `sapp_lock_mouse(false)` on `UNFOCUSED` prevents that, as STATE.md says. Alt-tab's grab-mode focus events are ignored by sokol, correctly.
- **Locking click leaking a break or place:** none. `dig_event` acts only on `MOUSE_DOWN`, the locking one returns before it, and a second button pressed in the same frame is swallowed too. `MOUSE_UP` does nothing.
- **Escape reaching the UI:** `ui_window_event` runs first and takes everything while a screen is interactive; otherwise the UI sees no events.
- **Windows lock:** same deferred model. The capture taken on button-down is released by the lock, and the later button-up is inert.
- **Pitch clamp and yaw wrap:** `spend_turn` goes through `walk_pitch` (clamped) and `floorf` (wrapped), for any size of turn.
- **Units and signs:** `turns_per_count = 1 / full_turn_counts` is exact for counts up to a million; the default is 0.1° a count; right decreases the facing; toward the player pitches down; invert flips pitch only.
- **Overflow:** floats throughout, no int casts on the mouse path.
- **Allocation per frame:** none. `asked_turn` is a value in `app`; sokol's raw-input buffer grows once.
- **Content versus logic:** sensitivity and invert are content, bounded at load with named constants; the flag crosses as a byte. The Escape binding in code is acknowledged against B-VXMLRC5DXCKQLQL7.
- **Scripted and headless runs:** `pointer_event` returns false at once; headless passes an empty `Turn`. Behaviour is unchanged apart from N1.
- **The Turn seam:** small and not speculative: one struct, one add, one extra parameter to `walk_step`, one spend site for mouse and keys. The only overreach is the comment in S1.

## Not checked

- Anything at run time: feel, lock behaviour in a real window, Windows, Wayland/XWayland, macOS.
- Whether S2 reproduces with the host's input driver.
- CI results and the 37-check count, which I took from STATE.md.
- The generated header and API digest.
- The `scripts/build.sh` link lists beyond reading the diff.
- Content files other than `content/local/client.libsonnet`. A grep found no other file carrying `controls`.
- The server's handling of yaw and the aim's `look` under fast turning.
