// Jolt's allocator hooks, counting. Built into one of the two libraries only: both builds of Jolt are given
// these functions, so there is one count.
#include "shim.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

namespace {

thread_local uint64_t asked = 0;
thread_local int64_t live = 0;

// Before each block: what malloc gave, and how much was asked.
struct Head {
    void* base;
    size_t size;
};

void* take(size_t size, size_t alignment) {
    if (alignment < 16) alignment = 16;
    void* base = malloc(size + alignment + sizeof(Head));
    if (base == nullptr) {
        fputs("jolt-probe: out of memory\n", stderr);
        abort();
    }
    uintptr_t at = (reinterpret_cast<uintptr_t>(base) + sizeof(Head) + alignment - 1) & ~(uintptr_t(alignment) - 1);
    reinterpret_cast<Head*>(at)[-1] = Head{base, size};
    asked += size;
    live += static_cast<int64_t>(size);
    return reinterpret_cast<void*>(at);
}

}  // namespace

extern "C" {

void* jw_allocate(size_t size) { return take(size, 16); }

void* jw_aligned_allocate(size_t size, size_t alignment) { return take(size, alignment); }

void jw_free(void* block) {
    if (block == nullptr) return;
    Head head = static_cast<Head*>(block)[-1];
    live -= static_cast<int64_t>(head.size);
    free(head.base);
}

void* jw_reallocate(void* block, size_t, size_t size) {
    void* out = take(size, 16);
    if (block != nullptr) {
        size_t held = static_cast<Head*>(block)[-1].size;
        memcpy(out, block, held < size ? held : size);
        jw_free(block);
    }
    return out;
}

uint64_t jw_asked(void) { return asked; }
int64_t jw_live(void) { return live; }
}
