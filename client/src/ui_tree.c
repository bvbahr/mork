#include "ui_tree.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

/* What ends a line cut short. */
static const char ELLIPSIS[] = "...";

const char *const UI_INTENT_VERBS[UI_INTENTS] = {
    [UI_INTENT_RETRY] = "retry",
    [UI_INTENT_QUIT] = "quit",
    [UI_INTENT_TRUST] = "trust",
    [UI_INTENT_LEAVE] = "leave",
    [UI_INTENT_KNOWN_SERVER] = "known-server",
    [UI_INTENT_FORGET] = "forget",
    [UI_INTENT_BACK] = "back",
    [UI_INTENT_TOOL] = "tool",
    [UI_INTENT_VIEW_SETTINGS] = "view_settings",
};

typedef struct Bytes {
    const char *chars;
    size_t length;
} Bytes;

typedef struct Walk {
    UiTreeBuilder *builder;
    lua_State *L;
    const UiDevtools *devtools;
    const UiViewSettings *view_settings;
    UiDrawList *out;
    int nodes;
    /* Windows and groups begun and not yet ended: the room their ends are kept. */
    uint32_t open;
} Walk;

/* A node of the tree: the table at stack index `value`. */
typedef struct Node {
    int value;
    Bytes tag;
    int depth;
    uint64_t path;
} Node;

/* What reading an attribute finds: nothing, a value of the right shape, or one of the wrong shape. */
typedef enum { ATTR_ABSENT, ATTR_OK, ATTR_WRONG } AttrRead;

/* --- identities ------------------------------------------------------------------------------ */

/* Ids are 64-bit FNV-1a hashes made by C, so a script cannot hand Dear ImGui an empty, colliding
   or "###"-reset id. A named one hashes its kind and every byte; a node without a name takes its
   path from the root. */
static const uint64_t FNV_OFFSET = 0xcbf29ce484222325u;
static const uint64_t FNV_PRIME = 0x100000001b3u;

typedef enum : uint8_t { ID_WINDOW = 1, ID_TITLE = 2, ID_BUTTON = 3 } IdKind;

static uint64_t mix_byte(uint64_t hash, uint8_t byte)
{
    return (hash ^ byte) * FNV_PRIME;
}

static uint64_t mix_u64(uint64_t hash, uint64_t value)
{
    for (int shift = 0; shift < 64; shift += 8) {
        hash = mix_byte(hash, (uint8_t)(value >> shift));
    }
    return hash;
}

static uint64_t named_id(IdKind kind, Bytes name)
{
    uint64_t hash = mix_u64(mix_byte(FNV_OFFSET, kind), name.length);
    for (size_t i = 0; i < name.length; i++) {
        hash = mix_byte(hash, (uint8_t)name.chars[i]);
    }
    return hash;
}

static uint64_t child_path(uint64_t parent, uint32_t index)
{
    return mix_u64(mix_u64(FNV_OFFSET, parent), index);
}

/* A slot for the window keyed `key`: the one it had, else the least recently used. -1 when another
   window of this build has the key, -2 when this build has taken every slot. */
static int take_window_slot(UiTreeBuilder *builder, uint64_t key)
{
    int best = -1;
    for (int s = 0; s < UI_LIST_MAX_WINDOWS; s++) {
        UiWindowSlot *slot = &builder->windows[s];
        if (slot->build != 0 && slot->key == key) {
            if (slot->build == builder->build) {
                return -1;
            }
            slot->build = builder->build;
            return s;
        }
        if (slot->build != builder->build && (best < 0 || slot->build < builder->windows[best].build)) {
            best = s;
        }
    }
    if (best < 0) {
        return -2;
    }
    builder->windows[best] = (UiWindowSlot){ .key = key, .build = builder->build };
    return best;
}

