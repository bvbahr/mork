#include "inventory_model.h"

#include <stdio.h>
#include <string.h>

// --- the sample inventory ---------------------------------------------------------------------

static const struct {
    ContainerLayout layout;
    int columns, slots;   // slots; a pile's rows
    int width, height;    // grid; a bag's comes from its kind
    bool open;
    bool on_person;       // else within reach around them: a quick move goes to the other side
} layouts[CONTAINER_COUNT] = {
    [CONTAINER_HOTBAR] = {LAYOUT_SLOTS, 8, 8, 0, 0, true, true},
    [CONTAINER_EQUIPPED] = {LAYOUT_SLOTS, 1, 5, 0, 0, true, true},
    [CONTAINER_POCKETS] = {LAYOUT_GRID, 0, 0, 6, 3, true, true},
    [CONTAINER_BACKPACK] = {LAYOUT_GRID, 0, 0, 0, 0, true, true},
    [CONTAINER_FLOOR] = {LAYOUT_PILE, 0, 12, 0, 0, true, false},
    [CONTAINER_CRATE] = {LAYOUT_GRID, 0, 0, 6, 4, true, false},
};

// The worn slots, by the `worn` a kind names.
static const char *const worn_slots[] = {"head", "torso", "legs", "feet", "back"};

typedef struct SampleItem {
    ContainerId container;
    int x, y;             // slots: the slot is x
    bool rotated;
    const char *kind;
    int count;
    float condition;
    int opens;
} SampleItem;

// Sample data, standing in for what a server would send.
static const SampleItem samples[] = {
    {CONTAINER_HOTBAR, 0, 0, false, "hatchet", 1, 0.82f, -1},
    {CONTAINER_HOTBAR, 1, 0, false, "knife", 1, 0.64f, -1},
    {CONTAINER_HOTBAR, 2, 0, false, "water", 1, 1.0f, -1},
    {CONTAINER_HOTBAR, 3, 0, false, "bandage", 5, 1.0f, -1},
    {CONTAINER_HOTBAR, 4, 0, false, "torch", 2, 1.0f, -1},
    {CONTAINER_HOTBAR, 7, 0, false, "flare", 2, 1.0f, -1},
    {CONTAINER_EQUIPPED, 0, 0, false, "cap", 1, 0.71f, -1},
    {CONTAINER_EQUIPPED, 1, 0, false, "jacket", 1, 0.55f, -1},
    {CONTAINER_EQUIPPED, 2, 0, false, "trousers", 1, 0.8f, -1},
    {CONTAINER_EQUIPPED, 3, 0, false, "boots", 1, 0.38f, -1},
    {CONTAINER_EQUIPPED, 4, 0, false, "backpack", 1, 0.9f, CONTAINER_BACKPACK},
    {CONTAINER_POCKETS, 0, 0, false, "pistol", 1, 0.73f, -1},
    {CONTAINER_POCKETS, 2, 0, false, "shells", 18, 1.0f, -1},
    {CONTAINER_POCKETS, 3, 0, false, "shells", 24, 1.0f, -1},
    {CONTAINER_POCKETS, 2, 1, false, "rounds", 30, 1.0f, -1},
    {CONTAINER_POCKETS, 4, 0, false, "bandage", 4, 1.0f, -1},
    {CONTAINER_POCKETS, 0, 2, true, "torch", 1, 1.0f, -1},
    {CONTAINER_BACKPACK, 0, 0, false, "rifle", 1, 0.82f, -1},
    {CONTAINER_BACKPACK, 1, 0, false, "planks", 8, 1.0f, -1},
    {CONTAINER_BACKPACK, 2, 0, false, "rope", 2, 1.0f, -1},
    {CONTAINER_BACKPACK, 4, 0, false, "medkit", 1, 0.6f, -1},
    {CONTAINER_BACKPACK, 6, 0, false, "tuna", 4, 1.0f, -1},
    {CONTAINER_BACKPACK, 7, 0, false, "beans", 6, 1.0f, -1},
    {CONTAINER_BACKPACK, 6, 1, false, "shells", 10, 1.0f, -1},
    {CONTAINER_BACKPACK, 7, 1, false, "water", 1, 0.5f, -1},
    {CONTAINER_FLOOR, 0, 0, false, "planks", 120, 1.0f, -1},
    {CONTAINER_FLOOR, 0, 0, false, "beans", 9, 1.0f, -1},
    {CONTAINER_FLOOR, 0, 0, false, "water", 1, 0.3f, -1},
    {CONTAINER_FLOOR, 0, 0, false, "rope", 4, 0.9f, -1},
    {CONTAINER_CRATE, 0, 0, false, "nails", 48, 1.0f, -1},
    {CONTAINER_CRATE, 1, 0, false, "beans", 3, 1.0f, -1},
    {CONTAINER_CRATE, 2, 0, false, "medkit", 1, 0.95f, -1},
    {CONTAINER_CRATE, 0, 2, true, "hatchet", 1, 0.4f, -1},
};

