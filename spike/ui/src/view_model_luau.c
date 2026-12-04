// strnlen.
#define _POSIX_C_SOURCE 200809L

#include "view_model_luau.h"

#include <string.h>

// --- the view model, out ----------------------------------------------------------------------

static void set_number(lua_State *L, const char *key, double value) {
    lua_pushnumber(L, value);
    lua_setfield(L, -2, key);
}

static void set_boolean(lua_State *L, const char *key, bool value) {
    lua_pushboolean(L, value);
    lua_setfield(L, -2, key);
}

static void set_name(lua_State *L, const char *key, const char *text) {
    lua_pushstring(L, text);
    lua_setfield(L, -2, key);
}

// A string held in a fixed field, not necessarily NUL-terminated.
static void set_text(lua_State *L, const char *key, const char *text, size_t capacity) {
    lua_pushlstring(L, text, strnlen(text, capacity));
    lua_setfield(L, -2, key);
}

// Freezes the table on top and files it under `key` in the one below.
static void set_frozen(lua_State *L, const char *key) {
    lua_setreadonly(L, -1, 1);
    lua_setfield(L, -2, key);
}

// Freezes the table on top and files it at `index` (from 1) in the one below.
static void seti_frozen(lua_State *L, int index) {
    lua_setreadonly(L, -1, 1);
    lua_rawseti(L, -2, index);
}

// How the item stacks: its kind and the limits of a stack in a grid and in a pile.
static void push_stack(lua_State *L, const MorkKind *kind) {
    lua_createtable(L, 0, 3);
    set_text(L, "kind", kind->key, sizeof kind->key);
    set_number(L, "limit", kind->stack);
    set_number(L, "pile", kind->pile);
}

// Pushes the item, or `false` for none.
static void push_item(lua_State *L, const ViewModel *vm, const ItemView *item, bool in_grid) {
    if (item->id == 0) {
        lua_pushboolean(L, 0);
        return;
    }
    const MorkKind *kind = &vm->kinds[item->kind];
    lua_createtable(L, 0, 16);
    set_number(L, "id", item->id);
    set_text(L, "kind", kind->key, sizeof kind->key);
    set_text(L, "name", kind->name, sizeof kind->name);
    if (kind->short_name[0] != '\0') set_text(L, "short", kind->short_name, sizeof kind->short_name);
    set_name(L, "category", view_model_category_name(view_model_category_of(kind)));
    set_number(L, "count", item->count);
    set_number(L, "weight", kind->weight);
    set_number(L, "condition", item->condition);
    set_number(L, "w", kind->w);
    set_number(L, "h", kind->h);
    if (kind->stack > 0) {
        push_stack(L, kind);
        set_frozen(L, "stack");
    }
    if (item->opens >= 0) set_name(L, "opens", view_model_container_name(item->opens));
    if (in_grid) {
        set_number(L, "x", item->x);
        set_number(L, "y", item->y);
        set_boolean(L, "rotated", item->rotated);
    }
    lua_setreadonly(L, -1, 1);
}

// Files the container's items, as a frozen array, under `key`.
static void set_items(lua_State *L, const char *key, const ViewModel *vm, const ContainerView *container, bool in_grid) {
    lua_createtable(L, container->item_count, 0);
    for (int i = 0; i < container->item_count; i++) {
        push_item(L, vm, &container->items[i], in_grid);
        lua_rawseti(L, -2, i + 1);
    }
    set_frozen(L, key);
}

static void push_container(lua_State *L, const ViewModel *vm, const ContainerView *container) {
    lua_createtable(L, 0, 6);
    switch ((ContainerLayout)container->layout) {
    case LAYOUT_SLOTS:
        set_name(L, "layout", "slots");
        set_number(L, "columns", container->columns);
        set_items(L, "slots", vm, container, false);
        break;
    case LAYOUT_GRID:
        set_name(L, "layout", "grid");
        set_number(L, "width", container->width);
        set_number(L, "height", container->height);
        set_items(L, "items", vm, container, true);
        break;
    case LAYOUT_PILE:
    default:
        set_name(L, "layout", "pile");
        set_number(L, "capacity", container->capacity);
        set_items(L, "rows", vm, container, false);
        break;
    }
    set_boolean(L, "open", container->open);
    lua_setreadonly(L, -1, 1);
}

// {to = "crate", seconds = 1.4}, or {to = "equipped", seconds = 2.1, refusal = "not-worn-there"}
static void push_option(lua_State *L, const MoveOption *option) {
    lua_createtable(L, 0, 3);
    set_name(L, "to", view_model_container_name(option->container));
    set_number(L, "seconds", option->seconds);
    if (option->refusal != REFUSAL_NONE) set_name(L, "refusal", view_model_refusal_name(option->refusal));
}

