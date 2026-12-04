#include "view_model.h"

#include <string.h>

static const char *const container_names[CONTAINER_COUNT] = {
    [CONTAINER_HOTBAR] = "hotbar",
    [CONTAINER_EQUIPPED] = "equipped",
    [CONTAINER_POCKETS] = "pockets",
    [CONTAINER_BACKPACK] = "backpack",
    [CONTAINER_POUCH] = "pouch",
};

static const char *const category_names[CATEGORY_COUNT] = {
    [CATEGORY_WEAPON] = "weapon",
    [CATEGORY_TOOL] = "tool",
    [CATEGORY_FOOD] = "food",
    [CATEGORY_MEDICAL] = "medical",
    [CATEGORY_MATERIAL] = "material",
    [CATEGORY_CLOTHING] = "clothing",
    [CATEGORY_CONTAINER] = "container",
};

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

int view_model_item_count(const ViewModel *vm) {
    int count = 0;
    for (int c = 0; c < CONTAINER_COUNT; c++) {
        for (int s = 0; s < vm->containers[c].slot_count; s++) count += vm->containers[c].slots[s].id != 0;
    }
    return count;
}
