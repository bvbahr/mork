---
created: 2026-12-05
---

# B-VXMLRC5DXCKQLQL7 Move the walking keys and the free-pointer key into content

## Why
Code is logic and content is moddable: which keys move the player and which frees the pointer are a modder's to change, and only keys bound in one place can be checked against each other.

## Notes
- The walking keys are a table in client/src/window_main.c (KEYS).
- The kit slots', the debug text's and the profile's keys are content already (controls, core/src/content/client.rs), named through core/src/content/keys.rs#key_code: the walking keys can follow that mechanism. key_code names digits, capital letters and F1 to F12; it has no names yet for the arrows, Space or Escape, which the walk and the pointer hold.
- The content check refuses a key bound twice and one the client holds (keys.rs#HELD_KEYS, asserted against window_main.c's KEYS and FREE_POINTER_KEY): kit_slot_keys ["W"] no longer loads. Once the walking keys are content, the held list goes and the same check covers every binding (overarching review 32, finding 4).
- Also the free-pointer key (FREE_POINTER_KEY, Escape, client/src/window_main.c); Escape is taken even while the pointer is free, so a second meaning for it moves the pointer's use with it (task/mouse-look).
- The spawn, once here too, is B-CK3AN6JPOO6BD5VQ; solidity, once here, is done (the sim reads it from the block table, server/src/residency.rs).
- The defaults to keep: D-Q444HUINPIEZKE4O (C crouch on tap, prone on hold, descends in flight; Shift sprints).
- From slice/ladder: a bind names its gesture, press or hold, and may name its own hold time; the content check then refuses two presses or two holds on a key in one context and a level beside either, in place of the C table's test.
