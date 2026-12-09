#include "ui_pool.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "tlsf.h"

/* Under ASan the memory no allocation holds is poisoned, so an overflow or a use after free inside
   the pool is still caught. TLSF is built uninstrumented, so its own bookkeeping goes unchecked. */
#if defined(__SANITIZE_ADDRESS__)
#include <sanitizer/asan_interface.h>
#define POISON(at, bytes) ASAN_POISON_MEMORY_REGION((at), (bytes))
#define UNPOISON(at, bytes) ASAN_UNPOISON_MEMORY_REGION((at), (bytes))
#else
#define POISON(at, bytes) ((void)(at), (void)(bytes))
#define UNPOISON(at, bytes) ((void)(at), (void)(bytes))
#endif

bool ui_pool_init(UiPool *pool, void *region, size_t bytes)
{
    *pool = (UiPool){ .region = region, .bytes = bytes };
    if (bytes <= tlsf_size() + tlsf_pool_overhead() + tlsf_block_size_min()) {
        return false;
    }
    ui_pool_reset(pool);
    return pool->tlsf != nullptr;
}

void ui_pool_reset(UiPool *pool)
{
    UNPOISON(pool->region, pool->bytes);
    pool->tlsf = tlsf_create_with_pool(pool->region, pool->bytes);
    unsigned char *unowned = pool->region + tlsf_size();
    POISON(unowned, pool->bytes - tlsf_size());
    pool->live = 0;
    pool->peak = 0;
}

void *ui_pool_alloc(UiPool *pool, size_t bytes)
{
    /* TLSF answers a request for nothing with nullptr, which would read as a failed allocation. */
    void *allocation = tlsf_malloc(pool->tlsf, bytes > 0 ? bytes : 1);
    if (allocation == nullptr) {
        return nullptr;
    }
    size_t usable = tlsf_block_size(allocation);
    UNPOISON(allocation, usable);
    pool->live += usable;
    pool->peak = pool->live > pool->peak ? pool->live : pool->peak;
    return allocation;
}

void ui_pool_free(UiPool *pool, void *allocation)
{
    if (allocation == nullptr) {
        return;
    }
    size_t usable = tlsf_block_size(allocation);
    pool->live -= usable;
    tlsf_free(pool->tlsf, allocation);
    POISON(allocation, usable);
}

/* TLSF's own realloc would grow in place, reading and writing poisoned memory under ASan. A block
   that already holds `bytes` stays where it is, its tail poisoned, so that a shrink never fails:
   Luau takes one that does for a broken allocator. */
void *ui_pool_realloc(UiPool *pool, void *old, size_t bytes)
{
    if (old == nullptr) {
        return ui_pool_alloc(pool, bytes);
    }
    size_t kept = tlsf_block_size(old);
    if (bytes <= kept) {
        UNPOISON(old, bytes);
        POISON((unsigned char *)old + bytes, kept - bytes);
        return old;
    }
    void *moved = ui_pool_alloc(pool, bytes);
    if (moved == nullptr) {
        return nullptr;
    }
    /* A tail an earlier shrink poisoned is copied too, unread. */
    UNPOISON(old, kept);
    memcpy(moved, old, kept);
    ui_pool_free(pool, old);
    return moved;
}

size_t ui_pool_live(const UiPool *pool)
{
    return pool->live;
}

size_t ui_pool_peak(const UiPool *pool)
{
    return pool->peak;
}

/* A failed allocation makes Luau raise its out-of-memory error and keep its state, so a script that fills
   its pool stops cleanly. */
void *ui_pool_luau_alloc(void *pool, void *old, size_t old_bytes, size_t new_bytes)
{
    (void)old_bytes;
    if (new_bytes == 0) {
        ui_pool_free(pool, old);
        return nullptr;
    }
    return ui_pool_realloc(pool, old, new_bytes);
}

/* Dear ImGui has no answer to a failed allocation. What it holds is bounded, however a script behaves:
   by the draw list, and by the font, whose every glyph is baked before the first frame
   (ui_render_configure). A draw heap it fills is one the content sized too small: said, and fatal. */
void *ui_pool_imgui_alloc(size_t bytes, void *pool)
{
    void *allocation = ui_pool_alloc(pool, bytes);
    if (allocation == nullptr) {
        fprintf(stderr, "ui: the draw heap of %zu KiB is full; ui.json's draw_heap_kib is too small\n",
                ((UiPool *)pool)->bytes >> 10);
        abort();
    }
    return allocation;
}

void ui_pool_imgui_free(void *allocation, void *pool)
{
    ui_pool_free(pool, allocation);
}
