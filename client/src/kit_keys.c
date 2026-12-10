#include "kit_keys.h"

bool kit_key_slot(const uint32_t keys[MORK_MAX_KIT_SLOTS], uint8_t kit_slots, uint32_t key_code, uint8_t *slot)
{
    if (key_code == 0) {
        return false;
    }
    /* The content holds a key to one slot at most, so the first that binds it is the one. */
    for (uint8_t at = 0; at < kit_slots; at++) {
        if (keys[at] == key_code) {
            *slot = at;
            return true;
        }
    }
    return false;
}
