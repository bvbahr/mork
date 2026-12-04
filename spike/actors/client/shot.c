#include "shot.h"

#include <stdlib.h>

#include "gl_direct.h"
#include "png.h"
#include "sokol_gfx.h"

void shot_read(int x, int y, int width, int height, uint8_t *rgba) {
    glPixelStorei(GL_PACK_ALIGNMENT, 1);
    glReadPixels(x, y, width, height, GL_RGBA, GL_UNSIGNED_BYTE, rgba);
    // sokol_gfx caches GL state, and this went behind its back.
    sg_reset_state_cache();
}

bool shot_save(const char *path, int width, int height) {
    uint8_t *pixels = malloc((size_t)width * (size_t)height * 4);
    if (!pixels) return false;
    shot_read(0, 0, width, height, pixels);
    bool ok = png_write_rgba_bottom_up(path, pixels, width, height);
    free(pixels);
    return ok;
}
