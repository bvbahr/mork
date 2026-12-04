// Items that lie somewhere: in an :item-grid's cells, or as a :pile's one stack. Their places and
// stacks go into the list beside their commands, for the render thread to judge drags with.
#include "node_id.h"
#include "ui_build.h"

enum { CELL_DEFAULT = 40, STACK_MAX = 9999 };
static const float PILE_SIZE[2] = {180.0f, 64.0f};

AttrRead attr_stack(const Node *node, DrawItem *item) {
    Janet stack = node_attr(node, ui_keys.stack);
    if (janet_checktype(stack, JANET_NIL)) return ATTR_ABSENT;
    if (!janet_checktypes(stack, JANET_TFLAG_DICTIONARY)) return ATTR_WRONG;
    Janet kind = janet_get(stack, ui_keys.kind), limit = janet_get(stack, ui_keys.limit), pile = janet_get(stack, ui_keys.pile);
    if (!janet_checktype(kind, JANET_KEYWORD) || !janet_checkint(limit)) return ATTR_WRONG;
    item->limit = janet_unwrap_integer(limit);
    item->pile = janet_checktype(pile, JANET_NIL) ? item->limit : janet_checkint(pile) ? janet_unwrap_integer(pile) : -1;
    if (item->limit < 2 || item->limit > STACK_MAX || item->pile < item->limit || item->pile > STACK_MAX) return ATTR_WRONG;
    const uint8_t *name = janet_unwrap_keyword(kind);
    item->kind = node_id_explicit(NODE_ID_KEYWORD, name, (size_t)janet_string_length(name));
    return ATTR_OK;
}

AttrRead attr_footprint(const Node *node, DrawItem *item) {
    float footprint[2] = {1.0f, 1.0f};
    AttrRead read = attr_vec2(node, ui_keys.footprint, 1.0, DRAW_LIST_MAX_GRID_SIDE, footprint);
    item->w = (int8_t)footprint[0];
    item->h = (int8_t)footprint[1];
    return read;
}

bool walk_add_item(Walk *w, const Node *node, const DrawItem *item, uint32_t *ref) {
    if (w->out->item_count == DRAW_LIST_MAX_ITEMS) {
        walk_bad(w, "more items with places or stacks than the UI allows", node->value);
        return false;
    }
    w->out->items[w->out->item_count++] = *item;
    *ref = w->out->item_count;
    return true;
}

static bool on_drop_ok(Walk *w, const Node *node, Janet on_drop) {
    if (janet_checktype(on_drop, JANET_NIL) || janet_checktype(on_drop, JANET_FUNCTION)) return true;
    walk_bad(w, ":on-drop is a function of what is dropped, and where", node->value);
    return false;
}

void build_item_grid(Walk *w, const Node *node) {
    double width, height, cell = CELL_DEFAULT;
    uint64_t id;
    if (w->grid_width > 0) {
        walk_bad(w, "an :item-grid cannot lie in another", node->value);
        return;
    }
    if (attr_number(node, ui_keys.width, 1.0, DRAW_LIST_MAX_GRID_SIDE, &width) != ATTR_OK
        || attr_number(node, ui_keys.height, 1.0, DRAW_LIST_MAX_GRID_SIDE, &height) != ATTR_OK
        || attr_number(node, ui_keys.cell, DRAW_LIST_MIN_CELL, DRAW_LIST_MAX_CELL, &cell) == ATTR_WRONG) {
        walk_bad(w, ":item-grid needs a :width and :height in cells; its :cell is in pixels", node->value);
        return;
    }
    if (!node_identity(node, &id)) {
        walk_bad(w, ":item-grid's :id must be a keyword or string", node->value);
        return;
    }
    Janet on_drop = node_attr(node, ui_keys.on_drop);
    if (!on_drop_ok(w, node, on_drop)) return;
    if (!add_target(w->builder, id, janet_wrap_nil(), janet_wrap_nil(), on_drop)) {
        walk_bad(w, "another item has this :id", node->value);
        return;
    }
    uint32_t begin = walk_add_cmd(w, DRAW_ITEM_GRID, w->out->text_used);
    DrawCmd *cmd = &w->out->cmds[begin];
    cmd->id = id;
    cmd->w = (float)(int)width;
    cmd->h = (float)(int)height;
    cmd->value = (int32_t)cell;
    if (!janet_checktype(on_drop, JANET_NIL)) cmd->flags |= DRAW_FLAG_DROPPABLE;
    w->grid_width = (int)width;
    w->grid_height = (int)height;
    build_contents(w, node);
    w->grid_width = w->grid_height = 0;
    w->out->cmds[begin].end = walk_add_cmd(w, DRAW_ITEM_GRID_END, w->out->text_used);
}

