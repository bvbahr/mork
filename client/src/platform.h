#ifndef MORK_CLIENT_PLATFORM_H
#define MORK_CLIENT_PLATFORM_H

#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

/* The client owns every byte the core uses; this is where they come from. */

/* Returns a zero-filled block of at least `bytes`, aligned to `alignment`, or nullptr. */
void *block_alloc(size_t bytes, size_t alignment);
void block_free(void *block);

/* The client's text is UTF-8 throughout, as the core's is, its paths among it: what follows takes
   and gives UTF-8 on every system, and is where the client meets the system's own text. */

/* Makes `argc` and `argv` the process's arguments as UTF-8, kept for the life of the process: on
   Windows the C runtime gives main them in the ANSI code page, so they are read again; elsewhere
   they are UTF-8 as given. Call first thing in main. False when they cannot be read. */
bool utf8_arguments(int *argc, char ***argv);

/* Whether `path` names a directory that exists. */
bool is_directory(const char *path);

/* fopen of a UTF-8 path. */
FILE *open_file(const char *path, const char *mode);

#ifdef _WIN32
/* `text`, UTF-8, as UTF-16 into `out`, which holds `capacity` units, with its NUL; false when it is
   not UTF-8 or does not fit. Allocates nothing, so a path can be made ready for a crash handler. */
bool windows_wide(const char *text, wchar_t *out, int capacity);
#endif

/* The folder of the user's own data the game keeps its player's files in, written to `out`: the
   player's key and the servers they trust, as UTF-8, which is how the core reads a path. False
   when the system names no such folder, or its path does not fit `capacity`. */
bool player_folder(char *out, size_t capacity);

void sleep_ms(unsigned milliseconds);

constexpr uint64_t NANOS_PER_SECOND = 1000000000u;
constexpr uint64_t NANOS_PER_MILLI = 1000000u;
constexpr uint64_t NANOS_PER_MICRO = 1000u;

/* `ticks` of a clock running at `hertz`, in nanoseconds, without the overflow of multiplying first. */
uint64_t ticks_to_ns(uint64_t ticks, uint64_t hertz);

/* Nanoseconds, and milliseconds, on a clock that only moves forward, from an arbitrary start. */
uint64_t now_ns(void);
uint64_t now_ms(void);

/* Nanoseconds of CPU the calling thread has used, stored in `out`; false when the system will not
   say. A thread that waits on the driver, as a frame does for the screen, uses none, so this
   measures the work and not the wait. The core reads the same clocks in core/src/thread_cpu.rs
   (D-NBONQOCRU2UWE2FN). */
bool thread_cpu_ns(uint64_t *out);
/* What thread_cpu_ns counts by, as a report names it: where the system counts a thread's CPU only
   at each scheduler tick, a short span reads as 0 or a tick, and the name says so. */
extern const char *const THREAD_CPU_CLOCK;
#ifdef _WIN32
/* thread_cpu_ns of any thread, by its HANDLE. */
bool windows_thread_cpu_ns(void *thread, uint64_t *out);
#endif

/* How long ago the process started, stored in `out`; false when the system will not say. It counts
   from before the program's libraries were loaded, which a clock read in main would miss. On Linux
   the start is known to a scheduler tick (10 ms). */
bool process_age_ns(uint64_t *out);

/* The process's resident memory, in bytes, stored in `out`; false when the system will not say. */
bool resident_bytes(uint64_t *out);

/* Nanoseconds of CPU every thread of the process has used, the driver's among them, stored in `out`;
   false when the system will not say. */
bool process_cpu_ns(uint64_t *out);

/* The GPU memory the process's own graphics contexts hold, in bytes, stored in `out`: on Linux the
   sum of the `drm-total-*` keys its DRM file descriptors report in /proc/self/fdinfo, each client
   once however many descriptors share it. False when the system will not say: on Windows, and with
   a driver that reports no such keys. */
bool gpu_memory_bytes(uint64_t *out);

#endif
