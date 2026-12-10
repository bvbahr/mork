/* Which slot a key chooses with no content held, as before a join and on the screens around it: the
   slot its key binds, none past the slots any kit may have, and none for a key no slot binds or sokol
   has no code for (unit_test.h). */

#include "kit_keys.h"
#include "test_check.h"
#include "unit_test.h"

/* The slot `key_code` chooses, or -1 for none. */
static int chosen(const uint32_t keys[MORK_MAX_KIT_SLOTS], uint32_t key_code)
{
    uint8_t slot = 0;
    return kit_key_slot(keys, key_code, &slot) ? slot : -1;
}

void kit_keys_checks(void)
{
    /* Keys for the first three slots only, as content may bind fewer keys than slots. */
    const uint32_t keys[MORK_MAX_KIT_SLOTS] = { '1', '2', '3' };
    check(chosen(keys, '1') == 0, "the first slot's key chooses it: %d", chosen(keys, '1'));
    check(chosen(keys, '3') == 2, "the last bound slot's key chooses it: %d", chosen(keys, '3'));
    check(chosen(keys, 0) == -1, "a key sokol has no code for takes no unbound slot: %d", chosen(keys, 0));
    check(chosen(keys, 'Q') == -1, "a key no slot binds chooses nothing: %d", chosen(keys, 'Q'));
    /* Every slot any kit may have bound: the last chooses the last of them, and no key one past it. */
    uint32_t every[MORK_MAX_KIT_SLOTS] = {};
    for (uint32_t at = 0; at < MORK_MAX_KIT_SLOTS; at++) {
        every[at] = 'A' + at;
    }
    int last = chosen(every, 'A' + MORK_MAX_KIT_SLOTS - 1);
    check(last == MORK_MAX_KIT_SLOTS - 1, "the last slot any kit may have is chosen by its key: %d", last);
    int past = chosen(every, 'A' + MORK_MAX_KIT_SLOTS);
    check(past == -1, "no key chooses a slot past every kit's: %d", past);
}