enum { SAMPLE_COUNT = sizeof samples / sizeof samples[0], MAX_CONTENT_BYTES = 1 << 16 };

static int kind_by_key(const ViewModel *vm, const char *key) {
    for (int k = 0; k < vm->kind_count; k++) {
        if (strncmp(vm->kinds[k].key, key, sizeof vm->kinds[k].key) == 0) return k;
    }
    return -1;
}

static int32_t reach_of(const ViewModel *vm, int c) {
    const char *name = view_model_container_name(c);
    return mork_handling_place(&vm->handling, (const uint8_t *)name, strlen(name));
}

static bool read_content(ViewModel *vm, const char *path) {
    static char json[MAX_CONTENT_BYTES];
    FILE *file = fopen(path, "rb");
    if (!file) {
        fprintf(stderr, "cannot read the item kinds from %s\n", path);
        return false;
    }
    size_t length = fread(json, 1, sizeof json, file);
    bool whole = feof(file) && !ferror(file);
    fclose(file);
    if (!whole) {
        fprintf(stderr, "%s: cannot be read whole, or is over %d bytes\n", path, MAX_CONTENT_BYTES);
        return false;
    }
    char error[160];
    vm->kind_count = mork_content_parse((const uint8_t *)json, length, vm->kinds, VIEW_MODEL_MAX_KINDS, &vm->handling,
                                        error, sizeof error);
    if (vm->kind_count < 0) {
        fprintf(stderr, "%s: %s\n", path, error);
        return false;
    }
    for (int k = 0; k < vm->kind_count; k++) {
        if (view_model_category_of(&vm->kinds[k]) == CATEGORY_COUNT) {
            fprintf(stderr, "%s: kinds[%d].category: is none the client knows\n", path, k);
            return false;
        }
    }
    for (int c = 0; c < CONTAINER_COUNT; c++) {
        if (reach_of(vm, c) < 0) {
            fprintf(stderr, "%s: handling.reach: has no time for %s\n", path, view_model_container_name(c));
            return false;
        }
    }
    return true;
}

static int grid_cells(const ContainerView *grid) {
    return grid->width * grid->height;
}

static bool grid_put(ViewModel *vm, ContainerView *grid, ItemView item, int x, int y, bool rotated) {
    const MorkKind *kind = &vm->kinds[item.kind];
    if (grid->item_count >= VIEW_MODEL_MAX_ITEMS
        || mork_inv_place(grid->cells, grid_cells(grid), grid->width, item.id, x, y, kind->w, kind->h, rotated) != 0) {
        return false;
    }
    item.x = (int8_t)x;
    item.y = (int8_t)y;
    item.rotated = rotated;
    grid->items[grid->item_count++] = item;
    return true;
}

// A bag's grid is as big as its kind's inside.
static bool size_bag(ViewModel *vm, int container, const MorkKind *kind) {
    ContainerView *bag = &vm->containers[container];
    if (kind->interior_w * kind->interior_h == 0 || kind->interior_w * kind->interior_h > VIEW_MODEL_MAX_CELLS) {
        fprintf(stderr, "a %s cannot hold a grid of %d by %d\n", kind->key, kind->interior_w, kind->interior_h);
        return false;
    }
    bag->width = (uint8_t)kind->interior_w;
    bag->height = (uint8_t)kind->interior_h;
    return true;
}

static void refresh_options(ViewModel *vm);

