#ifndef DRAW_LIST_RENDER_H
#define DRAW_LIST_RENDER_H

#include <stdbool.h>
#include <stdint.h>

#include "draw_list.h"
#include "ui_event.h"

// Draws a draw list through Dear ImGui and reports what the player did to it. Every ImGui id
// comes from C: a window is named by its script's scope and its slot, an item by its node id, so
// ImGui never sees more windows than there are slots, nor an id a script chose.

enum { DRAW_INPUT_MAX_EVENTS = 16, DRAW_INPUT_MAX_PANES_ROOMS = 8 };

// What the player has typed into an :input, which ImGui edits in place across frames.
typedef struct DrawText {
    uint64_t id;  // the input's node, or 0 for a free one
    char text[UI_EVENT_MAX_TEXT];
} DrawText;

// How much a :panes took beyond its panes' height when last drawn: its table's edges and its
// footer, which its panes leave room for.
typedef struct DrawPanesRoom {
    uint64_t id;  // the :panes' node, or 0 for a free one
    float below;
} DrawPanesRoom;

// An item to find on screen, for injected input: a node, or one cell of an item grid.
typedef struct DrawLocator {
    uint64_t id;
    int cell_x, cell_y;  // the cell, or -1 for the node itself
    bool found;
    float x, y;          // its centre in screen pixels
} DrawLocator;

typedef struct DrawInput {
    DrawLocator *locate;   // updated wherever drawn; may be NULL
    int locate_count;
    // What the player did this frame, in list order.
    UiEvent events[DRAW_INPUT_MAX_EVENTS];
    int event_count;
    int events_dropped;
    // A drag from this list, across frames: what it started from, and how its item is held.
    uint64_t drag_source;
    bool drag_rotated;
    int32_t drag_count;
    // The texts of the list's inputs; an input's is let go once the list no longer has it.
    DrawText texts[DRAW_LIST_MAX_INPUTS];
    // What the panes leave room for; past the most, the oldest is forgotten.
    DrawPanesRoom panes_rooms[DRAW_INPUT_MAX_PANES_ROOMS];
    int panes_room_next;
    // This frame's judging of where a dragged item would land, through the core.
    int64_t preview_ns;
    int previews;
} DrawInput;

// Draws `list`, its windows named apart from other scopes' by `scope`. A disabled list is greyed
// out and reports nothing.
void draw_list_render(const DrawList *list, unsigned scope, bool disabled, DrawInput *input);

#endif
