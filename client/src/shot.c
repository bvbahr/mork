#include "shot.h"

#ifdef SOKOL_GLCORE

#include <stdint.h>
#include <stdlib.h>

#include <GL/gl.h>

#include "png.h"
#include "sokol_gfx.h"

bool shot_save(const char *path, int width, int height)
{
    uint8_t *pixels = malloc((size_t)width * (size_t)height * 4);
    if (pixels == nullptr) {
        return false;
    }
    glPixelStorei(GL_PACK_ALIGNMENT, 1);
    glReadPixels(0, 0, width, height, GL_RGBA, GL_UNSIGNED_BYTE, pixels);
    /* sokol_gfx caches GL state, and this went behind its back. */
    sg_reset_state_cache();
    bool ok = png_write_rgba_bottom_up(path, pixels, width, height);
    free(pixels);
    return ok;
}

#else

bool shot_save(const char *path, int width, int height)
{
    (void)path;
    (void)width;
    (void)height;
    return false;
}

#endif
