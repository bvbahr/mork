#ifndef MORK_CLIENT_PANELS_H
#define MORK_CLIENT_PANELS_H

#include <stdint.h>

#include "mork_core.h"
#include "ui_draw_list.h"

/* The client's one record of which panel the player has open as they play, at most one at a time:
   the devtools panel or the view settings pane. Each has a key of its own that opens and closes it
   while the player is in the world, the other's key opens that one in its place, and Escape closes
   whichever is open. A tool's key raises its tool intent while the devtools panel is open. Tool keys
   are live only then, so they may overlap game bindings (the walk, the kit); otherwise every tool key
   passes through untouched. A tool the server does not admit still claims its key while the panel is
   open and asks for nothing. */

/* The accepted tool presses kept between two updates, which hand on one a frame. A press that finds
   the queue full is dropped: the earlier presses were made first and keep their order. */
constexpr uint32_t PANELS_PENDING = 8;

/* The keys that open and close the panels, from the client's content. */
typedef struct PanelKeys {
    uint32_t devtools;
    uint32_t view_settings;
} PanelKeys;

typedef struct Panels {
    bool in_world;
    Panel open;
    /* Whether the view settings pane has closed since panels_take_view_closed last said so. */
    bool view_closed;
    MorkModeAdmission admissions[MORK_MOVEMENT_MODES];
    UiAsk asked[PANELS_PENDING];
    uint32_t asked_count;
} Panels;

/* Updates whether the player is in the world and the server's mode admissions for them; leaving
   the world closes the panel. `admissions` holds MORK_MOVEMENT_MODES entries while `in_world`,
   and may be nullptr otherwise. */
void panels_observe(Panels *panels, bool in_world, const MorkModeAdmission *admissions);

/* Handles a key event (down or up; `pressed` is a non-repeat key-down) against the live panel
   state. The devtools key and the tools' keys are the devtools panel's only while content has
   devtools on. True when a panel claimed the key, which the rest of the client then leaves alone. */
bool panels_event(Panels *panels, const MorkDevtools *devtools, PanelKeys keys, uint32_t key_code, bool pressed);

/* Closes whichever panel is open. */
void panels_close(Panels *panels);

/* Whether the view settings pane has closed, by its key, Escape, the devtools key, leaving the world
   or panels_close, since this was last asked: the client then keeps the player's choice. */
bool panels_take_view_closed(Panels *panels);

/* Takes the oldest tool intent accepted and not yet taken, or UI_INTENT_NONE when there is none or
   the player is no longer in the world (which drops them all, as soon as it is observed). An accepted
   intent survives the panel closing before the next frame as long as the player stays in the world. */
UiAsk panels_take(Panels *panels);

/* The one ask a frame hands on: the `rendered` action when there is one, else the oldest accepted
   key press. A rendered action leaves the key presses waiting, in order, for the frames after. */
UiAsk panels_arbitrate(Panels *panels, UiAsk rendered);

#endif
