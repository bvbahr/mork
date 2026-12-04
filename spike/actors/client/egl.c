#include "egl.h"

#include <dlfcn.h>
#include <stdbool.h>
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
    PFNEGLGETERRORPROC get_error;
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

// Whether the host's EGL can list its devices; false, having said why, when it cannot, and then
// no hardware device is reachable through it.
static bool load(void) {
    egl.library = dlopen("libEGL.so.1", RTLD_NOW | RTLD_LOCAL);
    if (!egl.library) {
        fprintf(stderr, "egl: no libEGL.so.1: %s\n", dlerror());
        return false;
    }
    egl.get_proc_address = (PFNEGLGETPROCADDRESSPROC)dlsym(egl.library, "eglGetProcAddress");
    if (!egl.get_proc_address) {
        fprintf(stderr, "egl: libEGL.so.1 has no eglGetProcAddress\n");
        return false;
    }
    egl.get_error = (PFNEGLGETERRORPROC)function("eglGetError");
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
    if (!egl.get_error || !egl.query_devices || !egl.query_device_string || !egl.get_platform_display ||
        !egl.initialize || !egl.terminate || !egl.query_string || !egl.bind_api || !egl.create_context ||
        !egl.destroy_context || !egl.make_current) {
        fprintf(stderr, "egl: this EGL cannot list its devices (EGL_EXT_device_enumeration, EGL_EXT_platform_device)\n");
        return false;
    }
    return true;
}

// Every device is hardware but Mesa's software one, llvmpipe, which says so among its
// extensions; a device that lists none does not say so.
static bool is_hardware(EGLDeviceEXT device) {
    const char *extensions = egl.query_device_string(device, EGL_EXTENSIONS);
    return !extensions || !strstr(extensions, "EGL_MESA_device_software");
}

static bool has_extension(const char *name) {
    const char *extensions = egl.query_string(egl.display, EGL_EXTENSIONS);
    return extensions && strstr(extensions, name);
}

// Makes a GL `major`.`minor` core context current on `device`, with no surface and so with no
// config either; false, having said why, when the device cannot.
static bool open_device(EGLDeviceEXT device, int index, int major, int minor) {
    egl.display = egl.get_platform_display(EGL_PLATFORM_DEVICE_EXT, device, NULL);
    const char *failed = NULL;
    if (egl.display == EGL_NO_DISPLAY) {
        failed = "eglGetPlatformDisplayEXT";
    } else if (!egl.initialize(egl.display, NULL, NULL)) {
        egl.display = EGL_NO_DISPLAY;
        failed = "eglInitialize";
    } else if (!has_extension("EGL_KHR_surfaceless_context")) {
        failed = "EGL_KHR_surfaceless_context";
    } else if (!has_extension("EGL_KHR_no_config_context")) {
        failed = "EGL_KHR_no_config_context";
    } else if (!egl.bind_api(EGL_OPENGL_API)) {
        failed = "eglBindAPI(EGL_OPENGL_API)";
    } else {
        const EGLint attributes[] = {
            EGL_CONTEXT_MAJOR_VERSION, major,
            EGL_CONTEXT_MINOR_VERSION, minor,
            EGL_CONTEXT_OPENGL_PROFILE_MASK, EGL_CONTEXT_OPENGL_CORE_PROFILE_BIT,
            EGL_NONE,
        };
        egl.context = egl.create_context(egl.display, EGL_NO_CONFIG_KHR, EGL_NO_CONTEXT, attributes);
        if (egl.context == EGL_NO_CONTEXT) {
            failed = "eglCreateContext";
        } else if (!egl.make_current(egl.display, EGL_NO_SURFACE, EGL_NO_SURFACE, egl.context)) {
            failed = "eglMakeCurrent";
        }
    }
    if (!failed) return true;
    fprintf(stderr, "egl: hardware device %d gives no GL %d.%d core context: %s failed (EGL error 0x%04x)\n", index,
            major, minor, failed, (unsigned)egl.get_error());
    if (egl.context != EGL_NO_CONTEXT) egl.destroy_context(egl.display, egl.context);
    if (egl.display != EGL_NO_DISPLAY) egl.terminate(egl.display);
    egl.context = EGL_NO_CONTEXT;
    egl.display = EGL_NO_DISPLAY;
    return false;
}

EglOpened egl_open(int major, int minor) {
    if (!load()) {
        egl_close();
        return EGL_OPENED_NO_GPU;
    }
    EGLDeviceEXT devices[MAX_DEVICES];
    EGLint count = 0;
    if (!egl.query_devices(MAX_DEVICES, devices, &count)) count = 0;
    int hardware = 0;
    for (int i = 0; i < count; i++) {
        if (!is_hardware(devices[i])) continue;
        hardware++;
        if (open_device(devices[i], i, major, minor)) {
            printf("egl: device %d of %d, %s\n", i, count, egl.query_string(egl.display, EGL_VENDOR));
            return EGL_OPENED_CONTEXT;
        }
    }
    egl_close();
    if (hardware > 0) return EGL_OPENED_FAILED;
    fprintf(stderr, "egl: none of the %d EGL devices is hardware\n", count);
    return EGL_OPENED_NO_GPU;
}

void egl_close(void) {
    if (egl.display != EGL_NO_DISPLAY) {
        egl.make_current(egl.display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
        if (egl.context != EGL_NO_CONTEXT) egl.destroy_context(egl.display, egl.context);
        egl.terminate(egl.display);
    }
    if (egl.library) dlclose(egl.library);
    egl = (typeof(egl)){.display = EGL_NO_DISPLAY, .context = EGL_NO_CONTEXT};
}
