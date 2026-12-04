#include <string.h>

#include "node_id.h"
#include "ui_build.h"

thread_local UiKeys ui_keys;

// Salts that set the ids under an item's tooltip and menu, and a :panes' footer, apart from its
// children's.
enum { TOOLTIP_BRANCH = 0xF0000001u, MENU_BRANCH = 0xF0000002u, FOOTER_BRANCH = 0xF0000003u };

static void bind(Janet *key, const char *name) {
    *key = janet_ckeywordv(name);
    janet_gcroot(*key);
}

void ui_tree_bind_keys(void) {
    bind(&ui_keys.title, "title");
    bind(&ui_keys.id, "id");
    bind(&ui_keys.on_click, "on-click");
    bind(&ui_keys.color, "color");
    bind(&ui_keys.size, "size");
    bind(&ui_keys.anchor, "anchor");
    bind(&ui_keys.offset, "offset");
    bind(&ui_keys.bare, "bare");
    bind(&ui_keys.columns, "columns");
    bind(&ui_keys.gap, "gap");
    bind(&ui_keys.border, "border");
    bind(&ui_keys.value, "value");
    bind(&ui_keys.label, "label");
    bind(&ui_keys.count, "count");
    bind(&ui_keys.selected, "selected");
    bind(&ui_keys.meter, "meter");
    bind(&ui_keys.drag, "drag");
    bind(&ui_keys.on_drop, "on-drop");
    bind(&ui_keys.tooltip, "tooltip");
    bind(&ui_keys.menu, "menu");
    bind(&ui_keys.width, "width");
    bind(&ui_keys.height, "height");
    bind(&ui_keys.cell, "cell");
    bind(&ui_keys.x, "x");
    bind(&ui_keys.y, "y");
    bind(&ui_keys.w, "w");
    bind(&ui_keys.h, "h");
    bind(&ui_keys.rotated, "rotated");
    bind(&ui_keys.stack, "stack");
    bind(&ui_keys.kind, "kind");
    bind(&ui_keys.limit, "limit");
    bind(&ui_keys.pile, "pile");
    bind(&ui_keys.footprint, "footprint");
    bind(&ui_keys.disabled, "disabled");
    bind(&ui_keys.fill, "fill");
    bind(&ui_keys.footer, "footer");
    bind(&ui_keys.weight, "weight");
    bind(&ui_keys.detail, "detail");
    bind(&ui_keys.hint, "hint");
    bind(&ui_keys.on_change, "on-change");
    bind(&ui_keys.on_double_click, "on-double-click");
    bind(&ui_keys.dimmed, "dimmed");
    bind(&ui_keys.elapsed, "elapsed");
    bind(&ui_keys.duration, "duration");
    bind(&ui_keys.capacity, "capacity");
    bind(&ui_keys.note, "note");
}

// --- per-frame identities ---------------------------------------------------------------------

// A slot for the window keyed `key`: the one it had, else the least recently used. -1 when
// another window this build has the key, -2 when every slot is taken this build.
static int take_window_slot(UiTreeBuilder *builder, uint64_t key) {
    int best = -1;
    for (int s = 0; s < DRAW_LIST_MAX_WINDOWS; s++) {
        UiWindowSlot *slot = &builder->windows[s];
        if (slot->build != 0 && slot->key == key) {
            if (slot->build == builder->build) return -1;
            slot->build = builder->build;
            return s;
        }
        if (slot->build != builder->build && (best < 0 || slot->build < builder->windows[best].build)) best = s;
    }
    if (best < 0) return -2;
    builder->windows[best] = (UiWindowSlot){.key = key, .build = builder->build};
    return best;
}

UiTarget node_target(const Node *node, uint64_t id) {
    return (UiTarget){.id = id, .on_click = node_attr(node, ui_keys.on_click),
                      .on_double_click = node_attr(node, ui_keys.on_double_click), .drag = janet_wrap_nil(),
                      .callback = janet_wrap_nil()};
}

bool add_target(UiTreeBuilder *builder, const UiTarget *target) {
    const uint64_t mask = UI_TREE_TARGET_SLOTS - 1;
    for (uint64_t probe = target->id & mask;; probe = (probe + 1) & mask) {
        UiTarget *slot = &builder->targets[probe];
        if (slot->build != builder->build) {
            *slot = *target;
            slot->build = builder->build;
            return true;
        }
        if (slot->id == target->id) return false;
    }
}