// {item = 12, from = "pockets", to = "crate", seconds = 2.0, elapsed = 0.5}, `elapsed` as of the
// model's time, which only the move under way has.
static void push_move(lua_State *L, const ViewModel *vm, const MoveJob *move) {
    lua_createtable(L, 0, 5);
    set_number(L, "item", move->intent.from.item);
    set_name(L, "from", view_model_container_name(move->from));
    set_name(L, "to", view_model_container_name(move->to));
    set_number(L, "seconds", move->seconds);
    if (move == &vm->moves[0]) set_number(L, "elapsed", vm->time - move->started);
}

void view_model_luau_push(lua_State *L, const ViewModel *vm) {
    lua_createtable(L, 0, 11);
    lua_createtable(L, 0, CONTAINER_COUNT);
    for (int c = 0; c < CONTAINER_COUNT; c++) {
        push_container(L, vm, &vm->containers[c]);
        lua_setfield(L, -2, view_model_container_name(c));
    }
    set_frozen(L, "containers");
    lua_createtable(L, vm->option_count, 0);
    for (int o = 0; o < vm->option_count; o++) {
        push_option(L, &vm->options[o]);
        seti_frozen(L, o + 1);
    }
    set_frozen(L, "options");
    lua_createtable(L, vm->move_count, 0);
    for (int m = 0; m < vm->move_count; m++) {
        push_move(L, vm, &vm->moves[m]);
        seti_frozen(L, m + 1);
    }
    set_frozen(L, "moves");
    set_text(L, "find", vm->find, sizeof vm->find);
    set_text(L, "player", vm->player_name, sizeof vm->player_name);
    set_number(L, "items", view_model_item_count(vm));
    set_number(L, "health", vm->health);
    set_number(L, "healthMax", vm->health_max);
    set_number(L, "held", vm->held);
    if (vm->selected) set_number(L, "selected", vm->selected);
    set_number(L, "revision", (double)vm->revision);
    lua_setreadonly(L, -1, 1);
}

// --- intents, in ------------------------------------------------------------------------------

static const struct {
    const char *name;
    IntentVerb verb;
} verbs[] = {
    {"moveItem", INTENT_MOVE_ITEM},
    {"quickMove", INTENT_QUICK_MOVE},
    {"cancelMoves", INTENT_CANCEL_MOVES},
    {"splitStack", INTENT_SPLIT_STACK},
    {"dropItem", INTENT_DROP_ITEM},
    {"useItem", INTENT_USE_ITEM},
    {"selectItem", INTENT_SELECT_ITEM},
    {"toggleContainer", INTENT_TOGGLE_CONTAINER},
    {"find", INTENT_FIND},
};

// Pushes field `name` of the table at `table`, nil when it is not a table or lacks it; returns its
// stack index. The caller restores the stack.
static int field(lua_State *L, int table, const char *name) {
    if (lua_type(L, table) == LUA_TTABLE) {
        lua_pushstring(L, name);
        lua_rawget(L, table);
    } else {
        lua_pushnil(L);
    }
    return lua_gettop(L);
}

static bool is_string(lua_State *L, int index, const char *text) {
    size_t length;
    const char *bytes;
    return lua_type(L, index) == LUA_TSTRING && (bytes = lua_tolstring(L, index, &length), length == strlen(text))
        && memcmp(bytes, text, length) == 0;
}

static int container_of(lua_State *L, int index) {
    if (lua_type(L, index) != LUA_TSTRING) return -1;
    size_t length;
    const char *name = lua_tolstring(L, index, &length);
    return view_model_container_by_name(name, length);
}

// An integer from `min` to `max`, or false.
static bool integer_in(lua_State *L, int index, int32_t min, int32_t max, int32_t *out) {
    if (lua_type(L, index) != LUA_TNUMBER) return false;
    double number = lua_tonumber(L, index);
    if (!(number >= min && number <= max) || number != (double)(int32_t)number) return false;
    *out = (int32_t)number;
    return true;
}

// {kind = "slot", container = "hotbar", index = 3}
static bool read_slot_place(lua_State *L, int place, Place *out) {
    int32_t index;
    int container = container_of(L, field(L, place, "container"));
    if (container < 0 || !integer_in(L, field(L, place, "index"), 0, VIEW_MODEL_MAX_ITEMS - 1, &index)) return false;
    *out = (Place){.kind = PLACE_SLOT, .container = (int8_t)container, .index = (int8_t)index};
    return true;
}

// {kind = "item", id = 12}
static bool read_item_place(lua_State *L, int place, Place *out) {
    int index = field(L, place, "id");
    double id = lua_type(L, index) == LUA_TNUMBER ? lua_tonumber(L, index) : 0.0;
    if (!(id >= 1.0 && id <= (double)UINT32_MAX && id == (double)(uint32_t)id)) return false;
    *out = (Place){.kind = PLACE_ITEM, .item = (uint32_t)id};
    return true;
}

