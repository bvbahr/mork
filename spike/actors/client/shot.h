#ifndef SHOT_H
#define SHOT_H

#include <stdbool.h>
#include <stdint.h>

// Reads back the framebuffer just drawn to, bottom row first, as RGBA8. Call after the pass,
// before the frame is presented.
void shot_read(int x, int y, int width, int height, uint8_t *rgba);

// Reads the whole frame back and saves it as a PNG.
bool shot_save(const char *path, int width, int height);

#endif
