/* nanosleep, clock_gettime and sysconf are POSIX, which strict C23 hides. */
#define _POSIX_C_SOURCE 200809L

#include "platform.h"

#include <inttypes.h>
#include <stdckdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#include <malloc.h>
#include <windows.h>
/* After windows.h, which they build on. */
#include <psapi.h>
#include <shellapi.h>
#else
#include <dirent.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
#endif

#ifdef _WIN32
/* FILETIME counts in units of 100 ns. */
constexpr uint64_t FILETIME_HZ = 10000000u;

static uint64_t filetime_units(FILETIME time)
{
    return (uint64_t)time.dwHighDateTime << 32 | time.dwLowDateTime;
}
#else
/* The fields of /proc/self/stat after the command's closing parenthesis that come before the
   process's start time: proc(5) numbers it 22, and the first after the parenthesis 3. */
constexpr int STAT_FIELDS_BEFORE_START = 22 - 3;
/* Enough for /proc/self/stat whole: a command name of at most 16 bytes, and 52 numbers. */
constexpr size_t STAT_CAPACITY = 1024;
/* Enough for /proc/self/statm whole: seven numbers. */
constexpr size_t STATM_CAPACITY = 160;
/* The DRM clients a process's descriptors may name that gpu_memory_bytes tells apart: a client has
   one or two render contexts, so a few is plenty; one past them is counted again. */
constexpr size_t DRM_CLIENTS = 16;
/* A line of an fdinfo file, and a path in /proc/self/fdinfo. */
constexpr size_t FDINFO_LINE = 256;
constexpr size_t FDINFO_PATH = 64;
#endif

uint64_t ticks_to_ns(uint64_t ticks, uint64_t hertz)
{
    return ticks / hertz * NANOS_PER_SECOND + ticks % hertz * NANOS_PER_SECOND / hertz;
}

bool block_round(size_t bytes, size_t alignment, size_t *rounded)
{
    size_t mask;
    if (ckd_sub(&mask, alignment, 1) || (alignment & mask) != 0 || ckd_add(rounded, bytes, mask)) {
        return false;
    }
    *rounded &= ~mask;
    return true;
}

void *block_alloc(size_t bytes, size_t alignment)
{
    /* aligned_alloc wants a size that is a multiple of the alignment. */
    size_t rounded;
    if (!block_round(bytes, alignment, &rounded)) {
        return nullptr;
    }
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

#ifdef _WIN32
/* Windows names files in UTF-16 and gives the ANSI calls its text in a code page, which loses
   whatever that page lacks; the client's text is UTF-8 throughout, as the core's is, and meets
   Windows only through the wide calls, here. */

bool windows_wide(const char *text, wchar_t *out, int capacity)
{
    return MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text, -1, out, capacity) > 0;
}

/* `text` as UTF-16, which the caller frees; nullptr when it is not UTF-8. */
static wchar_t *wide_copy(const char *text)
{
    int units = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text, -1, nullptr, 0);
    wchar_t *wide = units > 0 ? malloc((size_t)units * sizeof *wide) : nullptr;
    if (wide != nullptr && !windows_wide(text, wide, units)) {
        free(wide);
        wide = nullptr;
    }
    return wide;
}

/* `wide` as UTF-8, which the caller frees; nullptr when it is not UTF-16. */
static char *utf8_copy(const wchar_t *wide)
{
    int bytes = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, wide, -1, nullptr, 0, nullptr, nullptr);
    char *text = bytes > 0 ? malloc((size_t)bytes) : nullptr;
    if (text != nullptr
        && WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, wide, -1, text, bytes, nullptr, nullptr) != bytes) {
        free(text);
        text = nullptr;
    }
    return text;
}
#endif

bool utf8_arguments(int *argc, char ***argv)
{
#ifdef _WIN32
    /* The C runtime gave main the arguments in the ANSI code page: they are read again whole. */
    int count = 0;
    wchar_t **wide = CommandLineToArgvW(GetCommandLineW(), &count);
    char **arguments = wide != nullptr ? calloc((size_t)count + 1, sizeof *arguments) : nullptr;
    bool read = arguments != nullptr;
    for (int i = 0; read && i < count; i++) {
        arguments[i] = utf8_copy(wide[i]);
        read = arguments[i] != nullptr;
    }
    LocalFree(wide);
    if (!read) {
        for (int i = 0; arguments != nullptr && i < count; i++) {
            free(arguments[i]);
        }
        free(arguments);
        return false;
    }
    *argc = count;
    *argv = arguments;
#else
    (void)argc;
    (void)argv;
#endif
    return true;
}

bool is_directory(const char *path)
{
#ifdef _WIN32
    wchar_t *wide = wide_copy(path);
    DWORD attributes = wide != nullptr ? GetFileAttributesW(wide) : INVALID_FILE_ATTRIBUTES;
    free(wide);
    return attributes != INVALID_FILE_ATTRIBUTES && (attributes & FILE_ATTRIBUTE_DIRECTORY) != 0;
#else
    struct stat status;
    return stat(path, &status) == 0 && S_ISDIR(status.st_mode);
#endif
}

