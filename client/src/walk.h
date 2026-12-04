#ifndef MORK_CLIENT_WALK_H
#define MORK_CLIENT_WALK_H

#include <stdint.h>

#include "mork_core.h"

/* The player's walking, from the keys held to the inputs the server is told: one for each server
   tick, as the server expects, and no more. Turning is on keys too, so that it needs nothing of the
   window but key events. */

typedef enum {
    WALK_FORWARD,
    WALK_BACK,
    WALK_LEFT,
    WALK_RIGHT,
    WALK_TURN_LEFT,
    WALK_TURN_RIGHT,
    WALK_JUMP,
    WALK_KEYS
} WalkKey;

typedef struct Walk {
    bool held[WALK_KEYS];
    /* The facing, in turns from +z toward +x. */
    float turns;
    /* How fast the keys turn the player, in turns a second; from the content. */
    float turn_rate;
    /* The last server tick an input was sent for. */
    uint64_t sent_for;
} Walk;

void walk_key(Walk *walk, WalkKey key, bool down);

/* Turns for the keys held over `dt` seconds, and tells the server what the player wants for the
   tick after the last one heard, if it has not been told that yet. Nothing until the server has
   said where the player is. False, after saying why on stderr, when the core refuses. */
bool walk_step(Walk *walk, MorkCore *core, const MorkView *view, float dt);

#endif
