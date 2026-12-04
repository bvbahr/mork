#include "view_model.h"

#include <string.h>

static const char *const container_names[CONTAINER_COUNT] = {
    [CONTAINER_HOTBAR] = "hotbar",
    [CONTAINER_EQUIPPED] = "equipped",
    [CONTAINER_POCKETS] = "pockets",
    [CONTAINER_BACKPACK] = "backpack",
    [CONTAINER_FLOOR] = "floor",
    [CONTAINER_CRATE] = "crate",
};

static const char *const category_names[CATEGORY_COUNT] = {
    [CATEGORY_WEAPON] = "weapon",
    [CATEGORY_AMMO] = "ammo",
    [CATEGORY_TOOL] = "tool",
    [CATEGORY_FOOD] = "food",
    [CATEGORY_MEDICAL] = "medical",
    [CATEGORY_MATERIAL] = "material",
    [CATEGORY_CLOTHING] = "clothing",
    [CATEGORY_CONTAINER] = "container",
};

static const char *const refusal_names[REFUSAL_COUNT] = {
    [REFUSAL_NONE] = "none",
    [REFUSAL_OUT_OF_REACH] = "out-of-reach",
    [REFUSAL_NOT_WORN_THERE] = "not-worn-there",
    [REFUSAL_SLOT_TAKEN] = "slot-taken",
    [REFUSAL_INSIDE_ITSELF] = "inside-itself",
    [REFUSAL_NO_ROOM] = "no-room",
};

const char *view_model_refusal_name(Refusal refusal) {
    return refusal_names[refusal];
}

const char *view_model_container_name(ContainerId id) {
    return container_names[id];
}

const char *view_model_category_name(ItemCategory category) {
    return category_names[category];
}

int view_model_container_by_name(const char *name, size_t length) {
    for (int i = 0; i < CONTAINER_COUNT; i++) {
        if (strlen(container_names[i]) == length && memcmp(container_names[i], name, length) == 0) return i;
    }
    return -1;
}

ItemCategory view_model_category_of(const MorkKind *kind) {
    for (int c = 0; c < CATEGORY_COUNT; c++) {
        if (strncmp(kind->category, category_names[c], sizeof kind->category) == 0) return (ItemCategory)c;
    }
    return CATEGORY_COUNT;
}

int view_model_item_count(const ViewModel *vm) {
    int count = 0;
    for (int c = 0; c < CONTAINER_COUNT; c++) {
        const ContainerView *container = &vm->containers[c];
        for (int i = 0; i < container->item_count; i++) count += container->items[i].id != 0;
    }
    return count;
}
