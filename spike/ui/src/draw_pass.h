#ifndef DRAW_PASS_H
#define DRAW_PASS_H

// The draw list renderer's insides, shared by its parts: the walk over commands
// (draw_list_render.c), the item slot (draw_slot.c) and the items with places (draw_item.c).

#include <stdbool.h>

#include "draw_list_render.h"
#include "mork_ui_core.h"

// The item grid being drawn: where it is, and which item covers each cell, by its command's
// index plus one, as the core's rules read cells.
typedef struct GridPass {
    uint64_t id;
    float origin[2];   // its top-left on screen
    float cell;        // a cell's side, in pixels
    int width, height;
    bool droppable;
    uint32_t cells[DRAW_LIST_MAX_GRID_SIDE * DRAW_LIST_MAX_GRID_SIDE];
} GridPass;

// The pile being drawn: its rows' stacks, as the core reads a heap, and where each row lies.
typedef struct PilePass {
    uint64_t id;
    bool droppable;
    float left, width;  // on screen
    int capacity, count;
    const char *note;   // the free row's text
    uint32_t note_length;
    int drawn;                             // the rows drawn so far
    uint64_t entries[DRAW_LIST_MAX_ROWS];  // each row's node
    MorkStack rows[DRAW_LIST_MAX_ROWS];
    float tops[DRAW_LIST_MAX_ROWS + 1];    // each drawn row's top, then the free row's
} PilePass;

// A :panes being drawn: where it began and how tall its panes are, to measure what it takes
// beyond them.
typedef struct PanesPass {
    uint64_t id;
    float top, height;
    bool footed;  // its panes are drawn and its footer is being
} PanesPass;

typedef struct DrawPass {
    const DrawList *list;
    bool disabled;
    DrawInput *input;
    bool item_hovered;  // the last slot or button, for the tooltip that follows it
    GridPass grid;
    PilePass pile;
    // The :panes being drawn, nested, each until its footer is drawn too.
    PanesPass panes[DRAW_LIST_MAX_DEPTH];
    int panes_count;
    // The tables open, which the build caps; drawing guards the cap again, as ImGui needs it.
    int tables;
    bool dragging_here; // a drag started from this list is under way
    bool ghost_drawn;   // a grid drew the dragged item where it would land
} DrawPass;

void draw_pass_event(DrawPass *pass, UiEventKind kind, uint64_t id, uint64_t target);
void draw_pass_drop(DrawPass *pass, uint64_t source, uint64_t target, UiDrop drop);
// Reports the clicks on the last item, which the command `id` drew: a click as it is let go, and
// a second click soon after as a double click, whose letting go is no click of its own.
void draw_pass_clicks(DrawPass *pass, uint64_t id, bool clicked);
// Notes where the last item is, if it is one being looked for.
void draw_pass_locate(DrawPass *pass, uint64_t id);
// Notes where the cells of the grid `id` are, if one of them is being looked for.
void draw_pass_locate_cells(DrawPass *pass, uint64_t id, float left, float top, float cell);

// A command's item, or a unique 1 by 1 one for a command without.
DrawItem draw_pass_item(const DrawPass *pass, const DrawCmd *cmd);
// Draws an item's face over the rectangle `min` to `max`: a coloured icon, its label, a count
// badge and a meter, as the command says.
void draw_pass_face(const DrawPass *pass, const DrawCmd *cmd, float min_x, float min_y, float max_x, float max_y,
                    bool hovered);
// Fades the rectangle `min` to `max` when the command is dimmed.
void draw_pass_dim(const DrawCmd *cmd, float min_x, float min_y, float max_x, float max_y);
// Makes the last item a drag source for the command's item, as much of it as `most` allows (half
// with Shift held); from the grid `grid` and its cell id `cell`, or 0 and 0.
void draw_pass_offer_drag(DrawPass *pass, const DrawCmd *cmd, uint64_t grid, uint32_t cell, float cell_size,
                          int32_t most);
// The ghost of the dragged item under the pointer, unless a grid drew it where it would land.
void draw_pass_free_ghost(const DrawPass *pass);

// What is dragged: the item, how much of it, and how it is held.
typedef struct DragPayload {
    uint64_t source;   // its node
    uint64_t grid;     // the grid it lies in, or 0
    uint32_t cell;     // its id in that grid's cells, or 0
    int32_t count;     // how many go
    int32_t whole;     // how many it holds
    DrawItem item;     // its footprint and stack, rotated as now held
    float cell_size;   // in pixels, for its ghost away from a grid
    uint32_t color;
    char label[DRAW_LIST_MAX_SLOT_LABEL + 1];
} DragPayload;

// The item being dragged, when one of ours is; NULL when none.
const DragPayload *draw_pass_dragged(void);
// The dragged item, when it is dropped on the last item or hovers it, which is then a drop
// target; NULL when not. `delivered` says whether it was let go.
const DragPayload *draw_pass_accept(bool *delivered);
void draw_pass_accept_end(void);
// The core's view of a dragged item's stack: its count, and the limit where it is to lie.
MorkStack draw_pass_moving(const DragPayload *payload, bool in_pile);

void draw_slot(DrawPass *pass, const DrawCmd *cmd);
void draw_item_grid_begin(DrawPass *pass, uint32_t index);
void draw_item_grid_end(DrawPass *pass);
void draw_grid_item(DrawPass *pass, uint32_t index);
void draw_pile_begin(DrawPass *pass, uint32_t index);
void draw_pile_end(DrawPass *pass);
void draw_pile_entry(DrawPass *pass, const DrawCmd *cmd);

#endif
