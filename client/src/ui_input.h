#ifndef MORK_CLIENT_UI_INPUT_H
#define MORK_CLIENT_UI_INPUT_H

#include <stdint.h>

#include "devtools_keys.h"
#include "mork_core.h"

/* The UI's outer input gate: combines the live devtools panel state with the last rendered frame's
   interactivity to decide whether the UI holds the player's input and where each event goes.
   Because the UI script renders asynchronously on its own thread, the rendered frame lags behind a
   key that opens or closes the devtools panel; a frame rendered while the panel was open must not
   keep holding input once the panel closes, while any other interactive window keeps holding it. */

typedef enum : uint8_t {
    UI_EVENT_PASS,     /* the UI did not take it: the rest of the client (play) gets it */
    UI_EVENT_DEVTOOLS, /* the devtools panel took it: neither Dear ImGui nor play sees it */
    UI_EVENT_IMGUI,    /* the UI holds input: Dear ImGui takes it, play does not */
} UiEventRoute;

typedef struct UiInput {
    DevtoolsKeys devtools;
    /* Whether the last rendered frame held an enabled control, and whether that frame's draw list
       was built for an open devtools panel. */
    bool rendered_interactive;
    bool rendered_devtools_open;
} UiInput;

/* Updates the gate's view of the last rendered frame. */
void ui_input_rendered(UiInput *input, bool interactive, bool devtools_open);

/* Whether the player's input is the UI's: while the devtools panel is live-open, or while the last
   rendered frame holds an interactive control that did not come from an open devtools panel. */
bool ui_input_holds(const UiInput *input);

/* Routes one event: `is_key` is true for key-down and key-up events, `key_code` its sokol code,
   `pressed` true for a non-repeat key-down. Non-key events pass `is_key = false`. */
UiEventRoute ui_input_event(UiInput *input, const MorkDevtools *devtools, uint32_t devtools_key, bool is_key,
                            uint32_t key_code, bool pressed);

#endif
