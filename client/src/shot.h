#ifndef MORK_CLIENT_SHOT_H
#define MORK_CLIENT_SHOT_H

#include "sokol_gfx.h"

/* Shots save what a frame drew as PNGs. sokol_gfx has no readback, so they go past it into GL,
   the backend the client uses on Linux; elsewhere they report failure. */

/* The frame just drawn, read back from the default framebuffer. Call after the frame's last pass,
   before it is presented. */
bool shot_save(const char *path, int width, int height);

/* What the frame drew into `image`, a colour attachment `width` by `height`, once its pass ended. */
bool shot_save_image(const char *path, sg_image image, int width, int height);

/* The depth drawn into `image`, a depth attachment, at a pixel counted from the lower left, from 0 to 1. */
bool shot_depth(sg_image image, int x, int y, float *depth);

#endif
