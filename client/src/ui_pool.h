#ifndef MORK_CLIENT_UI_POOL_H
#define MORK_CLIENT_UI_POOL_H

#include <stddef.h>

/* A heap inside a region the caller owns, which nothing outside it ever touches: the UI's script
   and its drawing each allocate only from one, so neither can take memory from the rest of the
   client, and what one holds is known at any time. A failed allocation answers nullptr, and the
   caller decides what that means. Not thread-safe: each pool has one thread that uses it. */

typedef struct UiPool {
    unsigned char *region;
    size_t bytes;
    /* TLSF's control structure, at the start of the region. */
    void *tlsf;
    size_t live;
    size_t peak;
} UiPool;

/* False when the region is too small for the pool's own bookkeeping. */
bool ui_pool_init(UiPool *pool, void *region, size_t bytes);
/* Frees everything at once, however it was left. */
void ui_pool_reset(UiPool *pool);

void *ui_pool_alloc(UiPool *pool, size_t bytes);
/* Stays in place when the allocation already fits, else moves to a new one, never growing in
   place; nullptr, the old one kept, when it fails. */
void *ui_pool_realloc(UiPool *pool, void *old, size_t bytes);
void ui_pool_free(UiPool *pool, void *allocation);

/* Bytes the pool's allocations hold now, rounded up as the pool rounds them. */
size_t ui_pool_live(const UiPool *pool);
/* The most they have held since the pool was made or last reset. */
size_t ui_pool_peak(const UiPool *pool);

/* The functions Luau and Dear ImGui allocate with, their user data the pool. */
void *ui_pool_luau_alloc(void *pool, void *old, size_t old_bytes, size_t new_bytes);
void *ui_pool_imgui_alloc(size_t bytes, void *pool);
void ui_pool_imgui_free(void *allocation, void *pool);

#endif
