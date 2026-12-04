// Items that lie somewhere: an item grid with its items, and a pile with its rows. While an item
// is dragged over either, the render thread asks the core where it would land and draws the answer
// at once: green where it fits, red where it does not, amber with the count where it joins a
// stack. The script hears of it only when the item is let go.
#include <math.h>
#include <stdio.h>
#include <string.h>

#include "cimgui.h"
#include "clocks.h"
#include "draw_pass.h"

#define RGBA(r, g, b, a) ((uint32_t)(r) | (uint32_t)(g) << 8 | (uint32_t)(b) << 16 | (uint32_t)(a) << 24)

static const uint32_t CELL_FILL = RGBA(28, 30, 35, 255);
static const uint32_t CELL_LINE = RGBA(52, 55, 63, 255);
static const uint32_t MISPLACED = RGBA(230, 70, 60, 255);
static const uint32_t CARRIED = RGBA(28, 30, 35, 170);
static const uint32_t TEXT = RGBA(230, 230, 236, 255);
static const uint32_t TEXT_DIM = RGBA(150, 152, 162, 255);
static const uint32_t ROW_HOVERED = RGBA(60, 64, 74, 255);
static const uint32_t ROW_SELECTED = RGBA(96, 80, 40, 255);
static const float ROW_PAD = 4.0f;

typedef struct Shade {
    uint32_t fill, line;
} Shade;
static const Shade FITS = {RGBA(80, 200, 110, 70), RGBA(90, 220, 120, 230)};
static const Shade BLOCKED = {RGBA(220, 70, 60, 70), RGBA(240, 80, 70, 230)};
static const Shade JOINS = {RGBA(240, 180, 60, 80), RGBA(250, 190, 70, 240)};

// A cell's side for the ghost of what is taken off a pile.
static const float PILE_GHOST_CELL = 40.0f;

static ImVec2 at(ImVec2 origin, float x, float y) {
    return (ImVec2){origin.x + x, origin.y + y};
}

static int across(const DrawItem *item) {
    return item->rotated ? item->h : item->w;
}

static int down(const DrawItem *item) {
    return item->rotated ? item->w : item->h;
}

// --- the grid ---------------------------------------------------------------------------------

static ImVec2 cell_at(const GridPass *grid, int x, int y) {
    return (ImVec2){grid->origin[0] + (float)x * grid->cell, grid->origin[1] + (float)y * grid->cell};
}

void draw_item_grid_begin(DrawPass *pass, uint32_t index) {
    const DrawCmd *cmd = &pass->list->cmds[index];
    GridPass *grid = &pass->grid;
    ImVec2 origin = igGetCursorScreenPos();
    *grid = (GridPass){.id = cmd->id, .origin = {origin.x, origin.y}, .cell = (float)cmd->value, .width = (int)cmd->w,
                       .height = (int)cmd->h, .droppable = cmd->flags & DRAW_FLAG_DROPPABLE};
    // The cells, as the core sees them; an item that overlaps another is left out, and drawn so.
    for (uint32_t i = index + 1; i < cmd->end; i++) {
        const DrawCmd *child = &pass->list->cmds[i];
        if (child->op == DRAW_TOOLTIP || child->op == DRAW_MENU) {
            i = child->end;
        } else if (child->op == DRAW_ITEM) {
            DrawItem item = draw_pass_item(pass, child);
            mork_inv_place(grid->cells, grid->width * grid->height, grid->width, i + 1, item.x, item.y, item.w, item.h,
                           item.rotated);
        }
    }
    igBeginGroup();
    ImDrawList *dl = igGetWindowDrawList();
    for (int y = 0; y < grid->height; y++) {
        for (int x = 0; x < grid->width; x++) {
            ImVec2 min = cell_at(grid, x, y);
            ImDrawList_AddRectFilled(dl, at(min, 1.0f, 1.0f), at(min, grid->cell - 1.0f, grid->cell - 1.0f), CELL_FILL);
            ImDrawList_AddRect(dl, min, at(min, grid->cell, grid->cell), CELL_LINE);
        }
    }
}

