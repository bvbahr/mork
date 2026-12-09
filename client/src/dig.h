#ifndef MORK_CLIENT_DIG_H
#define MORK_CLIENT_DIG_H

#include <stdint.h>

#include "mork_core.h"
#include "walk.h"

/* The player's breaking and placing of blocks: what its eyes aim at, and the build that the walk's
   next input carries to the server, which alone changes the world. */

typedef enum {
    DIG_NOTHING,
    DIG_BREAK,
    DIG_PLACE
} DigAct;

typedef struct Dig {
    /* What the player looks at, as of the last step. */
    MorkAim aim;
    /* What the player asked for since the last step. */
    DigAct wanted;
    /* Server ticks between the breaks and between the placings a scripted player makes; 0 for none. */
    uint32_t break_every;
    uint32_t place_every;
    /* The server tick the script has played up to. */
    uint64_t scripted_to;
    /* Builds handed to the walk. */
    uint64_t asked;
} Dig;

/* Has the client play the player's part: looking down at the ground ahead of it, it breaks what it
   looks at every `break_every` server ticks and places against it every `place_every`. */
void dig_script(Dig *dig, Walk *walk, uint32_t break_every, uint32_t place_every);

/* The player asks to break or place at what it looks at; the next step takes it up. */
void dig_want(Dig *dig, DigAct act);

/* Finds what the player aims at, and hands the walk the build it asked for when the aim allows
   one, placing the content's block. Call while a session holds the world and the server has said
   where the player is. False when the core gives an error. */
bool dig_step(Dig *dig, Walk *walk, MorkCore *core, const MorkView *view, const MorkContent *content);

/* The step while the player is not in the world: it aims at nothing, and what it asked for then
   is dropped, so that a click made before it stands somewhere breaks nothing once it does. */
void dig_rest(Dig *dig);

#endif