bool inventory_model_seed(ViewModel *vm, const char *content_path) {
    *vm = (ViewModel){.revision = 1, .player_name = "Ana", .health = 72, .health_max = 100};
    if (!read_content(vm, content_path)) return false;
    for (int c = 0; c < CONTAINER_COUNT; c++) {
        ContainerView *container = &vm->containers[c];
        bool slotted = layouts[c].layout == LAYOUT_SLOTS;
        container->layout = (uint8_t)layouts[c].layout;
        container->columns = (uint8_t)layouts[c].columns;
        container->width = (uint8_t)layouts[c].width;
        container->height = (uint8_t)layouts[c].height;
        container->open = layouts[c].open;
        container->item_count = (uint8_t)(slotted ? layouts[c].slots : 0);
        container->capacity = (uint8_t)(layouts[c].layout == LAYOUT_PILE ? layouts[c].slots : 0);
    }
    for (int i = 0; i < SAMPLE_COUNT; i++) {
        const SampleItem *s = &samples[i];
        int kind = kind_by_key(vm, s->kind);
        if (kind < 0) {
            fprintf(stderr, "%s: no kind '%s', which the sample inventory has\n", content_path, s->kind);
            return false;
        }
        if (s->opens >= 0 && !size_bag(vm, s->opens, &vm->kinds[kind])) return false;
        ItemView item = {.id = (uint32_t)i + 1, .kind = (uint16_t)kind, .count = (uint16_t)s->count,
                         .condition = s->condition, .opens = (int8_t)s->opens};
        ContainerView *container = &vm->containers[s->container];
        if (container->layout == LAYOUT_GRID) {
            if (!grid_put(vm, container, item, s->x, s->y, s->rotated)) {
                fprintf(stderr, "the sample %s does not fit at %d, %d\n", s->kind, s->x, s->y);
                return false;
            }
        } else if (container->layout == LAYOUT_PILE) {
            container->items[container->item_count++] = item;
        } else {
            container->items[s->x] = item;
        }
    }
    refresh_options(vm);
    return true;
}

// --- where items are --------------------------------------------------------------------------

// An item's place in the books: its container, and its slot or entry there.
typedef struct Where {
    int container;
    int index;
} Where;

static ItemView *item_at(ViewModel *vm, Where where) {
    return &vm->containers[where.container].items[where.index];
}

static bool find_in(const ViewModel *vm, int c, uint32_t id, Where *where) {
    const ContainerView *container = &vm->containers[c];
    if (id == 0) return false;
    for (int i = 0; i < container->item_count; i++) {
        if (container->items[i].id == id) {
            *where = (Where){c, i};
            return true;
        }
    }
    return false;
}

static bool find(const ViewModel *vm, uint32_t id, Where *where) {
    for (int c = 0; c < CONTAINER_COUNT; c++) {
        if (find_in(vm, c, id, where)) return true;
    }
    return false;
}

static uint32_t fresh_id(const ViewModel *vm) {
    uint32_t last = 0;
    for (int c = 0; c < CONTAINER_COUNT; c++) {
        const ContainerView *container = &vm->containers[c];
        for (int i = 0; i < container->item_count; i++) {
            if (container->items[i].id > last) last = container->items[i].id;
        }
    }
    return last + 1;
}

static bool within_reach(int c) {
    return c != CONTAINER_BACKPACK;
}

// Where the item that is container `c` lies; false when nothing holds it.
static bool holder_of(const ViewModel *vm, int c, Where *where) {
    for (int h = 0; h < CONTAINER_COUNT; h++) {
        const ContainerView *holder = &vm->containers[h];
        for (int i = 0; i < holder->item_count; i++) {
            if (holder->items[i].id != 0 && holder->items[i].opens == c) {
                *where = (Where){h, i};
                return true;
            }
        }
    }
    return false;
}

// Whether container `c` lies within container `outer`, at any depth.
static bool inside(const ViewModel *vm, int c, int outer) {
    for (int depth = 0; depth < CONTAINER_COUNT; depth++) {
        if (c == outer) return true;
        Where holder;
        if (!holder_of(vm, c, &holder)) return false;
        c = holder.container;
    }
    return false;
}

// Whether the player can reach container `c`: one within reach, or one held by one they can reach.
static bool reachable(const ViewModel *vm, int c) {
    for (int depth = 0; depth < CONTAINER_COUNT; depth++) {
        if (within_reach(c)) return true;
        Where holder;
        if (!holder_of(vm, c, &holder)) return false;
        c = holder.container;
    }
    return false;
}

static bool in_grid(const ContainerView *grid, int x, int y) {
    return x >= 0 && y >= 0 && x < grid->width && y < grid->height;
}