void ui_tree_forget_targets(UiTreeBuilder *builder) {
    // Targets count only for the current build.
    builder->build++;
}

const UiTarget *ui_tree_target(const UiTreeBuilder *builder, uint64_t id) {
    const uint64_t mask = UI_TREE_TARGET_SLOTS - 1;
    for (uint64_t probe = id & mask;; probe = (probe + 1) & mask) {
        const UiTarget *target = &builder->targets[probe];
        if (target->build != builder->build) return NULL;
        if (target->id == id) return target;
    }
}

// --- children ---------------------------------------------------------------------------------

// Where a container's children go: as they come, side by side, or into a grid's cells.
typedef enum { FLOW_DOWN, FLOW_ACROSS, FLOW_CELLS } Flow;

static void build_child(Walk *w, Janet child, int depth, uint64_t path) {
    // A string as a line of text, but not where only nodes of one tag go, which notes it bad.
    if (janet_checktype(child, JANET_STRING) && !w->only_tag) {
        if (!walk_visit(w)) return;
        const uint8_t *text = janet_unwrap_string(child);
        uint32_t start = w->out->text_used;
        if (walk_append_line(w, start, text, janet_string_length(text))) walk_add_cmd(w, DRAW_TEXT, start);
    } else {
        build_node(w, child, depth + 1, path);
    }
}

// Builds the children; when `only_tag` is set, each must be a node of that tag, else `only_why`
// is noted in its place.
static void build_flow(Walk *w, const Node *node, Flow flow, float gap, const char *only_tag, const char *only_why) {
    bool first = true;
    for (int32_t i = 0; i < node->child_count && !walk_stopped(w); i++) {
        Janet child = node->children[i];
        // Skipped, so scripts can use `when`; still a visit, so a list of nils costs.
        if (janet_checktype(child, JANET_NIL)) {
            walk_visit(w);
            continue;
        }
        if (flow == FLOW_CELLS) {
            walk_add_cmd(w, DRAW_GRID_CELL, w->out->text_used);
        } else if (flow == FLOW_ACROSS && !first) {
            w->out->cmds[walk_add_cmd(w, DRAW_SAME_LINE, w->out->text_used)].w = gap;
        }
        first = false;
        w->only_tag = only_tag;
        w->only_why = only_why;
        build_child(w, child, node->depth, node_id_child(node->path, (uint32_t)i));
        w->only_tag = NULL;
    }
}

static void build_children(Walk *w, const Node *node, Flow flow, float gap) {
    build_flow(w, node, flow, gap, NULL, NULL);
}

void build_contents(Walk *w, const Node *node) {
    build_children(w, node, FLOW_DOWN, 0.0f);
}

void build_only(Walk *w, const Node *node, const char *tag, const char *why) {
    build_flow(w, node, FLOW_DOWN, 0.0f, tag, why);
}

int32_t count_children(const Node *node) {
    int32_t count = 0;
    for (int32_t i = 0; i < node->child_count; i++) count += !janet_checktype(node->children[i], JANET_NIL);
    return count;
}

bool walk_enter_table(Walk *w, const Node *node) {
    if (w->tables == DRAW_LIST_MAX_TABLES) {
        walk_bad(w, "more :grid and :panes inside one another than the UI allows", node->value);
        return false;
    }
    w->tables++;
    return true;
}

void walk_leave_table(Walk *w) {
    w->tables--;
}

// A tree, a :tooltip or a :menu: one node, or a sequence of them.
static void build_nodes(Walk *w, Janet value, int depth, uint64_t path) {
    const Janet *items;
    int32_t count;
    if (janet_indexed_view(value, &items, &count) && count > 0 && janet_checktype(items[0], JANET_KEYWORD)) {
        build_child(w, value, depth, path);
        return;
    }
    if (!janet_indexed_view(value, &items, &count)) {
        walk_bad(w, "expected a node or a sequence of nodes", value);
        return;
    }
    for (int32_t i = 0; i < count && !walk_stopped(w); i++) {
        if (janet_checktype(items[i], JANET_NIL)) {
            walk_visit(w);
            continue;
        }
        build_child(w, items[i], depth, node_id_child(path, (uint32_t)i));
    }
}

