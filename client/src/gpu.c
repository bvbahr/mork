#include "gpu.h"

#include <stdio.h>

#ifdef SOKOL_GLCORE

#include <GL/gl.h>

static const char *gl_text(GLenum name)
{
    const char *text = (const char *)glGetString(name);
    return text != nullptr ? text : "unknown";
}

void gpu_report(void)
{
    printf("gpu vendor %s | renderer %s | version %s\n", gl_text(GL_VENDOR), gl_text(GL_RENDERER), gl_text(GL_VERSION));
    fflush(stdout);
}

#else

void gpu_report(void)
{
    printf("gpu vendor unknown | renderer unknown (adapter not queried on this backend) | version unknown\n");
    fflush(stdout);
}

#endif
