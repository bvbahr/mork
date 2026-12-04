// st_mtim, for reloading on a change finer than a second.
#define _POSIX_C_SOURCE 200809L

#include "script_support.h"

#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>

void script_report(char *error, size_t size, const char *format, ...) {
    char message[1024];
    va_list args;
    va_start(args, format);
    vsnprintf(message, sizeof message, format, args);
    va_end(args);
    if (strncmp(error, message, size) == 0) return;
    snprintf(error, size, "%s", message);
    fprintf(stderr, "ui script: %s\n", message);
}

bool script_file_mtime(const char *path, struct timespec *mtime) {
    struct stat info;
    if (stat(path, &info) != 0) return false;
    *mtime = info.st_mtim;
    return true;
}

bool script_same_version(struct timespec a, struct timespec b) {
    return a.tv_sec == b.tv_sec && a.tv_nsec == b.tv_nsec;
}

bool script_read_source(const char *path, size_t max_bytes, char **source, size_t *length, char *error, size_t size) {
    *source = NULL;
    FILE *file = fopen(path, "rb");
    if (!file) {
        script_report(error, size, "cannot read %s", path);
        return false;
    }
    long bytes = -1;
    if (fseek(file, 0, SEEK_END) == 0 && (bytes = ftell(file)) >= 0 && fseek(file, 0, SEEK_SET) == 0) {
        if ((size_t)bytes > max_bytes) {
            script_report(error, size, "%s is over the %zu KiB a script may be", path, max_bytes >> 10);
            fclose(file);
            return false;
        }
        char *text = malloc((size_t)bytes + 1);
        if (text && fread(text, 1, (size_t)bytes, file) == (size_t)bytes) {
            text[bytes] = '\0';
            *source = text;
            *length = (size_t)bytes;
        } else {
            free(text);
        }
    }
    fclose(file);
    if (!*source) script_report(error, size, "cannot read %s", path);
    return *source != NULL;
}
