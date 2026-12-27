#include "shot.h"

#include <stdckdint.h>
#include <stdint.h>
#include <stdlib.h>

#include "gl.h"
#include "png.h"

/* Reads the bound read framebuffer into a PNG. */
static bool read_bound(const char *path, int width, int height)
{
    size_t bytes;
    if (width <= 0 || height <= 0 || ckd_mul(&bytes, width, height) || ckd_mul(&bytes, bytes, 4)) {
        return false;
    }
    uint8_t *pixels = malloc(bytes);
    if (pixels == nullptr) {
        return false;
    }
    glPixelStorei(GL_PACK_ALIGNMENT, 1);
    glReadPixels(0, 0, width, height, GL_RGBA, GL_UNSIGNED_BYTE, pixels);
    bool ok = png_write_rgba_bottom_up(path, pixels, width, height);
    free(pixels);
    return ok;
}

bool shot_save(const char *path, int width, int height)
{
    glBindFramebuffer(GL_READ_FRAMEBUFFER, 0);
    bool ok = read_bound(path, width, height);
    /* sokol_gfx caches GL state, and this went behind its back. */
    sg_reset_state_cache();
    return ok;
}

bool shot_save_image(const char *path, sg_image image, int width, int height)
{
    sg_gl_image_info info = sg_gl_query_image_info(image);
    GLuint framebuffer = 0;
    glGenFramebuffers(1, &framebuffer);
    glBindFramebuffer(GL_READ_FRAMEBUFFER, framebuffer);
    glFramebufferTexture2D(GL_READ_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, info.tex_target, info.tex[info.active_slot], 0);
    bool ok = glCheckFramebufferStatus(GL_READ_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE && read_bound(path, width, height);
    glBindFramebuffer(GL_READ_FRAMEBUFFER, 0);
    glDeleteFramebuffers(1, &framebuffer);
    sg_reset_state_cache();
    return ok;
}

bool shot_depth(sg_image image, int x, int y, float *depth)
{
    sg_gl_image_info info = sg_gl_query_image_info(image);
    GLuint framebuffer = 0;
    glGenFramebuffers(1, &framebuffer);
    glBindFramebuffer(GL_READ_FRAMEBUFFER, framebuffer);
    glFramebufferTexture2D(GL_READ_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, info.tex_target, info.tex[info.active_slot], 0);
    glReadBuffer(GL_NONE);
    bool ok = glCheckFramebufferStatus(GL_READ_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE;
    if (ok) {
        glReadPixels(x, y, 1, 1, GL_DEPTH_COMPONENT, GL_FLOAT, depth);
    }
    glBindFramebuffer(GL_READ_FRAMEBUFFER, 0);
    glDeleteFramebuffers(1, &framebuffer);
    sg_reset_state_cache();
    return ok;
}
