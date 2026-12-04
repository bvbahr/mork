// An item slot: a square the player can click, drag from, drop onto and right-click, drawn as a
// frame with a coloured icon, a short label, a count badge and a meter. The look is the render
// thread's; what each part shows is the script's. The face, and dragging, are shared with items
// that lie in grids and piles.
#include <stdio.h>
#include <string.h>

#include "cimgui.h"
#include "draw_pass.h"

// The drag-and-drop payload type: a DragPayload.
static const char PAYLOAD[] = "mork-item";

#define RGBA(r, g, b, a) ((uint32_t)(r) | (uint32_t)(g) << 8 | (uint32_t)(b) << 16 | (uint32_t)(a) << 24)

static const uint32_t BACKGROUND = RGBA(34, 36, 42, 255);
static const uint32_t FRAME = RGBA(72, 76, 86, 255);
static const uint32_t FRAME_HOVERED = RGBA(190, 196, 210, 255);
static const uint32_t FRAME_SELECTED = RGBA(240, 196, 80, 255);
static const uint32_t LABEL = RGBA(255, 255, 255, 255);
static const uint32_t LABEL_EMPTY = RGBA(110, 114, 124, 255);
static const uint32_t BADGE = RGBA(0, 0, 0, 170);
static const uint32_t METER_GOOD = RGBA(110, 200, 110, 255);
static const uint32_t METER_WORN = RGBA(230, 180, 60, 255);
static const uint32_t METER_BAD = RGBA(220, 80, 70, 255);
static const uint32_t GHOST = RGBA(200, 204, 214, 110);
static const float ROUNDING = 4.0f, ICON_INSET = 5.0f, METER_HEIGHT = 3.0f;

static ImVec2 at(ImVec2 origin, float x, float y) {
    return (ImVec2){origin.x + x, origin.y + y};
}

static uint32_t meter_color(float amount) {
    return amount > 0.6f ? METER_GOOD : amount > 0.3f ? METER_WORN : METER_BAD;
}

static void draw_count(ImDrawList *dl, ImVec2 max, int count) {
    char text[16];
    int length = snprintf(text, sizeof text, "%d", count);
    ImVec2 badge = igCalcTextSizeEx(text, text + length, false, -1.0f);
    ImVec2 corner = at(max, -badge.x - 4.0f, -badge.y - 4.0f);
    ImDrawList_AddRectFilledEx(dl, at(corner, -2.0f, 0.0f), at(max, -2.0f, -3.0f), BADGE, 3.0f, 0);
    ImDrawList_AddTextEx(dl, at(corner, 0.0f, -1.0f), LABEL, text, text + length);
}

static void draw_label(ImDrawList *dl, ImVec2 min, ImVec2 max, const char *label, size_t length, uint32_t color) {
    ImVec2 extent = igCalcTextSizeEx(label, label + length, false, -1.0f);
    float width = max.x - min.x, height = max.y - min.y;
    float x = extent.x < width ? (width - extent.x) * 0.5f : 2.0f;
    ImDrawList_AddTextEx(dl, at(min, x, (height - extent.y) * 0.5f), color, label, label + length);
}

void draw_pass_face(const DrawPass *pass, const DrawCmd *cmd, float min_x, float min_y, float max_x, float max_y,
                    bool hovered) {
    ImDrawList *dl = igGetWindowDrawList();
    ImVec2 min = {min_x, min_y}, max = {max_x, max_y};
    bool filled = cmd->flags & DRAW_FLAG_FILLED;
    ImDrawList_AddRectFilledEx(dl, min, max, BACKGROUND, ROUNDING, 0);
    if (filled) {
        ImDrawList_AddRectFilledEx(dl, at(min, ICON_INSET, ICON_INSET), at(max, -ICON_INSET, -ICON_INSET), cmd->color,
                                   ROUNDING, 0);
    }
    bool selected = cmd->flags & DRAW_FLAG_SELECTED;
    uint32_t frame = selected ? FRAME_SELECTED : hovered ? FRAME_HOVERED : FRAME;
    ImDrawList_AddRectEx(dl, min, max, frame, ROUNDING, selected ? 2.0f : 1.0f, 0);

    ImDrawList_PushClipRect(dl, min, max, true);
    draw_label(dl, min, max, pass->list->text + cmd->text, cmd->length, filled ? LABEL : LABEL_EMPTY);
    if (cmd->value > 1) draw_count(dl, max, cmd->value);
    if (cmd->flags & DRAW_FLAG_METER) {
        ImVec2 bottom = {min.x + 2.0f, max.y - METER_HEIGHT - 2.0f};
        ImDrawList_AddRectFilled(dl, bottom, at(bottom, (max.x - min.x - 4.0f) * cmd->amount, METER_HEIGHT),
                                 meter_color(cmd->amount));
    }
    ImDrawList_PopClipRect(dl);
}

// --- dragging ---------------------------------------------------------------------------------

DrawItem draw_pass_item(const DrawPass *pass, const DrawCmd *cmd) {
    return cmd->item ? pass->list->items[cmd->item - 1] : (DrawItem){.w = 1, .h = 1};
}

MorkStack draw_pass_moving(const DragPayload *payload, bool in_pile) {
    const DrawItem *item = &payload->item;
    return (MorkStack){.kind = item->kind, .count = payload->count, .limit = in_pile ? item->pile : item->limit};
}

