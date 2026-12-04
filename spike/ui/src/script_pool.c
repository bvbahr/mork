#include "script_pool.h"

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <threads.h>

#include "tlsf.h"

// Under ASan, memory the scripts do not own is poisoned, so overflows and use after free inside
// the pool are still caught. TLSF itself is built uninstrumented, so its own bookkeeping in that
// memory goes unchecked.
#if defined(__SANITIZE_ADDRESS__)
#include <sanitizer/asan_interface.h>
#define POISON(ptr, size) ASAN_POISON_MEMORY_REGION((ptr), (size))
#define UNPOISON(ptr, size) ASAN_UNPOISON_MEMORY_REGION((ptr), (size))
#else
#define POISON(ptr, size) ((void)(ptr), (void)(size))
#define UNPOISON(ptr, size) ((void)(ptr), (void)(size))
#endif

enum { PIN_ALIGN = 16 };

// One pool per thread, as Janet keeps one VM per thread.
static thread_local struct {
    uint8_t *block;
    size_t size;
    // [block, pinned_end): the pinned region, bump-allocated up to pinned_top
    uint8_t *pinned_top, *pinned_end;
    bool pinning;
    tlsf_t tlsf;
    size_t live;
    jmp_buf *unwind;
} pool;

void script_pool_init(void *block, size_t size, size_t pinned_size) {
    pool.block = block;
    pool.size = size;
    pool.pinned_top = pool.block;
    pool.pinned_end = pool.block + pinned_size;
    POISON(pool.block, pinned_size);
    script_pool_reset();
}

void script_pool_reset(void) {
    size_t tlsf_bytes = pool.size - (size_t)(pool.pinned_end - pool.block);
    UNPOISON(pool.pinned_end, tlsf_bytes);
    pool.tlsf = tlsf_create_with_pool(pool.pinned_end, tlsf_bytes);
    if (!pool.tlsf) {
        fprintf(stderr, "script pool: %zu bytes is too small\n", tlsf_bytes);
        abort();
    }
    // Everything past TLSF's control structure is free memory nobody owns yet.
    uint8_t *free_start = pool.pinned_end + tlsf_size();
    POISON(free_start, (size_t)(pool.block + pool.size - free_start));
    pool.live = 0;
}

void script_pool_pinning(bool on) {
    pool.pinning = on;
}

void script_pool_set_unwind(jmp_buf *unwind) {
    pool.unwind = unwind;
}

size_t script_pool_live(void) {
    return pool.live;
}

size_t script_pool_pinned_used(void) {
    return (size_t)(pool.pinned_top - pool.block);
}

size_t script_pool_capacity(void) {
    return pool.size;
}

_Noreturn void script_pool_exhausted(void) {
    if (!pool.unwind) {
        fprintf(stderr, "script pool exhausted outside a guarded call\n");
        abort();
    }
    longjmp(*pool.unwind, 1);
}

static bool is_pinned(const void *ptr) {
    const uint8_t *p = ptr;
    return p >= pool.block && p < pool.pinned_end;
}

static void *pin(size_t size) {
    size_t aligned = (size + PIN_ALIGN - 1) & ~(size_t)(PIN_ALIGN - 1);
    if ((size_t)(pool.pinned_end - pool.pinned_top) < aligned) script_pool_exhausted();
    void *ptr = pool.pinned_top;
    pool.pinned_top += aligned;
    UNPOISON(ptr, size);
    return ptr;
}

void *script_pool_try_malloc(size_t size) {
    if (pool.pinning) return pin(size);
    // TLSF answers a zero-byte request with NULL, which would read as exhaustion.
    void *ptr = tlsf_malloc(pool.tlsf, size ? size : 1);
    if (!ptr) return NULL;
    size_t usable = tlsf_block_size(ptr);
    UNPOISON(ptr, usable);
    pool.live += usable;
    return ptr;
}

void *script_pool_malloc(size_t size) {
    void *ptr = script_pool_try_malloc(size);
    if (!ptr) script_pool_exhausted();
    return ptr;
}

void script_pool_free(void *ptr) {
    if (!ptr || is_pinned(ptr)) return;
    size_t usable = tlsf_block_size(ptr);
    pool.live -= usable;
    tlsf_free(pool.tlsf, ptr);
    POISON(ptr, usable);
}

// Never grows in place: TLSF's own copy would read and write poisoned memory under ASan.
void *script_pool_try_realloc(void *ptr, size_t size) {
    if (!ptr) return script_pool_try_malloc(size);
    if (is_pinned(ptr)) {
        fprintf(stderr, "script pool: pinned allocations are never resized\n");
        abort();
    }
    void *grown = script_pool_try_malloc(size);
    if (!grown) return NULL;
    size_t old = tlsf_block_size(ptr);
    memcpy(grown, ptr, old < size ? old : size);
    script_pool_free(ptr);
    return grown;
}

void *script_pool_realloc(void *ptr, size_t size) {
    void *grown = script_pool_try_realloc(ptr, size);
    if (!grown) script_pool_exhausted();
    return grown;
}

void *script_pool_calloc(size_t count, size_t size) {
    if (size && count > SIZE_MAX / size) script_pool_exhausted();
    void *ptr = script_pool_malloc(count * size);
    memset(ptr, 0, count * size);
    return ptr;
}