FILE *open_file(const char *path, const char *mode)
{
#ifdef _WIN32
    wchar_t *wide_path = wide_copy(path);
    wchar_t *wide_mode = wide_copy(mode);
    FILE *file = wide_path != nullptr && wide_mode != nullptr ? _wfopen(wide_path, wide_mode) : nullptr;
    free(wide_path);
    free(wide_mode);
    return file;
#else
    return fopen(path, mode);
#endif
}

#ifdef _WIN32
void windows_alert(const char *title, const char *text)
{
    wchar_t *wide_title = wide_copy(title);
    wchar_t *wide_text = wide_copy(text);
    if (wide_title != nullptr && wide_text != nullptr) {
        MessageBoxW(nullptr, wide_text, wide_title, MB_OK | MB_ICONERROR);
    }
    free(wide_title);
    free(wide_text);
}
#endif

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
    return ticks_to_ns((uint64_t)count.QuadPart, (uint64_t)frequency.QuadPart);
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

#ifdef _WIN32
/* GetThreadTimes is counted at each scheduler tick, which the core's name for this clock says
   (core/src/thread_cpu.rs#CLOCK). QueryThreadCycleTime is finer but counts cycles at a rate
   Windows does not tell, which would make its nanoseconds a guess. */
bool windows_thread_cpu_ns(void *thread, uint64_t *out)
{
    FILETIME created;
    FILETIME exited;
    FILETIME kernel;
    FILETIME user;
    if (!GetThreadTimes(thread, &created, &exited, &kernel, &user)) {
        return false;
    }
    *out = ticks_to_ns(filetime_units(kernel) + filetime_units(user), FILETIME_HZ);
    return true;
}
#endif

bool thread_cpu_ns(uint64_t *out)
{
#ifdef _WIN32
    return windows_thread_cpu_ns(GetCurrentThread(), out);
#else
    struct timespec used;
    if (clock_gettime(CLOCK_THREAD_CPUTIME_ID, &used) != 0) {
        return false;
    }
    *out = (uint64_t)used.tv_sec * NANOS_PER_SECOND + (uint64_t)used.tv_nsec;
    return true;
#endif
}

bool process_age_ns(uint64_t *out)
{
#ifdef _WIN32
    FILETIME created;
    FILETIME exited;
    FILETIME kernel;
    FILETIME user;
    FILETIME now;
    if (!GetProcessTimes(GetCurrentProcess(), &created, &exited, &kernel, &user)) {
        return false;
    }
    GetSystemTimePreciseAsFileTime(&now);
    if (filetime_units(now) < filetime_units(created)) {
        return false;
    }
    *out = ticks_to_ns(filetime_units(now) - filetime_units(created), FILETIME_HZ);
    return true;
#else
    /* The start is in clock ticks since boot, on the clock CLOCK_BOOTTIME reads. */
    FILE *stat = fopen("/proc/self/stat", "r");
    if (stat == nullptr) {
        return false;
    }
    char text[STAT_CAPACITY];
    size_t length = fread(text, 1, sizeof text - 1, stat);
    fclose(stat);
    text[length] = '\0';
    /* The command may hold spaces and parentheses; the last parenthesis closes it. */
    const char *field = strrchr(text, ')');
    if (field == nullptr) {
        return false;
    }
    field++;
    for (int skipped = 0; skipped < STAT_FIELDS_BEFORE_START; skipped++) {
        field += strspn(field, " ");
        field += strcspn(field, " ");
    }
    char *end = nullptr;
    uint64_t start_ticks = strtoull(field, &end, 10);
    long hertz = sysconf(_SC_CLK_TCK);
    struct timespec now;
    if (end == field || hertz <= 0 || clock_gettime(CLOCK_BOOTTIME, &now) != 0) {
        return false;
    }
    uint64_t start = ticks_to_ns(start_ticks, (uint64_t)hertz);
    uint64_t since_boot = (uint64_t)now.tv_sec * NANOS_PER_SECOND + (uint64_t)now.tv_nsec;
    if (since_boot < start) {
        return false;
    }
    *out = since_boot - start;
    return true;
#endif
}