void draw_grid_item(DrawPass *pass, uint32_t index) {
    const DrawCmd *cmd = &pass->list->cmds[index];
    const GridPass *grid = &pass->grid;
    DrawItem item = draw_pass_item(pass, cmd);
    ImVec2 min = cell_at(grid, item.x, item.y);
    ImVec2 size = {(float)across(&item) * grid->cell, (float)down(&item) * grid->cell};
    igSetCursorScreenPos(min);
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    bool clicked = igInvisibleButton("##item", size, ImGuiButtonFlags_EnableNav);
    bool hovered = igIsItemHovered(0);
    pass->item_hovered = hovered;
    ImDrawList *dl = igGetWindowDrawList();
    ImVec2 max = at(min, size.x, size.y);
    draw_pass_face(pass, cmd, min.x + 1.0f, min.y + 1.0f, max.x - 1.0f, max.y - 1.0f, hovered && !pass->disabled);
    // What is being carried off is drawn faint where it lay.
    if (pass->input->drag_source == cmd->id && draw_pass_dragged()) ImDrawList_AddRectFilledEx(dl, min, max, CARRIED, 4.0f, 0);
    if (grid->cells[item.y * grid->width + item.x] != index + 1) ImDrawList_AddRectEx(dl, min, max, MISPLACED, 4.0f, 2.0f, 0);
    draw_pass_locate(pass, cmd->id);
    if (!pass->disabled) {
        if (cmd->flags & DRAW_FLAG_DRAGGABLE) draw_pass_offer_drag(pass, cmd, grid->id, index + 1, grid->cell, INT32_MAX);
        if (cmd->flags & DRAW_FLAG_MENU) igOpenPopupOnItemClick("##menu", ImGuiPopupFlags_MouseButtonRight);
        draw_pass_clicks(pass, cmd->id, clicked);
    }
    igPopID();
}

// Where the dragged item would land in the grid and what it would do there.
typedef struct Landing {
    int32_t verdict;   // MorkDrop, or a refusal's code
    int x, y, across, down;
    int32_t joins;
} Landing;

// The stack of the item covering cell `value`, as the core reads it; false for none or a unique one.
static bool stack_in_cell(const DrawPass *pass, uint32_t value, MorkStack *stack, DrawItem *item) {
    if (value == 0) return false;
    const DrawCmd *cmd = &pass->list->cmds[value - 1];
    *item = draw_pass_item(pass, cmd);
    *stack = (MorkStack){.kind = item->kind, .count = cmd->value > 0 ? cmd->value : 1, .limit = item->limit};
    return true;
}

static Landing judge(const DrawPass *pass, const DragPayload *payload, ImVec2 mouse) {
    const GridPass *grid = &pass->grid;
    const DrawItem *held = &payload->item;
    int len = grid->width * grid->height;
    float fx = (mouse.x - grid->origin[0]) / grid->cell, fy = (mouse.y - grid->origin[1]) / grid->cell;
    int cx = (int)floorf(fx), cy = (int)floorf(fy);
    MorkStack moving = draw_pass_moving(payload, false), under;
    DrawItem lying;
    // Its own cells do not stand in the way of a whole item moving within its grid.
    uint32_t id = payload->grid == grid->id && payload->count == payload->whole ? payload->cell : 0;
    Landing landing;
    // Held over a stack of its kind, it joins that stack.
    uint32_t pointed = cx >= 0 && cy >= 0 && cx < grid->width && cy < grid->height ? grid->cells[cy * grid->width + cx] : 0;
    if (pointed != payload->cell && stack_in_cell(pass, pointed, &under, &lying) && held->kind != 0 && lying.kind == held->kind) {
        landing = (Landing){.x = lying.x, .y = lying.y, .across = across(&lying), .down = down(&lying)};
        landing.verdict = mork_stack_preview_drop(grid->cells, len, grid->width, id, lying.x, lying.y, held->w, held->h,
                                                  held->rotated, &moving, &under, &landing.joins);
        if (landing.verdict == MorkDrop_Merge) return landing;
    }
    // Else it lies where it is held, centred on the pointer.
    int64_t left, top;
    int32_t x, y, w, h;
    int32_t centred = mork_inv_centered((int64_t)((double)fx * MORK_COORDINATE_UNIT), (int64_t)((double)fy * MORK_COORDINATE_UNIT),
                                        held->w, held->h, held->rotated, &left, &top, &x, &y, &w, &h);
    if (centred < 0) return (Landing){.verdict = centred};
    uint32_t corner = x >= 0 && y >= 0 && x < grid->width && y < grid->height ? grid->cells[y * grid->width + x] : 0;
    bool has_under = corner != payload->cell && stack_in_cell(pass, corner, &under, &lying);
    landing = (Landing){.x = x, .y = y, .across = w, .down = h};
    landing.verdict = mork_stack_preview_drop(grid->cells, len, grid->width, id, x, y, held->w, held->h, held->rotated,
                                              &moving, has_under ? &under : NULL, &landing.joins);
    return landing;
}