// The item a place names, which must be there and within reach.
static bool source_of(const ViewModel *vm, Place place, Where *where) {
    const ContainerView *container = place.kind == PLACE_ITEM ? NULL : &vm->containers[place.container];
    switch ((PlaceKind)place.kind) {
    case PLACE_NONE: return false;
    case PLACE_ITEM:
        if (!find(vm, place.item, where)) return false;
        break;
    case PLACE_SLOT:
        if (container->layout != LAYOUT_SLOTS || place.index >= container->item_count) return false;
        *where = (Where){place.container, place.index};
        break;
    case PLACE_CELL:
        if (container->layout != LAYOUT_GRID || !in_grid(container, place.x, place.y)) return false;
        if (!find_in(vm, place.container, container->cells[place.y * container->width + place.x], where)) return false;
        break;
    case PLACE_PILE:
    case PLACE_INTO: return false;  // where an item goes, not where one is: a pile's rows are items
    }
    return vm->containers[where->container].items[where->index].id != 0 && reachable(vm, where->container);
}

// The place an item is to go, as a slot, a cell, a pile or a container: an item names the place
// it lies at.
static bool target_of(const ViewModel *vm, Place place, Place *to) {
    *to = place;
    if (place.kind == PLACE_ITEM) {
        Where where;
        if (!find(vm, place.item, &where)) return false;
        const ItemView *item = &vm->containers[where.container].items[where.index];
        *to = (Place){.container = (int8_t)where.container};
        switch ((ContainerLayout)vm->containers[where.container].layout) {
        case LAYOUT_SLOTS: to->kind = PLACE_SLOT, to->index = (int8_t)where.index; break;
        case LAYOUT_GRID: to->kind = PLACE_CELL, to->x = item->x, to->y = item->y; break;
        case LAYOUT_PILE: to->kind = PLACE_PILE; break;
        }
    }
    if (to->container < 0 || to->container >= CONTAINER_COUNT) return false;
    const ContainerView *container = &vm->containers[to->container];
    bool shaped = (to->kind == PLACE_SLOT && container->layout == LAYOUT_SLOTS && to->index < container->item_count)
               || (to->kind == PLACE_CELL && container->layout == LAYOUT_GRID)
               || (to->kind == PLACE_PILE && container->layout == LAYOUT_PILE)
               || to->kind == PLACE_INTO;
    return shaped && reachable(vm, to->container);
}

// The worn slot a kind is worn in, or -1.
static int worn_slot_of(const MorkKind *kind) {
    for (int s = 0; s < (int)(sizeof worn_slots / sizeof worn_slots[0]); s++) {
        if (strncmp(kind->worn, worn_slots[s], sizeof kind->worn) == 0) return s;
    }
    return -1;
}

// Whether `item` may lie in container `c`, at `slot` if it has slots: a worn slot takes what is
// worn there, and no bag goes inside itself.
static bool accepts(const ViewModel *vm, int c, int slot, const ItemView *item) {
    if (item->id == 0) return true;
    if (c == CONTAINER_EQUIPPED && worn_slot_of(&vm->kinds[item->kind]) != slot) return false;
    return item->opens < 0 || !inside(vm, c, item->opens);
}

