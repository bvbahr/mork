#ifndef DRAW_PASS_H
#define DRAW_PASS_H

// The draw list renderer's insides, shared by its parts: the walk over commands
// (draw_list_render.c) and the item slot (draw_slot.c).

#include <stdbool.h>

#include "draw_list_render.h"

typedef struct DrawPass {
    const DrawList *list;
    bool disabled;
    DrawInput *input;
    bool item_hovered;  // the last slot or button, for the tooltip that follows it
} DrawPass;

void draw_pass_event(DrawPass *pass, UiEventKind kind, uint64_t id, uint64_t target);
// Notes where the last item is, if it is one being looked for.
void draw_pass_locate(DrawPass *pass, uint64_t id);

void draw_slot(DrawPass *pass, const DrawCmd *cmd);

#endif