static void draw_landing(const DrawPass *pass, const DragPayload *payload, const Landing *landing) {
    const GridPass *grid = &pass->grid;
    const Shade *shade = landing->verdict < 0 ? &BLOCKED : landing->verdict == MorkDrop_Merge ? &JOINS : &FITS;
    ImDrawList *dl = igGetWindowDrawList();
    ImVec2 min = cell_at(grid, landing->x, landing->y);
    ImVec2 max = at(min, (float)landing->across * grid->cell, (float)landing->down * grid->cell);
    ImVec2 lo = cell_at(grid, 0, 0), hi = cell_at(grid, grid->width, grid->height);
    ImDrawList_PushClipRect(dl, lo, hi, true);
    ImDrawList_AddRectFilledEx(dl, min, max, shade->fill, 4.0f, 0);
    ImDrawList_AddRectEx(dl, min, max, shade->line, 4.0f, 2.0f, 0);
    char text[32];
    int length = landing->verdict == MorkDrop_Merge ? snprintf(text, sizeof text, "+%d", (int)landing->joins)
                                                    : snprintf(text, sizeof text, "%s", payload->label);
    ImDrawList_AddTextEx(dl, at(min, 4.0f, 3.0f), TEXT, text, text + length);
    ImDrawList_PopClipRect(dl);
}

void draw_item_grid_end(DrawPass *pass) {
    const GridPass *grid = &pass->grid;
    // The whole grid, as one item: what holds it lays it out, and it takes the drops.
    igSetCursorScreenPos((ImVec2){grid->origin[0], grid->origin[1]});
    igDummy((ImVec2){(float)grid->width * grid->cell, (float)grid->height * grid->cell});
    draw_pass_locate_cells(pass, grid->id, grid->origin[0], grid->origin[1], grid->cell);
    bool delivered;
    const DragPayload *payload = grid->droppable && !pass->disabled ? draw_pass_accept(&delivered) : NULL;
    if (payload) {
        int64_t start = clock_wall_ns();
        Landing landing = judge(pass, payload, igGetMousePos());
        pass->input->preview_ns += clock_wall_ns() - start;
        pass->input->previews++;
        draw_landing(pass, payload, &landing);
        pass->ghost_drawn = true;
        if (delivered && landing.verdict >= 0) {
            UiDrop drop = {.count = payload->count, .place = UI_DROP_IN_GRID, .x = (int8_t)landing.x,
                           .y = (int8_t)landing.y, .rotated = payload->item.rotated};
            draw_pass_drop(pass, payload->source, grid->id, drop);
        }
        draw_pass_accept_end();
    }
    igEndGroup();
}

// --- the pile ---------------------------------------------------------------------------------

void draw_pile_begin(DrawPass *pass, uint32_t index) {
    const DrawCmd *cmd = &pass->list->cmds[index];
    PilePass *pile = &pass->pile;
    ImVec2 origin = igGetCursorScreenPos();
    *pile = (PilePass){.id = cmd->id, .droppable = cmd->flags & DRAW_FLAG_DROPPABLE, .left = origin.x,
                       .width = cmd->w > 0.0f ? cmd->w : igGetContentRegionAvail().x, .capacity = cmd->value};
    // The rows, as the core reads a heap: each a stack held to its kind's pile limit.
    for (uint32_t i = index + 1; i < cmd->end; i++) {
        const DrawCmd *child = &pass->list->cmds[i];
        if (child->op == DRAW_TOOLTIP || child->op == DRAW_MENU) {
            i = child->end;
        } else if (child->op == DRAW_ENTRY && pile->count < DRAW_LIST_MAX_ROWS) {
            DrawItem item = draw_pass_item(pass, child);
            pile->entries[pile->count] = child->id;
            pile->rows[pile->count++] = (MorkStack){.kind = item.kind, .count = child->value > 0 ? child->value : 1,
                                                     .limit = item.pile};
        }
    }
    igBeginGroup();
}

static float row_height(void) {
    return igGetTextLineHeight() + 2.0f * ROW_PAD;
}

