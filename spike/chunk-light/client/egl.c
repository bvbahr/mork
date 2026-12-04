#include "egl.h"

#include <dlfcn.h>
#include <stdio.h>
#include <string.h>

/* The functions come from the library loaded below, never from linking. */
#define EGL_EGL_PROTOTYPES 0
#include <EGL/egl.h>
#include <EGL/eglext.h>

#define MAX_DEVICES 16

static struct {
    void *lib;
    PFNEGLGETPROCADDRESSPROC GetProcAddress;
    PFNEGLQUERYDEVICESEXTPROC QueryDevicesEXT;
    PFNEGLQUERYDEVICESTRINGEXTPROC QueryDeviceStringEXT;
    PFNEGLGETPLATFORMDISPLAYEXTPROC GetPlatformDisplayEXT;
    PFNEGLINITIALIZEPROC Initialize;
    PFNEGLTERMINATEPROC Terminate;
    PFNEGLBINDAPIPROC BindAPI;
    PFNEGLCHOOSECONFIGPROC ChooseConfig;
    PFNEGLCREATECONTEXTPROC CreateContext;
    PFNEGLDESTROYCONTEXTPROC DestroyContext;
    PFNEGLMAKECURRENTPROC MakeCurrent;
    PFNEGLGETERRORPROC GetError;

    EGLDisplay display;
    EGLContext context;
} egl;

/* Core functions are the library's exports; the device extensions only come through
   eglGetProcAddress. */
static void *function(const char *name)
{
    void *f = dlsym(egl.lib, name);
    return f != NULL ? f : (void *)egl.GetProcAddress(name);
}

static bool load(void)
{
    egl.lib = dlopen("libEGL.so.1", RTLD_NOW | RTLD_LOCAL);
    if (egl.lib == NULL) {
        fprintf(stderr, "egl: %s\n", dlerror());
        return false;
    }
    egl.GetProcAddress = (PFNEGLGETPROCADDRESSPROC)dlsym(egl.lib, "eglGetProcAddress");
    if (egl.GetProcAddress == NULL) {
        fprintf(stderr, "egl: libEGL.so.1 has no eglGetProcAddress\n");
        return false;
    }
    egl.QueryDevicesEXT = (PFNEGLQUERYDEVICESEXTPROC)function("eglQueryDevicesEXT");
    egl.QueryDeviceStringEXT = (PFNEGLQUERYDEVICESTRINGEXTPROC)function("eglQueryDeviceStringEXT");
    egl.GetPlatformDisplayEXT = (PFNEGLGETPLATFORMDISPLAYEXTPROC)function("eglGetPlatformDisplayEXT");
    egl.Initialize = (PFNEGLINITIALIZEPROC)function("eglInitialize");
    egl.Terminate = (PFNEGLTERMINATEPROC)function("eglTerminate");
    egl.BindAPI = (PFNEGLBINDAPIPROC)function("eglBindAPI");
    egl.ChooseConfig = (PFNEGLCHOOSECONFIGPROC)function("eglChooseConfig");
    egl.CreateContext = (PFNEGLCREATECONTEXTPROC)function("eglCreateContext");
    egl.DestroyContext = (PFNEGLDESTROYCONTEXTPROC)function("eglDestroyContext");
    egl.MakeCurrent = (PFNEGLMAKECURRENTPROC)function("eglMakeCurrent");
    egl.GetError = (PFNEGLGETERRORPROC)function("eglGetError");
    if (egl.QueryDevicesEXT == NULL || egl.QueryDeviceStringEXT == NULL || egl.GetPlatformDisplayEXT == NULL) {
        fprintf(stderr, "egl: no device enumeration (EGL_EXT_device_enumeration, EGL_EXT_platform_device)\n");
        return false;
    }
    return egl.Initialize != NULL && egl.Terminate != NULL && egl.BindAPI != NULL && egl.ChooseConfig != NULL &&
           egl.CreateContext != NULL && egl.DestroyContext != NULL && egl.MakeCurrent != NULL && egl.GetError != NULL;
}

