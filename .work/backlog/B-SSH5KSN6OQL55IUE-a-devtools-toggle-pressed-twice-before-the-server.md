---
created: 2026-12-15
---

# B-SSH5KSN6OQL55IUE A devtools toggle pressed twice before the server answers asks for the same mode twice

## Why
A flight toggle pressed twice before the server acknowledges the first mode change asks for flight twice: the client reads the mode from the server's word, which has not moved yet, so the second press asks for the same mode again instead of back. Found in devtools-keys' verify 5.

## Done-when
- a toggle pressed again while its mode change is outstanding asks for the opposite of the mode asked, not of the mode last heard, or is held until the answer
- a client module test presses a tool twice within one round trip and sees the second ask undo the first

## Notes
- From task/devtools-keys (U-NXHPJVAQTWXE5BMW), its harvest.
- From task/devtools-noclip (U-ORDM2HGJFZNFVCKL): the same fix lets N cancel a leave of noclip that waits for a clear box (D-U27KAWA2SGFCIHHV): the snapshot then still says fly_through, so every press asks to walk again.
