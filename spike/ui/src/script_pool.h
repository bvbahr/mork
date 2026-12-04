#ifndef SCRIPT_POOL_H
#define SCRIPT_POOL_H

#include <setjmp.h>
#include <stdbool.h>
#include <stddef.h>

// The memory UI scripts run in: one block the client owns, managed by a coalescing (TLSF)
// allocator that counts live bytes. Janet's allocator macros point here (janet/janetconf.h).
// Each thread has its own pool, as it has its own Janet VM; every call acts on the caller's.
//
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

// Where exhaustion unwinds to; NULL aborts instead, for code that must never reach the cap.
void script_pool_set_unwind(jmp_buf *unwind);

size_t script_pool_live(void);
// Bytes used of the pinned region, which `script_pool_live` leaves out.
size_t script_pool_pinned_used(void);
size_t script_pool_capacity(void);

// The allocator Janet calls, and exhaustion as Janet reports it: by unwinding.
void *script_pool_malloc(size_t size);
void *script_pool_realloc(void *ptr, size_t size);
void *script_pool_calloc(size_t count, size_t size);
void script_pool_free(void *ptr);
_Noreturn void script_pool_exhausted(void);

// The same, but exhaustion is NULL, for a VM such as Luau's whose allocator is allowed to refuse
// (it keeps its state and raises an out-of-memory error); a refused resize leaves `ptr` as it was.
void *script_pool_try_malloc(size_t size);
void *script_pool_try_realloc(void *ptr, size_t size);

#endif