// Opens a block that the render thread may skip whole; the walk visits it either way. Both ends
// carry `id`.
static void build_block(Walk *w, DrawOp begin, DrawOp end, uint64_t id, Janet value, int depth, uint64_t path) {
    if (!walk_visit(w)) return;
    uint32_t open = walk_add_cmd(w, begin, w->out->text_used);
    w->out->cmds[open].id = id;
    build_nodes(w, value, depth, path);
    uint32_t close = walk_add_cmd(w, end, w->out->text_used);
    w->out->cmds[open].end = close;
    w->out->cmds[close].id = id;
}

void build_item_extras(Walk *w, const Node *node, uint64_t id, uint32_t item_cmd) {
    Janet menu = node_attr(node, ui_keys.menu);
    if (!janet_checktype(menu, JANET_NIL)) {
        w->out->cmds[item_cmd].flags |= DRAW_FLAG_MENU;
        build_block(w, DRAW_MENU, DRAW_MENU_END, id, menu, node->depth, node_id_child(node->path, MENU_BRANCH));
    }
    Janet tooltip = node_attr(node, ui_keys.tooltip);
    if (!janet_checktype(tooltip, JANET_NIL)) {
        build_block(w, DRAW_TOOLTIP, DRAW_TOOLTIP_END, id, tooltip, node->depth,
                    node_id_child(node->path, TOOLTIP_BRANCH));
    }
}

// --- containers -------------------------------------------------------------------------------

static bool read_placement(const Node *node, DrawWindowPlacement *placement) {
    *placement = (DrawWindowPlacement){0};
    AttrRead anchor = attr_vec2(node, ui_keys.anchor, 0.0, 1.0, placement->anchor);
    AttrRead offset = attr_vec2(node, ui_keys.offset, -DRAW_LIST_MAX_EXTENT, DRAW_LIST_MAX_EXTENT, placement->offset);
    AttrRead size = attr_vec2(node, ui_keys.size, 1.0, DRAW_LIST_MAX_EXTENT, placement->size);
    // A fraction of the screen, at least a tenth of it.
    AttrRead fill = size == ATTR_OK ? ATTR_ABSENT : attr_vec2(node, ui_keys.fill, 0.1, 1.0, placement->size);
    if (anchor == ATTR_WRONG || offset == ATTR_WRONG || size == ATTR_WRONG || fill == ATTR_WRONG) return false;
    if (anchor == ATTR_OK || offset == ATTR_OK) placement->flags |= DRAW_WINDOW_PLACED;
    if (size == ATTR_OK || fill == ATTR_OK) placement->flags |= DRAW_WINDOW_SIZED;
    if (fill == ATTR_OK) placement->flags |= DRAW_WINDOW_FILL;
    if (attr_truthy(node, ui_keys.bare)) placement->flags |= DRAW_WINDOW_BARE;
    return true;
}

static void build_window(Walk *w, const Node *node) {
    Janet title = node_attr(node, ui_keys.title);
    if (!janet_checktype(title, JANET_STRING)) {
        walk_bad(w, ":window needs a string :title", node->value);
        return;
    }
    DrawWindowPlacement placement;
    if (!read_placement(node, &placement)) {
        walk_bad(w, ":anchor, :offset, :size and :fill are [x y] pairs of numbers", node->value);
        return;
    }
    const uint8_t *title_text = janet_unwrap_string(title);
    uint64_t key;
    if (janet_checktype(node_attr(node, ui_keys.id), JANET_NIL)) {
        key = node_id_explicit(NODE_ID_TITLE, title_text, (size_t)janet_string_length(title_text));
    } else if (!node_identity(node, &key)) {
        walk_bad(w, ":window's :id must be a keyword or string", node->value);
        return;
    }
    int slot = take_window_slot(w->builder, key);
    if (slot == -1) {
        walk_bad(w, "another window has this :id or title", node->value);
        return;
    }
    if (slot == -2) {
        walk_bad(w, "more windows than the UI allows", node->value);
        return;
    }
    uint32_t start = w->out->text_used;
    if (!walk_append_label(w, title_text, janet_string_length(title_text), DRAW_LIST_MAX_TITLE, "(untitled)")) return;
    w->out->windows[slot] = placement;
    uint32_t begin = walk_add_cmd(w, DRAW_WINDOW, start);
    w->out->cmds[begin].slot = (uint8_t)slot;
    build_children(w, node, FLOW_DOWN, 0.0f);
    w->out->cmds[begin].end = walk_add_cmd(w, DRAW_WINDOW_END, w->out->text_used);
}

