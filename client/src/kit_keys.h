#ifndef MORK_CLIENT_KIT_KEYS_H
#define MORK_CLIENT_KIT_KEYS_H

#include <stdint.h>

#include "mork_core.h"

/* The kit slot a key takes into the hand. The keys are the client's settings (`kit_slot_keys`), bound
   before any world is joined, while the kit is the joined world's: a key for a slot that world's kit
   lacks chooses nothing. */

/* The slot `key_code` chooses, by `keys`, in a kit of `kit_slots` (at most MORK_MAX_KIT_SLOTS): false
   when it chooses none. The code 0 chooses none: it is the code of a slot no key binds, and the one
   sokol gives a key it has no code for. */
bool kit_key_slot(const uint32_t keys[MORK_MAX_KIT_SLOTS], uint8_t kit_slots, uint32_t key_code, uint8_t *slot);

#endif
