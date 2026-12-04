#ifndef MORK_CLIENT_PLATFORM_H
#define MORK_CLIENT_PLATFORM_H

#include <stddef.h>
#include <stdint.h>

/* The client owns every byte the core uses; this is where they come from. */

/* Returns a zero-filled block of at least `bytes`, aligned to `alignment`, or nullptr. */
void *block_alloc(size_t bytes, size_t alignment);
void block_free(void *block);

void sleep_ms(unsigned milliseconds);

/* Milliseconds on a clock that only moves forward, from an arbitrary start. */
uint64_t now_ms(void);
/* Nanoseconds on the same kind of clock, for timing work within a frame. */
uint64_t now_ns(void);

#endif
