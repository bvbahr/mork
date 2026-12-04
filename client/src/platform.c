/* nanosleep is POSIX, which strict C17 hides. */
#define _POSIX_C_SOURCE 200809L

#include "platform.h"

#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#include <malloc.h>
#include <windows.h>
#else
#include <time.h>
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
    if (block != nullptr) {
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

void sleep_ms(unsigned milliseconds)
{
#ifdef _WIN32
    Sleep(milliseconds);
#else
    struct timespec span = { .tv_sec = milliseconds / 1000, .tv_nsec = (long)(milliseconds % 1000) * 1000000L };
    nanosleep(&span, nullptr);
#endif
}

uint64_t now_ms(void)
{
#ifdef _WIN32
    return GetTickCount64();
#else
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (uint64_t)now.tv_sec * 1000u + (uint64_t)now.tv_nsec / 1000000u;
#endif
}

uint64_t now_ns(void)
{
#ifdef _WIN32
    LARGE_INTEGER count;
    LARGE_INTEGER frequency;
    QueryPerformanceCounter(&count);
    QueryPerformanceFrequency(&frequency);
    /* Seconds and the remainder apart, so the multiplication cannot overflow. */
    uint64_t ticks = (uint64_t)count.QuadPart;
    uint64_t hz = (uint64_t)frequency.QuadPart;
    return ticks / hz * 1000000000u + ticks % hz * 1000000000u / hz;
#else
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (uint64_t)now.tv_sec * 1000000000u + (uint64_t)now.tv_nsec;
#endif
}
