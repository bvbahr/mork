#ifndef DRAW_LIST_RENDER_H
#define DRAW_LIST_RENDER_H

#include <stdbool.h>
#include <stdint.h>

#include "draw_list.h"

// Draws a draw list through Dear ImGui and reports the clicks it got. Every ImGui id comes from
// C: a window is named by its slot, a button by its node id, so ImGui never sees more windows
// than there are slots, nor an id a script chose.

enum { DRAW_INPUT_MAX_CLICKS = 16 };

typedef struct DrawInput {
    // A button to find on screen, for injected input.
    bool locate;
    uint64_t locate_id;
    bool located;
    float located_x, located_y;  // its centre in screen pixels
    // The ids of buttons clicked this frame, in list order.
    uint64_t clicks[DRAW_INPUT_MAX_CLICKS];
    int click_count;
    int clicks_dropped;
} DrawInput;

// Draws `list`; a disabled list is greyed out and takes no clicks.
void draw_list_render(const DrawList *list, bool disabled, DrawInput *input);

#endif