void draw_pass_offer_drag(DrawPass *pass, const DrawCmd *cmd, uint64_t grid, uint32_t cell, float cell_size,
                          int32_t most) {
    if (!igBeginDragDropSource(ImGuiDragDropFlags_SourceNoPreviewTooltip)) return;
    DrawInput *input = pass->input;
    DrawItem item = draw_pass_item(pass, cmd);
    int32_t whole = cmd->value > 0 ? cmd->value : 1;
    if (input->drag_source != cmd->id) {
        // The drag starts: with all the item, as much as a hand takes, or half that with Shift.
        int32_t count = most < whole ? most : whole;
        input->drag_source = cmd->id;
        input->drag_rotated = item.rotated;
        input->drag_count = igGetIO()->KeyShift && count > 1 ? count / 2 : count;
    }
    if (igIsKeyPressedEx(ImGuiKey_R, false)) input->drag_rotated = !input->drag_rotated;
    item.rotated = input->drag_rotated;
    DragPayload payload = {.source = cmd->id, .grid = grid, .cell = cell, .count = input->drag_count,
                           .whole = whole, .item = item, .cell_size = cell_size, .color = cmd->color};
    snprintf(payload.label, sizeof payload.label, "%.*s", (int)cmd->length, pass->list->text + cmd->text);
    // Set every frame, so the rotation and the cell ids follow the latest list.
    igSetDragDropPayload(PAYLOAD, &payload, sizeof payload, ImGuiCond_Always);
    pass->dragging_here = true;
    igEndDragDropSource();
}

const DragPayload *draw_pass_dragged(void) {
    const ImGuiPayload *payload = igGetDragDropPayload();
    if (!payload || !ImGuiPayload_IsDataType(payload, PAYLOAD) || payload->DataSize != (int)sizeof(DragPayload)) {
        return NULL;
    }
    return payload->Data;
}

const DragPayload *draw_pass_accept(bool *delivered) {
    if (!igBeginDragDropTarget()) return NULL;
    const ImGuiPayload *payload =
        igAcceptDragDropPayload(PAYLOAD, ImGuiDragDropFlags_AcceptBeforeDelivery | ImGuiDragDropFlags_AcceptNoDrawDefaultRect);
    if (!payload || payload->DataSize != (int)sizeof(DragPayload)) {
        igEndDragDropTarget();
        return NULL;
    }
    *delivered = ImGuiPayload_IsDelivery(payload);
    return payload->Data;
}

void draw_pass_accept_end(void) {
    igEndDragDropTarget();
}

void draw_pass_free_ghost(const DrawPass *pass) {
    const DragPayload *payload = draw_pass_dragged();
    if (!pass->dragging_here || pass->ghost_drawn || !payload) return;
    ImDrawList *dl = igGetForegroundDrawList();
    const DrawItem *item = &payload->item;
    float across = (float)(item->rotated ? item->h : item->w) * payload->cell_size;
    float down = (float)(item->rotated ? item->w : item->h) * payload->cell_size;
    ImVec2 mouse = igGetMousePos();
    ImVec2 min = at(mouse, -across * 0.5f, -down * 0.5f), max = at(mouse, across * 0.5f, down * 0.5f);
    ImDrawList_AddRectFilledEx(dl, min, max, (payload->color & 0x00FFFFFFu) | 0xA0000000u, ROUNDING, 0);
    ImDrawList_AddRectEx(dl, min, max, GHOST, ROUNDING, 1.0f, 0);
    draw_label(dl, min, max, payload->label, strlen(payload->label), LABEL);
    if (payload->count > 1) draw_count(dl, max, payload->count);
}

// --- the slot ---------------------------------------------------------------------------------

static void accept_drop(DrawPass *pass, const DrawCmd *cmd) {
    bool delivered;
    const DragPayload *payload = draw_pass_accept(&delivered);
    if (!payload) return;
    if (delivered && payload->source != cmd->id) {
        draw_pass_drop(pass, payload->source, cmd->id, (UiDrop){.count = payload->count, .place = UI_DROP_ON_SLOT});
    }
    draw_pass_accept_end();
}

void draw_slot(DrawPass *pass, const DrawCmd *cmd) {
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    ImVec2 origin = igGetCursorScreenPos();
    bool clicked = igInvisibleButton("##slot", (ImVec2){cmd->w, cmd->w}, 0);
    bool hovered = igIsItemHovered(0);
    pass->item_hovered = hovered;
    draw_pass_face(pass, cmd, origin.x, origin.y, origin.x + cmd->w, origin.y + cmd->w, hovered && !pass->disabled);
    draw_pass_locate(pass, cmd->id);
    if (!pass->disabled) {
        DrawItem item = draw_pass_item(pass, cmd);
        int side = item.w > item.h ? item.w : item.h;
        if (cmd->flags & DRAW_FLAG_DRAGGABLE) draw_pass_offer_drag(pass, cmd, 0, 0, cmd->w / (float)side, INT32_MAX);
        if (cmd->flags & DRAW_FLAG_DROPPABLE) accept_drop(pass, cmd);
        if (cmd->flags & DRAW_FLAG_MENU) igOpenPopupOnItemClick("##menu", ImGuiPopupFlags_MouseButtonRight);
        if (clicked) draw_pass_event(pass, UI_EVENT_CLICK, cmd->id, 0);
    }
    igPopID();
}
