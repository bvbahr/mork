#ifndef SCRIPT_POOL_H
#define SCRIPT_POOL_H

#include <setjmp.h>
#include <stdbool.h>
#include <stddef.h>

// The memory UI scripts run in: one block the client owns, managed by a coalescing (TLSF)
// allocator that counts live bytes. Janet's allocator macros point here (janet/janetconf.h).
//
// Crossing the soft limit calls a hook once, to interrupt the script; it re-arms when cleared.
// Exhausting the block unwinds to the host's jump buffer: the VM is then broken and must be
// thrown away with script_pool_reset(), never touched again.
//
// Pinned allocations come from a small region at the block's front that a reset keeps, for state
// that must outlive the VM, such as the snapshot a reset restores the VM from.

void script_pool_init(void *block, size_t size, size_t pinned_size);
// Frees every unpinned allocation at once.
void script_pool_reset(void);

// While on, allocations are pinned.
void script_pool_pinning(bool on);

void script_pool_set_soft_limit(size_t live_bytes, void (*on_cross)(void));
bool script_pool_soft_tripped(void);
void script_pool_rearm_soft_limit(void);

// Where exhaustion unwinds to; NULL aborts instead, for code that must never reach the cap.
void script_pool_set_unwind(jmp_buf *unwind);

size_t script_pool_live(void);
size_t script_pool_capacity(void);

// The allocator Janet calls, and exhaustion as Janet reports it.
void *script_pool_malloc(size_t size);
void *script_pool_realloc(void *ptr, size_t size);
void *script_pool_calloc(size_t count, size_t size);
void script_pool_free(void *ptr);
_Noreturn void script_pool_exhausted(void);

#endif
