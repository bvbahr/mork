#ifndef MORK_CLIENT_PLATFORM_H
#define MORK_CLIENT_PLATFORM_H

#include <stddef.h>
#include <stdint.h>

/* The client owns every byte the core uses; this is where they come from. */

/* Returns a zero-filled block of at least `bytes`, aligned to `alignment`, or nullptr. */
void *block_alloc(size_t bytes, size_t alignment);
void block_free(void *block);

void sleep_ms(unsigned milliseconds);

/* Nanoseconds, and milliseconds, on a clock that only moves forward, from an arbitrary start. */
uint64_t now_ns(void);
uint64_t now_ms(void);

/* Nanoseconds of CPU the calling thread has used. A thread that waits on the driver, as a frame
   does for the screen, uses none, so this measures the work and not the wait. Windows counts it
   only at each scheduler tick (about 16 ms), so there a short span reads as 0 or a tick. */
uint64_t thread_cpu_ns(void);

/* The process's resident memory, in bytes, stored in `out`; false when the system will not say. */
bool resident_bytes(uint64_t *out);

#endif
