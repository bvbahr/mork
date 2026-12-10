#ifndef MORK_CLIENT_KIT_KEYS_H
#define MORK_CLIENT_KIT_KEYS_H

#include <stdint.h>

#include "mork_core.h"

/* The kit slot a key takes into the hand. The keys are the client's settings (`kit_slot_keys`), bound
   before any world is joined and read while no content is held, so a key chooses among the slots any
   kit may have; whether the joined world's kit has the slot is walk_step's to judge, once the player
   is in that world. */

/* The slot `key_code` chooses by `keys`: false when it chooses none. The code 0 chooses none: it is the
   code of a slot no key binds, and the one sokol gives a key it has no code for. */
bool kit_key_slot(const uint32_t keys[MORK_MAX_KIT_SLOTS], uint32_t key_code, uint8_t *slot);

#endif
