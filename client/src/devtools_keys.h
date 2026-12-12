#ifndef MORK_CLIENT_DEVTOOLS_KEYS_H
#define MORK_CLIENT_DEVTOOLS_KEYS_H

#include <stdint.h>

#include "mork_core.h"
#include "ui_draw_list.h"

/* Routes keyboard events for the devtools panel against its live state: the devtools key opens and
   closes the panel while the player is in the world, Escape closes it while open, and each tool's
   key raises its tool intent while open. Tool keys are live only while the panel is open, so they
   may overlap game bindings (the walk, the kit); while closed, every tool key passes through
   untouched. A tool the server does not admit still claims its key while open and asks for
   nothing. */

/* The accepted tool presses kept between two updates, which hand on one a frame. A press that finds
   the queue full is dropped: the earlier presses were made first and keep their order. */
constexpr uint32_t DEVTOOLS_KEYS_PENDING = 8;

typedef struct DevtoolsKeys {
    bool in_world;
    bool open;
    MorkModeAdmission admissions[MORK_MOVEMENT_MODES];
    UiAsk asked[DEVTOOLS_KEYS_PENDING];
    uint32_t asked_count;
} DevtoolsKeys;

/* Updates whether the player is in the world and the server's mode admissions for them; leaving
   the world closes the panel. `admissions` holds MORK_MOVEMENT_MODES entries while `in_world`,
   and may be nullptr otherwise. */
void devtools_keys_observe(DevtoolsKeys *keys, bool in_world, const MorkModeAdmission *admissions);

/* Handles a key event (down or up; `pressed` is a non-repeat key-down) against the live panel
   state. True when the panel claimed the key, which the rest of the client then leaves alone. */
bool devtools_keys_event(DevtoolsKeys *keys, const MorkDevtools *devtools, uint32_t devtools_key, uint32_t key_code,
                         bool pressed);

/* Takes the oldest tool intent accepted and not yet taken, or UI_INTENT_NONE when there is none or
   the player is no longer in the world (which drops them all, as soon as it is observed). An accepted intent survives the
   panel closing before the next frame as long as the player stays in the world. */
UiAsk devtools_keys_take(DevtoolsKeys *keys);

/* The one ask a frame hands on: the `rendered` action when there is one, else the oldest accepted
   key press. A rendered action leaves the key presses waiting, in order, for the frames after. */
UiAsk devtools_keys_arbitrate(DevtoolsKeys *keys, UiAsk rendered);

#endif