/* Records a button's id for this build; false when another button of it has the id. */
static bool claim_id(UiTreeBuilder *builder, uint64_t id)
{
    constexpr uint64_t MASK = UI_TREE_ID_SLOTS - 1;
    for (uint64_t probe = id & MASK;; probe = (probe + 1) & MASK) {
        UiTreeId *slot = &builder->ids[probe];
        if (slot->build != builder->build) {
            *slot = (UiTreeId){ .id = id, .build = builder->build };
            return true;
        }
        if (slot->id == id) {
            return false;
        }
    }
}

/* --- the walk and its budgets ---------------------------------------------------------------- */

static bool stopped(const Walk *w)
{
    return w->out->cut != UI_CUT_NONE;
}

/* Counts one node visited; false once the walk is over its budget. */
static bool visit(Walk *w)
{
    if (stopped(w)) {
        return false;
    }
    if (w->nodes == UI_LIST_MAX_NODES) {
        w->out->cut = UI_CUT_NODES;
        return false;
    }
    w->nodes++;
    return true;
}

static bool append(Walk *w, const char *chars, size_t length)
{
    if (stopped(w)) {
        return false;
    }
    if (length > UI_LIST_MAX_TEXT - w->out->text_used) {
        w->out->cut = UI_CUT_TEXT;
        return false;
    }
    memcpy(w->out->text + w->out->text_used, chars, length);
    w->out->text_used += (uint32_t)length;
    return true;
}

static UiDrawCmd *put_cmd(Walk *w, UiDrawOp op, uint32_t text_start)
{
    UiDrawCmd *cmd = &w->out->cmds[w->out->cmd_count++];
    *cmd = (UiDrawCmd){ .op = op, .text = text_start, .length = w->out->text_used - text_start };
    return cmd;
}

/* Whether the list has room for `count` more commands besides the ends it keeps; cuts it when not. */
static bool room_for(Walk *w, uint32_t count)
{
    if (stopped(w)) {
        return false;
    }
    if (w->out->cmd_count + w->open + count > UI_LIST_MAX_CMDS) {
        w->out->cut = UI_CUT_CMDS;
        return false;
    }
    return true;
}

/* Adds a command whose text is everything appended since `text_start`; nullptr, the list cut, when
   it is full. */
static UiDrawCmd *add_cmd(Walk *w, UiDrawOp op, uint32_t text_start)
{
    return room_for(w, 1) ? put_cmd(w, op, text_start) : nullptr;
}

static UiDrawCmd *add_bare_cmd(Walk *w, UiDrawOp op)
{
    return add_cmd(w, op, w->out->text_used);
}

/* Begins a window or group, keeping room for its end; nullptr, the list cut, when there is none. */
static UiDrawCmd *open_cmd(Walk *w, UiDrawOp op, uint32_t text_start)
{
    if (!room_for(w, 2)) {
        return nullptr;
    }
    w->open++;
    return put_cmd(w, op, text_start);
}

/* Ends what `begin` began, in the room kept for it, whether or not the list was cut since. */
static void close_cmd(Walk *w, UiDrawCmd *begin, UiDrawOp op)
{
    w->open--;
    begin->end = w->out->cmd_count;
    put_cmd(w, op, w->out->text_used);
}

static bool is_continuation(uint8_t byte)
{
    return (byte & 0xC0) == 0x80;
}

static size_t utf8_sequence_length(uint8_t lead)
{
    return lead >= 0xF0 ? 4 : lead >= 0xE0 ? 3 : lead >= 0xC0 ? 2 : 1;
}

/* Drops the UTF-8 sequence that a cut at `length` left incomplete. */
static size_t trim_partial_utf8(const char *text, size_t length)
{
    size_t lead = length;
    while (lead > 0 && is_continuation((uint8_t)text[lead - 1])) {
        lead--;
    }
    if (lead == 0) {
        return length;
    }
    lead--;
    return lead + utf8_sequence_length((uint8_t)text[lead]) > length ? lead : length;
}

/* Appends a title or label as Dear ImGui may read it: cut at a NUL and to `max` bytes, with no
   "##" (its id marker) and no trailing '#', and `placeholder` when nothing is left. */
