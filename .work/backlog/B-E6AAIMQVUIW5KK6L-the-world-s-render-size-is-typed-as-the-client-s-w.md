---
created: 2026-12-08
---

# B-E6AAIMQVUIW5KK6L The world's render size is typed as the client's window

## Why
The world's render size in view.json is typed as the client's window (`core/src/content/view.rs`, `render: WindowContent`, bounded by `MAX_WINDOW_EDGE`), but the render target is not a window. D-WBK5FRXWG7ZVCJJW keeps "window" for the client's window, so a reader of view.json's types takes the render size for the window's and a change to one moves the other.

## Notes
From overarching review 3 (R3-C6). A width-and-height pair reused under its first user's name: give the pair a neutral name (and its bound), used by both the window and the render size. Best done in the commit that renames view.json's types, which task/naming-calls holds for the owner's look call (R3-C2).
