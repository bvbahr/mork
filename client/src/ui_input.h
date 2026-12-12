#ifndef MORK_CLIENT_UI_INPUT_H
#define MORK_CLIENT_UI_INPUT_H

#include <stdint.h>

#include "devtools_keys.h"
#include "mork_core.h"

/* The UI's outer input gate: combines the live devtools panel state with the last rendered draw
   list's panel state and interactivity to decide whether the UI holds the player's input, where
   each event goes, and when Dear ImGui's focus changes. Because the UI script renders
   asynchronously on its own thread, a draw list built for another panel state is stale and inert
   until one built for the live state arrives: Dear ImGui receives no input events for it, its
   controls are drawn disabled, and it holds no input of its own. */

typedef enum : uint8_t {
    UI_EVENT_PASS,     /* the UI did not take it: the rest of the client (play) gets it */
    UI_EVENT_DEVTOOLS, /* the devtools panel took it: neither Dear ImGui nor play sees it */
    UI_EVENT_HELD,     /* the panel is live-open while the list is stale: held from play and Dear ImGui */
    UI_EVENT_IMGUI,    /* the list is current and holds input: Dear ImGui takes it, play does not */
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
    /* The panel state the last rendered draw list was built for, and whether it was interactive. */
    bool rendered_devtools_open;
    bool rendered_interactive;
    /* Whether Dear ImGui last held input focus. */
    bool imgui_focused;
} UiInput;

/* Updates the gate's view of the last rendered draw list. */
void ui_input_rendered(UiInput *input, bool devtools_open, bool interactive);

/* Whether a draw list built for `list_devtools_open` disagrees with the live panel state. */
bool ui_input_list_stale(const UiInput *input, bool list_devtools_open);

/* Whether the last rendered draw list disagrees with the live panel state. */
bool ui_input_stale(const UiInput *input);

/* Whether the player's input is the UI's: while the devtools panel is live-open, or while the last
   rendered draw list is current and interactive. */
bool ui_input_holds(const UiInput *input);

/* Synchronizes Dear ImGui's focus state with whether Dear ImGui actively takes input (current list
   and UI holding input) and returns any change. */
UiFocusChange ui_input_sync_focus(UiInput *input);

/* Routes one event: `is_key` is true for key-down and key-up events, `key_code` its sokol code,
   `pressed` true for a non-repeat key-down. Non-key events pass `is_key = false`. Reports any live
   focus change caused by the event so the caller updates Dear ImGui immediately. */
UiInputAction ui_input_event(UiInput *input, const MorkDevtools *devtools, uint32_t devtools_key, bool is_key,
                             uint32_t key_code, bool pressed);

#endif