static bool append_label(Walk *w, Bytes label, size_t max, const char *placeholder)
{
    char clean[UI_LIST_MAX_LABEL > UI_LIST_MAX_TITLE ? UI_LIST_MAX_LABEL : UI_LIST_MAX_TITLE];
    size_t n = 0;
    size_t i = 0;
    for (; i < label.length && label.chars[i] != '\0' && n < max; i++) {
        if (label.chars[i] == '#' && n > 0 && clean[n - 1] == '#') {
            continue;
        }
        clean[n++] = label.chars[i];
    }
    if (n == max && i < label.length && label.chars[i] != '\0') {
        n = trim_partial_utf8(clean, n);
    }
    while (n > 0 && clean[n - 1] == '#') {
        n--;
    }
    return n > 0 ? append(w, clean, n) : append(w, placeholder, strlen(placeholder));
}

/* Appends a line of text, cut to the line limit with an ellipsis. */
static bool append_line(Walk *w, Bytes text)
{
    if (text.length <= UI_LIST_MAX_LINE) {
        return append(w, text.chars, text.length);
    }
    size_t fits = trim_partial_utf8(text.chars, UI_LIST_MAX_LINE - (sizeof ELLIPSIS - 1));
    return append(w, text.chars, fits) && append(w, ELLIPSIS, sizeof ELLIPSIS - 1);
}

/* Notes, in place of the value at stack index `value`, why it was not drawn. */
static void bad(Walk *w, int value, const char *why)
{
    char note[192];
    lua_State *L = w->L;
    int top = lua_gettop(L);
    if (lua_type(L, value) == LUA_TTABLE && lua_rawgetfield(L, value, "tag") == LUA_TSTRING) {
        size_t length;
        const char *tag = lua_tolstring(L, -1, &length);
        snprintf(note, sizeof note, "bad node %.*s: %s", length < 32 ? (int)length : 32, tag, why);
    } else {
        snprintf(note, sizeof note, "bad node (%s): %s", lua_typename(L, lua_type(L, value)), why);
    }
    lua_settop(L, top);
    uint32_t start = w->out->text_used;
    if (room_for(w, 1) && append(w, note, strlen(note))) {
        add_cmd(w, UI_DRAW_BAD, start);
    }
}

/* --- attributes ------------------------------------------------------------------------------ */

/* Each reader leaves `out` alone and the stack as it found it. A string read stays valid while
   the tree holds the node. */

static bool number_in(lua_State *L, int index, double min, double max, double *out)
{
    if (lua_type(L, index) != LUA_TNUMBER) {
        return false;
    }
    double x = lua_tonumber(L, index);
    if (!isfinite(x)) {
        return false;
    }
    *out = x < min ? min : x > max ? max : x;
    return true;
}

static AttrRead attr_number(const Walk *w, const Node *node, const char *name, double min, double max, double *out)
{
    lua_State *L = w->L;
    AttrRead read = ATTR_ABSENT;
    if (lua_rawgetfield(L, node->value, name) != LUA_TNIL) {
        read = number_in(L, -1, min, max, out) ? ATTR_OK : ATTR_WRONG;
    }
    lua_pop(L, 1);
    return read;
}

static AttrRead attr_vec2(const Walk *w, const Node *node, const char *name, double min, double max, float out[2])
{
    lua_State *L = w->L;
    int top = lua_gettop(L);
    AttrRead read = ATTR_ABSENT;
    if (lua_rawgetfield(L, node->value, name) != LUA_TNIL) {
        int pair = lua_gettop(L);
        double x = 0.0;
        double y = 0.0;
        read = ATTR_WRONG;
        if (lua_type(L, pair) == LUA_TTABLE && lua_objlen(L, pair) == 2) {
            lua_rawgeti(L, pair, 1);
            lua_rawgeti(L, pair, 2);
            if (number_in(L, -2, min, max, &x) && number_in(L, -1, min, max, &y)) {
                out[0] = (float)x;
                out[1] = (float)y;
                read = ATTR_OK;
            }
        }
    }
    lua_settop(L, top);
    return read;
}

