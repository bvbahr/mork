#include "draw_list_render.h"

#include <stdio.h>

#include "cimgui.h"

// Where a window first opens, cascading by slot.
static const float FIRST_POS = 20.0f, CASCADE = 40.0f;

static void begin_window(const DrawList *list, const DrawCmd *cmd, bool disabled, uint32_t *index) {
    // "###" keys the window by its slot alone, so its title may change freely.
    char name[DRAW_LIST_MAX_TITLE + 16];
    snprintf(name, sizeof name, "%.*s###w%u", (int)cmd->length, list->text + cmd->text, (unsigned)cmd->slot);
    float pos = FIRST_POS + CASCADE * (float)cmd->slot;
    igSetNextWindowPos((ImVec2){pos, pos}, ImGuiCond_FirstUseEver);
    if (!igBegin(name, NULL, 0)) {
        igEnd();
        *index = cmd->end;  // collapsed: skip to its end, nested windows included
        return;
    }
    if (disabled) igBeginDisabled(true);
}

static void end_window(bool disabled) {
    if (disabled) igEndDisabled();
    igEnd();
}

static void locate(const DrawCmd *cmd, DrawInput *input) {
    if (!input->locate || cmd->id != input->locate_id) return;
    ImVec2 min = igGetItemRectMin();
    ImVec2 max = igGetItemRectMax();
    input->located = true;
    input->located_x = (min.x + max.x) * 0.5f;
    input->located_y = (min.y + max.y) * 0.5f;
}

static void draw_button(const DrawList *list, const DrawCmd *cmd, bool disabled, DrawInput *input) {
    // The node id seeds the button's ImGui id and "###" drops the label from it, so a label can
    // change without losing a press. A 64-bit build keeps the whole id in the pointer.
    char label[DRAW_LIST_MAX_LABEL + 8];
    snprintf(label, sizeof label, "%.*s###b", (int)cmd->length, list->text + cmd->text);
    igPushIDPtr((const void *)(uintptr_t)cmd->id);
    bool clicked = igButton(label);
    igPopID();
    locate(cmd, input);
    // A button outside any window escapes the window's disabled block.
    if (!clicked || disabled) return;
    if (input->click_count < DRAW_INPUT_MAX_CLICKS) {
        input->clicks[input->click_count++] = cmd->id;
    } else {
        input->clicks_dropped++;
    }
}

void draw_list_render(const DrawList *list, bool disabled, DrawInput *input) {
    const ImVec4 red = {1.0f, 0.35f, 0.35f, 1.0f};
    input->located = false;
    input->click_count = 0;
    input->clicks_dropped = 0;
    for (uint32_t i = 0; i < list->cmd_count; i++) {
        const DrawCmd *cmd = &list->cmds[i];
        const char *text = list->text + cmd->text;
        switch ((DrawOp)cmd->op) {
        case DRAW_WINDOW:
            begin_window(list, cmd, disabled, &i);
            break;
        case DRAW_WINDOW_END:
            end_window(disabled);
            break;
        case DRAW_TEXT:
            igTextUnformattedEx(text, text + cmd->length);
            break;
        case DRAW_BUTTON:
            draw_button(list, cmd, disabled, input);
            break;
        case DRAW_BAD:
            igTextColored(red, "%.*s", (int)cmd->length, text);
            break;
        }
    }
}