static void build_row(Walk *w, const Node *node) {
    double gap = -1.0;
    if (attr_number(node, ui_keys.gap, 0.0, DRAW_LIST_MAX_EXTENT, &gap) == ATTR_WRONG) {
        walk_bad(w, ":gap is a number of pixels", node->value);
        return;
    }
    // A group, so that a row is one item to whatever holds it.
    uint32_t begin = walk_add_cmd(w, DRAW_GROUP, w->out->text_used);
    build_children(w, node, FLOW_ACROSS, (float)gap);
    w->out->cmds[begin].end = walk_add_cmd(w, DRAW_GROUP_END, w->out->text_used);
}

static void build_column(Walk *w, const Node *node) {
    uint32_t begin = walk_add_cmd(w, DRAW_GROUP, w->out->text_used);
    build_children(w, node, FLOW_DOWN, 0.0f);
    w->out->cmds[begin].end = walk_add_cmd(w, DRAW_GROUP_END, w->out->text_used);
}

static void build_grid(Walk *w, const Node *node) {
    double columns;
    uint64_t id;
    if (attr_number(node, ui_keys.columns, 1.0, DRAW_LIST_MAX_COLUMNS, &columns) != ATTR_OK) {
        walk_bad(w, ":grid needs a number of :columns", node->value);
        return;
    }
    if (!node_identity(node, &id)) {
        walk_bad(w, ":grid's :id must be a keyword or string", node->value);
        return;
    }
    if (!walk_enter_table(w, node)) return;
    uint32_t begin = walk_add_cmd(w, DRAW_GRID, w->out->text_used);
    w->out->cmds[begin].value = (int32_t)columns;
    w->out->cmds[begin].id = id;
    build_children(w, node, FLOW_CELLS, 0.0f);
    w->out->cmds[begin].end = walk_add_cmd(w, DRAW_GRID_END, w->out->text_used);
    walk_leave_table(w);
}

static void build_scroll_child(Walk *w, const Node *node) {
    float size[2] = {0.0f, 0.0f};
    uint64_t id;
    if (attr_vec2(node, ui_keys.size, 0.0, DRAW_LIST_MAX_EXTENT, size) == ATTR_WRONG) {
        walk_bad(w, ":size is an [x y] pair of numbers", node->value);
        return;
    }
    if (!node_identity(node, &id)) {
        walk_bad(w, ":child's :id must be a keyword or string", node->value);
        return;
    }
    uint32_t begin = walk_add_cmd(w, DRAW_CHILD, w->out->text_used);
    DrawCmd *cmd = &w->out->cmds[begin];
    cmd->id = id;
    cmd->w = size[0];
    cmd->h = size[1];
    if (attr_truthy(node, ui_keys.border)) cmd->flags |= DRAW_FLAG_BORDER;
    build_children(w, node, FLOW_DOWN, 0.0f);
    w->out->cmds[begin].end = walk_add_cmd(w, DRAW_CHILD_END, w->out->text_used);
}

// The panes, then their :footer: what lies under them, which the window keeps room for.
static void build_panes(Walk *w, const Node *node) {
    uint64_t id;
    if (!node_identity(node, &id)) {
        walk_bad(w, ":panes' :id must be a keyword or string", node->value);
        return;
    }
    if (count_children(node) > DRAW_LIST_MAX_PANES) {
        walk_bad(w, "more :pane nodes than the UI allows", node->value);
        return;
    }
    if (!walk_enter_table(w, node)) return;
    uint32_t begin = walk_add_cmd(w, DRAW_PANES, w->out->text_used);
    w->out->cmds[begin].id = id;
    build_only(w, node, "pane", "only :pane nodes lie in :panes");
    w->out->cmds[begin].end = walk_add_cmd(w, DRAW_PANES_END, w->out->text_used);
    walk_leave_table(w);
    Janet footer = node_attr(node, ui_keys.footer);
    if (!janet_checktype(footer, JANET_NIL)) {
        build_block(w, DRAW_FOOTER, DRAW_FOOTER_END, id, footer, node->depth, node_id_child(node->path, FOOTER_BRANCH));
    }
}