static AttrRead attr_string(const Walk *w, const Node *node, const char *name, Bytes *out)
{
    lua_State *L = w->L;
    AttrRead read = ATTR_ABSENT;
    int type = lua_rawgetfield(L, node->value, name);
    if (type == LUA_TSTRING) {
        out->chars = lua_tolstring(L, -1, &out->length);
        read = ATTR_OK;
    } else if (type != LUA_TNIL) {
        read = ATTR_WRONG;
    }
    lua_pop(L, 1);
    return read;
}

static bool attr_truthy(const Walk *w, const Node *node, const char *name)
{
    lua_rawgetfield(w->L, node->value, name);
    bool truthy = lua_toboolean(w->L, -1);
    lua_pop(w->L, 1);
    return truthy;
}

/* The place among the devtools of the tool the intent table at the top of the stack names; false
   when it names none of them. */
static bool intent_tool(const Walk *w, uint8_t *tool)
{
    lua_State *L = w->L;
    if (lua_rawgetfield(L, -1, "tool") != LUA_TSTRING) {
        return false;
    }
    const char *id = lua_tostring(L, -1);
    for (uint32_t i = 0; i < w->devtools->tool_count; i++) {
        if (strcmp(id, w->devtools->tools[i].id) == 0) {
            *tool = (uint8_t)i;
            return true;
        }
    }
    return false;
}

/* The settings a "view_settings" intent names, by MorkViewSetting. */
static const char *const VIEW_SETTING_NAMES[] = {
    [MorkViewSetting_Distance] = "distance",
    [MorkViewSetting_Coarse] = "coarse",
    [MorkViewSetting_Fog] = "fog",
};

/* The setting and offer the intent table at the top of the stack names: a setting of the view settings pane, and
   a place from 1 in its list of offers. False when it names no offer the view model lists, as none does while the
   pane is closed. */
static bool intent_view_offer(const Walk *w, uint8_t *setting, uint8_t *choice)
{
    lua_State *L = w->L;
    const UiViewSettings *pane = w->view_settings;
    const uint32_t counts[] = {
        [MorkViewSetting_Distance] = pane->distance_count,
        [MorkViewSetting_Coarse] = pane->coarse_count,
        [MorkViewSetting_Fog] = pane->fog_count,
    };
    int intent = lua_gettop(L);
    if (lua_rawgetfield(L, intent, "setting") != LUA_TSTRING || lua_rawgetfield(L, intent, "choice") != LUA_TNUMBER) {
        return false;
    }
    const char *name = lua_tostring(L, intent + 1);
    double place = lua_tonumber(L, intent + 2);
    for (size_t i = 0; i < sizeof VIEW_SETTING_NAMES / sizeof *VIEW_SETTING_NAMES; i++) {
        if (strcmp(name, VIEW_SETTING_NAMES[i]) == 0 && place >= 1.0 && place <= (double)counts[i]
            && place == (double)(uint32_t)place) {
            *setting = (uint8_t)i;
            *choice = (uint8_t)((uint32_t)place - 1);
            return true;
        }
    }
    return false;
}

/* An onClick: nothing, or a table whose `verb` names an intent the client knows, and whose `tool`
   names one of the devtools for the verb "tool". */
