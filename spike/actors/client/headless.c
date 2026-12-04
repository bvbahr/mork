#include "headless.h"

#include <dlfcn.h>
#include <stdio.h>
#include <string.h>

// Every EGL entry point comes from the library opened at run time, never from the link.
#define EGL_EGL_PROTOTYPES 0
#include <EGL/egl.h>
#include <EGL/eglext.h>

enum { MAX_DEVICES = 16 };

static struct {
    void *library;
    EGLDisplay display;
    EGLContext context;
    PFNEGLGETPROCADDRESSPROC get_proc_address;
    PFNEGLQUERYDEVICESEXTPROC query_devices;
    PFNEGLQUERYDEVICESTRINGEXTPROC query_device_string;
    PFNEGLGETPLATFORMDISPLAYEXTPROC get_platform_display;
    PFNEGLINITIALIZEPROC initialize;
    PFNEGLTERMINATEPROC terminate;
    PFNEGLQUERYSTRINGPROC query_string;
    PFNEGLBINDAPIPROC bind_api;
    PFNEGLCREATECONTEXTPROC create_context;
    PFNEGLDESTROYCONTEXTPROC destroy_context;
    PFNEGLMAKECURRENTPROC make_current;
} egl;

// Core functions are the library's exports; the device extensions only come through
// eglGetProcAddress.
static void *function(const char *name) {
    void *address = dlsym(egl.library, name);
    return address ? address : (void *)egl.get_proc_address(name);
}

static bool load(void) {
    egl.library = dlopen("libEGL.so.1", RTLD_NOW | RTLD_LOCAL);
    if (!egl.library) {
        fprintf(stderr, "headless: no libEGL.so.1: %s\n", dlerror());
        return false;
    }
    egl.get_proc_address = (PFNEGLGETPROCADDRESSPROC)dlsym(egl.library, "eglGetProcAddress");
    if (!egl.get_proc_address) {
        fprintf(stderr, "headless: libEGL.so.1 has no eglGetProcAddress\n");
        return false;
    }
    egl.query_devices = (PFNEGLQUERYDEVICESEXTPROC)function("eglQueryDevicesEXT");
    egl.query_device_string = (PFNEGLQUERYDEVICESTRINGEXTPROC)function("eglQueryDeviceStringEXT");
    egl.get_platform_display = (PFNEGLGETPLATFORMDISPLAYEXTPROC)function("eglGetPlatformDisplayEXT");
    egl.initialize = (PFNEGLINITIALIZEPROC)function("eglInitialize");
    egl.terminate = (PFNEGLTERMINATEPROC)function("eglTerminate");
    egl.query_string = (PFNEGLQUERYSTRINGPROC)function("eglQueryString");
    egl.bind_api = (PFNEGLBINDAPIPROC)function("eglBindAPI");
    egl.create_context = (PFNEGLCREATECONTEXTPROC)function("eglCreateContext");
    egl.destroy_context = (PFNEGLDESTROYCONTEXTPROC)function("eglDestroyContext");
    egl.make_current = (PFNEGLMAKECURRENTPROC)function("eglMakeCurrent");
    if (!egl.query_devices || !egl.query_device_string || !egl.get_platform_display || !egl.initialize ||
        !egl.terminate || !egl.query_string || !egl.bind_api || !egl.create_context ||
        !egl.destroy_context || !egl.make_current) {
        fprintf(stderr, "headless: this EGL cannot enumerate devices (EGL_EXT_device_enumeration)\n");
        return false;
    }
    return true;
}

// Mesa's software device is llvmpipe again, which is what running headless avoids.
static bool is_hardware(EGLDeviceEXT device) {
    const char *extensions = egl.query_device_string(device, EGL_EXTENSIONS);
    return extensions && !strstr(extensions, "EGL_MESA_device_software");
}

// A GL 4.3 core context on the device, current with no surface and so with no config either;
// false when the device cannot have one.
static bool open_device(EGLDeviceEXT device) {
    EGLDisplay display = egl.get_platform_display(EGL_PLATFORM_DEVICE_EXT, device, NULL);
    if (display == EGL_NO_DISPLAY || !egl.initialize(display, NULL, NULL)) return false;
    egl.display = display;
    const char *extensions = egl.query_string(egl.display, EGL_EXTENSIONS);
    static const EGLint context_attributes[] = {
        EGL_CONTEXT_MAJOR_VERSION, 4,
        EGL_CONTEXT_MINOR_VERSION, 3,
        EGL_CONTEXT_OPENGL_PROFILE_MASK, EGL_CONTEXT_OPENGL_CORE_PROFILE_BIT,
        EGL_NONE,
    };
    if (extensions && strstr(extensions, "EGL_KHR_surfaceless_context") &&
        strstr(extensions, "EGL_KHR_no_config_context") && egl.bind_api(EGL_OPENGL_API)) {
        egl.context = egl.create_context(egl.display, EGL_NO_CONFIG_KHR, EGL_NO_CONTEXT, context_attributes);
        if (egl.context != EGL_NO_CONTEXT &&
            egl.make_current(egl.display, EGL_NO_SURFACE, EGL_NO_SURFACE, egl.context)) {
            return true;
        }
    }
    headless_close();
    return false;
}

bool headless_open(void) {
    if (!load()) return false;
    EGLDeviceEXT devices[MAX_DEVICES];
    EGLint count = 0;
    if (!egl.query_devices(MAX_DEVICES, devices, &count)) count = 0;
    for (int i = 0; i < count; i++) {
        if (!is_hardware(devices[i]) || !open_device(devices[i])) continue;
        printf("headless: EGL device %d of %d, %s\n", i, count, egl.query_string(egl.display, EGL_VENDOR));
        return true;
    }
    fprintf(stderr, "headless: none of %d EGL devices is a GPU that gives a GL 4.3 core context\n", count);
    return false;
}

void headless_close(void) {
    if (egl.display != EGL_NO_DISPLAY) {
        egl.make_current(egl.display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
        if (egl.context != EGL_NO_CONTEXT) egl.destroy_context(egl.display, egl.context);
        egl.terminate(egl.display);
    }
    egl.display = EGL_NO_DISPLAY;
    egl.context = EGL_NO_CONTEXT;
}