static void build_pane(Walk *w, const Node *node) {
    double weight = 1.0;
    uint64_t id;
    if (!w->placed) {
        walk_bad(w, ":pane lies only in :panes", node->value);
        return;
    }
    if (attr_number(node, ui_keys.weight, 0.1, 100.0, &weight) == ATTR_WRONG) {
        walk_bad(w, ":weight is a number", node->value);
        return;
    }
    if (!node_identity(node, &id)) {
        walk_bad(w, ":pane's :id must be a keyword or string", node->value);
        return;
    }
    uint32_t begin = walk_add_cmd(w, DRAW_PANE, w->out->text_used);
    w->out->cmds[begin].id = id;
    w->out->cmds[begin].amount = (float)weight;
    build_children(w, node, FLOW_DOWN, 0.0f);
    w->out->cmds[begin].end = walk_add_cmd(w, DRAW_PANE_END, w->out->text_used);
}

// --- nodes ------------------------------------------------------------------------------------

static bool parse_node(Janet value, Node *node, const char **why) {
    const Janet *items;
    int32_t count;
    if (!janet_indexed_view(value, &items, &count) || count == 0) {
        *why = "not a non-empty tuple";
        return false;
    }
    if (!janet_checktype(items[0], JANET_KEYWORD)) {
        *why = "tag is not a keyword";
        return false;
    }
    node->value = value;
    node->tag = items[0];
    bool has_attrs = count > 1 && janet_checktypes(items[1], JANET_TFLAG_DICTIONARY);
    node->attrs = has_attrs ? items[1] : janet_wrap_nil();
    node->children = items + (has_attrs ? 2 : 1);
    node->child_count = count - (has_attrs ? 2 : 1);
    return true;
}

typedef struct NodeKind {
    const char *tag;
    void (*build)(Walk *w, const Node *node);
} NodeKind;

static void build_separator(Walk *w, const Node *node) {
    (void)node;
    walk_add_cmd(w, DRAW_SEPARATOR, w->out->text_used);
}

static const NodeKind kinds[] = {
    {"window", build_window},
    {"row", build_row},
    {"column", build_column},
    {"grid", build_grid},
    {"child", build_scroll_child},
    {"separator", build_separator},
    {"space", build_space},
    {"text", build_text},
    {"button", build_button},
    {"bar", build_bar},
    {"slot", build_slot},
    {"menu-item", build_menu_item},
    {"item-grid", build_item_grid},
    {"item", build_item},
    {"pile", build_pile},
    {"entry", build_entry},
    {"panes", build_panes},
    {"pane", build_pane},
    {"action", build_action},
    {"input", build_input},
};

void build_node(Walk *w, Janet value, int depth, uint64_t path) {
    if (!walk_visit(w)) return;
    if (depth > DRAW_LIST_MAX_DEPTH) {
        walk_bad(w, "nested too deep", value);
        return;
    }
    Node node = {.depth = depth, .path = path};
    const char *why;
    if (!parse_node(value, &node, &why)) {
        walk_bad(w, why, value);
        return;
    }
    const char *only_tag = w->only_tag;
    w->only_tag = NULL;
    if (only_tag && !janet_keyeq(node.tag, only_tag)) {
        walk_bad(w, w->only_why, value);
        return;
    }
    w->placed = only_tag != NULL;
    for (size_t k = 0; k < sizeof kinds / sizeof kinds[0]; k++) {
        if (janet_keyeq(node.tag, kinds[k].tag)) {
            kinds[k].build(w, &node);
            return;
        }
    }
    walk_bad(w, "unknown tag", value);
}

void ui_tree_build(UiTreeBuilder *builder, Janet tree, DrawList *out) {
    builder->build++;
    out->cmd_count = 0;
    out->text_used = 0;
    out->item_count = 0;
    out->cut = DRAW_CUT_NONE;
    Walk w = {.builder = builder, .out = out};
    build_nodes(&w, tree, 0, NODE_ID_ROOT);
}