static AttrRead attr_intent(const Walk *w, const Node *node, UiAsk *out)
{
    lua_State *L = w->L;
    int top = lua_gettop(L);
    AttrRead read = ATTR_ABSENT;
    int type = lua_rawgetfield(L, node->value, "onClick");
    if (type != LUA_TNIL) {
        read = ATTR_WRONG;
        int intent = lua_gettop(L);
        if (type == LUA_TTABLE && lua_rawgetfield(L, intent, "verb") == LUA_TSTRING) {
            const char *verb = lua_tostring(L, -1);
            for (int i = UI_INTENT_NONE + 1; i < UI_INTENTS; i++) {
                if (strcmp(verb, UI_INTENT_VERBS[i]) == 0) {
                    *out = (UiAsk){ .intent = (UiIntent)i };
                    read = ATTR_OK;
                }
            }
            lua_settop(L, intent);
            if (read == ATTR_OK && out->intent == UI_INTENT_TOOL && !intent_tool(w, &out->tool)) {
                read = ATTR_WRONG;
            }
            if (read == ATTR_OK && out->intent == UI_INTENT_VIEW_SETTINGS
                && !intent_view_offer(w, &out->setting, &out->choice)) {
                read = ATTR_WRONG;
            }
        }
    }
    lua_settop(L, top);
    return read;
}

/* What a malformed onClick is told. */
static const char BAD_INTENT[] =
    "onClick is {verb = <an intent's verb>}, as types.luau names them, with tool = <a listed tool's id> for \"tool\""
    " and setting = <distance, coarse or fog>, choice = <a listed offer's place> for \"view_settings\"";

/* --- nodes ----------------------------------------------------------------------------------- */

static void build_node(Walk *w, int value, int depth, uint64_t path);

/* Builds a node's children, one under another or side by side. */
static void build_children(Walk *w, const Node *node, bool across)
{
    lua_State *L = w->L;
    int top = lua_gettop(L);
    int type = lua_rawgetfield(L, node->value, "children");
    if (type == LUA_TNIL) {
        lua_settop(L, top);
        return;
    }
    if (type != LUA_TTABLE) {
        lua_settop(L, top);
        bad(w, node->value, "children is a list of nodes");
        return;
    }
    int children = lua_gettop(L);
    int count = lua_objlen(L, children);
    bool first = true;
    for (int i = 0; i < count && !stopped(w); i++) {
        lua_rawgeti(L, children, i + 1);
        int child = lua_gettop(L);
        if (lua_isnil(L, child) || (lua_isboolean(L, child) && !lua_toboolean(L, child))) {
            /* Skipped, but still a visit, so that a list of nothing costs. */
            visit(w);
        } else {
            if (across && !first) {
                add_bare_cmd(w, UI_DRAW_SAME_LINE);
            }
            first = false;
            build_node(w, child, node->depth + 1, child_path(node->path, (uint32_t)i));
        }
        lua_settop(L, children);
    }
    lua_settop(L, top);
}

static bool read_placement(const Walk *w, const Node *node, UiWindowPlacement *placement)
{
    *placement = (UiWindowPlacement){};
    AttrRead anchor = attr_vec2(w, node, "anchor", 0.0, 1.0, placement->anchor);
    AttrRead offset = attr_vec2(w, node, "offset", -UI_LIST_MAX_EXTENT, UI_LIST_MAX_EXTENT, placement->offset);
    AttrRead size = attr_vec2(w, node, "size", 0.0, UI_LIST_MAX_EXTENT, placement->size);
    if (anchor == ATTR_WRONG || offset == ATTR_WRONG || size == ATTR_WRONG) {
        return false;
    }
    if (anchor == ATTR_OK || offset == ATTR_OK) {
        placement->flags |= UI_WINDOW_PLACED;
    }
    if (size == ATTR_OK) {
        placement->flags |= UI_WINDOW_SIZED;
    }
    return true;
}