bool system_memory_bytes(uint64_t *out)
{
#ifdef _WIN32
    MEMORYSTATUSEX status = { .dwLength = sizeof status };
    if (!GlobalMemoryStatusEx(&status)) {
        return false;
    }
    *out = (uint64_t)status.ullTotalPhys;
    return true;
#else
    long pages = sysconf(_SC_PHYS_PAGES);
    long page_bytes = sysconf(_SC_PAGESIZE);
    if (pages <= 0 || page_bytes <= 0) {
        return false;
    }
    *out = (uint64_t)pages * (uint64_t)page_bytes;
    return true;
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
    /* Read in play, so with a descriptor into the stack: a stdio stream would take a buffer from the
       heap. The second field of statm is the resident set, in pages. */
    int statm = open("/proc/self/statm", O_RDONLY | O_CLOEXEC);
    if (statm < 0) {
        return false;
    }
    char text[STATM_CAPACITY];
    ssize_t length = read(statm, text, sizeof text - 1);
    close(statm);
    long page_bytes = sysconf(_SC_PAGESIZE);
    if (length <= 0 || page_bytes <= 0) {
        return false;
    }
    text[length] = '\0';
    char *resident = strchr(text, ' ');
    if (resident == nullptr) {
        return false;
    }
    char *end = nullptr;
    uint64_t pages = strtoull(resident + 1, &end, 10);
    if (end == resident + 1) {
        return false;
    }
    return !ckd_mul(out, pages, page_bytes);
#endif
}

bool process_cpu_ns(uint64_t *out)
{
#ifdef _WIN32
    FILETIME created;
    FILETIME exited;
    FILETIME kernel;
    FILETIME user;
    if (!GetProcessTimes(GetCurrentProcess(), &created, &exited, &kernel, &user)) {
        return false;
    }
    *out = ticks_to_ns(filetime_units(kernel) + filetime_units(user), FILETIME_HZ);
    return true;
#else
    struct timespec used;
    if (clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &used) != 0) {
        return false;
    }
    *out = (uint64_t)used.tv_sec * NANOS_PER_SECOND + (uint64_t)used.tv_nsec;
    return true;
#endif
}

#ifndef _WIN32
/* The bytes an fdinfo memory key's value gives: a number, then a unit of KiB or MiB, or none for
   bytes (the kernel's drm-usage-stats). False for a value it cannot read. */
static bool fdinfo_bytes(const char *value, uint64_t *out)
{
    uint64_t amount = 0;
    char unit[4] = "";
    int read = sscanf(value, "%" SCNu64 " %3s", &amount, unit);
    if (read < 1) {
        return false;
    }
    uint64_t scale = read == 1 ? 1 : strcmp(unit, "KiB") == 0 ? 1024 : strcmp(unit, "MiB") == 0 ? 1024 * 1024 : 0;
    return scale != 0 && !ckd_mul(out, amount, scale);
}

/* Adds the memory keys of one descriptor's fdinfo to `*total`, unless its DRM client is among the
   `*seen` already counted, which it joins. Refuse an unreadable total rather than report part. */
static bool fdinfo_memory(FILE *info, uint64_t seen[DRM_CLIENTS], size_t *seen_count, uint64_t *total)
{
    static const char TOTAL[] = "drm-total-";
    char line[FDINFO_LINE];
    uint64_t client = 0;
    bool has_client = false;
    uint64_t bytes = 0;
    while (fgets(line, sizeof line, info) != nullptr) {
        uint64_t amount = 0;
        const char *colon = strchr(line, ':');
        if (sscanf(line, "drm-client-id: %" SCNu64, &client) == 1) {
            has_client = true;
        } else if (strncmp(line, TOTAL, sizeof TOTAL - 1) == 0) {
            if (colon == nullptr || !fdinfo_bytes(colon + 1, &amount) || ckd_add(&bytes, bytes, amount)) {
                return false;
            }
        }
    }
    if (ferror(info)) {
        return false;
    }
    if (bytes == 0 || !has_client) {
        return true;
    }
    for (size_t i = 0; i < *seen_count; i++) {
        if (seen[i] == client) {
            return true;
        }
    }
    if (*seen_count == DRM_CLIENTS) {
        return false;
    }
    seen[(*seen_count)++] = client;
    return !ckd_add(total, *total, bytes);
}
#endif

bool gpu_memory_bytes(uint64_t *out)
{
#ifdef _WIN32
    (void)out;
    return false;
#else
    DIR *descriptors = opendir("/proc/self/fdinfo");
    if (descriptors == nullptr) {
        return false;
    }
    uint64_t seen[DRM_CLIENTS];
    size_t seen_count = 0;
    uint64_t total = 0;
    bool valid = true;
    for (struct dirent *entry = readdir(descriptors); entry != nullptr; entry = readdir(descriptors)) {
        char path[FDINFO_PATH];
        int written = snprintf(path, sizeof path, "/proc/self/fdinfo/%s", entry->d_name);
        if (entry->d_name[0] == '.' || written < 0 || (size_t)written >= sizeof path) {
            continue;
        }
        FILE *info = fopen(path, "r");
        if (info != nullptr) {
            valid = fdinfo_memory(info, seen, &seen_count, &total);
            fclose(info);
            if (!valid) {
                break;
            }
        }
    }
    closedir(descriptors);
    *out = total;
    return valid && total > 0;
#endif
}
