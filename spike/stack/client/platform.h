#ifndef MORK_CLIENT_PLATFORM_H
#define MORK_CLIENT_PLATFORM_H

#include <stddef.h>

/* The client owns every byte the core uses; this is where they come from. */

/* Returns a zero-filled block of at least `bytes`, aligned to `alignment`, or NULL. */
void *block_alloc(size_t bytes, size_t alignment);
void block_free(void *block);

void sleep_ms(unsigned milliseconds);

#endif