// Reads an :item's place in its grid; false when it is malformed or lies outside the grid.
static bool read_place(const Walk *w, const Node *node, DrawItem *item) {
    const double side = DRAW_LIST_MAX_GRID_SIDE;
    double x, y, fw, fh;
    if (attr_number(node, ui_keys.x, 0.0, side - 1.0, &x) != ATTR_OK || attr_number(node, ui_keys.y, 0.0, side - 1.0, &y) != ATTR_OK
        || attr_number(node, ui_keys.w, 1.0, side, &fw) != ATTR_OK || attr_number(node, ui_keys.h, 1.0, side, &fh) != ATTR_OK) {
        return false;
    }
    *item = (DrawItem){.x = (int8_t)x, .y = (int8_t)y, .w = (int8_t)fw, .h = (int8_t)fh, .rotated = attr_truthy(node, ui_keys.rotated)};
    int across = item->rotated ? item->h : item->w, down = item->rotated ? item->w : item->h;
    return item->x + across <= w->grid_width && item->y + down <= w->grid_height;
}

void build_item(Walk *w, const Node *node) {
    if (w->grid_width == 0) {
        walk_bad(w, ":item lies only in an :item-grid", node->value);
        return;
    }
    uint64_t id;
    DrawItem item;
    DrawCmd look = {0};
    const char *why;
    const uint8_t *label = (const uint8_t *)"";
    int32_t label_length = 0;
    if (!node_identity(node, &id)) {
        walk_bad(w, ":item's :id must be a keyword or string", node->value);
        return;
    }
    if (!read_place(w, node, &item)) {
        walk_bad(w, ":item needs a :x :y :w :h that lie in its grid", node->value);
        return;
    }
    if (!read_slot_look(node, false, &look, &why)) {
        walk_bad(w, why, node->value);
        return;
    }
    if (attr_stack(node, &item) == ATTR_WRONG || attr_label(node, ui_keys.label, &label, &label_length) == ATTR_WRONG) {
        walk_bad(w, ":stack is {:kind :k :limit n :pile m}; :label a string", node->value);
        return;
    }
    Janet drag = node_attr(node, ui_keys.drag);
    uint32_t ref;
    if (!add_target(w->builder, id, node_attr(node, ui_keys.on_click), drag, janet_wrap_nil())) {
        walk_bad(w, "another item has this :id", node->value);
        return;
    }
    if (!walk_add_item(w, node, &item, &ref)) return;
    uint32_t start = w->out->text_used;
    if (!walk_append_label(w, label, label_length, DRAW_LIST_MAX_SLOT_LABEL, "")) return;
    uint32_t index = walk_add_cmd(w, DRAW_ITEM, start);
    DrawCmd *cmd = &w->out->cmds[index];
    cmd->id = id;
    cmd->color = look.color;
    cmd->value = look.value;
    cmd->amount = look.amount;
    cmd->flags = look.flags;
    cmd->item = ref;
    if (!janet_checktype(drag, JANET_NIL)) cmd->flags |= DRAW_FLAG_DRAGGABLE;
    // Its tooltip and menu lie outside the grid.
    int grid_width = w->grid_width, grid_height = w->grid_height;
    w->grid_width = w->grid_height = 0;
    build_item_extras(w, node, id, index);
    w->grid_width = grid_width;
    w->grid_height = grid_height;
}

void build_pile(Walk *w, const Node *node) {
    uint64_t id;
    DrawItem item = {0};
    DrawCmd look = {0};
    const char *why;
    float size[2] = {PILE_SIZE[0], PILE_SIZE[1]};
    const uint8_t *label = (const uint8_t *)"";
    int32_t label_length = 0;
    if (!node_identity(node, &id)) {
        walk_bad(w, ":pile's :id must be a keyword or string", node->value);
        return;
    }
    if (!read_slot_look(node, false, &look, &why)) {
        walk_bad(w, why, node->value);
        return;
    }
    if (attr_stack(node, &item) == ATTR_WRONG || attr_footprint(node, &item) == ATTR_WRONG
        || attr_label(node, ui_keys.label, &label, &label_length) == ATTR_WRONG
        || attr_vec2(node, ui_keys.size, DRAW_LIST_MIN_CELL, DRAW_LIST_MAX_EXTENT, size) == ATTR_WRONG) {
        walk_bad(w, ":stack is {:kind :k :limit n :pile m}; :footprint [w h] in cells; :label a string; :size [w h]",
                 node->value);
        return;
    }
    Janet drag = node_attr(node, ui_keys.drag), on_drop = node_attr(node, ui_keys.on_drop);
    if (!on_drop_ok(w, node, on_drop)) return;
    if (!add_target(w->builder, id, node_attr(node, ui_keys.on_click), drag, on_drop)) {
        walk_bad(w, "another item has this :id", node->value);
        return;
    }
    uint32_t ref;
    if (!walk_add_item(w, node, &item, &ref)) return;
    uint32_t start = w->out->text_used;
    if (!walk_append_label(w, label, label_length, DRAW_LIST_MAX_LABEL, "")) return;
    uint32_t index = walk_add_cmd(w, DRAW_PILE, start);
    DrawCmd *cmd = &w->out->cmds[index];
    cmd->id = id;
    cmd->w = size[0];
    cmd->h = size[1];
    cmd->color = look.color;
    cmd->value = look.value;
    cmd->flags = look.flags;
    cmd->item = ref;
    if (!janet_checktype(drag, JANET_NIL)) cmd->flags |= DRAW_FLAG_DRAGGABLE;
    if (!janet_checktype(on_drop, JANET_NIL)) cmd->flags |= DRAW_FLAG_DROPPABLE;
    build_item_extras(w, node, id, index);
}
