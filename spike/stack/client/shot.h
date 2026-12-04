#ifndef MORK_CLIENT_SHOT_H
#define MORK_CLIENT_SHOT_H

#include <stdbool.h>

/* Reads the frame just drawn back from the default GL framebuffer and saves it as a PNG. Call
   after the frame's last pass, before it is presented. sokol_gfx has no readback, so this goes
   past it into GL, the backend the client uses on Linux; elsewhere it reports failure. */
bool shot_save(const char *path, int width, int height);

#endif