// Where in container `c` a quick move puts the item at `from`: onto a stack of its kind with
// room, else the first free place; or why it cannot go there. Whether it then fits is the move's
// to say.
static Refusal landing(const ViewModel *vm, Where from, int c, Place *to) {
    const ItemView *item = &vm->containers[from.container].items[from.index];
    const MorkKind *kind = &vm->kinds[item->kind];
    const ContainerView *container = &vm->containers[c];
    bool stacks = kind->stack > 0;
    if (!reachable(vm, c)) return REFUSAL_OUT_OF_REACH;
    if (item->opens >= 0 && inside(vm, c, item->opens)) return REFUSAL_INSIDE_ITSELF;
    *to = (Place){.container = (int8_t)c};
    switch ((ContainerLayout)container->layout) {
    case LAYOUT_SLOTS:
        if (c == CONTAINER_EQUIPPED) {
            int slot = worn_slot_of(kind);
            if (slot < 0) return REFUSAL_NOT_WORN_THERE;
            if (container->items[slot].id != 0) return REFUSAL_SLOT_TAKEN;
            to->kind = PLACE_SLOT, to->index = (int8_t)slot;
            return REFUSAL_NONE;
        }
        for (int pass = 0; pass < 2; pass++) {
            for (int s = 0; s < container->item_count; s++) {
                const ItemView *lying = &container->items[s];
                bool joins = stacks && lying->id != 0 && lying->kind == item->kind && lying->count < kind->stack;
                if (pass == 0 ? joins : lying->id == 0) {
                    to->kind = PLACE_SLOT, to->index = (int8_t)s;
                    return REFUSAL_NONE;
                }
            }
        }
        return REFUSAL_NO_ROOM;
    case LAYOUT_GRID: {
        for (int i = 0; i < container->item_count; i++) {
            const ItemView *lying = &container->items[i];
            if (stacks && lying->kind == item->kind && lying->count < kind->stack) {
                to->kind = PLACE_CELL, to->x = lying->x, to->y = lying->y;
                return REFUSAL_NONE;
            }
        }
        int32_t x, y, rotated;
        if (mork_inv_find_free(container->cells, grid_cells(container), container->width, kind->w, kind->h, 1, &x, &y,
                               &rotated) != 1) {
            return REFUSAL_NO_ROOM;
        }
        to->kind = PLACE_CELL, to->x = (int8_t)x, to->y = (int8_t)y, to->rotated = rotated;
        return REFUSAL_NONE;
    }
    case LAYOUT_PILE: to->kind = PLACE_PILE; return REFUSAL_NONE;
    }
    return REFUSAL_NO_ROOM;
}

// How long moving the item at `from` into container `to` takes, as content times it.
static float handling_seconds(const ViewModel *vm, Where from, int to) {
    const MorkKind *kind = &vm->kinds[vm->containers[from.container].items[from.index].kind];
    float seconds = 0.0f;
    // Seeding checked every container has a reach, and every kind a footprint.
    mork_handling_seconds(&vm->handling, reach_of(vm, from.container), reach_of(vm, to), kind->w * kind->h, &seconds);
    return seconds;
}

// --- changing the books -----------------------------------------------------------------------

// The item as a stack, with the limit of where it is to lie.
static MorkStack stack_of(const ViewModel *vm, const ItemView *item, int count, bool in_pile) {
    const MorkKind *kind = &vm->kinds[item->kind];
    return (MorkStack){.kind = item->kind + 1u, .count = count, .limit = in_pile ? kind->pile : kind->stack};
}

static void remove_item(ViewModel *vm, Where where) {
    ContainerView *container = &vm->containers[where.container];
    if (container->layout == LAYOUT_SLOTS) {
        container->items[where.index] = (ItemView){0};
        return;
    }
    if (container->layout == LAYOUT_GRID) {
        mork_inv_take(container->cells, grid_cells(container), container->width, container->items[where.index].id);
    }
    container->item_count--;
    memmove(&container->items[where.index], &container->items[where.index + 1],
            (size_t)(container->item_count - where.index) * sizeof container->items[0]);
}

static void reduce(ViewModel *vm, Where where, int count) {
    ItemView *item = item_at(vm, where);
    item->count = (uint16_t)(item->count - count);
    if (item->count == 0) remove_item(vm, where);
}

// Takes `count` off the item at `from`: the item itself when that is all of it, else a new item.
static ItemView lift(ViewModel *vm, Where from, int count) {
    ItemView *source = item_at(vm, from);
    ItemView lifted = *source;
    if (count == source->count) {
        remove_item(vm, from);
    } else {
        source->count = (uint16_t)(source->count - count);
        lifted.id = fresh_id(vm);
        lifted.count = (uint16_t)count;
    }
    return lifted;
}

static bool merge(ViewModel *vm, Where from, ItemView *onto, int joins) {
    onto->count = (uint16_t)(onto->count + joins);
    reduce(vm, from, joins);
    return true;
}

static bool move_to_pile(ViewModel *vm, Where from, int count, int c) {
    ContainerView *pile = &vm->containers[c];
    if (from.container == c) return false;
    MorkStack rows[VIEW_MODEL_MAX_ITEMS];
    for (int i = 0; i < pile->item_count; i++) rows[i] = stack_of(vm, &pile->items[i], pile->items[i].count, true);
    MorkStack moving = stack_of(vm, item_at(vm, from), count, true);
    int32_t row, joins;
    int32_t drop = mork_heap_preview(rows, pile->item_count, pile->capacity, &moving, &row, &joins);
    if (drop < 0) return false;
    if (drop == MorkDrop_Merge) return merge(vm, from, &pile->items[row], joins);
    pile->items[pile->item_count++] = lift(vm, from, count);
    return true;
}

