---
created: 2026-12-05
---

# B-VXMLRC5DXCKQLQL7 Move the walking keys and the free-pointer key into content

## Why
Code is logic and content is moddable: which keys move the player and which frees the pointer are a modder's to change, and only keys bound in one place can be checked against each other.

## Notes
- The walking keys are a table in client/src/window_main.c (KEYS).
- The kit slots' keys are content already (controls.kit_slot_keys, core/src/content/client.rs), named through core/src/content/keys.rs#key_code: the walking keys can follow that mechanism. It names only digits and capital letters, so a function key, the usual home of a debug toggle, cannot be bound until it learns more names. Nothing checks a content key against the fixed walking keys: kit_slot_keys ["W"] loads, and W then both walks and wields; moving the walking keys into content lets the load refuse a key bound twice (overarching review 32, finding 4).
- Also the free-pointer key (FREE_POINTER_KEY, Escape, client/src/window_main.c), which key_code names no Escape for yet; Escape is taken even while the pointer is free, so a second meaning for it moves the pointer's use with it (task/mouse-look).
- The spawn, once here too, is B-CK3AN6JPOO6BD5VQ; solidity, once here, is done (the sim reads it from the block table, server/src/residency.rs).
