#ifndef CHUNK_LIGHT_SHOT_H
#define CHUNK_LIGHT_SHOT_H

#include <stdbool.h>

/* Reads the frame just drawn back from the surface's framebuffer, which its last pass leaves
   bound, and saves it as a PNG. Call after that pass, before the frame is presented. sokol_gfx has no readback, so this goes
   past it into GL, the client's one backend. */
bool shot_save(const char *path, int width, int height);

#endif
