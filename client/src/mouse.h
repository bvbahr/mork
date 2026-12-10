#ifndef MORK_CLIENT_MOUSE_H
#define MORK_CLIENT_MOUSE_H

#include "mork_core.h"
#include "turn.h"

/* The turn the mouse asks for while the window holds the pointer. It is reckoned apart from the
   window, so that a test can hold it to the settings with no window and no core. */

/* The turn a movement of `dx` counts right and `dy` counts toward the player asks for, by `mouse`:
   right turns right, and toward the player pitches down unless `mouse` inverts the pitch. */
Turn mouse_turn(const MorkMouseSettings *mouse, float dx, float dy);

#endif
