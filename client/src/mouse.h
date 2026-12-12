#ifndef MORK_CLIENT_MOUSE_H
#define MORK_CLIENT_MOUSE_H

#include <stdint.h>

#include "mork_core.h"
#include "turn.h"

/* The turn the mouse asks for while the window holds the pointer. It is reckoned apart from the
   window, so that a test can hold it to the settings with no window and no core. */

/* The turn a movement of `dx` counts right and `dy` counts toward the player asks for, by `mouse`:
   right turns right, and toward the player pitches down unless `mouse` inverts the pitch. */
Turn mouse_turn(const MorkMouseSettings *mouse, float dx, float dy);

/* What a key-down does to the pointer. */
typedef enum : uint8_t {
    MOUSE_KEY_PASS, /* not the free key: the rest of the client's */
    MOUSE_KEY_FREE, /* the free key, pressed: frees the pointer */
    MOUSE_KEY_HELD, /* the free key's OS repeat: taken, and leaves the pointer as it is, which the panel's
                       closing may just have restored */
} MouseKey;

MouseKey mouse_key_down(uint32_t key_code, uint32_t free_key, bool repeat);

#endif
