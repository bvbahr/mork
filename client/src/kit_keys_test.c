/* Which slot a key chooses: one of the joined kit's, none past it, and none for a key no slot binds
   or sokol has no code for (unit_test.h). */

#include "kit_keys.h"
#include "test_check.h"
#include "unit_test.h"

/* The slot `key_code` chooses, or -1 for none. */
static int chosen(const uint32_t keys[MORK_MAX_KIT_SLOTS], uint8_t kit_slots, uint32_t key_code)
{
    uint8_t slot = 0;
    return kit_key_slot(keys, kit_slots, key_code, &slot) ? slot : -1;
}

void kit_keys_checks(void)
{
    /* Keys for the first three slots only, as content may bind fewer keys than slots. */
    const uint32_t keys[MORK_MAX_KIT_SLOTS] = { '1', '2', '3' };
    check(chosen(keys, 3, '1') == 0, "the first slot's key chooses it: %d", chosen(keys, 3, '1'));
    check(chosen(keys, 3, '3') == 2, "the last slot's key chooses it: %d", chosen(keys, 3, '3'));
    check(chosen(keys, 2, '3') == -1, "a key past the joined kit chooses nothing: %d", chosen(keys, 2, '3'));
    check(chosen(keys, 4, 0) == -1, "a key sokol has no code for takes no unbound slot: %d", chosen(keys, 4, 0));
    check(chosen(keys, 4, 'Q') == -1, "a key no slot binds chooses nothing: %d", chosen(keys, 4, 'Q'));
}
