/* nanosleep, clock_gettime and sysconf are POSIX, which strict C17 hides. */
#define _POSIX_C_SOURCE 200809L

#include "platform.h"

#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#include <malloc.h>
#include <windows.h>
/* After windows.h, which it builds on. */
#include <psapi.h>
#else
#include <time.h>
#include <unistd.h>
#endif

constexpr uint64_t NANOS_PER_SECOND = 1000000000u;
constexpr uint64_t NANOS_PER_MILLI = 1000000u;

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

uint64_t now_ns(void)
{
#ifdef _WIN32
    LARGE_INTEGER count;
    LARGE_INTEGER frequency;
    QueryPerformanceCounter(&count);
    QueryPerformanceFrequency(&frequency);
    uint64_t ticks = (uint64_t)count.QuadPart;
    uint64_t hertz = (uint64_t)frequency.QuadPart;
    /* In two parts, so that the count times a billion cannot overflow. */
    return ticks / hertz * NANOS_PER_SECOND + ticks % hertz * NANOS_PER_SECOND / hertz;
#else
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (uint64_t)now.tv_sec * NANOS_PER_SECOND + (uint64_t)now.tv_nsec;
#endif
}

uint64_t now_ms(void)
{
    return now_ns() / NANOS_PER_MILLI;
}

uint64_t thread_cpu_ns(void)
{
#ifdef _WIN32
    /* Kernel and user time, in units of 100 ns. */
    constexpr uint64_t NANOS_PER_FILETIME_UNIT = 100u;
    FILETIME created;
    FILETIME exited;
    FILETIME kernel;
    FILETIME user;
    if (!GetThreadTimes(GetCurrentThread(), &created, &exited, &kernel, &user)) {
        return 0;
    }
    uint64_t units = ((uint64_t)kernel.dwHighDateTime << 32 | kernel.dwLowDateTime)
                     + ((uint64_t)user.dwHighDateTime << 32 | user.dwLowDateTime);
    return units * NANOS_PER_FILETIME_UNIT;
#else
    struct timespec used;
    clock_gettime(CLOCK_THREAD_CPUTIME_ID, &used);
    return (uint64_t)used.tv_sec * NANOS_PER_SECOND + (uint64_t)used.tv_nsec;
#endif
}

bool resident_bytes(uint64_t *out)
{
#ifdef _WIN32
    PROCESS_MEMORY_COUNTERS counters;
    if (!GetProcessMemoryInfo(GetCurrentProcess(), &counters, sizeof counters)) {
        return false;
    }
    *out = (uint64_t)counters.WorkingSetSize;
    return true;
#else
    /* The second field of statm is the resident set, in pages. */
    FILE *statm = fopen("/proc/self/statm", "r");
    if (statm == nullptr) {
        return false;
    }
    uint64_t pages = 0;
    bool read = fscanf(statm, "%*s %" SCNu64, &pages) == 1;
    fclose(statm);
    long page_bytes = sysconf(_SC_PAGESIZE);
    if (!read || page_bytes <= 0) {
        return false;
    }
    *out = pages * (uint64_t)page_bytes;
    return true;
#endif
}
