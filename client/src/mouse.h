#ifndef MORK_CLIENT_MOUSE_H
#define MORK_CLIENT_MOUSE_H

#include "mork_core.h"

/* The turn the mouse makes while the window holds the pointer, as walk_turn takes it. It is
   reckoned apart from the window, so that a test can hold it to the settings with no window and no
   core. */

typedef struct {
    /* From +z toward +x, as the facing turns: moving the mouse right is the way it decreases. */
    float turns;
    /* Up. */
    float pitch_turns;
} MouseTurn;

/* The turn a movement of `dx` counts right and `dy` counts toward the player makes, by `mouse`:
   right turns right, and toward the player pitches down unless `mouse` inverts the pitch. */
MouseTurn mouse_turn(const MorkMouseSettings *mouse, float dx, float dy);

#endif
