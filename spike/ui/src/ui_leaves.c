#include "ui_build.h"

// Slot sizes, in pixels.
enum { SLOT_MIN = 16, SLOT_DEFAULT = 48, SLOT_MAX = 256 };

// The strings run together on one line.
void build_text(Walk *w, const Node *node) {
    uint32_t color = 0;
    AttrRead colored = attr_color(node, ui_keys.color, &color);
    if (colored == ATTR_WRONG) {
        walk_bad(w, ":color is [r g b] or [r g b a] in 0-255", node->value);
        return;
    }
    uint32_t start = w->out->text_used;
    for (int32_t i = 0; i < node->child_count; i++) {
        if (!walk_visit(w)) return;
        Janet child = node->children[i];
        if (janet_checktype(child, JANET_NIL)) continue;
        if (!janet_checktype(child, JANET_STRING)) {
            w->out->text_used = start;
            walk_bad(w, ":text holds only strings", node->value);
            return;
        }
        const uint8_t *text = janet_unwrap_string(child);
        if (!walk_append_line(w, start, text, janet_string_length(text))) return;
    }
    uint32_t cmd = walk_add_cmd(w, DRAW_TEXT, start);
    if (colored == ATTR_OK) {
        w->out->cmds[cmd].flags |= DRAW_FLAG_COLOR;
        w->out->cmds[cmd].color = color;
    }
}

// The one string a labelled node holds, or NULL after noting why not.
static const uint8_t *single_label(Walk *w, const Node *node, const char *why) {
    if (node->child_count != 1 || !janet_checktype(node->children[0], JANET_STRING)) {
        walk_bad(w, why, node->value);
        return NULL;
    }
    return janet_unwrap_string(node->children[0]);
}

// A labelled node that reports a click: a :button or a :menu-item. Returns its command, or -1.
static int64_t build_clickable(Walk *w, const Node *node, DrawOp op, const char *what) {
    uint64_t id;
    if (!node_identity(node, &id)) {
        walk_bad(w, "an :id is a keyword or string", node->value);
        return -1;
    }
    const uint8_t *label = single_label(w, node, what);
    if (!label) return -1;
    UiTarget target = node_target(node, id);
    if (!add_target(w->builder, &target)) {
        walk_bad(w, "another item has this :id", node->value);
        return -1;
    }
    uint32_t start = w->out->text_used;
    if (!walk_append_label(w, label, janet_string_length(label), DRAW_LIST_MAX_LABEL, "(no label)")) return -1;
    uint32_t cmd = walk_add_cmd(w, op, start);
    w->out->cmds[cmd].id = id;
    return cmd;
}

void build_button(Walk *w, const Node *node) {
    int64_t cmd = build_clickable(w, node, DRAW_BUTTON, ":button holds exactly one string label");
    if (cmd < 0) return;
    if (attr_truthy(node, ui_keys.disabled)) w->out->cmds[cmd].flags |= DRAW_FLAG_DISABLED;
    build_item_extras(w, node, w->out->cmds[cmd].id, (uint32_t)cmd);
}

void build_menu_item(Walk *w, const Node *node) {
    build_clickable(w, node, DRAW_MENU_ITEM, ":menu-item holds exactly one string label");
}

bool read_slot_look(const Node *node, bool sized, DrawCmd *cmd, const char **why) {
    double size = SLOT_DEFAULT, count = 0.0, meter = 0.0;
    if (sized && attr_number(node, ui_keys.size, SLOT_MIN, SLOT_MAX, &size) == ATTR_WRONG) {
        *why = ":size is a number of pixels";
        return false;
    }
    AttrRead colored = attr_color(node, ui_keys.color, &cmd->color);
    if (colored == ATTR_WRONG) {
        *why = ":color is [r g b] or [r g b a] in 0-255";
        return false;
    }
    if (attr_number(node, ui_keys.count, 0.0, 1e9, &count) == ATTR_WRONG) {
        *why = ":count is a number";
        return false;
    }
    AttrRead metered = attr_number(node, ui_keys.meter, 0.0, 1.0, &meter);
    if (metered == ATTR_WRONG) {
        *why = ":meter is a number from 0 to 1";
        return false;
    }
    if (sized) cmd->w = (float)size;
    cmd->value = (int32_t)count;
    cmd->amount = (float)meter;
    if (colored == ATTR_OK) cmd->flags |= DRAW_FLAG_FILLED;
    if (metered == ATTR_OK) cmd->flags |= DRAW_FLAG_METER;
    if (attr_truthy(node, ui_keys.selected)) cmd->flags |= DRAW_FLAG_SELECTED;
    if (attr_truthy(node, ui_keys.dimmed)) cmd->flags |= DRAW_FLAG_DIMMED;
    return true;
}

