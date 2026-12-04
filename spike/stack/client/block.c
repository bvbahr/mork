#include "block.h"

#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#include <malloc.h>
#endif

void *block_alloc(size_t bytes, size_t alignment)
{
    /* aligned_alloc wants a size that is a multiple of the alignment. */
    size_t rounded = (bytes + alignment - 1) / alignment * alignment;
#ifdef _WIN32
    void *block = _aligned_malloc(rounded, alignment);
#else
    void *block = aligned_alloc(alignment, rounded);
#endif
    if (block != NULL) {
        memset(block, 0, rounded);
    }
    return block;
}

void block_free(void *block)
{
#ifdef _WIN32
    _aligned_free(block);
#else
    free(block);
#endif
}
