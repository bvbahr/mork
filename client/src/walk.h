#ifndef MORK_CLIENT_WALK_H
#define MORK_CLIENT_WALK_H

#include <stdint.h>

#include "mork_core.h"

/* The player's walking, from the keys held to the inputs the server is told: one for each server
   tick, as the server expects, and no more. Turning and looking up and down are on keys too, so
   that they need nothing of the window but key events. */

typedef enum {
    WALK_FORWARD,
    WALK_BACK,
    WALK_LEFT,
    WALK_RIGHT,
    WALK_TURN_LEFT,
    WALK_TURN_RIGHT,
    WALK_LOOK_UP,
    WALK_LOOK_DOWN,
    WALK_JUMP,
    WALK_KEYS
} WalkKey;

typedef struct Walk {
    bool held[WALK_KEYS];
    /* The facing, in turns from +z toward +x. */
    float turns;
    /* How far above level the player looks, in turns. It moves no one; the server hears of it with
       every input, so that others see the player look up and down. */
    float pitch_turns;
    /* How fast the keys turn the player, in turns a second; from the content. */
    float turn_rate;
    /* The last server tick an input was sent for. */
    uint64_t sent_for;
    /* The block to break or place that the next input carries, while `building`. */
    MorkBuild build;
    bool building;
} Walk;

void walk_key(Walk *walk, WalkKey key, bool down);

/* Looks `turns` above level, as near straight up or down as the player may. */
void walk_look(Walk *walk, float turns);

/* How far above level the player looks, in radians. */
float walk_pitch_radians(const Walk *walk);

/* Has the next input carry `build`, in place of one still waiting: an input goes once a tick, and
   a tick takes one build. */
void walk_build(Walk *walk, const MorkBuild *build);

/* Turns for the keys held over `dt` seconds, and tells the server what the player wants for the
   tick after the last one heard, if it has not been told that yet. Nothing until the server has
   said where the player is. False, after saying why on stderr, when the core gives an error. */
bool walk_step(Walk *walk, MorkCore *core, const MorkView *view, float dt);

#endif
