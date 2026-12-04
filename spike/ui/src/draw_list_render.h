#ifndef DRAW_LIST_RENDER_H
#define DRAW_LIST_RENDER_H

#include <stdbool.h>
#include <stdint.h>

#include "draw_list.h"
#include "ui_event.h"

// Draws a draw list through Dear ImGui and reports what the player did to it. Every ImGui id
// comes from C: a window is named by its script's scope and its slot, an item by its node id, so
// ImGui never sees more windows than there are slots, nor an id a script chose.

enum { DRAW_INPUT_MAX_EVENTS = 16 };

// An item to find on screen, for injected input.
typedef struct DrawLocator {
    uint64_t id;
    bool found;
    float x, y;  // its centre in screen pixels
} DrawLocator;

typedef struct DrawInput {
    DrawLocator *locate;   // updated wherever drawn; may be NULL
    int locate_count;
    // What the player did this frame, in list order.
    UiEvent events[DRAW_INPUT_MAX_EVENTS];
    int event_count;
    int events_dropped;
} DrawInput;

// Draws `list`, its windows named apart from other scopes' by `scope`. A disabled list is greyed
// out and reports nothing.
void draw_list_render(const DrawList *list, unsigned scope, bool disabled, DrawInput *input);

#endif
