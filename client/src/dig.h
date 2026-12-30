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
    /* What the player looks at from where the last step left it, along the facing that step left it: what the
       frame drawn after the step shows, and what a click on that frame is meant for. Empty after a rest. */
    MorkAim aim;
    /* Whether `aim` was found, rather than emptied by a rest. */
    bool aimed;
    /* What the player asked for since the last step. */
    DigAct wanted;
    /* Whether the player's break button is currently held down. */
    bool break_held;
    /* Whether the held press is paused after a plant broke, and until when (`now_ms`). */
    bool hold_paused;
    uint64_t hold_pause_until_ms;
    /* Whether the held press has already struck. */
    bool hold_struck;
    /* Last `view->player.plants_felled` observed by `dig_step`, once initialized. */
    bool seen_felled_init;
    uint64_t seen_plants_felled;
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

/* The player asks to break or place at what it was last shown to look at; the next step takes it up. */
void dig_want(Dig *dig, DigAct act);

/* The player's break button goes down or up. A fresh press strikes at once (clearing any post-break hold
   pause) and repeats while held; releasing ends the held press without dropping an unspent click. */
void dig_break_press(Dig *dig, bool down);

/* The buttons are the player's no more, as when a panel takes the input or the window loses its focus: the held press
   ends, and what it or a click asked to break or place that no input has carried yet, waiting in `walk` too, is
   dropped. What waits for a scripted player is its script's, and stays. */
void dig_cancel(Dig *dig, Walk *walk);

/* The walk's step of a player that builds (walk_step, whose arguments follow). The build asked for goes first, at
   what the last step's aim allows and along that aim's look, placing the content's block, so that this step's
   input carries it; the walk then turns and moves the player, and the aim is found again from there, for the
   frame about to be drawn. A player that turns as it clicks thus builds at what it clicked on, and never sees a
   block marked that it no longer looks at. Call while a session holds the world and the server has said where
   the player is. False when the core gives an error, which it says on stderr. */
bool dig_step(Dig *dig, Walk *walk, MorkCore *core, const MorkView *view, const MorkContent *content, Turn asked,
              float dt, uint64_t now_ms);

/* The step while the player is not in the world: it aims at nothing, and what it asked for then
   is dropped, so that a click made before it stands somewhere breaks nothing once it does. */
void dig_rest(Dig *dig);

#endif