static bool move_to_slot(ViewModel *vm, Where from, int count, int c, int slot) {
    ItemView *target = &vm->containers[c].items[slot];
    ItemView *source = item_at(vm, from);
    const MorkKind *kind = &vm->kinds[source->kind];
    if (target == source) return false;
    if (target->id == 0) {
        if (count > (kind->stack > 0 ? kind->stack : 1) || !accepts(vm, c, slot, source)) return false;
        *target = lift(vm, from, count);
        return true;
    }
    // A slot holding a stack takes more of its kind as a pile pocket would, up to the stack limit.
    MorkStack lying = stack_of(vm, target, target->count, false), moving = stack_of(vm, source, count, false);
    int32_t joins;
    if (target->kind == source->kind && mork_stack_preview_pile(&lying, &moving, &joins) == MorkDrop_Merge) {
        return merge(vm, from, target, joins);
    }
    // Else two whole items in slots trade places.
    if (count != source->count || vm->containers[from.container].layout != LAYOUT_SLOTS
        || !accepts(vm, c, slot, source) || !accepts(vm, from.container, from.index, target)) {
        return false;
    }
    ItemView swapped = *target;
    *target = *source;
    *source = swapped;
    return true;
}

static bool move_to_cell(ViewModel *vm, Where from, int count, Place to) {
    ContainerView *grid = &vm->containers[to.container];
    const ItemView *source = item_at(vm, from);
    const MorkKind *kind = &vm->kinds[source->kind];
    // Another item lying on the cell it is dropped on, which it may join.
    Where under_at = {0};
    ItemView *lying = in_grid(grid, to.x, to.y)
                           && find_in(vm, to.container, grid->cells[to.y * grid->width + to.x], &under_at)
                           && grid->items[under_at.index].id != source->id
                       ? &grid->items[under_at.index]
                       : NULL;
    MorkStack moving = stack_of(vm, source, count, false);
    MorkStack under = lying ? stack_of(vm, lying, lying->count, false) : (MorkStack){0};
    // Its own cells do not stand in the way of a whole item moving within its grid.
    uint32_t id = count == source->count && from.container == to.container ? source->id : 0;
    int32_t joins;
    int32_t drop = mork_stack_preview_drop(grid->cells, grid_cells(grid), grid->width, id, to.x, to.y, kind->w, kind->h,
                                           to.rotated, &moving, lying ? &under : NULL, &joins);
    if (drop < 0) return false;
    if (drop == MorkDrop_Merge) return merge(vm, from, lying, joins);
    if (!accepts(vm, to.container, 0, source)) return false;
    ItemView lifted = lift(vm, from, count);
    return grid_put(vm, grid, lifted, to.x, to.y, to.rotated);
}

static bool move_item(ViewModel *vm, const Intent *intent) {
    Where from;
    Place to;
    if (!source_of(vm, intent->from, &from) || !target_of(vm, intent->to, &to)) return false;
    const ItemView *source = item_at(vm, from);
    const MorkKind *kind = &vm->kinds[source->kind];
    // Off a pile, a hand takes what one stack holds.
    bool off_pile = vm->containers[from.container].layout == LAYOUT_PILE;
    int all = off_pile && kind->stack < source->count ? kind->stack : source->count;
    int count = intent->count ? intent->count : all;
    if (count > source->count) return false;
    if (to.kind == PLACE_INTO && (to.container == from.container || landing(vm, from, to.container, &to) != REFUSAL_NONE)) {
        return false;
    }
    switch ((PlaceKind)to.kind) {
    case PLACE_PILE: return move_to_pile(vm, from, count, to.container);
    case PLACE_SLOT: return move_to_slot(vm, from, count, to.container, to.index);
    case PLACE_CELL: return move_to_cell(vm, from, count, to);
    case PLACE_NONE:
    case PLACE_ITEM:
    case PLACE_INTO: break;
    }
    return false;
}

// Whether `intent` would move anything now, tried on a copy.
static bool would_move(const ViewModel *vm, const Intent *intent) {
    static ViewModel trial;
    trial = *vm;
    return move_item(&trial, intent);
}