static void build_window(Walk *w, const Node *node)
{
    Bytes title;
    if (attr_string(w, node, "title", &title) != ATTR_OK) {
        bad(w, node->value, "a window needs a string title");
        return;
    }
    UiWindowPlacement placement;
    if (!read_placement(w, node, &placement)) {
        bad(w, node->value, "anchor, offset and size are {x, y} pairs of numbers");
        return;
    }
    Bytes name;
    AttrRead named = attr_string(w, node, "id", &name);
    if (named == ATTR_WRONG) {
        bad(w, node->value, "a window's id is a string");
        return;
    }
    int slot = take_window_slot(w->builder, named == ATTR_OK ? named_id(ID_WINDOW, name) : named_id(ID_TITLE, title));
    if (slot == -1) {
        bad(w, node->value, "another window has this id or title");
        return;
    }
    if (slot == -2) {
        bad(w, node->value, "more windows than the UI allows");
        return;
    }
    uint32_t start = w->out->text_used;
    if (!append_label(w, title, UI_LIST_MAX_TITLE, "(untitled)")) {
        return;
    }
    UiDrawCmd *begin = open_cmd(w, UI_DRAW_WINDOW, start);
    if (begin == nullptr) {
        return;
    }
    w->out->windows[slot] = placement;
    begin->slot = (uint8_t)slot;
    build_children(w, node, false);
    close_cmd(w, begin, UI_DRAW_WINDOW_END);
}

static void build_row(Walk *w, const Node *node)
{
    /* A group, so that a row is one item to whatever holds it. */
    UiDrawCmd *begin = open_cmd(w, UI_DRAW_GROUP, w->out->text_used);
    if (begin == nullptr) {
        return;
    }
    build_children(w, node, true);
    close_cmd(w, begin, UI_DRAW_GROUP_END);
}

static void build_text(Walk *w, const Node *node)
{
    Bytes text;
    double wrap = 0.0;
    if (attr_string(w, node, "text", &text) != ATTR_OK) {
        bad(w, node->value, "a text needs a string text");
        return;
    }
    AttrRead wrapped = attr_number(w, node, "wrap", 1.0, UI_LIST_MAX_EXTENT, &wrap);
    if (wrapped == ATTR_WRONG) {
        bad(w, node->value, "wrap is a number of pixels");
        return;
    }
    uint32_t start = w->out->text_used;
    if (!append_line(w, text)) {
        return;
    }
    UiDrawCmd *cmd = add_cmd(w, UI_DRAW_TEXT, start);
    if (cmd != nullptr && wrapped == ATTR_OK) {
        cmd->flags |= UI_DRAW_WRAP;
        cmd->w = (float)wrap;
    }
}

/* A control the player presses, a button or a toggle: its label, id, intent and whether it is
   disabled; nullptr, after noting why, when it is malformed or the list is full. */
static UiDrawCmd *build_control(Walk *w, const Node *node, UiDrawOp op)
{
    Bytes label;
    Bytes name;
    UiAsk ask = {};
    if (attr_string(w, node, "label", &label) != ATTR_OK) {
        bad(w, node->value, "a control needs a string label");
        return nullptr;
    }
    AttrRead named = attr_string(w, node, "id", &name);
    if (named == ATTR_WRONG) {
        bad(w, node->value, "a control's id is a string");
        return nullptr;
    }
    if (attr_intent(w, node, &ask) == ATTR_WRONG) {
        bad(w, node->value, BAD_INTENT);
        return nullptr;
    }
    uint64_t id = named == ATTR_OK ? named_id(ID_BUTTON, name) : node->path;
    if (!claim_id(w->builder, id)) {
        bad(w, node->value, "another control has this id");
        return nullptr;
    }
    uint32_t start = w->out->text_used;
    if (!append_label(w, label, UI_LIST_MAX_LABEL, "(unlabelled)")) {
        return nullptr;
    }
    UiDrawCmd *cmd = add_cmd(w, op, start);
    if (cmd == nullptr) {
        return nullptr;
    }
    cmd->id = id;
    cmd->intent = ask.intent;
    cmd->tool = ask.tool;
    cmd->setting = ask.setting;
    cmd->choice = ask.choice;
    if (attr_truthy(w, node, "disabled")) {
        cmd->flags |= UI_DRAW_DISABLED;
    }
    return cmd;
}

static void build_button(Walk *w, const Node *node)
{
    build_control(w, node, UI_DRAW_BUTTON);
}

