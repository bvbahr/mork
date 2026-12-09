/* nanosleep, clock_gettime and sysconf are POSIX, which strict C23 hides. */
#define _POSIX_C_SOURCE 200809L

#include "platform.h"

#include <inttypes.h>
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

/* `base` and the game's folder in it, into `out`; false when `base` is unset or relative, or the
   whole does not fit. */
static bool folder_in(char *out, size_t capacity, const char *base, const char *beneath)
{
    if (base == nullptr || base[0] == '\0') {
        return false;
    }
#ifndef _WIN32
    /* The XDG rule: a relative path in the variables is to be ignored. */
    if (base[0] != '/') {
        return false;
    }
#endif
    int written = snprintf(out, capacity, "%s%s", base, beneath);
    return written > 0 && (size_t)written < capacity;
}

#ifdef _WIN32
/* The environment variable `name` as UTF-8, which the caller frees; nullptr when it is unset or
   is not text. getenv would give it in the ANSI code page, which loses a user name written outside
   that page. */
static char *utf8_environment(const wchar_t *name)
{
    DWORD units = GetEnvironmentVariableW(name, nullptr, 0);
    wchar_t *wide = units == 0 ? nullptr : malloc(units * sizeof *wide);
    DWORD read = wide != nullptr ? GetEnvironmentVariableW(name, wide, units) : 0;
    char *text = read > 0 && read < units ? utf8_copy(wide) : nullptr;
    free(wide);
    return text;
}
#endif

bool player_folder(char *out, size_t capacity)
{
#ifdef _WIN32
    char *appdata = utf8_environment(L"APPDATA");
    bool found = folder_in(out, capacity, appdata, "\\mork");
    free(appdata);
    return found;
#else
    return folder_in(out, capacity, getenv("XDG_DATA_HOME"), "/mork")
        || folder_in(out, capacity, getenv("HOME"), "/.local/share/mork");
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
/* GetThreadTimes is counted at each scheduler tick. QueryThreadCycleTime is finer but counts
   cycles at a rate Windows does not tell, which would make its nanoseconds a guess. */
const char *const THREAD_CPU_CLOCK = "thread cpu, per scheduler tick";
#else
const char *const THREAD_CPU_CLOCK = "thread cpu";
#endif

#ifdef _WIN32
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
    *out = amount * scale;
    return scale != 0;
}

/* Adds the memory keys of one descriptor's fdinfo to `*total`, unless its DRM client is among the
   `*seen` already counted, which it joins; whether it held any memory key. */
static bool fdinfo_memory(FILE *info, uint64_t seen[DRM_CLIENTS], size_t *seen_count, uint64_t *total)
{
    static const char TOTAL[] = "drm-total-";
    char line[FDINFO_LINE];
    uint64_t client = 0;
    bool has_client = false;
    uint64_t bytes = 0;
    bool has_memory = false;
    while (fgets(line, sizeof line, info) != nullptr) {
        uint64_t amount = 0;
        const char *colon = strchr(line, ':');
        if (sscanf(line, "drm-client-id: %" SCNu64, &client) == 1) {
            has_client = true;
        } else if (strncmp(line, TOTAL, sizeof TOTAL - 1) == 0 && colon != nullptr && fdinfo_bytes(colon + 1, &amount)) {
            bytes += amount;
            has_memory = true;
        }
    }
    if (!has_memory || !has_client) {
        return has_memory;
    }
    for (size_t i = 0; i < *seen_count; i++) {
        if (seen[i] == client) {
            return true;
        }
    }
    if (*seen_count < DRM_CLIENTS) {
        seen[(*seen_count)++] = client;
    }
    *total += bytes;
    return true;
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
    bool any = false;
    for (struct dirent *entry = readdir(descriptors); entry != nullptr; entry = readdir(descriptors)) {
        char path[FDINFO_PATH];
        int written = snprintf(path, sizeof path, "/proc/self/fdinfo/%s", entry->d_name);
        if (entry->d_name[0] == '.' || written < 0 || (size_t)written >= sizeof path) {
            continue;
        }
        FILE *info = fopen(path, "r");
        if (info != nullptr) {
            any = fdinfo_memory(info, seen, &seen_count, &total) || any;
            fclose(info);
        }
    }
    closedir(descriptors);
    *out = total;
    return any;
#endif
}