// --- moves take time --------------------------------------------------------------------------

// Where the item at `from` could go: every container but its own, each with how long the move
// takes or why it cannot go there. Returns how many.
static int options_for(const ViewModel *vm, Where from, MoveOption options[CONTAINER_COUNT]) {
    uint32_t item = vm->containers[from.container].items[from.index].id;
    int count = 0;
    for (int c = 0; c < CONTAINER_COUNT; c++) {
        if (c == from.container) continue;
        Place to;
        Refusal refusal = landing(vm, from, c, &to);
        Intent move = {.verb = INTENT_MOVE_ITEM, .from = {.kind = PLACE_ITEM, .item = item},
                       .to = {.kind = PLACE_INTO, .container = (int8_t)c}};
        if (refusal == REFUSAL_NONE && !would_move(vm, &move)) refusal = REFUSAL_NO_ROOM;
        options[count++] = (MoveOption){.container = (int8_t)c, .refusal = (uint8_t)refusal,
                                        .seconds = handling_seconds(vm, from, c)};
    }
    return count;
}

static void refresh_options(ViewModel *vm) {
    Where from;
    bool shown = find(vm, vm->selected, &from) && reachable(vm, from.container);
    vm->option_count = shown ? options_for(vm, from, vm->options) : 0;
}

static bool moving(const ViewModel *vm, uint32_t item) {
    for (int m = 0; m < vm->move_count; m++) {
        if (vm->moves[m].intent.from.item == item) return true;
    }
    return false;
}

// Queues a move that would go through now; it is checked again when it lands.
static bool queue_move(ViewModel *vm, const Intent *intent, double now) {
    Where from;
    Place to;
    if (vm->move_count == VIEW_MODEL_MAX_MOVES || !source_of(vm, intent->from, &from) || !target_of(vm, intent->to, &to)
        || !would_move(vm, intent)) {
        return false;
    }
    uint32_t item = item_at(vm, from)->id;
    if (moving(vm, item)) return false;
    MoveJob *job = &vm->moves[vm->move_count];
    *job = (MoveJob){.intent = *intent, .from = (int8_t)from.container, .to = to.container,
                     .started = now, .seconds = handling_seconds(vm, from, to.container)};
    // By the item, not the place, which something else may take meanwhile.
    job->intent.from = (Place){.kind = PLACE_ITEM, .item = item};
    vm->move_count++;
    return true;
}

// Moves the item at `at` to the other side, person or vicinity, wherever that is quickest.
static bool quick_move(ViewModel *vm, Place at, double now) {
    Where from;
    if (!source_of(vm, at, &from)) return false;
    MoveOption options[CONTAINER_COUNT];
    int count = options_for(vm, from, options);
    const MoveOption *best = NULL;
    for (int o = 0; o < count; o++) {
        const MoveOption *option = &options[o];
        bool across = layouts[option->container].on_person != layouts[from.container].on_person;
        if (across && option->refusal == REFUSAL_NONE && (!best || option->seconds < best->seconds)) best = option;
    }
    if (!best) return false;
    Intent move = {.verb = INTENT_MOVE_ITEM, .from = {.kind = PLACE_ITEM, .item = item_at(vm, from)->id},
                   .to = {.kind = PLACE_INTO, .container = best->container}};
    return queue_move(vm, &move, now);
}

void inventory_model_tick(ViewModel *vm, double now) {
    bool landed = false;
    while (vm->move_count > 0 && now >= vm->moves[0].started + vm->moves[0].seconds) {
        // Applied whole or not at all: the world may have changed since it was queued.
        static ViewModel draft;
        draft = *vm;
        if (move_item(&draft, &vm->moves[0].intent)) {
            *vm = draft;
        } else {
            fprintf(stderr, "the move of item %u no longer goes through; dropped\n", (unsigned)vm->moves[0].intent.from.item);
        }
        vm->move_count--;
        memmove(&vm->moves[0], &vm->moves[1], (size_t)vm->move_count * sizeof vm->moves[0]);
        if (vm->move_count > 0) vm->moves[0].started = now;
        landed = true;
    }
    if (!landed) return;
    refresh_options(vm);
    vm->revision++;
    vm->time = now;
}