void build_slot(Walk *w, const Node *node) {
    uint64_t id;
    if (!node_identity(node, &id)) {
        walk_bad(w, ":slot's :id must be a keyword or string", node->value);
        return;
    }
    DrawCmd look = {0};
    const char *why;
    if (!read_slot_look(node, true, &look, &why)) {
        walk_bad(w, why, node->value);
        return;
    }
    // What a grid needs of the slot's item, should it be dragged into one.
    DrawItem item = {0};
    AttrRead stacked = attr_stack(node, &item);
    AttrRead sized = attr_footprint(node, &item);
    if (stacked == ATTR_WRONG || sized == ATTR_WRONG) {
        walk_bad(w, ":stack is {:kind :k :limit n :pile m}, :footprint [w h] in cells", node->value);
        return;
    }
    const uint8_t *label = (const uint8_t *)"";
    int32_t label_length = 0;
    if (attr_label(node, ui_keys.label, &label, &label_length) == ATTR_WRONG) {
        walk_bad(w, ":label is a string", node->value);
        return;
    }
    UiTarget target = node_target(node, id);
    target.drag = node_attr(node, ui_keys.drag);
    target.callback = node_attr(node, ui_keys.on_drop);
    if (!callback_ok(w, node, target.callback, ":on-drop is a function of what is dropped")) return;
    if (!add_target(w->builder, &target)) {
        walk_bad(w, "another item has this :id", node->value);
        return;
    }
    uint32_t ref = 0;
    if ((stacked == ATTR_OK || sized == ATTR_OK) && !walk_add_item(w, node, &item, &ref)) return;
    uint32_t start = w->out->text_used;
    if (!walk_append_label(w, label, label_length, DRAW_LIST_MAX_SLOT_LABEL, "")) return;
    uint32_t index = walk_add_cmd(w, DRAW_SLOT, start);
    DrawCmd *cmd = &w->out->cmds[index];
    cmd->id = id;
    cmd->w = look.w;
    cmd->color = look.color;
    cmd->value = look.value;
    cmd->amount = look.amount;
    cmd->flags = look.flags;
    if (!janet_checktype(target.drag, JANET_NIL)) cmd->flags |= DRAW_FLAG_DRAGGABLE;
    if (!janet_checktype(target.callback, JANET_NIL)) cmd->flags |= DRAW_FLAG_DROPPABLE;
    cmd->item = ref;
    build_item_extras(w, node, id, index);
}

void build_bar(Walk *w, const Node *node) {
    // A day is far past anything a bar times.
    const double DAY = 86400.0;
    double value = 0.0, elapsed = 0.0, duration = 0.0;
    float size[2] = {-1.0f, 0.0f};  // the width left, the default height
    uint32_t color = 0;
    AttrRead colored = attr_color(node, ui_keys.color, &color);
    AttrRead timed = attr_number(node, ui_keys.duration, 0.001, DAY, &duration);
    if (attr_number(node, ui_keys.value, 0.0, 1.0, &value) == ATTR_WRONG || colored == ATTR_WRONG
        || attr_vec2(node, ui_keys.size, 0.0, DRAW_LIST_MAX_EXTENT, size) == ATTR_WRONG || timed == ATTR_WRONG
        || attr_number(node, ui_keys.elapsed, 0.0, DAY, &elapsed) != (timed == ATTR_OK ? ATTR_OK : ATTR_ABSENT)) {
        walk_bad(w, ":value is from 0 to 1, :color [r g b], :size [w h]; :elapsed and :duration in seconds go together",
                 node->value);
        return;
    }
    uint32_t start = w->out->text_used;
    if (node->child_count > 0) {
        const uint8_t *label = single_label(w, node, ":bar holds at most one string");
        if (!label || !walk_append_label(w, label, janet_string_length(label), DRAW_LIST_MAX_LABEL, "")) return;
    }
    uint32_t index = walk_add_cmd(w, DRAW_BAR, start);
    DrawCmd *cmd = &w->out->cmds[index];
    cmd->amount = (float)value;
    cmd->w = size[0];
    cmd->h = size[1];
    if (colored == ATTR_OK) {
        cmd->flags |= DRAW_FLAG_COLOR;
        cmd->color = color;
    }
    if (timed == ATTR_OK) {
        cmd->flags |= DRAW_FLAG_TIMED;
        cmd->amount = (float)elapsed;
        cmd->value = (int32_t)(duration * 1000.0);
    }
}

