#ifndef SCRIPT_SUPPORT_H
#define SCRIPT_SUPPORT_H

// What every script host does the same way, whatever its language: say why a script failed, once;
// see whether its file changed; read it.

#include <stdbool.h>
#include <stddef.h>
#include <time.h>

// Records a failure in `error` (of `size` bytes), and prints it unless it is the one already there:
// a script that fails every frame is heard once.
void script_report(char *error, size_t size, const char *format, ...) __attribute__((format(printf, 3, 4)));

// The file's modification time; false when it cannot be read.
bool script_file_mtime(const char *path, struct timespec *mtime);

bool script_same_version(struct timespec a, struct timespec b);

// Reads the file whole into a NUL-terminated block the caller frees, which is C-allocated so that a
// VM reset cannot lose it. False, with the reason in `error`, when it cannot be read or is longer
// than `max_bytes`.
bool script_read_source(const char *path, size_t max_bytes, char **source, size_t *length, char *error, size_t size);

#endif