// Makes a stack of `count` (half when 0) out of one, beside it in its container.
static bool split_stack(ViewModel *vm, Place at, int count) {
    Where where;
    if (!source_of(vm, at, &where)) return false;
    ContainerView *container = &vm->containers[where.container];
    ItemView *item = item_at(vm, where);
    int32_t take = count ? count : item->count / 2, left;
    if (container->layout == LAYOUT_PILE || mork_stack_split(item->count, take, &left) < 0) return false;
    ItemView part = *item;
    part.id = fresh_id(vm);
    part.count = (uint16_t)take;
    if (container->layout == LAYOUT_GRID) {
        const MorkKind *kind = &vm->kinds[item->kind];
        int32_t x, y, rotated;
        if (mork_inv_find_free(container->cells, grid_cells(container), container->width, kind->w, kind->h, 1, &x, &y,
                               &rotated) != 1) {
            return false;
        }
        item->count = (uint16_t)left;
        return grid_put(vm, container, part, x, y, rotated);
    }
    for (int s = 0; s < container->item_count; s++) {
        if (container->items[s].id != 0 || !accepts(vm, where.container, s, &part)) continue;
        item->count = (uint16_t)left;
        container->items[s] = part;
        return true;
    }
    return false;
}

static bool drop_item(ViewModel *vm, Place at) {
    Where where;
    if (!source_of(vm, at, &where)) return false;
    const ItemView *item = item_at(vm, where);
    if (item->opens >= 0) vm->containers[item->opens].open = false;
    if (vm->selected == item->id) vm->selected = 0;
    remove_item(vm, where);
    return true;
}

static bool use_item(ViewModel *vm, Place at) {
    Where where;
    if (!source_of(vm, at, &where)) return false;
    ItemCategory category = view_model_category_of(&vm->kinds[item_at(vm, where)->kind]);
    if (category != CATEGORY_FOOD && category != CATEGORY_MEDICAL) return false;
    int heal = category == CATEGORY_MEDICAL ? 25 : 10;
    vm->health = vm->health + heal > vm->health_max ? vm->health_max : vm->health + heal;
    reduce(vm, where, 1);
    return true;
}

static bool select_item(ViewModel *vm, Place at) {
    Where where;
    if (!source_of(vm, at, &where)) return false;
    vm->selected = item_at(vm, where)->id;
    return true;
}

static bool toggle_container(ViewModel *vm, int c) {
    Where holder;
    if (c < 0 || c >= CONTAINER_COUNT || !holder_of(vm, c, &holder) || !reachable(vm, c)) return false;
    vm->containers[c].open = !vm->containers[c].open;
    return true;
}

static bool cancel_moves(ViewModel *vm) {
    if (vm->move_count == 0) return false;
    vm->move_count = 0;
    return true;
}

static bool look_for(ViewModel *vm, const char *text) {
    snprintf(vm->find, sizeof vm->find, "%s", text);
    return true;
}

static bool apply(ViewModel *vm, const Intent *intent, double now) {
    switch (intent->verb) {
    case INTENT_NONE: return false;
    case INTENT_MOVE_ITEM: return queue_move(vm, intent, now);
    case INTENT_QUICK_MOVE: return quick_move(vm, intent->from, now);
    case INTENT_CANCEL_MOVES: return cancel_moves(vm);
    case INTENT_SPLIT_STACK: return split_stack(vm, intent->from, intent->count);
    case INTENT_DROP_ITEM: return drop_item(vm, intent->from);
    case INTENT_USE_ITEM: return use_item(vm, intent->from);
    case INTENT_SELECT_ITEM: return select_item(vm, intent->from);
    case INTENT_TOGGLE_CONTAINER: return toggle_container(vm, intent->container);
    case INTENT_FIND: return look_for(vm, intent->text);
    }
    return false;
}

bool inventory_model_apply(ViewModel *vm, const Intent *intent, double now) {
    // Applied to a draft, so that a step refused part-way leaves nothing half done.
    static ViewModel draft;
    draft = *vm;
    if (!apply(&draft, intent, now)) return false;
    *vm = draft;
    refresh_options(vm);
    vm->revision++;
    vm->time = now;
    return true;
}

void inventory_model_hold(ViewModel *vm, int hotbar_slot) {
    if (hotbar_slot < 0 || hotbar_slot >= vm->containers[CONTAINER_HOTBAR].item_count) return;
    vm->held = hotbar_slot;
    vm->revision++;
}
