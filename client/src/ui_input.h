#ifndef MORK_CLIENT_UI_INPUT_H
#define MORK_CLIENT_UI_INPUT_H

#include <stdint.h>

#include "devtools_keys.h"
#include "mork_core.h"

/* The UI's outer input gate: combines the live devtools panel state with the last rendered frame's
   non-panel interactivity to decide whether the UI holds the player's input, where each event goes,
   and when Dear ImGui's focus changes. Because the UI script renders asynchronously on its own
   thread, the rendered frame lags behind a key that opens or closes the devtools panel; tool
   controls belong to the panel and stop holding input as soon as the panel closes, while any other
   interactive control keeps holding input across the panel closing. */

typedef enum : uint8_t {
    UI_EVENT_PASS,     /* the UI did not take it: the rest of the client (play) gets it */
    UI_EVENT_DEVTOOLS, /* the devtools panel took it: neither Dear ImGui nor play sees it */
    UI_EVENT_IMGUI,    /* the UI holds input: Dear ImGui takes it, play does not */
} UiEventRoute;

typedef enum : uint8_t {
    UI_FOCUS_NONE,
    UI_FOCUS_GAINED,
    UI_FOCUS_LOST,
} UiFocusChange;

typedef struct UiInputAction {
    UiEventRoute route;
    UiFocusChange focus;
} UiInputAction;

typedef struct UiInput {
    DevtoolsKeys devtools;
    /* Whether the last rendered frame held an enabled control outside the devtools panel (any
       control whose intent is not UI_INTENT_TOOL). */
    bool rendered_other_interactive;
    /* Whether Dear ImGui last held input focus. */
    bool imgui_focused;
} UiInput;

/* Updates the gate's view of the last rendered frame's non-panel interactivity. */
void ui_input_rendered(UiInput *input, bool other_interactive);

/* Whether the player's input is the UI's: while the devtools panel is live-open, or while the last
   rendered frame holds an interactive control outside the devtools panel. */
bool ui_input_holds(const UiInput *input);

/* Synchronizes Dear ImGui's focus state with ui_input_holds and returns any change. */
UiFocusChange ui_input_sync_focus(UiInput *input);

/* Routes one event: `is_key` is true for key-down and key-up events, `key_code` its sokol code,
   `pressed` true for a non-repeat key-down. Non-key events pass `is_key = false`. Reports any live
   focus change caused by the event so the caller updates Dear ImGui immediately. */
UiInputAction ui_input_event(UiInput *input, const MorkDevtools *devtools, uint32_t devtools_key, bool is_key,
                             uint32_t key_code, bool pressed);

#endif
