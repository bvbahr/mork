#ifndef MORK_CLIENT_PNG_H
#define MORK_CLIENT_PNG_H

#include <stdbool.h>
#include <stdint.h>

/* Writes an RGBA8 image whose first row is its bottom, as GL reads it back, to `path` as an
   opaque RGB PNG. Uncompressed: shots are few and small, and this needs no zlib. */
bool png_write_rgba_bottom_up(const char *path, const uint8_t *pixels, int width, int height);

#endif