static void build_toggle(Walk *w, const Node *node)
{
    UiDrawCmd *cmd = build_control(w, node, UI_DRAW_TOGGLE);
    if (cmd != nullptr && attr_truthy(w, node, "on")) {
        cmd->flags |= UI_DRAW_ON;
    }
}

static void build_separator(Walk *w, const Node *node)
{
    (void)node;
    add_bare_cmd(w, UI_DRAW_SEPARATOR);
}

static void build_space(Walk *w, const Node *node)
{
    double height = 0.0;
    AttrRead read = attr_number(w, node, "height", 0.0, UI_LIST_MAX_EXTENT, &height);
    if (read == ATTR_WRONG) {
        bad(w, node->value, "height is a number of pixels");
        return;
    }
    UiDrawCmd *cmd = add_bare_cmd(w, UI_DRAW_SPACE);
    if (cmd != nullptr) {
        cmd->h = (float)height;
        cmd->flags = read == ATTR_ABSENT ? UI_DRAW_LOOKS_HEIGHT : 0;
    }
}

const char *const UI_NODE_TAGS[UI_NODE_KINDS] = {
    "window", "row", "text", "button", "separator", "space", "toggle",
};

/* Each tag's build, in the order of UI_NODE_TAGS. */
static void (*const BUILDS[UI_NODE_KINDS])(Walk *w, const Node *node) = {
    build_window, build_row, build_text, build_button, build_separator, build_space, build_toggle,
};

static void build_node(Walk *w, int value, int depth, uint64_t path)
{
    lua_State *L = w->L;
    if (!visit(w)) {
        return;
    }
    if (depth > UI_LIST_MAX_DEPTH) {
        bad(w, value, "nested too deep");
        return;
    }
    if (lua_type(L, value) != LUA_TTABLE) {
        bad(w, value, "not a table");
        return;
    }
    int top = lua_gettop(L);
    Node node = { .value = value, .depth = depth, .path = path };
    if (lua_rawgetfield(L, value, "tag") != LUA_TSTRING) {
        lua_settop(L, top);
        bad(w, value, "tag is not a string");
        return;
    }
    node.tag.chars = lua_tolstring(L, -1, &node.tag.length);
    lua_settop(L, top);
    for (int k = 0; k < UI_NODE_KINDS; k++) {
        if (node.tag.length == strlen(UI_NODE_TAGS[k]) && memcmp(node.tag.chars, UI_NODE_TAGS[k], node.tag.length) == 0) {
            BUILDS[k](w, &node);
            return;
        }
    }
    bad(w, value, "unknown tag");
}

void ui_tree_build(UiTreeBuilder *builder, lua_State *L, int tree, const UiViewModel *view, UiDrawList *out)
{
    builder->build++;
    out->panel = ui_view_panel(view);
    out->cmd_count = 0;
    out->text_used = 0;
    out->cut = UI_CUT_NONE;
    Walk w = { .builder = builder, .L = L, .devtools = &view->devtools, .view_settings = &view->view_settings, .out = out };
    int top = lua_gettop(L);
    if (lua_isnil(L, tree) || (lua_isboolean(L, tree) && !lua_toboolean(L, tree))) {
        return;
    }
    /* A table with a tag is a node; one without, a list of them. */
    bool is_list = lua_type(L, tree) == LUA_TTABLE && lua_rawgetfield(L, tree, "tag") == LUA_TNIL;
    lua_settop(L, top);
    if (!is_list) {
        build_node(&w, tree, 0, 0);
        return;
    }
    int count = lua_objlen(L, tree);
    for (int i = 0; i < count && !stopped(&w); i++) {
        lua_rawgeti(L, tree, i + 1);
        int item = lua_gettop(L);
        if (lua_isnil(L, item) || (lua_isboolean(L, item) && !lua_toboolean(L, item))) {
            visit(&w);
        } else {
            build_node(&w, item, 0, child_path(0, (uint32_t)i));
        }
        lua_settop(L, top);
    }
}
