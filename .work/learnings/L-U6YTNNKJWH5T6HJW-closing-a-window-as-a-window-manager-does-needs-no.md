---
date: 2026-12-09
read_if:
  - you end a windowed client from a script or a test
  - you reach for xdotool or wmctrl under Xvfb
refs:
  - client/src/window_close_main.c
  - tools/harness/src/window.rs#close_window
---

# L-U6YTNNKJWH5T6HJW Closing a window as a window manager does needs no window manager, only WM_DELETE_WINDOW

## Observation
Any X client can close a window as a window manager does, by sending it a WM_DELETE_WINDOW ClientMessage; no window manager is needed under Xvfb. Ubuntu 24.04's xdotool (3.20160805) has no command that sends it (windowclose destroys the window and windowkill kills its client's connection), and wmctrl -c asks a window manager, which Xvfb runs none of.

## Why it matters
A test that ends a windowed client the way its player does needs its own small sender (client/src/window_close_main.c); the stock tools either kill the client, which then says no goodbye and is counted lost, or need a window manager CI does not run.