void build_action(Walk *w, const Node *node) {
    uint64_t id;
    if (!node_identity(node, &id)) {
        walk_bad(w, ":action's :id must be a keyword or string", node->value);
        return;
    }
    const uint8_t *label = single_label(w, node, ":action holds exactly one string label");
    const uint8_t *detail = (const uint8_t *)"";
    int32_t detail_length = 0;
    if (!label) return;
    if (attr_label(node, ui_keys.detail, &detail, &detail_length) == ATTR_WRONG) {
        walk_bad(w, ":detail is a string", node->value);
        return;
    }
    UiTarget target = node_target(node, id);
    if (!add_target(w->builder, &target)) {
        walk_bad(w, "another item has this :id", node->value);
        return;
    }
    uint32_t start = w->out->text_used;
    if (!walk_append_label(w, label, janet_string_length(label), DRAW_LIST_MAX_LABEL, "(no label)")) return;
    uint32_t label_length = w->out->text_used - start;
    if (!walk_append_label(w, detail, detail_length, DRAW_LIST_MAX_LABEL, "")) return;
    uint32_t index = walk_add_cmd(w, DRAW_ACTION, start);
    DrawCmd *cmd = &w->out->cmds[index];
    cmd->id = id;
    cmd->value = (int32_t)label_length;
    if (attr_truthy(node, ui_keys.disabled)) cmd->flags |= DRAW_FLAG_DISABLED;
    build_item_extras(w, node, id, index);
}

void build_input(Walk *w, const Node *node) {
    double width = 0.0;
    uint64_t id;
    const uint8_t *hint = (const uint8_t *)"";
    int32_t hint_length = 0;
    if (!node_identity(node, &id)) {
        walk_bad(w, ":input's :id must be a keyword or string", node->value);
        return;
    }
    if (attr_label(node, ui_keys.hint, &hint, &hint_length) == ATTR_WRONG
        || attr_number(node, ui_keys.width, 0.0, DRAW_LIST_MAX_EXTENT, &width) == ATTR_WRONG) {
        walk_bad(w, ":hint is a string, :width a number of pixels", node->value);
        return;
    }
    if (w->inputs == DRAW_LIST_MAX_INPUTS) {
        walk_bad(w, "more :input nodes than the UI allows", node->value);
        return;
    }
    UiTarget target = node_target(node, id);
    target.callback = node_attr(node, ui_keys.on_change);
    if (!callback_ok(w, node, target.callback, ":on-change is a function of the text")) return;
    if (!add_target(w->builder, &target)) {
        walk_bad(w, "another item has this :id", node->value);
        return;
    }
    uint32_t start = w->out->text_used;
    if (!walk_append_label(w, hint, hint_length, DRAW_LIST_MAX_LABEL, "")) return;
    w->inputs++;
    uint32_t index = walk_add_cmd(w, DRAW_INPUT, start);
    w->out->cmds[index].id = id;
    w->out->cmds[index].w = (float)width;
}

void build_space(Walk *w, const Node *node) {
    float size[2] = {0.0f, 8.0f};
    if (attr_vec2(node, ui_keys.size, 0.0, DRAW_LIST_MAX_EXTENT, size) == ATTR_WRONG) {
        walk_bad(w, ":size is an [x y] pair of numbers", node->value);
        return;
    }
    uint32_t index = walk_add_cmd(w, DRAW_SPACE, w->out->text_used);
    w->out->cmds[index].w = size[0];
    w->out->cmds[index].h = size[1];
}