void draw_pile_entry(DrawPass *pass, const DrawCmd *cmd) {
    PilePass *pile = &pass->pile;
    ImVec2 min = igGetCursorScreenPos();
    float height = row_height();
    ImVec2 max = at(min, pile->width, height);
    if (pile->drawn < pile->count) pile->tops[pile->drawn++] = min.y;
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    bool clicked = igInvisibleButton("##entry", (ImVec2){pile->width, height}, ImGuiButtonFlags_EnableNav);
    bool hovered = igIsItemHovered(0);
    pass->item_hovered = hovered;
    ImDrawList *dl = igGetWindowDrawList();
    bool selected = cmd->flags & DRAW_FLAG_SELECTED;
    if (selected || (hovered && !pass->disabled)) ImDrawList_AddRectFilledEx(dl, min, max, selected ? ROW_SELECTED : ROW_HOVERED, 3.0f, 0);
    // A chip of its colour, as a grid draws its icon; the count goes at the row's right.
    ImVec2 chip = at(min, ROW_PAD, ROW_PAD);
    float side = height - 2.0f * ROW_PAD;
    ImDrawList_AddRectFilledEx(dl, chip, at(chip, side, side), cmd->flags & DRAW_FLAG_FILLED ? cmd->color : CELL_LINE, 3.0f, 0);
    const char *label = pass->list->text + cmd->text;
    ImDrawList_AddTextEx(dl, at(min, height + 6.0f, ROW_PAD), TEXT, label, label + cmd->length);
    if (cmd->value > 1) {
        char count[16];
        int length = snprintf(count, sizeof count, "%d", (int)cmd->value);
        float across = igCalcTextSizeEx(count, count + length, false, -1.0f).x;
        ImDrawList_AddTextEx(dl, (ImVec2){max.x - across - 6.0f, min.y + ROW_PAD}, TEXT_DIM, count, count + length);
    }
    if (pass->input->drag_source == cmd->id && draw_pass_dragged()) ImDrawList_AddRectFilledEx(dl, min, max, CARRIED, 3.0f, 0);
    draw_pass_dim(cmd, min.x, min.y, max.x, max.y);
    draw_pass_locate(pass, cmd->id);
    if (!pass->disabled) {
        // A hand takes off a pile what one stack of it holds.
        if (cmd->flags & DRAW_FLAG_DRAGGABLE) draw_pass_offer_drag(pass, cmd, 0, 0, PILE_GHOST_CELL, draw_pass_item(pass, cmd).limit);
        if (cmd->flags & DRAW_FLAG_MENU) igOpenPopupOnItemClick("##menu", ImGuiPopupFlags_MouseButtonRight);
        draw_pass_clicks(pass, cmd->id, clicked);
    }
    igPopID();
}

// Whether the dragged item is one of the pile's own rows, which has nowhere in it to go.
static bool from_pile(const PilePass *pile, uint64_t source) {
    for (int i = 0; i < pile->count; i++) {
        if (pile->entries[i] == source) return true;
    }
    return false;
}

// Shades where the dragged item would go: the row it joins, the free row, or the whole pile when
// it does not go in.
static void draw_pile_landing(const PilePass *pile, int32_t verdict, int32_t row, int32_t joins, ImVec2 min, ImVec2 max) {
    ImDrawList *dl = igGetWindowDrawList();
    const Shade *shade = verdict < 0 ? &BLOCKED : verdict == MorkDrop_Merge ? &JOINS : &FITS;
    if (verdict >= 0) {
        min.y = pile->tops[row];
        max.y = min.y + row_height();
    }
    ImDrawList_AddRectFilledEx(dl, min, max, shade->fill, 3.0f, 0);
    ImDrawList_AddRectEx(dl, min, max, shade->line, 3.0f, 2.0f, 0);
    if (verdict != MorkDrop_Merge) return;
    char text[16];
    int length = snprintf(text, sizeof text, "+%d", (int)joins);
    float across = igCalcTextSizeEx(text, text + length, false, -1.0f).x;
    ImDrawList_AddTextEx(dl, (ImVec2){min.x + pile->width * 0.5f - across * 0.5f, min.y + ROW_PAD}, JOINS.line, text,
                         text + length);
}

void draw_pile_end(DrawPass *pass) {
    PilePass *pile = &pass->pile;
    // The free row, where what does not join a row lies; it is also where an empty pile is.
    ImVec2 free_at = igGetCursorScreenPos();
    pile->tops[pile->drawn] = free_at.y;
    char note[48];
    int length = pile->count < pile->capacity
                   ? snprintf(note, sizeof note, "%d of %d rows free", pile->capacity - pile->count, pile->capacity)
                   : snprintf(note, sizeof note, "no room for another row");
    igDummy((ImVec2){pile->width, row_height()});
    ImDrawList *dl = igGetWindowDrawList();
    ImDrawList_AddRectEx(dl, free_at, at(free_at, pile->width, row_height()), CELL_LINE, 3.0f, 1.0f, 0);
    ImDrawList_AddTextEx(dl, at(free_at, 8.0f, ROW_PAD), TEXT_DIM, note, note + length);
    igEndGroup();
    // The whole pile, as one item: it takes the drops.
    draw_pass_locate(pass, pile->id);
    bool delivered;
    const DragPayload *payload = pile->droppable && !pass->disabled ? draw_pass_accept(&delivered) : NULL;
    if (!payload) return;
    if (!from_pile(pile, payload->source)) {
        MorkStack moving = draw_pass_moving(payload, true);
        int32_t row = 0, joins = 0;
        int64_t start = clock_wall_ns();
        int32_t verdict = mork_heap_preview(pile->rows, pile->count, pile->capacity, &moving, &row, &joins);
        pass->input->preview_ns += clock_wall_ns() - start;
        pass->input->previews++;
        draw_pile_landing(pile, verdict, row, joins, igGetItemRectMin(), igGetItemRectMax());
        if (delivered && verdict >= 0) {
            draw_pass_drop(pass, payload->source, pile->id, (UiDrop){.count = payload->count, .place = UI_DROP_ON_PILE});
        }
    }
    draw_pass_accept_end();
}
