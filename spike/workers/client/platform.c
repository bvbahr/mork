/* nanosleep and mmap are POSIX, which strict C17 hides. */
#define _POSIX_C_SOURCE 200809L
#define _DEFAULT_SOURCE

#include "platform.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <time.h>
#include <unistd.h>

/* Sanitizer builds take blocks from malloc, so the sanitizer sees them and their redzones. */
#if defined(__SANITIZE_ADDRESS__)
#define BLOCK_FROM_MALLOC 1
#elif defined(__has_feature)
#if __has_feature(address_sanitizer)
#define BLOCK_FROM_MALLOC 1
#endif
#endif

static int huge_pages_allowed;

void block_allow_huge_pages(int allowed)
{
    huge_pages_allowed = allowed;
}

void *block_alloc(size_t bytes, size_t alignment)
{
#ifdef BLOCK_FROM_MALLOC
    size_t rounded = (bytes + alignment - 1) / alignment * alignment;
    void *block = aligned_alloc(alignment, rounded);
    if (block != NULL) {
        memset(block, 0, rounded);
    }
    return block;
#else
    /* Pages are page aligned, which covers every alignment the core asks for. */
    if (alignment > (size_t)sysconf(_SC_PAGESIZE)) {
        return NULL;
    }
    void *block = mmap(NULL, bytes, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (block == MAP_FAILED) {
        return NULL;
    }
#ifdef MADV_NOHUGEPAGE
    if (!huge_pages_allowed) {
        madvise(block, bytes, MADV_NOHUGEPAGE);
    }
#endif
    return block;
#endif
}

void block_free(void *block, size_t bytes)
{
#ifdef BLOCK_FROM_MALLOC
    (void)bytes;
    free(block);
#else
    munmap(block, bytes);
#endif
}

void sleep_us(unsigned microseconds)
{
    struct timespec span = { .tv_sec = microseconds / 1000000, .tv_nsec = (long)(microseconds % 1000000) * 1000L };
    nanosleep(&span, NULL);
}

void cpu_times(uint64_t *user_ns, uint64_t *kernel_ns)
{
    struct rusage usage;
    getrusage(RUSAGE_SELF, &usage);
    *user_ns = (uint64_t)usage.ru_utime.tv_sec * UINT64_C(1000000000) + (uint64_t)usage.ru_utime.tv_usec * 1000u;
    *kernel_ns = (uint64_t)usage.ru_stime.tv_sec * UINT64_C(1000000000) + (uint64_t)usage.ru_stime.tv_usec * 1000u;
}

size_t resident_bytes(void)
{
    FILE *statm = fopen("/proc/self/statm", "r");
    if (statm == NULL) {
        return 0;
    }
    unsigned long pages = 0, resident = 0;
    int read = fscanf(statm, "%lu %lu", &pages, &resident);
    fclose(statm);
    return read == 2 ? (size_t)resident * (size_t)sysconf(_SC_PAGESIZE) : 0;
}