/* Mesa's software device is llvmpipe, whose GPU times are no GPU's. */
static bool is_hardware(EGLDeviceEXT device)
{
    const char *extensions = egl.QueryDeviceStringEXT(device, EGL_EXTENSIONS);
    return extensions == NULL || strstr(extensions, "EGL_MESA_device_software") == NULL;
}

/* Releases what open_device made of a device that failed it. */
static void close_device(void)
{
    if (egl.context != EGL_NO_CONTEXT) {
        egl.MakeCurrent(egl.display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
        egl.DestroyContext(egl.display, egl.context);
        egl.context = EGL_NO_CONTEXT;
    }
    if (egl.display != EGL_NO_DISPLAY) {
        egl.Terminate(egl.display);
        egl.display = EGL_NO_DISPLAY;
    }
}

/* Makes the context current on `device`; returns the EGL call that failed, or NULL. The context
   draws only into framebuffers it makes, so it needs no surface. */
static const char *open_device(EGLDeviceEXT device, int major, int minor)
{
    egl.display = egl.GetPlatformDisplayEXT(EGL_PLATFORM_DEVICE_EXT, device, NULL);
    if (egl.display == EGL_NO_DISPLAY) {
        return "eglGetPlatformDisplayEXT";
    }
    if (!egl.Initialize(egl.display, NULL, NULL)) {
        return "eglInitialize";
    }
    if (!egl.BindAPI(EGL_OPENGL_API)) {
        return "eglBindAPI";
    }
    const EGLint config_attributes[] = { EGL_SURFACE_TYPE, EGL_PBUFFER_BIT, EGL_RENDERABLE_TYPE, EGL_OPENGL_BIT, EGL_NONE };
    EGLConfig config;
    EGLint configs = 0;
    if (!egl.ChooseConfig(egl.display, config_attributes, &config, 1, &configs) || configs != 1) {
        return "eglChooseConfig";
    }
    const EGLint context_attributes[] = {
        EGL_CONTEXT_MAJOR_VERSION, major,
        EGL_CONTEXT_MINOR_VERSION, minor,
        EGL_CONTEXT_OPENGL_PROFILE_MASK, EGL_CONTEXT_OPENGL_CORE_PROFILE_BIT,
        EGL_NONE,
    };
    egl.context = egl.CreateContext(egl.display, config, EGL_NO_CONTEXT, context_attributes);
    if (egl.context == EGL_NO_CONTEXT) {
        return "eglCreateContext";
    }
    if (!egl.MakeCurrent(egl.display, EGL_NO_SURFACE, EGL_NO_SURFACE, egl.context)) {
        return "eglMakeCurrent";
    }
    return NULL;
}

EglOpen egl_open(int major, int minor)
{
    if (!load()) {
        egl_close();
        return EGL_OPEN_NO_DEVICE;
    }
    EGLDeviceEXT devices[MAX_DEVICES];
    EGLint count = 0;
    if (!egl.QueryDevicesEXT(MAX_DEVICES, devices, &count)) {
        count = 0;
    }
    bool any_hardware = false;
    for (EGLint i = 0; i < count; i++) {
        if (!is_hardware(devices[i])) {
            continue;
        }
        any_hardware = true;
        const char *failed = open_device(devices[i], major, minor);
        if (failed == NULL) {
            return EGL_OPEN_OK;
        }
        fprintf(stderr, "egl: device %d: %s failed (EGL error 0x%x) for a GL %d.%d core context\n", (int)i, failed,
                (unsigned)egl.GetError(), major, minor);
        close_device();
    }
    if (!any_hardware) {
        fprintf(stderr, "egl: none of the %d devices EGL lists is hardware\n", (int)count);
    }
    egl_close();
    return any_hardware ? EGL_OPEN_FAILED : EGL_OPEN_NO_DEVICE;
}

void egl_close(void)
{
    close_device();
    if (egl.lib != NULL) {
        dlclose(egl.lib);
    }
    egl = (typeof(egl)){ 0 };
}