// {kind = "cell", container = "pockets", x = 1, y = 0, rotated = true}
static bool read_cell_place(lua_State *L, int place, Place *out) {
    int32_t x, y;
    int container = container_of(L, field(L, place, "container"));
    if (container < 0 || !integer_in(L, field(L, place, "x"), 0, VIEW_MODEL_MAX_CELLS - 1, &x)
        || !integer_in(L, field(L, place, "y"), 0, VIEW_MODEL_MAX_CELLS - 1, &y)) {
        return false;
    }
    *out = (Place){.kind = PLACE_CELL, .container = (int8_t)container, .x = (int8_t)x, .y = (int8_t)y,
                   .rotated = lua_toboolean(L, field(L, place, "rotated"))};
    return true;
}

// {kind = "pile", container = "floor"} or {kind = "into", container = "crate"}
static bool read_container_place(lua_State *L, int place, PlaceKind kind, Place *out) {
    int container = container_of(L, field(L, place, "container"));
    if (container < 0) return false;
    *out = (Place){.kind = (uint8_t)kind, .container = (int8_t)container};
    return true;
}

static bool read_place(lua_State *L, int place, Place *out) {
    int top = lua_gettop(L);
    int kind = field(L, place, "kind");
    bool read = false;
    if (is_string(L, kind, "slot")) read = read_slot_place(L, place, out);
    else if (is_string(L, kind, "item")) read = read_item_place(L, place, out);
    else if (is_string(L, kind, "cell")) read = read_cell_place(L, place, out);
    else if (is_string(L, kind, "pile")) read = read_container_place(L, place, PLACE_PILE, out);
    else if (is_string(L, kind, "into")) read = read_container_place(L, place, PLACE_INTO, out);
    lua_settop(L, top);
    return read;
}

// `name` of the intent, as a place.
static bool read_place_field(lua_State *L, int intent, const char *name, Place *out) {
    int top = lua_gettop(L);
    bool read = read_place(L, field(L, intent, name), out);
    lua_settop(L, top);
    return read;
}

// `count`, when given, is at least one.
static bool read_count(lua_State *L, int intent, int *count) {
    int top = lua_gettop(L);
    int index = field(L, intent, "count");
    int32_t n = 0;
    bool read = lua_isnil(L, index) || integer_in(L, index, 1, UINT16_MAX, &n);
    lua_settop(L, top);
    *count = n;
    return read;
}

// `text`, a string that fits.
static bool read_text(lua_State *L, int intent, char text[INTENT_MAX_TEXT]) {
    int top = lua_gettop(L);
    int index = field(L, intent, "text");
    size_t length = 0;
    const char *bytes = lua_type(L, index) == LUA_TSTRING ? lua_tolstring(L, index, &length) : NULL;
    bool read = bytes && length < INTENT_MAX_TEXT && !memchr(bytes, 0, length);
    if (read) {
        memcpy(text, bytes, length);
        text[length] = '\0';
    }
    lua_settop(L, top);
    return read;
}

static bool read_container(lua_State *L, int intent, int8_t *out) {
    int top = lua_gettop(L);
    int container = container_of(L, field(L, intent, "id"));
    lua_settop(L, top);
    *out = (int8_t)container;
    return container >= 0;
}

bool intent_read_luau(lua_State *L, int index, Intent *out) {
    index = lua_absindex(L, index);
    int top = lua_gettop(L);
    int verb = field(L, index, "verb");
    *out = (Intent){.verb = INTENT_NONE, .container = -1};
    for (size_t v = 0; v < sizeof verbs / sizeof verbs[0]; v++) {
        if (is_string(L, verb, verbs[v].name)) out->verb = verbs[v].verb;
    }
    lua_settop(L, top);
    switch (out->verb) {
    case INTENT_NONE: return false;
    case INTENT_MOVE_ITEM:
        return read_place_field(L, index, "from", &out->from) && read_place_field(L, index, "to", &out->to)
            && read_count(L, index, &out->count);
    case INTENT_SPLIT_STACK: return read_place_field(L, index, "at", &out->from) && read_count(L, index, &out->count);
    case INTENT_QUICK_MOVE:
    case INTENT_DROP_ITEM:
    case INTENT_USE_ITEM:
    case INTENT_SELECT_ITEM: return read_place_field(L, index, "at", &out->from);
    case INTENT_CANCEL_MOVES: return true;
    case INTENT_TOGGLE_CONTAINER: return read_container(L, index, &out->container);
    case INTENT_FIND: return read_text(L, index, out->text);
    }
    return false;
}
