// An item slot: a square the player can click, drag from, drop onto and right-click, drawn as a
// frame with a coloured icon, a short label, a count badge and a meter. The look is the render
// thread's; what each part shows is the script's.
#include <stdio.h>
#include <string.h>

#include "cimgui.h"
#include "draw_pass.h"

// The drag-and-drop payload type; it carries the dragged slot's node id.
static const char PAYLOAD[] = "mork-slot";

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
static const float ROUNDING = 4.0f, ICON_INSET = 5.0f, METER_HEIGHT = 3.0f;

static ImVec2 at(ImVec2 origin, float x, float y) {
    return (ImVec2){origin.x + x, origin.y + y};
}

static uint32_t meter_color(float amount) {
    return amount > 0.6f ? METER_GOOD : amount > 0.3f ? METER_WORN : METER_BAD;
}

// Draws the slot's face with its top-left at `min`.
static void draw_face(const DrawPass *pass, const DrawCmd *cmd, ImVec2 min, bool hovered) {
    ImDrawList *dl = igGetWindowDrawList();
    float size = cmd->w;
    ImVec2 max = at(min, size, size);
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
    const char *label = pass->list->text + cmd->text;
    ImVec2 extent = igCalcTextSizeEx(label, label + cmd->length, false, -1.0f);
    float x = extent.x < size ? (size - extent.x) * 0.5f : 2.0f;
    ImDrawList_AddTextEx(dl, at(min, x, (size - extent.y) * 0.5f), filled ? LABEL : LABEL_EMPTY, label, label + cmd->length);
    if (cmd->value > 1) {
        char count[16];
        int length = snprintf(count, sizeof count, "%d", (int)cmd->value);
        ImVec2 badge = igCalcTextSizeEx(count, count + length, false, -1.0f);
        ImVec2 corner = at(max, -badge.x - 4.0f, -badge.y - 4.0f);
        ImDrawList_AddRectFilledEx(dl, at(corner, -2.0f, 0.0f), at(max, -2.0f, -3.0f), BADGE, 3.0f, 0);
        ImDrawList_AddTextEx(dl, at(corner, 0.0f, -1.0f), LABEL, count, count + length);
    }
    if (cmd->flags & DRAW_FLAG_METER) {
        ImVec2 bottom = at(min, 2.0f, size - METER_HEIGHT - 2.0f);
        ImDrawList_AddRectFilled(dl, bottom, at(bottom, (size - 4.0f) * cmd->amount, METER_HEIGHT), meter_color(cmd->amount));
    }
    ImDrawList_PopClipRect(dl);
}

static void offer_drag(const DrawPass *pass, const DrawCmd *cmd) {
    if (!igBeginDragDropSource(0)) return;
    igSetDragDropPayload(PAYLOAD, &cmd->id, sizeof cmd->id, ImGuiCond_Once);
    ImVec2 origin = igGetCursorScreenPos();
    igDummy((ImVec2){cmd->w, cmd->w});
    draw_face(pass, cmd, origin, false);
    igEndDragDropSource();
}

static void accept_drop(DrawPass *pass, const DrawCmd *cmd) {
    if (!igBeginDragDropTarget()) return;
    const ImGuiPayload *payload = igAcceptDragDropPayload(PAYLOAD, 0);
    if (payload && payload->DataSize == (int)sizeof(uint64_t)) {
        uint64_t source;
        memcpy(&source, payload->Data, sizeof source);
        if (source != cmd->id) draw_pass_event(pass, UI_EVENT_DROP, source, cmd->id);
    }
    igEndDragDropTarget();
}

void draw_slot(DrawPass *pass, const DrawCmd *cmd) {
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    ImVec2 origin = igGetCursorScreenPos();
    bool clicked = igInvisibleButton("##slot", (ImVec2){cmd->w, cmd->w}, 0);
    bool hovered = igIsItemHovered(0);
    pass->item_hovered = hovered;
    draw_face(pass, cmd, origin, hovered && !pass->disabled);
    draw_pass_locate(pass, cmd->id);
    if (!pass->disabled) {
        if (cmd->flags & DRAW_FLAG_DRAGGABLE) offer_drag(pass, cmd);
        if (cmd->flags & DRAW_FLAG_DROPPABLE) accept_drop(pass, cmd);
        if (cmd->flags & DRAW_FLAG_MENU) igOpenPopupOnItemClick("##menu", ImGuiPopupFlags_MouseButtonRight);
        if (clicked) draw_pass_event(pass, UI_EVENT_CLICK, cmd->id, 0);
    }
    igPopID();
}
