#ifndef MORK_CLIENT_PLATFORM_H
#define MORK_CLIENT_PLATFORM_H

#include <stddef.h>
#include <stdint.h>

/* The client owns every byte the core uses; this is where they come from. */

/* Returns a zero-filled block of `bytes`, aligned to `alignment`, or NULL. Pages are not
   touched until used, so resident memory shows what the core really wrote. */
void *block_alloc(size_t bytes, size_t alignment);
void block_free(void *block, size_t bytes);

/* Whether later blocks may be backed by huge pages. With them, touching one byte makes a
   whole 2 MiB resident, so a large session block stops growing with what is written; off by
   default (a block is then resident only as far as the core has written it). */
void block_allow_huge_pages(int allowed);

void sleep_us(unsigned microseconds);

/* CPU time this process has used so far, in user and in kernel mode (the kernel's share is
   mostly futex wake-ups and sleeps for this pattern), across all its threads. */
void cpu_times(uint64_t *user_ns, uint64_t *kernel_ns);

/* Resident set size of this process in bytes, or 0 when unknown. */
size_t resident_bytes(void);

#endif
